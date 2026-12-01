//! Port of `edu.mit.csail.sdg.alloy4graph.Graph.recalcBound` (Graph.java:775-837) and the fields it sets
//! (`top`, `bottom`, `left`, `totalWidth`, `totalHeight`, Graph.java:80-100).
//!
//! `Frame` is the Java bounding box of the whole graph. `layout()` calls `recalc_bound(true)` at the end;
//! `recalc_bound(false)` only extends the existing box (used by interactive re-layout).
use crate::graph::{Graph, TextMetrics};

/// Java `Graph.top`, `bottom`, `left`, `totalWidth`, `totalHeight` (all `int`, initial 0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub total_width: i32,
    pub total_height: i32,
}

impl<M: TextMetrics> Graph<M> {
    /// Java `Graph.recalcBound(boolean fresh)`. `fresh` resets `top`/`bottom` from the first node of
    /// `nodelist` (`order[0]`); otherwise the existing box is only extended.
    // Java: Graph.recalcBound
    pub fn recalc_bound(&mut self, fresh: bool) {
        if self.order.is_empty() {
            self.frame = Frame { top: 0, bottom: 10, left: 0, total_width: 10, total_height: 10 };
            return;
        }
        // Java `nodes.get(0)` = the head of `nodelist`.
        // Java uses getWidth()/getHeight()/getReserved() (side*2, updown*2), not the `width`/`height`
        // fields: dummy nodes have `width` 10 but getWidth() 30.
        let first = self.order[0];
        if fresh {
            self.frame.top = self.nodes[first].y - self.node_height(first) / 2 - 5;
            self.frame.bottom = self.nodes[first].y + self.node_height(first) / 2 + 5;
        }
        // Find the leftmost and rightmost pixel
        let mut min_x = self.nodes[first].x - self.node_width(first) / 2 - 5;
        let mut max_x = self.nodes[first].x + self.node_width(first) / 2 + self.node_reserved(first) + 5;
        for &id in &self.order {
            let n = &self.nodes[id];
            let min = n.x - self.node_width(id) / 2 - 5;
            if min_x > min {
                min_x = min;
            }
            let max = n.x + self.node_width(id) / 2 + self.node_reserved(id) + 5;
            if max_x < max {
                max_x = max;
            }
        }
        for e in &self.edges {
            if e.labelbox.width > 0 && e.labelbox.height > 0 {
                let x1 = e.labelbox.x;
                let x2 = x1 + e.labelbox.width - 1;
                if min_x > x1 {
                    min_x = x1;
                }
                if max_x < x2 {
                    max_x = x2;
                }
            }
        }
        self.frame.left = min_x - 20;
        self.frame.total_width = max_x - min_x + 20;
        // Find the topmost and bottommost pixel
        for layer in self.layers.iter().rev() {
            for &id in layer {
                let n = &self.nodes[id];
                let ytop = n.y - self.node_height(id) / 2 - 5;
                if self.frame.top > ytop {
                    self.frame.top = ytop;
                }
                let ybottom = n.y + self.node_height(id) / 2 + 5;
                if self.frame.bottom < ybottom {
                    self.frame.bottom = ybottom;
                }
            }
        }
        self.frame.total_height = self.frame.bottom - self.frame.top;
        let mut widest_legend = 0;
        let mut legend_height = 30;
        let ad = self.metrics.max_ascent_and_descent();
        for leg in self.legends.values() {
            // Java: `e.b == null` means the legend is not visible
            let Some(_) = leg.color else { continue };
            let width_of_legend = self.metrics.string_bounds(true, &leg.label).0 as i32;
            if widest_legend < width_of_legend {
                widest_legend = width_of_legend;
            }
            legend_height += ad;
        }
        if widest_legend > 0 {
            self.frame.left -= widest_legend + 10;
            self.frame.total_width += widest_legend * 2 + 10;
            if self.frame.total_height < legend_height {
                self.frame.bottom += legend_height - self.frame.total_height;
                self.frame.total_height = legend_height;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;
    use crate::graph::{Graph, SyntheticMetrics};
    use crate::relation::AlloyRelation;

    fn node_box(g: &mut Graph<SyntheticMetrics>, x: i32, y: i32, w: i32, h: i32) -> usize {
        let n = g.add_node("n", &[]);
        g.nodes[n].x = x;
        g.nodes[n].y = y;
        g.nodes[n].bounds.width = w;
        g.nodes[n].bounds.height = h;
        // Java getWidth()/getHeight() read side/updown (a box has side = w/2, updown = h/2)
        g.nodes[n].bounds.side = w / 2;
        g.nodes[n].bounds.updown = h / 2;
        n
    }

    #[test]
    fn empty_graph_gets_fixed_frame() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        g.recalc_bound(true);
        assert_eq!(g.frame, Frame { top: 0, bottom: 10, left: 0, total_width: 10, total_height: 10 });
    }

    #[test]
    fn one_node_frame_hand_traced() {
        // node 40x20 at (50,10): top = 10-10-5 = -5, bottom = 25, minX = 25, maxX = 75
        let mut g = Graph::new(1.0, SyntheticMetrics);
        node_box(&mut g, 50, 10, 40, 20);
        g.recalc_bound(true);
        assert_eq!(g.frame, Frame { top: -5, bottom: 25, left: 5, total_width: 70, total_height: 30 });
    }

    #[test]
    fn visible_legend_widens_frame_and_hidden_does_not() {
        // legend "ab": synthetic bold width = (7+2) + (7+3) = 19; legendHeight = 30 + 16 = 46
        let mut g = Graph::new(1.0, SyntheticMetrics);
        node_box(&mut g, 50, 10, 40, 20);
        let t = crate::element::AlloyType::new("T", false, false, false, false, false, false, false);
        let k = AlloyRelation::new("k", false, false, false, false, vec![t.clone(), t]).unwrap();
        g.add_legend(&k, "ab", None);
        g.recalc_bound(true);
        assert_eq!(g.frame, Frame { top: -5, bottom: 25, left: 5, total_width: 70, total_height: 30 });
        g.add_legend(&k, "ab", Some((1, 2, 3)));
        g.recalc_bound(true);
        // left -= 29; width += 48; height grows to 46 and bottom moves by 16
        assert_eq!(g.frame, Frame { top: -5, bottom: 41, left: -24, total_width: 118, total_height: 46 });
    }
}
