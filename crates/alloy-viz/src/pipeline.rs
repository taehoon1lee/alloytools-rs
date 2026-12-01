//! The whole visualizer for one instance, in Java's order: port of the `VizOracle.makeState` /
//! `VizOracle.vizCase` path (instance XML → `model` → `graph` → `layout` → `draw`), as used by the
//! harness (`alloy-rs viz`) and by the desktop app (`gui/`). This module returns typed results only;
//! JSON shaping lives in the caller (`crates/alloy-cli/src/viz_cmd.rs`).
//!
//! Stage semantics (the same as the harness protocol):
//! - `model`: XML read, `StaticInstanceReader`, the theme (default / magic / `thm:` file), the
//!   projection and the projected instance. A failure here leaves every later stage out.
//! - `graph`: `StaticGraphMaker.produce` on a copy of the theme with `applyDefaultVar`.
//! - `layout`: `Graph.layout()` and the DOT export (`Graph.toString()`).
//! - `draw`: `Graph.draw(artist, scale, null, true)` at the default scale.
//!
//! Each stage's result is kept even when a later stage fails, like the harness keeps the sections
//! computed so far. The text metric is a parameter (`TextMetrics`); the harness passes
//! `SyntheticMetrics`, a GUI passes its real font metric.

use std::path::Path;

use crate::draw::{Artist, PaintOp};
use crate::graph::{Graph, TextMetrics};
use crate::instance::AlloyInstance;
use crate::instance_reader::read_instance;
use crate::projection::{make_projection, project_instance, AlloyProjection};
use crate::raw::read_solution;
use crate::solution::build_states;
use crate::static_graph::StaticGraphMaker;
use crate::theme::VizTheme;
use crate::xml::XmlNode;
use crate::AlloyType;

/// Where the instance XML comes from.
pub enum XmlSource<'a> {
    /// `new XMLNode(File)`: read the file (I/O errors are reported like Java's `parseInstance`).
    File(&'a Path),
    /// The XML text itself (the app's in-memory instance).
    Text(&'a str),
}

/// What to show: the `--state`, `--theme` and `--project` choices of the harness.
pub struct CaseOptions<'a> {
    /// Index of the trace state (`<instance>` block) to show.
    pub state: usize,
    /// `default`, `magic` or `thm:<path>`; anything else is an `IllegalArgumentException` at `model`.
    pub theme: &'a str,
    /// Projection types by name, in the order given (Java `VizState.project` per type).
    pub project: &'a [String],
}

/// A failure, with the Java-style exception kind and the stage where Java would throw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseError {
    /// Java exception name (`ErrorFatal`, `IOException`, ...) or `unsupported` for not-yet-ported work.
    pub kind: String,
    pub stage: &'static str,
    pub msg: String,
}

/// `model` stage: the unprojected instance, the theme and the projection.
pub struct ModelStage {
    /// The unprojected instance (`original_types` in the harness protocol).
    pub instance: AlloyInstance,
    /// The theme after `magic` (model level) and the projection choices.
    pub theme: VizTheme,
    /// Projected types (`VizState.projectedTypes`).
    pub projected: Vec<AlloyType>,
    pub projection: AlloyProjection,
    /// The instance after projection (what the graph and the rest of the model section read).
    pub projected_instance: AlloyInstance,
}

/// `draw` stage: the paint ops of `Graph.draw` at `scale` (the graph's default scale).
pub struct DrawStage {
    pub scale: f64,
    pub ops: Vec<PaintOp>,
}

/// `layout` stage: `Graph.layout()` has run on `graph`; `dot` is `Graph.toString()`.
pub struct LayoutStage<M: TextMetrics> {
    pub graph: Graph<M>,
    pub dot: String,
}

/// Everything one case computed. A stage is `Some` only when it completed. `graph` is the graph as
/// `produce` left it (before `layout`, which the harness's `graph` section shows); `layout` holds the
/// laid-out copy. `error` names the first failing stage.
pub struct VizCase<M: TextMetrics> {
    pub model: Option<ModelStage>,
    pub graph: Option<Graph<M>>,
    pub layout: Option<LayoutStage<M>>,
    pub draw: Option<DrawStage>,
    pub error: Option<CaseError>,
}

