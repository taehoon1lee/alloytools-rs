//! `alloy-rs viz` — visualizer harness entry point (see harness/SCHEMA_VIZ.md).
//!
//!   alloy-rs viz --json --xml F [--state N] [--theme default|magic|thm:PATH] [--project T1,T2] [--case ID]
//!
//! Prints exactly ONE JSON document (schema 1 of the viz protocol) on stdout and exits 0
//! (exit 2 = malformed command line). The document has the same shape as the Java oracle's:
//! `model` (projected AlloyModel/AlloyInstance), `graph` (StaticGraphMaker output) and
//! `layout` (Graph.layout() coordinates + DOT text), computed with the synthetic font metric.
//!
//! This file is infrastructure: keep the protocol stable. The visualizer itself (port of
//! `edu.mit.csail.sdg.alloy4viz` / `alloy4graph`) belongs in a library crate; until it
//! exists every case honestly reports `status: "unsupported"`.

use serde_json::{json, Map, Value};

const VIZ_STACK: usize = 1024 * 1024 * 1024; // same as `exec`: recursive ports must not overflow

pub struct VizArgs {
    /// Informational label echoed as `case` (the harness does not pass it).
    pub case: String,
    pub xml: String,
    pub state: usize,
    /// `default`, `magic` or `thm:<path>`; anything else is reported like Java does (error at stage `model`).
    pub theme: String,
    pub project: Vec<String>,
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
        "usage: alloy-rs viz --json --xml F [--state N] [--theme default|magic|thm:PATH] [--project T1,T2] [--case ID]"
    );
    std::process::exit(2)
}

fn parse_args() -> VizArgs {
    let mut it = std::env::args().skip(2);
    let mut a = VizArgs { case: String::new(), xml: String::new(), state: 0, theme: "default".into(), project: Vec::new() };
    while let Some(s) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| usage());
        match s.as_str() {
            "--json" => {}
            "--case" => a.case = val(),
            "--xml" => a.xml = val(),
            "--state" => a.state = val().parse().unwrap_or_else(|_| usage()),
            "--theme" => a.theme = val(),
            "--project" => {
                let v = val();
                a.project = if v == "-" || v.is_empty() { Vec::new() } else { v.split(',').map(str::to_string).collect() };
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

/// Computes the `model` / `graph` / `layout` sections. Replace the body with calls into the
/// visualizer library once it exists; on failure keep the sections already computed and report
/// `(kind, stage, msg)` where Java would throw.
fn run_case(a: &VizArgs) -> CaseOutput {
    let mut out = CaseOutput { sections: Map::new(), error: None };
    // Java: StaticInstanceReader.parseInstance(new File(xml), state) reads the XML first;
    // an XMLNode failure is an IOException at stage "model".
    if let Err(e) = alloy_viz::XmlNode::from_file(std::path::Path::new(&a.xml)) {
        out.error = Some(("IOException".into(), "model".into(), e.to_string()));
        return out;
    }
    if !(a.theme == "default" || a.theme == "magic" || a.theme.starts_with("thm:")) {
        // Java: VizOracle.makeState throws IllegalArgumentException("unknown theme ...")
        out.error = Some(("IllegalArgumentException".into(), "model".into(), format!("unknown theme {}", a.theme)));
        return out;
    }
    out.error = Some(("unsupported".into(), "model".into(), "visualizer (alloy4viz/alloy4graph) not ported yet".into()));
    out
}

fn document(a: &VizArgs) -> Value {
    let mut doc = Map::new();
    doc.insert("schema".into(), json!(1));
    doc.insert("tool".into(), json!(concat!("alloy-rs-", env!("CARGO_PKG_VERSION"))));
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
    Value::Object(doc)
}

pub fn main() {
    let a = parse_args();
    let doc = std::thread::Builder::new()
        .stack_size(VIZ_STACK)
        .spawn(move || document(&a))
        .expect("spawn")
        .join()
        .unwrap_or_else(|_| {
            json!({"schema": 1, "status": "crash", "error": {"kind": "panic", "stage": "model", "msg": "panic in alloy-rs viz"}})
        });
    println!("{doc}");
}
