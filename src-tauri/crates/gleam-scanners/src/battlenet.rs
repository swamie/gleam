//! Battle.net: games register an Uninstall entry that runs
//! `Blizzard Uninstaller.exe ... --uid=<product>`.

use crate::registry::{self, Hive, UninstallEntry};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, parse_uninstall_string, path_key, split_args, split_command};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Product uid -> `Battle.net.exe --exec="launch <CODE>"` code.
///
/// Verified on a real install: `prometheus` (Overwatch) and `zeus` (Black
/// Ops Cold War) are the uids Battle.net registers. The codes come from the
/// community-maintained tables used by other launchers (e.g. Playnite).
const LAUNCH_CODES: &[(&str, &str)] = &[
    ("wow", "WoW"),
    ("diablo3", "D3"),
    ("hs_beta", "WTCG"),
    ("heroes", "Hero"),
    ("prometheus", "Pro"),
    ("s1", "S1"),
    ("s2", "S2"),
    ("w3", "W3"),
    ("fenris", "Fen"),
    ("osi", "OSI"),
    ("viper", "VIPR"),
    ("odin", "ODIN"),
    ("zeus", "ZEUS"),
    ("fore", "FORE"),
    ("auks", "AUKS"),
    ("lazr", "LAZR"),
    ("wlby", "WLBY"),
    ("rtro", "RTRO"),
    ("anbs", "ANBS"),
    ("gryphon", "GRY"),
];

pub fn launch_code(uid: &str) -> Option<&'static str> {
    LAUNCH_CODES.iter().find(|(u, _)| u.eq_ignore_ascii_case(uid)).map(|(_, c)| *c)
}

/// The `--uid=` of a Blizzard Uninstaller command line, if it is one.
pub fn blizzard_uid(uninstall_string: &str) -> Option<String> {
    let (prog, rest) = split_command(uninstall_string)?;
    let prog_name = prog.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
    if prog_name != "blizzard uninstaller.exe" {
        return None;
    }
    split_args(&rest)
        .into_iter()
        .find_map(|a| a.strip_prefix("--uid=").map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
}

/// `Battle.net.exe` from the registry.
pub fn client_exe(entries: &[UninstallEntry]) -> Option<PathBuf> {
    let from_caps =
        registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\Blizzard Entertainment\Battle.net\Capabilities", "ApplicationIcon");
    let from_entry = entries
        .iter()
        .find(|e| e.uninstall_string.as_deref().and_then(blizzard_uid).is_some_and(|u| u.eq_ignore_ascii_case("battle.net")))
        .and_then(|e| {
            e.display_icon
                .clone()
                .or_else(|| e.install_location.as_ref().map(|l| format!("{}\\Battle.net.exe", l.trim_end_matches('\\'))))
        });
    from_caps.into_iter().chain(from_entry).filter_map(|s| icon_path(&s)).find(|p| p.is_file())
}

/// `"C:\x\Battle.net.exe",0` -> `C:\x\Battle.net.exe`.
pub fn icon_path(s: &str) -> Option<PathBuf> {
    let s = s.trim();
    let s = match s.strip_prefix('"') {
        Some(rest) => &rest[..rest.find('"')?],
        None => s.rsplit_once(',').filter(|(_, idx)| idx.trim().parse::<i32>().is_ok()).map(|(p, _)| p).unwrap_or(s),
    };
    (!s.trim().is_empty()).then(|| normalize_path(s))
}

/// `uid -> LastPlayed` from `%APPDATA%\Battle.net\Battle.net.config`.
pub fn parse_last_played(config_json: &str) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(config_json) else { return out };
    let Some(games) = v.get("Games").and_then(|g| g.as_object()) else { return out };
    for (uid, g) in games {
        let lp = g.get("LastPlayed").and_then(|x| x.as_str().and_then(|s| s.parse::<i64>().ok()).or_else(|| x.as_i64()));
        if let Some(t) = lp.filter(|&t| t > 0) {
            out.insert(uid.to_ascii_lowercase(), t);
        }
    }
    out
}

fn load_last_played() -> HashMap<String, i64> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return HashMap::new() };
    std::fs::read_to_string(PathBuf::from(appdata).join("Battle.net").join("Battle.net.config"))
        .map(|t| parse_last_played(&t))
        .unwrap_or_default()
}

