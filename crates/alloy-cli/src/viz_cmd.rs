//! `alloy-rs viz` — visualizer harness entry point (see harness/SCHEMA_VIZ.md).
//!
//!   alloy-rs viz --json --xml F [--state N] [--theme default|magic|thm:PATH] [--project T1,T2] [--case ID]
//!                [--repeat K]
//!
//! Prints exactly ONE JSON document (schema 1 of the viz protocol) on stdout and exits 0
//! (exit 2 = malformed command line). The document has the same shape as the Java oracle's:
//! `model` (projected AlloyModel/AlloyInstance), `graph` (StaticGraphMaker output) and
//! `layout` (Graph.layout() coordinates + DOT text), computed with the synthetic font metric.
//!
//! This file is a thin wrapper: keep the protocol stable. The visualizer itself (port of
//! `edu.mit.csail.sdg.alloy4viz` / `alloy4graph`) lives in the `alloy-viz` crate; this file only
//! reads the arguments, calls the pipeline in the Java order and serializes the sections.
//!
//! `--repeat K` (K >= 1) also times K more runs of the pipeline (after 2 untimed ones; no serialization) and adds
//! `perf: {reps, ms, stage_ms{model,graph,layout,draw}}` (medians, ms) — the harness perf level
//! (`check_viz.py --perf`, TASKS_GUI G5.5) compares it with the Java oracle's `--perf` timings.

use serde_json::{json, Map, Value};

const VIZ_STACK: usize = 1024 * 1024 * 1024; // same as `exec`: recursive ports must not overflow
const TOOL: &str = concat!("alloy-rs-", env!("CARGO_PKG_VERSION"));

/// The Java stage being computed (`model` / `graph` / `layout`), read by the panic fallback so a
/// crash reports the stage it reached.
static STAGE: std::sync::Mutex<&'static str> = std::sync::Mutex::new("model");

fn set_stage(stage: &'static str) {
    if let Ok(mut g) = STAGE.lock() {
        *g = stage;
    }
}

fn stage() -> &'static str {
    STAGE.lock().map(|g| *g).unwrap_or("model")
}

pub struct VizArgs {
    /// Informational label echoed as `case` (the harness does not pass it).
    pub case: String,
    pub xml: String,
    pub state: usize,
    /// `default`, `magic` or `thm:<path>`; anything else is reported like Java does (error at stage `model`).
    pub theme: String,
    pub project: Vec<String>,
    /// `--repeat K`: time K extra pipeline runs (0 = no `perf` section).
    pub repeat: usize,
}

/// Result of one case: the levels computed so far, plus the error that stopped the pipeline (if any).
pub struct CaseOutput {
    /// Any prefix of `model`, `graph`, `layout` (in that order).
    pub sections: Map<String, Value>,
    /// `(kind, stage, msg)`; `kind == "unsupported"` marks not-yet-ported functionality.
    pub error: Option<(String, String, String)>,
}

fn usage() -> ! {
    eprintln!(
        "usage: alloy-rs viz --json --xml F [--state N] [--theme default|magic|thm:PATH] [--project T1,T2] [--case ID] [--repeat K]"
    );
    std::process::exit(2)
}

/// Java `String.split(",")`: trailing empty items are removed (leading and inner ones are kept).
fn java_split_comma(v: &str) -> Vec<String> {
    let mut parts: Vec<String> = v.split(',').map(str::to_string).collect();
    while parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    parts
}

fn parse_args() -> VizArgs {
    let mut it = std::env::args().skip(2);
    let mut a = VizArgs {
        case: String::new(),
        xml: String::new(),
        state: 0,
        theme: "default".into(),
        project: Vec::new(),
        repeat: 0,
    };
    while let Some(s) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| usage());
        match s.as_str() {
            "--json" => {}
            "--case" => a.case = val(),
            "--xml" => a.xml = val(),
            "--state" => a.state = val().parse().unwrap_or_else(|_| usage()),
            "--theme" => a.theme = val(),
            "--repeat" => a.repeat = val().parse().unwrap_or_else(|_| usage()),
            "--project" => {
                let v = val();
                a.project = if v == "-" || v.is_empty() { Vec::new() } else { java_split_comma(&v) };
            }
            _ => usage(),
        }
    }
    if a.xml.is_empty() {
        usage();
    }
    if a.case.is_empty() {
        a.case = a.xml.clone();
    }
    a
}

