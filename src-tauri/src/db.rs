//! SQLite persistence for the library. One connection behind a mutex is
//! plenty: writes are small and rare (imports, playtime ticks).

use gleam_core::{DetectedGame, Game, LaunchSpec, LogoLayout, Source, UpdateState};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use std::sync::Mutex;

pub type DbResult<T> = Result<T, rusqlite::Error>;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS games (
    id            TEXT PRIMARY KEY,
    name          TEXT NOT NULL,
    name_locked   INTEGER NOT NULL DEFAULT 0,
    source        TEXT NOT NULL,
    source_id     TEXT NOT NULL,
    install_dir   TEXT,
    exe_path      TEXT,
    exe_locked    INTEGER NOT NULL DEFAULT 0,
    launch        TEXT NOT NULL,
    uninstall     TEXT,
    hero_art      TEXT,
    cover_art     TEXT,
    icon          TEXT,
    custom_art    TEXT,
    playtime_secs INTEGER NOT NULL DEFAULT 0,
    last_played   INTEGER,
    added_at      INTEGER NOT NULL,
    update_state  TEXT NOT NULL DEFAULT 'unknown',
    account_id    TEXT,
    account_locked INTEGER NOT NULL DEFAULT 0,
    custom_cover  TEXT,
    logo_art      TEXT,
    custom_logo   TEXT,
    logo_layout   TEXT,
    custom_logo_layout TEXT,
    logo_checked  INTEGER NOT NULL DEFAULT 0,
    UNIQUE (source, source_id)
);
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

/// Columns added after the first release, applied to existing libraries.
const ADDED_COLUMNS: &[(&str, &str)] = &[
    ("update_state", "TEXT NOT NULL DEFAULT 'unknown'"),
    ("account_id", "TEXT"),
    ("account_locked", "INTEGER NOT NULL DEFAULT 0"),
    ("custom_cover", "TEXT"),
    ("logo_art", "TEXT"),
    ("custom_logo", "TEXT"),
    ("logo_layout", "TEXT"),
    ("custom_logo_layout", "TEXT"),
    ("logo_checked", "INTEGER NOT NULL DEFAULT 0"),
];

const COLS: &str = "id, name, source, source_id, install_dir, exe_path, launch, uninstall, \
                    hero_art, cover_art, icon, custom_art, playtime_secs, last_played, added_at, \
                    update_state, account_id, custom_cover, \
                    logo_art, custom_logo, logo_layout, custom_logo_layout";

pub struct Db {
    conn: Mutex<Connection>,
}

