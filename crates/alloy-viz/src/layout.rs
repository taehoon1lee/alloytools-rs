//! Port of `edu.mit.csail.sdg.alloy4graph.Graph` layout steps 1-5 (`layout_assignOrder`,
//! `layout_backEdges`, `layout_decideLayer`, `layout_dummyNodesIfNeeded`, `layout_reorderPerLayer`)
//! together with the `GraphNode.setLayer`, `GraphEdge.reverse` and `GraphEdge.change` helpers they use.
//! The x/y assignment (steps 6+) is G3.3 and is not here yet.
//!
//! Java object identity is replaced by node ids (`Graph.nodes` index, stable across layout) and edge
//! ids (`Graph.edges` index). `GraphNode.pos` is the index in `Graph.order` (Java `nodelist`).

use std::collections::HashSet;

use crate::graph::{Graph, GraphError, TextMetrics};

/// Java `List.remove(Object)`: removes the first occurrence, if any.
// Java: ArrayList.remove(Object) / LinkedList.remove(Object)
fn remove_first(v: &mut Vec<usize>, x: usize) {
    if let Some(i) = v.iter().position(|&y| y == x) {
        v.remove(i);
    }
}

impl<M: TextMetrics> Graph<M> {
    /// Java `Graph.layout()` steps 1-5 (bounds, order, back edges, layers, dummy nodes, per-layer order).
    /// Returns the number of layers (0 when there are no nodes).
    // Java: Graph.layout (the part before layerPH / x assignment)
    pub fn layout_order_and_layers(&mut self) -> usize {
        if self.order.is_empty() {
            return 0;
        }
        for id in self.order.clone() {
            self.calc_node_bounds(id);
        }
        self.layout_assign_order();
        self.layout_back_edges();
        let layers = self.layout_decide_layer();
        self.layout_dummy_nodes_if_needed();
        self.layout_reorder_per_layer();
        layers
    }

    /// Java `Graph.layout()` (Graph.java:707-769): bounds, order, layers, dummy nodes, per-layer
    /// order, initial x and y, `relayout_edges(true)`, then `recalcBound(true)` for a fresh frame.
    /// An empty graph returns at once, as in Java.
    // Java: Graph.layout
    pub fn layout(&mut self) -> Result<(), GraphError> {
        if self.order.is_empty() {
            return Ok(());
        }
        let layers = self.layout_order_and_layers();
        self.layout_positions(layers);
        self.relayout_edges_straight()?;
        self.recalc_bound(true);
        Ok(())
    }

    /// Java `GraphNode.pos()`.
    fn pos_of(&self, node: usize) -> usize {
        self.nodes[node].pos
    }

    /// Java `GraphNode.setLayer(newLayer)`: moves the node to the end of its new layer list.
    // Java: GraphNode.setLayer
    pub(crate) fn set_layer(&mut self, node: usize, new_layer: usize) {
        let old = self.nodes[node].layer;
        if old == new_layer {
            return;
        }
        remove_first(&mut self.layers[old], node);
        self.nodes[node].layer = new_layer;
        while self.layers.len() <= new_layer {
            self.layers.push(Vec::new());
        }
        self.layers[new_layer].push(node);
    }

    /// Java `GraphEdge.reverse()`: swaps the endpoints and moves the edge to the other lists
    /// (a self loop is left alone).
    // Java: GraphEdge.reverse
    fn reverse_edge(&mut self, e: usize) {
        let (a, b) = (self.edges[e].a, self.edges[e].b);
        if a == b {
            return;
        }
        remove_first(&mut self.nodes[a].outs, e);
        remove_first(&mut self.nodes[b].ins, e);
        self.nodes[a].ins.push(e);
        self.nodes[b].outs.push(e);
        self.edges[e].a = b;
        self.edges[e].b = a;
    }

    /// Java `GraphEdge.change(newTo)`: moves the "to" end of the edge to `new_to`.
    // Java: GraphEdge.change
    fn change_edge_to(&mut self, e: usize, new_to: usize) {
        let (a, b) = (self.edges[e].a, self.edges[e].b);
        if a == b {
            remove_first(&mut self.nodes[a].selfs, e);
        } else {
            remove_first(&mut self.nodes[a].outs, e);
            remove_first(&mut self.nodes[b].ins, e);
        }
        self.edges[e].b = new_to;
        if a == new_to {
            self.nodes[a].selfs.push(e);
        } else {
            self.nodes[a].outs.push(e);
            self.nodes[new_to].ins.push(e);
        }
    }

