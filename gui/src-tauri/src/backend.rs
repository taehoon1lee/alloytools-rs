//! What the UI asks the analyzer: plain functions over `alloy-core` / `alloy-translate`, kept free of Tauri so
//! they are unit-testable. The DTOs are the IPC contract; `gui/src/backend.ts` mirrors them.
//!
//! Java counterpart: `alloy4whole/SimpleGUI` (`doRun` → `SimpleReporter`), which parses the editor snapshot
//! (`CompUtil.parseEverything_fromFile(rep, text.takeSnapshot(), file)`) and runs one command.

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Same as the CLI: deep recursion in the translators needs a big stack (reserved, not committed).
const ANALYZER_STACK: usize = 1024 * 1024 * 1024;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct ErrorDto {
    /// `syntax_error` | `type_error` | `error` | `unsupported` | `internal`
    pub kind: String,
    pub msg: String,
    /// file of the position ("" if unknown); 1-based line/col, -1 if unknown
    pub file: String,
    pub line: i32,
    pub col: i32,
}

impl From<&alloy_core::AlloyError> for ErrorDto {
    fn from(e: &alloy_core::AlloyError) -> Self {
        let (file, line, col) = match &e.pos {
            Some(p) => (p.file.clone(), p.line, p.col),
            None => (String::new(), -1, -1),
        };
        ErrorDto { kind: e.status_str().to_string(), msg: e.msg.clone(), file, line, col }
    }
}

