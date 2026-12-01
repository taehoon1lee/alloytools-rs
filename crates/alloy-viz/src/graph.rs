//! Port of the data model of `edu.mit.csail.sdg.alloy4graph.{Graph,GraphNode,GraphEdge}` plus the text
//! metric they read (`Artist.getBounds`, `Artist.getMaxAscentAndDescent`).
//!
//! Index-based arena (TASKS_GUI.md G2.2): `Graph` owns `nodes` and `edges` in Java list order; a node
//! is its index (`GraphNode.pos`), an edge is its index in `Graph.edges`. Java's `outs`/`ins`/`selfs`
//! lists hold edge indices. Layout fields (`side`, `yShift`, `width`, `centerX`, ...) and the
//! `setLayer`/`reverse`/`relayout` machinery are NOT here yet (G3).
//!
//! Java `Object` identities (`uuid`, `group`) are carried as strings (`toString()` in the JSON);
//! a null group becomes a fresh identity (`GroupId::Fresh`), like Java's `new Object()`.

use crate::dot::{DotShape, DotStyle};
use crate::relation::AlloyRelation;

// Java: Artist.getMaxAscent / getMaxDescent in harness mode (SCHEMA_VIZ.md "Synthetic font metric")
/// Text measurement used by the graph. Real GUIs plug in font metrics; `viz --json` uses `SyntheticMetrics`.
pub trait TextMetrics {
    /// Java `Artist.getMaxAscent()`.
    fn max_ascent(&self) -> i32;
    /// Java `Artist.getMaxDescent()`.
    fn max_descent(&self) -> i32;
    /// Java `Artist.getBounds(bold, s)`: `(width, height)` of the string's bounds.
    fn string_bounds(&self, bold: bool, s: &str) -> (f64, f64);
    /// Java `Artist.getMaxAscentAndDescent()`.
    fn max_ascent_and_descent(&self) -> i32 {
        self.max_ascent() + self.max_descent()
    }
}

/// The harness metric of SCHEMA_VIZ.md: ascent 12, descent 4, width = sum over UTF-16 units of
/// `6 + (c % 5)` (plain) or `7 + (c % 5)` (bold); bounds height = ascent + descent.
#[derive(Clone, Copy, Debug, Default)]
pub struct SyntheticMetrics;

impl TextMetrics for SyntheticMetrics {
    fn max_ascent(&self) -> i32 {
        12
    }
    fn max_descent(&self) -> i32 {
        4
    }
    fn string_bounds(&self, bold: bool, s: &str) -> (f64, f64) {
        let base: i64 = if bold { 7 } else { 6 };
        let width: i64 = s.encode_utf16().map(|c| base + (c as i64 % 5)).sum();
        (width as f64, (self.max_ascent() + self.max_descent()) as f64)
    }
}

/// Java `Color` as an RGB triple (`Color.WHITE`, `Color.BLACK`, DotColor's RGB).
pub type Rgb = (u8, u8, u8);

/// Java `Graph.Pair<String,Color>` entry of the legend map.
#[derive(Clone, Debug, PartialEq)]
pub struct Legend {
    pub label: String,
    /// `None` = the legend is kept but hidden (Java `color == null`).
    pub color: Option<Rgb>,
}

/// Identity of an edge group. Java `group` is any object; a null group is a fresh object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupId {
    Named(String),
    Fresh(u32),
}