/// Builds the game list from Uninstall entries. `client` is `Battle.net.exe`.
pub fn games_from_entries(entries: &[UninstallEntry], client: Option<&Path>, last_played: &HashMap<String, i64>) -> Vec<DetectedGame> {
    let mut games = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for e in entries {
        let Some(us) = e.uninstall_string.as_deref() else { continue };
        let Some(uid) = blizzard_uid(us) else { continue };
        if uid.eq_ignore_ascii_case("battle.net") || !seen.insert(uid.to_ascii_lowercase()) {
            continue;
        }
        let Some(loc) = e.install_location.as_deref() else { continue };
        let install_dir = normalize_path(loc);
        if !install_dir.is_dir() {
            continue;
        }
        let icon_exe = e
            .display_icon
            .as_deref()
            .and_then(icon_path)
            .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
            .filter(|p| path_key(p).starts_with(&path_key(&install_dir)));
        let exe_path = icon_exe.or_else(|| pick_main_exe_hinted(&install_dir, &[e.display_name.as_deref().unwrap_or("")]));
        let launch = match (client, launch_code(&uid)) {
            (Some(c), Some(code)) => {
                LaunchSpec::Exe { path: c.to_path_buf(), args: vec![format!("--exec=launch {code}")], cwd: c.parent().map(Path::to_path_buf) }
            }
            _ => match &exe_path {
                Some(exe) => LaunchSpec::Exe { path: exe.clone(), args: Vec::new(), cwd: exe.parent().map(Path::to_path_buf) },
                None => continue,
            },
        };
        games.push(DetectedGame {
            source: Source::BattleNet,
            source_id: uid.clone(),
            name: e.display_name.clone().unwrap_or_else(|| uid.clone()),
            install_dir,
            exe_path,
            launch,
            uninstall: parse_uninstall_string(us),
            art: ArtHints::default(),
            imported_playtime_secs: None,
            imported_last_played: last_played.get(&uid.to_ascii_lowercase()).copied(),
        });
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

pub fn scan(entries: &[UninstallEntry], client: Option<&Path>) -> Vec<DetectedGame> {
    games_from_entries(entries, client, &load_last_played())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn extracts_uid() {
        let s = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=prometheus --displayname="Overwatch""#;
        assert_eq!(blizzard_uid(s).as_deref(), Some("prometheus"));
        assert_eq!(blizzard_uid(r#""C:\x\unins000.exe""#), None);
        assert_eq!(launch_code("prometheus"), Some("Pro"));
        assert_eq!(launch_code("unknown_thing"), None);
    }

    #[test]
    fn icon_paths() {
        assert_eq!(icon_path(r#""C:\B\Battle.net.exe",0"#), Some(normalize_path(r"C:\B\Battle.net.exe")));
        assert_eq!(icon_path(r"C:\B\x.exe,0"), Some(normalize_path(r"C:\B\x.exe")));
        assert_eq!(icon_path(r"C:\B\x.exe"), Some(normalize_path(r"C:\B\x.exe")));
    }

    #[test]
    fn builds_games() {
        let t = tempfile::tempdir().unwrap();
        let ow = t.path().join("Overwatch");
        fs::create_dir_all(ow.join("_retail_")).unwrap();
        fs::write(ow.join("_retail_").join("Overwatch.exe"), b"x").unwrap();
        let other = t.path().join("Mystery");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("Mystery.exe"), b"x").unwrap();
        let client = t.path().join("Battle.net.exe");
        let entries = vec![
            UninstallEntry {
                key_name: "Battle.net".into(),
                display_name: Some("Battle.net".into()),
                uninstall_string: Some(r#""C:\PD\Blizzard Uninstaller.exe" --uid=battle.net"#.into()),
                ..Default::default()
            },
            UninstallEntry {
                key_name: "Overwatch".into(),
                display_name: Some("Overwatch".into()),
                install_location: Some(ow.to_string_lossy().into_owned()),
                uninstall_string: Some(
                    r#""C:\PD\Blizzard Uninstaller.exe" --lang=enUS --uid=prometheus --displayname="Overwatch""#.into(),
                ),
                display_icon: Some(ow.join("_retail_").join("Overwatch.exe").to_string_lossy().into_owned()),
            },
            UninstallEntry {
                key_name: "Mystery".into(),
                display_name: Some("Mystery Game".into()),
                install_location: Some(other.to_string_lossy().into_owned()),
                uninstall_string: Some(r#""C:\PD\Blizzard Uninstaller.exe" --uid=mystery"#.into()),
                ..Default::default()
            },
            UninstallEntry {
                key_name: "Gone".into(),
                install_location: Some(t.path().join("nope").to_string_lossy().into_owned()),
                uninstall_string: Some(r#""C:\PD\Blizzard Uninstaller.exe" --uid=s2"#.into()),
                ..Default::default()
            },
        ];
        let lp = parse_last_played(r#"{"Games":{"prometheus":{"LastPlayed":"1794758736"},"battle_net":{}}}"#);
        let games = games_from_entries(&entries, Some(&client), &lp);
        assert_eq!(games.len(), 2);
        let m = &games[0];
        assert_eq!(m.source_id, "mystery");
        assert!(matches!(&m.launch, LaunchSpec::Exe { path, args, .. } if path.ends_with("Mystery.exe") && args.is_empty()));
        let o = &games[1];
        assert_eq!(o.source_id, "prometheus");
        assert_eq!(o.launch, LaunchSpec::Exe { path: client.clone(), args: vec!["--exec=launch Pro".into()], cwd: Some(t.path().to_path_buf()) });
        assert_eq!(o.exe_path.as_deref(), Some(ow.join("_retail_").join("Overwatch.exe").as_path()));
        assert_eq!(o.imported_last_played, Some(1794758736));
        match &o.uninstall {
            Some(LaunchSpec::Exe { path, args, .. }) => {
                assert!(path.ends_with("Blizzard Uninstaller.exe"));
                assert!(args.contains(&"--uid=prometheus".to_string()));
            }
            other => panic!("{other:?}"),
        }
    }
}