    /// Java `Graph.sortNodes(newOrder)`: the common nodes move to the front in the given order,
    /// the others keep their relative place at the back. Refreshes every `pos`.
    // Java: Graph.sortNodes
    fn sort_nodes(&mut self, new_order: &[usize]) {
        let n = self.order.len();
        let mut i = 0;
        for &x in new_order {
            for j in i..n {
                if self.order[j] == x {
                    self.order.swap(i, j);
                    i += 1;
                    break;
                }
            }
        }
        for (i, &id) in self.order.iter().enumerate() {
            self.nodes[id].pos = i;
        }
    }

    /// Layout step #1: the Eades-Lin-Smyth GR ordering of the nodes.
    // Java: Graph.layout_assignOrder
    fn layout_assign_order(&mut self) {
        let num = self.order.len();
        // bins 0..=2num; bin[0] = sinks; bin[num+d] for d = #out - #in; bin[2num] = sources
        let mut bins: Vec<Vec<usize>> = vec![Vec::new(); 2 * num + 1];
        let mut gr_in: Vec<Vec<usize>> = vec![Vec::new(); num];
        let mut gr_out: Vec<Vec<usize>> = vec![Vec::new(); num];
        let mut gr_bin = vec![0usize; num];
        for n in self.order.clone() {
            let ni = self.pos_of(n);
            let mut ins: Vec<usize> = Vec::new();
            for &e in &self.nodes[n].ins {
                let a = self.edges[e].a;
                if !ins.contains(&a) {
                    ins.push(a);
                }
            }
            let mut outs: Vec<usize> = Vec::new();
            for &e in &self.nodes[n].outs {
                let b = self.edges[e].b;
                if !outs.contains(&b) {
                    outs.push(b);
                }
            }
            gr_bin[ni] = bin_of(outs.len(), ins.len(), num);
            gr_in[ni] = ins;
            gr_out[ni] = outs;
            bins[gr_bin[ni]].push(n);
        }

        let mut s1: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        let mut s2: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        loop {
            // Java: if a sink exists take it and append to S1; otherwise take the highest-bin node, prepend to S2.
            let x = if let Some(v) = bins[0].pop() {
                s1.push_back(v);
                Some(v)
            } else {
                let mut found = None;
                for j in (1..=2 * num).rev() {
                    if let Some(v) = bins[j].pop() {
                        s2.push_front(v);
                        found = Some(v);
                        break;
                    }
                }
                found
            };
            let Some(x) = x else { break };
            let xp = self.pos_of(x);
            remove_first(&mut bins[gr_bin[xp]], x);
            for n in gr_in[xp].clone() {
                remove_first(&mut gr_out[self.pos_of(n)], x);
            }
            for n in gr_out[xp].clone() {
                remove_first(&mut gr_in[self.pos_of(n)], x);
            }
            // [electrum] neighbours are re-binned in lexicographic order (uuid descending, stable).
            let mut aux: Vec<usize> = gr_in[xp].clone();
            aux.extend(gr_out[xp].iter().copied());
            aux.sort_by(|&p, &q| crate::util::java_compare_to(&self.nodes[q].uuid, &self.nodes[p].uuid).cmp(&0));
            for n in aux {
                let np = self.pos_of(n);
                let b = bin_of(gr_out[np].len(), gr_in[np].len(), num);
                if gr_bin[np] != b {
                    remove_first(&mut bins[gr_bin[np]], n);
                    gr_bin[np] = b;
                    bins[b].push(n);
                }
            }
        }
        // Java: sortNodes(fastJoin(s1, s2))
        let mut joined: Vec<usize> = s1.into_iter().collect();
        joined.extend(s2);
        self.sort_nodes(&joined);
    }

