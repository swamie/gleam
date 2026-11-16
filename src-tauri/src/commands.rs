//! Tauri commands: the whole surface the UI can call.
//!
//! Gleam never moves, edits or deletes game files. The only things these
//! commands do to a game are: read its folder, open that folder, run its
//! executable / launcher URL, and run its own uninstaller when asked.

use crate::state::{self, AppState, Settings, EVENT_GAMES_CHANGED};
use gleam_core::{ArtHints, DetectedGame, Game, LauncherAccount, LaunchSpec, Source, SourceStatus};
use gleam_runtime::procs::StopOutcome;
use gleam_runtime::{art, launch, procs, steam_switch};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;

/// How long a game gets to close by itself before it is ended forcibly.
const STOP_GRACE: Duration = Duration::from_secs(10);

/// Emitted with an [`UpdateProgress`] while an update downloads.
const EVENT_UPDATE_PROGRESS: &str = "update-progress";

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

/// What happened when the UI asked to play a game.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LaunchOutcome {
    /// The launch is under way; progress follows as `launch-status` events.
    Started,
    /// The launcher is signed in to a different account than the one the
    /// game belongs to. Nothing was launched.
    #[serde(rename_all = "camelCase")]
    AccountMismatch {
        /// The account the game belongs to; `None` if the launcher no longer
        /// lists it on this PC.
        expected: Option<LauncherAccount>,
        /// The account that is signed in (or will be when the launcher starts).
        active: LauncherAccount,
        /// Gleam can switch to `expected` without a password.
        can_switch: bool,
    },
}

/// Starts a game. With `force`, the account check is skipped.
#[tauri::command]
pub async fn launch_game(app: AppHandle, id: String, force: Option<bool>) -> CmdResult<LaunchOutcome> {
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        if !force.unwrap_or(false) && state.settings().check_account {
            if let Some(mismatch) = account_mismatch(&game) {
                return Ok(mismatch);
            }
        }
        state.begin_launch(&app, game);
        Ok(LaunchOutcome::Started)
    })
    .await
}

/// Compares the account a game belongs to with the one its launcher is
/// signed in to. `None` when they match or when either is unknown.
fn account_mismatch(game: &Game) -> Option<LaunchOutcome> {
    let wanted = game.account_id.as_deref()?;
    let accounts = gleam_scanners::accounts(game.source);
    let active = accounts.iter().find(|a| a.active)?.clone();
    if active.id == wanted {
        return None;
    }
    // An install recorded under an account that was never signed in on this
    // PC is typically a game borrowed through family sharing, which any of
    // the family's accounts can start. There is nothing to check or switch to.
    let expected = accounts.into_iter().find(|a| a.id == wanted)?;
    let can_switch = game.source == Source::Steam && expected.remembered;
    Some(LaunchOutcome::AccountMismatch { expected: Some(expected), active, can_switch })
}

/// The folder Steam is installed in.
fn steam_dir() -> CmdResult<PathBuf> {
    gleam_scanners::detect(Source::Steam)
        .client_path
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .ok_or_else(|| "Steam is not installed".to_string())
}

/// Makes `account_id` the account Steam signs in as, using the session Steam
/// already remembers for it. No password is involved. Closes Steam if it is
/// running; the caller starts it again.
fn switch_steam_to(state: &AppState, account_id: &str) -> CmdResult<LauncherAccount> {
    let account = gleam_scanners::accounts(Source::Steam)
        .into_iter()
        .find(|a| a.id == account_id)
        .ok_or_else(|| "Steam no longer lists that account on this PC".to_string())?;
    if !account.remembered {
        return Err(format!(
            "Steam has no remembered sign-in for {}. Sign in to it once in Steam with \"Remember me\" ticked.",
            account.display_name
        ));
    }
    steam_switch::switch_account(&steam_dir()?, &account.id, &account.login, &state.data_dir).map_err(err)?;
    Ok(account)
}

/// Switches Steam to the account the game belongs to, then starts the game.
#[tauri::command]
pub async fn switch_account_and_launch(app: AppHandle, id: String) -> CmdResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        if game.source != Source::Steam {
            return Err("Switching accounts is only available for Steam games".into());
        }
        let wanted = game.account_id.clone().ok_or_else(|| "This game has no account set".to_string())?;
        switch_steam_to(&state, &wanted)?;
        // Opening the game's steam:// link starts Steam again, now signed in
        // to the right account, and Steam then starts the game.
        state.begin_launch(&app, game);
        Ok(())
    })
    .await
}

