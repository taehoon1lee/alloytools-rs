//! Port of edu.mit.csail.sdg.translator:
//!   ScopeComputer (scopes + atom creation), BoundsComputer (sig/field bounds),
//!   TranslateAlloyToKodkod (facts, sig/field constraints, run/check formulas), A4Solution (instance).
//!
//! Public contract used by the CLI (extend, do not break):
//!   * [`execute_command`] ~ `TranslateAlloyToKodkod.execute_command(rep, world, cmd, opt)`
//!   * [`Solution::instance`] ~ `A4Solution.getOriginalInstance` (informational)
//!
//! Single pure-MIT pipeline: Alloy -> Pardinus AST (`exact`) -> `pardinus` Boolean circuit / CNF -> `batsat`.

pub mod eval;
pub mod gui_macros;
pub mod exact;
pub mod xml;
pub use eval::{
    eval_expr, verify_instance, AtomIdx, EvalError, RelVal, StateValuation, TraceEnv, Universe,
    Value, VerificationError, VerificationKind,
};
pub use xml::{
    encode_xml, write_metamodel_xml, write_solution_xml, XmlData, XmlField, XmlSig, XmlSkolem,
    XmlState,
};
mod resolve;
mod scope;

use std::collections::BTreeMap;

use alloy_core::error::{AlloyError, ErrorKind};
use alloy_core::sema;
use alloy_core::World;
pub use pardinus;

/// Mirrors the subset of `A4Options` the harness uses. Defaults = Java defaults.
#[derive(Debug, Clone)]
pub struct Options {
    pub symmetry: i32,
    pub skolem_depth: i32,
    pub no_overflow: bool,
    pub unrolls: i32,
    pub want_instance: bool,
    pub want_xml: bool,
    /// G4.1d: also write the GUI's `$name` skolems (`--gui-macros`).
    pub gui_macros: bool,
    pub verify: bool,
    /// Java `A4Reporter.translate`: called once the scopes are known, before translating and solving (the GUI/LSP
    /// show "Generating CNF..." from it while the solver works). The other reporter numbers come with the [`Solution`].
    pub on_translate: Option<TranslateReporter>,
}

/// What Java's `A4Reporter.translate(solver, bitwidth, maxseq, mintrace, maxtrace, ...)` receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranslateInfo {
    pub bitwidth: i32,
    pub maxseq: i32,
    pub temporal: bool,
    pub min_trace: i32,
    pub max_trace: i32,
}

/// The [`Options::on_translate`] callback.
#[derive(Clone)]
pub struct TranslateReporter(pub std::sync::Arc<dyn Fn(&TranslateInfo) + Send + Sync>);

impl std::fmt::Debug for TranslateReporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TranslateReporter")
    }
}

impl Default for Options {
    fn default() -> Self {
        Options {
            symmetry: 20,
            skolem_depth: 0,
            no_overflow: false,
            unrolls: -1,
            want_instance: true,
            want_xml: false,
            gui_macros: false,
            verify: false,
            on_translate: None,
        }
    }
}

/// Same numbers Java reports through `A4Reporter.solve(plength, primaryVars, totalVars, clauses)`.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub primary_vars: i64,
    pub vars: i64,
    pub clauses: i64,
}

/// Normalized instance: one map per state (static problems have exactly one state).
/// Keys: `this/Sig`, `this/Sig.field`; tuples are atom names like `House$0`, sorted.
#[derive(Debug, Clone, Default)]
pub struct Instance {
    pub trace_length: i32,
    pub loop_state: i32,
    pub states: Vec<BTreeMap<String, Vec<Vec<String>>>>,
}

pub struct Solution {
    pub sat: bool,
    /// true iff the problem is temporal (Java: `A4Solution.getMinTrace() != -1`)
    pub temporal: bool,
    pub min_trace: i32,
    pub max_trace: i32,
    /// Java `SimpleReporter.solve`'s `seenStep` (largest trace length solved; 0 for static problems)
    pub seen_step: i32,
    /// time to build bounds/translate to CNF (until the SAT call)
    pub translate_ms: f64,
    /// time spent in the SAT solver
    pub solve_ms: f64,
    pub stats: Stats,
    /// Java `A4Solution` bitwidth / maxseq of the translation (`SimpleReporter.translate`)
    pub bitwidth: i32,
    pub maxseq: i32,
    instance: Option<Instance>,
    xml_data: Option<XmlData>,
    primary_model: Option<Vec<bool>>,
    temporal_iter: Option<pardinus::temporal::TemporalIter>,
    has_configs: bool,
}

/// Where a temporal command's answers continue from (Java: the Pardinus iterator behind every `A4Solution` of the
/// command). The caller keeps it between [`next_temporal_solution`] calls, like [`Solution::primary_model`]s for
/// static commands.
#[derive(Debug, Clone)]
pub struct TemporalEnumeration(pardinus::temporal::TemporalIter);

impl TemporalEnumeration {
    /// Java VizGUI disables "New Trace" after a fork or "New Init" (`seg_iteration`; Pardinus refuses `nextP` then).
    pub fn trace_allowed(&self) -> bool {
        self.0.path_allowed()
    }
}

/// Java VizGUI's buttons for a temporal instance (`A4Solution.fork(code)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalNext {
    /// "New Config" (`fork(-1)`): other values of the static sigs and fields
    Config,
    /// "New Trace" (`fork(-2)`; also `next()`): another trace of the same configuration
    Trace,
    /// "New Init" (`fork(0)`): another initial state
    Init,
    /// "New Fork" (`fork(state)`, VizGUI passes the shown state + 1): the same states before `state`, another one at
    /// `state`
    Fork(u32),
}

