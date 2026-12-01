//! Port of `edu.mit.csail.sdg.alloy4graph.GraphEdge.draw` (GraphEdge.java:459), G3.8c, with its helpers
//! `drawLabel` (GraphEdge.java:501) and `drawArrowhead` (GraphEdge.java:521).
//!
//! Paints one edge (or the chain of virtual-node segments that makes up a long edge) and its arrow heads
//! into an `Artist` display list. Highlighting follows Java exactly: the highlighted edge is drawn BOLD,
//! edges of the highlighted group keep their colour, every other edge is LIGHT_GRAY.

use std::f64::consts::PI;

use crate::curve::Curve;
use crate::dot::DotStyle;
use crate::draw::{Artist, PathSeg, Rgb, Shape};
use crate::graph::{Graph, GraphError, GroupId, TextMetrics};

/// Java `Color.LIGHT_GRAY`.
const LIGHT_GRAY: Rgb = (192, 192, 192);
/// Java `GraphEdge.smallFan` = `toRadians(16)`.
const SMALL_FAN: f64 = 16.0 * (PI / 180.0);
/// Java `GraphEdge.bigFan` = `toRadians(32)`.
const BIG_FAN: f64 = 32.0 * (PI / 180.0);

/// Java `(float)` cast of a coordinate, widened back to `f64` (GeneralPath stores floats).
fn f32_round(v: f64) -> f64 {
    v as f32 as f64
}

