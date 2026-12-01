//! Port of `edu.mit.csail.sdg.alloy4graph.Artist` plus the display list it records (G3.8a).
//!
//! Java's `Artist` wraps a `Graphics2D`. Here it records paint operations instead, in device
//! coordinates, the way the Java oracle's recording `Graphics2D` does (`Recorder` in the oracle).
//! The transform `Graph.draw` sees is always a uniform scale `s` (the caller's `g2.scale(s, s)`) followed by
//! integer translations, so it is kept as `scale` plus the translation terms `m02`/`m12`, updated the way
//! `AffineTransform.translate` updates them (`m02 += s * tx`). A device point is `s * x + m02`.

use crate::curve::{Curve, Cubic};
use crate::dot::DotStyle;

/// A colour as `(r, g, b)`; the oracle writes it as `#rrggbb`.
pub type Rgb = (u8, u8, u8);

/// Java `BasicStroke.CAP_BUTT`, `CAP_ROUND`, `CAP_SQUARE` (the integers the oracle writes).
pub const CAP_BUTT: i32 = 0;
pub const CAP_ROUND: i32 = 1;
pub const CAP_SQUARE: i32 = 2;
/// Java `BasicStroke.JOIN_MITER`, `JOIN_ROUND`, `JOIN_BEVEL`.
pub const JOIN_MITER: i32 = 0;
pub const JOIN_ROUND: i32 = 1;
pub const JOIN_BEVEL: i32 = 2;

/// Font size of the `Artist` fonts (`Artist.fontSize`).
pub const FONT_SIZE: f64 = 12.0;

/// Java `BasicStroke`: width, cap, join, miter limit, dash array and dash phase, all floats.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub cap: i32,
    pub join: i32,
    pub miter: f32,
    pub dash: Option<Vec<f32>>,
    pub phase: f32,
}

impl Stroke {
    /// Java `new BasicStroke(width)`: CAP_SQUARE, JOIN_MITER, miter limit 10, no dashes.
    pub fn plain(width: f32) -> Stroke {
        Stroke { width, cap: CAP_SQUARE, join: JOIN_MITER, miter: 10.0, dash: None, phase: 0.0 }
    }
}

/// One path segment in the oracle's format: `["M",x,y]`, `["L",x,y]`, `["Q",x1,y1,x,y]`,
/// `["C",x1,y1,x2,y2,x,y]` or `["Z"]`.
#[derive(Clone, Debug, PartialEq)]
pub enum PathSeg {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

/// The shapes `Artist.draw(Shape, boolean)` receives (user coordinates).
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// `java.awt.Polygon`: integer coordinates; its path is MOVETO, LINETO..., CLOSE.
    Polygon(Vec<(i32, i32)>),
    /// `java.awt.geom.GeneralPath`: float coordinates. Java keeps them as `float`, so the caller must
    /// store the values already rounded to f32 (`x as f32 as f64`).
    General(Vec<PathSeg>),
    /// `CubicCurve2D.Double`: its path is MOVETO(x1,y1), CUBICTO(ctrl1, ctrl2, x2,y2), no close.
    Cubic(Cubic),
    /// `Rectangle2D.Double`: recorded as a `rect` op, not as a path.
    Rect { x: f64, y: f64, w: f64, h: f64 },
    /// `RoundRectangle2D.Double` (legend frames): recorded as a `round_rect` op.
    RoundRect { x: f64, y: f64, w: f64, h: f64, aw: f64, ah: f64 },
}

/// One recorded paint call.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    StrokePath { path: Vec<PathSeg>, stroke: Stroke },
    FillPath { path: Vec<PathSeg> },
    /// `box` is `[x, y, w, h]` in device coordinates.
    Rect { bx: [f64; 4], stroke: Stroke },
    FillRect { bx: [f64; 4] },
    /// `arc` is `[aw, ah]` in device coordinates.
    RoundRect { bx: [f64; 4], arc: [f64; 2], stroke: Stroke },
    FillRoundRect { bx: [f64; 4], arc: [f64; 2] },
    Line { from: (f64, f64), to: (f64, f64), stroke: Stroke },
    Arc { bx: [f64; 4], start: i32, extent: i32, stroke: Stroke },
    FillArc { bx: [f64; 4], start: i32, extent: i32 },
    /// `at` is the baseline start; `size` is the font size times the scale.
    Text { text: String, at: (f64, f64), bold: bool, size: f64 },
}

/// A paint call together with the colour in effect when it was made.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintOp {
    pub color: Rgb,
    pub op: Op,
}

/// Java `Artist` (graphics mode only; the PDF branch is not ported).
pub struct Artist {
    scale: f64,
    m02: f64,
    m12: f64,
    color: Rgb,
    stroke: Stroke,
    bold: bool,
    ops: Vec<PaintOp>,
}

