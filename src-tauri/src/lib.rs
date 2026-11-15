//! Gleam: a universal game launcher.

mod commands;
mod db;
mod state;

use db::Db;
use gleam_runtime::monitor::Monitor;
use state::AppState;
use std::sync::Arc;
use std::time::Duration;
use tauri::Manager;

/// How often running processes are matched against the library.
const MONITOR_INTERVAL: Duration = Duration::from_secs(5);

pub fn run() {
    tauri::Builder::default()
        // A second copy would double-count playtime, so focus the first instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let art_dir = data_dir.join("art");
            std::fs::create_dir_all(&art_dir)?;
            // The UI may load images from the art folder and nowhere else. This is
            // granted here, after the folder exists, so that Tauri resolves it to
            // its real location (the static scope in tauri.conf.json is computed
            // before first run creates the folder, and misses redirected or
            // symlinked AppData folders).
            app.asset_protocol_scope().allow_directory(&art_dir, true)?;

            let db = Arc::new(Db::open(&data_dir.join("gleam.db"))?);

            let handle = app.handle().clone();
            let monitor_db = db.clone();
            let monitor = Monitor::spawn(MONITOR_INTERVAL, move |event| {
                state::on_monitor_event(&handle, &monitor_db, event);
            });

            let state = AppState { db, monitor, art_dir };
            state.sync_monitor();
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_games,
            commands::detect_sources,
            commands::import_sources,
            commands::scan_folder,
            commands::add_detected,
            commands::add_standalone,
            commands::launch_game,
            commands::open_game_folder,
            commands::uninstall_game,
            commands::set_custom_art,
            commands::reset_art,
            commands::rename_game,
            commands::set_executable,
            commands::remove_game,
            commands::get_settings,
            commands::set_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Gleam");
}
