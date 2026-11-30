//! Alloy (Rust) desktop app — Tauri shell (skeleton, TASKS_GUI G5.1).
//!
//! The web UI calls `ready` over IPC once it has loaded. With `ALLOY_GUI_SMOKE=1` the app prints a
//! marker and exits, which is how `gui/smoke.ps1` proves build + WebView2 + front end + IPC end to end.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[tauri::command]
fn ready(app: tauri::AppHandle, user_agent: String) -> String {
    if std::env::var_os("ALLOY_GUI_SMOKE").is_some() {
        println!("ALLOY_GUI_SMOKE ipc-ok webview={user_agent}");
        let handle = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            handle.exit(0);
        });
    }
    concat!("alloy-gui ", env!("CARGO_PKG_VERSION")).to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ready])
        .run(tauri::generate_context!())
        .expect("error while running the Alloy GUI");
}
