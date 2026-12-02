//! Port of `AlloyTextDocumentService.doRun` / `SimpleTask1.run` (the background run of one command) and of the
//! callback conversion `solverCallbackMsgToAlloyMsg` (the `SimpleReporter` callbacks, in Java's order).
//! Java: AlloyTextDocumentService.doRun, SimpleReporter.SimpleTask1.run, SimpleReporter.resultSAT/resultUNSAT/solve

use std::path::Path;

use alloy_core::World;
use alloy_translate::{execute_command, Options};
use serde_json::{json, Value};

/// lsp4j writes `AlloyLSMessageType` as its ordinal.
pub const RUN_IN_PROGRESS: i64 = 1;
pub const RUN_RESULT: i64 = 2;
pub const RUN_COMPLETED: i64 = 3;

/// The solver name shown in the `translate` line (the LSP masks it; this backend is batsat).
const SOLVER_NAME: &str = "batsat";
/// Java `A4Options.skolemDepth` as the LSP sets it from `SkolemDepth.get()` (its preference default is 1), shown
/// by the `translate` line. The exact pipeline solves only depth 0 (`skolem depth > 0 is not supported`), so the
/// run itself uses depth 0: the displayed value is Java's, the solving is not yet (see NOTES LSP G5.4i).
const LSP_SKOLEM_DEPTH: i32 = 1;

/// Java `AlloyLSMessage`: one `alloy/showExecutionOutput` notification.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecMsg {
    pub kind: i64,
    pub text: String,
    pub bold: bool,
    pub replace_last: bool,
    pub line_break: bool,
    pub link: Option<String>,
}

impl ExecMsg {
    fn new(kind: i64, text: impl Into<String>) -> Self {
        ExecMsg { kind, text: text.into(), bold: false, replace_last: false, line_break: true, link: None }
    }

    /// The notification params (`link` only when set, like Gson's omitted nulls).
    pub fn to_params(&self) -> Value {
        let mut v = json!({
            "messageType": self.kind,
            "message": self.text,
            "bold": self.bold,
            "replaceLast": self.replace_last,
            "lineBreak": self.line_break,
        });
        if let Some(link) = &self.link {
            v["link"] = json!(link);
        }
        v
    }
}

/// Messages of one run, and whether the run failed (Java rethrows the solver's exception, so `fail()` runs).
pub struct RunOutcome {
    pub messages: Vec<ExecMsg>,
    pub failed: bool,
}

