# gui/ — Alloy (Rust) desktop app (Tauri 2)

Front end decided 2026-12-01 (see [docs/GUI_PORT.md](../docs/GUI_PORT.md)). This folder is its own Cargo
workspace: Tauri and its ~400 dependencies never enter the `alloy-rs` workspace (CLAUDE.md rule 4).

```
gui/
  env.ps1                 toolchain setup for x86_64-pc-windows-gnu without a C compiler (dot-source it)
  smoke.ps1               end-to-end smoke test (see below)
  index.html, src/*.ts    web UI: TypeScript + Vite + CodeMirror 6 (built into gui/dist, which the app embeds)
    src/backend.ts        IPC contract + `Backend` interface (UI tests can swap in a mock)
    src/present.ts        pure formatting: Java SimpleReporter verdict sentences, instance text
    src/alloyLanguage.ts  Alloy syntax highlighting
  src-tauri/              the Tauri app crate (`alloy-gui`), .cargo/config.toml selects rust-lld
    src/backend.rs        analyze / execute over alloy-core + alloy-translate (no Tauri; unit tests)
    src/main.rs           thin Tauri commands; analyzer work runs on a 1 GiB-stack thread like the CLI
  tools/windres-lite/     std-only subset of GNU windres (resource compiler for tauri-build)
  tools/mkicons.py        regenerates the placeholder icons
```

What the app does today (G5.2, G5.2b): open/save `.als` files, Alloy syntax highlighting, live analysis (command list
or the first syntax/type error, with the cursor moved to it), Execute per command on the **editor text**
(unsaved changes included, like Java's `text.takeSnapshot()`; the text is re-analyzed first and the command is
matched by label), Java's verdict sentence, the instance as text per state (temporal traces get a state
selector), and a prompt before unsaved changes are discarded by Open or by closing the window. The webview runs
under a strict CSP without the global `__TAURI__` object.

**Graph view (G5.2b):** a SAT result opens on a Graph tab drawn by the ported visualizer: Execute also produces the
instance XML as SimpleGUI writes it (`--gui-macros`, judged by harness/check_xml.py); `visualize` runs
`alloy_viz::pipeline` (judged by harness/check_viz.py, all four levels) on it with a text metric measured in the
webview (src/metrics.ts, the font the SVG uses), and src/drawSvg.ts maps the `draw` paint ops 1:1 to SVG. Theme
(default / Magic Layout / a `.thm` file), projection per type and the trace state are chosen in the view; the
settings persist across runs like in Java's VizGUI. Not yet: the theme editor, node dragging, zoom beyond Fit. Not yet: the graph visualizer (needs `crates/alloy-viz`,
TASKS_GUI G1–G3), Next instance (`Solution::next` is not ported), Stop/timeout of a running command, several
tabs, themes.

## Build and run
```powershell
pwsh -File gui/smoke.ps1             # npm ci/build + cargo build + end-to-end smoke test
pwsh -File gui/smoke.ps1 -Release    # release build (custom-protocol, windows subsystem)
pwsh -File gui/smoke.ps1 -Model reference/models/logic/syllogism/syllogism.als
. gui/env.ps1; cd gui; npm run build; cd src-tauri; cargo run   # interactive
. gui/env.ps1; cd gui/src-tauri; cargo test                     # backend unit tests
```
Smoke mode (`ALLOY_GUI_SMOKE=1`, `ALLOY_GUI_SMOKE_MODEL=<file>`): the UI opens the model, analyzes it and executes
command 0 through the same functions a click runs (for a SAT result also drawing the graph: labels must be drawn;
`-SaveSvg F` writes the SVG), reports, and the window is closed like a user would (so the
close guard and its `core:window:allow-destroy` permission are exercised). `smoke.ps1` passes when the report
is complete and agrees with `target/release/alloy-rs exec` on command count, label and SAT/UNSAT.
Requirements: rustup `stable-x86_64-pc-windows-gnu` (+ the `llvm-tools` component, installed by env.ps1 on first
use), the WebView2 runtime (part of Windows 11), Node.js + npm (front-end build only).

## Why the recipe looks like this (G5.1 spike, 2026-12-01)
Building Tauri 2.13 on `x86_64-pc-windows-gnu` with only the rustup toolchain hits three problems:

| problem | cause | fix here |
|---|---|---|
| `error calling dlltool 'dlltool.exe': program not found`, then `dlltool could not create import library` | modern Windows crates (`windows-link`, `getrandom` 0.3, `parking_lot_core`) use `raw-dylib`; rustc builds their import libraries with `dlltool`, and rustup's GNU dlltool needs an assembler (`as`) that is not shipped | `env.ps1` puts a copy of rustup's `llvm-ar.exe` named `dlltool.exe` first on PATH: LLVM selects its llvm-dlltool mode from the file name, and it accepts rustc's GNU-style flags |
| `tauri` build script dies with `STATUS_ACCESS_VIOLATION` before `main` | GNU ld 2.44 mislinks the LLVM-style import libraries (small binaries happen to work) | `src-tauri/.cargo/config.toml`: `linker = "rust-lld"`, `-C linker-flavor=ld.lld` (also for build scripts) |
| `NotAttempted("windres")` from `embed-resource` | `tauri-build` always compiles a Windows resource script (icon, VERSIONINFO, Common-Controls v6 manifest) and needs `windres` | `tools/windres-lite` compiles exactly that subset into a COFF `.rsrc` object (unit-tested; Windows reads the version info and icon of the built exe) |

Verified: debug and release builds; the launched app loads the page in WebView2 (Edge 158) and the IPC call
reaches Rust (`smoke.ps1`). Not yet checked: bundling installers (`tauri build` / NSIS / MSI), which would need
the Tauri CLI and is out of scope until there is something to ship.

## UI tests (G5.3)
```powershell
cd gui; npm run test:ui     # Playwright in the system Edge (channel msedge; no browser download), dev server /?mock
```
The UI reaches the analyzer only through `Backend` (src/backend.ts). With `?mock` on the dev server it uses
`src/testing/mockBackend.ts` (scripted files/dialogs/analyzer; `import.meta.env.DEV` keeps it out of production
builds), so tests/ui.spec.ts pins down UI behaviour: opening, verdict sentences, traces, error display, Execute after
edits, unsaved-change prompts (Open and window close), Save/Ctrl+S, late results after a file switch. The real
backend is covered by `smoke.ps1`; analyzer correctness by harness/check.py and check_viz.py.

## E2E on the real app (WebDriver)
```powershell
pwsh -File gui/e2e.ps1              # debug build;  -Release for the release build
```
Builds the app like `smoke.ps1`, starts `tauri-driver` with an `msedgedriver` matching the installed WebView2 runtime
(downloaded once into `gui/.tools/edgedriver/<version>/`) and runs `tests-e2e/run.mjs` (plain WebDriver over `fetch`,
no npm dependency): the model given at start is opened (`ALLOY_GUI_OPEN`; also `alloy-gui model.als`), the outline
comes from the ported language server, run draws a graph, check finds no counterexample, hover and F12 answer, and a
syntax error is underlined and cleared. Everything behind the UI is the real Rust analyzer/solver/visualizer/LSP.
One-time setup: `tauri-driver` must be linked with rust-lld like the app (a GNU-ld build segfaults at start):
```powershell
. gui/env.ps1
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "rust-lld"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-C linker-flavor=ld.lld"
cargo install tauri-driver --locked
```

## Installer (NSIS)
```powershell
. gui/env.ps1; cd gui; npx tauri build      # -> src-tauri/target/release/bundle/nsis/Alloy (Rust)_<ver>_x64-setup.exe
```
The Tauri CLI comes from npm (`@tauri-apps/cli`, prebuilt): `cargo install tauri-cli` needs `ring`, i.e. a C compiler.
`tauri build` runs `npm run build` (beforeBuildCommand), builds the release app with this recipe (rust-lld, ...) and
downloads NSIS + nsis_tauri_utils once. Per-user install, WebView2 bootstrapper if the runtime is missing.
MSI (WiX 3.14) is not enabled: `light.exe` fails creating the cabinet (`LGHT0001 DirectoryNotFoundException` in
`CreateCabFinish`) on this Windows build, whatever TEMP/-cc is used; candle works.

## Next
MSI (see above), Stop through the LSP (`StopExecution`), Next for temporal commands (New Config/Fork/...), a theme
editor. Done: the Stop button (header, visible while a command runs) stops the real solver
(`alloy_translate::execute_command_with_stop`); Next (result tabs, static commands) shows further instances like Java's
`A4Solution.next()` (`alloy_translate::next_solution`).