/// Runs the visualizer for one case. `on_stage` is told each stage name as it starts (`model`,
/// `graph`, `layout`, `draw`), so a caller that catches a panic can report the stage reached.
// Java: VizOracle.makeState, VizOracle.vizCase (harness order of the stages)
pub fn run_case<M: TextMetrics + Clone>(
    src: XmlSource<'_>,
    opts: &CaseOptions<'_>,
    metrics: M,
    on_stage: &mut dyn FnMut(&'static str),
) -> VizCase<M> {
    on_stage("model");
    let mut out = VizCase { model: None, graph: None, layout: None, draw: None, error: None };
    match model_stage(src, opts) {
        Ok(m) => out.model = Some(m),
        Err(e) => {
            out.error = Some(e);
            return out;
        }
    }
    let Some(model) = out.model.as_ref() else {
        return out;
    };

    on_stage("graph");
    // Java: VizGraphPanel -> StaticGraphMaker.produceGraph on the projected instance.
    // Java: produceGraph's `new VizState(view)` copy, whose constructor runs applyDefaultVar
    let mut gtheme = model.theme.clone();
    gtheme.apply_default_var();
    // Java: new Graph(view.getFontSize() / 12.0D)
    let default_scale = f64::from(gtheme.font_size) / 12.0;
    let mut maker = StaticGraphMaker::new(&gtheme, &model.projected_instance, default_scale, metrics);
    maker.produce();
    let produced = maker.into_graph();
    // The `graph` stage is the graph before layout; `layout` below works on a copy of it.
    out.graph = Some(produced.clone());

    on_stage("layout");
    // Java: GraphViewer's constructor calls graph.layout(); the `layout` stage is what it computes.
    let mut graph = produced;
    if let Err(e) = graph.layout() {
        out.error = Some(CaseError { kind: "Exception".into(), stage: "layout", msg: e.to_string() });
        return out;
    }
    let dot = match graph.to_dot() {
        Ok(dot) => dot,
        Err(e) => {
            out.error = Some(CaseError { kind: "Exception".into(), stage: "layout", msg: e.to_string() });
            return out;
        }
    };

    on_stage("draw");
    // Java: GraphViewer.paintComponent at the initial zoom: g2.scale(s, s), then Graph.draw(artist, s, null, true)
    let s = graph.default_scale;
    let mut art = Artist::new(s);
    let drawn = graph.draw(&mut art, s, true);
    out.layout = Some(LayoutStage { graph, dot });
    match drawn {
        Ok(()) => out.draw = Some(DrawStage { scale: s, ops: art.into_ops() }),
        Err(e) => out.error = Some(CaseError { kind: "Exception".into(), stage: "draw", msg: e.msg }),
    }
    out
}

/// The `model` stage (XML read, instance, theme, projection). Java: `StaticInstanceReader.parseInstance`,
/// then `VizOracle.makeState` (theme), then the projection choices of `VizOracle.vizCase`.
fn model_stage(src: XmlSource<'_>, opts: &CaseOptions<'_>) -> Result<ModelStage, CaseError> {
    let model_err = |kind: &str, msg: String| CaseError { kind: kind.into(), stage: "model", msg };
    // Java: StaticInstanceReader.parseInstance(new File(xml), state) reads the XML first;
    // `parseInstance` wraps any IOException (missing file, XML syntax) in an ErrorFatal at stage "model".
    let root = match src {
        XmlSource::File(p) => XmlNode::from_file(p),
        XmlSource::Text(t) => XmlNode::parse(t),
    }
    .map_err(|e| model_err("ErrorFatal", format!("Error reading the XML file: java.io.IOException: {e}")))?;
    let inst = load_instance(&root, opts.state)?;
    // Java: VizOracle.makeState: an unknown theme is an IllegalArgumentException.
    let theme_name = opts.theme;
    if !(theme_name == "default" || theme_name == "magic" || theme_name.starts_with("thm:")) {
        return Err(model_err("IllegalArgumentException", format!("unknown theme {theme_name}")));
    }
    // Java: VizOracle.makeState: a fresh VizState (resetTheme), or loadPaletteXML for `thm:`.
    let mut theme = match theme_name.strip_prefix("thm:") {
        Some(path) => VizTheme::load(&inst.model, path).map_err(|msg| model_err("IOException", msg))?,
        None => VizTheme::reset(&inst.model),
    };
    // Java: VizOracle.makeState for `magic` = resetTheme, then MagicLayout.magic + MagicColor.magic
    // (model-level steps only; graph-level steps are in `static_graph`).
    if theme_name == "magic" {
        crate::magic::magic(&mut theme, &inst.model);
    }
    // Java: VizOracle.vizCase: an unknown projection type is an IllegalArgumentException (stage model).
    let mut wanted: Vec<AlloyType> = Vec::new();
    for name in opts.project {
        match inst.model.type_by_name(name) {
            Some(t) => wanted.push(t.clone()),
            None => {
                return Err(model_err("IllegalArgumentException", format!("projection type not in the model: {name}")));
            }
        }
    }
    // Java: VizGraphPanel/VizGUI projection choices: VizState.project per type (non-top-level / var types
    // silently ignored), then makeProjection on the projected types.
    for t in &wanted {
        theme.project(&inst.model, t);
    }
    let projected = theme.projected_types().to_vec();
    let projection = make_projection(&inst, &projected);
    let projected_instance = project_instance(&inst, &projection);
    Ok(ModelStage { instance: inst, theme, projected, projection, projected_instance })
}

/// Java `A4SolutionReader.read` + `StaticInstanceReader` constructor.
fn load_instance(root: &XmlNode, state: usize) -> Result<AlloyInstance, CaseError> {
    let raw = read_solution(root).map_err(|e| CaseError { kind: e.kind.into(), stage: "model", msg: e.msg })?;
    let states = build_states(&raw).map_err(|e| CaseError { kind: e.kind.into(), stage: "model", msg: e.msg })?;
    if state >= states.len() {
        // Not a Java exception: the `@N` state of the case id does not exist in this XML.
        return Err(CaseError {
            kind: "unsupported".into(),
            stage: "model",
            msg: format!("state {state} out of range ({} states)", states.len()),
        });
    }
    read_instance(&raw, &states, state, raw.header.is_meta)
        .map_err(|e| CaseError { kind: e.kind.into(), stage: "model", msg: e.msg })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::SyntheticMetrics;

    fn opts(project: &[String]) -> CaseOptions<'_> {
        CaseOptions { state: 0, theme: "default", project }
    }

    #[test]
    fn malformed_text_fails_at_model_like_parse_instance() {
        let mut stages = Vec::new();
        let none: Vec<String> = Vec::new();
        let case = run_case(XmlSource::Text("<alloy"), &opts(&none), SyntheticMetrics, &mut |s| stages.push(s));
        let err = case.error.expect("malformed XML must fail");
        assert_eq!(err.kind, "ErrorFatal");
        assert_eq!(err.stage, "model");
        assert!(err.msg.starts_with("Error reading the XML file: java.io.IOException: "), "{}", err.msg);
        assert!(case.model.is_none() && case.graph.is_none() && case.draw.is_none());
        assert_eq!(stages, vec!["model"]);
    }

    #[test]
    fn missing_file_is_reported_at_model() {
        let mut stages = Vec::new();
        let none: Vec<String> = Vec::new();
        let path = std::path::Path::new("definitely/not/a/file.xml");
        let case = run_case(XmlSource::File(path), &opts(&none), SyntheticMetrics, &mut |s| stages.push(s));
        let err = case.error.expect("missing file must fail");
        assert_eq!((err.kind.as_str(), err.stage), ("ErrorFatal", "model"));
        assert!(err.msg.starts_with("Error reading the XML file: java.io.IOException: "));
        assert_eq!(stages, vec!["model"]);
    }
}
