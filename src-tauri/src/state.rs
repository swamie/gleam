//! Application state shared by every command, and the glue between the
//! library database, the process monitor and the art resolver.

use crate::db::Db;
use gleam_core::{ArtHints, DetectedGame, Game, Source};
use gleam_runtime::art::{self, ArtRequest};
use gleam_runtime::launch::{self, LaunchNote};
use gleam_runtime::monitor::{Monitor, MonitorEvent, Tracked};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// Emitted with no payload when games were added or removed; the UI refetches.
pub const EVENT_GAMES_CHANGED: &str = "games-changed";
/// Emitted with a full [`Game`] when one game changed (art, playtime, running).
pub const EVENT_GAME_UPDATED: &str = "game-updated";
/// Emitted with a [`LaunchStatus`] while a launch is being seen through.
pub const EVENT_LAUNCH_STATUS: &str = "launch-status";

const SETTINGS_KEY: &str = "settings";

/// How often the launchers' records are re-read for update / account changes.
const REFRESH_EVERY: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Allow downloading artwork (Steam's public CDN and store search).
    pub online_art: bool,
    /// Folders, on any drive, that are scanned for standalone games.
    pub scan_folders: Vec<String>,
    /// Minimise the store client's windows once a game is running.
    pub minimise_launchers: bool,
    /// Before launching, check that the launcher is signed in to the
    /// account the game belongs to.
    pub check_account: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { online_art: true, scan_folders: Vec::new(), minimise_launchers: true, check_account: true }
    }
}

/// Progress of a launch, for the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchStatus {
    pub id: String,
    /// `starting`, `waiting` (the client needs the user), `failed` or `done`.
    pub state: &'static str,
    pub message: Option<String>,
}

pub struct AppState {
    pub db: Arc<Db>,
    pub monitor: Monitor,
    /// Gleam's own data folder (database, art cache, backups).
    pub data_dir: PathBuf,
    pub art_dir: PathBuf,
    /// Games whose launch is still being seen through.
    launching: Mutex<HashSet<String>>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl AppState {
    pub fn new(db: Arc<Db>, monitor: Monitor, data_dir: PathBuf, art_dir: PathBuf) -> AppState {
        AppState { db, monitor, data_dir, art_dir, launching: Mutex::new(HashSet::new()) }
    }

    /// All games with their `running` flag filled in.
    pub fn games(&self) -> Result<Vec<Game>, String> {
        let running = self.monitor.running();
        let mut games = self.db.all_games().map_err(|e| e.to_string())?;
        for g in &mut games {
            g.running = running.contains(&g.id);
        }
        Ok(games)
    }

    pub fn game(&self, id: &str) -> Result<Game, String> {
        let mut game = self
            .db
            .get(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "That game is no longer in the library".to_string())?;
        game.running = self.monitor.running().contains(&game.id);
        Ok(game)
    }

    pub fn settings(&self) -> Settings {
        self.db
            .get_setting(SETTINGS_KEY)
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        self.db.set_setting(SETTINGS_KEY, &json).map_err(|e| e.to_string())
    }

    /// Tells the process monitor which install folders belong to which game.
    pub fn sync_monitor(&self) {
        let Ok(games) = self.db.all_games() else { return };
        let tracked = games
            .into_iter()
            .map(|g| Tracked {
                id: g.id,
                install_dir: g.install_dir.map(PathBuf::from),
                exe_path: g.exe_path.map(PathBuf::from),
            })
            .collect();
        self.monitor.set_tracked(tracked);
    }

    /// Adds detected games to the library (or refreshes existing entries),
    /// then resolves their artwork in the background.
    /// Returns the stored games and how many of them were new.
    pub fn ingest(&self, app: &AppHandle, detected: Vec<DetectedGame>) -> Result<(Vec<Game>, usize), String> {
        let now = now();
        let mut stored = Vec::with_capacity(detected.len());
        let mut art_jobs = Vec::new();
        let mut added = 0;
        for d in detected {
            let (game, inserted) = self.db.upsert_detected(&d, now).map_err(|e| e.to_string())?;
            if inserted {
                added += 1;
            }
            if game.cover_art.is_none() || game.icon.is_none() || (game.hero_art.is_none() && !game.has_custom_art) {
                art_jobs.push((game.clone(), d.art));
            }
            stored.push(game);
        }
        self.sync_monitor();
        let _ = app.emit(EVENT_GAMES_CHANGED, ());
        resolve_art_in_background(app.clone(), art_jobs);
        Ok((stored, added))
    }

    /// Re-reads the launchers' own records for games that are already in the
    /// library: install location, whether an update is pending, which account
    /// the game belongs to. Never adds or removes a game.
    pub fn refresh_sources(&self, app: &AppHandle, sources: &[Source]) {
        let now = now();
        let mut changed = false;
        for source in sources {
            let Ok(found) = gleam_scanners::scan(*source) else { continue };
            for d in found {
                if !self.db.has_source_id(d.source, &d.source_id).unwrap_or(false) {
                    continue;
                }
                let before = self.db.get_by_source_id(d.source, &d.source_id).ok().flatten();
                if let Ok((after, _)) = self.db.upsert_detected(&d, now) {
                    changed |= before.as_ref() != Some(&after);
                }
            }
        }
        if changed {
            self.sync_monitor();
            let _ = app.emit(EVENT_GAMES_CHANGED, ());
        }
    }

    /// Starts `game` on a background thread and sees the launch through
    /// (some clients need to be started, or nudged again, before the game
    /// appears). Progress and failures reach the UI as `launch-status` events.
    pub fn begin_launch(&self, app: &AppHandle, game: Game) {
        if !lock(&self.launching).insert(game.id.clone()) {
            return; // Already being launched.
        }
        let _ = self.db.touch_last_played(&game.id, now());
        emit_game(app, &game.id);
        let app = app.clone();
        std::thread::spawn(move || {
            let Some(state) = app.try_state::<AppState>() else { return };
            let id = game.id.clone();
            let status = |state_name: &'static str, message: Option<String>| {
                let _ = app.emit(EVENT_LAUNCH_STATUS, LaunchStatus { id: id.clone(), state: state_name, message });
            };
            status("starting", None);
            let client = game.source.display_name();
            let result = launch::start_game(
                game.source,
                &game.launch,
                &|| state.monitor.running().contains(&id),
                &|note| match note {
                    LaunchNote::StartingClient => status("starting", Some(format!("Starting {client} first…"))),
                    LaunchNote::WaitingForClient => status(
                        "waiting",
                        Some(format!(
                            "{client} is open but {} hasn't started. If it's asking you to sign in or update, do that; Gleam will start the game as soon as it can.",
                            game.name
                        )),
                    ),
                },
            );
            lock(&state.launching).remove(&id);
            match result {
                Ok(()) => status("done", None),
                Err(e) => status("failed", Some(format!("Could not start {}: {e}", game.name))),
            }
        });
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sends the current state of one game to the UI.
pub fn emit_game(app: &AppHandle, id: &str) {
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(game) = state.game(id) {
            let _ = app.emit(EVENT_GAME_UPDATED, game);
        }
    }
}

/// Art lookups can hit the disk and the network, so they never block a command.
pub fn resolve_art_in_background(app: AppHandle, jobs: Vec<(Game, ArtHints)>) {
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let Some(state) = app.try_state::<AppState>() else { return };
        let online = state.settings().online_art;
        for (game, hints) in jobs {
            let request = ArtRequest {
                key: game.id.clone(),
                name: game.name.clone(),
                source: game.source,
                exe_path: game.exe_path.as_ref().map(PathBuf::from),
                hints,
            };
            let found = art::resolve(&request, &state.art_dir, online);
            let as_str = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
            let (hero, cover, icon) = (as_str(&found.hero), as_str(&found.cover), as_str(&found.icon));
            if hero.is_none() && cover.is_none() && icon.is_none() {
                continue;
            }
            if state.db.set_auto_art(&game.id, hero.as_deref(), cover.as_deref(), icon.as_deref()).is_ok() {
                emit_game(&app, &game.id);
            }
        }
    });
}