/// Computes the `model` / `graph` / `layout` / `draw` sections in Java's order through
/// `alloy_viz::pipeline` and serializes them. On failure keep the sections already computed and
/// report `(kind, stage, msg)` where Java would throw.
fn run_case(a: &VizArgs) -> CaseOutput {
    set_stage("model");
    let opts = alloy_viz::pipeline::CaseOptions { state: a.state, theme: &a.theme, project: &a.project };
    let case = alloy_viz::pipeline::run_case(
        alloy_viz::pipeline::XmlSource::File(std::path::Path::new(&a.xml)),
        &opts,
        alloy_viz::graph::SyntheticMetrics,
        &mut set_stage,
    );
    let mut out = CaseOutput { sections: Map::new(), error: None };
    if let Some(m) = &case.model {
        out.sections.insert("model".into(), model_section(m));
    }
    if let Some(g) = &case.graph {
        out.sections.insert("graph".into(), graph_section(g));
    }
    if let Some(l) = &case.layout {
        out.sections.insert("layout".into(), layout_section(&l.graph, &l.dot));
    }
    if let Some(d) = &case.draw {
        let ops: Vec<Value> = d.ops.iter().map(draw_op_json).collect();
        out.sections.insert("draw".into(), json!({"scale": d.scale, "ops": ops}));
    }
    out.error = case.error.map(|e| (e.kind, e.stage.into(), e.msg));
    out
}

/// One paint call of the `draw` section (SCHEMA_VIZ.md): `op`, `color`, then the op's own fields.
fn draw_op_json(p: &alloy_viz::draw::PaintOp) -> Value {
    use alloy_viz::draw::{Op, PathSeg, Stroke};
    let (r, g, b) = p.color;
    let color = format!("#{:02x}{:02x}{:02x}", r, g, b);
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
        Op::StrokePath { path, stroke } => {
            json!({"op": "stroke_path", "color": color, "stroke": stroke_json(stroke), "path": path_json(path)})
        }
        Op::FillPath { path } => json!({"op": "fill_path", "color": color, "path": path_json(path)}),
        Op::Rect { bx, stroke } => {
            json!({"op": "rect", "color": color, "box": bx, "stroke": stroke_json(stroke)})
        }
        Op::FillRect { bx } => json!({"op": "fill_rect", "color": color, "box": bx}),
        Op::RoundRect { bx, arc, stroke } => {
            json!({"op": "round_rect", "color": color, "box": bx, "arc": arc, "stroke": stroke_json(stroke)})
        }
        Op::FillRoundRect { bx, arc } => {
            json!({"op": "fill_round_rect", "color": color, "box": bx, "arc": arc})
        }
        Op::Line { from, to, stroke } => {
            json!({"op": "line", "color": color, "from": [from.0, from.1], "to": [to.0, to.1], "stroke": stroke_json(stroke)})
        }
        Op::Arc { bx, start, extent, stroke } => {
            json!({"op": "arc", "color": color, "box": bx, "start": start, "extent": extent, "stroke": stroke_json(stroke)})
        }
        Op::FillArc { bx, start, extent } => {
            json!({"op": "fill_arc", "color": color, "box": bx, "start": start, "extent": extent})
        }
        Op::Text { text, at, bold, size } => {
            json!({"op": "text", "color": color, "text": text, "at": [at.0, at.1], "bold": bold, "size": size})
        }
    }
}

