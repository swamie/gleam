//! Rockstar Games Launcher. Titles are found two ways:
//! `HKLM\SOFTWARE\WOW6432Node\Rockstar Games\<Title>` → `InstallFolder`, and
//! the Uninstall entries Rockstar registers per title (key names below, as
//! used by the community GOG Galaxy Rockstar integration). Launching goes
//! through `Launcher.exe -launchTitleInFolder "<folder>"`.
//!
//! Not verified on a real install: built from fixtures and public sources.

use crate::registry::{self, Hive, RegValues, UninstallEntry, View};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, parse_uninstall_string, path_key, squash};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::path::{Path, PathBuf};

/// `(title id, display name, Uninstall key name, main exe)`, from the
/// community GOG Galaxy Rockstar integration's games cache. Titles missing
/// here are still found through their `Rockstar Games\<Title>` key.
const TITLES: &[(&str, &str, &str, &str)] = &[
    ("gta5", "Grand Theft Auto V", "{5EFC6C07-6B87-43FC-9524-F9E967241741}", "GTA5.exe"),
    ("rdr2", "Red Dead Redemption 2", "Red Dead Redemption 2", "RDR2.exe"),
    ("gta4", "Grand Theft Auto IV", "Grand Theft Auto IV", "GTAIV.exe"),
    ("lanoire", "L.A. Noire: Complete Edition", "{915726DF-7891-444A-AA03-0DF1D64F561A}", "LANoire.exe"),
    ("mp3", "Max Payne 3", "{1AA94747-3BF6-4237-9E1A-7B3067738FE1}", "MaxPayne3.exe"),
    ("gtasa", "Grand Theft Auto: San Andreas", "{D417C96A-FCC7-4590-A1BB-FAF73F5BC98E}", "gta_sa.exe"),
    ("gta3", "Grand Theft Auto III", "{92B94569-6683-4617-8C54-EB27A1B51B30}", "gta3.exe"),
    ("gtavc", "Grand Theft Auto: Vice City", "{4B35F00C-E63D-40DC-9839-DF15A33EAC46}", "gta-vc.exe"),
    ("bully", "Bully: Scholarship Edition", "{A724605D-B399-4304-B8C7-33B3EF7D4677}", "Bully.exe"),
    ("gta3unreal", "Grand Theft Auto III - The Definitive Edition", "GTA III - Definitive Edition", r"Gameface\Binaries\Win64\LibertyCity.exe"),
    ("gtavcunreal", "Grand Theft Auto: Vice City - The Definitive Edition", "GTA Vice City - Definitive Edition", r"Gameface\Binaries\Win64\ViceCity.exe"),
    ("gtasaunreal", "Grand Theft Auto: San Andreas - The Definitive Edition", "GTA San Andreas - Definitive Edition", r"Gameface\Binaries\Win64\SanAndreas.exe"),
];

/// Registry sub-keys of `Rockstar Games` that are not games.
fn is_non_game_key(name: &str) -> bool {
    let n = squash(name);
    n == "launcher" || n.contains("socialclub") || n == "rockstargameslauncher"
}

/// `(sub-key name, InstallFolder)` under `Rockstar Games`. Only the plain
/// `InstallFolder` value counts: Steam / Epic copies use other values
/// (`InstallFolderSteam`, `InstallFolderEpic`) and belong to those sources.
pub fn titles_from_keys(keys: &[(String, RegValues)]) -> Vec<(String, String)> {
    keys.iter()
        .filter(|(k, _)| !is_non_game_key(k))
        .filter_map(|(k, v)| registry::val(v, "InstallFolder").map(|f| (k.clone(), f.to_string())))
        .collect()
}

pub fn registry_titles() -> Vec<(String, String)> {
    let mut keys = registry::subkeys_with_values(Hive::LocalMachine, r"SOFTWARE\Rockstar Games", View::Wow64_32);
    keys.extend(registry::subkeys_with_values(Hive::LocalMachine, r"SOFTWARE\Rockstar Games", View::Wow64_64));
    titles_from_keys(&keys)
}