/// Called on the monitor thread whenever a tracked game starts, keeps
/// running, or stops. This is the only place playtime is written.
pub fn on_monitor_event(app: &AppHandle, db: &Db, event: MonitorEvent) {
    let id = match &event {
        MonitorEvent::Started { id } => {
            let _ = db.touch_last_played(id, now());
            minimise_client_in_background(app, db, id);
            id
        }
        MonitorEvent::Tick { id, secs } => {
            let _ = db.add_playtime(id, *secs, now());
            id
        }
        MonitorEvent::Stopped { id } => {
            // Playing may have changed what the launcher records (an update
            // that was pending is now applied, a different account ran it).
            if let Ok(Some(game)) = db.get(id) {
                refresh_in_background(app, vec![game.source]);
            }
            id
        }
    };
    emit_game(app, id);
}

/// Once a game is up, its store client is only in the way: minimise the
/// client's windows so it stops drawing. Launchers tend to pop their window
/// up a little after the game starts, so this is done a few times.
fn minimise_client_in_background(app: &AppHandle, db: &Db, id: &str) {
    let Ok(Some(game)) = db.get(id) else { return };
    if game.source == Source::Standalone {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for delay in [3u64, 9, 20] {
            std::thread::sleep(Duration::from_secs(delay));
            let Some(state) = app.try_state::<AppState>() else { return };
            if !state.settings().minimise_launchers || !state.monitor.running().contains(&game.id) {
                return;
            }
            gleam_runtime::clients::minimise(game.source);
        }
    });
}

pub fn refresh_in_background(app: &AppHandle, sources: Vec<Source>) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(state) = app.try_state::<AppState>() {
            state.refresh_sources(&app, &sources);
        }
    });
}

/// Keeps update and account information current while Gleam is open.
pub fn start_periodic_refresh(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        loop {
            {
                let Some(state) = app.try_state::<AppState>() else { return };
                let sources: Vec<Source> = state
                    .db
                    .sources_in_use()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|s| *s != Source::Standalone)
                    .collect();
                state.refresh_sources(&app, &sources);
            }
            std::thread::sleep(REFRESH_EVERY);
        }
    });
}