/// Java `Artist.in(left, x, right)`: `left <= x <= right` or `right <= x <= left`.
fn in_between(left: f64, x: f64, right: f64) -> bool {
    (left <= x && x <= right) || (right <= x && x <= left)
}

impl Artist {
    /// A fresh artist whose transform is `scale(scale, scale)` (the caller's `g2.scale`).
    /// Colour black, stroke `BasicStroke(1)`, plain font, like a new `Graphics2D`.
    pub fn new(scale: f64) -> Artist {
        Artist { scale, m02: 0.0, m12: 0.0, color: (0, 0, 0), stroke: Stroke::plain(1.0), bold: false, ops: Vec::new() }
    }

    /// The recorded paint calls, in paint order.
    pub fn ops(&self) -> &[PaintOp] {
        &self.ops
    }

    /// Consumes the artist and returns the display list.
    pub fn into_ops(self) -> Vec<PaintOp> {
        self.ops
    }

    /// Device x of a user-space x (`s * x + m02`, the matrix row of an scale+translate transform).
    fn px(&self, x: f64) -> f64 {
        self.scale * x + self.m02
    }

    /// Device y of a user-space y.
    fn py(&self, y: f64) -> f64 {
        self.scale * y + self.m12
    }

    /// Java `box(x, y, w, h)`: the device origin plus the size scaled by `scale`.
    fn boxed(&self, x: f64, y: f64, w: f64, h: f64) -> [f64; 4] {
        [self.px(x), self.py(y), w * self.scale, h * self.scale]
    }

    fn push(&mut self, op: Op) {
        self.ops.push(PaintOp { color: self.color, op });
    }

    /// Java `Artist.translate(x, y)`: `gr.translate(x, y)` (the matrix `translate` update).
    pub fn translate(&mut self, x: i32, y: i32) {
        self.m02 += self.scale * f64::from(x);
        self.m12 += self.scale * f64::from(y);
    }

    /// Java `Artist.setColor(color)`.
    pub fn set_color(&mut self, color: Rgb) {
        self.color = color;
    }

    /// Java `Artist.set(DotStyle, scale)`: the `BasicStroke` for a line style. Widths are
    /// `(float)(x / scale)` when the scale is above 1, so the strokes stay the same size on screen.
    pub fn set(&mut self, style: DotStyle, scale: f64) {
        let width = |base: f64, plain: f32| -> f32 {
            if scale > 1.0 {
                (base / scale) as f32
            } else {
                plain
            }
        };
        self.stroke = match style {
            // new BasicStroke(w)
            DotStyle::Bold => Stroke::plain(width(2.6, 2.6)),
            // new BasicStroke(w, CAP_ROUND, JOIN_ROUND, 15f, dot, 0f)
            DotStyle::Dotted => Stroke {
                width: width(1.3, 1.3),
                cap: CAP_ROUND,
                join: JOIN_ROUND,
                miter: 15.0,
                dash: Some(vec![1.0, 3.0]),
                phase: 0.0,
            },
            // new BasicStroke(w, CAP_ROUND, JOIN_ROUND, 15f, dashed, 5f)
            DotStyle::Dashed => Stroke {
                width: width(1.3, 1.3),
                cap: CAP_ROUND,
                join: JOIN_ROUND,
                miter: 15.0,
                dash: Some(vec![6.0, 3.0]),
                phase: 5.0,
            },
            // new BasicStroke(w)
            DotStyle::Solid => Stroke::plain(width(1.3, 1.3)),
        };
    }

    /// Java `Artist.setFont(fontBoldness)`: the 12-point plain or bold font.
    pub fn set_font(&mut self, bold: bool) {
        self.bold = bold;
    }

    /// Java `Artist.drawString(text, x, y)`: an empty string paints nothing.
    pub fn draw_string(&mut self, text: &str, x: i32, y: i32) {
        if text.is_empty() {
            return;
        }
        let at = (self.px(f64::from(x)), self.py(f64::from(y)));
        let size = FONT_SIZE * self.scale;
        let bold = self.bold;
        self.push(Op::Text { text: text.to_string(), at, bold, size });
    }

    /// Java `Artist.drawCircle(radius)`: `drawArc(-r, -r, 2r, 2r, 0, 360)`.
    pub fn draw_circle(&mut self, radius: i32) {
        let bx = self.boxed(f64::from(-radius), f64::from(-radius), f64::from(radius * 2), f64::from(radius * 2));
        let stroke = self.stroke.clone();
        self.push(Op::Arc { bx, start: 0, extent: 360, stroke });
    }