fn json_err(col: usize, e: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(col, rusqlite::types::Type::Text, Box::new(e))
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn row_to_game(row: &Row) -> DbResult<Game> {
    let source: String = row.get(2)?;
    let launch: String = row.get(6)?;
    let uninstall: Option<String> = row.get(7)?;
    let hero: Option<String> = row.get(8)?;
    let custom: Option<String> = row.get(11)?;
    let cover: Option<String> = row.get(9)?;
    let custom_cover: Option<String> = row.get(17)?;
    let logo: Option<String> = row.get(18)?;
    let custom_logo: Option<String> = row.get(19)?;
    let layout = |col: usize| -> DbResult<Option<LogoLayout>> {
        Ok(row.get::<_, Option<String>>(col)?.and_then(|json| serde_json::from_str(&json).ok()))
    };
    let (found_layout, custom_layout) = (layout(20)?, layout(21)?);
    Ok(Game {
        id: row.get(0)?,
        name: row.get(1)?,
        source: Source::parse(&source).unwrap_or(Source::Standalone),
        source_id: row.get(3)?,
        install_dir: row.get(4)?,
        exe_path: row.get(5)?,
        launch: serde_json::from_str(&launch).map_err(|e| json_err(6, e))?,
        uninstall: uninstall.and_then(|u| serde_json::from_str(&u).ok()),
        has_custom_art: custom.is_some(),
        hero_art: custom.or(hero),
        has_custom_cover: custom_cover.is_some(),
        cover_art: custom_cover.or(cover),
        has_custom_logo: custom_logo.is_some(),
        logo_art: custom_logo.or(logo),
        has_custom_logo_layout: custom_layout.is_some(),
        logo_layout: custom_layout.or(found_layout).unwrap_or_default(),
        icon: row.get(10)?,
        playtime_secs: row.get::<_, i64>(12)?.max(0) as u64,
        last_played: row.get(13)?,
        added_at: row.get(14)?,
        running: false,
        update_state: UpdateState::parse(&row.get::<_, String>(15)?),
        account_id: row.get(16)?,
    })
}

/// Brings a library created by an older Gleam up to the current schema.
/// Only ever adds columns; nothing is dropped or rewritten.
fn migrate(conn: &Connection) -> DbResult<()> {
    let existing: Vec<String> = {
        let mut stmt = conn.prepare("SELECT name FROM pragma_table_info('games')")?;
        let names = stmt.query_map([], |r| r.get::<_, String>(0))?;
        names.collect::<DbResult<_>>()?
    };
    for (name, definition) in ADDED_COLUMNS {
        if !existing.iter().any(|c| c == name) {
            conn.execute_batch(&format!("ALTER TABLE games ADD COLUMN {name} {definition};"))?;
        }
    }
    Ok(())
}

fn get_in(conn: &Connection, id: &str) -> DbResult<Option<Game>> {
    conn.query_row(&format!("SELECT {COLS} FROM games WHERE id = ?1"), params![id], row_to_game)
        .optional()
}

impl Db {
    pub fn open(path: &Path) -> DbResult<Db> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        conn.execute_batch(SCHEMA)?;
        migrate(&conn)?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    #[cfg(test)]
    pub fn in_memory() -> Db {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        migrate(&conn).unwrap();
        Db { conn: Mutex::new(conn) }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn all_games(&self) -> DbResult<Vec<Game>> {
        let conn = self.lock();
        let mut stmt =
            conn.prepare(&format!("SELECT {COLS} FROM games ORDER BY name COLLATE NOCASE"))?;
        let rows = stmt.query_map([], row_to_game)?;
        rows.collect()
    }

    pub fn get(&self, id: &str) -> DbResult<Option<Game>> {
        get_in(&self.lock(), id)
    }

    pub fn get_by_source_id(&self, source: Source, source_id: &str) -> DbResult<Option<Game>> {
        self.lock()
            .query_row(
                &format!("SELECT {COLS} FROM games WHERE source = ?1 AND source_id = ?2"),
                params![source.as_str(), source_id],
                row_to_game,
            )
            .optional()
    }

    pub fn has_source_id(&self, source: Source, source_id: &str) -> DbResult<bool> {
        let conn = self.lock();
        let found: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM games WHERE source = ?1 AND source_id = ?2",
                params![source.as_str(), source_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    /// Inserts a newly detected game, or refreshes the install details of one
    /// that is already in the library. Anything the user customised (name,
    /// executable, art) and all recorded playtime is preserved. Returns the
    /// stored game and whether it was newly inserted.
    pub fn upsert_detected(&self, d: &DetectedGame, now: i64) -> DbResult<(Game, bool)> {
        let conn = self.lock();
        let launch = serde_json::to_string(&d.launch).map_err(|e| json_err(6, e))?;
        let uninstall = match &d.uninstall {
            Some(u) => Some(serde_json::to_string(u).map_err(|e| json_err(7, e))?),
            None => None,
        };
        let install_dir = path_str(&d.install_dir);
        let exe_path = d.exe_path.as_deref().map(path_str);
        let playtime = d.imported_playtime_secs.unwrap_or(0) as i64;
        let logo_layout = d.art.logo_layout.as_ref().and_then(|l| serde_json::to_string(l).ok());

        let existing: Option<String> = conn
            .query_row(
                "SELECT id FROM games WHERE source = ?1 AND source_id = ?2",
                params![d.source.as_str(), d.source_id],
                |r| r.get(0),
            )
            .optional()?;

        let (id, inserted) = match existing {
            Some(id) => {
                conn.execute(
                    "UPDATE games SET
                        name          = CASE WHEN name_locked = 1 THEN name ELSE ?2 END,
                        install_dir   = ?3,
                        exe_path      = CASE WHEN exe_locked = 1 THEN exe_path ELSE COALESCE(?4, exe_path) END,
                        launch        = CASE WHEN exe_locked = 1 THEN launch ELSE ?5 END,
                        uninstall     = ?6,
                        playtime_secs = MAX(playtime_secs, ?7),
                        last_played   = CASE
                                            WHEN ?8 IS NULL THEN last_played
                                            WHEN last_played IS NULL OR last_played < ?8 THEN ?8
                                            ELSE last_played
                                        END,
                        update_state  = ?9,
                        account_id    = CASE WHEN account_locked = 1 THEN account_id ELSE COALESCE(?10, account_id) END,
                        logo_layout   = COALESCE(?11, logo_layout)
                     WHERE id = ?1",
                    params![
                        id,
                        d.name,
                        install_dir,
                        exe_path,
                        launch,
                        uninstall,
                        playtime,
                        d.imported_last_played,
                        d.update_state.as_str(),
                        d.account_id,
                        logo_layout
                    ],
                )?;
                (id, false)
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO games
                        (id, name, source, source_id, install_dir, exe_path, launch, uninstall,
                         playtime_secs, last_played, added_at, update_state, account_id, logo_layout)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                    params![
                        id,
                        d.name,
                        d.source.as_str(),
                        d.source_id,
                        install_dir,
                        exe_path,
                        launch,
                        uninstall,
                        playtime,
                        d.imported_last_played,
                        now,
                        d.update_state.as_str(),
                        d.account_id,
                        logo_layout
                    ],
                )?;
                (id, true)
            }
        };
        let game = get_in(&conn, &id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        Ok((game, inserted))
    }

    /// Stores automatically resolved art. `None` leaves a column unchanged.
    pub fn set_auto_art(
        &self,
        id: &str,
        hero: Option<&str>,
        cover: Option<&str>,
        icon: Option<&str>,
    ) -> DbResult<()> {
        self.lock().execute(
            "UPDATE games SET
                hero_art  = COALESCE(?2, hero_art),
                cover_art = COALESCE(?3, cover_art),
                icon      = COALESCE(?4, icon)
             WHERE id = ?1",
            params![id, hero, cover, icon],
        )?;
        Ok(())
    }

    pub fn set_custom_art(&self, id: &str, path: Option<&str>) -> DbResult<()> {
        self.lock()
            .execute("UPDATE games SET custom_art = ?2 WHERE id = ?1", params![id, path])?;
        Ok(())
    }

    pub fn set_custom_cover(&self, id: &str, path: Option<&str>) -> DbResult<()> {
        self.lock()
            .execute("UPDATE games SET custom_cover = ?2 WHERE id = ?1", params![id, path])?;
        Ok(())
    }

    /// Stores the logo Gleam found for a game.
    pub fn set_auto_logo(&self, id: &str, path: &str) -> DbResult<()> {
        self.lock().execute("UPDATE games SET logo_art = ?2 WHERE id = ?1", params![id, path])?;
        Ok(())
    }

    pub fn set_custom_logo(&self, id: &str, path: Option<&str>) -> DbResult<()> {
        self.lock()
            .execute("UPDATE games SET custom_logo = ?2 WHERE id = ?1", params![id, path])?;
        Ok(())
    }

    /// The user's own logo position; `None` goes back to the launcher's.
    pub fn set_custom_logo_layout(&self, id: &str, layout: Option<&LogoLayout>) -> DbResult<()> {
        let json = layout.and_then(|l| serde_json::to_string(l).ok());
        self.lock()
            .execute("UPDATE games SET custom_logo_layout = ?2 WHERE id = ?1", params![id, json])?;
        Ok(())
    }

    /// True while Gleam has neither a logo for the game nor a record of
    /// having looked online for one.
    pub fn logo_lookup_due(&self, id: &str) -> DbResult<bool> {
        let due: Option<i64> = self
            .lock()
            .query_row(
                "SELECT 1 FROM games WHERE id = ?1 AND logo_art IS NULL AND custom_logo IS NULL AND logo_checked = 0",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(due.is_some())
    }

    /// Records that the online sources were asked for this game's logo.
    pub fn mark_logo_checked(&self, id: &str) -> DbResult<()> {
        self.lock().execute("UPDATE games SET logo_checked = 1 WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Forgets the automatically found splash, cover and logo (not the icon,
    /// and not anything the user chose), ahead of looking for them again.
    pub fn clear_found_art(&self, id: &str) -> DbResult<()> {
        self.lock().execute(
            "UPDATE games SET hero_art = NULL, cover_art = NULL, logo_art = NULL, logo_checked = 0 WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn add_playtime(&self, id: &str, secs: u64, now: i64) -> DbResult<()> {
        self.lock().execute(
            "UPDATE games SET playtime_secs = playtime_secs + ?2, last_played = ?3 WHERE id = ?1",
            params![id, secs as i64, now],
        )?;
        Ok(())
    }

    pub fn touch_last_played(&self, id: &str, now: i64) -> DbResult<()> {
        self.lock()
            .execute("UPDATE games SET last_played = ?2 WHERE id = ?1", params![id, now])?;
        Ok(())
    }

    pub fn rename(&self, id: &str, name: &str) -> DbResult<()> {
        self.lock().execute(
            "UPDATE games SET name = ?2, name_locked = 1 WHERE id = ?1",
            params![id, name],
        )?;
        Ok(())
    }

    /// Points a game at a different executable. For games that are launched
    /// by running an exe, the launch spec follows; store games keep launching
    /// through their client and only use the exe for icons and tracking.
    pub fn set_executable(&self, id: &str, exe: &Path) -> DbResult<()> {
        let conn = self.lock();
        let Some(game) = get_in(&conn, id)? else {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        };
        let dir = exe.parent().map(Path::to_path_buf);
        let launch = match game.launch {
            LaunchSpec::Exe { args, .. } => {
                LaunchSpec::Exe { path: exe.to_path_buf(), args, cwd: dir.clone() }
            }
            url @ LaunchSpec::Url { .. } => url,
        };
        let launch = serde_json::to_string(&launch).map_err(|e| json_err(6, e))?;
        conn.execute(
            "UPDATE games SET
                exe_path = ?2, launch = ?3, exe_locked = 1,
                install_dir = COALESCE(install_dir, ?4)
             WHERE id = ?1",
            params![id, path_str(exe), launch, dir.as_deref().map(path_str)],
        )?;
        Ok(())
    }

    /// Sets which launcher account the game should be played on. A value
    /// chosen by the user sticks; `None` hands the choice back to the launcher's
    /// own record, which the next library refresh fills in again.
    pub fn set_account(&self, id: &str, account_id: Option<&str>) -> DbResult<()> {
        self.lock().execute(
            "UPDATE games SET account_id = ?2, account_locked = ?3 WHERE id = ?1",
            params![id, account_id, account_id.is_some()],
        )?;
        Ok(())
    }

    /// Raises a game's playtime to `secs` if that is more than is recorded
    /// (never lowers it: Gleam's own tracking and a launcher's total overlap,
    /// so the larger figure is the better one). Returns the game's id, name
    /// and the seconds gained, or `None` if the game is not in the library.
    pub fn raise_playtime(&self, source: Source, source_id: &str, secs: u64) -> DbResult<Option<(String, String, u64)>> {
        let conn = self.lock();
        let found: Option<(String, String, i64)> = conn
            .query_row(
                "SELECT id, name, playtime_secs FROM games WHERE source = ?1 AND source_id = ?2",
                params![source.as_str(), source_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((id, name, before)) = found else { return Ok(None) };
        let before = before.max(0) as u64;
        if secs > before {
            conn.execute("UPDATE games SET playtime_secs = ?2 WHERE id = ?1", params![id, secs as i64])?;
        }
        Ok(Some((id, name, secs.saturating_sub(before))))
    }

    /// The sources that have at least one game in the library.
    pub fn sources_in_use(&self) -> DbResult<Vec<Source>> {
        let conn = self.lock();
        let mut stmt = conn.prepare("SELECT DISTINCT source FROM games")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.filter_map(|s| s.ok()).filter_map(|s| Source::parse(&s)).collect())
    }

    pub fn remove(&self, id: &str) -> DbResult<()> {
        self.lock().execute("DELETE FROM games WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> DbResult<Option<String>> {
        self.lock()
            .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> DbResult<()> {
        self.lock().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gleam_core::ArtHints;
    use std::path::PathBuf;

    fn detected(name: &str, playtime: Option<u64>) -> DetectedGame {
        DetectedGame {
            source: Source::Steam,
            source_id: "588650".into(),
            name: name.into(),
            install_dir: PathBuf::from(r"D:\SteamLibrary\steamapps\common\Dead Cells"),
            exe_path: Some(PathBuf::from(r"D:\SteamLibrary\steamapps\common\Dead Cells\deadcells.exe")),
            launch: LaunchSpec::Url { url: "steam://rungameid/588650".into() },
            uninstall: Some(LaunchSpec::Url { url: "steam://uninstall/588650".into() }),
            art: ArtHints::default(),
            imported_playtime_secs: playtime,
            imported_last_played: Some(1_700_000_000),
            update_state: Default::default(),
            account_id: None,
        }
    }

    #[test]
    fn logo_and_its_position_keep_the_users_choice_over_the_launchers() {
        use gleam_core::LogoPosition;
        let db = Db::in_memory();
        let mut d = detected("Dead Cells", None);
        let (g, _) = db.upsert_detected(&d, 1).unwrap();
        assert_eq!((g.logo_art.as_deref(), g.has_custom_logo), (None, false));
        assert_eq!((g.logo_layout, g.has_custom_logo_layout), (LogoLayout::default(), false));
        assert!(db.logo_lookup_due(&g.id).unwrap());

        // The launcher's position arrives with a later scan.
        let steam = LogoLayout { position: LogoPosition::CenterCenter, width_pct: 40, height_pct: 60 };
        d.art.logo_layout = Some(steam);
        assert_eq!(db.upsert_detected(&d, 2).unwrap().0.logo_layout, steam);
        // A scan that has no position does not erase it.
        d.art.logo_layout = None;
        assert_eq!(db.upsert_detected(&d, 3).unwrap().0.logo_layout, steam);

        db.set_auto_logo(&g.id, "logo.png").unwrap();
        assert!(!db.logo_lookup_due(&g.id).unwrap());
        db.set_custom_logo(&g.id, Some("mine.png")).unwrap();
        let mine = LogoLayout { position: LogoPosition::UpperCenter, width_pct: 30, height_pct: 30 };
        db.set_custom_logo_layout(&g.id, Some(&mine)).unwrap();
        let g2 = db.get(&g.id).unwrap().unwrap();
        assert_eq!((g2.logo_art.as_deref(), g2.has_custom_logo), (Some("mine.png"), true));
        assert_eq!((g2.logo_layout, g2.has_custom_logo_layout), (mine, true));

        // Looking for artwork again forgets the found logo only.
        db.mark_logo_checked(&g.id).unwrap();
        db.clear_found_art(&g.id).unwrap();
        assert_eq!(db.get(&g.id).unwrap().unwrap().logo_art.as_deref(), Some("mine.png"));
        db.set_custom_logo(&g.id, None).unwrap();
        db.set_custom_logo_layout(&g.id, None).unwrap();
        let g3 = db.get(&g.id).unwrap().unwrap();
        assert_eq!((g3.logo_art, g3.logo_layout, g3.has_custom_logo_layout), (None, steam, false));
        assert!(db.logo_lookup_due(&g.id).unwrap());
        db.mark_logo_checked(&g.id).unwrap();
        assert!(!db.logo_lookup_due(&g.id).unwrap());
    }

    #[test]
    fn insert_then_reimport_keeps_identity_and_user_changes() {
        let db = Db::in_memory();
        let (first, inserted) = db.upsert_detected(&detected("Dead Cells", Some(100)), 10).unwrap();
        assert!(inserted);
        assert_eq!(first.playtime_secs, 100);
        assert_eq!(first.last_played, Some(1_700_000_000));

        db.rename(&first.id, "My Dead Cells").unwrap();
        db.add_playtime(&first.id, 50, 1_800_000_000).unwrap();

        // Re-import with a lower playtime and an older last-played: nothing regresses.
        let (again, inserted) = db.upsert_detected(&detected("Dead Cells", Some(120)), 20).unwrap();
        assert!(!inserted);
        assert_eq!(again.id, first.id);
        assert_eq!(again.name, "My Dead Cells");
        assert_eq!(again.playtime_secs, 150);
        assert_eq!(again.last_played, Some(1_800_000_000));
        assert_eq!(again.added_at, 10);
        assert_eq!(db.all_games().unwrap().len(), 1);
    }

    #[test]
    fn a_library_from_the_first_release_is_migrated_in_place() {
        // The exact table 0.1.0 created, with one game in it.
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"CREATE TABLE games (
                id TEXT PRIMARY KEY, name TEXT NOT NULL, name_locked INTEGER NOT NULL DEFAULT 0,
                source TEXT NOT NULL, source_id TEXT NOT NULL, install_dir TEXT, exe_path TEXT,
                exe_locked INTEGER NOT NULL DEFAULT 0, launch TEXT NOT NULL, uninstall TEXT,
                hero_art TEXT, cover_art TEXT, icon TEXT, custom_art TEXT,
                playtime_secs INTEGER NOT NULL DEFAULT 0, last_played INTEGER, added_at INTEGER NOT NULL,
                UNIQUE (source, source_id));
             INSERT INTO games (id, name, source, source_id, launch, playtime_secs, added_at)
             VALUES ('g1', 'Old Game', 'steam', '10', '{"kind":"url","url":"steam://rungameid/10"}', 777, 5);"#,
        )
        .unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        migrate(&conn).unwrap();
        // Running it again is harmless.
        migrate(&conn).unwrap();
        let db = Db { conn: Mutex::new(conn) };
        let game = db.get("g1").unwrap().unwrap();
        assert_eq!(game.playtime_secs, 777);
        assert_eq!(game.update_state, UpdateState::Unknown);
        assert_eq!(game.account_id, None);
    }

    #[test]
    fn account_follows_the_launcher_until_the_user_chooses() {
        let db = Db::in_memory();
        let mut d = detected("Dead Cells", None);
        d.account_id = Some("A".into());
        d.update_state = UpdateState::Available;
        let (g, _) = db.upsert_detected(&d, 1).unwrap();
        assert_eq!(g.account_id.as_deref(), Some("A"));
        assert_eq!(g.update_state, UpdateState::Available);

        // The launcher's record changes: Gleam follows.
        d.account_id = Some("B".into());
        d.update_state = UpdateState::Current;
        let (g, _) = db.upsert_detected(&d, 2).unwrap();
        assert_eq!(g.account_id.as_deref(), Some("B"));
        assert_eq!(g.update_state, UpdateState::Current);

        // The user picks an account: it sticks across refreshes.
        db.set_account(&g.id, Some("C")).unwrap();
        let (g, _) = db.upsert_detected(&d, 3).unwrap();
        assert_eq!(g.account_id.as_deref(), Some("C"));

        // Back to automatic: the next refresh fills it in again.
        db.set_account(&g.id, None).unwrap();
        assert_eq!(db.get(&g.id).unwrap().unwrap().account_id, None);
        let (g, _) = db.upsert_detected(&d, 4).unwrap();
        assert_eq!(g.account_id.as_deref(), Some("B"));
        assert_eq!(db.sources_in_use().unwrap(), vec![Source::Steam]);
    }

    #[test]
    fn imported_playtime_only_ever_raises() {
        let db = Db::in_memory();
        let (g, _) = db.upsert_detected(&detected("Dead Cells", Some(1000)), 1).unwrap();
        // More than recorded: raised, and the gain is reported.
        let (id, name, gained) = db.raise_playtime(Source::Steam, "588650", 4000).unwrap().unwrap();
        assert_eq!((id.as_str(), name.as_str(), gained), (g.id.as_str(), "Dead Cells", 3000));
        assert_eq!(db.get(&g.id).unwrap().unwrap().playtime_secs, 4000);
        // Less than recorded: left alone.
        let (_, _, gained) = db.raise_playtime(Source::Steam, "588650", 10).unwrap().unwrap();
        assert_eq!(gained, 0);
        assert_eq!(db.get(&g.id).unwrap().unwrap().playtime_secs, 4000);
        // Not in the library.
        assert!(db.raise_playtime(Source::Epic, "Nope", 5).unwrap().is_none());
    }

    #[test]
    fn custom_art_overrides_and_resets() {
        let db = Db::in_memory();
        let (g, _) = db.upsert_detected(&detected("Dead Cells", None), 1).unwrap();
        db.set_auto_art(&g.id, Some("auto.jpg"), None, Some("icon.png")).unwrap();
        db.set_custom_art(&g.id, Some("custom.png")).unwrap();
        let g2 = db.get(&g.id).unwrap().unwrap();
        assert_eq!(g2.hero_art.as_deref(), Some("custom.png"));
        assert!(g2.has_custom_art);
        assert_eq!(g2.icon.as_deref(), Some("icon.png"));

        db.set_custom_art(&g.id, None).unwrap();
        let g3 = db.get(&g.id).unwrap().unwrap();
        assert_eq!(g3.hero_art.as_deref(), Some("auto.jpg"));
        assert!(!g3.has_custom_art);

        // The cover has its own override, independent of the splash.
        db.set_auto_art(&g.id, None, Some("cover.jpg"), None).unwrap();
        db.set_custom_cover(&g.id, Some("mine.png")).unwrap();
        let g4 = db.get(&g.id).unwrap().unwrap();
        assert_eq!(g4.cover_art.as_deref(), Some("mine.png"));
        assert!(g4.has_custom_cover && !g4.has_custom_art);
        assert_eq!(g4.hero_art.as_deref(), Some("auto.jpg"));
        db.set_custom_cover(&g.id, None).unwrap();
        let g5 = db.get(&g.id).unwrap().unwrap();
        assert_eq!(g5.cover_art.as_deref(), Some("cover.jpg"));
        assert!(!g5.has_custom_cover);

        // Looking again forgets what was found, never what the user chose.
        db.set_custom_cover(&g.id, Some("mine.png")).unwrap();
        db.clear_found_art(&g.id).unwrap();
        let g6 = db.get(&g.id).unwrap().unwrap();
        assert_eq!(g6.hero_art, None);
        assert_eq!(g6.cover_art.as_deref(), Some("mine.png"));
        assert_eq!(g6.icon.as_deref(), Some("icon.png"));
    }

    #[test]
    fn changing_executable_follows_exe_launches_only() {
        let db = Db::in_memory();
        let (steam, _) = db.upsert_detected(&detected("Dead Cells", None), 1).unwrap();
        db.set_executable(&steam.id, Path::new(r"D:\x\other.exe")).unwrap();
        let steam = db.get(&steam.id).unwrap().unwrap();
        assert!(matches!(steam.launch, LaunchSpec::Url { .. }));
        assert_eq!(steam.exe_path.as_deref(), Some(r"D:\x\other.exe"));

        let mut solo = detected("Solo", None);
        solo.source = Source::Standalone;
        solo.source_id = r"e:\games\solo\solo.exe".into();
        solo.launch = LaunchSpec::Exe {
            path: PathBuf::from(r"E:\Games\Solo\solo.exe"),
            args: vec!["-windowed".into()],
            cwd: None,
        };
        let (solo, _) = db.upsert_detected(&solo, 1).unwrap();
        db.set_executable(&solo.id, Path::new(r"E:\Games\Solo\bin\solo64.exe")).unwrap();
        match db.get(&solo.id).unwrap().unwrap().launch {
            LaunchSpec::Exe { path, args, cwd } => {
                assert_eq!(path, PathBuf::from(r"E:\Games\Solo\bin\solo64.exe"));
                assert_eq!(args, vec!["-windowed".to_string()]);
                assert_eq!(cwd, Some(PathBuf::from(r"E:\Games\Solo\bin")));
            }
            other => panic!("unexpected launch spec {other:?}"),
        }
    }
}