/// `Launcher.exe`, from its registry key or its Uninstall entry.
pub fn client_exe(entries: &[UninstallEntry]) -> Option<PathBuf> {
    let from_key = registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\Rockstar Games\Launcher", "InstallFolder");
    let from_entry = entries.iter().find(|e| e.key_name.eq_ignore_ascii_case("Rockstar Games Launcher")).and_then(|e| e.install_location.clone());
    from_key.into_iter().chain(from_entry).map(|d| normalize_path(&d).join("Launcher.exe")).find(|p| p.is_file())
}

/// Steam / Epic installs of Rockstar titles are listed by those scanners.
fn owned_by_other_store(dir: &Path) -> bool {
    path_key(dir).contains(r"\steamapps\") || dir.join(".egstore").is_dir()
}

fn title_for(name: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    let n = squash(name);
    TITLES.iter().find(|t| squash(t.1) == n || squash(t.2) == n || squash(t.0) == n)
}

/// Builds the game list. `reg_titles` are `(registry key name, InstallFolder)`.
pub fn games_from(reg_titles: &[(String, String)], entries: &[UninstallEntry], client: Option<&Path>) -> Vec<DetectedGame> {
    let mut found: Vec<(Option<&'static str>, String, PathBuf)> = Vec::new();
    for (key, folder) in reg_titles {
        let t = title_for(key);
        found.push((t.map(|t| t.0), t.map(|t| t.1.to_string()).unwrap_or_else(|| key.clone()), normalize_path(folder)));
    }
    for t in TITLES {
        if let Some(loc) = entries.iter().find(|e| e.key_name.eq_ignore_ascii_case(t.2)).and_then(|e| e.install_location.as_deref()) {
            found.push((Some(t.0), t.1.to_string(), normalize_path(loc)));
        }
    }
    let mut games: Vec<DetectedGame> = Vec::new();
    for (title_id, name, dir) in found {
        if !dir.is_dir() || owned_by_other_store(&dir) || games.iter().any(|g| path_key(&g.install_dir) == path_key(&dir)) {
            continue;
        }
        let source_id = title_id.map(String::from).unwrap_or_else(|| squash(&name));
        if games.iter().any(|g| g.source_id == source_id) {
            continue;
        }
        let known_exe = title_id.and_then(|id| TITLES.iter().find(|t| t.0 == id)).map(|t| dir.join(t.3)).filter(|p| p.is_file());
        let exe_path = known_exe.or_else(|| pick_main_exe_hinted(&dir, &[&name]));
        let launch = match (client, &exe_path) {
            (Some(c), _) => LaunchSpec::Exe {
                path: c.to_path_buf(),
                args: vec!["-launchTitleInFolder".into(), dir.to_string_lossy().into_owned()],
                cwd: c.parent().map(Path::to_path_buf),
            },
            (None, Some(exe)) => LaunchSpec::Exe { path: exe.clone(), args: Vec::new(), cwd: exe.parent().map(Path::to_path_buf) },
            (None, None) => continue,
        };
        // The title's own Uninstall entry, else the launcher's documented switch.
        let uninstall = entries
            .iter()
            .filter(|e| {
                title_id.and_then(|id| TITLES.iter().find(|t| t.0 == id)).is_some_and(|t| e.key_name.eq_ignore_ascii_case(t.2))
                    || e.install_location.as_deref().is_some_and(|l| path_key(&normalize_path(l)) == path_key(&dir))
            })
            .find_map(|e| e.uninstall_string.as_deref().and_then(parse_uninstall_string))
            .or_else(|| match (client, title_id) {
                (Some(c), Some(id)) => Some(LaunchSpec::Exe {
                    path: c.to_path_buf(),
                    args: vec!["-enableFullMode".into(), format!("-uninstall={id}")],
                    cwd: c.parent().map(Path::to_path_buf),
                }),
                _ => None,
            });
        games.push(DetectedGame {
            source: Source::Rockstar,
            source_id,
            name,
            install_dir: dir,
            exe_path,
            launch,
            uninstall,
            art: ArtHints::default(),
            imported_playtime_secs: None,
            imported_last_played: None,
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

    fn vals(pairs: &[(&str, &str)]) -> RegValues {
        pairs.iter().map(|(k, v)| (k.to_ascii_lowercase(), v.to_string())).collect()
    }

    #[test]
    fn finds_titles_and_skips_launcher_and_other_stores() {
        let t = tempfile::tempdir().unwrap();
        let rdr2 = t.path().join("Red Dead Redemption 2");
        fs::create_dir_all(&rdr2).unwrap();
        fs::write(rdr2.join("RDR2.exe"), b"x").unwrap();
        let gta = t.path().join("GTAV");
        fs::create_dir_all(&gta).unwrap();
        fs::write(gta.join("GTA5.exe"), b"x").unwrap();
        fs::write(gta.join("PlayGTAV.exe"), b"x").unwrap();
        let steam_copy = t.path().join("SteamLibrary").join("steamapps").join("common").join("Max Payne 3");
        fs::create_dir_all(&steam_copy).unwrap();
        let launcher_dir = t.path().join("Launcher");
        fs::create_dir_all(&launcher_dir).unwrap();
        let client = launcher_dir.join("Launcher.exe");
        fs::write(&client, b"x").unwrap();

        let keys = vec![
            ("Launcher".to_string(), vals(&[("InstallFolder", launcher_dir.to_str().unwrap())])),
            ("Rockstar Games Social Club".to_string(), vals(&[("InstallFolder", r"C:\SC")])),
            ("Red Dead Redemption 2".to_string(), vals(&[("InstallFolder", rdr2.to_str().unwrap())])),
            ("Max Payne 3".to_string(), vals(&[("InstallFolder", steam_copy.to_str().unwrap())])),
            ("L.A. Noire".to_string(), vals(&[("InstallFolderSteam", r"D:\x")])),
        ];
        let reg = titles_from_keys(&keys);
        assert_eq!(reg.len(), 2);
        let entries = vec![
            UninstallEntry {
                key_name: "{5EFC6C07-6B87-43FC-9524-F9E967241741}".into(),
                display_name: Some("Grand Theft Auto V".into()),
                install_location: Some(gta.to_string_lossy().into_owned()),
                uninstall_string: Some(r#""C:\Program Files\Rockstar Games\Launcher\uninstall.exe" -uninstall=gta5"#.into()),
                ..Default::default()
            },
            UninstallEntry {
                key_name: "Rockstar Games Launcher".into(),
                install_location: Some(launcher_dir.to_string_lossy().into_owned()),
                ..Default::default()
            },
        ];
        let games = games_from(&reg, &entries, Some(&client));
        let ids: Vec<&str> = games.iter().map(|g| g.source_id.as_str()).collect();
        assert_eq!(ids, vec!["gta5", "rdr2"]);
        let gta5 = &games[0];
        assert_eq!(gta5.exe_path.as_deref(), Some(gta.join("GTA5.exe").as_path()));
        assert_eq!(
            gta5.launch,
            LaunchSpec::Exe { path: client.clone(), args: vec!["-launchTitleInFolder".into(), gta.to_string_lossy().into_owned()], cwd: Some(launcher_dir.clone()) }
        );
        assert!(matches!(&gta5.uninstall, Some(LaunchSpec::Exe { path, args, .. }) if path.ends_with("uninstall.exe") && args == &vec!["-uninstall=gta5".to_string()]));
        let rdr = &games[1];
        assert_eq!(rdr.name, "Red Dead Redemption 2");
        assert_eq!(rdr.uninstall, Some(LaunchSpec::Exe { path: client.clone(), args: vec!["-enableFullMode".into(), "-uninstall=rdr2".into()], cwd: Some(launcher_dir) }));
        // Without the launcher the game's exe is run directly.
        let games = games_from(&reg, &[], None);
        assert!(matches!(&games[0].launch, LaunchSpec::Exe { path, .. } if path.ends_with("RDR2.exe")));
    }
}