impl ErrorDto {
    fn internal(msg: impl Into<String>) -> Self {
        ErrorDto { kind: "internal".into(), msg: msg.into(), file: String::new(), line: -1, col: -1 }
    }
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct CommandDto {
    pub index: usize,
    pub label: String,
    /// `run` | `check`
    pub kind: &'static str,
    pub expects: i32,
    /// Java `Command.toString()`
    pub scope: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Analysis {
    pub commands: Vec<CommandDto>,
    pub error: Option<ErrorDto>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct InstanceDto {
    pub trace_length: i32,
    pub loop_state: i32,
    /// one map per state: `this/Sig`, `this/Sig.field`, `skolem:$x` → tuples of atom names
    pub states: Vec<BTreeMap<String, Vec<Vec<String>>>>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct RunDto {
    pub command: Option<CommandDto>,
    /// None when the command could not be run (see `error`)
    pub sat: Option<bool>,
    pub temporal: bool,
    pub translate_ms: f64,
    pub solve_ms: f64,
    pub instance: Option<InstanceDto>,
    pub error: Option<ErrorDto>,
    /// handle for `visualize` (0 = nothing to visualize); set by the Tauri layer
    pub run_id: u64,
    /// 1 for the first answer of a run, 2.. for the answers of Next (0 when there is no answer)
    pub answer: u32,
    /// Next can ask for another instance (static SAT answers)
    pub can_next: bool,
    /// temporal SAT answers: which of Java VizGUI's New Config / New Trace / New Init / New Fork are enabled
    pub temporal_next: Option<TemporalNextDto>,
}

/// Java VizGUI's buttons for a temporal instance (`updateDisplay`): New Init and New Fork are always enabled.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct TemporalNextDto {
    /// New Config: `A4Solution.hasConfigs()` (some static user sig or static field)
    pub config: bool,
    /// New Trace: not after New Init / New Fork (`seg_iteration`; Pardinus refuses `nextP` then)
    pub trace: bool,
}

/// What continues a run: Java's Next blocks the static answers shown so far (their primary assignments) on the
/// chain's kept incremental solver; a temporal run continues its Pardinus iteration (`A4Solution.fork`), with the
/// number of answers shown so far.
#[derive(Debug, Clone)]
pub enum Continuation {
    Static { blocked: Vec<Vec<bool>>, solver: alloy_translate::NextSolver },
    Temporal { en: alloy_translate::TemporalEnumeration, answers: u32 },
}

/// Which answer to compute: the first one, Java's Next of a static run, or one of VizGUI's temporal buttons.
enum Mode<'a> {
    First,
    Static(&'a [Vec<bool>], alloy_translate::NextSolver),
    Temporal { en: alloy_translate::TemporalEnumeration, answers: u32, op: alloy_translate::TemporalNext },
}

fn commands(world: &alloy_core::World) -> Vec<CommandDto> {
    world
        .commands()
        .iter()
        .enumerate()
        .map(|(index, c)| CommandDto {
            index,
            label: c.label.clone(),
            kind: if c.check { "check" } else { "run" },
            expects: c.expects,
            scope: c.scope_string.clone(),
        })
        .collect()
}

/// Parses and type-checks the editor text of `path` (opened modules are read from disk). Like Java (and the
/// CLI's `load_type_error`), a load-time type error rejects the whole file: no commands are offered.
pub fn analyze(path: &Path, text: &str) -> Analysis {
    let checked = alloy_core::parse_everything_from_text(path, text)
        .and_then(|world| alloy_translate::check_types(&world).map(|()| world));
    match checked {
        Ok(world) => Analysis { commands: commands(&world), error: None },
        Err(e) => Analysis { commands: Vec::new(), error: Some((&e).into()) },
    }
}

/// Runs command `index` of the editor text of `path` with default options (Java `A4Options` defaults). A SAT result
/// also returns the instance XML as SimpleGUI writes it (`$name` macro skolems; harness/check_xml.py), which the
/// graph view feeds to the visualizer.
/// What `execute` / `next` / `next_temporal` return: the DTO, the instance XML (for `visualize`) and what continues
/// the run (after "no more instances" too: a temporal iteration changes even then, like Java's).
pub type RunResult = (RunDto, Option<String>, Option<Continuation>);

/// `stop`: raised by the Stop button (Java SimpleGUI's Stop); the run then ends with an error of kind `stopped`.
pub fn execute(
    path: &Path,
    text: &str,
    index: usize,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    run(path, text, index, Mode::First, stop)
}

/// Java's Next (`A4Solution.next()`): the same command on the same text, blocking the `blocked` answers shown so far,
/// on the chain's kept `solver`. `sat == Some(false)` = "There are no more satisfying instances."
pub fn next(
    path: &Path,
    text: &str,
    index: usize,
    blocked: &[Vec<bool>],
    solver: alloy_translate::NextSolver,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    run(path, text, index, Mode::Static(blocked, solver), stop)
}

/// Java VizGUI's New Config / New Trace / New Init / New Fork (`A4Solution.fork`) on a temporal run whose iteration
/// is `en` (`answers` shown so far). `sat == Some(false)` = "There are no more satisfying instances."
pub fn next_temporal(
    path: &Path,
    text: &str,
    index: usize,
    en: alloy_translate::TemporalEnumeration,
    answers: u32,
    op: alloy_translate::TemporalNext,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    run(path, text, index, Mode::Temporal { en, answers, op }, stop)
}

/// The IPC name of a temporal button (`gui/src/backend.ts` `TemporalOp`); `state` = the state New Fork changes
/// (VizGUI: the shown state + 1).
pub fn temporal_op(op: &str, state: u32) -> Option<alloy_translate::TemporalNext> {
    use alloy_translate::TemporalNext::*;
    match op {
        "config" => Some(Config),
        "trace" => Some(Trace),
        "init" => Some(Init),
        "fork" => Some(Fork(state)),
        _ => None,
    }
}

fn run(
    path: &Path,
    text: &str,
    index: usize,
    mode: Mode<'_>,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    let mut out = RunDto {
        command: None,
        sat: None,
        temporal: false,
        translate_ms: 0.0,
        solve_ms: 0.0,
        instance: None,
        error: None,
        run_id: 0,
        answer: 0,
        can_next: false,
        temporal_next: None,
    };
    let world = match alloy_core::parse_everything_from_text(path, text) {
        Ok(w) => w,
        Err(e) => {
            out.error = Some((&e).into());
            return (out, None, None);
        }
    };
    out.command = commands(&world).into_iter().nth(index);
    if out.command.is_none() {
        out.error = Some(ErrorDto::internal(format!("no command #{index} (the model has {})", world.commands().len())));
        return (out, None, None);
    }
    let opts = alloy_translate::Options { want_xml: true, gui_macros: true, ..alloy_translate::Options::default() };
    let mut xml = None;
    let mut cont = None;
    // the answers shown before this one; VizGUI's seg_iteration (New Init / New Fork)
    let (shown, seg_iteration) = match &mode {
        Mode::First => (0, false),
        Mode::Static(blocked, _) => (blocked.len() as u32, false),
        Mode::Temporal { answers, op, .. } => {
            (*answers, matches!(op, alloy_translate::TemporalNext::Init | alloy_translate::TemporalNext::Fork(_)))
        }
    };
    let result = match mode {
        Mode::First => alloy_translate::execute_command_with_stop(&world, index, &opts, stop).map(|sol| {
            let c = if !sol.sat {
                None
            } else if let Some(en) = sol.temporal_enumeration() {
                Some(Continuation::Temporal { en, answers: 1 })
            } else {
                sol.primary_model().map(|m| Continuation::Static {
                    blocked: vec![m.clone()],
                    solver: alloy_translate::NextSolver::default(),
                })
            };
            (sol, c)
        }),
        Mode::Static(blocked, solver) => {
            alloy_translate::next_solution_kept(&world, index, &opts, blocked, &solver, stop).map(|sol| {
                let mut b = blocked.to_vec();
                if sol.sat {
                    b.push(sol.primary_model().cloned().unwrap_or_default());
                }
                (sol, Some(Continuation::Static { blocked: b, solver }))
            })
        }
        Mode::Temporal { mut en, answers, op } => {
            alloy_translate::next_temporal_solution(&world, index, &opts, &mut en, op, stop).map(|sol| {
                let answers = if sol.sat { answers + 1 } else { answers };
                (sol, Some(Continuation::Temporal { en, answers }))
            })
        }
    };
    match result {
        Ok((sol, c)) => {
            xml = if sol.sat { sol.to_xml() } else { None };
            out.answer = if sol.sat { shown + 1 } else { 0 };
            out.can_next = sol.sat && matches!(c, Some(Continuation::Static { .. }));
            if sol.sat && matches!(c, Some(Continuation::Temporal { .. })) {
                out.temporal_next = Some(TemporalNextDto { config: sol.has_configs(), trace: !seg_iteration });
            }
            cont = c;
            out.sat = Some(sol.sat);
            out.temporal = sol.temporal;
            out.translate_ms = sol.translate_ms;
            out.solve_ms = sol.solve_ms;
            out.instance = sol.instance().map(|i| InstanceDto {
                trace_length: i.trace_length,
                loop_state: i.loop_state,
                states: i.states,
            });
        }
        Err(e) if e.msg == alloy_translate::STOPPED_MSG => {
            out.error = Some(ErrorDto { kind: "stopped".into(), msg: e.msg.clone(), file: String::new(), line: -1, col: -1 })
        }
        Err(e) => out.error = Some((&e).into()),
    }
    (out, xml, cont)
}

/// Runs `f` on a fresh thread with the analyzer's stack; a panic becomes an `internal` error.
pub fn on_analyzer_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, ErrorDto> {
    let handle = std::thread::Builder::new()
        .name("alloy-analyzer".into())
        .stack_size(ANALYZER_STACK)
        .spawn(f)
        .map_err(|e| ErrorDto::internal(format!("cannot start the analyzer thread: {e}")))?;
    handle.join().map_err(|p| {
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "unknown panic".into());
        ErrorDto::internal(format!("the analyzer crashed: {msg}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn model(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/models").join(rel)
    }

    #[test]
    fn analyze_lists_commands_like_the_cli() {
        let p = model("software-abstractions-book/chapter2/addressBook2a.als");
        let a = analyze(&p, &std::fs::read_to_string(&p).unwrap());
        assert_eq!(a.error, None);
        assert_eq!(a.commands.len(), 1);
        assert_eq!((a.commands[0].label.as_str(), a.commands[0].kind), ("show", "run"));
    }

    #[test]
    fn analyze_reports_syntax_errors_with_positions() {
        let p = model("software-abstractions-book/chapter2/addressBook2a.als");
        let a = analyze(&p, "sig A {\n  f: \n");
        let e = a.error.expect("syntax error");
        assert_eq!(e.kind, "syntax_error");
        assert!(e.line >= 2, "{e:?}");
        assert!(a.commands.is_empty());
    }

    #[test]
    fn analyze_reports_load_time_type_errors_like_the_cli() {
        // a file-level type error (golden status type_error): no commands, error kind type_error
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/models/utilities/types/sequniv.als");
        if let Ok(text) = std::fs::read_to_string(&p) {
            let a = on_analyzer_stack(move || analyze(&p, &text)).unwrap();
            assert_eq!(a.error.as_ref().map(|e| e.kind.as_str()), Some("type_error"), "{a:?}");
            assert!(a.commands.is_empty());
        }
        // and a type error the parser accepts: an undefined name in a fact
        let p = model("software-abstractions-book/chapter2/addressBook2a.als");
        let text = format!("{}\nfact {{ no undefinedName }}\n", std::fs::read_to_string(&p).unwrap());
        let a = on_analyzer_stack(move || analyze(&p, &text)).unwrap();
        assert_eq!(a.error.map(|e| e.kind), Some("type_error".to_string()));
    }

    #[test]
    fn execute_runs_the_editor_text_on_a_big_stack() {
        let p = model("software-abstractions-book/chapter2/addressBook2a.als");
        let text = std::fs::read_to_string(&p).unwrap();
        let (r, xml, _) = on_analyzer_stack(move || execute(&p, &text, 0, None)).unwrap();
        assert_eq!(r.error, None);
        assert!(xml.expect("SAT has an instance XML").contains("<instance"));
        assert_eq!(r.sat, Some(true));
        let inst = r.instance.expect("SAT has an instance");
        assert_eq!(inst.states.len(), 1);
        assert!(inst.states[0].keys().any(|k| k.starts_with("this/")), "{:?}", inst.states[0].keys());
    }

    #[test]
    fn execute_reports_bad_index_and_panics_as_errors() {
        let p = model("software-abstractions-book/chapter2/addressBook2a.als");
        let (r, _, _) = execute(&p, &std::fs::read_to_string(&p).unwrap(), 7, None);
        assert_eq!(r.error.map(|e| e.kind), Some("internal".to_string()));
        let crashed = on_analyzer_stack(|| -> u8 { panic!("boom") });
        assert!(crashed.unwrap_err().msg.contains("boom"));
    }

    fn temp_model(name: &str, src: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("alloy_gui_backend_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, src).unwrap();
        p
    }

    #[test]
    fn temporal_answers_continue_with_javas_buttons() {
        // one configuration (a single Node), traces of up to 2 steps: Java's counts are New Init 2, New Trace 6
        let src = "sig Node {}\nvar sig On in Node {}\nrun { one Node } for 1 but 2 steps\n";
        let p = temp_model("t.als", src);
        let (r, xml, cont) = on_analyzer_stack({
            let p = p.clone();
            move || execute(&p, src, 0, None)
        })
        .unwrap();
        assert_eq!((r.sat, r.temporal, r.answer, r.can_next), (Some(true), true, 1, false));
        assert!(xml.is_some());
        assert_eq!(r.temporal_next, Some(TemporalNextDto { config: true, trace: true }));
        let Some(Continuation::Temporal { en, answers: 1 }) = cont else { panic!("a temporal continuation") };
        // New Init: another initial state; VizGUI then disables New Trace
        let (r2, _, cont2) = next_temporal(&p, src, 0, en, 1, temporal_op("init", 0).unwrap(), None);
        assert_eq!((r2.sat, r2.answer), (Some(true), 2));
        assert_eq!(r2.temporal_next, Some(TemporalNextDto { config: true, trace: false }));
        let Some(Continuation::Temporal { en, answers: 2 }) = cont2 else { panic!("a temporal continuation") };
        // no third initial state: "no more instances", the iteration kept for the other buttons
        let (r3, xml3, cont3) = next_temporal(&p, src, 0, en, 2, temporal_op("init", 0).unwrap(), None);
        assert_eq!((r3.sat, r3.answer, r3.error.clone()), (Some(false), 0, None));
        assert!(xml3.is_none() && r3.temporal_next.is_none());
        assert!(matches!(cont3, Some(Continuation::Temporal { answers: 2, .. })));
        // New Trace from a fresh first answer: 6 traces in all
        let Some(Continuation::Temporal { mut en, .. }) = execute(&p, src, 0, None).2 else { panic!() };
        let mut n = 1;
        loop {
            let (r, _, c) = next_temporal(&p, src, 0, en, n, temporal_op("trace", 0).unwrap(), None);
            if r.sat != Some(true) {
                break;
            }
            n = r.answer;
            let Some(Continuation::Temporal { en: e, .. }) = c else { panic!() };
            en = e;
        }
        assert_eq!(n, 6);
        assert_eq!(temporal_op("fork", 3), Some(alloy_translate::TemporalNext::Fork(3)));
        assert_eq!(temporal_op("again", 0), None);
    }
}
