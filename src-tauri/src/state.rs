//! Application state shared by every command, and the glue between the
//! library database, the process monitor and the art resolver.

use crate::db::Db;
use gleam_core::{ArtHints, DetectedGame, Game, Source, UpdateState};
use gleam_runtime::art::{self, ArtRequest};
use gleam_runtime::launch::{self, LaunchNote};
use gleam_runtime::monitor::{Monitor, MonitorEvent, Tracked};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// How long a requested update is shown as "updating" before the launcher's
/// own record has to agree (Steam took about half a minute in testing).
const UPDATE_REQUEST_GRACE_SECS: i64 = 180;
/// How long a requested update is followed closely.
const UPDATE_WATCH_SECS: i64 = 2 * 60 * 60;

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
    /// `starting`, `waiting` (the client needs the user), `failed`, `done`
    /// or `cancelled` (the user gave up on it).
    pub state: &'static str,
    pub message: Option<String>,
}

pub struct AppState {
    pub db: Arc<Db>,
    pub monitor: Monitor,
    /// Gleam's own data folder (database, art cache, backups).
    pub data_dir: PathBuf,
    pub art_dir: PathBuf,
    /// Games whose launch is still being seen through, each with the flag
    /// that tells its launch thread the user cancelled.
    launching: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Games whose missing artwork has already been looked for since Gleam
    /// started, so a game that simply has none is not looked up over and over.
    art_tried: Mutex<std::collections::HashSet<String>>,
    /// Games Gleam has just asked a launcher to update, with the time (unix
    /// seconds) of the request. A launcher takes a little while to record
    /// that it started, so until then the game is shown as updating anyway.
    update_requested: Mutex<HashMap<String, i64>>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl AppState {
    pub fn new(db: Arc<Db>, monitor: Monitor, data_dir: PathBuf, art_dir: PathBuf) -> AppState {
        AppState { db, monitor, data_dir, art_dir, launching: Mutex::new(HashMap::new()), art_tried: Mutex::new(Default::default()), update_requested: Mutex::new(HashMap::new()) }
    }

    /// All games with their `running` flag filled in.
    pub fn games(&self) -> Result<Vec<Game>, String> {
        let running = self.monitor.running();
        let mut games = self.db.all_games().map_err(|e| e.to_string())?;
        for g in &mut games {
            g.running = running.contains(&g.id);
            self.apply_update_request(g);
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
        self.apply_update_request(&mut game);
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
            if game.cover_art.is_none()
                || game.icon.is_none()
                || (game.hero_art.is_none() && !game.has_custom_art)
                || self.wants_logo(&game, &d.art)
            {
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
        let mut art_jobs = Vec::new();
        for source in sources {
            let Ok(found) = gleam_scanners::scan(*source) else { continue };
            for d in found {
                if !self.db.has_source_id(d.source, &d.source_id).unwrap_or(false) {
                    continue;
                }
                let before = self.db.get_by_source_id(d.source, &d.source_id).ok().flatten();
                if let Ok((after, _)) = self.db.upsert_detected(&d, now) {
                    changed |= before.as_ref() != Some(&after);
                    // Still no splash or cover: look once more per run, now
                    // that the scan has fresh hints (and newer Gleam versions
                    // know more sources).
                    let incomplete = after.cover_art.is_none() || after.hero_art.is_none() || self.wants_logo(&after, &d.art);
                    if incomplete && lock(&self.art_tried).insert(after.id.clone()) {
                        art_jobs.push((after, d.art));
                    }
                }
            }
        }
        resolve_art_in_background(app.clone(), art_jobs);
        if changed {
            self.sync_monitor();
            let _ = app.emit(EVENT_GAMES_CHANGED, ());
        }
    }

    /// A game without a logo is worth an art lookup when its launcher has a
    /// logo file on disk, or when the online sources were never asked.
    fn wants_logo(&self, game: &Game, hints: &ArtHints) -> bool {
        game.logo_art.is_none() && (hints.logo.is_some() || self.db.logo_lookup_due(&game.id).unwrap_or(false))
    }

    /// Starts `game` on a background thread and sees the launch through
    /// (some clients need to be started, or nudged again, before the game
    /// appears). Progress and failures reach the UI as `launch-status` events.
    pub fn begin_launch(&self, app: &AppHandle, game: Game) {
        let cancelled = Arc::new(AtomicBool::new(false));
        {
            let mut launching = lock(&self.launching);
            if launching.contains_key(&game.id) {
                return; // Already being launched.
            }
            launching.insert(game.id.clone(), cancelled.clone());
        }
        let _ = self.db.touch_last_played(&game.id, now());
        emit_game(app, &game.id);
        let app = app.clone();
        std::thread::spawn(move || {
            let Some(state) = app.try_state::<AppState>() else { return };
            let id = game.id.clone();
            let given_up = || cancelled.load(Ordering::Relaxed);
            let status = |state_name: &'static str, message: Option<String>| {
                // Once cancelled, the launch has nothing more to say.
                if !given_up() {
                    let _ = app.emit(EVENT_LAUNCH_STATUS, LaunchStatus { id: id.clone(), state: state_name, message });
                }
            };
            status("starting", None);
            let client = game.source.display_name();
            let result = launch::start_game(
                game.source,
                &game.launch,
                // A cancelled launch stops waiting (and re-sending) at once,
                // exactly as if the game had turned up.
                &|| given_up() || state.monitor.running().contains(&id),
                &|note| match note {
                    LaunchNote::StartingClient => status("starting", Some(format!("Starting {client} first…"))),
                    LaunchNote::WaitingForClient => status(
                        "waiting",
                        Some(format!(
                            "{client} is open but {} hasn't started. If it's asking you to sign in or update, do that; Gleam will start the game as soon as it can.",
                            game.name
                        )),
                    ),
                    LaunchNote::PressPlayInClient => status(
                        "waiting",
                        Some(format!(
                            "{client} is open on {name}: press Play there. Riot no longer lets other apps start its games, but Gleam will track {name} as soon as it is running.",
                            name = game.name
                        )),
                    ),
                },
            );
            {
                // Only clear our own entry: after a cancel, the user may
                // already have started this game again.
                let mut launching = lock(&state.launching);
                if launching.get(&id).is_some_and(|flag| Arc::ptr_eq(flag, &cancelled)) {
                    launching.remove(&id);
                }
            }
            if given_up() {
                return;
            }
            match result {
                Ok(()) => status("done", None),
                Err(e) => status("failed", Some(format!("Could not start {}: {e}", game.name))),
            }
        });
    }

    /// A game whose update Gleam requested moments ago counts as updating
    /// until the launcher's own record catches up.
    fn apply_update_request(&self, game: &mut Game) {
        if game.update_state != UpdateState::Available {
            return;
        }
        if let Some(at) = lock(&self.update_requested).get(&game.id) {
            if now() - at < UPDATE_REQUEST_GRACE_SECS {
                game.update_state = UpdateState::Updating;
            }
        }
    }

    /// Asks the game's launcher to update it without starting it, then keeps
    /// re-reading the launcher's records until the update is done.
    pub fn request_update(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let game = self.game(id)?;
        let client = game.source.display_name();
        let spec = launch::update_request(game.source, &game.source_id, &game.launch)
            .ok_or_else(|| format!("{client} updates its games when they start, so press Play to update {}", game.name))?;
        launch::run(&spec).map_err(|e| format!("Could not ask {client} to update {}: {e}", game.name))?;
        let already_watching = lock(&self.update_requested).insert(game.id.clone(), now()).is_some();
        emit_game(app, id);
        if !already_watching {
            watch_update(app.clone(), game);
        }
        Ok(())
    }

    /// Looks for a game's artwork again from scratch: forgets the splash
    /// and cover Gleam found before (never the user's own images), re-reads
    /// the launcher's records for fresh hints, and resolves in the background.
    pub fn refetch_art(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let game = self.game(id)?;
        art::forget_found(&self.art_dir, id).map_err(|e| e.to_string())?;
        self.db.clear_found_art(id).map_err(|e| e.to_string())?;
        let hints = gleam_scanners::scan(game.source)
            .ok()
            .and_then(|found| found.into_iter().find(|d| d.source_id == game.source_id))
            .map(|d| d.art)
            .unwrap_or_else(|| ArtHints {
                steam_app_id: if game.source == Source::Steam { game.source_id.parse().ok() } else { None },
                ..ArtHints::default()
            });
        let game = self.game(id)?;
        emit_game(app, id);
        resolve_art_in_background(app.clone(), vec![(game, hints)]);
        Ok(())
    }

    /// Gives up on a launch that is still being seen through: Gleam stops
    /// waiting for the game and stops nudging its client. Nothing that has
    /// already been opened is closed. Returns false if no launch was pending.
    pub fn cancel_launch(&self, id: &str) -> bool {
        // Removing the entry lets the game be launched again straight away,
        // even while the cancelled launch is still winding down.
        match lock(&self.launching).remove(id) {
            Some(flag) => {
                flag.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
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
                source_id: game.source_id.clone(),
                exe_path: game.exe_path.as_ref().map(PathBuf::from),
                hints,
            };
            let found = art::resolve(&request, &state.art_dir, online);
            let as_str = |p: &Option<PathBuf>| p.as_ref().map(|p| p.to_string_lossy().into_owned());
            let (hero, cover, icon) = (as_str(&found.hero), as_str(&found.cover), as_str(&found.icon));
            let logo = as_str(&found.logo);
            if online {
                let _ = state.db.mark_logo_checked(&game.id);
            }
            if hero.is_none() && cover.is_none() && icon.is_none() && logo.is_none() {
                continue;
            }
            let stored = state.db.set_auto_art(&game.id, hero.as_deref(), cover.as_deref(), icon.as_deref()).is_ok();
            let stored_logo = logo.is_some_and(|path| state.db.set_auto_logo(&game.id, &path).is_ok());
            if stored || stored_logo {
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

/// After an update was requested: re-read the launcher's records often, so
/// the UI follows the update and returns to Play soon after it finishes.
fn watch_update(app: AppHandle, game: Game) {
    std::thread::spawn(move || {
        let started = now();
        loop {
            let waited = now() - started;
            std::thread::sleep(Duration::from_secs(if waited < 300 { 10 } else { 30 }));
            let Some(state) = app.try_state::<AppState>() else { return };
            state.refresh_sources(&app, &[game.source]);
            let current = state.db.get(&game.id).ok().flatten().map(|g| g.update_state);
            // Done, gone from the library, or taking longer than anyone should watch.
            let finished = !matches!(current, Some(UpdateState::Available) | Some(UpdateState::Updating));
            let gave_up = waited > UPDATE_WATCH_SECS || (current == Some(UpdateState::Available) && waited > UPDATE_REQUEST_GRACE_SECS);
            if finished || gave_up {
                lock(&state.update_requested).remove(&game.id);
                emit_game(&app, &game.id);
                return;
            }
            emit_game(&app, &game.id);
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
