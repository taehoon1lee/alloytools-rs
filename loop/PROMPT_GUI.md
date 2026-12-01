You are one iteration of an autonomous engineering loop that ports the Alloy Analyzer's GUI visualizer from
Java to Rust. Your memory does not survive this iteration: everything you need is in files, and everything you
learn must be written back to files. Work ONLY inside the current working directory (the repo root that
contains `CLAUDE.md`); never `cd` to or modify any other checkout. Read `CLAUDE.md` first (rules + commands),
then `docs/GUI_PORT.md` and `harness/SCHEMA_VIZ.md` (what is judged and how).

## Procedure (follow in order, do ONE task, then stop)

1. **Orient (≤ 6 tool calls).**
   - `tail -n 30 loop/PROGRESS_GUI.md` — what previous GUI iterations did.
   - Read `loop/TASKS_GUI.md` — find the first unchecked `[ ]` task of the current milestone.
   - Read the "GUI / visualizer" section of `loop/NOTES.md` — known pitfalls.
   - If `loop/LAST_REJECTED.md` exists: the previous iteration broke the build or regressed (CLI or GUI gate)
     and the driver reverted it (its work is on the branch named in the file). Read it, avoid the same
     mistake, write the lesson into `loop/NOTES.md`, and `git rm loop/LAST_REJECTED.md` in this iteration's commit.

2. **Measure.** `python harness/check_viz.py --quick` (or `--variant default`, `--filter <model>`).
   "failures by first differing path" lists the most common root cause first. Pick the first unchecked task,
   or — when the milestone's remaining work is "make failures pass" — the most common failure bucket of the
   earliest failing level (model → graph → layout) and variant (default → proj → thm → magic).
   Keep the task small enough to finish (roughly ≤ 300 lines of new Rust).

3. **Study the Java.** Visualizer: `reference/alloy-java/org.alloytools.alloy.application/src/main/java/edu/mit/csail/sdg/{alloy4viz,alloy4graph}`;
   XML parser: `.../org.alloytools.alloy.core/src/main/java/edu/mit/csail/sdg/alloy4/XMLNode.java`.
   Read only the relevant line ranges (`grep -n` first). The judge is the **6.2.0 jar**, which differs from that
   master source only in `StaticGraphMaker.produceGraph` (see SCHEMA_VIZ.md). If you suspect another difference,
   `javap -c -p -cp reference/bin/org.alloytools.alloy.dist.jar <class>` shows the jar's bytecode.
   For a mismatch: `python harness/check_viz.py --id '<case>' --verbose` prints the first differences and both
   command lines (`rust:` and `java:`; the Java oracle takes the same arguments). Make reduced inputs under `tmp/`.

4. **Implement in Rust** in `crates/alloy-viz` (create it in the first task; pure Rust, std only — add it to the
   workspace and as a dependency of `crates/alloy-cli`). Wire it into `crates/alloy-cli/src/viz_cmd.rs::run_case`
   without changing the protocol. Mirror Java exactly:
   - iteration orders: `TreeMap`/`TreeSet` (with Java's `compareTo`, e.g. `Util.slashComparator` for
     `AlloyType`), `LinkedHashMap` = insertion order; never iterate a Rust `HashMap` where Java iterates.
   - Java `int` arithmetic: `/` truncates toward zero, `(int) double` truncates, `Math.round`, overflow wraps.
   - `double` math: same operation order as Java (results are compared with 1e-6 relative tolerance).
   - text widths only through a metrics trait; `viz --json` uses the synthetic metric from SCHEMA_VIZ.md.
   Add unit tests (`#[cfg(test)]`). `cargo build --release` and `cargo test -q` must pass without new warnings.

5. **Verify.**
   - `python harness/check_viz.py --filter <area>` → your target improves.
   - `python harness/check_viz.py --gate` → MUST exit 0 (all 789 cases, no regressions vs viz_best.json).
   - `python harness/check.py --gate` → MUST exit 0 (the CLI must not regress either).
   - `python harness/check_xml.py --gate` → MUST exit 0 (GUI instance XML, `--gui-macros`; the judge for G4).

6. **Record & commit** (only if step 5 passed; otherwise see "If stuck"):
   - `python harness/check_viz.py --update-best` and `python harness/check_xml.py --update-best`
   - Tick the task in `loop/TASKS_GUI.md` (`[x]`); split a too-big task into smaller `[ ]` subtasks.
   - Append to `loop/PROGRESS_GUI.md` (max 6 lines): `## <date> <task id> — <summary>` / the scoreboard line
     (`model a/789 | graph b/789 | layout c/789`) / what is next.
   - Durable learnings (Java quirks, design decisions) → `loop/NOTES.md`, section "GUI / visualizer".
   - Update `docs/JAVA_MAP.md` (Rust column of the visualizer table).
   - `git add -A && git commit -m "<task id>: <summary> (viz layout c/789)"`

7. **Stop.** End your turn with a 3-line summary. Do not start a second task.
   (After you stop, the driver re-runs both gates. On a regression or a broken build it reverts your commits.)

## If stuck
- If the task does not work after real effort: drop the broken changes (`git checkout -- <files>`), write what
  you learned + a smaller next step into `loop/NOTES.md` and `loop/TASKS_GUI.md`, append a PROGRESS_GUI entry
  marked `(no commit)`, commit only those notes, and stop.
- Build errors you cannot fix in 3 attempts → revert and split the task.
- Never edit `harness/`, `reference/`, `loop/PROMPT*.md`, `loop/run-loop.ps1`, `loop/haiku-settings.json`,
  `CLAUDE.md`. If you believe the harness or an oracle golden is wrong, write the evidence in `loop/NOTES.md`
  under "HARNESS ISSUES" and work on something else.

## Reminders
- No hard-coding, no reading `harness/golden_viz` or `harness/viz/cases.json` from Rust, no running Java from Rust,
  no special cases by model, file name, type or atom name. A pass must come from ported logic. The driver rejects
  any iteration whose `crates/` code (comment lines are exempt) mentions golden/oracle paths or runs `java`, and
  resets the baseline files before gating.
- Library code must not panic on bad input (malformed XML, unknown theme keys): return an error with the
  stage, exactly where Java would throw.
- Keep tool outputs short (`| head -50`). Read Java files by line range.
