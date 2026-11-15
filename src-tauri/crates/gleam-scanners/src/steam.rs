//! Steam: registry → install folder → `libraryfolders.vdf` → app manifests.

use crate::registry::{self, Hive};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, path_key, real_path};
use crate::vdf::{self, Vdf};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Steam tools / runtimes / redistributables that are not games.
const NON_GAME_APPS: &[u32] = &[
    228980,  // Steamworks Common Redistributables
    1070560, // Steam Linux Runtime 1.0 (scout)
    1391110, // Steam Linux Runtime 2.0 (soldier)
    1628350, // Steam Linux Runtime 3.0 (sniper)
    4183110, // Steam Linux Runtime 4.0
    1493710, // Proton Experimental
    1826330, // Proton EasyAntiCheat Runtime
    1161040, // Proton BattlEye Runtime
    2180100, // Proton Hotfix
    1420170, // Proton 5.13
    1580130, // Proton 6.3
    1887720, // Proton 7.0
    2348590, // Proton 8.0
    2805730, // Proton 9.0
    3658110, // Proton 10.0
    961940,  // Proton 3.16
    1054830, // Proton 4.2
    1113280, // Proton 4.11
    1245040, // Proton 5.0
    858280,  // Proton 3.7
    930400,  // Proton 3.7 Beta
    996510,  // Proton 3.16 Beta
];

fn is_non_game(appid: u32, name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    NON_GAME_APPS.contains(&appid)
        || n.starts_with("proton ")
        || n == "proton experimental"
        || n.starts_with("steam linux runtime")
        || n.starts_with("steamworks common redistributables")
}

/// Steam install folder from the registry.
pub fn locate() -> Option<PathBuf> {
    let candidates = [
        registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\Valve\Steam", "InstallPath"),
        registry::read_string_any(Hive::CurrentUser, r"Software\Valve\Steam", "SteamPath"),
    ];
    candidates.into_iter().flatten().map(|p| real_path(&normalize_path(&p))).find(|p| p.join("steam.exe").is_file() || p.join("steamapps").is_dir())
}

/// Library folders listed in `<steam>/steamapps/libraryfolders.vdf`, plus the
/// Steam folder itself. Handles the new (`"0" { "path" ... }`) and old
/// (`"1" "D:\\SteamLibrary"`) formats. Only folders that exist are returned.
pub fn library_folders(steam_root: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam_root.to_path_buf()];
    let text = std::fs::read_to_string(steam_root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    out.extend(parse_library_folders(&text));
    let mut seen = std::collections::HashSet::new();
    out.into_iter().filter(|p| p.join("steamapps").is_dir()).filter(|p| seen.insert(path_key(p))).collect()
}

