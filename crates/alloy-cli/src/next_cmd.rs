//! `alloy-rs next-count`: the GUI's "next instance" operations repeated from the first answer, counted — the Rust
//! side of `harness/check_next.py` (Java side: `harness/java-oracle/src/NextOracle.java`, schema in
//! harness/SCHEMA_NEXT.md).
//!
//! usage: alloy-rs next-count --file F --cmd I [--symmetry S] [--cap N] [--ops N,C,P,I,F1,F2]
//! Ops (Java `A4Solution.fork` codes, VizGUI's buttons): N = next() (static "New"; temporal = New Trace),
//! C = New Config, P = New Trace, I = New Init, F<k> = New Fork at state k.
//! Prints one JSON line: {"cmd":I,"symmetry":S,"status":"SAT|UNSAT|ERROR","temporal":b,"counts":{..},"errors":{..}}

use alloy_translate::{execute_command, next_solution_kept, next_temporal_solution, NextSolver, Options, Solution, TemporalNext};
use serde_json::{json, Map, Value};

pub fn main() {
    let code = std::thread::Builder::new()
        .stack_size(1024 * 1024 * 1024)
        .spawn(run)
        .expect("spawn")
        .join()
        .unwrap_or(2);
    std::process::exit(code);
}

fn run() -> i32 {
    let mut file = None;
    let (mut cmd, mut symmetry, mut cap, mut ops) = (0usize, 20i32, 10u32, "N".to_string());
    let mut it = std::env::args().skip(2);
    while let Some(a) = it.next() {
        let mut val = || it.next().unwrap_or_default();
        match a.as_str() {
            "--file" => file = Some(val()),
            "--cmd" => cmd = val().parse().unwrap_or(0),
            "--symmetry" => symmetry = val().parse().unwrap_or(20),
            "--cap" => cap = val().parse().unwrap_or(10),
            "--ops" => ops = val(),
            other => {
                eprintln!("next-count: unknown argument {other}");
                return 2;
            }
        }
    }
    let Some(file) = file else {
        eprintln!("usage: alloy-rs next-count --file F --cmd I [--symmetry S] [--cap N] [--ops N,C,P,I,F1]");
        return 2;
    };
    let mut out = Map::new();
    out.insert("cmd".into(), json!(cmd));
    out.insert("symmetry".into(), json!(symmetry));
    let world = match alloy_core::parse_everything_from_file(std::path::Path::new(&file)) {
        Ok(w) => w,
        Err(e) => return error(out, &e.msg),
    };
    let opt = Options { symmetry, want_instance: false, ..Options::default() };
    let first = match execute_command(&world, cmd, &Options { want_instance: true, ..opt.clone() }) {
        Ok(s) => s,
        Err(e) => return error(out, &e.msg),
    };
    out.insert("status".into(), json!(if first.sat { "SAT" } else { "UNSAT" }));
    out.insert("temporal".into(), json!(first.temporal));
    if let Some(i) = first.instance() {
        out.insert("first".into(), crate::instance_json(&i)); // what P/I/F counts depend on
    }
    let (mut counts, mut errors) = (Map::new(), Map::new());
    if first.sat {
        for op in ops.split(',').filter(|s| !s.is_empty()) {
            match count(&world, cmd, &opt, &first, op, cap) {
                Ok(n) => counts.insert(op.to_string(), json!(n)),
                Err(e) => errors.insert(op.to_string(), json!(e)),
            };
        }
    }
    out.insert("counts".into(), Value::Object(counts));
    out.insert("errors".into(), Value::Object(errors));
    println!("{}", Value::Object(out));
    0
}

fn error(mut out: Map<String, Value>, msg: &str) -> i32 {
    out.insert("status".into(), json!("ERROR"));
    out.insert("error".into(), json!(msg));
    println!("{}", Value::Object(out));
    0
}

/// Answers produced by repeating `op` from the first answer `first`, up to `cap` (the first one counts). Every op
/// starts from that same answer (the one printed as "first"): the solver portfolio may find another one when solved
/// again, and P/I/F counts depend on it.
fn count(world: &alloy_core::World, cmd: usize, opt: &Options, first: &Solution, op: &str, cap: u32) -> Result<u32, String> {
    let mut n = 1;
    if first.temporal {
        let top = match op {
            "N" | "P" => TemporalNext::Trace,
            "C" => TemporalNext::Config,
            "I" => TemporalNext::Init,
            f if f.starts_with('F') => TemporalNext::Fork(f[1..].parse().map_err(|_| format!("bad op {f}"))?),
            other => return Err(format!("bad op {other}")),
        };
        let mut en = first.temporal_enumeration().ok_or("no temporal enumeration")?;
        while n < cap {
            let s = next_temporal_solution(world, cmd, opt, &mut en, top, None).map_err(|e| e.msg)?;
            if !s.sat {
                break;
            }
            n += 1;
        }
    } else {
        if op != "N" {
            return Err(format!("{op} is a temporal operation"));
        }
        // the app's path: one kept (incremental) solver for the chain
        let solver = NextSolver::default();
        let mut blocked: Vec<Vec<bool>> = first.primary_model().cloned().into_iter().collect();
        while n < cap {
            let s = next_solution_kept(world, cmd, opt, &blocked, &solver, None).map_err(|e| e.msg)?;
            if !s.sat {
                break;
            }
            n += 1;
            blocked.push(s.primary_model().cloned().unwrap_or_default());
        }
    }
    Ok(n)
}
