//! Port of `edu.mit.csail.sdg.alloy4graph.Graph` layout steps 6-7: the initial X per layer, the layer Y
//! positions and the iterative X refinement (`layout_xAssignment`, with the `des`/`wt`/`Block` helpers
//! from the Marriott et al. paper). Edge re-routing (`relayout_edges`) and `recalcBound` are G3.4.
//!
//! The arena is `Vec<Block>`; Java's `block[]` array holds arena indices (`block[0]` is the sentinel).

use crate::graph::{Graph, TextMetrics};

/// Java `Graph.xJump`.
// Java: Graph.xJump
pub const X_JUMP: i32 = 30;
/// Java `Graph.yJump`.
// Java: Graph.yJump
pub const Y_JUMP: i32 = 60;

/// Java `Graph.Block` (the paper's block structure).
#[derive(Clone, Copy, Debug)]
struct Block {
    first: usize,
    last: usize,
    weight: i32,
    width: f64,
    posn: f64,
    wposn: f64,
}

impl Block {
    /// Java `Block()`: the sentinel block (`posn = -Infinity`).
    // Java: Graph.Block.Block()
    fn sentinel() -> Block {
        Block { first: 0, last: 0, weight: 0, width: 0.0, posn: f64::NEG_INFINITY, wposn: 0.0 }
    }

    /// Java `Block(GraphNode v, int i)`; `width`, `weight` and `des` are computed by the caller.
    // Java: Graph.Block.Block(GraphNode, int)
    fn leaf(i: usize, width_int: i32, des: f64, weight: i32) -> Block {
        let width = width_int as f64;
        let posn = des - (width / 2.0);
        let wposn = weight as f64 * posn;
        Block { first: i, last: i, weight, width, posn, wposn }
    }