fn err(msg: &str) -> GraphError {
    GraphError { msg: msg.to_string() }
}

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphEdge.draw(Artist gr, double scale, GraphEdge highEdge, Object highGroup)` for edge `e`.
    /// `high_edge` is the index of the highlighted edge and `high_group` the highlighted group, both `None`
    /// when nothing is highlighted.
    // Java: GraphEdge.draw
    pub fn draw_edge(
        &mut self,
        art: &mut Artist,
        e: usize,
        scale: f64,
        high_edge: Option<usize>,
        high_group: Option<&GroupId>,
    ) -> Result<(), GraphError> {
        let top = self.frame.top;
        let left = self.frame.left;
        art.translate(-left, -top);
        self.set_edge_pen(art, e, scale, high_edge, high_group);
        let (a, b) = (self.edges[e].a, self.edges[e].b);
        if a == b {
            // Java: gr.draw(path) -- the field, not path(), so a missing path is an error here.
            let path = self.edges[e].path.as_ref().ok_or_else(|| err("edge has no path"))?;
            art.draw_curve(path);
        } else {
            // Java: concatenate this path and its connected segments into one curve, then draw it.
            let p = self.chain_path(e)?;
            art.draw_smoothly(&p);
        }
        art.set(DotStyle::Solid, scale);
        art.translate(left, top);
        if high_edge.is_none() && high_group.is_none() && !self.edges[e].label.is_empty() {
            let color = self.edges[e].color;
            self.draw_label(art, e, color, None)?;
        }
        self.draw_arrowhead(art, e, scale, high_edge, high_group)
    }

    /// Java `GraphEdge.drawLabel(Artist gr, Color color, Color erase)`: the label text at the top-left of
    /// the label box, offset by the font's max ascent. The erase box is drawn only for non-self edges.
    // Java: GraphEdge.drawLabel
    pub fn draw_label(&mut self, art: &mut Artist, e: usize, color: Rgb, erase: Option<Rgb>) -> Result<(), GraphError> {
        if self.edges[e].label.is_empty() {
            return Ok(());
        }
        let top = self.frame.top;
        let left = self.frame.left;
        art.translate(-left, -top);
        let lb = self.edges[e].labelbox;
        if let Some(er) = erase {
            if self.edges[e].a != self.edges[e].b {
                art.set_color(er);
                let rect = Shape::Rect {
                    x: f64::from(lb.x),
                    y: f64::from(lb.y),
                    w: f64::from(lb.width),
                    h: f64::from(lb.height),
                };
                art.draw_shape(&rect, true);
            }
        }
        art.set_color(color);
        let ascent = self.metrics.max_ascent();
        art.draw_string(&self.edges[e].label, lb.x, lb.y + ascent);
        art.translate(left, top);
        Ok(())
    }

    /// Java `GraphEdge.draw`'s colour/style selection, which `drawArrowhead` repeats verbatim.
    // Java: GraphEdge.draw (highlight branch)
    fn set_edge_pen(
        &self,
        art: &mut Artist,
        e: usize,
        scale: f64,
        high_edge: Option<usize>,
        high_group: Option<&GroupId>,
    ) {
        let edge = &self.edges[e];
        if high_edge == Some(e) {
            art.set_color(edge.color);
            art.set(DotStyle::Bold, scale);
        } else if (high_edge.is_none() && high_group.is_none()) || high_group == Some(&edge.group) {
            art.set_color(edge.color);
            art.set(edge.style, scale);
        } else {
            art.set_color(LIGHT_GRAY);
            art.set(edge.style, scale);
        }
    }

    /// Java `GraphEdge.path()`: the path, reset first when it is still null.
    fn ensure_path(&mut self, e: usize) {
        if self.edges[e].path.is_none() {
            self.reset_path(e);
        }
    }

    /// Java: `Curve p = null; e = first segment; while (true) { p = p == null ? e.path : p.join(e.path); ... }`.
    /// Walks back through the virtual `ins` chain to the first segment, then forward through `outs`
    /// until a real target node.
    // Java: GraphEdge.draw (the chain loop)
    fn chain_path(&self, e: usize) -> Result<Curve, GraphError> {
        let mut cur = e;
        while self.nodes[self.edges[cur].a].shape.is_none() {
            cur = *self.nodes[self.edges[cur].a].ins.first().ok_or_else(|| err("virtual node has no in-edge"))?;
        }
        let mut p = self.edges[cur].path.clone().ok_or_else(|| err("edge has no path"))?;
        loop {
            let bn = self.edges[cur].b;
            if self.nodes[bn].shape.is_some() {
                break;
            }
            cur = *self.nodes[bn].outs.first().ok_or_else(|| err("virtual node has no out-edge"))?;
            let seg = self.edges[cur].path.as_ref().ok_or_else(|| err("edge has no path"))?;
            p = p.join(seg);
        }
        Ok(p)
    }

    /// Java `GraphEdge.drawArrowhead(Artist gr, double scale, GraphEdge highEdge, Object highGroup)`.
    // Java: GraphEdge.drawArrowhead
    fn draw_arrowhead(
        &mut self,
        art: &mut Artist,
        e0: usize,
        scale: f64,
        high_edge: Option<usize>,
        high_group: Option<&GroupId>,
    ) -> Result<(), GraphError> {
        let tip_length = f64::from(self.metrics.max_ascent_and_descent()) * 0.6;
        let top = self.frame.top;
        let left = self.frame.left;
        // Java: the fan depends on this edge's own style, before any highlight changes it.
        let mut fan = if self.edges[e0].style == DotStyle::Bold { BIG_FAN } else { SMALL_FAN };
        if high_edge == Some(e0) {
            fan = BIG_FAN;
        }
        self.set_edge_pen(art, e0, scale, high_edge, high_group);
        let (fl, ft) = (f64::from(left), f64::from(top));
        let mut e = e0;
        loop {
            let (ea, eb) = (self.edges[e].a, self.edges[e].b);
            let (ahead, bhead) = (self.edges[e].ahead, self.edges[e].bhead);
            let a_shape = self.nodes[ea].shape.is_some();
            let b_shape = self.nodes[eb].shape.is_some();
            if (ahead && a_shape) || (bhead && b_shape) {
                self.ensure_path(e);
                let cv = self.edges[e].path.as_ref().ok_or_else(|| err("edge has no path"))?;
                if ahead && a_shape {
                    // Java: bez = cv.list.get(0); ax,ay = its start; bx,by = its first control point.
                    let bez = cv.list.first().ok_or_else(|| err("empty curve"))?.get();
                    let (ax, ay, bx, by) = (bez.x1, bez.y1, bez.ctrlx1, bez.ctrly1);
                    let t = PI + (ay - by).atan2(ax - bx);
                    let gx1 = ax + tip_length * (t - fan).cos();
                    let gy1 = ay + tip_length * (t - fan).sin();
                    let gx2 = ax + tip_length * (t + fan).cos();
                    let gy2 = ay + tip_length * (t + fan).sin();
                    let segs = vec![
                        PathSeg::Move(f32_round(gx1 - fl), f32_round(gy1 - ft)),
                        PathSeg::Line(f32_round(ax - fl), f32_round(ay - ft)),
                        PathSeg::Line(f32_round(gx2 - fl), f32_round(gy2 - ft)),
                        PathSeg::Close,
                    ];
                    art.draw_shape(&Shape::General(segs), true);
                }
                if bhead && b_shape {
                    // Java: bez = cv.list.get(last); bx,by = its end; ax,ay = its second control point.
                    let bez = cv.list.last().ok_or_else(|| err("empty curve"))?.get();
                    let (bx, by, ax, ay) = (bez.x2, bez.y2, bez.ctrlx2, bez.ctrly2);
                    let t = PI + (by - ay).atan2(bx - ax);
                    let gx1 = bx + tip_length * (t - fan).cos();
                    let gy1 = by + tip_length * (t - fan).sin();
                    let gx2 = bx + tip_length * (t + fan).cos();
                    let gy2 = by + tip_length * (t + fan).sin();
                    let segs = vec![
                        PathSeg::Move(f32_round(gx1 - fl), f32_round(gy1 - ft)),
                        PathSeg::Line(f32_round(bx - fl), f32_round(by - ft)),
                        PathSeg::Line(f32_round(gx2 - fl), f32_round(gy2 - ft)),
                        PathSeg::Close,
                    ];
                    art.draw_shape(&Shape::General(segs), true);
                }
            }
            if b_shape {
                break;
            }
            // Java: e = e.b.outs.get(0)
            e = *self.nodes[eb].outs.first().ok_or_else(|| err("virtual node has no out-edge"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::bounds::Outline;
    use crate::curve::Curve;
    use crate::dot::{DotShape, DotStyle};
    use crate::draw::{Artist, Op, PathSeg};
    use crate::graph::{Graph, SyntheticMetrics};

    /// Node `a` at (0,0) and node `b` at (100,0), both 10x10 boxes; straight edge a -> b labelled `label`.
    fn boxes_with_edge(ahead: bool, bhead: bool, label: &str) -> (Graph<SyntheticMetrics>, usize) {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", &[]);
        let b = g.add_node("b", &[]);
        let square = vec![(-5, -5), (5, -5), (5, 5), (-5, 5)];
        for (n, x) in [(a, 0), (b, 100)] {
            g.nodes[n].shape = Some(DotShape::Box);
            g.nodes[n].bounds.poly = Outline::Points(square.clone());
            g.nodes[n].x = x;
            g.nodes[n].y = 0;
        }
        let e = g.add_edge(a, b, "e", Some(label), None).unwrap();
        g.edges[e].ahead = ahead;
        g.edges[e].bhead = bhead;
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(100.0, 0.0);
        g.edges[e].path = Some(c);
        (g, e)
    }

    fn count_fills(art: &Artist) -> usize {
        art.ops().iter().filter(|o| matches!(o.op, Op::FillPath { .. })).count()
    }

    #[test]
    fn plain_edge_strokes_one_curve_and_no_arrow() {
        let (mut g, e) = boxes_with_edge(false, false, "");
        let mut art = Artist::new(1.0);
        g.draw_edge(&mut art, e, 1.0, None, None).unwrap();
        assert_eq!(count_fills(&art), 0);
        assert!(art.ops().iter().any(|o| matches!(o.op, Op::StrokePath { .. })));
    }

    #[test]
    fn arrow_head_at_target_is_a_filled_triangle_at_the_end() {
        let (mut g, e) = boxes_with_edge(false, true, "");
        let mut art = Artist::new(1.0);
        g.draw_edge(&mut art, e, 1.0, None, None).unwrap();
        assert_eq!(count_fills(&art), 1);
        let tip = art.ops().iter().find_map(|o| match &o.op {
            Op::FillPath { path } => Some(path.clone()),
            _ => None,
        });
        let tip = tip.unwrap();
        // The head's apex is the curve's end point (100, 0) after the chop-free default path.
        assert!(matches!(tip[1], PathSeg::Line(x, _) if (x - 100.0).abs() < 1e-3), "{:?}", tip);
    }

    #[test]
    fn label_is_drawn_at_the_label_box_plus_ascent() {
        let (mut g, e) = boxes_with_edge(false, false, "rel");
        g.edges[e].labelbox.x = 40;
        g.edges[e].labelbox.y = 10;
        let mut art = Artist::new(1.0);
        g.draw_edge(&mut art, e, 1.0, None, None).unwrap();
        let text = art.ops().iter().find_map(|o| match &o.op {
            Op::Text { text, at, .. } => Some((text.clone(), *at)),
            _ => None,
        });
        let (text, at) = text.unwrap();
        assert_eq!(text, "rel");
        assert_eq!(at.0, 40.0);
    }

    #[test]
    fn highlighted_edge_is_bold_and_others_light_gray() {
        let (mut g, e) = boxes_with_edge(false, false, "");
        g.edges[e].style = DotStyle::Solid;
        let mut art = Artist::new(1.0);
        g.draw_edge(&mut art, e, 1.0, Some(e), None).unwrap();
        assert!(art.ops().iter().any(|o| matches!(&o.op, Op::StrokePath { stroke, .. } if stroke.width > 1.0)));
        let mut art2 = Artist::new(1.0);
        g.draw_edge(&mut art2, e, 1.0, Some(e + 99), None).unwrap();
        assert_eq!(art2.ops()[0].color, (192, 192, 192));
    }
}