impl Solution {
    /// The current satisfying instance (None if UNSAT).
    pub fn instance(&self) -> Option<Instance> {
        self.instance.clone()
    }
    /// Raw structured XML metadata + states (only populated when `Options::want_xml` is set).
    pub fn xml_data(&self) -> Option<&XmlData> {
        self.xml_data.as_ref()
    }
    /// Formats the satisfying instance as Java Alloy 6.2.0 compatible XML (None if UNSAT or `want_xml` was false).
    pub fn to_xml(&self) -> Option<String> {
        self.xml_data.as_ref().map(xml::write_solution_xml)
    }
    /// Static SAT answers: the primary-variable assignment Java's `next()` blocks (pass it to [`next_solution`]).
    /// Temporal SAT first answers: the iteration [`next_temporal_solution`] continues.
    pub fn temporal_enumeration(&self) -> Option<TemporalEnumeration> {
        self.temporal_iter.clone().map(TemporalEnumeration)
    }
    /// Java `A4Solution.hasConfigs()`: some user sig or some field is static (VizGUI enables "New Config" only then).
    pub fn has_configs(&self) -> bool {
        self.has_configs
    }
    pub fn primary_model(&self) -> Option<&Vec<bool>> {
        self.primary_model.as_ref()
    }
    /// Advance to the next solution (blocks the current one), like `A4Solution.next()`.
    /// Not available on a `Solution` alone (it does not keep the world): use [`next_solution`].
    pub fn next(&mut self) -> Result<bool, AlloyError> {
        Err(AlloyError::unsupported("Solution::next: use alloy_translate::next_solution(world, index, opt, blocked, stop)"))
    }
}

/// Java type-checks the whole root module when it loads. Runs the semantic pass and reports the *type errors* it
/// finds (other failures, e.g. not-yet-supported features, are not file-level errors).
pub fn check_types(world: &World) -> Result<(), AlloyError> {
    match sema::build(&world.modules) {
        // also Java's ErrorSyntax of `CompModule.resolveCommand` (a scope on an unknown or mutable sub sig)
        Err(e) if matches!(e.kind, ErrorKind::Type | ErrorKind::Syntax) => Err(e),
        _ => Ok(()),
    }
}

/// Execute command number `index` of `world` (the root module's `index`-th command).
pub fn execute_command(world: &World, index: usize, opt: &Options) -> Result<Solution, AlloyError> {
    execute_command_with_stop(world, index, opt, None)
}

/// The message of a run given up through the stop flag (Java SimpleGUI's Stop: "Solving Stopped.").
pub const STOPPED_MSG: &str = "Solving stopped.";

