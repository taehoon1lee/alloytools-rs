# GUI port plan (Alloy 6.2.0 GUI → Rust core + new front end)

The CLI port is judged by `harness/check.py`. The GUI is ported the same way: split it into layers, turn each
layer with deterministic output into a Java-vs-Rust harness, and keep only a thin, separately tested UI on top.

## Layers of the Java GUI (`org.alloytools.alloy.application`, ~18.4k lines of main code)
| layer | Java | judged by | status |
|---|---|---|---|
| A. instance XML | `A4SolutionWriter` (+ SimpleGUI's `$func` macros) | `tools/xml_check` (Rust XML → Java `A4SolutionReader` + eval) and `harness/check_xml.py` (`--gui-macros`: macro skolems + unroll blocks checked by Java on alloy-rs's own instance) | macros in progress (TASKS_GUI G4) |
| B. visualizer model | `alloy4viz` Alloy*/Static*/VizState/Magic* (~4.5k) | `harness/check_viz.py` level `model` | harness ready, port not started |
| C. graph | `alloy4viz/StaticGraphMaker`, `alloy4graph` Dot*/GraphNode/GraphEdge | `check_viz.py` level `graph` | harness ready |
| D. layout | `alloy4graph/Graph.layout()`, `Curve`, `AvailableSpace` (~3k) | `check_viz.py` level `layout` | harness ready |
| E. rendering | `Graph/GraphNode/GraphEdge.draw`, `Artist`, `GraphViewer` painting | `check_viz.py` level `draw` (paint ops recorded from Java, 2026-12-01) | harness ready |
| F. editor + workflow | `alloy4whole/SimpleGUI`, `Our*` widgets (~10k) | gui/tests (Playwright, mock backend) + gui/smoke.ps1 (real app vs CLI); LSP harness later | editor, Execute, graph view done (G5.2, G5.2b, G5.3) |

Layers B–D are a pure function `XML + theme + projection → JSON`, so they are compared exactly (floats 1e-6).
The protocol, case set and font-metric rule are in [`harness/SCHEMA_VIZ.md`](../harness/SCHEMA_VIZ.md).

## Harness (built 2026-11-30)
- Oracle `harness/java-oracle/src/VizOracle.java`: replays VizGUI → VizState → VizGraphPanel →
  StaticGraphMaker → Graph.layout without Swing panels (private members via reflection), with a synthetic
  font metric installed into `Artist`'s static cache. Self-test: `gen_golden_viz.py --verify` reproduces all
  goldens in a fresh JVM in reverse order (789/789). An independent review re-ran every case through the real
  6.2.0 `VizGraphPanel` → `VizState.getGraph` → `produceGraph` → `GraphViewer` path: identical DOT for all cases.
- Cases: 215 Java-solved SAT instances → 789 cases (225 default, 225 magic, 126 theme, 213 projection;
  every state of the two multi-state temporal traces); ~20.9k nodes (15.7k of them layout dummy nodes), ~27.7k edges.
- Synthetic cases (2026-12-01): +60 cases (generated themes, Unicode sig names) for paths a code review found the
  corpus never reaches → 849 cases. The corpus 789 reached 789/789 on all three levels on 2026-12-01 (loop, ~70 iterations).
- Hardening: the Rust side gets no case id; malformed output fails only its case; the driver resets
  `best.json`/`viz_best.json` before gating and rejects iterations whose `crates/` mention golden/oracle paths.
- Judge: `python harness/check_viz.py [--quick|--variant V|--filter S|--id ID --verbose|--gate|--update-best]`;
  baseline `harness/results/viz_best.json`; history `harness/results/viz_history.csv`.
- `alloy-rs viz --json ...` (`crates/alloy-cli/src/viz_cmd.rs`) is the Rust entry point; it reports
  `unsupported` until the visualizer crate exists.
- The loop driver runs the GUI gate after the CLI gate in every iteration (any prompt), so neither port
  can regress the other.