    /// Java `Block(Block a, Block b)`: merges two adjacent blocks.
    // Java: Graph.Block.Block(Block, Block)
    fn merge(a: Block, b: Block) -> Block {
        let width = a.width + b.width;
        let wposn = a.wposn + b.wposn - a.width * b.weight as f64;
        let weight = a.weight + b.weight;
        let posn = wposn / weight as f64;
        Block { first: a.first, last: b.last, weight, width, posn, wposn }
    }
}

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphNode.getWidth()` (`side + side`, bounds must be computed).
    // Java: GraphNode.getWidth
    pub(crate) fn node_width(&self, n: usize) -> i32 {
        self.nodes[n].bounds.side + self.nodes[n].bounds.side
    }

    /// Java `GraphNode.getHeight()` (`updown + updown`).
    // Java: GraphNode.getHeight
    pub(crate) fn node_height(&self, n: usize) -> i32 {
        self.nodes[n].bounds.updown + self.nodes[n].bounds.updown
    }

    /// Java `GraphNode.getReserved()`: 0 without self loops.
    // Java: GraphNode.getReserved
    pub(crate) fn node_reserved(&self, n: usize) -> i32 {
        if self.nodes[n].selfs.is_empty() {
            0
        } else {
            self.nodes[n].bounds.reserved
        }
    }

    /// Java `Graph.wt(GraphNode)`: sum of the weights of the in and out edges.
    // Java: Graph.wt
    fn wt(&self, n: usize) -> i32 {
        let node = &self.nodes[n];
        let mut ans = 0;
        for &e in &node.ins {
            ans += self.edges[e].weight;
        }
        for &e in &node.outs {
            ans += self.edges[e].weight;
        }
        ans
    }

    /// Java `Graph.des(GraphNode)`: the desired location from the current X of the neighbours.
    // Java: Graph.des
    fn des(&self, n: usize) -> f64 {
        let wt = self.wt(n);
        if wt == 0 {
            return 0.0; // no in edges and no out edges
        }
        let node = &self.nodes[n];
        let mut ans = 0.0;
        for &e in &node.ins {
            ans += self.edges[e].weight as f64 * self.nodes[self.edges[e].a].x as f64;
        }
        for &e in &node.outs {
            ans += self.edges[e].weight as f64 * self.nodes[self.edges[e].b].x as f64;
        }
        ans / wt as f64
    }

    /// Java `Graph.layer(i)` as a list of node ids (empty when out of range).
    // Java: Graph.layer
    fn layer_nodes(&self, layer: usize) -> Vec<usize> {
        self.layers.get(layer).cloned().unwrap_or_default()
    }

    /// Java `Graph.layout_xAssignment(List<GraphNode> nodes)`: one pass that sets the X of the
    /// nodes of one layer (in list order) with the block-merging method.
    // Java: Graph.layout_xAssignment
    pub(crate) fn layout_x_assignment(&mut self, nodes: &[usize]) {
        let n = nodes.len();
        if n == 0 {
            return;
        }
        let mut arena: Vec<Block> = vec![Block::sentinel()];
        // block[i] (1-based) = arena index of the block that starts or ends at i; block[0] = sentinel.
        let mut block: Vec<usize> = vec![0; n + 1];
        for i in 1..=n {
            let v = nodes[i - 1];
            let leaf = Block::leaf(i, self.node_width(v) + self.node_reserved(v) + X_JUMP, self.des(v), self.wt(v));
            arena.push(leaf);
            let mut b_idx = arena.len() - 1;
            block[i] = b_idx;
            loop {
                let b = arena[b_idx];
                let prev = arena[block[b.first - 1]];
                if !(prev.posn + prev.width > b.posn) {
                    break;
                }
                let merged = Block::merge(prev, b);
                arena.push(merged);
                b_idx = arena.len() - 1;
                block[merged.last] = b_idx;
                block[merged.first] = b_idx;
            }
        }
        let mut i = 1usize;
        loop {
            let b = arena[block[i]];
            let first = nodes[b.first - 1];
            let tmp = b.posn
                + ((self.node_width(first) + self.node_reserved(first) + X_JUMP) as f64) / 2.0;
            // Java `(int) tmp` truncates toward zero; Rust `as` does too (and maps NaN to 0 like Java).
            self.nodes[first].x = tmp as i32;
            i += 1;
            while i <= b.last {
                let v1 = nodes[i - 1];
                let v2 = nodes[i - 2];
                let xsep = (self.node_width(v1) + self.node_reserved(v1) + self.node_width(v2) + self.node_reserved(v2))
                    / 2
                    + X_JUMP;
                self.nodes[v1].x = self.nodes[v2].x + xsep;
                i += 1;
            }
            i = b.last + 1;
            if i > n {
                break;
            }
        }
    }

    /// Java `Graph.layout()` from the initial X positions to the Y positions (`layerPH`, the X
    /// refinement and `n.setY`). Needs `layout_order_and_layers` first; `layers` is its return value.
    /// Returns Java's `layerPH` (height of the tallest node per layer).
    // Java: Graph.layout (layerPH, initial x, 3x layout_xAssignment, y)
    pub fn layout_positions(&mut self, layers: usize) -> Vec<i32> {
        let mut layer_ph = vec![0i32; layers];
        // initial X per layer; layer 0 is the bottom-most layer in Java, computed from the top layer down
        for layer in (0..layers).rev() {
            let mut x: i32 = 5; // so that we're not touching the left edge
            let mut h: i32 = 0;
            for id in self.layer_nodes(layer) {
                let n_height = self.node_height(id);
                let n_width = self.node_width(id);
                self.nodes[id].x = x + n_width / 2;
                if h < n_height {
                    h = n_height;
                }
                x = x + n_width + self.node_reserved(id) + 20;
            }
            layer_ph[layer] = h;
        }
        // refine X three times; only with more than one layer (without edges the nodes would overlap)
        if layers > 1 {
            for _ in 0..3 {
                for layer in 0..layers {
                    let nodes = self.layer_nodes(layer);
                    self.layout_x_assignment(&nodes);
                }
            }
        }
        // Y: start at 5 so that we're not touching the top edge
        let mut py: i32 = 5;
        for layer in (0..layers).rev() {
            let ph = layer_ph[layer];
            for id in self.layer_nodes(layer) {
                self.nodes[id].y = py + ph / 2;
            }
            py = py + ph + Y_JUMP;
        }
        layer_ph
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::{Graph, SyntheticMetrics};

    /// Two nodes of side 10 (width 20, no self loops) with fixed neighbours.
    fn sized(g: &mut Graph<SyntheticMetrics>, n: usize) {
        for id in 0..n {
            g.nodes[id].bounds.side = 10;
            g.nodes[id].bounds.updown = 5;
        }
    }

    /// Fixed neighbours at x = 0 and x = 40 (weight 1 each), two nodes in one layer:
    /// the blocks overlap, merge into one block at posn -30 and give x = -5 and 45.
    // Java trace: layout_xAssignment with block merging (hand-computed from the Java code)
    #[test]
    fn overlapping_neighbours_merge_into_one_block() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let p = g.add_node("P", &["P"]);
        let q = g.add_node("Q", &["Q"]);
        let a = g.add_node("A", &["A"]);
        let b = g.add_node("B", &["B"]);
        g.add_edge(p, a, "pa", None, Some("pa")).unwrap();
        g.add_edge(q, b, "qb", None, Some("qb")).unwrap();
        sized(&mut g, 4);
        g.nodes[p].x = 0;
        g.nodes[q].x = 40;
        g.layout_x_assignment(&[a, b]);
        assert_eq!(g.nodes[a].x, -5);
        assert_eq!(g.nodes[b].x, 45);
    }

    /// A single node between a fixed neighbour at x = 100 lands exactly on it.
    #[test]
    fn single_node_follows_its_neighbour() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let p = g.add_node("P", &["P"]);
        let a = g.add_node("A", &["A"]);
        g.add_edge(p, a, "pa", None, Some("pa")).unwrap();
        sized(&mut g, 2);
        g.nodes[p].x = 100;
        g.layout_x_assignment(&[a]);
        assert_eq!(g.nodes[a].x, 100);
    }

    #[test]
    fn one_layer_positions_and_y() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A", &["A"]);
        let b = g.add_node("B", &["B"]);
        sized(&mut g, 2);
        g.layers = vec![vec![a, b]];
        let ph = g.layout_positions(1);
        // a: 5 + 20/2 = 15; next x = 5 + 20 + 0 + 20 = 45, so b: 45 + 20/2 = 55
        assert_eq!(g.nodes[a].x, 15);
        assert_eq!(g.nodes[b].x, 5 + 20 + 20 + 10);
        assert_eq!(ph, vec![10]);
        assert_eq!(g.nodes[a].y, 5 + 5);
    }
}