/// The `layout` section of SCHEMA_VIZ.md: `Graph.layout()` coordinates, layers, edge curves, label
/// boxes and `Graph.toString()` (the DOT export).
fn layout_section(g: &alloy_viz::graph::Graph<alloy_viz::graph::SyntheticMetrics>, dot: &str) -> Value {
    let nodes: Vec<Value> = g
        .order
        .iter()
        .map(|&id| {
            let n = &g.nodes[id];
            let b = &n.bounds;
            json!({
                "id": id,
                "dummy": n.shape.is_none(),
                "x": n.x,
                "y": n.y,
                "width": b.width,
                "height": b.height,
                "side": b.side,
                "updown": b.updown,
                "reserved": b.reserved,
                "yshift": b.y_shift,
                "layer": n.layer,
                "pos": n.pos,
            })
        })
        .collect();
    let edges: Vec<Value> = g
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let path: Vec<Value> = match &e.path {
                Some(c) => c
                    .list
                    .iter()
                    .map(|seg| {
                        let c = seg.get();
                        json!([c.x1, c.y1, c.ctrlx1, c.ctrly1, c.ctrlx2, c.ctrly2, c.x2, c.y2])
                    })
                    .collect(),
                None => Vec::new(),
            };
            // Java: GraphEdge.labelbox is never null (an empty Box when there is no label)
            let lb = e.labelbox;
            json!({"id": i, "a": e.a, "b": e.b, "ahead": e.ahead, "bhead": e.bhead, "path": path, "labelbox": [lb.x, lb.y, lb.width, lb.height]})
        })
        .collect();
    let f = &g.frame;
    json!({
        "left": f.left,
        "top": f.top,
        "bottom": f.bottom,
        "total_width": f.total_width,
        "total_height": f.total_height,
        "layers": g.layers,
        "nodes": nodes,
        "edges": edges,
        "dot": dot,
    })
}

/// The `graph` section of SCHEMA_VIZ.md (after `StaticGraphMaker`, before layout).
fn graph_section(g: &alloy_viz::graph::Graph<alloy_viz::graph::SyntheticMetrics>) -> Value {
    use alloy_viz::graph::{GroupId, Rgb};
    let hex = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
    let nodes: Vec<Value> = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            json!({
                "id": i,
                "uuid": n.uuid,
                "labels": n.labels.clone().unwrap_or_default(),
                "color": hex(n.color),
                "font_bold": n.font_bold,
                "style": n.style.dot_text().to_ascii_uppercase(),
                "shape": n.shape.map(|s| s.constant_name()),
            })
        })
        .collect();
    let edges: Vec<Value> = g
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            json!({
                "id": i,
                "a": e.a,
                "b": e.b,
                "uuid": e.uuid,
                "group": match &e.group {
                    GroupId::Named(s) => Value::String(s.clone()),
                    GroupId::Fresh(_) => Value::Null,
                },
                "label": e.label,
                "color": hex(e.color),
                "style": e.style.dot_text().to_ascii_uppercase(),
                "ahead": e.ahead,
                "bhead": e.bhead,
                "weight": e.weight,
            })
        })
        .collect();
    let legends: Vec<Value> = g
        .legends
        .iter()
        .map(|(k, l)| json!({"key": k.to_string_java(), "label": l.label, "color": l.color.map(hex)}))
        .collect();
    json!({"default_scale": g.default_scale, "nodes": nodes, "edges": edges, "legends": legends})
}