/// Java `AvailableSpace.Box` as used by `GraphEdge.labelbox` (x, y, width, height in ints).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LabelBox {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Java `GraphNode` (data fields only).
#[derive(Clone, Debug)]
pub struct GraphNode {
    /// Java `GraphNode.pos` = position in `Graph.nodes`.
    pub pos: usize,
    /// Java `uuid` (an `AlloyAtom`, `AlloyTuple` or similar), as its `toString()`.
    pub uuid: String,
    /// Java `labels`; `None` when the constructor got no labels.
    pub labels: Option<Vec<String>>,
    pub font_bold: bool,
    pub color: Rgb,
    pub style: DotStyle,
    /// Java `shape`; `None` for a dummy node (layout step 4 creates them).
    pub shape: Option<DotShape>,
    /// Java `layer` (index into `Graph.layers`).
    pub layer: usize,
    /// Java `outs`: edges leaving this node (not self loops), in insertion order.
    pub outs: Vec<usize>,
    /// Java `ins`: edges entering this node (not self loops), in insertion order.
    pub ins: Vec<usize>,
    /// Java `selfs`: self loops, in insertion order.
    pub selfs: Vec<usize>,
    /// Java `calcBounds()` fields (`bounds.rs`); filled by `Graph::calc_node_bounds`.
    pub bounds: crate::bounds::NodeBounds,
    /// Java `centerX` / `centerY` (set by the layout, `xpos.rs`).
    pub x: i32,
    pub y: i32,
}

impl GraphNode {
    /// Java `GraphNode.contains(x, y)` (GraphNode.java:460): `(x, y)` are absolute; the outline is centred on
    /// the node's `x`/`y`. Java calls `calcBounds()` first when `updown < 0`; here the caller must have run
    /// `Graph::calc_node_bounds` (the layout does).
    pub fn contains(&self, x: f64, y: f64) -> bool {
        if self.shape.is_none() {
            return false;
        }
        crate::outline::outline_contains(&self.bounds.poly, x - self.x as f64, y - self.y as f64)
    }
}

/// Java `GraphEdge` (data fields only).
#[derive(Clone, Debug)]
pub struct GraphEdge {
    /// Java `uuid` (an `AlloyRelation` or `AlloyTuple`), as its `toString()`.
    pub uuid: String,
    pub group: GroupId,
    /// Source node index (`a()`).
    pub a: usize,
    /// Target node index (`b()`).
    pub b: usize,
    pub label: String,
    /// Java `ahead`: arrow head at `a`.
    pub ahead: bool,
    /// Java `bhead`: arrow head at `b` (default true in Java's `GraphEdge(from,to,uuid,label,group)`).
    pub bhead: bool,
    pub color: Rgb,
    pub style: DotStyle,
    pub weight: i32,
    pub labelbox: LabelBox,
    /// Java `path`: `None` until `reset_path` (Java lazily resets it in `path()`).
    pub path: Option<crate::curve::Curve>,
}

/// Java `Graph`, generic over the text metric. `Clone` lets the pipeline keep the pre-layout graph
/// (the harness's `graph` section) next to the laid-out copy.
#[derive(Clone, Debug)]
pub struct Graph<M: TextMetrics> {
    /// Java `defaultScale`.
    pub default_scale: f64,
    /// Node storage indexed by creation id (stable across layout).
    pub nodes: Vec<GraphNode>,
    /// Java `nodelist`: node ids in list order; `GraphNode.pos` is the index here.
    pub order: Vec<usize>,
    /// Java `edgelist` / `edges`.
    pub edges: Vec<GraphEdge>,
    /// Java `layerlist`: node indices per layer.
    pub layers: Vec<Vec<usize>>,
    /// Java `legends` (a `TreeMap` keyed by the relation, ordered by `AlloyRelation.compareTo`).
    pub legends: std::collections::BTreeMap<AlloyRelation, Legend>,
    /// Java `top`/`bottom`/`left`/`totalWidth`/`totalHeight` (`bound.rs`, set by `recalc_bound`).
    pub frame: crate::bound::Frame,
    /// Java `Artist` metric (static in Java; a field here).
    pub metrics: M,
    next_fresh_group: u32,
}

/// Errors of graph construction (Java `IllegalArgumentException`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphError {
    pub msg: String,
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.msg)
    }
}

impl<M: TextMetrics> Graph<M> {
    // Java: Graph(double defaultScale)
    pub fn new(default_scale: f64, metrics: M) -> Self {
        Graph {
            default_scale,
            nodes: Vec::new(),
            order: Vec::new(),
            edges: Vec::new(),
            layers: Vec::new(),
            legends: std::collections::BTreeMap::new(),
            frame: Default::default(),
            metrics,
            next_fresh_group: 0,
        }
    }

