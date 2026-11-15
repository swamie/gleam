//! Application state shared by every command, and the glue between the
//! library database, the process monitor and the art resolver.

use crate::db::Db;
use gleam_core::{ArtHints, DetectedGame, Game};
use gleam_runtime::art::{self, ArtRequest};
use gleam_runtime::monitor::{Monitor, MonitorEvent, Tracked};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// Emitted with no payload when games were added or removed; the UI refetches.
pub const EVENT_GAMES_CHANGED: &str = "games-changed";
/// Emitted with a full [`Game`] when one game changed (art, playtime, running).
pub const EVENT_GAME_UPDATED: &str = "game-updated";

const SETTINGS_KEY: &str = "settings";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Allow downloading artwork (Steam's public CDN and store search).
    pub online_art: bool,
    /// Folders, on any drive, that are scanned for standalone games.
    pub scan_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { online_art: true, scan_folders: Vec::new() }
    }
}

pub struct AppState {
    pub db: Arc<Db>,
    pub monitor: Monitor,
    pub art_dir: PathBuf,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl AppState {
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
            id
        }
        MonitorEvent::Tick { id, secs } => {
            let _ = db.add_playtime(id, *secs, now());
            id
        }
        MonitorEvent::Stopped { id } => id,
    };
    emit_game(app, id);
}
