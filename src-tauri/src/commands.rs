//! Tauri commands: the whole surface the UI can call.
//!
//! Gleam never moves, edits or deletes game files. The only things these
//! commands do to a game are: read its folder, open that folder, run its
//! executable / launcher URL, and run its own uninstaller when asked.

use crate::state::{self, AppState, Settings, EVENT_GAMES_CHANGED};
use gleam_core::{ArtHints, DetectedGame, Game, Source, SourceStatus};
use gleam_runtime::{art, launch};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Runs blocking work (disk scans, registry reads) off the async runtime.
async fn blocking<T, F>(f: F) -> CmdResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> CmdResult<T> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f).await.map_err(err)?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub source: Source,
    /// Games the launcher reports as installed.
    pub found: usize,
    /// How many of those were new to the library.
    pub added: usize,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub game: DetectedGame,
    pub in_library: bool,
}

#[tauri::command]
pub async fn get_games(state: State<'_, AppState>) -> CmdResult<Vec<Game>> {
    state.games()
}

#[tauri::command]
pub async fn detect_sources() -> CmdResult<Vec<SourceStatus>> {
    blocking(|| Ok(gleam_scanners::detect_all())).await
}

/// Imports every installed game from the given launchers.
#[tauri::command]
pub async fn import_sources(app: AppHandle, sources: Vec<Source>) -> CmdResult<Vec<ImportResult>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let mut results = Vec::with_capacity(sources.len());
        for source in sources {
            let result = match gleam_scanners::scan(source) {
                Ok(found) => {
                    let count = found.len();
                    match state.ingest(&app, found) {
                        Ok((_, added)) => ImportResult { source, found: count, added, error: None },
                        Err(e) => ImportResult { source, found: count, added: 0, error: Some(e) },
                    }
                }
                Err(e) => ImportResult { source, found: 0, added: 0, error: Some(e.to_string()) },
            };
            results.push(result);
        }
        Ok(results)
    })
    .await
}

/// Lists the standalone games found directly under `path`, without adding them.
#[tauri::command]
pub async fn scan_folder(app: AppHandle, path: String) -> CmdResult<Vec<Candidate>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let found = gleam_scanners::scan_folder(Path::new(&path)).map_err(err)?;
        found
            .into_iter()
            .map(|game| {
                let in_library = state.db.has_source_id(game.source, &game.source_id).map_err(err)?;
                Ok(Candidate { game, in_library })
            })
            .collect()
    })
    .await
}

/// Adds games previously returned by `scan_folder`.
#[tauri::command]
pub async fn add_detected(app: AppHandle, games: Vec<DetectedGame>) -> CmdResult<Vec<Game>> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.ingest(&app, games).map(|(stored, _)| stored)
    })
    .await
}

/// Adds a single executable the user picked by hand.
#[tauri::command]
pub async fn add_standalone(app: AppHandle, exe_path: String) -> CmdResult<Game> {
    blocking(move || {
        let state = app.state::<AppState>();
        let detected = gleam_scanners::standalone_from_exe(Path::new(&exe_path)).map_err(err)?;
        let (mut stored, _) = state.ingest(&app, vec![detected])?;
        stored.pop().ok_or_else(|| "The game could not be added".to_string())
    })
    .await
}

#[tauri::command]
pub async fn launch_game(app: AppHandle, id: String) -> CmdResult<()> {
    // Starting an exe can block on an administrator prompt, so stay off the async runtime.
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        launch::run(&game.launch).map_err(|e| format!("Could not start {}: {e}", game.name))?;
        state.db.touch_last_played(&id, state::now()).map_err(err)?;
        state::emit_game(&app, &id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn open_game_folder(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    let game = state.game(&id)?;
    let dir = game
        .install_dir
        .map(PathBuf::from)
        .or_else(|| game.exe_path.as_ref().and_then(|e| Path::new(e).parent().map(Path::to_path_buf)))
        .ok_or_else(|| format!("Gleam does not know where {} is installed", game.name))?;
    if !dir.is_dir() {
        return Err(format!("{} no longer exists", dir.display()));
    }
    launch::open_folder(&dir).map_err(err)
}

/// Runs the game's own uninstaller. Gleam deletes nothing itself, and the
/// game stays in the library until the user removes it or re-imports.
#[tauri::command]
pub async fn uninstall_game(app: AppHandle, id: String) -> CmdResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        let spec = game
            .uninstall
            .ok_or_else(|| format!("No uninstaller is known for {}", game.name))?;
        launch::run(&spec).map_err(|e| format!("Could not start the uninstaller: {e}"))
    })
    .await
}

#[tauri::command]
pub async fn set_custom_art(app: AppHandle, id: String, image_path: String) -> CmdResult<Game> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.game(&id)?;
        let copy = art::import_custom(Path::new(&image_path), &state.art_dir, &id).map_err(err)?;
        state.db.set_custom_art(&id, Some(&copy.to_string_lossy())).map_err(err)?;
        state::emit_game(&app, &id);
        state.game(&id)
    })
    .await
}

#[tauri::command]
pub async fn reset_art(app: AppHandle, id: String) -> CmdResult<Game> {
    blocking(move || {
        let state = app.state::<AppState>();
        state.db.set_custom_art(&id, None).map_err(err)?;
        let _ = art::clear_custom(&state.art_dir, &id);
        state::emit_game(&app, &id);
        state.game(&id)
    })
    .await
}

#[tauri::command]
pub async fn rename_game(app: AppHandle, state: State<'_, AppState>, id: String, name: String) -> CmdResult<Game> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A game needs a name".into());
    }
    state.db.rename(&id, name).map_err(err)?;
    state::emit_game(&app, &id);
    state.game(&id)
}

#[tauri::command]
pub async fn set_executable(app: AppHandle, id: String, exe_path: String) -> CmdResult<Game> {
    blocking(move || {
        let state = app.state::<AppState>();
        let exe = Path::new(&exe_path);
        if !exe.is_file() {
            return Err(format!("{} is not a file", exe.display()));
        }
        state.db.set_executable(&id, exe).map_err(err)?;
        state.sync_monitor();
        let game = state.game(&id)?;
        // The icon comes from the executable, so look it up again.
        let hints = ArtHints {
            steam_app_id: if game.source == Source::Steam { game.source_id.parse().ok() } else { None },
            ..ArtHints::default()
        };
        state::resolve_art_in_background(app.clone(), vec![(game.clone(), hints)]);
        state::emit_game(&app, &id);
        Ok(game)
    })
    .await
}

/// Removes the entry from Gleam only. The game's files are not touched.
#[tauri::command]
pub async fn remove_game(app: AppHandle, state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.db.remove(&id).map_err(err)?;
    let _ = art::remove_all(&state.art_dir, &id);
    state.sync_monitor();
    let _ = app.emit(EVENT_GAMES_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn set_settings(state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    state.save_settings(&settings)?;
    Ok(settings)
}
