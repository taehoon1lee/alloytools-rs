//! Port of `edu.mit.csail.sdg.alloy4graph.GraphNode.draw` (GraphNode.java:472), G3.8b.
//!
//! Paints one node's outline (circle family or the `poly`/`poly2`/`poly3` outline), its M-style decoration
//! lines, and its labels, into an `Artist` display list. The node is centred on `(x, y)` in graph
//! coordinates; `Graph.frame` supplies the `top`/`left` origin, exactly as Java's `graph.getTop()` does.

use crate::bounds::{Outline, PathSeg as BoundsSeg, Pt};
use crate::dot::{DotShape, DotStyle};
use crate::draw::{Artist, PathSeg, Rgb, Shape};
use crate::graph::{Graph, TextMetrics};

/// Java `Color.LIGHT_GRAY` (`COLOR_CHOSENNODE`).
const COLOR_CHOSENNODE: Rgb = (192, 192, 192);
const BLACK: Rgb = (0, 0, 0);
const WHITE: Rgb = (255, 255, 255);

/// Java `GraphNode.poly` as an `Artist` shape: `Polygon` keeps its ints, `GeneralPath` its float coordinates.
fn outline_shape(o: &Outline) -> Option<Shape> {
    match o {
        Outline::None => None,
        Outline::Points(pts) => Some(Shape::Polygon(pts.clone())),
        Outline::Path(segs) => {
            let conv = |p: Pt| (f64::from(p.0) as f32 as f64, f64::from(p.1) as f32 as f64);
            let out = segs
                .iter()
                .map(|s| match *s {
                    BoundsSeg::Move(p) => {
                        let (x, y) = conv(p);
                        PathSeg::Move(x, y)
                    }
                    BoundsSeg::Quad(c, p) => {
                        let (cx, cy) = conv(c);
                        let (x, y) = conv(p);
                        PathSeg::Quad(cx, cy, x, y)
                    }
                    BoundsSeg::Close => PathSeg::Close,
                })
                .collect();
            Some(Shape::General(out))
        }
    }
}

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphNode.draw(Artist gr, double scale, boolean highlight)` for node `node`.
    // Java: GraphNode.draw
    pub fn draw_node(&mut self, art: &mut Artist, node: usize, scale: f64, highlight: bool) {
        let Some(shape) = self.nodes[node].shape else {
            return;
        };
        // Java: `else if (updown < 0) calcBounds();`
        if self.nodes[node].bounds.updown < 0 {
            self.calc_node_bounds(node);
        }
        let top = self.frame.top;
        let left = self.frame.left;
        let ad = self.metrics.max_ascent_and_descent();
        let max_ascent = self.metrics.max_ascent();
        let n = &self.nodes[node];
        let (cx, cy) = (n.x, n.y);
        let (style, color, bold) = (n.style, n.color, n.font_bold);
        let labels = n.labels.clone().unwrap_or_default();
        let b = &n.bounds;
        let (width, height, side, y_shift) = (b.width, b.height, b.side, b.y_shift);
        let dashed = matches!(style, DotStyle::Dotted | DotStyle::Dashed);

        art.set(style, scale);
        art.translate(cx - left, cy - top);
        art.set_font(bold);
        art.set_color(if highlight { COLOR_CHOSENNODE } else { color });
        if matches!(shape, DotShape::Circle | DotShape::MCircle | DotShape::DoubleCircle) {
            let hw = width / 2;
            let hh = height / 2;
            let mut radius = ((f64::from(hw) * f64::from(hw) + f64::from(hh) * f64::from(hh)).sqrt() as i32) + 2;
            if shape == DotShape::DoubleCircle {
                radius += 5;
            }
            art.fill_circle(radius);
            art.set_color(BLACK);
            art.draw_circle(radius);
            if dashed {
                art.set(DotStyle::Solid, scale);
            }
            if shape == DotShape::MCircle && 10 * radius >= 25 && radius > 5 {
                let d = ((10 * radius) as f64 - 25.0).sqrt() as i32;
                if d > 0 {
                    art.draw_line(-d, -radius + 5, d, -radius + 5);
                    art.draw_line(-d, radius - 5, d, radius - 5);
                }
            }
            if shape == DotShape::DoubleCircle {
                art.draw_circle(radius - 5);
            }
        } else {
            let b = &self.nodes[node].bounds;
            if let Some(poly) = outline_shape(&b.poly) {
                art.draw_shape(&poly, true);
                art.set_color(BLACK);
                art.draw_shape(&poly, false);
                if let Some(p2) = &b.poly2 {
                    art.draw_shape(&Shape::Polygon(p2.clone()), false);
                }
                if let Some(p3) = &b.poly3 {
                    art.draw_shape(&Shape::Polygon(p3.clone()), false);
                }
            }
            if dashed {
                art.set(DotStyle::Solid, scale);
            }
            if shape == DotShape::MDiamond {
                art.draw_line(-side + 8, -8, -side + 8, 8);
                art.draw_line(-8, -side + 8, 8, -side + 8);
                art.draw_line(side - 8, -8, side - 8, 8);
                art.draw_line(-8, side - 8, 8, side - 8);
            }
            if shape == DotShape::MSquare {
                art.draw_line(-side, -side + 8, -side + 8, -side);
                art.draw_line(side, -side + 8, side - 8, -side);
                art.draw_line(-side, side - 8, -side + 8, side);
                art.draw_line(side, side - 8, side - 8, side);
            }
        }
        art.set(DotStyle::Solid, scale);
        // Java: `clr == 0x000000 || 0xff0000 || 0x0000ff` (the node colour's RGB) gets white text.
        let clr = (u32::from(color.0) << 16) | (u32::from(color.1) << 8) | u32::from(color.2);
        art.set_color(if clr == 0x000000 || clr == 0xff0000 || clr == 0x0000ff { WHITE } else { BLACK });
        if !labels.is_empty() {
            let x = -width / 2;
            let mut y = y_shift + (-(labels.len() as i32) * ad / 2);
            for t in &labels {
                // Java: `(int) getBounds(fontBold, t).getWidth() + 1` ("round it up")
                let mut w = self.metrics.string_bounds(bold, t).0 as i32 + 1;
                w = if width > w { (width - w) / 2 } else { 0 };
                art.draw_string(t, x + w, y + max_ascent);
                y += ad;
            }
        }
        art.translate(left - cx, top - cy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Op;
    use crate::graph::SyntheticMetrics;

    fn one_node(shape: DotShape, color: Rgb, labels: &[&str]) -> Graph<SyntheticMetrics> {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", labels);
        g.nodes[a].shape = Some(shape);
        g.nodes[a].color = color;
        g.nodes[a].x = 50;
        g.nodes[a].y = 20;
        g
    }

    #[test]
    fn dummy_node_paints_nothing() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", &["x"]);
        g.nodes[a].shape = None;
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, a, 1.0, false);
        assert!(art.ops().is_empty());
    }

    #[test]
    fn circle_fill_outline_and_label() {
        let mut g = one_node(DotShape::Circle, (255, 255, 0), &["A"]);
        g.calc_node_bounds(0);
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, 0, 1.0, false);
        let ops = art.ops();
        // radius = (int) sqrt(hw^2 + hh^2) + 2, with hw/hh = width/2, height/2 from the bounds.
        let b = &g.nodes[0].bounds;
        let (hw, hh) = (b.width / 2, b.height / 2);
        let radius = ((hw * hw + hh * hh) as f64).sqrt() as i32 + 2;
        // translated by the node centre (50, 20)
        let (r, d) = (f64::from(radius), f64::from(2 * radius));
        assert_eq!(ops[0].op, Op::FillArc { bx: [50.0 - r, 20.0 - r, d, d], start: 0, extent: 360 });
        assert_eq!(ops[0].color, (255, 255, 0));
        assert_eq!(ops[1].color, BLACK);
        assert!(matches!(ops[1].op, Op::Arc { .. }));
        // label "A" is drawn in black (yellow is not one of the white-text colours)
        let text = ops.last().unwrap();
        assert_eq!(text.color, BLACK);
        assert!(matches!(&text.op, Op::Text { text, .. } if text == "A"));
    }

    #[test]
    fn black_node_gets_white_label() {
        let mut g = one_node(DotShape::Box, (0, 0, 0), &["Lbl"]);
        g.calc_node_bounds(0);
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, 0, 1.0, false);
        assert_eq!(art.ops().last().unwrap().color, WHITE);
    }

    #[test]
    fn highlight_uses_light_gray_fill() {
        let mut g = one_node(DotShape::Box, (255, 255, 0), &[]);
        g.calc_node_bounds(0);
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, 0, 1.0, true);
        assert_eq!(art.ops()[0].color, COLOR_CHOSENNODE);
    }

    #[test]
    fn mcircle_adds_two_lines_when_large_enough() {
        // radius 6: 10*6 >= 25 and 6 > 5, d = (int) sqrt(35) = 5
        let mut g = one_node(DotShape::MCircle, (255, 255, 0), &[]);
        g.nodes[0].bounds.width = 8;
        g.nodes[0].bounds.height = 8;
        g.nodes[0].bounds.updown = 4; // keep the sizes set above (no recalculation)
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, 0, 1.0, false);
        let lines = art.ops().iter().filter(|o| matches!(o.op, Op::Line { .. })).count();
        assert_eq!(lines, 2);
    }

    #[test]
    fn label_offset_follows_java_integer_math() {
        // width 20, label "ab" -> metric width 8+9 = 17, +1 -> 18, offset (20-18)/2 = 1; x = -10 + 1
        let mut g = one_node(DotShape::Box, (255, 255, 0), &["ab"]);
        g.nodes[0].bounds.width = 20;
        g.nodes[0].bounds.height = 20;
        g.nodes[0].bounds.updown = 4;
        let mut art = Artist::new(1.0);
        g.draw_node(&mut art, 0, 1.0, false);
        let text = art.ops().last().unwrap();
        let Op::Text { at, .. } = &text.op else { panic!("not text") };
        // translated by (cx - left, cy - top) = (50, 20); baseline y = yShift + (-1*16/2) + 12 = -8 + 12 = 4
        assert_eq!(*at, (50.0 - 10.0 + 1.0, 20.0 + 4.0));
    }
}
