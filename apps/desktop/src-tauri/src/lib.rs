use openlauncher_daemon::{DaemonHandle, serve_daemon_http};
use openlauncher_p2p::P2pMode;
use openlauncher_protocol::{
    DaemonStatus, DownloadProgressSnapshot, GameSummary, InstalledGameRecord,
};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Manager, State};

struct AppState {
    daemon: DaemonHandle,
    logged_ipc: AtomicBool,
}

fn log_line(msg: &str) {
    let log_path = openlauncher_home().join("desktop.log");
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(file, "[{secs}] {msg}");
    }
}

#[tauri::command]
async fn get_daemon_status(state: State<'_, AppState>) -> Result<DaemonStatus, String> {
    if !state.logged_ipc.swap(true, Ordering::Relaxed) {
        log_line("frontend_ipc_ok");
    }
    state.daemon.status().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn set_index_url(
    state: State<'_, AppState>,
    index_url: String,
) -> Result<DaemonStatus, String> {
    let trimmed = index_url.trim();
    if trimmed.is_empty() {
        return Err("Index URL cannot be empty".to_string());
    }
    state.daemon.set_default_index_url(trimmed.to_string());
    state.daemon.status().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn fetch_catalog(state: State<'_, AppState>) -> Result<Vec<GameSummary>, String> {
    state
        .daemon
        .fetch_catalog(None)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn list_installed(state: State<'_, AppState>) -> Result<Vec<InstalledGameRecord>, String> {
    state.daemon.list_installed().map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn list_downloads(
    state: State<'_, AppState>,
) -> Result<Vec<DownloadProgressSnapshot>, String> {
    Ok(state.daemon.list_downloads())
}

#[tauri::command]
async fn install_game(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<InstalledGameRecord, String> {
    let res = state
        .daemon
        .install_or_update_game(None, &game_id, None)
        .await
        .map_err(|e| format!("{e:#}"))?;
    Ok(res.record)
}

#[tauri::command]
async fn launch_game(state: State<'_, AppState>, game_id: String) -> Result<(), String> {
    let _proc = state
        .daemon
        .launch_game(&game_id)
        .await
        .map_err(|e| format!("{e:#}"))?;
    Ok(())
}

#[tauri::command]
async fn set_seeding(
    state: State<'_, AppState>,
    game_id: String,
    seeding: bool,
) -> Result<(), String> {
    state
        .daemon
        .set_seeding(&game_id, seeding)
        .await
        .map_err(|e| format!("{e:#}"))
}

#[tauri::command]
async fn uninstall_game(state: State<'_, AppState>, game_id: String) -> Result<(), String> {
    state
        .daemon
        .uninstall_game(&game_id)
        .map_err(|e| format!("{e:#}"))
}

fn openlauncher_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".openlauncher")
}

fn default_data_dir() -> PathBuf {
    openlauncher_home().join("data")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    log_line("startup_begin");

    tauri::Builder::default()
        .setup(|app| {
            let data_dir = std::env::var_os("OPENLAUNCHER_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(default_data_dir);
            let index_url = std::env::var("OPENLAUNCHER_INDEX_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string());

            let daemon = match tauri::async_runtime::block_on(DaemonHandle::start(
                data_dir.clone(),
                index_url.clone(),
                P2pMode::PublicN0,
            )) {
                Ok(d) => d,
                Err(err) => {
                    log_line(&format!("primary_daemon_lock_fallback: {err:#}"));
                    let fallback_dir = data_dir.join(format!("instance-{}", std::process::id()));
                    tauri::async_runtime::block_on(DaemonHandle::start(
                        fallback_dir,
                        index_url,
                        P2pMode::PublicN0,
                    ))?
                }
            };

            log_line("daemon_ready");

            let daemon_http = daemon.clone();
            tauri::async_runtime::spawn(async move {
                let addr = "127.0.0.1:45820".parse().unwrap();
                let _ = serve_daemon_http(daemon_http, addr).await;
            });

            app.manage(AppState {
                daemon,
                logged_ipc: AtomicBool::new(false),
            });
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
                log_line("window_shown");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_daemon_status,
            set_index_url,
            fetch_catalog,
            list_installed,
            list_downloads,
            install_game,
            launch_game,
            set_seeding,
            uninstall_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running OpenLauncher desktop app");
}