    // Java: Graph.addLegend(object, label, color) (`legends.put`, so an existing key is replaced)
    pub fn add_legend(&mut self, key: &AlloyRelation, label: &str, color: Option<Rgb>) {
        self.legends.insert(key.clone(), Legend { label: label.to_string(), color });
    }

    /// Java `new GraphNode(graph, uuid, labels...)`: appended to `nodelist` and to layer 0.
    // Java: GraphNode(Graph, Object, String...)
    pub fn add_node(&mut self, uuid: &str, labels: &[&str]) -> usize {
        let pos = self.nodes.len();
        if self.layers.is_empty() {
            self.layers.push(Vec::new());
        }
        self.layers[0].push(pos);
        self.order.push(pos);
        let labels = if labels.is_empty() {
            None
        } else {
            Some(labels.iter().map(|s| s.to_string()).collect())
        };
        self.nodes.push(GraphNode {
            pos,
            uuid: uuid.to_string(),
            labels,
            font_bold: false,
            color: (255, 255, 255),
            style: DotStyle::Solid,
            shape: Some(DotShape::Box),
            layer: 0,
            outs: Vec::new(),
            ins: Vec::new(),
            selfs: Vec::new(),
            bounds: crate::bounds::NodeBounds::default(),
            x: 0,
            y: 0,
        });
        pos
    }

    /// Java `GraphNode.calcBounds()` for node `node`: self-loop labels come from `selfs` (edge indices).
    // Java: GraphNode.calcBounds
    pub fn calc_node_bounds(&mut self, node: usize) {
        let self_labels: Vec<String> = self.nodes[node].selfs.iter().map(|&e| self.edges[e].label.clone()).collect();
        let mut b = std::mem::take(&mut self.nodes[node].bounds);
        let n = &self.nodes[node];
        crate::bounds::calc_bounds(&mut b, &self.metrics, n.shape, n.font_bold, n.labels.as_deref(), &self_labels);
        self.nodes[node].bounds = b;
    }

    /// Java `GraphNode.addLabel`: empty labels are ignored, others are appended after the existing ones.
    // Java: GraphNode.addLabel
    pub fn add_label(&mut self, node: usize, label: &str) {
        if label.is_empty() {
            return;
        }
        self.nodes[node].labels.get_or_insert_with(Vec::new).push(label.to_string());
    }

    /// Java `new GraphEdge(from, to, uuid, label, group)`: drawArrowHeadOnFrom = false,
    /// drawArrowHeadOnTo = true, style and color = null (defaults).
    // Java: GraphEdge(GraphNode, GraphNode, Object, String, Object)
    pub fn add_edge(
        &mut self,
        from: usize,
        to: usize,
        uuid: &str,
        label: Option<&str>,
        group: Option<&str>,
    ) -> Result<usize, GraphError> {
        self.add_edge_full(from, to, uuid, label, false, true, None, None, group)
    }

    /// Java `GraphEdge(from, to, uuid, label, drawArrowHeadOnFrom, drawArrowHeadOnTo, style, color, group)`.
    #[allow(clippy::too_many_arguments)]
    // Java: GraphEdge.<init>(GraphNode, GraphNode, Object, String, boolean, boolean, DotStyle, Color, Object)
    pub fn add_edge_full(
        &mut self,
        from: usize,
        to: usize,
        uuid: &str,
        label: Option<&str>,
        draw_arrow_head_on_from: bool,
        draw_arrow_head_on_to: bool,
        style: Option<DotStyle>,
        color: Option<Rgb>,
        group: Option<&str>,
    ) -> Result<usize, GraphError> {
        if from >= self.nodes.len() || to >= self.nodes.len() {
            return Err(GraphError { msg: "edge endpoint is not a node of this graph".to_string() });
        }
        let group = match group {
            Some(g) => GroupId::Named(g.to_string()),
            None => {
                let id = self.next_fresh_group;
                self.next_fresh_group += 1;
                GroupId::Fresh(id)
            }
        };
        Ok(self.push_edge(from, to, uuid, label.unwrap_or(""), draw_arrow_head_on_from, draw_arrow_head_on_to, style, color, group))
    }

