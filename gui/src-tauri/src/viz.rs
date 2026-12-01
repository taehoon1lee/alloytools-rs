//! The graph view: `alloy_viz::pipeline` (crates/alloy-viz/src/pipeline.rs, judged by harness/check_viz.py) on the
//! last instance, with a text metric measured in the webview. Paint ops are serialized exactly like the harness
//! `draw` section (harness/SCHEMA_VIZ.md), which gui/src/drawSvg.ts renders 1:1.
//!
//! Java counterpart: VizGUI → VizGraphPanel → StaticGraphMaker → GraphViewer.paintComponent at its initial zoom.

use crate::backend::ErrorDto;
use alloy_viz::draw::{Op, PaintOp, PathSeg, Stroke};
use alloy_viz::graph::TextMetrics;
use alloy_viz::pipeline::{run_case, CaseOptions, XmlSource};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// Font measurements taken by the webview (gui/src/metrics.ts) for the font the SVG renders with.
#[derive(Deserialize, Clone, Debug)]
pub struct MetricsDto {
    pub ascent: f64,
    pub descent: f64,
    /// advance width per character (one-character strings), plain and bold
    pub plain: HashMap<String, f64>,
    pub bold: HashMap<String, f64>,
    /// width used for characters that were not measured
    pub fallback_plain: f64,
    pub fallback_bold: f64,
}

struct Table {
    ascent: i32,
    descent: i32,
    plain: HashMap<char, f64>,
    bold: HashMap<char, f64>,
    fallback_plain: f64,
    fallback_bold: f64,
}

/// `alloy_viz::graph::TextMetrics` over a measured width table (Java `Artist.getBounds` = string advance; kerning
/// is ignored, as the table is per character).
#[derive(Clone)]
pub struct WebMetrics(Arc<Table>);

impl WebMetrics {
    pub fn from_dto(d: &MetricsDto) -> WebMetrics {
        let table = |m: &HashMap<String, f64>| {
            m.iter().filter_map(|(k, v)| {
                let mut cs = k.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) if v.is_finite() && *v >= 0.0 => Some((c, *v)),
                    _ => None,
                }
            })
            .collect::<HashMap<char, f64>>()
        };
        WebMetrics(Arc::new(Table {
            ascent: d.ascent.ceil().max(1.0) as i32,
            descent: d.descent.ceil().max(0.0) as i32,
            plain: table(&d.plain),
            bold: table(&d.bold),
            fallback_plain: d.fallback_plain.max(1.0),
            fallback_bold: d.fallback_bold.max(1.0),
        }))
    }

    /// Used until the webview has sent its measurements: roughly a 12 px sans-serif font.
    pub fn fallback() -> WebMetrics {
        WebMetrics(Arc::new(Table {
            ascent: 12,
            descent: 4,
            plain: HashMap::new(),
            bold: HashMap::new(),
            fallback_plain: 7.0,
            fallback_bold: 8.0,
        }))
    }
}

