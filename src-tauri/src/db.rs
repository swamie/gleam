//! SQLite persistence for the library. One connection behind a mutex is
//! plenty: writes are small and rare (imports, playtime ticks).

use gleam_core::{DetectedGame, Game, LaunchSpec, Source};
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
    UNIQUE (source, source_id)
);
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
";

const COLS: &str = "id, name, source, source_id, install_dir, exe_path, launch, uninstall, \
                    hero_art, cover_art, icon, custom_art, playtime_secs, last_played, added_at";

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
        cover_art: row.get(9)?,
        icon: row.get(10)?,
        playtime_secs: row.get::<_, i64>(12)?.max(0) as u64,
        last_played: row.get(13)?,
        added_at: row.get(14)?,
        running: false,
    })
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
        Ok(Db { conn: Mutex::new(conn) })
    }

    #[cfg(test)]
    pub fn in_memory() -> Db {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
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
                                        END
                     WHERE id = ?1",
                    params![id, d.name, install_dir, exe_path, launch, uninstall, playtime, d.imported_last_played],
                )?;
                (id, false)
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO games
                        (id, name, source, source_id, install_dir, exe_path, launch, uninstall,
                         playtime_secs, last_played, added_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                        now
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
        }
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