pub fn parse_library_folders(text: &str) -> Vec<PathBuf> {
    let Ok(doc) = vdf::parse(text) else { return Vec::new() };
    let Some(lf) = doc.get("libraryfolders").or_else(|| doc.get("LibraryFolders")) else { return Vec::new() };
    lf.entries()
        .iter()
        .filter(|(k, _)| k.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|(_, v)| match v {
            Vdf::Str(s) => Some(s.as_str()),
            Vdf::Obj(_) => v.str_of("path"),
        })
        .filter(|s| !s.trim().is_empty())
        .map(normalize_path)
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppManifest {
    pub appid: u32,
    pub name: String,
    pub installdir: String,
}

pub fn parse_app_manifest(text: &str) -> Option<AppManifest> {
    let doc = vdf::parse(text).ok()?;
    let st = doc.get("AppState")?;
    let appid = st.str_of("appid")?.trim().parse().ok()?;
    let installdir = st.str_of("installdir")?.trim().to_string();
    if installdir.is_empty() {
        return None;
    }
    let name = st.str_of("name").map(str::trim).filter(|s| !s.is_empty()).map(String::from).unwrap_or_else(|| installdir.clone());
    Some(AppManifest { appid, name, installdir })
}

/// Local art in `<steam>/appcache/librarycache`, both layouts.
pub fn find_art(steam_root: &Path, appid: u32) -> ArtHints {
    let cache = steam_root.join("appcache").join("librarycache");
    let mut art = ArtHints { steam_app_id: Some(appid), ..Default::default() };

    // Newer layout: <appid>/<file> or <appid>/<hash>/<file>.
    let dir = cache.join(appid.to_string());
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Ok(sub) = std::fs::read_dir(&p) {
                    files.extend(sub.flatten().map(|e| e.path()).filter(|p| p.is_file()));
                }
            } else {
                files.push(p);
            }
        }
    }
    // Prefer files directly in <appid>/ over ones in hash sub-folders.
    files.sort_by_key(|p| (p.parent() != Some(dir.as_path()), p.clone()));
    let named = |names: &[&str]| -> Option<PathBuf> {
        names.iter().find_map(|n| files.iter().find(|p| p.file_name().is_some_and(|f| f.eq_ignore_ascii_case(n))).cloned())
    };
    art.hero = named(&["library_hero.jpg", "library_hero.png"]);
    art.cover = named(&["library_600x900.jpg", "library_capsule.jpg", "library_600x900_2x.jpg", "header.jpg", "library_header.jpg"]);
    art.icon = files
        .iter()
        .filter(|p| p.parent() == Some(dir.as_path()))
        .find(|p| {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case("jpg"))
                && stem.len() == 40
                && stem.chars().all(|c| c.is_ascii_hexdigit())
        })
        .cloned();

    // Older flat layout.
    let flat = |suffix: &str| -> Option<PathBuf> {
        let p = cache.join(format!("{appid}_{suffix}"));
        p.is_file().then_some(p)
    };
    art.hero = art.hero.or_else(|| flat("library_hero.jpg"));
    art.cover = art.cover.or_else(|| flat("library_600x900.jpg")).or_else(|| flat("header.jpg"));
    art.icon = art.icon.or_else(|| flat("icon.jpg"));
    art
}

/// SteamID64 of the most recently used account in `config/loginusers.vdf`.
pub fn most_recent_user(loginusers: &str) -> Option<u64> {
    let doc = vdf::parse(loginusers).ok()?;
    let users = doc.get("users")?;
    let mut best: Option<(bool, u64, u64)> = None;
    for (id, u) in users.entries() {
        let Ok(id) = id.parse::<u64>() else { continue };
        let recent = u.str_of("MostRecent") == Some("1");
        let ts = u.str_of("Timestamp").and_then(|t| t.parse().ok()).unwrap_or(0);
        let key = (recent, ts, id);
        if best.is_none_or(|b| (key.0, key.1) > (b.0, b.1)) {
            best = Some(key);
        }
    }
    best.map(|b| b.2)
}

/// `appid -> (playtime minutes, last played unix secs)` from `localconfig.vdf`.
pub fn parse_playtimes(localconfig: &str) -> HashMap<u32, (Option<u64>, Option<i64>)> {
    let mut out = HashMap::new();
    let Ok(doc) = vdf::parse(localconfig) else { return out };
    let Some(apps) = doc.path(&["UserLocalConfigStore", "Software", "Valve", "Steam", "apps"]) else { return out };
    for (id, v) in apps.entries() {
        let Ok(id) = id.parse::<u32>() else { continue };
        let minutes = v.str_of("Playtime").and_then(|s| s.parse::<u64>().ok());
        let last = v.str_of("LastPlayed").and_then(|s| s.parse::<i64>().ok()).filter(|&t| t > 0);
        if minutes.is_some() || last.is_some() {
            out.insert(id, (minutes, last));
        }
    }
    out
}

fn load_playtimes(steam_root: &Path) -> HashMap<u32, (Option<u64>, Option<i64>)> {
    const STEAMID64_BASE: u64 = 76_561_197_960_265_728;
    let Ok(login) = std::fs::read_to_string(steam_root.join("config").join("loginusers.vdf")) else { return HashMap::new() };
    let Some(id64) = most_recent_user(&login) else { return HashMap::new() };
    let account = id64.saturating_sub(STEAMID64_BASE);
    let path = steam_root.join("userdata").join(account.to_string()).join("config").join("localconfig.vdf");
    std::fs::read_to_string(path).map(|t| parse_playtimes(&t)).unwrap_or_default()
}