    /// Java `Artist.fillCircle(radius)`: `fillArc(-r, -r, 2r, 2r, 0, 360)`.
    pub fn fill_circle(&mut self, radius: i32) {
        let bx = self.boxed(f64::from(-radius), f64::from(-radius), f64::from(radius * 2), f64::from(radius * 2));
        self.push(Op::FillArc { bx, start: 0, extent: 360 });
    }

    /// Java `Artist.drawLine(x1, y1, x2, y2)`.
    pub fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let from = (self.px(f64::from(x1)), self.py(f64::from(y1)));
        let to = (self.px(f64::from(x2)), self.py(f64::from(y2)));
        let stroke = self.stroke.clone();
        self.push(Op::Line { from, to, stroke });
    }

    /// Java `Artist.draw(Shape, boolean)`: `fill` picks `fill(shape)`, otherwise `draw(shape)`.
    pub fn draw_shape(&mut self, shape: &Shape, fill: bool) {
        match *shape {
            Shape::Rect { x, y, w, h } => {
                let bx = self.boxed(x, y, w, h);
                if fill {
                    self.push(Op::FillRect { bx });
                } else {
                    let stroke = self.stroke.clone();
                    self.push(Op::Rect { bx, stroke });
                }
            }
            Shape::RoundRect { x, y, w, h, aw, ah } => {
                let bx = self.boxed(x, y, w, h);
                let arc = [aw * self.scale, ah * self.scale];
                if fill {
                    self.push(Op::FillRoundRect { bx, arc });
                } else {
                    let stroke = self.stroke.clone();
                    self.push(Op::RoundRect { bx, arc, stroke });
                }
            }
            _ => {
                let path = self.device_path(shape);
                if fill {
                    self.push(Op::FillPath { path });
                } else {
                    let stroke = self.stroke.clone();
                    self.push(Op::StrokePath { path, stroke });
                }
            }
        }
    }

    /// The path of a path-like shape in device coordinates (`getPathIterator(transform)`).
    fn device_path(&self, shape: &Shape) -> Vec<PathSeg> {
        let user: Vec<PathSeg> = match shape {
            Shape::Polygon(points) => {
                let mut segs = Vec::new();
                for (i, &(x, y)) in points.iter().enumerate() {
                    let (x, y) = (f64::from(x), f64::from(y));
                    segs.push(if i == 0 { PathSeg::Move(x, y) } else { PathSeg::Line(x, y) });
                }
                if !points.is_empty() {
                    segs.push(PathSeg::Close);
                }
                segs
            }
            Shape::General(segs) => segs.clone(),
            Shape::Cubic(c) => vec![
                PathSeg::Move(c.x1, c.y1),
                PathSeg::Cubic(c.ctrlx1, c.ctrly1, c.ctrlx2, c.ctrly2, c.x2, c.y2),
            ],
            // Rect/RoundRect never reach here (see draw_shape).
            Shape::Rect { .. } | Shape::RoundRect { .. } => Vec::new(),
        };
        user.into_iter()
            .map(|seg| match seg {
                PathSeg::Move(x, y) => PathSeg::Move(self.px(x), self.py(y)),
                PathSeg::Line(x, y) => PathSeg::Line(self.px(x), self.py(y)),
                PathSeg::Quad(x1, y1, x, y) => PathSeg::Quad(self.px(x1), self.py(y1), self.px(x), self.py(y)),
                PathSeg::Cubic(x1, y1, x2, y2, x, y) => {
                    PathSeg::Cubic(self.px(x1), self.py(y1), self.px(x2), self.py(y2), self.px(x), self.py(y))
                }
                PathSeg::Close => PathSeg::Close,
            })
            .collect()
    }

    /// Java `Artist.draw(Curve)`: the outline of each segment in order.
    pub fn draw_curve(&mut self, curve: &Curve) {
        for seg in &curve.list {
            let c = seg.get();
            self.draw_shape(&Shape::Cubic(c), false);
        }
    }

    /// Java `Artist.drawSmoothly(Curve)`: draws a vertically monotonic curve with rounded joints.
    /// Works on copies of the segments (Java makes new `CubicCurve2D` objects), so the curve is not changed.
    pub fn draw_smoothly(&mut self, curve: &Curve) {
        const SMOOTH: f64 = 15.0;
        let (mut cx, mut cy) = (0.0f64, 0.0f64);
        let n = curve.list.len();
        for i in 0..n {
            let mut c: Cubic = curve.list[i].get();
            let c2: Option<Cubic> = if i + 1 < n { Some(curve.list[i + 1].get()) } else { None };
            if i > 0 {
                c.ctrlx1 = cx;
                c.ctrly1 = cy;
            }
            let c2 = match c2 {
                None => {
                    self.draw_shape(&Shape::Cubic(c), false);
                    return;
                }
                Some(c2) => c2,
            };
            let slope = if (c.x1 < c.x2 && c2.x2 < c2.x1) || (c.x1 > c.x2 && c2.x2 > c2.x1) {
                0.0
            } else {
                (c2.x2 - c.x1) / (c2.y2 - c.y1)
            };
            let tmp = c.y2 - SMOOTH;
            let tmpx = c.x2 - SMOOTH * slope;
            if tmp > c.ctrly1 && tmp < c.y2 && in_between(c.x1, tmpx, c.x2) {
                c.ctrly2 = tmp;
                c.ctrlx2 = tmpx;
            }
            let tmp2 = c2.y1 + SMOOTH;
            let tmp2x = c2.x1 + SMOOTH * slope;
            if tmp2 > c2.y1 && tmp2 < c2.ctrly2 && in_between(c2.x1, tmp2x, c2.x2) {
                cy = tmp2;
                cx = tmp2x;
            } else {
                cy = c2.ctrly1;
                cx = c2.ctrlx1;
            }
            self.draw_shape(&Shape::Cubic(c), false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translate_and_scale_apply_to_circle_box() {
        // scale(2), translate(10, 20), drawCircle(3): box = [2*(-3)+2*10, 2*(-3)+2*20, 6*2, 6*2]
        let mut a = Artist::new(2.0);
        a.translate(10, 20);
        a.draw_circle(3);
        match &a.ops()[0].op {
            Op::Arc { bx, start, extent, .. } => {
                assert_eq!(*bx, [14.0, 34.0, 12.0, 12.0]);
                assert_eq!((*start, *extent), (0, 360));
            }
            other => panic!("unexpected op {other:?}"),
        }
    }

    #[test]
    fn styles_match_java_basic_stroke() {
        let mut a = Artist::new(1.0);
        a.set(DotStyle::Dashed, 1.0);
        a.draw_line(0, 0, 5, 5);
        a.set(DotStyle::Bold, 2.0);
        a.draw_line(0, 0, 5, 5);
        let s = |i: usize| match &a.ops()[i].op {
            Op::Line { stroke, .. } => stroke.clone(),
            other => panic!("unexpected op {other:?}"),
        };
        let dashed = s(0);
        assert_eq!((dashed.width, dashed.cap, dashed.join, dashed.miter), (1.3f32, CAP_ROUND, JOIN_ROUND, 15.0));
        assert_eq!((dashed.dash, dashed.phase), (Some(vec![6.0, 3.0]), 5.0));
        let bold = s(1);
        assert_eq!((bold.width, bold.cap, bold.miter, bold.dash), ((2.6f64 / 2.0) as f32, CAP_SQUARE, 10.0, None));
    }

    #[test]
    fn colour_and_font_are_recorded_per_op() {
        let mut a = Artist::new(1.0);
        a.set_color((255, 0, 0));
        a.set_font(true);
        a.draw_string("abc", 1, 2);
        a.draw_string("", 1, 2);
        assert_eq!(a.ops().len(), 1);
        assert_eq!(a.ops()[0].color, (255, 0, 0));
        assert_eq!(a.ops()[0].op, Op::Text { text: "abc".into(), at: (1.0, 2.0), bold: true, size: 12.0 });
    }

    #[test]
    fn polygon_path_is_move_line_close() {
        let mut a = Artist::new(3.0);
        a.translate(1, 0);
        a.draw_shape(&Shape::Polygon(vec![(0, 0), (2, 0), (0, 2)]), true);
        assert_eq!(
            a.ops()[0].op,
            Op::FillPath {
                path: vec![
                    PathSeg::Move(3.0, 0.0),
                    PathSeg::Line(9.0, 0.0),
                    PathSeg::Line(3.0, 6.0),
                    PathSeg::Close
                ]
            }
        );
    }

    #[test]
    fn cubic_outline_has_move_then_cubic() {
        let mut a = Artist::new(1.0);
        let c = Cubic::new(0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 3.0, 3.0);
        a.draw_shape(&Shape::Cubic(c), false);
        assert_eq!(
            a.ops()[0].op,
            Op::StrokePath {
                path: vec![PathSeg::Move(0.0, 0.0), PathSeg::Cubic(1.0, 1.0, 2.0, 2.0, 3.0, 3.0)],
                stroke: Stroke::plain(1.0),
            }
        );
    }

    #[test]
    fn smoothly_single_segment_is_the_segment() {
        let mut curve = Curve::new(0.0, 0.0);
        curve.cubic_to(1.0, 1.0, 2.0, 2.0, 3.0, 3.0);
        let mut a = Artist::new(1.0);
        a.draw_smoothly(&curve);
        assert_eq!(a.ops().len(), 1);
        match &a.ops()[0].op {
            Op::StrokePath { path, .. } => assert_eq!(path.len(), 2),
            other => panic!("unexpected op {other:?}"),
        }
    }
}
