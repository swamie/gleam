//! Battle.net: games register an Uninstall entry that runs
//! `Blizzard Uninstaller.exe ... --uid=<product>`.

use crate::registry::{self, Hive, UninstallEntry};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, parse_uninstall_string, path_key, split_args, split_command};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source, UpdateState};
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

/// One protobuf field: `(field, wire type, varint value or 0, payload
/// bytes or empty, rest of the buffer)`.
type PbField<'a> = (u64, u8, u64, &'a [u8], &'a [u8]);

/// Reads one protobuf field header + value.
fn pb_next(b: &[u8]) -> Option<PbField<'_>> {
    fn varint(b: &[u8]) -> Option<(u64, &[u8])> {
        let mut v = 0u64;
        for (i, &byte) in b.iter().enumerate().take(10) {
            v |= ((byte & 0x7f) as u64) << (7 * i);
            if byte & 0x80 == 0 {
                return Some((v, &b[i + 1..]));
            }
        }
        None
    }
    let (key, rest) = varint(b)?;
    let (field, wire) = (key >> 3, (key & 7) as u8);
    match wire {
        0 => varint(rest).map(|(v, r)| (field, wire, v, &[][..], r)),
        1 => (rest.len() >= 8).then(|| (field, wire, 0, &rest[..8], &rest[8..])),
        2 => {
            let (len, r) = varint(rest)?;
            let len = usize::try_from(len).ok()?;
            (r.len() >= len).then(|| (field, wire, 0, &r[..len], &r[len..]))
        }
        5 => (rest.len() >= 4).then(|| (field, wire, 0, &rest[..4], &rest[4..])),
        _ => None,
    }
}

/// First length-delimited field `field` of a protobuf message.
fn pb_message(mut b: &[u8], field: u64) -> Option<&[u8]> {
    while !b.is_empty() {
        let (f, wire, _, bytes, rest) = pb_next(b)?;
        if f == field && wire == 2 {
            return Some(bytes);
        }
        b = rest;
    }
    None
}

/// Varint field `field` of a protobuf message (0 when absent, as proto3 does).
fn pb_varint(mut b: &[u8], field: u64) -> Option<u64> {
    let mut out = 0;
    while !b.is_empty() {
        let (f, wire, v, _, rest) = pb_next(b)?;
        if f == field && wire == 0 {
            out = v;
        }
        b = rest;
    }
    Some(out)
}

/// Update state from a game folder's `.product.db` (one `ProductInstall`
/// protobuf: `cached_product_state(4).base_product_state(1)` holds
/// `installed(1)`, `playable(2)`, `update_complete(3)`). The Agent clears
/// `playable` / `update_complete` when it has an update it has not applied.
/// - installed, playable, update complete → `Current`
/// - installed, not playable, update not complete → `Available`
/// - anything else → `Unknown`
pub fn parse_product_db(bytes: &[u8]) -> UpdateState {
    let base = pb_message(bytes, 4).and_then(|cached| pb_message(cached, 1));
    let Some(base) = base else { return UpdateState::Unknown };
    let get = |f| pb_varint(base, f);
    match (get(1), get(2), get(3)) {
        (Some(1), Some(1), Some(1)) => UpdateState::Current,
        (Some(1), Some(0), Some(0)) => UpdateState::Available,
        _ => UpdateState::Unknown,
    }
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
        let update_state = std::fs::read(install_dir.join(".product.db")).map(|b| parse_product_db(&b)).unwrap_or_default();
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
            update_state,
            account_id: None,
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

    fn ld(field: u8, body: &[u8]) -> Vec<u8> {
        let mut v = vec![(field << 3) | 2, body.len() as u8];
        v.extend_from_slice(body);
        v
    }

    fn product_db(installed: u8, playable: u8, complete: u8) -> Vec<u8> {
        // base_product_state: installed, playable, update_complete, a string field.
        let mut base = vec![0x08, installed, 0x10, playable, 0x18, complete, 0x20, 0x00];
        base.extend(ld(7, b"1.35.0.27007542"));
        let mut cached = ld(1, &base);
        // update_progress with a fixed64 double, to exercise skipping.
        cached.extend(ld(4, &[0x11, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f]));
        let mut db = ld(1, b"zeus");
        db.extend(ld(2, b"zeus"));
        db.extend(ld(3, &ld(1, b"E:/Games/X")));
        db.extend(ld(4, &cached));
        db
    }

    #[test]
    fn reads_product_db_update_state() {
        assert_eq!(parse_product_db(&product_db(1, 1, 1)), UpdateState::Current);
        assert_eq!(parse_product_db(&product_db(1, 0, 0)), UpdateState::Available);
        assert_eq!(parse_product_db(&product_db(1, 1, 0)), UpdateState::Unknown);
        assert_eq!(parse_product_db(&product_db(0, 0, 0)), UpdateState::Unknown);
        assert_eq!(parse_product_db(b"\xff\xff"), UpdateState::Unknown);
        assert_eq!(parse_product_db(&[]), UpdateState::Unknown);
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
        fs::write(ow.join(".product.db"), product_db(1, 1, 1)).unwrap();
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
        assert_eq!(o.update_state, UpdateState::Current);
        assert_eq!(m.update_state, UpdateState::Unknown, "no .product.db");
        match &o.uninstall {
            Some(LaunchSpec::Exe { path, args, .. }) => {
                assert!(path.ends_with("Blizzard Uninstaller.exe"));
                assert!(args.contains(&"--uid=prometheus".to_string()));
            }
            other => panic!("{other:?}"),
        }
    }
}
