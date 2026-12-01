//! Alloy (Rust) desktop app — Tauri shell. The commands below are thin IPC wrappers around `backend`.
//!
//! Smoke mode (`gui/smoke.ps1`): with `ALLOY_GUI_SMOKE=1` the UI reports through `smoke_report` (or `ready`)
//! and the app exits; with `ALLOY_GUI_SMOKE_MODEL=<file>` the UI first opens that model, analyzes it and runs
//! its first command, so the whole path UI → IPC → alloy-core/alloy-translate is exercised.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backend;

use backend::{Analysis, ErrorDto, RunDto};
use std::path::PathBuf;
use tauri::Manager;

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

#[tauri::command]
async fn execute(path: String, text: String, index: usize) -> Result<RunDto, ErrorDto> {
    analyzer(move || backend::execute(&PathBuf::from(path), &text, index)).await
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
        .invoke_handler(tauri::generate_handler![
            ready,
            read_text,
            write_text,
            analyze,
            execute,
            smoke_model,
            smoke_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Alloy GUI");
}
