# alloy-rs — Rust rewrite of the Alloy Analyzer (Alloy 6.2.0)

Goal: a Rust CLI `alloy-rs` that gives **the same answers as Java Alloy 6.2.0** on the sample
models and is **not slower** than Java. You work in a loop; each iteration does ONE small task.
The per-iteration procedure is in `loop/PROMPT.md`. The task list is `loop/TASKS.md`.

## Directory map
| path | what | may you edit? |
|---|---|---|
| `crates/alloy-core` | lexer, parser, AST, modules, type checker (port of `edu.mit.csail.sdg.{alloy4,ast,parser}`) | YES |
| `crates/kodkod` | relational engine (port of Kodkod/Pardinus `kodkod.*`) | YES |
| `crates/satsolver` | SAT solver trait + pure-Rust backend (batsat) | YES |
| `crates/alloy-translate` | Alloy→Kodkod translation, bounds, solutions (port of `edu.mit.csail.sdg.translator`) | YES |
| `crates/alloy-viz` | GUI visualizer: instance XML → model → graph → layout (port of `alloy4viz`/`alloy4graph`; `loop/TASKS_GUI.md`) | YES (create it in G1.1; std only) |
| `crates/alloy-lsp` | language server `alloy-rs lsp` (port of `org.alloytools.alloy.lsp`; `loop/TASKS_GUI.md` G5.4) | YES (std + serde_json) |
| `crates/alloy-cli` | `alloy-rs` binary; harness JSON protocol | only to add features; keep the protocol (`harness/SCHEMA.md`) |
| `gui/` | Tauri desktop app (own Cargo workspace; build recipe in `gui/README.md`) | only for GUI tasks in `loop/TASKS_GUI.md` |
| `loop/TASKS.md`, `loop/PROGRESS.md`, `loop/NOTES.md` | your plan / log / knowledge base | YES (keep them short) |
| `docs/JAVA_MAP.md` | Java→Rust file map | YES (add what you learn) |
| `harness/**` (scripts, goldens, oracle) | the judge | **NO — never** |
| `reference/**` | Java source + sample models (read-only reference) | **NO** |
| `loop/PROMPT.md`, `loop/run-loop.ps1`, `loop/haiku-settings.json`, `CLAUDE.md`, `.claude/` | loop driver + rules | **NO** |

Java reference source root: `reference/alloy-java/` (see `docs/JAVA_MAP.md`). Key entry points:
- Grammar: `reference/alloy-java/org.alloytools.alloy.core/parser/Alloy.cup` (+ `Alloy.lex`)
- `.../edu/mit/csail/sdg/parser/CompModule.java`, `CompUtil.java`
- `.../edu/mit/csail/sdg/translator/TranslateAlloyToKodkod.java`, `ScopeComputer.java`, `BoundsComputer.java`
- `reference/alloy-java/org.alloytools.pardinus.core/src/main/java/kodkod/...`

## Commands (run from the repo root = the directory containing this file)
```
cargo build --release                      # binary: target/release/alloy-rs.exe
cargo test -q                              # unit tests (add tests for every ported piece)
python harness/check.py --quick            # smoke set, fast
python harness/check.py --filter <substr>  # subset
python harness/check.py --id <id> --verbose   # side-by-side Java vs Rust for one model
python harness/check.py --gate             # FULL run; exit 1 on regression vs harness/results/best.json
python harness/check.py --update-best      # FULL run; record new baseline (refused if regression)
python harness/check.py --perf --filter X  # sequential timing (trustworthy perf numbers)
python harness/check.py --count            # solution-count parity (symmetry=0), later milestone
python harness/check_viz.py --quick        # GUI visualizer harness (docs/GUI_PORT.md, harness/SCHEMA_VIZ.md)
python harness/check_viz.py --gate         # FULL GUI run; exit 1 on regression vs harness/results/viz_best.json
python harness/check_viz.py --perf         # visualizer timing vs Java (sequential, not gated; harness/golden_viz_perf.json)
python harness/check_lsp.py --quick        # LSP harness: replay editor sessions vs the Java LSP (harness/SCHEMA_LSP.md)
python harness/check_lsp.py --gate         # FULL LSP run; exit 1 on regression vs harness/results/lsp_best.json
python harness/check_next.py -j 4          # Next / New Config / New Trace / New Init / New Fork counts vs Java (harness/SCHEMA_NEXT.md)
target/release/alloy-rs exec --json --file reference/models/puzzles/money.als   # run one model
pwsh -File gui/smoke.ps1                   # build the Tauri app (gui/) and smoke-test WebView2 + IPC
```
Java oracle for ad-hoc experiments (do not write to harness/golden):
```
java -cp "reference/bin/org.alloytools.alloy.dist.jar;harness/java-oracle/classes" AlloyOracle --file <model.als> [--count N --symmetry 0] [--no-instance]
```
If `cargo` is not found: `export PATH="$HOME/.cargo/bin:$PATH"` (bash) / `$env:PATH="$env:USERPROFILE\.cargo\bin;$env:PATH"` (PowerShell).

