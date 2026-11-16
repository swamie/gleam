//! Ubisoft Connect: `HKLM\SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs\<id>`
//! → `InstallDir`, names and uninstallers from the `Uplay Install <id>`
//! Uninstall entries. Verified against a real install (one game).

use crate::registry::{self, Hive, UninstallEntry, View};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{clean_name, normalize_path, parse_uninstall_string};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::path::{Path, PathBuf};

const LAUNCHER_KEY: &str = r"SOFTWARE\Ubisoft\Launcher";

/// The Ubisoft Connect install folder (holds `upc.exe`, `UbisoftConnect.exe`).
pub fn client_dir() -> Option<PathBuf> {
    [View::Wow64_32, View::Wow64_64]
        .into_iter()
        .filter_map(|v| registry::read_string(Hive::LocalMachine, LAUNCHER_KEY, "InstallDir", v))
        .map(|p| normalize_path(&p))
        .find(|p| p.is_dir())
}

/// The client executable users start.
pub fn client_exe(dir: &Path) -> Option<PathBuf> {
    ["UbisoftConnect.exe", "upc.exe"].iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// `(game id, InstallDir)` pairs from the registry.
pub fn installs() -> Vec<(String, String)> {
    let path = format!(r"{LAUNCHER_KEY}\Installs");
    let mut out: Vec<(String, String)> = Vec::new();
    for view in [View::Wow64_32, View::Wow64_64] {
        for (id, vals) in registry::subkeys_with_values(Hive::LocalMachine, &path, view) {
            if let Some(dir) = registry::val(&vals, "InstallDir") {
                if !out.iter().any(|(i, _)| i == &id) {
                    out.push((id, dir.to_string()));
                }
            }
        }
    }
    out
}

/// Builds the game list. `installs` are `(id, InstallDir)` pairs.
pub fn games_from(installs: &[(String, String)], entries: &[UninstallEntry]) -> Vec<DetectedGame> {
    let mut games = Vec::new();
    for (id, dir) in installs {
        let id = id.trim();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let install_dir = normalize_path(dir);
        if !install_dir.is_dir() {
            continue;
        }
        let entry = entries.iter().find(|e| e.key_name.eq_ignore_ascii_case(&format!("Uplay Install {id}")));
        let name = entry
            .and_then(|e| e.display_name.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .or_else(|| install_dir.file_name().map(|n| clean_name(&n.to_string_lossy())))
            .unwrap_or_else(|| format!("Ubisoft game {id}"));
        let exe_path = pick_main_exe_hinted(&install_dir, &[&name]);
        let icon = entry
            .and_then(|e| e.display_icon.as_deref())
            .map(normalize_path)
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ico")));
        games.push(DetectedGame {
            source: Source::Ubisoft,
            source_id: id.to_string(),
            name,
            install_dir,
            exe_path,
            launch: LaunchSpec::Url { url: format!("uplay://launch/{id}/0") },
            // Exactly what the launcher registered (`upc.exe uplay://uninstall/<id>`).
            uninstall: entry.and_then(|e| e.uninstall_string.as_deref()).and_then(parse_uninstall_string),
            art: ArtHints { icon, ..Default::default() },
            imported_playtime_secs: None,
            imported_last_played: None,
            // Ubisoft keeps no local "update pending" record that Gleam can read.
            update_state: Default::default(),
            account_id: None,
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn builds_games_from_registry_data() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Tom Clancy's Some Game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("SomeGame.exe"), vec![0u8; 100]).unwrap();
        fs::write(game.join("SomeGameLauncher.exe"), vec![0u8; 10]).unwrap();
        let icon = t.path().join("abc.ico");
        fs::write(&icon, b"x").unwrap();
        let installs = vec![
            ("4932".to_string(), format!("{}/", game.to_string_lossy().replace('\\', "/"))),
            ("77".to_string(), t.path().join("gone").to_string_lossy().into_owned()),
            ("notanid".to_string(), game.to_string_lossy().into_owned()),
        ];
        let entries = vec![UninstallEntry {
            key_name: "Uplay Install 4932".into(),
            display_name: Some("Tom Clancy's Some Game".into()),
            uninstall_string: Some(r#""C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\upc.exe" uplay://uninstall/4932"#.into()),
            display_icon: Some(icon.to_string_lossy().into_owned()),
            ..Default::default()
        }];
        let games = games_from(&installs, &entries);
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.source_id, "4932");
        assert_eq!(g.name, "Tom Clancy's Some Game");
        assert_eq!(g.launch, LaunchSpec::Url { url: "uplay://launch/4932/0".into() });
        assert_eq!(g.exe_path.as_deref(), Some(game.join("SomeGame.exe").as_path()));
        assert_eq!(g.art.icon.as_deref(), Some(icon.as_path()));
        match &g.uninstall {
            Some(LaunchSpec::Exe { path, args, .. }) => {
                assert!(path.ends_with("upc.exe"));
                assert_eq!(args, &vec!["uplay://uninstall/4932".to_string()]);
            }
            other => panic!("{other:?}"),
        }
        // No Uninstall entry: name from the folder, no uninstaller invented.
        let games = games_from(&installs[..1], &[]);
        assert_eq!(games[0].name, "Tom Clancy's Some Game");
        assert!(games[0].uninstall.is_none());
    }
}
