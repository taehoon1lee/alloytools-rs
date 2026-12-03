//! Alloy (Rust) desktop app — Tauri shell. The commands below are thin IPC wrappers around `backend`.
//!
//! Smoke mode (`gui/smoke.ps1`): with `ALLOY_GUI_SMOKE=1` the UI reports through `smoke_report` (or `ready`)
//! and the app exits; with `ALLOY_GUI_SMOKE_MODEL=<file>` the UI first opens that model, analyzes it and runs
//! its first command, so the whole path UI → IPC → alloy-core/alloy-translate is exercised.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;
mod lsp;
mod viz;

use backend::{Analysis, Continuation, ErrorDto, RunDto};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

/// The measured text metric, the last instance XML (what `visualize` works on) and the editor's language server.
struct AppState {
    metrics: Mutex<viz::WebMetrics>,
    last: Mutex<Option<(u64, String)>>,
    next_id: AtomicU64,
    lsp: Arc<lsp::LspWorker>,
    /// the stop flag of the command being executed (Stop button)
    running: Mutex<Option<Arc<std::sync::atomic::AtomicBool>>>,
    /// the latest answer's run and what Next needs to continue it
    chain: Mutex<Option<Chain>>,
}

/// Next (and a temporal run's New Config / New Trace / New Init / New Fork) continues the latest answer: same
/// file/text/command; a static run blocks every answer shown so far, a temporal one continues its iteration.
struct Chain {
    run_id: u64,
    path: String,
    text: String,
    index: usize,
    cont: Continuation,
}

fn internal(msg: impl Into<String>) -> ErrorDto {
    ErrorDto { kind: "internal".into(), msg: msg.into(), file: String::new(), line: -1, col: -1 }
}

fn smoke() -> bool {
    std::env::var_os("ALLOY_GUI_SMOKE").is_some()
}

/// Smoke mode: close the window the way a user does, so the UI's close guard (`onCloseRequested`, which needs
/// the `core:window:allow-destroy` permission) is exercised too; if it blocks, smoke.ps1 times out.
fn exit_soon(app: &tauri::AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        match handle.get_webview_window("main") {
            Some(w) => {
                let _ = w.close();
            }
            None => handle.exit(0),
        }
    });
}

/// Runs analyzer work off the IPC thread, on a thread with the analyzer's stack.
async fn analyzer<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, ErrorDto> {
    tauri::async_runtime::spawn_blocking(move || backend::on_analyzer_stack(f))
        .await
        .map_err(|e| ErrorDto { kind: "internal".into(), msg: e.to_string(), file: String::new(), line: -1, col: -1 })?
}

#[tauri::command]
fn ready(app: tauri::AppHandle, user_agent: String) -> String {
    if smoke() {
        println!("ALLOY_GUI_SMOKE ipc-ok webview={user_agent}");
        exit_soon(&app);
    }
    concat!("alloy-gui ", env!("CARGO_PKG_VERSION")).to_string()
}

#[tauri::command]
fn read_text(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))
}

#[tauri::command]
fn write_text(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|e| format!("cannot write {path}: {e}"))
}

#[tauri::command]
async fn analyze(path: String, text: String) -> Result<Analysis, ErrorDto> {
    analyzer(move || backend::analyze(&PathBuf::from(path), &text)).await
}

/// Runs `job` with a fresh stop flag (the Stop button), then keeps the answer for `visualize` and for Next.
/// `next`: the job continues the latest answer (a failed or stopped one leaves that answer the latest).
async fn run_with_stop(
    state: &AppState,
    chain_base: (String, String, usize),
    next: bool,
    job: impl FnOnce(Arc<std::sync::atomic::AtomicBool>) -> backend::RunResult + Send + 'static,
) -> Result<RunDto, ErrorDto> {
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    *state.running.lock().map_err(|_| internal("state lock poisoned"))? = Some(stop.clone());
    let result = analyzer(move || job(stop)).await;
    *state.running.lock().map_err(|_| internal("state lock poisoned"))? = None;
    let (mut dto, xml, cont) = result?;
    if let Some(xml) = xml {
        dto.run_id = state.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        *state.last.lock().map_err(|_| internal("state lock poisoned"))? = Some((dto.run_id, xml));
    }
    let mut chain = state.chain.lock().map_err(|_| internal("state lock poisoned"))?;
    match cont {
        Some(cont) if dto.sat == Some(true) && dto.run_id > 0 => {
            let (path, text, index) = chain_base;
            *chain = Some(Chain { run_id: dto.run_id, path, text, index, cont });
        }
        // "no more instances": the answer shown stays the latest; a temporal iteration changed all the same (Java's
        // Pardinus iterator does)
        Some(cont) if next && dto.sat == Some(false) && dto.error.is_none() => {
            if let Some(c) = chain.as_mut() {
                c.cont = cont;
            }
        }
        _ if next => {}
        _ => *chain = None,
    }
    Ok(dto)
}

/// The latest answer's run if it is `run_id`.
fn chain_of(state: &AppState, run_id: u64) -> Result<(String, String, usize, Continuation), ErrorDto> {
    match &*state.chain.lock().map_err(|_| internal("state lock poisoned"))? {
        Some(c) if c.run_id == run_id => Ok((c.path.clone(), c.text.clone(), c.index, c.cont.clone())),
        _ => Err(internal("this instance is no longer the latest; execute the command again")),
    }
}

