//! Port of `edu.mit.csail.sdg.alloy4graph.GraphNode.calcBounds` (+ the self-loop reservation) and the
//! `Graph` constants it reads (`selfLoopA/GL/GR`). Java's fields (`updown`, `side`, `yShift`, `width`,
//! `height`, `reserved`, `poly`, `poly2`, `poly3`) live in `NodeBounds`; `calc_bounds` mutates them in
//! the same order as Java, so a re-run keeps the stale `updown` exactly like the field initializer does.
//!
//! Text widths come from `TextMetrics::string_bounds` (Java `Artist.getBounds`). Polygons are kept for
//! the later edge clipping (G3.4); EGG/ELLIPSE store `Outline::Path` (Java `GeneralPath`) as its segments
//! (`outline.rs` tests containment with them).

use crate::dot::DotShape;
use crate::graph::TextMetrics;

/// Integer point (Java `Polygon` vertex).
pub type Pt = (i32, i32);

/// One segment of Java's `GeneralPath` (only the kinds `calcBounds` builds: moveTo, quadTo, closePath).
#[derive(Clone, Debug, PartialEq)]
pub enum PathSeg {
    /// `moveTo(x, y)`.
    Move(Pt),
    /// `quadTo(cx, cy, x, y)`: control point, then end point.
    Quad(Pt, Pt),
    /// `closePath()`.
    Close,
}

// Java: GraphNode.dummyWidth / dummyHeight / labelPadding
pub const DUMMY_WIDTH: i32 = 30;
pub const DUMMY_HEIGHT: i32 = 10;
pub const LABEL_PADDING: i32 = 5;
// Java: Graph.selfLoopA / selfLoopGL / selfLoopGR
pub const SELF_LOOP_A: i32 = 40;
pub const SELF_LOOP_GL: i32 = 2;
pub const SELF_LOOP_GR: i32 = 20;

// Java: GraphNode.sqrt3 / sin36 / cos36 / cos18 / tan18 (same literals; Rust parses them to the same doubles)
const SQRT3: f64 = 1.732_050_807_568_877_2_f64;
const SIN36: f64 = 0.587_785_252_292_473_1_f64;
const COS36: f64 = 0.809_016_994_374_947_4_f64;
const COS18: f64 = 0.951_056_516_295_153_5_f64;
const TAN18: f64 = 0.324_919_696_232_906_3_f64;

/// The outline a node is drawn with (Java `GraphNode.poly`).
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Outline {
    /// Java `poly == null` (dummy nodes, or no `shape`).
    #[default]
    None,
    /// Java `Polygon`.
    Points(Vec<Pt>),
    /// Java `GeneralPath` (EGG / ELLIPSE), as its segments.
    Path(Vec<PathSeg>),
}

/// Java `GraphNode` layout fields computed by `calcBounds()`.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeBounds {
    /// Java `updown` (starts at -1, like the field initializer).
    pub updown: i32,
    /// Java `side`.
    pub side: i32,
    /// Java `yShift`.
    pub y_shift: i32,
    /// Java `width` / `height`.
    pub width: i32,
    pub height: i32,
    /// Java `reserved`: horizontal space needed by the self loops.
    pub reserved: i32,
    /// Java `poly`, `poly2`, `poly3` (octagon rings).
    pub poly: Outline,
    pub poly2: Option<Vec<Pt>>,
    pub poly3: Option<Vec<Pt>>,
}

impl Default for NodeBounds {
    fn default() -> Self {
        NodeBounds {
            updown: -1,
            side: 0,
            y_shift: 0,
            width: 0,
            height: 0,
            reserved: 0,
            poly: Outline::None,
            poly2: None,
            poly3: None,
        }
    }
}

/// Java `Math.round(double)` / `StrictMath.round`: `floor(x + 0.5)` (differs from `f64::round` on negative halves).
// Java: StrictMath.round
fn java_round(x: f64) -> i32 {
    // Java 7+ Math.round: floor(x), plus one when the fraction is >= 0.5 (exact; `floor(x + 0.5)`
    // is wrong for 0.49999999999999994).
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i32
}

/// Java `(int) double` (truncation toward zero, saturating) is Rust's `as i32`.
fn trunc(x: f64) -> i32 {
    x as i32
}

/// The default (BOX) tail of the Java switch. EGG and ELLIPSE fall through into it (no `break`),
/// so `side`/`updown` are overwritten with `hw + ad/2` / `hh + ad/2` for them as well.
// Java: GraphNode.calcBounds, `default:` branch
fn box_tail(b: &mut NodeBounds, shape: DotShape, ad: i32, hw: &mut i32, hh: &mut i32, poly: &mut Vec<Pt>) {
    if shape != DotShape::Box {
        let d = ad / 2;
        *hw += d;
        b.side = *hw;
        *hh += d;
        b.updown = *hh;
    }
    poly.push((-*hw, -*hh));
    poly.push((*hw, -*hh));
    poly.push((*hw, *hh));
    poly.push((-*hw, *hh));
}