/// Every game in every library of the Steam install at `steam_root`.
pub fn scan_root(steam_root: &Path) -> Vec<DetectedGame> {
    let playtimes = load_playtimes(steam_root);
    let mut games = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for lib in library_folders(steam_root) {
        let steamapps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&steamapps) else { continue };
        let mut manifests: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                n.starts_with("appmanifest_") && n.ends_with(".acf")
            })
            .collect();
        manifests.sort();
        for m in manifests {
            let Ok(bytes) = std::fs::read(&m) else { continue };
            let Some(app) = parse_app_manifest(&String::from_utf8_lossy(&bytes)) else { continue };
            if is_non_game(app.appid, &app.name) || !seen.insert(app.appid) {
                continue;
            }
            let install_dir = steamapps.join("common").join(&app.installdir);
            if !install_dir.is_dir() {
                continue;
            }
            let (minutes, last) = playtimes.get(&app.appid).copied().unwrap_or((None, None));
            let exe_path = pick_main_exe_hinted(&install_dir, &[&app.name]);
            games.push(DetectedGame {
                source: Source::Steam,
                source_id: app.appid.to_string(),
                name: app.name,
                exe_path,
                install_dir,
                launch: LaunchSpec::Url { url: format!("steam://rungameid/{}", app.appid) },
                uninstall: Some(LaunchSpec::Url { url: format!("steam://uninstall/{}", app.appid) }),
                art: find_art(steam_root, app.appid),
                imported_playtime_secs: minutes.map(|m| m * 60),
                imported_last_played: last,
            });
        }
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// "3 library folders on C:, D:, E:"
pub fn describe(steam_root: &Path) -> String {
    let libs = library_folders(steam_root);
    let mut drives: Vec<String> = Vec::new();
    for l in &libs {
        let d = l.to_string_lossy().chars().take(2).collect::<String>().to_uppercase();
        if !drives.contains(&d) {
            drives.push(d);
        }
    }
    let n = libs.len();
    format!("{n} library folder{} on {}", if n == 1 { "" } else { "s" }, drives.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const ACF: &str = r#"
"AppState"
{
	"appid"		"632360"
	"Universe"		"1"
	"name"		"Risk of Rain 2"
	"StateFlags"		"4"
	"installdir"		"Risk of Rain 2"
	"InstalledDepots"
	{
		"632361"
		{
			"manifest"		"123"
		}
	}
}
"#;

    #[test]
    fn parses_manifest() {
        let m = parse_app_manifest(ACF).unwrap();
        assert_eq!(m, AppManifest { appid: 632360, name: "Risk of Rain 2".into(), installdir: "Risk of Rain 2".into() });
        assert!(parse_app_manifest("\"AppState\" { \"name\" \"x\" }").is_none());
        assert!(parse_app_manifest("garbage {").is_none());
    }

    #[test]
    fn parses_both_libraryfolder_formats() {
        let new = r#""libraryfolders" { "0" { "path" "C:\\Program Files (x86)\\Steam" "apps" { "228980" "1" } } "1" { "path" "D:\\SteamLibrary" } }"#;
        let old = r#""LibraryFolders" { "TimeNextStatsReport" "123" "ContentStatsID" "-5" "1" "E:\\Games\\Steam" }"#;
        let a = parse_library_folders(new);
        assert_eq!(a.len(), 2);
        assert!(a[1].to_string_lossy().ends_with("SteamLibrary"));
        let b = parse_library_folders(old);
        assert_eq!(b.len(), 1);
        assert!(b[0].to_string_lossy().contains("Games"));
    }

    #[test]
    fn picks_recent_user_and_playtime() {
        let login = r#""users" {
            "76561198000000001" { "AccountName" "a" "MostRecent" "0" "Timestamp" "200" }
            "76561198000000002" { "AccountName" "b" "MostRecent" "1" "Timestamp" "100" }
        }"#;
        assert_eq!(most_recent_user(login), Some(76561198000000002));
        let no_flag = r#""users" { "1" { "Timestamp" "5" } "2" { "Timestamp" "9" } }"#;
        assert_eq!(most_recent_user(no_flag), Some(2));

        let lc = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
            "730" { "LastPlayed" "1790041241" "Playtime" "21343" "cloud" { "x" "y" } }
            "7" { "cloud" { "a" "b" } }
        } } } } }"#;
        let p = parse_playtimes(lc);
        assert_eq!(p.get(&730), Some(&(Some(21343), Some(1790041241))));
        assert!(!p.contains_key(&7));
    }

    #[test]
    fn scans_fake_steam_tree() {
        let t = tempfile::tempdir().unwrap();
        let steam = t.path().join("Steam");
        let lib2 = t.path().join("Lib2");
        fs::create_dir_all(steam.join("steamapps").join("common").join("Risk of Rain 2")).unwrap();
        fs::write(steam.join("steamapps").join("common").join("Risk of Rain 2").join("Risk of Rain 2.exe"), b"x").unwrap();
        fs::create_dir_all(steam.join("steamapps").join("common").join("Steamworks Shared")).unwrap();
        fs::create_dir_all(lib2.join("steamapps").join("common").join("Balatro")).unwrap();
        let lib2_escaped = lib2.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam.join("steamapps").join("libraryfolders.vdf"),
            format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"x\" }} \"1\" {{ \"path\" \"{lib2_escaped}\" }} }}"),
        )
        .unwrap();
        fs::write(steam.join("steamapps").join("appmanifest_632360.acf"), ACF).unwrap();
        fs::write(
            steam.join("steamapps").join("appmanifest_228980.acf"),
            r#""AppState" { "appid" "228980" "name" "Steamworks Common Redistributables" "installdir" "Steamworks Shared" }"#,
        )
        .unwrap();
        fs::write(steam.join("steamapps").join("appmanifest_1.acf"), "broken {{{").unwrap();
        fs::write(lib2.join("steamapps").join("appmanifest_2379780.acf"), r#""AppState" { "appid" "2379780" "name" "Balatro" "installdir" "Balatro" }"#).unwrap();
        // Manifest whose folder is gone.
        fs::write(lib2.join("steamapps").join("appmanifest_99.acf"), r#""AppState" { "appid" "99" "name" "Ghost" "installdir" "Ghost" }"#).unwrap();
        // Art (new layout).
        let cache = steam.join("appcache").join("librarycache").join("632360");
        fs::create_dir_all(cache.join("8750289983343253592f0f221e9a0fc46619c458")).unwrap();
        fs::write(cache.join("library_600x900.jpg"), b"x").unwrap();
        fs::write(cache.join("0b809ac6f25e6570fecae5fc47bca0139a7bf70c.jpg"), b"x").unwrap();
        fs::write(cache.join("8750289983343253592f0f221e9a0fc46619c458").join("library_hero.jpg"), b"x").unwrap();
        // Art (old layout).
        fs::write(steam.join("appcache").join("librarycache").join("2379780_library_hero.jpg"), b"x").unwrap();

        let games = scan_root(&steam);
        let ids: Vec<&str> = games.iter().map(|g| g.source_id.as_str()).collect();
        assert_eq!(ids, vec!["2379780", "632360"]);
        let ror = &games[1];
        assert_eq!(ror.launch, LaunchSpec::Url { url: "steam://rungameid/632360".into() });
        assert_eq!(ror.uninstall, Some(LaunchSpec::Url { url: "steam://uninstall/632360".into() }));
        assert_eq!(ror.art.steam_app_id, Some(632360));
        assert!(ror.art.cover.as_ref().unwrap().ends_with("library_600x900.jpg"));
        assert!(ror.art.hero.as_ref().unwrap().ends_with("library_hero.jpg"));
        assert!(ror.art.icon.as_ref().unwrap().ends_with("0b809ac6f25e6570fecae5fc47bca0139a7bf70c.jpg"));
        assert!(ror.exe_path.as_ref().unwrap().ends_with("Risk of Rain 2.exe"));
        assert!(games[0].art.hero.as_ref().unwrap().ends_with("2379780_library_hero.jpg"));
        assert_eq!(describe(&steam).split(' ').next(), Some("2"));
    }
}
