//! Port of the edge-path part of `alloy4graph/GraphEdge.java` (`resetPath`, Graph.java:331) and of
//! `Graph.java` `checkUpperCollision` / `checkLowerCollision` (Graph.java:606-688), plus the
//! tail of `Graph.relayout_edges(boolean)` (Graph.java:914-924): reset every edge, then bend the
//! edges that cross nodes. Arrowheads and label positions live in `arrowhead.rs` / `label.rs`.

use crate::curve::Curve;
use crate::bounds::{SELF_LOOP_A, SELF_LOOP_GL, SELF_LOOP_GR};
use crate::avail::AvailableSpace;
use crate::graph::{Graph, GraphError, TextMetrics};

/// Java `Graph.checkUpperCollision` / `checkLowerCollision`: how far an edge must stay from a node.
// Java: local `final int room = 2`
const ROOM: f64 = 2.0;
/// Java: the gap passed to `bendUp` / `bendDown`.
const GAP: f64 = 3.0;

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphEdge.resetPath()`: a straight line from the center of `a` to the center of `b`
    /// (or the loop drawn for a self loop, which also places its label box).
    // Java: GraphEdge.resetPath
    pub(crate) fn reset_path(&mut self, e: usize) {
        let a = self.edges[e].a;
        let b = self.edges[e].b;
        let (ax, ay) = (self.nodes[a].x as f64, self.nodes[a].y as f64);
        if a == b {
            self.reset_self_loop(e, a, ax, ay);
            return;
        }
        // Java: count the parallel edges a->b and this edge's index among them
        let mut i = 0i32;
        let mut n = 0i32;
        for &oe in &self.nodes[a].outs {
            if oe == e {
                i = n;
                n += 1;
            } else if self.edges[oe].b == b {
                n += 1;
            }
        }
        let (cx, cy) = (self.nodes[b].x as f64, self.nodes[b].y as f64);
        let mut bx = (ax + cx) / 2.0;
        let by = (ay + cy) / 2.0;
        let mut path = Curve::new(ax, ay);
        if n > 1 && n % 2 == 1 {
            if i < n / 2 {
                bx -= ((n / 2 - i) * 10) as f64;
            } else if i > n / 2 {
                bx += ((i - n / 2) * 10) as f64;
            }
            path.line_to(bx, by).line_to(cx, cy);
        } else if n > 1 {
            if i < n / 2 {
                bx = bx - ((n / 2 - i) * 10) as f64 + 5.0;
            } else {
                bx = bx + ((i - n / 2) * 10) as f64 + 5.0;
            }
            path.line_to(bx, by).line_to(cx, cy);
        } else {
            path.line_to(cx, cy);
        }
        self.edges[e].path = Some(path);
    }

    /// The self-loop branch of `GraphEdge.resetPath()`: a loop to the right of the node whose
    /// width grows with every earlier self loop of the same node.
    // Java: GraphEdge.resetPath (a == b branch)
    fn reset_self_loop(&mut self, e: usize, a: usize, ax: f64, ay: f64) {
        let side = self.nodes[a].bounds.side;
        let updown = self.nodes[a].bounds.updown;
        let selfs = self.nodes[a].selfs.clone();
        let mut w = 0.0f64;
        for (i, &se) in selfs.iter().enumerate() {
            if i == 0 {
                w = (side + SELF_LOOP_A) as f64;
            } else {
                let prev_label = self.edges[selfs[i - 1]].label.clone();
                let (pw, _) = self.metrics.string_bounds(false, &prev_label);
                w = w + pw + SELF_LOOP_GL as f64 + SELF_LOOP_GR as f64;
            }
            if se != e {
                continue;
            }
            // Java: a.getHeight() / 2D * 0.7D, where getHeight() = updown + updown
            let h = (updown + updown) as f64 / 2.0 * 0.7;
            let k = 0.55238;
            let wa = side as f64;
            let wb = w - wa;
            let mut path = Curve::new(ax, ay);
            path.cubic_to(ax, ay - k * h, ax + wa - k * wa, ay - h, ax + wa, ay - h);
            path.cubic_to(ax + wa + k * wb, ay - h, ax + wa + wb, ay - k * h, ax + wa + wb, ay);
            path.cubic_to(ax + wa + wb, ay + k * h, ax + wa + k * wb, ay + h, ax + wa, ay + h);
            path.cubic_to(ax + wa - k * wa, ay + h, ax, ay + k * h, ax, ay);
            let label = self.edges[e].label.clone();
            let (_, lh) = self.metrics.string_bounds(false, &label);
            self.edges[e].labelbox.x = (ax + w + SELF_LOOP_GL as f64) as i32;
            self.edges[e].labelbox.y = (ay - lh / 2.0) as i32;
            self.edges[e].path = Some(path);
            return;
        }
    }

    /// Java `Graph.checkUpperCollision(top)`: for each edge leaving a node of this layer, bend it
    /// down around the nodes of the same layer it would cut through.
    // Java: Graph.checkUpperCollision
    fn check_upper_collision(&mut self, top: &[usize]) {
        for i in 0..top.len() {
            let a = top[i];
            // Java: `right` is computed from the same expression as `left` (kept as in Java)
            let left = (self.nodes[a].x - self.nodes[a].bounds.side) as f64;
            let right = left;
            for e in self.nodes[a].outs.clone() {
                let b = self.edges[e].b;
                let bx = self.nodes[b].x as f64;
                if bx >= right {
                    // This edge goes from top-left to bottom-right
                    for &c in &top[i + 1..] {
                        let Some((ctop, cleft, cbottom)) = self.top_left_bottom(c) else { continue };
                        self.bend_edge(e, cleft, ctop - ROOM, cbottom + ROOM, false);
                    }
                } else if bx <= left {
                    // This edge goes from top-right to bottom-left
                    for &c in top[..i].iter().rev() {
                        let Some((ctop, cright, cbottom)) = self.top_right_bottom(c) else { continue };
                        self.bend_edge(e, cright, ctop - ROOM, cbottom + ROOM, false);
                    }
                }
            }
        }
    }

    /// Java `Graph.checkLowerCollision(bottom)`: for each edge entering a node of this layer, bend
    /// it up around the nodes of the same layer it would cut through.
    // Java: Graph.checkLowerCollision
    fn check_lower_collision(&mut self, bottom: &[usize]) {
        for i in 0..bottom.len() {
            let b = bottom[i];
            let left = (self.nodes[b].x - self.nodes[b].bounds.side) as f64;
            let right = left;
            for e in self.nodes[b].ins.clone() {
                let a = self.edges[e].a;
                let ax = self.nodes[a].x as f64;
                if ax <= left {
                    // This edge goes from top-left to bottom-right
                    for &c in bottom[..i].iter().rev() {
                        let Some((ctop, cright, cbottom)) = self.top_right_bottom(c) else { continue };
                        self.bend_edge(e, cright, ctop - ROOM, cbottom + ROOM, true);
                    }
                } else if ax >= right {
                    // This edge goes from top-right to bottom-left
                    for &c in &bottom[i + 1..] {
                        let Some((ctop, cleft, cbottom)) = self.top_left_bottom(c) else { continue };
                        self.bend_edge(e, cleft, ctop - ROOM, cbottom + ROOM, true);
                    }
                }
            }
        }
    }

    /// `(top, left, bottom)` of a real node (Java `ctop`, `cleft`, `cbottom`); `None` for a dummy.
    // Java: the `c.shape() == null` skip plus ctop/cleft/cbottom in checkUpper/LowerCollision
    fn top_left_bottom(&self, c: usize) -> Option<(f64, f64, f64)> {
        let n = &self.nodes[c];
        if n.shape.is_none() {
            return None;
        }
        let ctop = (n.y - n.bounds.updown) as f64;
        let cleft = (n.x - n.bounds.side) as f64;
        let cbottom = (n.y + n.bounds.updown) as f64;
        Some((ctop, cleft, cbottom))
    }

    /// `(top, right, bottom)` of a real node; `None` for a dummy.
    // Java: the `c.shape() == null` skip plus ctop/cright/cbottom in checkUpper/LowerCollision
    fn top_right_bottom(&self, c: usize) -> Option<(f64, f64, f64)> {
        let n = &self.nodes[c];
        if n.shape.is_none() {
            return None;
        }
        let ctop = (n.y - n.bounds.updown) as f64;
        let cright = (n.x + n.bounds.side) as f64;
        let cbottom = (n.y + n.bounds.updown) as f64;
        Some((ctop, cright, cbottom))
    }

    /// `e.path().bendDown(x, y1, y2, 3)` (upper pass) or `e.path().bendUp(...)` (lower pass).
    // Java: Curve.bendDown / Curve.bendUp through GraphEdge.path()
    fn bend_edge(&mut self, e: usize, x: f64, y1: f64, y2: f64, up: bool) {
        if let Some(p) = self.edges[e].path.as_mut() {
            if up {
                p.bend_up(x, y1, y2, GAP);
            } else {
                p.bend_down(x, y1, y2, GAP);
            }
        }
    }

    /// The part of `Graph.relayout_edges(boolean)` after the straightening (Graph.java:914-924):
    /// reset every edge to its straight path, then bend edges layer by layer, top down.
    // Java: Graph.relayout_edges (reset + collision loop)
    pub(crate) fn relayout_edges_collide(&mut self) {
        for e in 0..self.edges.len() {
            self.reset_path(e);
        }
        for layer in (1..self.layers.len()).rev() {
            let top = self.layers[layer].clone();
            let bottom = self.layers[layer - 1].clone();
            self.check_upper_collision(&top);
            self.check_lower_collision(&bottom);
            self.check_upper_collision(&top);
        }
    }

    /// `Graph.relayout_edges(true)` (Graph.java:846): straighten, reset and bend every edge, then the
    /// arrowhead and label pass. Used by the first layout (`Graph.layout`).
    // Java: Graph.relayout_edges(boolean) with straighten = true
    pub(crate) fn relayout_edges_straight(&mut self) -> Result<(), GraphError> {
        self.relayout_straighten()?;
        self.relayout_edges_collide();
        self.relayout_arrows_and_labels()
    }

    /// `Graph.relayout_edges(int i)` (Graph.java:942): nodes in layer `i` just moved horizontally, so
    /// re-layout the self loops of layer `i` and the edges between layer `i` and its neighbours.
    // Java: Graph.relayout_edges(int)
    // Only the interactive re-layout calls this (no `layout()` caller), so no output reaches the harness yet.
    #[allow(dead_code)]
    pub(crate) fn relayout_edges_layer(&mut self, i: usize) -> Result<(), GraphError> {
        if self.order.is_empty() {
            return Ok(()); // Java: the rest of the code assumes there is at least one node
        }
        let layer_i = self.layers.get(i).cloned().ok_or_else(|| GraphError {
            msg: format!("layer index {i} out of range"),
        })?;
        for &n in &layer_i {
            for e in self.nodes[n].selfs.clone() {
                self.reset_path(e);
                self.layout_arrowhead(e)?;
            }
        }
        if i > 0 {
            let top = layer_i.clone();
            let bottom = self.layers[i - 1].clone();
            self.reset_outs(&top);
            self.check_upper_collision(&top);
            self.check_lower_collision(&bottom);
            self.check_upper_collision(&top);
        }
        if i + 1 < self.layers.len() {
            let top = self.layers[i + 1].clone();
            let bottom = layer_i.clone();
            self.reset_outs(&top);
            self.check_upper_collision(&top);
            self.check_lower_collision(&bottom);
            self.check_upper_collision(&top);
        }
        self.relayout_arrows_and_labels()
    }

    /// Java: `for (GraphNode n : layer) for (GraphEdge e : n.outs) e.resetPath();`
    // Java: Graph.relayout_edges(int) (the resetPath loops)
    #[allow(dead_code)] // used by `relayout_edges_layer` only
    fn reset_outs(&mut self, layer: &[usize]) {
        for &n in layer {
            for e in self.nodes[n].outs.clone() {
                self.reset_path(e);
            }
        }
    }

    /// The closing loop shared by the `relayout_edges` variants: an `AvailableSpace` of every node box
    /// (`getWidth()` = 2*side, `getHeight()` = 2*updown, `getReserved()` = 0 without self loops), then
    /// `layout_arrowHead` and `repositionLabel` for every edge.
    // Java: Graph.relayout_edges (arrowhead and label pass)
    pub(crate) fn relayout_arrows_and_labels(&mut self) -> Result<(), GraphError> {
        let mut sp = AvailableSpace::new();
        for &n in &self.order {
            let node = &self.nodes[n];
            if node.shape.is_some() {
                let b = &node.bounds;
                let reserved = if node.selfs.is_empty() { 0 } else { b.reserved };
                sp.add(node.x - b.side, node.y - b.updown, b.side + b.side + reserved, b.updown + b.updown);
            }
        }
        for e in 0..self.edges.len() {
            self.layout_arrowhead(e)?;
            self.reposition_label(e, &mut sp)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::{Graph, SyntheticMetrics};

    /// Node at `(x, y)` with a 10x10 box (side 5... here side = updown = 10).
    fn node_at(g: &mut Graph<SyntheticMetrics>, name: &str, x: i32, y: i32) -> usize {
        let n = g.add_node(name, &[]);
        g.nodes[n].x = x;
        g.nodes[n].y = y;
        g.nodes[n].bounds.side = 10;
        g.nodes[n].bounds.updown = 10;
        n
    }

    #[test]
    fn single_edge_is_a_straight_line_between_centers() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = node_at(&mut g, "a", 10, 10);
        let b = node_at(&mut g, "b", 50, 60);
        let e = g.add_edge(a, b, "e", None, None).unwrap();
        g.reset_path(e);
        let p = g.edges[e].path.as_ref().unwrap();
        assert_eq!((p.start_x, p.start_y, p.end_x, p.end_y), (10.0, 10.0, 50.0, 60.0));
        assert_eq!(p.list.len(), 1);
    }

    #[test]
    fn two_parallel_edges_fan_out_by_ten_pixels() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = node_at(&mut g, "a", 0, 0);
        let b = node_at(&mut g, "b", 100, 0);
        let e0 = g.add_edge(a, b, "e0", None, None).unwrap();
        let e1 = g.add_edge(a, b, "e1", None, None).unwrap();
        g.reset_path(e0);
        g.reset_path(e1);
        // Java: n = 2 (even), i = 0 for e0: bx = 50 - (1 - 0) * 10 + 5 = 45; i = 1: 50 + 0 + 5 = 55.
        let first = g.edges[e0].path.as_ref().unwrap().list[0].get();
        assert_eq!((first.x2, first.y2), (45.0, 0.0));
        let first = g.edges[e1].path.as_ref().unwrap().list[0].get();
        assert_eq!((first.x2, first.y2), (55.0, 0.0));
    }

    #[test]
    fn lower_collision_bends_edge_around_a_node_in_the_same_layer() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        // Layer 1: a (top). Layer 0: c (blocker, box spans y 40..60) and b (target).
        let a = node_at(&mut g, "a", 0, 0);
        let c = node_at(&mut g, "c", 50, 50);
        let b = node_at(&mut g, "b", 100, 100);
        g.nodes[a].layer = 1;
        g.nodes[c].layer = 0;
        g.nodes[b].layer = 0;
        g.layers = vec![vec![c, b], vec![a]];
        let e = g.add_edge(a, b, "e", None, None).unwrap();
        g.relayout_edges_collide();
        // The straight line (0,0)-(100,100) crosses c's right side at x = 60, y = 60, inside the
        // span 38..62 (ctop - room .. cbottom + room). bendUp(60, 38, 62, 3) moves the bend to y = 35.
        let p = g.edges[e].path.as_ref().unwrap();
        assert_eq!(p.list.len(), 2);
        let first = p.list[0].get();
        assert_eq!((first.x2, first.y2), (60.0, 35.0));
    }

    #[test]
    fn self_loop_sets_label_box_and_loop_path() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = node_at(&mut g, "a", 100, 100);
        let e = g.add_edge(a, a, "e", Some("x"), None).unwrap();
        g.reset_path(e);
        let p = g.edges[e].path.as_ref().unwrap();
        // The loop returns to the center of the node.
        assert_eq!((p.start_x, p.start_y), (100.0, 100.0));
        assert_eq!((p.end_x, p.end_y), (100.0, 100.0));
        // labelbox.x = (int)(ax + w + 2) with w = side + 40 = 50.
        assert_eq!(g.edges[e].labelbox.x, 152);
    }

    #[test]
    fn relayout_layer_resets_the_edge_and_chops_the_arrow_end() {
        use crate::bounds::Outline;
        use crate::dot::DotShape;
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = node_at(&mut g, "a", 50, 0);
        let b = node_at(&mut g, "b", 50, 100);
        let square = vec![(-5, -5), (5, -5), (5, 5), (-5, 5)];
        for n in [a, b] {
            g.nodes[n].shape = Some(DotShape::Box);
            g.nodes[n].bounds.poly = Outline::Points(square.clone());
            g.nodes[n].bounds.side = 5;
            g.nodes[n].bounds.updown = 5;
        }
        g.nodes[a].layer = 1;
        g.nodes[b].layer = 0;
        g.layers = vec![vec![b], vec![a]];
        g.order = vec![a, b];
        let e = g.add_edge(a, b, "e", None, None).unwrap();
        g.edges[e].bhead = true;
        g.relayout_edges_layer(1).unwrap();
        let p = g.edges[e].path.as_ref().unwrap();
        // Start stays at a's centre; the arrow end is chopped to b's top side at y = 100 - 5.
        assert_eq!((p.start_x, p.start_y), (50.0, 0.0));
        let end_y = p.list.last().unwrap().get().y2;
        assert!((end_y - 95.0).abs() < 0.1, "end y = {end_y}");
        // Layer index past the end is an error, as Java's layer(i) would throw.
        assert!(g.relayout_edges_layer(5).is_err());
    }
}