    /// Java `GraphEdge` constructor body: appends to `outs`/`ins` (or `selfs`) and to `edgelist`.
    /// Endpoints must be valid (checked by the callers).
    // Java: GraphEdge.<init>
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_edge(
        &mut self,
        from: usize,
        to: usize,
        uuid: &str,
        label: &str,
        ahead: bool,
        bhead: bool,
        style: Option<DotStyle>,
        color: Option<Rgb>,
        group: GroupId,
    ) -> usize {
        let idx = self.edges.len();
        if from == to {
            self.nodes[from].selfs.push(idx);
        } else {
            self.nodes[from].outs.push(idx);
            self.nodes[to].ins.push(idx);
        }
        let labelbox = if label.is_empty() {
            LabelBox::default()
        } else {
            // Java: getBounds(false, label) cast to int
            let (w, h) = self.metrics.string_bounds(false, label);
            LabelBox { x: 0, y: 0, width: w as i32, height: h as i32 }
        };
        self.edges.push(GraphEdge {
            uuid: uuid.to_string(),
            group,
            a: from,
            b: to,
            label: label.to_string(),
            ahead,
            bhead,
            color: color.unwrap_or((0, 0, 0)),
            style: style.unwrap_or(DotStyle::Solid),
            weight: 1,
            labelbox,
            path: None,
        });
        idx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_width_matches_schema() {
        // 'a' = 97 -> 6 + 2 = 8 ; 'b' = 98 -> 6 + 3 = 9
        let m = SyntheticMetrics;
        assert_eq!(m.string_bounds(false, "ab"), (17.0, 16.0));
        // bold adds 1 per unit
        assert_eq!(m.string_bounds(true, "ab"), (19.0, 16.0));
        assert_eq!(m.max_ascent_and_descent(), 16);
    }

    #[test]
    fn nodes_and_edges_keep_java_order() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let a = g.add_node("A$0", &["A$0"]);
        let b = g.add_node("B$0", &[]);
        assert_eq!((a, b), (0, 1));
        assert_eq!(g.nodes[1].labels, None);
        assert_eq!(g.layers[0], vec![0, 1]);

        let e0 = g.add_edge(a, b, "r", Some("ab"), Some("r")).unwrap();
        let e1 = g.add_edge(a, a, "r", None, None).unwrap();
        assert_eq!((e0, e1), (0, 1));
        assert_eq!(g.nodes[a].outs, vec![0]);
        assert_eq!(g.nodes[b].ins, vec![0]);
        assert_eq!(g.nodes[a].selfs, vec![1]);
        assert_eq!(g.edges[0].labelbox, LabelBox { x: 0, y: 0, width: 17, height: 16 });
        assert_eq!(g.edges[0].group, GroupId::Named("r".to_string()));
        assert_eq!(g.edges[1].group, GroupId::Fresh(0));
        assert!(!g.edges[0].ahead && g.edges[0].bhead);
        assert_eq!(g.edges[0].weight, 1);
    }

    #[test]
    fn bad_endpoint_is_an_error() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        g.add_node("A", &[]);
        assert!(g.add_edge(0, 5, "r", None, None).is_err());
    }

    #[test]
    fn legend_put_replaces() {
        let mut g = Graph::new(1.0, SyntheticMetrics);
        let t = crate::element::AlloyType::new("T", false, false, false, false, false, false, false);
        let k = AlloyRelation::new("k", false, false, false, false, vec![t.clone(), t]).unwrap();
        g.add_legend(&k, "first", Some((1, 2, 3)));
        g.add_legend(&k, "second", None);
        assert_eq!(g.legends[&k], Legend { label: "second".to_string(), color: None });
    }
}