/// Switches a launcher to another remembered account and starts it again.
#[tauri::command]
pub async fn switch_account(app: AppHandle, source: Source, account_id: String) -> CmdResult<()> {
    blocking(move || {
        if source != Source::Steam {
            return Err("Switching accounts is only available for Steam".into());
        }
        let state = app.state::<AppState>();
        switch_steam_to(&state, &account_id)?;
        let exe = steam_dir()?.join("steam.exe");
        launch::run(&LaunchSpec::Exe { path: exe, args: Vec::new(), cwd: None }).map_err(err)
    })
    .await
}

/// The accounts a launcher has on this PC. Never includes a password.
#[tauri::command]
pub async fn list_accounts(source: Source) -> CmdResult<Vec<LauncherAccount>> {
    blocking(move || Ok(gleam_scanners::accounts(source))).await
}

/// Sets which launcher account a game should be played on; `None` goes back
/// to following the launcher's own record.
#[tauri::command]
pub async fn set_game_account(app: AppHandle, id: String, account_id: Option<String>) -> CmdResult<Game> {
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        state.db.set_account(&id, account_id.as_deref()).map_err(err)?;
        if account_id.is_none() {
            state.refresh_sources(&app, &[game.source]);
        }
        state::emit_game(&app, &id);
        state.game(&id)
    })
    .await
}

/// Closes a running game: asks it to close, then ends it if it has not
/// closed within ten seconds.
#[tauri::command]
pub async fn stop_game(app: AppHandle, id: String) -> CmdResult<StopOutcome> {
    blocking(move || {
        let state = app.state::<AppState>();
        let game = state.game(&id)?;
        let pids = state.monitor.pids(&id);
        procs::stop(&pids, STOP_GRACE).map_err(|e| format!("Could not stop {}: {e}", game.name))
    })
    .await
}

/// Re-reads the launchers' records (updates pending, accounts) right now.
#[tauri::command]
pub async fn refresh_library(app: AppHandle) -> CmdResult<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        let sources: Vec<Source> = state
            .db
            .sources_in_use()
            .map_err(err)?
            .into_iter()
            .filter(|s| *s != Source::Standalone)
            .collect();
        state.refresh_sources(&app, &sources);
        Ok(())
    })
    .await
}

/// What an Epic playtime import changed.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicImport {
    /// Games Epic has playtime for on the account, installed or not.
    pub on_account: usize,
    /// Library games that were matched, with what each gained.
    pub games: Vec<EpicImportedGame>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpicImportedGame {
    pub id: String,
    pub name: String,
    /// Total playtime Epic has on record.
    pub epic_secs: u64,
    /// How much of that was new to Gleam (0 when Gleam already had more).
    pub added_secs: u64,
}

/// Opens Epic's sign-in page in the user's own browser.
#[tauri::command]
pub async fn open_epic_sign_in() -> CmdResult<()> {
    blocking(|| launch::run(&LaunchSpec::Url { url: gleam_runtime::epic_playtime::sign_in_url() }).map_err(err)).await
}

/// One-time import of the playtime Epic has on record. `pasted` is the
/// single-use code Epic showed after the user signed in on Epic's website.
/// The session is ended straight after and nothing about it is stored.
#[tauri::command]
pub async fn import_epic_playtime(app: AppHandle, pasted: String) -> CmdResult<EpicImport> {
    blocking(move || {
        let state = app.state::<AppState>();
        let playtime = gleam_runtime::epic_playtime::fetch(&pasted).map_err(err)?;
        let mut games = Vec::new();
        for entry in &playtime {
            let raised = state.db.raise_playtime(Source::Epic, &entry.app_name, entry.secs).map_err(err)?;
            if let Some((id, name, added_secs)) = raised {
                state::emit_game(&app, &id);
                games.push(EpicImportedGame { id, name, epic_secs: entry.secs, added_secs });
            }
        }
        games.sort_by_key(|g| g.name.to_lowercase());
        Ok(EpicImport { on_account: playtime.len(), games })
    })
    .await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

fn update_error(e: tauri_plugin_updater::Error) -> String {
    format!("Could not check for updates: {e}")
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Asks GitHub whether a newer Gleam release exists. `None` means up to date.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> CmdResult<Option<UpdateInfo>> {
    let update = app.updater().map_err(update_error)?.check().await.map_err(update_error)?;
    Ok(update.map(|u| UpdateInfo { current_version: u.current_version, version: u.version, notes: u.body }))
}

/// Downloads the newest release, verifies its signature, installs it and
/// starts the new version. Gleam closes while the installer runs.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> CmdResult<()> {
    let update = app
        .updater()
        .map_err(update_error)?
        .check()
        .await
        .map_err(update_error)?
        .ok_or_else(|| "Gleam is already up to date".to_string())?;
    let mut downloaded = 0u64;
    let progress_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress_app.emit(EVENT_UPDATE_PROGRESS, UpdateProgress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| format!("The update could not be installed: {e}"))?;
    app.restart()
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