#[tauri::command]
async fn execute(state: State<'_, AppState>, path: String, text: String, index: usize) -> Result<RunDto, ErrorDto> {
    let base = (path.clone(), text.clone(), index);
    run_with_stop(&state, base, false, move |stop| backend::execute(&PathBuf::from(path), &text, index, Some(stop))).await
}

/// Java's Next on the answer `run_id` (the latest one): another instance of the same command, or
/// `sat == false` when there are no more.
#[tauri::command]
async fn next_instance(state: State<'_, AppState>, run_id: u64) -> Result<RunDto, ErrorDto> {
    let (path, text, index, cont) = chain_of(&state, run_id)?;
    let Continuation::Static { blocked, solver } = cont else {
        return Err(internal("a temporal instance continues with New Config / New Trace / New Init / New Fork"));
    };
    let base = (path.clone(), text.clone(), index);
    run_with_stop(&state, base, true, move |stop| {
        backend::next(&PathBuf::from(path), &text, index, &blocked, solver, Some(stop))
    })
    .await
}

/// Java VizGUI's New Config / New Trace / New Init / New Fork (`op`: "config" | "trace" | "init" | "fork") on the
/// temporal answer `run_id` (the latest one); `fork_state`: the state New Fork changes (VizGUI: shown state + 1).
#[tauri::command]
async fn next_temporal(state: State<'_, AppState>, run_id: u64, op: String, fork_state: u32) -> Result<RunDto, ErrorDto> {
    let top = backend::temporal_op(&op, fork_state).ok_or_else(|| internal(format!("unknown temporal operation {op}")))?;
    let (path, text, index, cont) = chain_of(&state, run_id)?;
    let Continuation::Temporal { en, answers } = cont else {
        return Err(internal("New Config / New Trace / New Init / New Fork are for temporal instances"));
    };
    let base = (path.clone(), text.clone(), index);
    run_with_stop(&state, base, true, move |stop| {
        backend::next_temporal(&PathBuf::from(path), &text, index, en, answers, top, Some(stop))
    })
    .await
}

#[tauri::command]
fn set_text_metrics(state: State<'_, AppState>, metrics: viz::MetricsDto) -> Result<(), ErrorDto> {
    *state.metrics.lock().map_err(|_| internal("state lock poisoned"))? = viz::WebMetrics::from_dto(&metrics);
    Ok(())
}

#[tauri::command]
async fn visualize(
    state: State<'_, AppState>,
    run_id: u64,
    trace_state: usize,
    theme: String,
    project: Vec<String>,
) -> Result<viz::VizDto, ErrorDto> {
    let xml = match &*state.last.lock().map_err(|_| internal("state lock poisoned"))? {
        Some((id, xml)) if *id == run_id => xml.clone(),
        _ => return Err(internal("this instance is no longer available; execute the command again")),
    };
    let metrics = state.metrics.lock().map_err(|_| internal("state lock poisoned"))?.clone();
    analyzer(move || viz::visualize(&xml, trace_state, &theme, &project, metrics)).await
}

/// The Stop button: raises the running command's stop flag (no-op when nothing runs).
#[tauri::command]
fn stop_execution(state: State<'_, AppState>) -> Result<(), ErrorDto> {
    if let Some(flag) = &*state.running.lock().map_err(|_| internal("state lock poisoned"))? {
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    Ok(())
}

/// One LSP message to the in-process server (`crates/alloy-lsp`): the response and the notifications it caused.
#[tauri::command]
async fn lsp_call(
    state: State<'_, AppState>,
    method: String,
    params: serde_json::Value,
    request: bool,
) -> Result<lsp::LspReply, ErrorDto> {
    let worker = state.lsp.clone();
    tauri::async_runtime::spawn_blocking(move || worker.call(&method, params, request))
        .await
        .map_err(|e| internal(e.to_string()))?
        .map_err(internal)
}

/// A model named on the command line (`alloy-gui model.als`, e.g. Explorer's "Open with") or in `ALLOY_GUI_OPEN`
/// (what gui/e2e.ps1 uses: a WebDriver passes its `args` to the WebView, not to the process): the UI opens it at
/// start. Options (`-x`, `--x`) are skipped; only an existing file counts.
#[tauri::command]
fn startup_file() -> Option<String> {
    if smoke() {
        return None;
    }
    std::env::args()
        .skip(1)
        .chain(std::env::var("ALLOY_GUI_OPEN").ok())
        .find(|a| !a.starts_with('-') && std::path::Path::new(a).is_file())
}

#[tauri::command]
fn smoke_model() -> Option<String> {
    if smoke() {
        std::env::var("ALLOY_GUI_SMOKE_MODEL").ok()
    } else {
        None
    }
}

#[tauri::command]
fn smoke_report(app: tauri::AppHandle, report: serde_json::Value) {
    if smoke() {
        println!("ALLOY_GUI_SMOKE result {report}");
        exit_soon(&app);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            metrics: Mutex::new(viz::WebMetrics::fallback()),
            last: Mutex::new(None),
            next_id: AtomicU64::new(0),
            lsp: Arc::new(lsp::LspWorker::start()),
            running: Mutex::new(None),
            chain: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            ready,
            read_text,
            write_text,
            analyze,
            execute,
            next_instance,
            next_temporal,
            stop_execution,
            set_text_metrics,
            visualize,
            lsp_call,
            startup_file,
            smoke_model,
            smoke_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Alloy GUI");
}
