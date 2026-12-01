//! Port of `alloy4graph/Graph.java` `relayout_edges(boolean straighten)` (Graph.java:846-918, the
//! straightening part only), with `Graph.free` (Graph.java:689) and the `Line2D`/`Rectangle2D`
//! intersection it uses. The edge-path, arrowhead and label parts come in later subtasks.

use crate::graph::{Graph, GraphError, TextMetrics};

const OUT_LEFT: u8 = 1;
const OUT_TOP: u8 = 2;
const OUT_RIGHT: u8 = 4;
const OUT_BOTTOM: u8 = 8;

/// Java `Rectangle2D.outcode(x, y)` for the rectangle `(rx, ry, rw, rh)`.
// Java: Rectangle2D.outcode
fn outcode(r: (f64, f64, f64, f64), x: f64, y: f64) -> u8 {
    let (rx, ry, rw, rh) = r;
    let mut out = 0;
    if rw <= 0.0 {
        out |= OUT_LEFT | OUT_RIGHT;
    } else if x < rx {
        out |= OUT_LEFT;
    } else if x > rx + rw {
        out |= OUT_RIGHT;
    }
    if rh <= 0.0 {
        out |= OUT_TOP | OUT_BOTTOM;
    } else if y < ry {
        out |= OUT_TOP;
    } else if y > ry + rh {
        out |= OUT_BOTTOM;
    }
    out
}

/// Java `Line2D.intersects(Rectangle2D)`, i.e. `Rectangle2D.intersectsLine(x1, y1, x2, y2)`.
// Java: Rectangle2D.intersectsLine (Line2D.intersects delegates to it)
pub(crate) fn rect_intersects_line(r: (f64, f64, f64, f64), mut x1: f64, mut y1: f64, x2: f64, y2: f64) -> bool {
    let (rx, ry, rw, rh) = r;
    let out2 = outcode(r, x2, y2);
    if out2 == 0 {
        return true;
    }
    loop {
        let out1 = outcode(r, x1, y1);
        if out1 == 0 {
            return true;
        }
        if (out1 & out2) != 0 {
            return false;
        }
        if (out1 & (OUT_LEFT | OUT_RIGHT)) != 0 {
            let mut x = rx;
            if (out1 & OUT_RIGHT) != 0 {
                x += rw;
            }
            y1 += (x - x1) * (y2 - y1) / (x2 - x1);
            x1 = x;
        } else {
            let mut y = ry;
            if (out1 & OUT_BOTTOM) != 0 {
                y += rh;
            }
            x1 += (y - y1) * (x2 - x1) / (y2 - y1);
            y1 = y;
        }
    }
}

impl<M: TextMetrics> Graph<M> {
    /// Java `GraphNode.getBoundingBox(xfluff, yfluff)` as `(x, y, w, h)`.
    // Java: GraphNode.getBoundingBox
    fn bounding_box(&self, n: usize, xfluff: i32, yfluff: i32) -> (f64, f64, f64, f64) {
        let node = &self.nodes[n];
        let side = node.bounds.side;
        let updown = node.bounds.updown;
        (
            (node.x - side - xfluff) as f64,
            (node.y - updown - yfluff) as f64,
            (side + side + xfluff + xfluff) as f64,
            (updown + updown + yfluff + yfluff) as f64,
        )
    }

    /// Java `Graph.free(a, b)`: true if the straight segment between the two nodes misses every
    /// real node strictly between their layers (with a 10-pixel margin).
    // Java: Graph.free
    pub(crate) fn free(&self, a: usize, b: usize) -> bool {
        let (a, b) = if self.nodes[a].layer > self.nodes[b].layer { (b, a) } else { (a, b) };
        let (x1, y1) = (self.nodes[a].x as f64, self.nodes[a].y as f64);
        let (x2, y2) = (self.nodes[b].x as f64, self.nodes[b].y as f64);
        let (la, lb) = (self.nodes[a].layer, self.nodes[b].layer);
        for (i, n) in self.nodes.iter().enumerate() {
            if i != a && i != b && la < n.layer && n.layer < lb && n.shape.is_some() {
                if rect_intersects_line(self.bounding_box(i, 10, 10), x1, y1, x2, y2) {
                    return false;
                }
            }
        }
        true
    }

    /// Java: the first out edge of a virtual node (always present for dummies by construction).
    // Java: GraphNode.outs.get(0)
    fn first_out(&self, n: usize) -> Result<usize, GraphError> {
        self.nodes[n]
            .outs
            .first()
            .copied()
            .ok_or_else(|| GraphError { msg: "virtual node has no outgoing edge".to_string() })
    }