impl TextMetrics for WebMetrics {
    fn max_ascent(&self) -> i32 {
        self.0.ascent
    }
    fn max_descent(&self) -> i32 {
        self.0.descent
    }
    fn string_bounds(&self, bold: bool, s: &str) -> (f64, f64) {
        let (table, fallback) =
            if bold { (&self.0.bold, self.0.fallback_bold) } else { (&self.0.plain, self.0.fallback_plain) };
        let width = s.chars().map(|c| table.get(&c).copied().unwrap_or(fallback)).sum();
        (width, f64::from(self.0.ascent + self.0.descent))
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct VizDto {
    /// drawing size in device pixels (layout frame × scale)
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    /// paint ops, shaped like the harness `draw` section
    pub ops: Vec<Value>,
    /// types the projection menu offers (Java VizState.canProject, non-builtin, with atoms)
    pub projectable: Vec<String>,
    /// types actually projected (a theme or Magic Layout may add some)
    pub projected: Vec<String>,
    pub error: Option<ErrorDto>,
}

/// Runs the visualizer on one state of an instance XML (as SimpleGUI writes it, `--gui-macros`).
pub fn visualize(xml: &str, state: usize, theme: &str, project: &[String], metrics: WebMetrics) -> VizDto {
    let opts = CaseOptions { state, theme, project };
    let case = run_case(XmlSource::Text(xml), &opts, metrics, &mut |_| {});
    let mut out =
        VizDto { width: 0.0, height: 0.0, scale: 1.0, ops: Vec::new(), projectable: Vec::new(), projected: Vec::new(), error: None };
    if let Some(m) = &case.model {
        let model = &m.instance.model;
        out.projectable = model
            .types()
            .iter()
            .filter(|t| !t.is_builtin && alloy_viz::projection::can_project(model, t) && !m.instance.type2atoms(t).is_empty())
            .map(|t| t.name().to_string())
            .collect();
        out.projected = m.projected.iter().map(|t| t.name().to_string()).collect();
    }
    match (&case.layout, &case.draw) {
        (Some(layout), Some(draw)) => {
            out.scale = draw.scale;
            out.width = f64::from(layout.graph.frame.total_width) * draw.scale;
            out.height = f64::from(layout.graph.frame.total_height) * draw.scale;
            out.ops = draw.ops.iter().map(draw_op_json).collect();
        }
        _ => {
            let (stage, msg) = case.error.as_ref().map(|e| (e.stage, e.msg.clone())).unwrap_or(("draw", "no drawing".into()));
            out.error = Some(ErrorDto { kind: "error".into(), msg: format!("visualizer ({stage}): {msg}"), file: String::new(), line: -1, col: -1 });
        }
    }
    out
}

/// One paint call in the harness `draw` shape (same as crates/alloy-cli/src/viz_cmd.rs `draw_op_json`).
fn draw_op_json(p: &PaintOp) -> Value {
    let (r, g, b) = p.color;
    let color = format!("#{r:02x}{g:02x}{b:02x}");
    let stroke_json = |st: &Stroke| {
        json!({
            "width": f64::from(st.width),
            "cap": st.cap,
            "join": st.join,
            "miter": f64::from(st.miter),
            "dash": st.dash.as_ref().map(|d| d.iter().map(|x| f64::from(*x)).collect::<Vec<f64>>()),
            "phase": f64::from(st.phase),
        })
    };
    let path_json = |path: &[PathSeg]| -> Vec<Value> {
        path.iter()
            .map(|seg| match *seg {
                PathSeg::Move(x, y) => json!(["M", x, y]),
                PathSeg::Line(x, y) => json!(["L", x, y]),
                PathSeg::Quad(x1, y1, x, y) => json!(["Q", x1, y1, x, y]),
                PathSeg::Cubic(x1, y1, x2, y2, x, y) => json!(["C", x1, y1, x2, y2, x, y]),
                PathSeg::Close => json!(["Z"]),
            })
            .collect()
    };
    match &p.op {
        Op::StrokePath { path, stroke } => json!({"op": "stroke_path", "color": color, "stroke": stroke_json(stroke), "path": path_json(path)}),
        Op::FillPath { path } => json!({"op": "fill_path", "color": color, "path": path_json(path)}),
        Op::Rect { bx, stroke } => json!({"op": "rect", "color": color, "box": bx, "stroke": stroke_json(stroke)}),
        Op::FillRect { bx } => json!({"op": "fill_rect", "color": color, "box": bx}),
        Op::RoundRect { bx, arc, stroke } => json!({"op": "round_rect", "color": color, "box": bx, "arc": arc, "stroke": stroke_json(stroke)}),
        Op::FillRoundRect { bx, arc } => json!({"op": "fill_round_rect", "color": color, "box": bx, "arc": arc}),
        Op::Line { from, to, stroke } => json!({"op": "line", "color": color, "from": [from.0, from.1], "to": [to.0, to.1], "stroke": stroke_json(stroke)}),
        Op::Arc { bx, start, extent, stroke } => json!({"op": "arc", "color": color, "box": bx, "start": start, "extent": extent, "stroke": stroke_json(stroke)}),
        Op::FillArc { bx, start, extent } => json!({"op": "fill_arc", "color": color, "box": bx, "start": start, "extent": extent}),
        Op::Text { text, at, bold, size } => json!({"op": "text", "color": color, "text": text, "at": [at.0, at.1], "bold": bold, "size": size}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn input(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../harness/viz/inputs").join(name)).unwrap()
    }

    #[test]
    fn visualizes_an_instance_with_the_measured_metric() {
        let xml = input("extra__book__appendixA__addressBook1__0.xml");
        let narrow = visualize(&xml, 0, "default", &[], WebMetrics::fallback());
        assert_eq!(narrow.error.as_ref().map(|e| e.msg.clone()), None);
        assert!(narrow.ops.iter().any(|o| o["op"] == "text"), "labels are drawn");
        assert!(narrow.width > 0.0 && narrow.height > 0.0);
        // wider glyphs give wider nodes: the metric reaches the layout
        let mut d = MetricsDto { ascent: 12.0, descent: 4.0, plain: HashMap::new(), bold: HashMap::new(), fallback_plain: 14.0, fallback_bold: 16.0 };
        d.plain.insert("B".into(), 30.0);
        let wide = visualize(&xml, 0, "default", &[], WebMetrics::from_dto(&d));
        assert!(wide.width > narrow.width, "{} > {}", wide.width, narrow.width);
    }

    #[test]
    fn themes_projection_and_errors() {
        let xml = input("extra__book__appendixA__addressBook1__0.xml");
        let base = visualize(&xml, 0, "default", &[], WebMetrics::fallback());
        assert!(!base.projectable.is_empty());
        let t = base.projectable[0].clone();
        let proj = visualize(&xml, 0, "default", std::slice::from_ref(&t), WebMetrics::fallback());
        assert_eq!(proj.projected, vec![t]);
        let magic = visualize(&xml, 0, "magic", &[], WebMetrics::fallback());
        assert!(magic.error.is_none());
        let bad = visualize("<alloy><instance", 0, "default", &[], WebMetrics::fallback());
        assert!(bad.error.unwrap().msg.starts_with("visualizer (model)"));
    }
}