/// Java `VizState` with the default theme: the `model` section of SCHEMA_VIZ.md. `original_types`
/// describe the unprojected instance; every other list describes the projected instance `pinst`.
fn model_section(m: &alloy_viz::pipeline::ModelStage) -> Value {
    let (inst, theme, projected, proj, pinst) = (&m.instance, &m.theme, &m.projected, &m.projection, &m.projected_instance);
    use alloy_viz::model::AlloyModel;
    use alloy_viz::{AlloyAtom, AlloyElement, AlloyType};
    let m = &pinst.model;
    let base = |md: &AlloyModel, t: &AlloyType| {
        json!({
            "name": t.name(),
            "super": md.get_super_type(t).map(|s| s.name().to_string()),
            "is_one": t.is_one,
            "is_abstract": t.is_abstract,
            "is_builtin": t.is_builtin,
            "is_private": t.is_private,
            "is_meta": t.is_meta,
            "is_enum": t.is_enum,
            "is_var": t.is_var,
        })
    };
    let atom_str = |a: &AlloyAtom| Value::String(a.viz_name_no_theme(true));
    // Java: VizState.canProject on the unprojected model (projection menu).
    let original_types: Vec<Value> = inst
        .model
        .types()
        .iter()
        .map(|t| {
            let mut o = base(&inst.model, t).as_object().cloned().unwrap_or_default();
            o.insert("can_project".into(), json!(alloy_viz::projection::can_project(&inst.model, t)));
            o.insert("atom_count".into(), json!(inst.type2atoms(t).len()));
            Value::Object(o)
        })
        .collect();
    let types: Vec<Value> = m.types().iter().map(|t| base(m, t)).collect();
    let set_key = |s: &alloy_viz::AlloySet| format!("{}:{}", s.name(), s.ty().name());
    let rel_key = |r: &alloy_viz::AlloyRelation| {
        let cols: Vec<&str> = r.types().iter().map(|t| t.name()).collect();
        format!("{}:{}", r.name(), cols.join("->"))
    };
    let sets: Vec<Value> = m
        .sets()
        .iter()
        .map(|s| {
            json!({
                "key": set_key(s),
                "is_private": s.is_private,
                "is_meta": s.is_meta,
                "is_var": s.is_var,
                "is_skolem": s.is_skolem,
                "atoms": pinst.set2atoms(s).iter().map(atom_str).collect::<Vec<Value>>(),
            })
        })
        .collect();
    let relations: Vec<Value> = m
        .relations()
        .iter()
        .map(|r| {
            let tuples: Vec<Value> = pinst
                .relation2tuples(r)
                .iter()
                .map(|t| Value::Array(t.atoms().iter().map(atom_str).collect()))
                .collect();
            json!({
                "key": rel_key(r),
                "is_private": r.is_private,
                "is_meta": r.is_meta,
                "is_var": r.is_var,
                "is_skolem": r.is_skolem,
                "tuples": tuples,
            })
        })
        .collect();
    let mut non_empty: Vec<String> = m
        .nonempty()
        .iter()
        .map(|e| match e {
            AlloyElement::Type(t) => format!("type:{}", t.name()),
            AlloyElement::Set(s) => format!("set:{}", set_key(s)),
            AlloyElement::Relation(r) => format!("rel:{}", rel_key(r)),
        })
        .collect();
    // Java: Collections.sort on Strings = String.compareTo (UTF-16 code units, not code points).
    non_empty.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let atoms: Vec<Value> = pinst
        .all_atoms()
        .iter()
        .map(|a| {
            json!({
                "atom": a.viz_name_no_theme(true),
                "type": a.ty().name(),
                "viz_name": theme.viz_name(a, theme.number_resolve(a.ty())),
                "sets": pinst.atom2sets(a).iter().map(set_key).collect::<Vec<String>>(),
            })
        })
        .collect();
    json!({
        "commandname": inst.commandname,
        "is_metamodel": inst.is_metamodel,
        "tracelen": inst.tracelen,
        "looplen": inst.looplen,
        "original_types": original_types,
        "projected_types": projected.iter().map(|t| Value::String(t.name().to_string())).collect::<Vec<Value>>(),
        "projection": proj.projected_types().map(|t| json!({"type": t.name(), "atom": proj.projected_atom(t).map(atom_str)})).collect::<Vec<Value>>(),
        "types": types,
        "sets": sets,
        "relations": relations,
        "non_empty": non_empty,
        "atoms": atoms,
    })
}