    /// The straightening branch of `Graph.relayout_edges(true)`: move virtual nodes onto their
    /// straight line where that is free, then restore the x order of each layer and keep nodes
    /// from bunching up horizontally.
    // Java: Graph.relayout_edges (straighten branch, Graph.java:848-918)
    pub(crate) fn relayout_straighten(&mut self) -> Result<(), GraphError> {
        // Move single virtual nodes to straighten the line through their neighbours.
        for _ in 0..5 {
            for n in 0..self.nodes.len() {
                if self.nodes[n].shape.is_some() {
                    continue;
                }
                let (Some(&e1), Some(&e2)) = (self.nodes[n].ins.first(), self.nodes[n].outs.first()) else {
                    continue;
                };
                let (ea, eb) = (self.edges[e1].a, self.edges[e2].b);
                if !self.free(ea, eb) {
                    continue;
                }
                let slope = (self.nodes[eb].x - self.nodes[ea].x) as f64 / (self.nodes[eb].y - self.nodes[ea].y) as f64;
                let xx = (self.nodes[n].y - self.nodes[ea].y) as f64 * slope + self.nodes[ea].x as f64;
                self.nodes[n].x = xx as i32;
            }
        }
        // Move the chains of virtual nodes between two real endpoints onto the straight line.
        for e in 0..self.edges.len() {
            let a = self.edges[e].a;
            if self.nodes[a].shape.is_none() || self.nodes[self.edges[e].b].shape.is_some() {
                continue;
            }
            let mut ee = e;
            let b = loop {
                let bn = self.edges[ee].b;
                if self.nodes[bn].shape.is_some() {
                    break bn;
                }
                ee = self.first_out(bn)?;
            };
            if !self.free(a, b) {
                continue;
            }
            let slope = (self.nodes[b].x - self.nodes[a].x) as f64 / (self.nodes[b].y - self.nodes[a].y) as f64;
            let mut ee = e;
            loop {
                let bn = self.edges[ee].b;
                if self.nodes[bn].shape.is_some() {
                    break;
                }
                let xx = (self.nodes[bn].y - self.nodes[a].y) as f64 * slope + self.nodes[a].x as f64;
                self.nodes[bn].x = xx as i32;
                ee = self.first_out(bn)?;
            }
        }
        // Restore the invariant that each layer is ordered by x, then keep nodes apart.
        for i in 0..self.layers.len() {
            let mut layer = std::mem::take(&mut self.layers[i]);
            {
                let nodes = &self.nodes;
                // Java: Collections.sort (stable) with a comparator on x
                layer.sort_by_key(|&n| nodes[n].x);
            }
            self.layers[i] = layer.clone();
            let size = layer.len();
            let mut j = size / 2;
            while j + 1 < size {
                let (a, b) = (layer[j], layer[j + 1]);
                let ax = self.right_edge(a);
                let bx = self.left_edge(b);
                if bx <= ax || bx - ax < 5 {
                    self.nodes[b].x = ax + 5 + self.node_width(b) / 2;
                }
                j += 1;
            }
            let mut j = size / 2;
            while j > 0 && j < size {
                let (a, b) = (layer[j - 1], layer[j]);
                let ax = self.right_edge(a);
                let bx = self.left_edge(b);
                if bx <= ax || bx - ax < 5 {
                    self.nodes[a].x = bx - 5 - self.node_width(a) / 2 - self.node_reserved(a);
                }
                j -= 1;
            }
        }
        Ok(())
    }

    /// Right side used by the bunching test (`a.getX() + a.getWidth()/2 + a.getReserved()` for
    /// real nodes, the centre for virtual nodes).
    // Java: Graph.relayout_edges (ax in the bunching loops)
    fn right_edge(&self, n: usize) -> i32 {
        if self.nodes[n].shape.is_none() {
            self.nodes[n].x
        } else {
            self.nodes[n].x + self.node_width(n) / 2 + self.node_reserved(n)
        }
    }

    /// Left side used by the bunching test (`b.getX() - b.getWidth()/2` for real nodes).
    // Java: Graph.relayout_edges (bx in the bunching loops)
    fn left_edge(&self, n: usize) -> i32 {
        if self.nodes[n].shape.is_none() {
            self.nodes[n].x
        } else {
            self.nodes[n].x - self.node_width(n) / 2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::rect_intersects_line;
    use crate::graph::{Graph, SyntheticMetrics};

    #[test]
    fn line_vs_rectangle() {
        let r = (5.0, 5.0, 1.0, 1.0);
        assert!(rect_intersects_line(r, 0.0, 0.0, 10.0, 10.0));
        assert!(!rect_intersects_line(r, 20.0, 0.0, 30.0, 0.0));
        // horizontal line through the rectangle's left edge
        assert!(rect_intersects_line((5.0, -1.0, 1.0, 2.0), 0.0, 0.0, 10.0, 0.0));
    }

    /// Three nodes on layers 0, 1, 2; the middle one blocks the line only when it sits on it.
    #[test]
    fn free_respects_intermediate_layers() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", &[]);
        let m = g.add_node("m", &[]);
        let b = g.add_node("b", &[]);
        for (n, layer, x) in [(a, 0usize, 0), (m, 1, 0), (b, 2, 0)] {
            g.nodes[n].layer = layer;
            g.nodes[n].x = x;
            g.nodes[n].y = 100 * layer as i32;
            g.nodes[n].bounds.side = 5;
            g.nodes[n].bounds.updown = 5;
        }
        assert!(!g.free(a, b));
        g.nodes[m].x = 100;
        assert!(g.free(a, b));
    }

    /// Two real nodes too close together on one layer: the left one is pushed further left.
    #[test]
    fn bunching_pushes_left_node_away() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("a", &[]);
        let b = g.add_node("b", &[]);
        for (n, x) in [(a, 0), (b, 3)] {
            g.nodes[n].layer = 0;
            g.nodes[n].x = x;
            g.nodes[n].y = 0;
            g.nodes[n].bounds.side = 5;
            g.nodes[n].bounds.updown = 5;
        }
        g.layers = vec![vec![a, b]];
        g.relayout_straighten();
        assert_eq!(g.nodes[a].x, -12);
        assert_eq!(g.nodes[b].x, 3);
    }
}
