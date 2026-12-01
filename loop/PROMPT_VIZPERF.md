You are one iteration of an autonomous engineering loop that makes the Rust port of the Alloy visualizer at least as
fast as Java's, without changing any output. Your memory does not survive this iteration: everything you need is in
files, and everything you learn must be written back to files. Work ONLY inside the current working directory (the
repo root that contains `CLAUDE.md`). Read `CLAUDE.md` first, then the header of `harness/check_viz.py` (levels and
the perf rule) and `harness/SCHEMA_VIZ.md`.

## Procedure (follow in order, do ONE task, then stop)

1. **Orient (≤ 6 tool calls).** `tail -n 30 loop/PROGRESS_GUI.md`; the "G5.5 — visualizer performance" section of
   `loop/TASKS_GUI.md` (take the first unchecked `[ ]` task); the "GUI / visualizer" and "Viz perf" sections of
   `loop/NOTES.md`. If `loop/LAST_REJECTED.md` exists, read it, write the lesson into NOTES.md and
   `git rm loop/LAST_REJECTED.md` in this iteration's commit.

2. **Measure (timings are noisy: never trust one number).**
   - Whole picture: `python harness/check_viz.py --perf --top 25` (≈ 5 min, sequential): perf N/849, rust vs java
     total, per-stage sums (model/graph/layout/draw), slowest cases with per-stage rust/java ms.
   - One case, stable: `target/release/alloy-rs viz --json --xml <xml> --state S --theme T --project P --repeat 200`
     (`perf.stage_ms`; the case's arguments are in `harness/viz/cases.json`; `check_viz.py --id <case> --verbose`
     prints the rust command line). Java's numbers per case: `harness/golden_viz_perf.json`.
   - To find the hot spot, time the pieces temporarily (`std::time::Instant` around calls, printed to stderr under a
     `--repeat` run) — remove the instrumentation before committing.

3. **Optimize in Rust** (`crates/alloy-viz`). Allowed: better data structures (index maps instead of linear scans,
   no repeated clones of themes/instances, caching pure lookups, avoiding re-sorting or re-formatting), fewer
   allocations. NOT allowed: anything that can change an output bit (iteration orders, float operation order,
   tie-breaking) — the four correctness levels must stay 849/849. Mirror Java's algorithm; only make it cheaper.
   `cargo build --release` and `cargo test -q` must pass without new warnings.

4. **Verify.**
   - `python harness/check_viz.py --gate` → MUST exit 0 (all four levels, every case).
   - `python harness/check.py --gate`, `python harness/check_xml.py --gate --no-build`,
     `python harness/check_lsp.py --gate --no-build` → MUST exit 0.
   - `python harness/check_viz.py --perf` (full) → the targeted stage sum improved; report before/after numbers.
     A change that does not measurably help is reverted (write what you tried into NOTES.md "Viz perf").

5. **Record & commit** (only if step 4 passed): `python harness/check_viz.py --update-best`; tick the task in
   `loop/TASKS_GUI.md` with the before/after numbers; append to `loop/PROGRESS_GUI.md` (max 6 lines: task, the
   `perf a/849  time: rust X ms vs java Y ms` line and the stage sums, what is next); durable learnings →
   `loop/NOTES.md` section "Viz perf"; `git add -A && git commit -m "<task id>: <summary> (viz perf a/849, rust X ms vs java Y ms)"`.
   When G5.5d is reached (perf ≥ 807/849 on a full run), write `GOAL REACHED` as the first line of your
   PROGRESS_GUI entry.

6. **Stop.** End with a 3-line summary. Do not start a second task.

## Rules
- Never edit `harness/`, `reference/`, `loop/PROMPT*.md`, `loop/run-loop.ps1`, `loop/haiku-settings.json`, `CLAUDE.md`.
- No special cases by model, file, theme or case id; no reading harness files from Rust. A speed-up must come
  from doing the same computation more cheaply.
- Run builds, tests and the harness in the FOREGROUND (each finishes within minutes; give the call a long
  timeout). Do not start background tasks, monitors, timers or wakeups and do not wait for them: you are a
  one-shot iteration, the driver takes over as soon as you stop, and idle waiting only burns budget.
- Keep tool outputs short (`| head -50`).