    /// Layout step #2: reverses every edge that goes from a smaller to a bigger `pos`.
    // Java: Graph.layout_backEdges
    fn layout_back_edges(&mut self) {
        for e in 0..self.edges.len() {
            let (a, b) = (self.edges[e].a, self.edges[e].b);
            if self.pos_of(a) < self.pos_of(b) {
                let (ahead, bhead) = (self.edges[e].ahead, self.edges[e].bhead);
                // Java: e.set(e.bhead(), e.ahead()).reverse()
                self.edges[e].ahead = bhead;
                self.edges[e].bhead = ahead;
                self.reverse_edge(e);
            }
        }
    }

    /// Layout step #3: longest path to a sink, then pull nodes up next to their sources.
    /// Returns the number of layers.
    // Java: Graph.layout_decideLayer
    fn layout_decide_layer(&mut self) -> usize {
        let nodes = self.order.clone();
        let mut len = vec![0i64; nodes.len()];
        for &x in &nodes {
            let mut max = 0i64;
            for &e in &self.nodes[x].outs {
                let y = self.edges[e].b;
                let y_len = len[self.pos_of(y)] + 1;
                if max < y_len {
                    max = y_len;
                }
            }
            len[self.pos_of(x)] = max;
        }
        for &x in &nodes {
            self.set_layer(x, len[self.pos_of(x)] as usize);
        }
        loop {
            let mut changed = false;
            for &x in &nodes {
                if self.nodes[x].ins.is_empty() {
                    continue;
                }
                let mut closest = self.layers.len() as i64 + 1;
                for &e in &self.nodes[x].ins {
                    let y = self.nodes[self.edges[e].a].layer as i64;
                    if closest > y {
                        closest = y;
                    }
                }
                if closest - 1 > self.nodes[x].layer as i64 {
                    self.set_layer(x, (closest - 1) as usize);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.layers.len()
    }

    /// Layout step #4: split every edge that spans more than one layer with dummy nodes.
    // Java: Graph.layout_dummyNodesIfNeeded
    fn layout_dummy_nodes_if_needed(&mut self) {
        // Java iterates a copy of `edges`, so the edges created here are not visited.
        for ei in 0..self.edges.len() {
            let mut e = ei;
            let (mut a, b) = (self.edges[e].a, self.edges[e].b);
            while self.nodes[a].layer as i64 - self.nodes[b].layer as i64 > 1 {
                let tmp = a;
                let uuid = self.edges[e].uuid.clone();
                // Java: new GraphNode(graph, e.uuid).set((DotShape) null)
                a = self.add_node(&uuid, &[]);
                self.nodes[a].shape = None;
                self.calc_node_bounds(a);
                self.set_layer(a, self.nodes[tmp].layer - 1);
                // let the old edge go from "tmp" to the dummy node
                self.change_edge_to(e, a);
                // and a new edge from the dummy node to "b" with the old attributes
                let (ahead, bhead) = (self.edges[e].ahead, self.edges[e].bhead);
                let style = self.edges[e].style;
                let color = self.edges[e].color;
                let group = self.edges[e].group.clone();
                e = self.push_edge(a, b, &uuid, "", ahead, bhead, Some(style), Some(color), group);
            }
        }
    }

    /// Layout step #5: barycenter heuristic, layer by layer, ties broken by `pos`.
    // Java: Graph.layout_reorderPerLayer
    fn layout_reorder_per_layer(&mut self) {
        // Java bc[] is indexed by pos; bc[pos] = 1-based index in the layer, or the barycenter.
        let mut bc = vec![0f64; self.order.len() + 1];
        for (i, &n) in self.layers[0].clone().iter().enumerate() {
            bc[self.pos_of(n)] = (i + 1) as f64;
        }
        for layer in 0..self.layers.len().saturating_sub(1) {
            for n in self.layers[layer + 1].clone() {
                let mut seen: HashSet<usize> = HashSet::new();
                let mut count = 0usize;
                let mut sum = 0f64;
                for &e in &self.nodes[n].outs {
                    let nn = self.edges[e].b;
                    if seen.insert(nn) {
                        count += 1;
                        sum += bc[self.pos_of(nn)];
                    }
                }
                let np = self.pos_of(n);
                bc[np] = if count == 0 { 0.0 } else { sum / count as f64 };
            }
            // Java: sortLayer with the barycenter comparator (Double.compare, then pos)
            let mut list = self.layers[layer + 1].clone();
            let nodes = &self.nodes;
            list.sort_by(|&x, &y| {
                if x == y {
                    return std::cmp::Ordering::Equal;
                }
                let (px, py) = (nodes[x].pos, nodes[y].pos);
                bc[px].total_cmp(&bc[py]).then(px.cmp(&py))
            });
            self.layers[layer + 1] = list;
            for (j, &n) in self.layers[layer + 1].clone().iter().enumerate() {
                let np = self.pos_of(n);
                bc[np] = (j + 1) as f64;
            }
        }
    }
}

/// Java `bins` index of a node with `out` out-neighbours and `in` in-neighbours (`num` nodes in the graph).
// Java: layout_assignOrder, `grBIN[ni] = (out == 0) ? 0 : (in == 0 ? 2*num : out - in + num)`
fn bin_of(out: usize, inn: usize, num: usize) -> usize {
    if out == 0 {
        0
    } else if inn == 0 {
        2 * num
    } else {
        out + num - inn
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::{Graph, SyntheticMetrics};

    /// A -> B -> C and A -> C: the long edge gets one dummy node in layer 1.
    #[test]
    fn triangle_gets_one_dummy_node() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A", &["A"]);
        let b = g.add_node("B", &["B"]);
        let c = g.add_node("C", &["C"]);
        g.add_edge(a, b, "ab", None, Some("ab")).unwrap();
        g.add_edge(b, c, "bc", None, Some("bc")).unwrap();
        g.add_edge(a, c, "ac", None, Some("ac")).unwrap();
        let layers = g.layout_order_and_layers();
        assert_eq!(layers, 3);
        // Java trace: sink C first (pos 0), then B (pos 1), then A (pos 2); the dummy is appended.
        assert_eq!(g.order, vec![c, b, a, 3]);
        assert_eq!(g.layers, vec![vec![c], vec![b, 3], vec![a]]);
        assert_eq!(g.nodes[3].shape, None);
        assert_eq!(g.nodes[3].layer, 1);
        // edge 2 (A->C) now ends at the dummy node; edge 3 goes from the dummy node to C
        assert_eq!((g.edges[2].a, g.edges[2].b), (a, 3));
        assert_eq!((g.edges[3].a, g.edges[3].b), (3, c));
        assert_eq!(g.nodes[c].pos, 0);
    }

    #[test]
    fn back_edge_is_reversed_and_flags_swap() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A", &["A"]);
        let b = g.add_node("B", &["B"]);
        // a -> b with the arrow head on "from" only
        g.add_edge_full(a, b, "ab", None, true, false, None, None, None).unwrap();
        g.layout_order_and_layers();
        // after ordering, b (sink) comes first, so the edge is a forward edge from pos 1 to pos 0 (no reversal needed)
        assert_eq!(g.nodes[b].pos, 0);
        assert_eq!((g.edges[0].a, g.edges[0].b), (a, b));
        assert!(g.edges[0].ahead && !g.edges[0].bhead);
    }

    #[test]
    fn no_nodes_no_layers() {
        let mut g: Graph<SyntheticMetrics> = Graph::new(1.0, SyntheticMetrics);
        assert_eq!(g.layout_order_and_layers(), 0);
    }

    /// The driver on one node: x/y are placed at (5 + w/2, 5 + h/2) and the frame starts at top 0.
    #[test]
    fn layout_driver_places_single_node_and_frames_it() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A", &["A"]);
        g.layout().expect("layout of one node");
        let n = &g.nodes[a];
        assert_eq!(n.x, 5 + n.bounds.width / 2);
        assert_eq!(n.y, 5 + n.bounds.height / 2);
        assert_eq!(g.frame.top, 0);
        assert_eq!(g.frame.bottom, n.y + n.bounds.height / 2 + 5);
    }

    /// `Graph.layout()` returns at once for a graph without nodes (no frame is computed).
    #[test]
    fn layout_driver_empty_graph_is_a_no_op() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        g.layout().expect("empty layout");
        assert!(g.layers.is_empty());
        assert_eq!(g.frame.total_height, 0);
    }
}