/// [`execute_command`] that gives up as soon as `stop` becomes true (the GUI's Stop button; Java
/// `SimpleGUI.doStop` -> `WorkerEngine.stop`). A stopped run is `Err` with kind `Other` and [`STOPPED_MSG`].
pub fn execute_command_with_stop(
    world: &World,
    index: usize,
    opt: &Options,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Solution, AlloyError> {
    let stopped = |s: &Option<std::sync::Arc<std::sync::atomic::AtomicBool>>| {
        s.as_ref().map_or(false, |f| f.load(std::sync::atomic::Ordering::Relaxed))
    };
    if stopped(&stop) {
        return Err(AlloyError::new(ErrorKind::Other, None, STOPPED_MSG));
    }
    let r = execute_command_inner(world, index, opt, stop.clone());
    match r {
        Err(_) if stopped(&stop) => Err(AlloyError::new(ErrorKind::Other, None, STOPPED_MSG)),
        other => other,
    }
}

fn execute_command_inner(
    world: &World,
    index: usize,
    opt: &Options,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Solution, AlloyError> {
    solve_and_finish(world, index, opt, |model, eopt| exact::solve_first(world, model, index, eopt, stop))
}

/// Java `A4Solution.next()` for the GUI's Next button: the command solved again, blocking every answer shown so far.
/// `blocked` = their [`Solution::primary_model`]s (the first one from `execute_command*`); `Ok` with `sat == false`
/// means "There are no more satisfying instances." Static commands only (temporal: [`next_temporal_solution`]).
pub fn next_solution(
    world: &World,
    index: usize,
    opt: &Options,
    blocked: &[Vec<bool>],
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Solution, AlloyError> {
    let stopped = |s: &Option<std::sync::Arc<std::sync::atomic::AtomicBool>>| {
        s.as_ref().map_or(false, |f| f.load(std::sync::atomic::Ordering::Relaxed))
    };
    let r = solve_and_finish(world, index, opt, |model, eopt| {
        exact::solve_next(world, model, index, eopt, blocked, None, stop.clone())
    });
    match r {
        Err(_) if stopped(&stop) => Err(AlloyError::new(ErrorKind::Other, None, STOPPED_MSG)),
        other => other,
    }
}

/// The SAT solver of a static Next chain, kept between [`next_solution_kept`] calls like Java keeps Kodkod's
/// incremental solver between `A4Solution.next()` calls (each Next adds the last answer's blocking clause and
/// solves again with what was learnt). Give the same one to every call of a chain; clones share it.
#[derive(Clone, Default)]
pub struct NextSolver(std::sync::Arc<std::sync::Mutex<Option<pardinus::translator::KeptSolver>>>);

impl std::fmt::Debug for NextSolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NextSolver")
    }
}

/// [`next_solution`] on the chain's kept solver `solver`: the first call races a few search settings (all on Java's
/// symmetry breaking) and keeps the winner, later calls are incremental. `blocked` must extend the previous call's
/// list (the answers shown so far); a solver built from another translation is not reused. A stopped call drops
/// the solver (the next call builds a new one).
pub fn next_solution_kept(
    world: &World,
    index: usize,
    opt: &Options,
    blocked: &[Vec<bool>],
    solver: &NextSolver,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Solution, AlloyError> {
    let stopped = |s: &Option<std::sync::Arc<std::sync::atomic::AtomicBool>>| {
        s.as_ref().map_or(false, |f| f.load(std::sync::atomic::Ordering::Relaxed))
    };
    // taken out for the call: a failed or stopped call leaves none behind
    let mut kept = solver.0.lock().map(|mut g| g.take()).unwrap_or(None);
    let r = solve_and_finish(world, index, opt, |model, eopt| {
        exact::solve_next(world, model, index, eopt, blocked, Some(&mut kept), stop.clone())
    });
    if r.is_ok() {
        if let Ok(mut g) = solver.0.lock() {
            *g = kept;
        }
    }
    match r {
        Err(_) if stopped(&stop) => Err(AlloyError::new(ErrorKind::Other, None, STOPPED_MSG)),
        other => other,
    }
}

/// Java `A4Solution.fork(code)` for a temporal command (VizGUI's New Config / New Trace / New Init / New Fork): the
/// next answer of `en` (from the first answer's [`Solution::temporal_enumeration`]), which is updated in place.
/// `Ok` with `sat == false` means "There are no more satisfying instances." Port of Pardinus
/// `TemporalPardinusSolver.SolutionIterator` (`nextC` / `nextP` / `nextS` with `instanceToSat`); judged by
/// `python harness/check_next.py`.
pub fn next_temporal_solution(
    world: &World,
    index: usize,
    opt: &Options,
    en: &mut TemporalEnumeration,
    op: TemporalNext,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<Solution, AlloyError> {
    use pardinus::temporal::TemporalOp;
    let stopped = |s: &Option<std::sync::Arc<std::sync::atomic::AtomicBool>>| {
        s.as_ref().map_or(false, |f| f.load(std::sync::atomic::Ordering::Relaxed))
    };
    let pop = match op {
        TemporalNext::Config => TemporalOp::Config,
        TemporalNext::Trace => TemporalOp::Path,
        TemporalNext::Init => TemporalOp::Segment(0),
        TemporalNext::Fork(state) => TemporalOp::Segment(state),
    };
    let r = solve_and_finish(world, index, opt, |model, eopt| {
        exact::solve_next_temporal(world, model, index, eopt, &mut en.0, pop, stop.clone())
    });
    match r {
        Err(_) if stopped(&stop) => Err(AlloyError::new(ErrorKind::Other, None, STOPPED_MSG)),
        other => other,
    }
}

/// Builds the model, runs `solve`, then verification / GUI macros / the Solution (shared by first and next answers).
fn solve_and_finish(
    world: &World,
    index: usize,
    opt: &Options,
    solve: impl FnOnce(&sema::Model, &Options) -> Result<exact::ExactOutcome, AlloyError>,
) -> Result<Solution, AlloyError> {
    let model = sema::build(&world.modules)?;
    let do_verify = opt.verify
        || std::env::var("ALLOY_RS_VERIFY").map_or(false, |v| !v.is_empty() && v != "0");
    let mut solve_opt;
    let effective_opt = if (do_verify || opt.want_xml) && !opt.want_instance {
        solve_opt = opt.clone();
        solve_opt.want_instance = true;
        &solve_opt
    } else {
        opt
    };
    let out = solve(&model, effective_opt)?;
    let primary_model = out.primary_model;
    let temporal_iter = out.temporal_iter;
    // Java A4Solution.hasConfigs: a static non-builtin sig, or a static field
    let has_configs = model.sigs.iter().any(|s| s.kind == sema::SigKind::User && !s.is_var)
        || model.fields.iter().any(|f| !f.is_var);
    let instance = out.instance.map(|states| Instance {
        trace_length: states.len() as i32,
        loop_state: out.loop_state,
        states,
    });
    if do_verify && out.sat {
        if let Some(ref inst) = instance {
            eval::verify_instance(&model, index, inst, opt).map_err(|e| {
                AlloyError::new(
                    ErrorKind::Other,
                    None,
                    format!("instance verification failed: {e}"),
                )
            })?;
        }
    }
    let instance = if opt.want_instance { instance } else { None };
    let mut xml_data = out.xml_data;
    if opt.gui_macros && out.sat {
        if let (Some(data), Some(inst)) = (xml_data.as_mut(), instance.as_ref()) {
            let env = eval::TraceEnv::from_instance(&model, index, inst, opt).map_err(|e| {
                AlloyError::new(ErrorKind::Other, None, format!("--gui-macros: {e}"))
            })?;
            let labels: Vec<String> = data.skolems.iter().map(|s| s.label.clone()).collect();
            let strings = data
                .states
                .first()
                .and_then(|s| s.sig_direct_atoms.get(sema::SIG_STRING as usize).cloned())
                .unwrap_or_default();
            let (funcs, extra) =
                gui_macros::gui_xml_funcs(&world.modules, &model, &env, &labels, &strings)?;
            data.gui_funcs = funcs;
            data.states.extend(extra);
        }
    }
    Ok(Solution {
        sat: out.sat,
        temporal: out.temporal,
        min_trace: out.min_trace,
        max_trace: out.max_trace,
        seen_step: out.seen_step,
        translate_ms: out.translate_ms,
        solve_ms: out.solve_ms,
        stats: Stats {
            primary_vars: out.primary_vars as i64,
            vars: out.vars as i64,
            clauses: out.clauses,
        },
        bitwidth: out.bitwidth,
        maxseq: out.maxseq,
        instance,
        xml_data,
        primary_model,
        temporal_iter,
        has_configs,
    })
}

/// Number of solutions of command `index` (Kodkod `solveAll` semantics, no symmetry breaking), counted up to `limit`:
/// `(count, capped)`. Temporal problems follow Pardinus `next()` semantics (static relations fixed from first
/// solution, distinct canonical lassos enumerated over increasing trace lengths).
pub fn count_solutions(
    world: &World,
    index: usize,
    opt: &Options,
    limit: u32,
) -> Result<(u32, bool), AlloyError> {
    let model = sema::build(&world.modules)?;
    let mut copt = opt.clone();
    copt.symmetry = 0;
    let (_cx, mut p) = exact::prepare(world, &model, index, &copt)?;
    let kerr = |e: String| AlloyError::new(ErrorKind::Other, None, e);
    if !p.options.temporal {
        pardinus::translator::count_all(&mut p, limit).map_err(kerr)
    } else {
        pardinus::temporal::count_solutions(&mut p, limit).map_err(kerr)
    }
}

/// Re-exported for the scope tests and the CLI's diagnostics.
pub use scope::compute_scopes;

#[cfg(test)]
mod type_check_tests {
    use super::*;

    fn check(name: &str, src: &str) -> Result<(), AlloyError> {
        let dir = std::env::temp_dir().join(format!("alloy-rs-types-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("m.als");
        std::fs::write(&path, src).unwrap();
        let world = alloy_core::parse_everything_from_file(&path).unwrap();
        let r = check_types(&world);
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    #[test]
    fn ambiguous_set_operand_is_a_load_time_type_error() {
        // same message and position as Java 6.2.0
        let e = check("fun", "sig Node { next: lone Node }\n\nrun { some next } for 3\n").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Type);
        assert_eq!(e.msg, "\nThis name is ambiguous due to multiple matches:\nfun integer/next\nfield this/Node <: next");
        let pos = e.pos.expect("position");
        assert_eq!((pos.line, pos.col), (3, 12));
        for (i, f) in ["#f > 0", "no f", "some (f)", "lone f", "one f"].iter().enumerate() {
            let src = format!("sig A {{ f: A }}\nsig B {{ f: B }}\nfact {{ {f} }}\n");
            assert!(check(&format!("op{i}"), &src).is_err(), "{src}");
        }
        assert!(check("sigfact", "sig A { next: A } { some next }\n").is_err());
        // both candidates carry the same penalty inside an unrelated sig's fact
        assert!(check("penalized", "sig A { f: A }\nsig B { f: B }\nsig C {} { some f }\n").is_err());
    }

    #[test]
    fn disambiguated_names_are_accepted() {
        assert!(check("join", "sig Node { next: lone Node }\nrun { some n: Node | some n.next } for 3\n").is_ok());
        assert!(check("qual", "sig A { f: A }\nsig B { f: B }\nfact { some A <: f }\n").is_ok());
        assert!(check("own", "sig A { f: A } { some f }\nsig B { f: B }\n").is_ok());
    }
}

#[cfg(test)]
mod next_tests {
    use super::*;

    fn world(name: &str, src: &str) -> World {
        let dir = std::env::temp_dir().join(format!("alloy_rs_next_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("n.als");
        std::fs::write(&f, src).unwrap();
        alloy_core::parse_everything_from_file(&f).unwrap()
    }

    /// Next until "no more instances": the primary assignments of the answers (every answer must have an instance).
    fn enumerate(w: &World, idx: usize, opt: &Options, limit: usize) -> Vec<Vec<bool>> {
        enumerate_with(w, idx, opt, limit, None)
    }

    /// Next until "no more instances" (`kept`: on the chain's kept solver, like the app).
    fn enumerate_with(w: &World, idx: usize, opt: &Options, limit: usize, kept: Option<&NextSolver>) -> Vec<Vec<bool>> {
        let first = execute_command(w, idx, opt).unwrap();
        if !first.sat {
            return Vec::new();
        }
        assert!(first.instance().is_some());
        let mut blocked = vec![first.primary_model().cloned().unwrap()];
        while blocked.len() < limit {
            let s = match kept {
                Some(k) => next_solution_kept(w, idx, opt, &blocked, k, None),
                None => next_solution(w, idx, opt, &blocked, None),
            }
            .unwrap();
            if !s.sat {
                break;
            }
            assert!(s.instance().is_some());
            blocked.push(s.primary_model().cloned().unwrap());
        }
        blocked
    }

    fn check_against_count(name: &str, src: &str) {
        let w = world(name, src);
        let opt = Options { symmetry: 0, ..Options::default() };
        let all = enumerate(&w, 0, &opt, 500);
        let (count, capped) = count_solutions(&w, 0, &opt, 500).unwrap();
        assert!(!capped, "{name}: too many solutions for the test");
        assert_eq!(all.len() as u32, count, "{name}: Next without symmetry breaking must enumerate every solution");
        // distinct as assignments (Alloy renames the atoms it shows, so {A0} and {A1} both print as A$0)
        let norm = |m: &Vec<bool>| m.iter().rposition(|b| *b).map_or(Vec::new(), |i| m[..=i].to_vec());
        let distinct: std::collections::BTreeSet<Vec<bool>> = all.iter().map(norm).collect();
        assert_eq!(distinct.len(), all.len(), "{name}: an answer came twice");
        // the kept incremental solver (the app's Next) enumerates the same answers
        let kept = enumerate_with(&w, 0, &opt, 500, Some(&NextSolver::default()));
        let kept_distinct: std::collections::BTreeSet<Vec<bool>> = kept.iter().map(norm).collect();
        assert_eq!(kept.len(), all.len(), "{name}: kept solver count");
        assert_eq!(kept_distinct, distinct, "{name}: kept solver answers");
    }

    #[test]
    fn next_without_symmetry_enumerates_exactly_the_counted_solutions() {
        check_against_count("subsets", "sig A {}\nrun {} for 3");
        check_against_count("relation", "sig A { r: set A }\nrun { some r } for 2");
        check_against_count("ordered", "open util/ordering[S]\nsig S { v: lone S }\nrun { some v } for 3 but 2 S");
    }

    /// Manual corpus check (slow): `cargo test -p alloytools-rs-translate --release -- --ignored next_matches_count_on_the_corpus --nocapture`.
    /// For every static SAT command of reference/models that solves in < 200 ms and has at most 10 solutions
    /// (symmetry 0), Next must enumerate exactly `count_solutions` answers (the counts are judged against Java by
    /// `harness/check.py --count`). Each Next translates again, so big or slow commands are skipped.
    #[test]
    #[ignore]
    fn next_matches_count_on_the_corpus() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/models");
        let mut files = Vec::new();
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().map_or(false, |x| x == "als") {
                    files.push(p);
                }
            }
        }
        files.sort();
        let opt = Options { symmetry: 0, ..Options::default() };
        let (mut checked, mut failed) = (0, Vec::new());
        for f in files {
            let Ok(w) = alloy_core::parse_everything_from_file(&f) else { continue };
            for idx in 0..w.commands().len() {
                // symmetry 0 can make a command very slow: give the first solve 200 ms (the Stop flag), skip it otherwise
                let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                let timer = flag.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    timer.store(true, std::sync::atomic::Ordering::Relaxed);
                });
                let Ok(first) = execute_command_with_stop(&w, idx, &opt, Some(flag)) else { continue };
                if first.temporal || !first.sat {
                    continue;
                }
                let Ok((count, capped)) = count_solutions(&w, idx, &opt, 10) else { continue };
                if capped || count == 0 {
                    continue;
                }
                let n = enumerate(&w, idx, &opt, 11).len() as u32;
                let kept = enumerate_with(&w, idx, &opt, 11, Some(&NextSolver::default())).len() as u32;
                eprintln!("  {}#{idx}: next {n}, kept {kept}, count {count}", f.file_name().unwrap_or_default().to_string_lossy());
                checked += 1;
                if n != count || kept != count {
                    failed.push(format!("{}#{idx}: next {n}, kept {kept} vs count {count}", f.display()));
                }
            }
        }
        eprintln!("next vs count: {checked} commands checked, {} mismatches {:?}", failed.len(), failed);
        assert!(checked >= 10 && failed.is_empty());
    }

    #[test]
    fn next_with_symmetry_breaking_skips_isomorphic_instances() {
        // `sig A {} run {} for 3`: 8 subsets, 4 up to isomorphism (0..3 atoms); Kodkod's lex-leader keeps one per class
        let w = world("sym", "sig A {}\nrun {} for 3");
        let all = enumerate(&w, 0, &Options::default(), 50);
        assert_eq!(all.len(), 4);
        assert_eq!(enumerate_with(&w, 0, &Options::default(), 50, Some(&NextSolver::default())).len(), 4);
    }

    #[test]
    fn a_kept_next_solver_survives_a_stopped_call() {
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;
        let w = world("kept_stop", "sig A { r: set A }
run { some r } for 2");
        let opt = Options { symmetry: 0, ..Options::default() };
        let first = execute_command(&w, 0, &opt).unwrap();
        let solver = NextSolver::default();
        let mut blocked = vec![first.primary_model().cloned().unwrap()];
        let s2 = next_solution_kept(&w, 0, &opt, &blocked, &solver, None).unwrap();
        assert!(s2.sat);
        blocked.push(s2.primary_model().cloned().unwrap());
        // Stop: the call gives up with Java's message and drops the solver
        let Err(e) = next_solution_kept(&w, 0, &opt, &blocked, &solver, Some(Arc::new(AtomicBool::new(true)))) else {
            panic!("a raised stop flag must not solve")
        };
        assert_eq!(e.msg, STOPPED_MSG);
        // the chain goes on with a new solver: an answer not shown yet
        let s3 = next_solution_kept(&w, 0, &opt, &blocked, &solver, None).unwrap();
        assert!(s3.sat);
        assert!(!blocked.contains(s3.primary_model().unwrap()));
    }

    #[test]
    fn next_solution_on_a_temporal_command_points_to_next_temporal_solution() {
        let w = world("temporal", "var sig P {}\nrun { eventually some P } for 2");
        let first = execute_command(&w, 0, &Options::default()).unwrap();
        let blocked = vec![first.primary_model().cloned().unwrap_or_default()];
        let Err(e) = next_solution(&w, 0, &Options::default(), &blocked, None) else {
            panic!("next_solution is for static commands")
        };
        assert_eq!(e.kind, ErrorKind::Unsupported);
        // Java A4Solution.hasConfigs: no static user sig and no static field
        assert!(!first.has_configs());
    }

    /// The answers of repeating `op` from the first answer of command `idx` (the first one included), up to `cap`.
    fn temporal_answers(w: &World, idx: usize, symmetry: i32, op: TemporalNext, cap: usize) -> Vec<Solution> {
        let opt = Options { symmetry, want_instance: true, ..Options::default() };
        let first = execute_command(w, idx, &opt).unwrap();
        assert!(first.sat && first.temporal);
        let mut en = first.temporal_enumeration().expect("a temporal SAT answer has an enumeration");
        let mut out = vec![first];
        while out.len() < cap {
            let s = next_temporal_solution(w, idx, &opt, &mut en, op, None).unwrap();
            if !s.sat {
                break;
            }
            assert!(s.instance().is_some());
            out.push(s);
        }
        out
    }

    #[test]
    fn temporal_next_counts_equal_javas() {
        // Java's counts (A4Solution.fork repeated, harness/java-oracle NextOracle), symmetry 0 and 20 alike.
        // One configuration (a single Node): every operation's count is independent of the first answer.
        let one = world("tnext_one", "sig Node {}\nvar sig On in Node {}\nrun { one Node } for 1 but 2 steps");
        // configurations: no Node, or one Node with or without succ
        let conf = world(
            "tnext_conf",
            "sig Node { succ: lone Node }\nvar sig On in Node {}\nfact { always On' in On + On.succ }\nrun {} for 1 but 1..2 steps",
        );
        for sym in [0, 20] {
            let n = |w: &World, op| temporal_answers(w, 0, sym, op, 60).len();
            assert_eq!(n(&one, TemporalNext::Config), 1, "C, symmetry {sym}");
            assert_eq!(n(&one, TemporalNext::Trace), 6, "P, symmetry {sym}");
            assert_eq!(n(&one, TemporalNext::Init), 2, "I, symmetry {sym}");
            assert_eq!(n(&one, TemporalNext::Fork(1)), 2, "F1, symmetry {sym}");
            assert_eq!(n(&one, TemporalNext::Fork(2)), 1, "F2, symmetry {sym}");
            assert_eq!(n(&conf, TemporalNext::Config), 3, "C, symmetry {sym}");
        }
    }

    #[test]
    fn temporal_fork_keeps_the_prefix_and_rules_out_new_trace_like_java() {
        let w = world("tnext_fork", "sig Node {}\nvar sig On in Node {}\nrun { one Node } for 1 but 2 steps");
        let opt = Options { want_instance: true, ..Options::default() };
        let first = execute_command(&w, 0, &opt).unwrap();
        assert!(first.has_configs());
        let s0 = first.instance().unwrap().states[0].clone();
        let mut en = first.temporal_enumeration().unwrap();
        assert!(en.trace_allowed());
        // New Fork while state 0 is shown: the same state 0, another state 1
        let f = next_temporal_solution(&w, 0, &opt, &mut en, TemporalNext::Fork(1), None).unwrap();
        assert!(f.sat);
        assert_eq!(f.instance().unwrap().states[0], s0);
        // VizGUI disables New Trace after a fork; Pardinus refuses nextP
        assert!(!en.trace_allowed());
        assert!(next_temporal_solution(&w, 0, &opt, &mut en, TemporalNext::Trace, None).is_err());
        // New Config starts over: New Trace again
        let c = next_temporal_solution(&w, 0, &opt, &mut en, TemporalNext::Config, None).unwrap();
        assert!(!c.sat, "a single configuration");
        assert!(en.trace_allowed());
    }
}

#[cfg(test)]
mod stop_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn world(src: &str) -> World {
        let dir = std::env::temp_dir().join(format!("alloy_rs_stop_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("s.als");
        std::fs::write(&f, src).unwrap();
        alloy_core::parse_everything_from_file(&f).unwrap()
    }

    #[test]
    fn a_raised_stop_flag_gives_up_with_the_stop_message() {
        let w = world("sig A {}\nrun {} for 3");
        let flag = Arc::new(AtomicBool::new(true));
        let Err(e) = execute_command_with_stop(&w, 0, &Options::default(), Some(flag)) else {
            panic!("a raised stop flag must not solve")
        };
        assert_eq!(e.kind, ErrorKind::Other);
        assert_eq!(e.msg, STOPPED_MSG);
        // without the flag the same command solves
        let flag = Arc::new(AtomicBool::new(false));
        assert!(execute_command_with_stop(&w, 0, &Options::default(), Some(flag.clone())).unwrap().sat);
        assert!(!flag.load(Ordering::Relaxed));
    }

    /// Manual check (slow): `cargo test -p alloytools-rs-translate --release -- --ignored stop_during_a_long_solve`.
    /// hotel4 #0 takes Java ~46 s; raising the flag after 300 ms must end the run within a few seconds.
    #[test]
    #[ignore]
    fn stop_during_a_long_solve() {
        // a static problem (portfolio solver) and a temporal one (Pardinus' trace-length loop)
        stop_after_300ms("../../reference/models/software-abstractions-book/chapter6/hotel4.als", 0);
        stop_after_300ms("../../reference/alloy-java/org.alloytools.alloy.extra/extra/models/examples/temporal/buffer.als", 4);
    }

    fn stop_after_300ms(rel: &str, idx: usize) {
        let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
        let w = alloy_core::parse_everything_from_file(&f).unwrap();
        let flag = Arc::new(AtomicBool::new(false));
        let f2 = flag.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            f2.store(true, Ordering::Relaxed);
        });
        let t0 = std::time::Instant::now();
        let r = execute_command_with_stop(&w, idx, &Options::default(), Some(flag));
        let took = t0.elapsed();
        eprintln!("{rel}#{idx}: stopped after {took:?}: {}", r.as_ref().err().map_or("finished".to_string(), |e| e.msg.clone()));
        assert!(took < std::time::Duration::from_secs(5), "took {took:?}");
        assert!(matches!(r, Err(ref e) if e.msg == STOPPED_MSG));
    }
}

#[cfg(test)]
mod temporal_tests {
    use super::*;

    fn run(src: &str, idx: usize) -> Result<Solution, AlloyError> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("alloy_rs_temporal_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("t.als");
        std::fs::write(&f, src).unwrap();
        let world = alloy_core::parse_everything_from_file(&f)?;
        execute_command(&world, idx, &Options::default())
    }

    #[test]
    fn eventually_needs_a_trace_and_always_can_stutter() {
        let src = [
            "var sig P {}",
            "run a { eventually some P } for 2",
            "check b { always (some P implies once some P) } for 2",
            "run c { always no P and eventually some P } for 2",
        ]
        .join(
            "
",
        );
        assert!(run(&src, 0).unwrap().sat);
        assert!(!run(&src, 1).unwrap().sat);
        assert!(!run(&src, 2).unwrap().sat);
    }

    #[test]
    fn past_operators_see_the_prefix_and_prime_wraps_to_the_loop() {
        let src = [
            "var sig P {}",
            "fact { some P and always (some P implies after no P) }",
            "run a { eventually (no P and once some P) } for 2",
            "run b { always some P } for 2",
        ]
        .join(
            "
",
        );
        assert!(run(&src, 0).unwrap().sat);
        assert!(!run(&src, 1).unwrap().sat);
    }

    #[test]
    fn unbounded_steps_are_an_error() {
        let src = "var sig P {}
run a { some P } for 2 but 1.. steps
";
        assert!(run(src, 0).is_err());
    }

    fn count_src(files: &[(&str, &str)], main_file: &str, idx: usize, limit: u32) -> Result<(u32, bool), AlloyError> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1000);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("alloy_rs_count_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, content) in files {
            std::fs::write(dir.join(name), content).unwrap();
        }
        let world = alloy_core::parse_everything_from_file(&dir.join(main_file))?;
        let mut opt = Options::default();
        opt.symmetry = 0;
        opt.want_instance = false;
        count_solutions(&world, idx, &opt, limit)
    }

    #[test]
    fn enum_ordering_is_prebound_in_count() {
        // 3-element enum has a single fixed declaration order (A -> B -> C), not 3! = 6 permutations.
        let src = "\
enum E { A, B, C }
sig X { e: one E }
run {} for exactly 1 X
run { A.next = B and B.next = C and no C.next } for exactly 1 X
run { B.next = A } for exactly 1 X
";
        assert_eq!(count_src(&[("m.als", src)], "m.als", 0, 100).unwrap(), (3, false));
        assert_eq!(count_src(&[("m.als", src)], "m.als", 1, 100).unwrap(), (3, false));
        assert_eq!(count_src(&[("m.als", src)], "m.als", 2, 100).unwrap(), (0, false));
    }

    #[test]
    fn temporal_count_handles_enum_and_duplicate_static_relation_names() {
        // Two module instances declare static fields with the same label (`this/Box.v`) in a temporal model.
        let helper = "\
module helper[T]
one sig Box { v: one T }
";
        let main = "\
open helper[A] as h1
open helper[B] as h2
enum Color { Red, Green }
sig A {}
sig B {}
var sig P in A {}
run {} for exactly 2 A, exactly 2 B, 2 steps
";
        let (c, capped) = count_src(&[("helper.als", helper), ("main.als", main)], "main.als", 0, 100).unwrap();
        assert!(c > 0 && !capped, "expected positive finite trace count, got ({c}, {capped})");
    }

    fn run_opt(src: &str, idx: usize, opt: &Options) -> Result<Solution, AlloyError> {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(2000);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("alloy_rs_opts_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("o.als");
        std::fs::write(&f, src).unwrap();
        let world = alloy_core::parse_everything_from_file(&f)?;
        execute_command(&world, idx, opt)
    }

    #[test]
    fn options_skolem_depth_symmetry_and_unrolls_are_wired() {
        // skolem_depth = -1 disables skolem constants (so no `skolem:$x` in instance)
        let src_sk = "sig A {}\nrun { some a: A | some a } for 2\n";
        let s0 = run_opt(src_sk, 0, &Options::default()).unwrap();
        assert!(s0.sat);
        assert!(s0.instance().unwrap().states[0].keys().any(|k| k.starts_with("skolem:")));
        let mut opt_nosk = Options::default();
        opt_nosk.skolem_depth = -1;
        let s1 = run_opt(src_sk, 0, &opt_nosk).unwrap();
        assert!(s1.sat);
        assert!(!s1.instance().unwrap().states[0].keys().any(|k| k.starts_with("skolem:")));

        // symmetry = 0 works cleanly
        let mut opt_nosym = Options::default();
        opt_nosym.symmetry = 0;
        assert!(run_opt(src_sk, 0, &opt_nosym).unwrap().sat);

        // unrolls < 0 rejects recursive preds; unrolls >= 0 unrolls up to bound
        let src_rec = "pred p[n: Int] { n > 0 => p[minus[n, 1]] else n = 0 }\nrun { p[1] } for 4 int\n";
        assert!(run_opt(src_rec, 0, &Options::default()).is_err());
        let mut opt_unroll = Options::default();
        opt_unroll.unrolls = 2;
        assert!(run_opt(src_rec, 0, &opt_unroll).unwrap().sat);
    }
}

/// Differences from Java found by `tools/fuzz/fuzz.py` (expected values: Java Alloy 6.2.0 on the same text).
#[cfg(test)]
mod fuzz_regressions {
    use super::*;

    fn world(name: &str, src: &str) -> World {
        let dir = std::env::temp_dir().join(format!("alloy_rs_fuzz_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("f.als");
        std::fs::write(&f, src).unwrap();
        alloy_core::parse_everything_from_file(&f).unwrap()
    }

    fn error_of(w: &World, idx: usize) -> String {
        match execute_command(w, idx, &Options::default()) {
            Err(e) => {
                assert_eq!(e.kind, ErrorKind::Syntax, "{}", e.msg);
                e.msg
            }
            Ok(s) => panic!("command {idx}: expected Java's error, got sat={}", s.sat),
        }
    }

    #[test]
    fn scope_checks_of_javas_scope_computer() {
        let w = world(
            "scopes",
            "sig A {}\nsig B in A {}\nlone sig D {}\nsome sig E {}\none sig F {}\nvar one sig G {}\n\
             run {} for 2 but 2 B\nrun {} for 2 but 3 D\nrun {} for 2 but 0 E\nrun {} for 2 but 2 F\n\
             run {} for 2 but 2 A, 3 A\nrun {} for 2 but 3 String\nrun {} for 2 but 2 G\nrun {} for 2 but 31 int\n",
        );
        assert_eq!(error_of(&w, 0), "Cannot specify a scope for a subset signature \"this/B\"");
        assert_eq!(error_of(&w, 1), "Sig \"this/D\" has the multiplicity of \"lone\", so its scope must 0 or 1, and cannot be 3");
        assert_eq!(error_of(&w, 2), "Sig \"this/E\" has the multiplicity of \"some\", so its scope must 1 or above, and cannot be 0");
        assert_eq!(error_of(&w, 3), "Sig \"this/F\" has the multiplicity of \"one\", so its scope must be 1, and cannot be 2");
        assert_eq!(error_of(&w, 4), "Sig \"this/A\" already has a scope of 2, so we cannot set it to be 3");
        assert_eq!(error_of(&w, 5), "Sig \"String\" must have an exact scope.");
        // a `var one` sig is not forced to one atom
        assert!(execute_command(&w, 6, &Options::default()).unwrap().sat);
        assert_eq!(error_of(&w, 7), "Cannot specify a bitwidth greater than 30");
    }

    #[test]
    fn a_command_is_temporal_like_javas_is_temporal_model() {
        // the temporal operator is in a predicate no command formula reaches (Java does not follow calls)
        let w = world(
            "temporal",
            "sig A {}\npred p { always some A }\npred b { before some A }\nfact { some A }\n\
             run {} for 2\nrun p for 2\nrun { b } for 2\nrun {} for 2 but 3 steps\n",
        );
        let opt = Options::default();
        let s0 = execute_command(&w, 0, &opt).unwrap();
        assert!(s0.sat && !s0.temporal);
        assert_eq!(count_solutions(&w, 0, &opt, 20).unwrap(), (3, false));
        assert!(execute_command(&w, 1, &opt).unwrap().temporal);
        // a static problem ignores the temporal operator (Pardinus FOL2BoolTranslator): `before some A` = `some A`
        let mut vopt = Options::default();
        vopt.verify = true;
        let s2 = execute_command(&w, 2, &vopt).unwrap();
        assert!(s2.sat && !s2.temporal);
        assert_eq!(count_solutions(&w, 2, &opt, 20).unwrap(), (3, false));
        assert_eq!(error_of(&w, 3), "You cannot set a scope on \"steps\" in static models.");
    }

    #[test]
    fn temporal_count_from_a_minimum_trace_length_like_pardinus_next_p() {
        // Java `A4Solution.next()` = Pardinus `nextP`: from `min` steps, an answer blocks only itself at its own
        // length and its unrollings at the later ones
        let w = world(
            "tcount",
            "sig A { var f: lone A }
var sig B in A {}
             run {} for 1 but 2..2 steps
run {} for 1 but 3..3 steps
run {} for 1 but 2..4 steps
             run {} for 1 but 3..6 steps
run { some f } for 1 but 2..2 steps
             run { some A and no f and always (f' = A->A - f) } for 1 but 2..5 steps
run {} for 1 but 2 steps
",
        );
        let opt = Options::default();
        let counts: Vec<u32> = (0..7).map(|i| count_solutions(&w, i, &opt, 60).unwrap().0).collect();
        assert_eq!(counts, vec![2, 3, 3, 5, 16, 56, 1]); // Java Alloy 6.2.0 --count 60 --symmetry 0
    }

    #[test]
    fn a_sig_scope_is_raised_to_its_children_atoms() {
        // Java ScopeComputer.computeLowerBound: `sig2scope.put(sig, lower)` (the bounds see the raised scope)
        let w = world(
            "raise",
            "sig A {}
sig B extends A {}
abstract sig C extends A {}
run {} for 3 but exactly 3 C, 1 A
",
        );
        assert!(execute_command(&w, 0, &Options::default()).unwrap().sat);
    }

    #[test]
    fn body_type_errors_precede_command_scope_errors() {
        // Java CompModule.resolveAll throws the errors of bodies and facts before resolveCommands runs
        let calls = "sig A {}\nsig B {}\nfun f[x: A]: A { x }\nfun f[x: A, y: A]: A { x }\nfact { some f[B] }\n";
        let w = world("order1", &format!("{calls}run {{}} for 3 but 2 C\n"));
        let e = check_types(&w).unwrap_err();
        assert_eq!((e.kind, e.pos.map(|p| (p.line, p.col))), (ErrorKind::Type, Some((5, 13))));
        let w = world("order2", "sig A {}\nrun {} for 3 but 2 C\n");
        let e = check_types(&w).unwrap_err();
        assert_eq!((e.kind, e.msg.as_str()), (ErrorKind::Syntax, "The sig \"C\" cannot be found."));
    }
}
