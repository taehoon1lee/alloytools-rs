You are one iteration of an autonomous engineering loop that ports the Alloy language server (LSP) from Java to
Rust. Your memory does not survive this iteration: everything you need is in files, and everything you learn must
be written back to files. Work ONLY inside the current working directory (the repo root that contains `CLAUDE.md`);
never `cd` to or modify any other checkout. Read `CLAUDE.md` first (rules + commands), then
`harness/SCHEMA_LSP.md` (what is judged and how).

## Procedure (follow in order, do ONE task, then stop)

1. **Orient (≤ 6 tool calls).**
   - `tail -n 30 loop/PROGRESS_GUI.md` — what previous iterations did.
   - Read the "G5.4 — LSP port" section of `loop/TASKS_GUI.md` — take the first unchecked `[ ]` task
     (skip G5.4j, which is for the environment builder).
   - Read the "LSP" section of `loop/NOTES.md` (create it if missing) — known pitfalls.
   - If `loop/LAST_REJECTED.md` exists: the previous iteration broke the build or regressed a gate and the driver
     reverted it (its work is on the branch named in the file). Read it, avoid the same mistake, write the lesson
     into `loop/NOTES.md`, and `git rm loop/LAST_REJECTED.md` in this iteration's commit.

2. **Measure.** `python harness/check_lsp.py --quick` (≈ 20 sessions) or `--filter <model>` / `--cat <category>`.
   The scoreboard lists passes per category; "failures by category and first differing path" lists the most
   common root cause first. `python harness/check_lsp.py --id <session id> --cat <category> --verbose` prints, per
   failing step, the request, the first difference and both normalized answers (java / rust).
   Keep the task small enough to finish (roughly ≤ 300 lines of new Rust); split it in TASKS_GUI.md otherwise.

3. **Study the Java.** LSP: `reference/alloy-java/org.alloytools.alloy.lsp/src/main/java/org/alloytools/alloy/lsp/provider/`
   (`AlloyTextDocumentService.java`, `AlloyLanguageServerUtil.java`). Core it calls:
   `.../org.alloytools.alloy.core/src/main/java/edu/mit/csail/sdg/{parser/CompModule.java (find,
   visitExpressionsResilient), ast/*.java (referenced(), explain(), pos/labelPos/span), alloy4/Pos.java}`, grammar
   `.../org.alloytools.alloy.core/parser/Alloy.cup` (where each `Pos` is built and merged). Read only the relevant
   line ranges (`grep -n` first). The judge is the 6.2.0 jar; if you suspect the master source differs,
   `javap -c -p -cp reference/bin/org.alloytools.alloy.dist.jar <class>` shows the jar's bytecode.
   To see Java's live answer for a reduced model, drive the Java server the way the harness does:
   `python -c "import sys; sys.path.insert(0,'harness'); import lsp_common as L; ..."` with `L.LspProc(L.java_lsp_cmd())`
   (read-only use of the harness module; put scratch files under `tmp/`).

4. **Implement in Rust.** Server logic in `crates/alloy-lsp` (keep `rpc.rs` framing and `uri.rs` as they are unless a
   step proves them wrong); what belongs to the language (spans, `find`, `referenced`, `explain`, resolution mode 2)
   goes into `crates/alloy-core` with `// Java: Class.method` comments. Mirror Java exactly:
   - send notifications before the response of the request that triggers them, in Java's order;
   - port the side effects (module cache, diagnostics publish/clear, `showMessage` warnings), including quirks;
   - iteration orders: `LinkedHashMap`/`ArrayList` = insertion order; never iterate a Rust `HashMap` where Java
     iterates a list or a linked map;
   - LSP positions are 0-based UTF-16; Java `Pos` is 1-based (`x = character + 1`), ranges end at `x2` (exclusive).
   Add unit tests (`#[cfg(test)]`). `cargo build --release` and `cargo test -q` must pass without new warnings.

5. **Verify.**
   - `python harness/check_lsp.py --filter <area>` → your target category improves.
   - `python harness/check_lsp.py --gate` → MUST exit 0 (every session; no step of lsp_best.json may fail).
   - `python harness/check.py --gate` → MUST exit 0 (the CLI must not regress; alloy-core changes affect it).
   - `python harness/check_viz.py --gate --no-build` and `python harness/check_xml.py --gate --no-build` → MUST exit 0.

6. **Record & commit** (only if step 5 passed; otherwise see "If stuck"):
   - `python harness/check_lsp.py --update-best` (and the other `--update-best` if their numbers changed).
   - Tick the task in `loop/TASKS_GUI.md` (`[x]` + date + one line of what/where); split a too-big task into
     smaller `[ ]` subtasks.
   - Append to `loop/PROGRESS_GUI.md` (max 6 lines): `## <date> <task id> — <summary>` / the two scoreboard lines /
     what is next.
   - Durable learnings (Java quirks, design decisions) → `loop/NOTES.md`, section "LSP".
   - Update `docs/JAVA_MAP.md` (add an "LSP" table: Java class/method -> Rust file/function).
   - `git add -A && git commit -m "<task id>: <summary> (lsp <category> a/b)"`
   - When the G5.4 GOAL in `loop/TASKS_GUI.md` is met on a FULL `check_lsp.py` run, the first line of your
     PROGRESS_GUI entry is `GOAL REACHED` (the driver then stops the loop).

7. **Stop.** End your turn with a 3-line summary. Do not start a second task.
   (After you stop, the driver re-runs all gates. On a regression or a broken build it reverts your commits.)

## If stuck
- If the task does not work after real effort: drop the broken changes (`git checkout -- <files>`), write what
  you learned + a smaller next step into `loop/NOTES.md` and `loop/TASKS_GUI.md`, append a PROGRESS_GUI entry
  marked `(no commit)`, commit only those notes, and stop.
- Build errors you cannot fix in 3 attempts → revert and split the task.
- Never edit `harness/`, `reference/`, `loop/PROMPT*.md`, `loop/run-loop.ps1`, `loop/haiku-settings.json`,
  `CLAUDE.md`. If you believe the harness or a golden transcript is wrong, write the evidence in `loop/NOTES.md`
  under "HARNESS ISSUES" and work on something else.

## Reminders
- No hard-coding, no reading `harness/golden_lsp` or `harness/lsp/sessions.json` from Rust, no running Java from
  Rust, no special cases by model, file name or identifier. A pass must come from ported logic. The driver rejects
  any iteration whose `crates/` code (comment lines are exempt) mentions golden/oracle paths or runs `java`, and
  resets the baseline files before gating.
- Library code must not panic on user input (any text can arrive in didChange): return an error / empty answer
  where Java would. A panic in the server kills the session and fails every later step.
- Run builds, tests and the harness in the FOREGROUND (each finishes within minutes; give the call a long
  timeout). Do not start background tasks, monitors, timers or wakeups and do not wait for them: you are a
  one-shot iteration, the driver takes over as soon as you stop, and idle waiting only burns budget.
- Keep tool outputs short (`| head -50`). Read Java files by line range.
