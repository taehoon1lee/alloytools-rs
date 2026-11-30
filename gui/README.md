# gui/ — Alloy (Rust) desktop app (Tauri 2)

Front end decided 2026-12-01 (see [docs/GUI_PORT.md](../docs/GUI_PORT.md)). This folder is its own Cargo
workspace: Tauri and its ~400 dependencies never enter the `alloy-rs` workspace (CLAUDE.md rule 4).

```
gui/
  env.ps1                 toolchain setup for x86_64-pc-windows-gnu without a C compiler (dot-source it)
  smoke.ps1               build + launch in smoke mode: page loads, calls Rust over IPC, app exits (pass = exit 0)
  dist/index.html         placeholder front end (no build step yet; G5.2 brings the TypeScript UI)
  src-tauri/              the Tauri app crate (`alloy-gui`), .cargo/config.toml selects rust-lld
  tools/windres-lite/     std-only subset of GNU windres (resource compiler for tauri-build)
  tools/mkicons.py        regenerates the placeholder icons
```

## Build and run
```powershell
pwsh -File gui/smoke.ps1             # debug build + IPC smoke test   (~1.5 min cold, then seconds)
pwsh -File gui/smoke.ps1 -Release    # release build (windows subsystem, ~20 MB exe)
. gui/env.ps1; cd gui/src-tauri; cargo run   # interactive
```
Requirements: rustup `stable-x86_64-pc-windows-gnu` (+ the `llvm-tools` component, installed by env.ps1 on first
use) and the WebView2 runtime (part of Windows 11). No Node/npm yet.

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

## Next (TASKS_GUI G5.2+)
TypeScript UI (Vite + CodeMirror 6) in place of `dist/index.html`; Tauri commands over `alloy-core`,
`alloy-translate` and the future `alloy-viz` crate; UI test harness (mock backend + Playwright, `tauri-driver` E2E).