/// Java `GraphNode.calcBounds()`. `shape == None` is a dummy node (returns after the initial sizes).
/// `labels` are the node's labels (Java `labels`, `None` when absent), `bold` is `fontBold`,
/// `self_labels` are the labels of the node's self loops in `selfs` order.
// Java: GraphNode.calcBounds
pub fn calc_bounds<M: TextMetrics + ?Sized>(
    b: &mut NodeBounds,
    m: &M,
    shape: Option<DotShape>,
    bold: bool,
    labels: Option<&[String]>,
    self_labels: &[String],
) {
    let ad = m.max_ascent_and_descent();
    b.reserved = 0;
    b.y_shift = 0;
    b.width = 2 * LABEL_PADDING;
    if b.width < DUMMY_WIDTH {
        b.side = DUMMY_WIDTH / 2;
    }
    b.height = b.width;
    if b.height < DUMMY_HEIGHT {
        b.updown = DUMMY_HEIGHT / 2;
    }
    b.poly = Outline::None;
    b.poly2 = None;
    b.poly3 = None;
    let Some(shape) = shape else {
        return;
    };
    let mut poly: Vec<Pt> = Vec::new();
    if let Some(ls) = labels {
        for t in ls {
            let (w, _) = m.string_bounds(bold, t);
            let ww = trunc(w) + 1; // Round it up
            if b.width < ww {
                b.width = ww;
            }
            b.height += ad;
        }
    }
    let mut hw = ((b.width + 1) / 2) + LABEL_PADDING;
    if hw < ad / 2 {
        hw = ad / 2;
    }
    b.width = hw * 2;
    b.side = hw;
    let mut hh = ((b.height + 1) / 2) + LABEL_PADDING;
    if hh < ad / 2 {
        hh = ad / 2;
    }
    b.height = hh * 2;
    b.updown = hh;
    match shape {
        DotShape::House => {
            b.y_shift = ad / 2;
            b.updown += b.y_shift;
            poly.push((-hw, b.y_shift - hh));
            poly.push((0, -b.updown));
            poly.push((hw, b.y_shift - hh));
            poly.push((hw, b.y_shift + hh));
            poly.push((-hw, b.y_shift + hh));
        }
        DotShape::InvHouse => {
            b.y_shift = -ad / 2;
            b.updown -= b.y_shift;
            poly.push((-hw, b.y_shift - hh));
            poly.push((hw, b.y_shift - hh));
            poly.push((hw, b.y_shift + hh));
            poly.push((0, b.updown));
            poly.push((-hw, b.y_shift + hh));
        }
        DotShape::Triangle | DotShape::InvTriangle => {
            let mut dx = trunc(b.height as f64 / SQRT3);
            dx += 1;
            if dx < 6 {
                dx = 6;
            }
            let mut dy = trunc(hw as f64 * SQRT3);
            dy += 1;
            if dy < 6 {
                dy = 6;
            }
            dy = (dy / 2) * 2;
            b.side += dx;
            b.updown += dy / 2;
            if shape == DotShape::Triangle {
                b.y_shift = dy / 2;
                poly.push((0, -b.updown));
                poly.push((hw + dx, b.updown));
                poly.push((-hw - dx, b.updown));
            } else {
                b.y_shift = -dy / 2;
                poly.push((0, b.updown));
                poly.push((hw + dx, -b.updown));
                poly.push((-hw - dx, -b.updown));
            }
        }
        DotShape::Hexagon => {
            b.side += ad;
            poly.push((-hw - ad, 0));
            poly.push((-hw, -hh));
            poly.push((hw, -hh));
            poly.push((hw + ad, 0));
            poly.push((hw, hh));
            poly.push((-hw, hh));
        }
        DotShape::Trapezoid => {
            b.side += ad;
            poly.push((-hw, -hh));
            poly.push((hw, -hh));
            poly.push((hw + ad, hh));
            poly.push((-hw - ad, hh));
        }
        DotShape::InvTrapezoid => {
            b.side += ad;
            poly.push((-hw - ad, -hh));
            poly.push((hw + ad, -hh));
            poly.push((hw, hh));
            poly.push((-hw, hh));
        }
        DotShape::Parallelogram => {
            b.side += ad;
            poly.push((-hw, -hh));
            poly.push((hw + ad, -hh));
            poly.push((hw, hh));
            poly.push((-hw - ad, hh));
        }
        DotShape::MDiamond | DotShape::Diamond => {
            if shape == DotShape::MDiamond {
                if hw < 10 {
                    hw = 10;
                    b.side = 10;
                    b.width = 20;
                }
                if hh < 10 {
                    hh = 10;
                    b.updown = 10;
                    b.height = 20;
                }
            }
            b.updown += hw;
            b.side += hh;
            poly.push((-hw - hh, 0));
            poly.push((0, -hh - hw));
            poly.push((hw + hh, 0));
            poly.push((0, hh + hw));
        }
        DotShape::MSquare => {
            if hh < hw {
                hh = hw;
            } else {
                hw = hh;
            }
            if hh < 6 {
                hh = 6;
                hw = 6;
            }
            b.width = hw * 2;
            b.side = hw;
            b.height = hh * 2;
            b.updown = hh;
            b.side += 4;
            b.updown += 4;
            poly.push((-hw - 4, -hh - 4));
            poly.push((hw + 4, -hh - 4));
            poly.push((hw + 4, hh + 4));
            poly.push((-hw - 4, hh + 4));
        }
        DotShape::Octagon | DotShape::DoubleOctagon | DotShape::TripleOctagon => {
            let dx = b.width / 3;
            let dy = ad;
            b.updown += dy;
            poly.push((-hw, -hh));
            poly.push((-hw + dx, -hh - dy));
            poly.push((hw - dx, -hh - dy));
            poly.push((hw, -hh));
            poly.push((hw, hh));
            poly.push((hw - dx, hh + dy));
            poly.push((-hw + dx, hh + dy));
            poly.push((-hw, hh));
            if shape != DotShape::Octagon {
                // Java: double c = sqrt(dx*dx+dy*dy), a = (dx*dy)/c, k = ((a+5)*dy)/dx, r = sqrt((a+5)*(a+5)+k*k) - dy
                let c = ((dx * dx + dy * dy) as f64).sqrt();
                let a = ((dx * dy) as f64) / c;
                let k = ((a + 5.0) * dy as f64) / dx as f64;
                let r = ((a + 5.0) * (a + 5.0) + k * k).sqrt() - dy as f64;
                let dx1 = ((r - 5.0) * dx as f64) / dy as f64;
                let dy1 = -((((dx as f64) + 5.0) * dy as f64) / dx as f64 - dy as f64 - r);
                let x1 = java_round(dx1);
                let y1 = java_round(dy1);
                b.updown += 5;
                b.side += 5;
                let ring1 = std::mem::take(&mut poly);
                b.poly2 = Some(ring1);
                poly.push((-hw - 5, -hh - y1));
                poly.push((-hw + dx - x1, -hh - dy - 5));
                poly.push((hw - dx + x1, -hh - dy - 5));
                poly.push((hw + 5, -hh - y1));
                poly.push((hw + 5, hh + y1));
                poly.push((hw - dx + x1, hh + dy + 5));
                poly.push((-hw + dx - x1, hh + dy + 5));
                poly.push((-hw - 5, hh + y1));
                if shape != DotShape::DoubleOctagon {
                    b.updown += 5;
                    b.side += 5;
                    let ring2 = std::mem::take(&mut poly);
                    b.poly3 = Some(ring2);
                    let x2 = java_round(dx1 * 2.0);
                    let y2 = java_round(dy1 * 2.0);
                    poly.push((-hw - 10, -hh - y2));
                    poly.push((-hw + dx - x2, -hh - dy - 10));
                    poly.push((hw - dx + x2, -hh - dy - 10));
                    poly.push((hw + 10, -hh - y2));
                    poly.push((hw + 10, hh + y2));
                    poly.push((hw - dx + x2, hh + dy + 10));
                    poly.push((-hw + dx - x2, hh + dy + 10));
                    poly.push((-hw - 10, hh + y2));
                }
            }
        }
        DotShape::MCircle | DotShape::Circle | DotShape::DoubleCircle => {
            let mut radius = trunc((hw as f64 * hw as f64 + hh as f64 * hh as f64).sqrt()) + 2;
            if shape == DotShape::DoubleCircle {
                radius += 5;
            }
            let l = trunc(radius as f64 / COS18) + 2;
            let a = trunc(l as f64 * SIN36);
            let bb = trunc(l as f64 * COS36);
            let c = trunc(radius as f64 * TAN18);
            poly.push((-l, 0));
            poly.push((-bb, a));
            poly.push((-c, l));
            poly.push((c, l));
            poly.push((bb, a));
            poly.push((l, 0));
            poly.push((bb, -a));
            poly.push((c, -l));
            poly.push((-c, -l));
            poly.push((-bb, -a));
            b.updown = l;
            b.side = l;
        }
        DotShape::Egg | DotShape::Ellipse => {
            // Java builds a GeneralPath here, then falls through into `default:` (no break).
            let pad = ad / 2;
            b.side += pad;
            b.updown += pad;
            // Java: moveTo(-side, d), quadTo x4, closePath(), using the padded side/updown.
            let (s, u) = (b.side, b.updown);
            let d = if shape == DotShape::Ellipse { 0 } else { ad / 2 };
            b.poly = Outline::Path(vec![
                PathSeg::Move((-s, d)),
                PathSeg::Quad((-s, -u), (0, -u)),
                PathSeg::Quad((s, -u), (s, d)),
                PathSeg::Quad((s, u), (0, u)),
                PathSeg::Quad((-s, u), (-s, d)),
                PathSeg::Close,
            ]);
            box_tail(b, shape, ad, &mut hw, &mut hh, &mut poly);
        }
        _ => box_tail(b, shape, ad, &mut hw, &mut hh, &mut poly),
    }
    if shape != DotShape::Egg && shape != DotShape::Ellipse {
        b.poly = Outline::Points(poly);
    }
    // Java: the self loops reserve space right of the node (loop 0 uses `side`, the rest use the labels).
    for i in 0..self_labels.len() {
        if i == 0 {
            b.reserved = b.side + SELF_LOOP_A;
            continue;
        }
        let (w, _) = m.string_bounds(false, &self_labels[i - 1]);
        b.reserved += trunc(w) + SELF_LOOP_GL + SELF_LOOP_GR;
    }
    if b.reserved > 0 {
        if let Some(last) = self_labels.last() {
            let (w, _) = m.string_bounds(false, last);
            b.reserved += trunc(w) + SELF_LOOP_GL + SELF_LOOP_GR;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::SyntheticMetrics;

    fn calc(shape: DotShape, labels: &[&str]) -> NodeBounds {
        let mut b = NodeBounds::default();
        let ls: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
        calc_bounds(&mut b, &SyntheticMetrics, Some(shape), false, Some(&ls), &[]);
        b
    }

    #[test]
    fn dummy_node_keeps_initial_updown() {
        let mut b = NodeBounds::default();
        calc_bounds(&mut b, &SyntheticMetrics, None, false, None, &[]);
        // width 10 < 30 gives side 15; height 10 is not < 10, so updown keeps its -1 initializer.
        assert_eq!((b.width, b.height, b.side, b.updown), (10, 10, 15, -1));
        assert_eq!(b.poly, Outline::None);
    }

    #[test]
    fn box_one_label() {
        // synthetic width of "ab" = (6+2)+(6+3) = 17 -> ww 18; ad 16.
        let b = calc(DotShape::Box, &["ab"]);
        // width = max(10, 18) -> hw = (18+1)/2 + 5 = 14; height = 10 + 16 = 26 -> hh = 13+5 = 18
        assert_eq!((b.width, b.height, b.side, b.updown), (28, 36, 14, 18));
        assert_eq!(b.poly, Outline::Points(vec![(-14, -18), (14, -18), (14, 18), (-14, 18)]));
    }

    #[test]
    fn ellipse_falls_through_to_box_tail() {
        let b = calc(DotShape::Ellipse, &["x"]);
        assert!(matches!(b.poly, Outline::Path(_)));
        // The path pad adds 8 to side, then the default tail resets side = hw + ad/2 (hw + 8).
        let box_b = calc(DotShape::Box, &["x"]);
        assert_eq!(b.side, box_b.side + 8);
    }

    #[test]
    fn octagon_rings() {
        let o = calc(DotShape::Octagon, &["oct"]);
        assert!(o.poly2.is_none() && o.poly3.is_none());
        let d = calc(DotShape::DoubleOctagon, &["oct"]);
        assert!(d.poly2.is_some() && d.poly3.is_none());
        let t = calc(DotShape::TripleOctagon, &["oct"]);
        assert!(t.poly2.is_some() && t.poly3.is_some());
    }

    #[test]
    fn self_loops_reserve_space() {
        let mut b = NodeBounds::default();
        let ls: Vec<String> = vec!["aa".into(), "b".into()];
        calc_bounds(&mut b, &SyntheticMetrics, Some(DotShape::Box), false, None, &ls);
        // no labels: width 10 -> hw 10 -> side 10; loop 0 gives side+40 = 50;
        // loop 1 adds width("aa")+2+20 (aa = 8+8 = 16); trailing adds width("b")+2+20 (b = 9).
        assert_eq!(b.reserved, 50 + (16 + 22) + (9 + 22));
    }

    #[test]
    fn no_self_loops_no_reservation() {
        let b = calc(DotShape::Box, &["x"]);
        assert_eq!(b.reserved, 0);
    }
}
