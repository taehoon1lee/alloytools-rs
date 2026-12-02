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
    /// Next can ask for another instance (static SAT answers; temporal ones: Java's New Config/... not ported)
    pub can_next: bool,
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
/// What `execute` / `next` return: the DTO, the instance XML (for `visualize`) and the answer's primary assignment
/// (what Next blocks).
pub type RunResult = (RunDto, Option<String>, Option<Vec<bool>>);

/// `stop`: raised by the Stop button (Java SimpleGUI's Stop); the run then ends with an error of kind `stopped`.
pub fn execute(
    path: &Path,
    text: &str,
    index: usize,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    run(path, text, index, &[], stop)
}

/// Java's Next (`A4Solution.next()`): the same command on the same text, blocking the `blocked` answers shown so far.
/// `sat == Some(false)` = "There are no more satisfying instances."
pub fn next(
    path: &Path,
    text: &str,
    index: usize,
    blocked: &[Vec<bool>],
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> RunResult {
    run(path, text, index, blocked, stop)
}

fn run(
    path: &Path,
    text: &str,
    index: usize,
    blocked: &[Vec<bool>],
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
    let mut primary = None;
    let result = if blocked.is_empty() {
        alloy_translate::execute_command_with_stop(&world, index, &opts, stop)
    } else {
        alloy_translate::next_solution(&world, index, &opts, blocked, stop)
    };
    match result {
        Ok(sol) => {
            xml = if sol.sat { sol.to_xml() } else { None };
            primary = sol.primary_model().cloned();
            out.answer = if sol.sat { blocked.len() as u32 + 1 } else { 0 };
            out.can_next = sol.sat && !sol.temporal && primary.is_some();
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
    (out, xml, primary)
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
}
