# Development guide

The correctness of `alloy-rs` has a single judge: the score of `python harness/check.py` — the
**same answers** as Java Alloy 6.2.0, and **not slower**.

All commands below are run from the repository root.

## Setup
Fetch the pinned reference sources first (`harness/setup.py` would otherwise clone the current upstream master,
which may not match `harness/corpus.json` and the goldens):
```powershell
git clone --recursive git@github.com:taehoon1lee/alloytools-rs.git   # or, in an existing clone:
git submodule update --init --depth 1
python harness/setup.py                    # check reference, jar, oracle, cargo (installs/builds what is missing)
```

## Build and test
```powershell
cargo build --release                      # binary: target/release/alloy-rs.exe
cargo test -q                              # unit tests
python harness/check.py --quick            # smoke set, fast
python harness/check.py --filter <substr>  # subset
python harness/check.py --id <id> --verbose   # side-by-side Java vs Rust for one model
python harness/check.py --gate             # FULL run; exit 1 on regression vs harness/results/best.json
python harness/check.py --update-best      # FULL run; record new baseline (refused if regression)
python harness/check.py --perf             # sequential timing (trustworthy perf numbers)
python harness/check.py --count            # solution-count parity (symmetry=0)
python harness/check.py --no-build         # current scoreboard (skip the build)
```
Regenerating the goldens:
```powershell
python harness/gen_golden.py --force       # about 8 min, sequential = accurate timings
python harness/gen_golden.py --count-mode --force -j 4
```

## Repository layout
```
reference/                    (read-only; the two repos are pinned git submodules)
  alloy-java/                 submodule github.com/AlloyTools/org.alloytools.alloy @ ed89fdb (Java source being ported)
  models/                     submodule github.com/AlloyTools/models @ 886447d (sample models)
  bin/org.alloytools.alloy.dist.jar   official Alloy 6.2.0 release (reference executor; not in git, setup.py downloads it)
harness/                      the judge — must not be edited inside the loop
  java-oracle/src/AlloyOracle.java   runs every command through the Alloy API and prints normalized JSON
  corpus.json                 the 199 .als files compared (models repo + Alloy's bundled examples)
  golden/                     Java results (status, SAT/UNSAT, timings, variable/clause counts, first instance)
  golden_count/               solution counts with symmetry breaking off (symmetry=0, capped at 100) — for M7
  check.py                    runs Rust → compares with golden → scoreboard / regression check
  quick.txt                   16-model smoke set
  SCHEMA.md                   JSON protocol shared by Java and Rust
crates/                       Rust workspace
  alloy-core  pardinus  satsolver  batsat  alloy-translate  alloy-cli (→ target/release/alloy-rs.exe)
tools/                        verification tools (exact/, xml_check/) and the perf A/B judge (ab.py)
loop/                         agent loop (see LOOP.md)
  PROMPT.md                   procedure for one Haiku iteration (do not edit)
  TASKS.md                    milestone task list M1~M9 (ticked off by Haiku)
  PROGRESS.md / NOTES.md      iteration log / knowledge base (memory across sessions)
  run-loop.ps1                loop driver
CLAUDE.md                     rules every session reads automatically
THIRD_PARTY_LICENSES.md       upstream component licenses (100% pure MIT)
docs/EXACT_PORT.md            unified Pardinus + 4-thread BatSat pipeline & exactness verification
docs/JAVA_MAP.md              Java file ↔ Rust module map
```

## Score levels (check.py)
| Level | Criterion |
|---|---|
| parse | file status (ok / syntax_error / type_error) equals Java's |
| commands | the command list (label, run/check, expect, the `Command.toString()` scope string, ...) equals Java's |
| verdict | per-command SAT / UNSAT / ERROR equals Java's (465 commands; the one Java timeout is excluded) |
| perf | verdict matches **and** `rust_ms ≤ 1.1 × java_ms + 20ms` |
| --count | (M7) the number of solutions with symmetry=0 equals Java's |

## Current status
As of 2026-11-24:

| Item | Result |
|---|---|
| parse / commands | 199/199, 199/199 (`error_line_match` is 1/5, ungated; 4 `type_error` files differ in line/col) |
| verdict | 465/465 (SAT 215, UNSAT 238, ERROR 12; 1 Java timeout skipped) |
| perf (sequential `--perf`) | 465/465; Rust 20.47 s vs Java 285.66 s (~14.0× faster, `x0.07`; single-run timings swing 10–20% with machine load) |
| translation & instance checks | `cmp_alloy.py`: 215/215 `.kk` and `JavaOrder` CNF identical; `kk_cnf`: 207/207 static `.kk` identical; `PinCheck.java`: 59/59 static SAT `check` counterexamples verified SAT (`OOB=0`); `cmp_inst.py --all`: 465/465 verdict agreement |
| `--count` (symmetry=0) | 432/432 (the 34 commands Java timed out on are not scored; `Solution::next()` is `Unsupported`) |
| temporal logic (`var`, LTL, steps) | implemented; all temporal verdict, `.kk`/CNF parity (`8/8`), and `--count` commands match |
| independent AST instance verifier (`--verify` / `ALLOY_RS_VERIFY=1`) | `alloy_translate::eval`: 215/215 Java golden & 215/215 Rust SAT instances verified (~0.60s total), 240/240 random LTL+Past differential tests |
| Alloy 6.2.0 XML (`--xml <PATH>`) | `alloy_translate::xml`: `tools/xml_check/run_all.py` **215/215** (`A4SolutionReader` + `StaticInstanceReader` + `sol.eval()`, static 207 + temporal 8) |

- `--gate` runs 8 commands in parallel, so the perf score of borderline commands fluctuates with machine load. Check speed with the sequential `python harness/check.py --perf`.
- In `--count` mode `check.py` prints "REGRESSIONS vs best.json" on commands Java timed out on or skipped in `--count`, because verdict-mode `best.json` includes commands not scored in `--count` mode.

## Debugging
Debug environment variables: `KTIME`, `KSAT_CONFIGS`, `KSAT_ORDER`, `KSAT_PRIO`, `KSAT_STATS`, `KCOUNT`,
`KSAT_WHO`, `KSAT_DUMP`, `KSAT_NOBIN`, `KSAT_NOSIMP`, `KTRACE_ALL` (see [../loop/NOTES.md](../loop/NOTES.md) and
[EXACT_PORT.md](EXACT_PORT.md)).

## Harness design notes
- **Java oracle**: the official CLI's receipt.json has no parse-error positions, translation statistics or per-command timing split, and the Windows Java launcher expands `-c *` as a file glob. So the oracle calls the Alloy API directly (`CompUtil.parseEverything_fromFile`, `TranslateAlloyToKodkod.execute_command`). Per-command timeout 60 s.
- **Rust execution**: the harness runs every command in a separate process (isolating crashes and infinite loops); timeout = `min(60s, max(3s, 5×Java+2s))`.
- **Dependencies**: the development toolchain is `x86_64-pc-windows-gnu` (no C compiler), so only pure-Rust dependencies are allowed.