## Hard rules
1. **Port, don't invent.** When Rust differs from Java (answer, command header, error, speed), read the
   corresponding Java code and mirror its logic. Semantics must equal Java's, including scope defaults,
   command labels (`run$1`), `Command.toString()` text, atom names (`House$0`), and bitwidth rules.
2. **No cheating.** Never read harness/golden* from Rust code, never special-case model file names or
   labels, never hard-code answers, never weaken/skip harness checks. A pass must come from real logic.
3. **Never regress.** Before committing, `python harness/check.py --gate` (and, for GUI work,
   `python harness/check_viz.py --gate`, and for LSP work `python harness/check_lsp.py --gate`) must exit 0.
   If it fails, fix or revert your change.
4. **Pure-Rust dependencies only** (toolchain is `x86_64-pc-windows-gnu`, no C/C++ compiler). Prefer std.
   Allowed so far: serde, serde_json, batsat. Ask in `loop/NOTES.md` before adding more.
   Exception (user decision 2026-12-01): the GUI app (`gui/`, see docs/GUI_PORT.md) uses Tauri + an npm front end;
   those dependencies stay inside that app and never enter the library crates or `alloy-rs`.
5. Small steps: one task per iteration, commit when it builds, tests pass and the gate passes.
6. Keep output small: pipe long outputs through `head`/`tail`; read big Java files by line ranges
   (`grep -n` first, then read ~150 lines around the hit). Never cat a whole 1000+ line file.
7. Library code must not panic on user input: return `AlloyError`. Avoid deep recursion blowups
   (the CLI runs work on a 1 GiB stack thread, but prefer iteration for long chains).

## Architecture contract (CLI ⇄ libraries)
- `alloy_core::parse_everything_from_file(&Path) -> Result<World, AlloyError>`
  (≈ `CompUtil.parseEverything_fromFile`). `World::commands()` lists **only the root module's** commands
  in source order, as `CommandInfo` (fields = Java `Command` fields; `scope_string` = `Command.toString()`).
- `alloy_translate::execute_command(&World, idx, &Options) -> Result<Solution, AlloyError>`
  (≈ `TranslateAlloyToKodkod.execute_command`). `Solution{sat, temporal, translate_ms, solve_ms, stats, ..}`,
  `Solution::instance()`; next answer: `next_solution(&World, idx, &Options, blocked, stop)` with the
  `Solution::primary_model()`s shown so far (≈ `A4Solution.next()`, static commands; `next_solution_kept(.., &NextSolver, stop)`
  keeps the incremental solver across a chain like Java's Kodkod iterator); temporal:
  `next_temporal_solution(&World, idx, &Options, &mut TemporalEnumeration, TemporalNext::{Config,Trace,Init,Fork(k)}, stop)`
  from `Solution::temporal_enumeration()` (≈ `A4Solution.fork`); `execute_command_with_stop` (GUI Stop).
- `AlloyError.kind`: `Syntax`/`Type`/`Other` mirror Java `ErrorSyntax`/`ErrorType`/other `Err`;
  `Unsupported` = not ported yet (always a failure, but honest).
- A Java `ERROR` command (e.g. "higher-order quantification that could not be skolemized") must be an
  `Err(AlloyError)` in Rust too.

## Style
- Rust 2021, `cargo fmt` style, no `unsafe` unless measured necessary.
- Put a `//! Port of <java path>` header in every module, and `// Java: Class.method` comments on
  non-obvious ported functions, so the next iteration can find the counterpart quickly.
- Prefer arena/index-based ASTs (`Vec<Node>` + `NodeId(u32)`) over `Rc<RefCell<>>` graphs — faster and
  easier for the borrow checker; hash-cons where Kodkod relies on node identity/sharing.
