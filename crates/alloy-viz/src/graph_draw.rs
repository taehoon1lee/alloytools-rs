//! Port of `edu.mit.csail.sdg.alloy4graph.Graph.draw` (Graph.java:1029), G3.8d: the painting order of a whole
//! graph and the legend box. Only the unhighlighted call `Graph.draw(gr, scale, null, showLegends)` is ported
//! (what the oracle records); the highlight branch (selection in the GUI) waits for the interactive viewer.

use crate::draw::{Artist, Rgb, Shape};
use crate::graph::{Graph, GraphError, TextMetrics};

/// Java `Color.GRAY`.
const GRAY: Rgb = (128, 128, 128);

impl<M: TextMetrics> Graph<M> {
    /// Java `Graph.draw(Artist gr, double scale, Object highlight, boolean showLegends)` with `highlight == null`.
    // Java: Graph.draw
    pub fn draw(&mut self, art: &mut Artist, scale: f64, show_legends: bool) -> Result<(), GraphError> {
        // Java iterates `nodes` (the node list, which `sortNodes` reorders during layout); that is `order` here.
        let order = self.order.clone();
        if order.is_empty() {
            // Java: the rest of this procedure assumes there is at least one node
            return Ok(());
        }
        let max_ascent = self.metrics.max_ascent();
        // Java: dummy nodes (shape == null) are skipped here because drawing a long edge paints its
        // virtual-node segments too. With no group highlight every edge's group differs from null, so
        // all outs and selfs are painted in node order.
        for &n in &order {
            if self.nodes[n].shape.is_none() {
                continue;
            }
            let outs = self.nodes[n].outs.clone();
            for e in outs {
                self.draw_edge(art, e, scale, None, None)?;
            }
            let selfs = self.nodes[n].selfs.clone();
            for e in selfs {
                self.draw_edge(art, e, scale, None, None)?;
            }
        }
        for &n in &order {
            self.draw_node(art, n, scale, false);
        }
        if !show_legends || self.legends.is_empty() {
            return Ok(());
        }
        // Java: the legend box is sized from every legend that has a colour (hidden ones are skipped).
        let ad = self.metrics.max_ascent_and_descent();
        let legends: Vec<(String, Option<Rgb>)> =
            self.legends.values().map(|l| (l.label.clone(), l.color)).collect();
        let mut y: i32 = 0;
        let mut max_width: i32 = 0;
        for (label, color) in &legends {
            if color.is_none() {
                continue;
            }
            // Java: (int) getBounds(true, label).getWidth()
            let w = self.metrics.string_bounds(true, label).0 as i32;
            if max_width < w {
                max_width = w;
            }
            y += ad;
        }
        if y == 0 {
            // Java: no legends need to be drawn
            return Ok(());
        }
        art.set_color(GRAY);
        art.draw_shape(
            &Shape::RoundRect {
                x: 5.0,
                y: 5.0,
                w: f64::from(max_width + 10),
                h: f64::from(y + 10),
                aw: 5.0,
                ah: 5.0,
            },
            false,
        );
        let mut y: i32 = 10;
        for (label, color) in &legends {
            let Some(color) = *color else {
                continue;
            };
            // Java: groupFound is false (no highlight), so the legend font is always bold
            art.set_font(true);
            art.set_color(color);
            art.draw_string(label, 8, y + max_ascent);
            y += ad;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::Op;
    use crate::element::AlloyType;
    use crate::graph::{Graph, SyntheticMetrics};
    use crate::relation::AlloyRelation;

    fn key() -> AlloyRelation {
        let t = AlloyType::new("T", false, false, false, false, false, false, false);
        AlloyRelation::new("k", false, false, false, false, vec![t.clone(), t]).unwrap()
    }

    #[test]
    fn empty_graph_paints_nothing() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let mut art = Artist::new(1.0);
        g.draw(&mut art, 1.0, true).unwrap();
        assert!(art.ops().is_empty());
    }

    #[test]
    fn legend_box_and_entries_are_painted_when_shown() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        g.add_node("a", &[]);
        g.add_legend(&key(), "rel", Some((1, 2, 3)));
        let mut art = Artist::new(1.0);
        g.draw(&mut art, 1.0, true).unwrap();
        let ops = art.into_ops();
        let last_two: Vec<&Op> = ops[ops.len() - 2..].iter().map(|p| &p.op).collect();
        assert!(matches!(last_two[0], Op::RoundRect { .. }));
        assert!(matches!(last_two[1], Op::Text { text, .. } if text == "rel"));
        // hidden legends (no colour) are not painted, and nothing is painted when legends are off
        let mut g2 = Graph::new(1.0, SyntheticMetrics);
        g2.add_node("a", &[]);
        g2.add_legend(&key(), "rel", None);
        let mut art2 = Artist::new(1.0);
        g2.draw(&mut art2, 1.0, true).unwrap();
        assert!(!art2.ops().iter().any(|p| matches!(p.op, Op::RoundRect { .. } | Op::Text { .. })));
    }
}