/// Median of `xs` (ms), rounded to 2 decimals like the Java oracle.
fn median_ms(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = xs.len();
    let m = if n == 0 {
        0.0
    } else if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    };
    (m * 100.0).round() / 100.0
}

/// Untimed runs before the timed ones, like the Java oracle's `VizOracle --perf 2 5` (a GUI process has
/// visualized before: a fresh process pays first-touch costs, page faults and allocator growth, once).
const PERF_WARM: usize = 2;

/// `--repeat K`: K timed runs of the pipeline after `PERF_WARM` untimed ones (plus the run that produced the
/// document). Stage times come from the pipeline's `on_stage` callbacks; the last stage ends when `run_case`
/// returns.
fn perf_section(a: &VizArgs, reps: usize) -> Value {
    const STAGES: [&str; 4] = ["model", "graph", "layout", "draw"];
    let opts = alloy_viz::pipeline::CaseOptions { state: a.state, theme: &a.theme, project: &a.project };
    for _ in 0..PERF_WARM {
        drop(alloy_viz::pipeline::run_case(
            alloy_viz::pipeline::XmlSource::File(std::path::Path::new(&a.xml)),
            &opts,
            alloy_viz::graph::SyntheticMetrics,
            &mut |_| {},
        ));
    }
    let mut total = Vec::with_capacity(reps);
    let mut per_stage: [Vec<f64>; 4] = Default::default();
    for _ in 0..reps {
        let mut marks: Vec<(&'static str, std::time::Instant)> = Vec::with_capacity(4);
        let t0 = std::time::Instant::now();
        let case = alloy_viz::pipeline::run_case(
            alloy_viz::pipeline::XmlSource::File(std::path::Path::new(&a.xml)),
            &opts,
            alloy_viz::graph::SyntheticMetrics,
            &mut |st| marks.push((st, std::time::Instant::now())),
        );
        let end = std::time::Instant::now();
        drop(case);
        total.push((end - t0).as_secs_f64() * 1000.0);
        for (k, name) in STAGES.iter().enumerate() {
            let ms = match marks.iter().position(|(s, _)| s == name) {
                Some(i) => {
                    let stop = marks.get(i + 1).map_or(end, |m| m.1);
                    (stop - marks[i].1).as_secs_f64() * 1000.0
                }
                None => 0.0,
            };
            per_stage[k].push(ms);
        }
    }
    let mut stage_ms = Map::new();
    for (k, name) in STAGES.iter().enumerate() {
        stage_ms.insert((*name).into(), json!(median_ms(&mut per_stage[k])));
    }
    json!({"reps": reps, "ms": median_ms(&mut total), "stage_ms": stage_ms})
}

fn document(a: &VizArgs) -> Value {
    let mut doc = Map::new();
    doc.insert("schema".into(), json!(1));
    doc.insert("tool".into(), json!(TOOL));
    doc.insert("case".into(), json!(a.case));
    let out = run_case(a);
    match out.error {
        None => {
            doc.insert("status".into(), json!("ok"));
            doc.insert("error".into(), Value::Null);
        }
        Some((kind, stage, msg)) => {
            let status = if kind == "unsupported" { "unsupported" } else { "error" };
            doc.insert("status".into(), json!(status));
            doc.insert("error".into(), json!({"kind": kind, "stage": stage, "msg": msg}));
        }
    }
    doc.extend(out.sections);
    if a.repeat > 0 {
        doc.insert("perf".into(), perf_section(a, a.repeat));
    }
    Value::Object(doc)
}

pub fn main() {
    let a = parse_args();
    let case = a.case.clone();
    let doc = std::thread::Builder::new()
        .stack_size(VIZ_STACK)
        .spawn(move || document(&a))
        .expect("spawn")
        .join()
        .unwrap_or_else(|_| {
            json!({
                "schema": 1,
                "tool": TOOL,
                "case": case,
                "status": "crash",
                "error": {"kind": "panic", "stage": stage(), "msg": "panic in alloy-rs viz"}
            })
        });
    println!("{doc}");
}