## Rust architecture (target)
- `crates/alloy-viz` (pure Rust, std only, no UI dependency): XML reader (port of `alloy4/XMLNode`),
  `AlloyInstance`/`AlloyModel`, `StaticInstanceReader`, `VizState` + `.thm` reader/writer, `StaticProjector`,
  `MagicLayout`/`MagicColor`, `StaticGraphMaker`, and the `alloy4graph` layout. Text measurement is a trait
  (`TextMetrics`) so the harness uses the synthetic metric and a UI uses real fonts.
- Output of the crate = a laid-out graph (nodes with shape/colors/labels/positions, edges as cubic curves,
  label boxes). Any front end only draws it.

## Front end: Tauri (decided by the user 2026-12-01)
- Desktop app = Tauri: Rust backend (`alloy-core`, `alloy-translate`, `alloy-viz` called through Tauri commands)
  + web UI in TypeScript (SVG renderer for the `alloy-viz` layout, CodeMirror 6 editor). The same UI can later run
  in a browser against a WASM build of the core (all core crates are pure Rust).
- The app lives in its own crate/folder (planned `gui/`: `gui/src-tauri` + `gui/src`), so Tauri and the npm
  toolchain never become dependencies of the library crates or of `alloy-rs`. Tauri (and its dependency tree) is
  allowed only there (CLAUDE.md rule 4).
- Feasibility (G5.1, done 2026-12-01): Tauri 2.13 builds and runs on `x86_64-pc-windows-gnu` with only the
  rustup toolchain, given three fixes — LLVM's dlltool (rustup `llvm-tools`), the `rust-lld` linker, and a
  std-only resource compiler (`gui/tools/windres-lite`). Debug and release builds pass `gui/smoke.ps1`
  (page loads in WebView2, IPC reaches Rust). Recipe and reasons: [gui/README.md](../gui/README.md).
- App state (G5.2, 2026-12-01): editor + command list + Execute + textual instance view work end to end
  (`gui/smoke.ps1` checks GUI == CLI verdicts); the graph view waits for `alloy-viz`.
- UI tests: the UI talks to the backend only through a typed command layer, so (1) UI logic runs headless against
  a mock backend in a browser (Playwright), (2) end-to-end runs use `tauri-driver` (WebDriver + Edge driver) on the
  real app, (3) screenshots are smoke tests only. The pass/fail numbers that matter stay in `check_viz.py`.
- Editor features should come from a Rust port of `org.alloytools.alloy.lsp` (2.1k lines, JSON-RPC), judged by
  a transcript harness against the Java LSP in the jar; the Tauri editor (and VS Code) then use that server.

## Next environment work (environment builder, not the loop)
1. Layer A end-to-end: once G4 lands, add a check that `alloy-rs exec --xml` output for the same instance
   yields the same viz JSON as the Java XML (needs the exact-instance pipeline, see NOTES "RACE").
2. LSP harness — DONE 2026-12-02 (G5.4a): `harness/gen_golden_lsp.py` records the jar's LSP over stdio for 199
   scripted sessions (13.8k request steps: symbols, code lenses, hover/definition at sampled names,
   references/rename, workspace symbols, broken edits + diagnostics, Execute); `harness/check_lsp.py` replays them
   against `alloy-rs lsp` (crate `alloy-lsp`) per category, gated by `lsp_best.json`. Protocol: harness/SCHEMA_LSP.md.
   Remaining: the editor in `gui/` uses the server (G5.4j).
3. Tauri: the G5.1 spike, the app skeleton and its E2E harness (Playwright on the web UI with a mock backend,
   `tauri-driver` on the real app) — scenarios such as open model → run command → next instance → theme/projection,
   checked against the app state, not pixels.
4. Perf — DONE 2026-12-02 (G5.5a): `VizOracle --perf` (warm JVM, medians) -> `harness/golden_viz_perf.json`
   (`gen_viz_perf.py`), `alloy-rs viz --repeat K`, `check_viz.py --perf` (perf = draw ok AND rust <= 1.10*java+0.5 ms;
   sequential, not gated). Baseline perf 759/849, rust 1204 ms vs java 1127 ms (+6.8%); the graph stage is 2.6x Java.