/// Java `SimpleTask1.run` for command `index` (no warnings: the bundle runs only when the parse reported none).
/// `xml_dir` receives the instance file (Java: the per-run temp dir, `<i>.cnf.xml`).
pub fn run_command(world: &World, index: usize, xml_dir: &Path) -> RunOutcome {
    let mut msgs = vec![ExecMsg::new(RUN_IN_PROGRESS, "Starting the solver...\n\n")];
    let Some(cmd) = world.commands().get(index) else {
        return RunOutcome { messages: msgs, failed: true };
    };
    // Java: cb(out, "bold", "Executing \"" + cmd + "\"\n")
    let mut executing = ExecMsg::new(RUN_IN_PROGRESS, format!("Executing \"{}\"\n", cmd.scope_string));
    executing.bold = true;
    msgs.push(executing);

    let opts = Options { want_xml: true, want_instance: false, ..Options::default() };
    let sol = match execute_command(world, index, &opts) {
        Ok(sol) => sol,
        // Java: `exc` is rethrown after the bundle, so the worker calls fail()
        Err(_) => return RunOutcome { messages: msgs, failed: true },
    };

    // Java A4Solution: symmetry 0 when the command expects 1; SimpleReporter.translate prints "OFF" for 0
    let symmetry = if cmd.expects == 1 { 0 } else { opts.symmetry };
    let symmetry_text = if symmetry > 0 { symmetry.to_string() } else { "OFF".to_string() };
    let steps = if sol.temporal { format!(" Steps={}..{}", sol.min_trace, sol.max_trace) } else { String::new() };
    let skolem = if LSP_SKOLEM_DEPTH == 0 { String::new() } else { format!(" SkolemDepth={LSP_SKOLEM_DEPTH}") };
    msgs.push(ExecMsg::new(
        RUN_IN_PROGRESS,
        format!(
            "   Solver={SOLVER_NAME}{steps} Bitwidth={} MaxSeq={}{skolem} Symmetry={symmetry_text} Mode=batch\n   Generating CNF...\n",
            sol.bitwidth, sol.maxseq
        ),
    ));

    // Java SimpleReporter.solve: "N vars. N primary vars. N clauses. Nms." (clauses only when > 0)
    let total_ms = (sol.translate_ms + sol.solve_ms).round() as i64;
    // Java: startStep = the first trace length solved (min); seenStep = the largest one (temporal only)
    let mut stats = String::new();
    if sol.temporal && sol.seen_step > 0 {
        stats.push_str(&format!("{}..{} steps. ", sol.min_trace, sol.seen_step));
    }
    stats.push_str(&format!("{} vars. {} primary vars. ", sol.stats.vars, sol.stats.primary_vars));
    if sol.stats.clauses > 0 {
        stats.push_str(&format!("{} clauses. ", sol.stats.clauses));
    }
    stats.push_str(&format!("{total_ms}ms.\n"));
    msgs.push(ExecMsg::new(RUN_IN_PROGRESS, format!("   {stats}   Solving...\n")));

    let solve_ms = sol.solve_ms.round() as i64;
    if sol.sat {
        msgs.push(ExecMsg::new(RUN_IN_PROGRESS, "   Writing the XML file..."));
        // Java resultSAT: "Instance"/"Counterexample" (check), "Predicate"/"Assertion", "is consistent"/"is invalid"
        let mut result = ExecMsg::new(
            RUN_RESULT,
            format!(
                "   {} found. {}{}{}. ",
                if cmd.check { "Counterexample" } else { "Instance" },
                if cmd.check { "Assertion" } else { "Predicate" },
                if cmd.check { " is invalid" } else { " is consistent" },
                expects_suffix(cmd.expects, true)
            ),
        );
        result.bold = true;
        result.replace_last = true;
        result.line_break = false;
        result.link = write_xml(&sol, index, xml_dir);
        msgs.push(result);
    } else {
        // Java resultUNSAT (no core minimization): "No instance found" / "No counterexample found"
        let mut result = ExecMsg::new(
            RUN_RESULT,
            format!(
                "   {}. {}{}. ",
                if cmd.check { "No counterexample found" } else { "No instance found" },
                if cmd.check { "Assertion may be valid" } else { "Predicate may be inconsistent" },
                expects_suffix(cmd.expects, false)
            ),
        );
        result.bold = true;
        result.replace_last = true;
        result.line_break = false;
        msgs.push(result);
    }
    msgs.push(ExecMsg::new(RUN_RESULT, format!("{solve_ms}ms.\n\n")));
    RunOutcome { messages: msgs, failed: false }
}

/// Java: ", contrary to expectation" / ", as expected". A SAT result expects 0 for "contrary"; an UNSAT one 1.
fn expects_suffix(expects: i32, sat: bool) -> &'static str {
    match (expects, sat) {
        (0, true) | (1, false) => ", contrary to expectation",
        (1, true) | (0, false) => ", as expected",
        _ => "",
    }
}

/// Java `SimpleReporter.resultSAT`: the instance XML is written next to the run; the message links to it.
fn write_xml(sol: &alloy_translate::Solution, index: usize, dir: &Path) -> Option<String> {
    let xml = sol.to_xml()?;
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("{index}.cnf.xml"));
    std::fs::write(&path, xml).ok()?;
    Some(format!("XML: {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expects_suffix_follows_java() {
        assert_eq!(expects_suffix(0, true), ", contrary to expectation");
        assert_eq!(expects_suffix(1, true), ", as expected");
        assert_eq!(expects_suffix(1, false), ", contrary to expectation");
        assert_eq!(expects_suffix(0, false), ", as expected");
        assert_eq!(expects_suffix(-1, true), "");
    }

    #[test]
    fn params_omit_null_link() {
        let m = ExecMsg::new(RUN_COMPLETED, "");
        let v = m.to_params();
        assert_eq!(v["messageType"], 3);
        assert!(v.get("link").is_none());
    }
}
