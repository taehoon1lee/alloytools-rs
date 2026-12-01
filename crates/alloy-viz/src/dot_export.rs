//! Port of `edu.mit.csail.sdg.alloy4graph.Graph.toString` / `Graph.esc` / `GraphNode.toString` /
//! `GraphEdge.toString`: the DOT text that "Export to DOT" writes and that SCHEMA_VIZ.md calls `layout.dot`.
//! The string constants were checked against the 6.2.0 jar (`javap -c -p`), which matches the master source here.

use crate::dot::DotStyle;
use crate::graph::{Graph, GraphEdge, GraphError, GraphNode, Rgb, TextMetrics};

/// Java `Integer.toHexString(color.getRGB() & 0xFFFFFF)` left-padded to six digits.
// Java: GraphNode.toString / GraphEdge.toString (hex colour)
fn hex6(c: Rgb) -> String {
    let packed = ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | (c.2 as u32);
    format!("{:06x}", packed)
}

/// Java `Graph.esc(String)`: prefix every `"` with a backslash.
// Java: Graph.esc
pub fn esc(name: &str) -> String {
    if !name.contains('"') {
        return name.to_string();
    }
    let mut out = String::with_capacity(name.len() + 4);
    for c in name.chars() {
        if c == '"' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

// Java: GraphNode.toString
fn node_to_dot(n: &GraphNode) -> String {
    let shape = match n.shape {
        None => return String::new(), // virtual node
        Some(s) => s,
    };
    let rgb = hex6(n.color);
    let text = if n.color == (255, 0, 0) || n.color == (0, 0, 255) || n.color == (0, 0, 0) { "FFFFFF" } else { "000000" };
    let mut out = String::new();
    out.push_str(&format!("\"N{}\" [", n.pos));
    out.push_str("uuid=\"");
    out.push_str(&esc(&n.uuid));
    out.push_str("\", label=\"");
    let mut first = true;
    if let Some(labels) = &n.labels {
        for label in labels {
            if !label.is_empty() {
                if !first {
                    out.push_str("\\n");
                }
                out.push_str(&esc(label));
                first = false;
            }
        }
    }
    out.push_str(&format!("\", color=\"#{}\"", rgb));
    out.push_str(&format!(", fontcolor = \"#{}\"", text));
    out.push_str(&format!(", shape = \"{}\"", shape.dot_text()));
    out.push_str(&format!(", style = \"filled, {}\"", n.style.dot_text()));
    out.push_str("]\n");
    out
}

// Java: GraphEdge.toString. `b.outs.get(0).b` walks through virtual nodes; an empty `outs` is the Java
// IndexOutOfBoundsException, reported as an error.
fn edge_to_dot<M: TextMetrics>(g: &Graph<M>, e: &GraphEdge) -> Result<String, GraphError> {
    if g.nodes[e.a].shape.is_none() {
        return Ok(String::new()); // virtual edge
    }
    let mut b = e.b;
    while g.nodes[b].shape.is_none() {
        let first_out = *g.nodes[b]
            .outs
            .first()
            .ok_or_else(|| GraphError { msg: "virtual node has no outgoing edge".to_string() })?;
        b = g.edges[first_out].b;
    }
    let color = hex6(e.color);
    let dir = if e.ahead && e.bhead {
        "both"
    } else if e.bhead {
        "forward"
    } else {
        "back"
    };
    let style: DotStyle = e.style;
    let mut out = String::new();
    out.push_str(&format!("\"N{}\"", g.nodes[e.a].pos));
    out.push_str(" -> ");
    out.push_str(&format!("\"N{}\"", g.nodes[b].pos));
    out.push_str(" [");
    out.push_str(&format!("uuid = \"{}\"", esc(&e.uuid)));
    out.push_str(&format!(", color = \"#{}\"", color));
    out.push_str(&format!(", fontcolor = \"#{}\"", color));
    out.push_str(&format!(", style = \"{}\"", style.dot_text()));
    out.push_str(&format!(", label = \"{}\"", esc(&e.label)));
    out.push_str(&format!(", dir = \"{}\"", dir));
    out.push_str(&format!(", weight = \"{}\"", e.weight));
    out.push_str("]\n");
    Ok(out)
}

impl<M: TextMetrics> Graph<M> {
    /// Java `Graph.toString()`: edges in `edgelist` order, then nodes in `nodelist` order.
    // Java: Graph.toString
    pub fn to_dot(&self) -> Result<String, GraphError> {
        let mut sb = String::from(
            "digraph \"graph\" {\ngraph [fontsize=12]\nnode [fontsize=12]\nedge [fontsize=12]\nrankdir=TB;\n",
        );
        for e in &self.edges {
            sb.push_str(&edge_to_dot(self, e)?);
        }
        for &n in &self.order {
            sb.push_str(&node_to_dot(&self.nodes[n]));
        }
        sb.push_str("}\n");
        Ok(sb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::SyntheticMetrics;

    #[test]
    fn esc_quotes_only() {
        assert_eq!(esc("plain"), "plain");
        assert_eq!(esc("a\"b"), "a\\\"b");
    }

    #[test]
    fn hex_is_padded_lowercase() {
        assert_eq!(hex6((0, 0, 0)), "000000");
        assert_eq!(hex6((255, 0, 16)), "ff0010");
    }

    #[test]
    fn header_and_plain_edge() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A$0", &[]);
        let b = g.add_node("B$0", &[]);
        g.add_edge(a, b, "<A$0, B$0>", Some("f"), Some("r")).unwrap();
        let dot = g.to_dot().unwrap();
        assert!(dot.starts_with("digraph \"graph\" {\ngraph [fontsize=12]\nnode [fontsize=12]\nedge [fontsize=12]\nrankdir=TB;\n"));
        assert!(dot.contains("\"N0\" -> \"N1\" [uuid = \"<A$0, B$0>\""));
        assert!(dot.contains(", label = \"f\", dir = \"forward\", weight = \""));
        assert!(dot.ends_with("}\n"));
    }

    #[test]
    fn virtual_node_has_no_text() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A$0", &[]);
        let b = g.add_node("B$0", &[]);
        g.add_edge(a, b, "x", None, None).unwrap();
        g.nodes[a].shape = None; // a virtual source: the edge and the node both print nothing
        let dot = g.to_dot().unwrap();
        assert!(!dot.contains("\"N0\""));
        assert!(dot.contains("\"N1\" ["));
    }
}
