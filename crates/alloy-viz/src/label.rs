//! Port of `edu.mit.csail.sdg.alloy4graph.GraphEdge.repositionLabel` (GraphEdge.java:385-426):
//! put an edge's label box beside its curve, at the first spot that `AvailableSpace` still allows.
//! Not wired yet: `Graph.relayout_edges(int)` (Graph.java:942) also needs `layout_arrowHead` (G3.4c).

#![allow(dead_code)] // no caller until relayout_edges(int) lands (no output change yet)

use crate::avail::AvailableSpace;
use crate::curve::Curve;
use crate::dot::DotStyle;
use crate::graph::{Graph, GraphError, TextMetrics};

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphEdge.repositionLabel(AvailableSpace sp)` for edge `e`.
    // Java: GraphEdge.repositionLabel
    pub(crate) fn reposition_label(&mut self, e: usize, sp: &mut AvailableSpace) -> Result<(), GraphError> {
        let (ea, eb) = (self.edges[e].a, self.edges[e].b);
        // Java: labels on self-edges are already placed by resetPath()
        if self.edges[e].label.is_empty() || ea == eb {
            return Ok(());
        }
        // Java: if the line is bold, shift the label right a little
        let gap: f64 = if self.edges[e].style == DotStyle::Bold { 4.0 } else { 2.0 };
        let mut failed = false;
        let mut p = self.path_of(e)?.clone();
        // Java: walk through dummy nodes (shape == null) backwards along the in-edge, then forwards along out-edges
        let mut na = ea;
        while self.nodes[na].shape.is_none() {
            let ein = self.first_edge(na, true)?;
            na = self.edges[ein].a;
            p = self.path_of(ein)?.join(&p);
        }
        let mut nb = eb;
        while self.nodes[nb].shape.is_none() {
            let eout = self.first_edge(nb, false)?;
            nb = self.edges[eout].b;
            p = p.join(self.path_of(eout)?);
        }
        let lb = self.edges[e].labelbox;
        let (lw, lh) = (lb.width, lb.height);
        let mut t = 0.5_f64;
        loop {
            if t >= 1.0 {
                failed = true;
                t = 0.7;
            }
            let x1 = p.get_x(t);
            let y = p.get_y(t);
            let x2 = p.get_x_at_y(y + lh as f64, t, 1.0, x1);
            let x = (if x1 < x2 { x2 + gap } else { x1 + gap }) as i32;
            let yi = y as i32;
            if failed || sp.ok(x, yi, lw, lh) {
                self.edges[e].labelbox.x = x;
                self.edges[e].labelbox.y = yi;
                sp.add(x, yi, lw, lh);
                return Ok(());
            }
            let t2 = 1.0 - t;
            let x1 = p.get_x(t2);
            let y = p.get_y(t2);
            let x2 = p.get_x_at_y(y + lh as f64, t2, 1.0, x1);
            let x = (if x1 < x2 { x2 + gap } else { x1 + gap }) as i32;
            let yi = y as i32;
            if sp.ok(x, yi, lw, lh) {
                self.edges[e].labelbox.x = x;
                self.edges[e].labelbox.y = yi;
                sp.add(x, yi, lw, lh);
                return Ok(());
            }
            t += 0.05;
        }
    }

    /// Java `GraphEdge.path()`: the edge's curve; Java would throw NPE before layout, so an
    /// unset path is an error here.
    fn path_of(&self, e: usize) -> Result<&Curve, GraphError> {
        self.edges[e].path.as_ref().ok_or_else(|| GraphError { msg: "edge has no path".to_string() })
    }

    /// Java `a.ins.get(0)` / `b.outs.get(0)` on a dummy node.
    fn first_edge(&self, n: usize, incoming: bool) -> Result<usize, GraphError> {
        let list = if incoming { &self.nodes[n].ins } else { &self.nodes[n].outs };
        list.first().copied().ok_or_else(|| GraphError { msg: "dummy node without edge".to_string() })
    }
}

#[cfg(test)]
mod tests {
    use crate::avail::AvailableSpace;
    use crate::curve::Curve;
    use crate::dot::DotStyle;
    use crate::graph::{Graph, LabelBox, SyntheticMetrics};

    /// Edge from (0,0) to (100,0), label box 10x5.
    fn horizontal_labelled(style: DotStyle) -> (Graph<SyntheticMetrics>, usize) {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", &[]);
        let b = g.add_node("b", &[]);
        g.nodes[a].bounds.side = 10;
        g.nodes[a].bounds.updown = 10;
        g.nodes[b].bounds.side = 10;
        g.nodes[b].bounds.updown = 10;
        let e = g.add_edge(a, b, "e", None, None).unwrap();
        let mut c = Curve::new(0.0, 0.0);
        c.line_to(100.0, 0.0);
        g.edges[e].path = Some(c);
        g.edges[e].label = "x".to_string();
        g.edges[e].style = style;
        g.edges[e].labelbox = LabelBox { x: 0, y: 0, width: 10, height: 5 };
        (g, e)
    }

    #[test]
    fn label_sits_just_right_of_the_curve_midpoint() {
        let (mut g, e) = horizontal_labelled(DotStyle::Solid);
        let mut sp = AvailableSpace::new();
        g.reposition_label(e, &mut sp).unwrap();
        // Java: makeline bends the segment (ctrl points at 0.3/0.6), so t = 0.5 gives x1 = 46.25; no crossing, x2 = x1; x = (int)(46.25 + 2) = 48, y = 0.
        assert_eq!((g.edges[e].labelbox.x, g.edges[e].labelbox.y), (48, 0));
        assert!(!sp.ok(48, 0, 10, 5));
    }

    #[test]
    fn bold_edges_use_a_gap_of_four() {
        let (mut g, e) = horizontal_labelled(DotStyle::Bold);
        let mut sp = AvailableSpace::new();
        g.reposition_label(e, &mut sp).unwrap();
        assert_eq!(g.edges[e].labelbox.x, 50);
    }

    #[test]
    fn empty_label_is_left_alone() {
        let (mut g, e) = horizontal_labelled(DotStyle::Solid);
        g.edges[e].label.clear();
        let mut sp = AvailableSpace::new();
        g.reposition_label(e, &mut sp).unwrap();
        assert_eq!((g.edges[e].labelbox.x, g.edges[e].labelbox.y), (0, 0));
    }
}
