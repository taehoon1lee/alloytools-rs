//! Port of `edu.mit.csail.sdg.alloy4graph.GraphEdge.layout_arrowHead` (GraphEdge.java:429-450):
//! shorten an edge's curve at each end so the arrow head touches the node outline, found by bisection
//! over `GraphNode::contains` (tolerance 1e-4 in curve parameter `t`).
//! Not wired yet: `Graph.relayout_edges(int)` (Graph.java:942) is the only caller (G3.4b-3c).

#![allow(dead_code)] // no caller until relayout_edges(int) lands (no output change yet)

use crate::graph::{Graph, GraphError, TextMetrics};

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphEdge.layout_arrowHead()` for edge `e`. Java's `path()` resets the path when it is null,
    /// and `chopStart` / `chopEnd` mutate that same curve, so the chops are applied in place.
    // Java: GraphEdge.layout_arrowHead
    pub(crate) fn layout_arrowhead(&mut self, e: usize) -> Result<(), GraphError> {
        // Java: Curve c = path();
        if self.edges[e].path.is_none() {
            self.reset_path(e);
        }
        let (a, b) = (self.edges[e].a, self.edges[e].b);
        let (ahead, bhead) = (self.edges[e].ahead, self.edges[e].bhead);

        // Java: if (ahead() && a.shape() != null) { ... c.chopStart(in); }
        if ahead && self.nodes[a].shape.is_some() {
            let (mut inside, mut outside) = (0.0_f64, 1.0_f64);
            while (outside - inside).abs() > 0.0001 {
                let t = (inside + outside) / 2.0;
                let c = self.path_ref(e)?;
                if self.nodes[a].contains(c.get_x(t), c.get_y(t)) {
                    inside = t;
                } else {
                    outside = t;
                }
            }
            self.path_mut(e)?.chop_start(inside);
        }

        // Java: if (bhead() && b.shape() != null) { double in = 1D, out = (a == b ? 0.5D : 0D); ... c.chopEnd(in); }
        if bhead && self.nodes[b].shape.is_some() {
            let (mut inside, mut outside) = (1.0_f64, if a == b { 0.5_f64 } else { 0.0_f64 });
            while (outside - inside).abs() > 0.0001 {
                let t = (inside + outside) / 2.0;
                let c = self.path_ref(e)?;
                if self.nodes[b].contains(c.get_x(t), c.get_y(t)) {
                    inside = t;
                } else {
                    outside = t;
                }
            }
            self.path_mut(e)?.chop_end(inside);
        }
        Ok(())
    }

    /// The edge's path, which must exist (callers reset it first).
    fn path_ref(&self, e: usize) -> Result<&crate::curve::Curve, GraphError> {
        self.edges[e].path.as_ref().ok_or_else(|| GraphError { msg: "edge has no path".to_string() })
    }

    fn path_mut(&mut self, e: usize) -> Result<&mut crate::curve::Curve, GraphError> {
        self.edges[e].path.as_mut().ok_or_else(|| GraphError { msg: "edge has no path".to_string() })
    }
}

#[cfg(test)]
mod tests {
    use crate::bounds::Outline;
    use crate::curve::Curve;
    use crate::dot::DotShape;
    use crate::graph::{Graph, SyntheticMetrics};

    /// Node `a` at (0,0) and node `b` at (100,0), both 10x10 boxes; straight edge a -> b.
    fn boxes_with_edge(ahead: bool, bhead: bool) -> (Graph<SyntheticMetrics>, usize) {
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
        let e = g.add_edge(a, b, "e", None, None).unwrap();
        g.edges[e].ahead = ahead;
        g.edges[e].bhead = bhead;
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(100.0, 0.0);
        g.edges[e].path = Some(c);
        (g, e)
    }

    #[test]
    fn arrow_head_at_target_chops_the_end_to_the_outline() {
        let (mut g, e) = boxes_with_edge(false, true);
        g.layout_arrowhead(e).unwrap();
        let p = g.edges[e].path.as_ref().unwrap();
        // The box's left side is at x = 95; the curve ends there.
        assert!((p.get_x(1.0) - 95.0).abs() < 0.1, "end x = {}", p.get_x(1.0));
        assert!((p.get_x(0.0) - 0.0).abs() < 1e-9, "start must stay at a's centre");
    }

    #[test]
    fn arrow_head_at_source_chops_the_start_to_the_outline() {
        let (mut g, e) = boxes_with_edge(true, false);
        g.layout_arrowhead(e).unwrap();
        let p = g.edges[e].path.as_ref().unwrap();
        assert!((p.get_x(0.0) - 5.0).abs() < 0.1, "start x = {}", p.get_x(0.0));
        assert!((p.get_x(1.0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn no_arrow_head_leaves_the_path_alone() {
        let (mut g, e) = boxes_with_edge(false, false);
        g.layout_arrowhead(e).unwrap();
        let p = g.edges[e].path.as_ref().unwrap();
        assert!((p.get_x(0.0)).abs() < 1e-9 && (p.get_x(1.0) - 100.0).abs() < 1e-9);
    }
}
