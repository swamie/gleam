//! Steam: registry → install folder → `libraryfolders.vdf` → app manifests.

use crate::registry::{self, Hive};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, path_key, real_path};
use crate::vdf::{self, Vdf};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, LauncherAccount, Source, UpdateState};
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
    /// `StateFlags`, an `EAppState` bit field.
    pub state_flags: Option<u32>,
    /// `LastOwner`, a SteamID64 (see [`scan_root`]).
    pub last_owner: Option<String>,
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
    let state_flags = st.str_of("StateFlags").and_then(|s| s.trim().parse().ok());
    let last_owner = st.str_of("LastOwner").map(str::trim).filter(|s| s.parse::<u64>().is_ok_and(|n| n > 0)).map(String::from);
    Some(AppManifest { appid, name, installdir, state_flags, last_owner })
}

/// Steam's `EAppState` bits (steamclientpublic.h; the same list SteamKit /
/// the `game-scanner` crate use).
#[allow(dead_code)] // the full list is kept as documentation
pub mod app_state {
    pub const UNINSTALLED: u32 = 1;
    pub const UPDATE_REQUIRED: u32 = 1 << 1;
    pub const FULLY_INSTALLED: u32 = 1 << 2;
    pub const ENCRYPTED: u32 = 1 << 3;
    pub const LOCKED: u32 = 1 << 4;
    pub const FILES_MISSING: u32 = 1 << 5;
    pub const APP_RUNNING: u32 = 1 << 6;
    pub const FILES_CORRUPT: u32 = 1 << 7;
    pub const UPDATE_RUNNING: u32 = 1 << 8;
    pub const UPDATE_PAUSED: u32 = 1 << 9;
    pub const UPDATE_STARTED: u32 = 1 << 10;
    pub const UNINSTALLING: u32 = 1 << 11;
    pub const BACKUP_RUNNING: u32 = 1 << 12;
    pub const RECONFIGURING: u32 = 1 << 16;
    pub const VALIDATING: u32 = 1 << 17;
    pub const ADDING_FILES: u32 = 1 << 18;
    pub const PREALLOCATING: u32 = 1 << 19;
    pub const DOWNLOADING: u32 = 1 << 20;
    pub const STAGING: u32 = 1 << 21;
    pub const COMMITTING: u32 = 1 << 22;
    pub const UPDATE_STOPPING: u32 = 1 << 23;
}

/// Maps `StateFlags` to an [`UpdateState`]:
/// - any of UpdateRunning, UpdateStarted, Reconfiguring, Validating,
///   AddingFiles, Preallocating, Downloading, Staging, Committing,
///   UpdateStopping → `Updating`;
/// - otherwise UpdateRequired or UpdatePaused → `Available`;
/// - otherwise FullyInstalled (alone, or with AppRunning) → `Current`;
/// - anything else (missing/corrupt files, uninstalling, unknown) → `Unknown`.
pub fn update_state_from_flags(flags: u32) -> UpdateState {
    use app_state::*;
    const BUSY: u32 = UPDATE_RUNNING
        | UPDATE_STARTED
        | RECONFIGURING
        | VALIDATING
        | ADDING_FILES
        | PREALLOCATING
        | DOWNLOADING
        | STAGING
        | COMMITTING
        | UPDATE_STOPPING;
    if flags & BUSY != 0 {
        UpdateState::Updating
    } else if flags & (UPDATE_REQUIRED | UPDATE_PAUSED) != 0 {
        UpdateState::Available
    } else if flags & FULLY_INSTALLED != 0
        && flags & (UNINSTALLED | FILES_MISSING | FILES_CORRUPT | UNINSTALLING | ENCRYPTED | LOCKED | BACKUP_RUNNING) == 0
    {
        UpdateState::Current
    } else {
        UpdateState::Unknown
    }
}

const STEAMID64_BASE: u64 = 76_561_197_960_265_728;

/// One account from `config/loginusers.vdf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginUser {
    pub steam_id64: u64,
    pub account_name: String,
    pub persona_name: String,
    pub remember_password: bool,
    /// Old layout: `MostRecent`; new layout: `AutoLogin`.
    pub most_recent: bool,
    pub timestamp: u64,
}

/// Parses `loginusers.vdf`, old layout (`MostRecent`, `AllowAutoLogin`,
/// `Timestamp`) and new (`AutoLogin`, lower-case `timestamp`) alike.
pub fn parse_login_users(text: &str) -> Vec<LoginUser> {
    let Ok(doc) = vdf::parse(text) else { return Vec::new() };
    let Some(users) = doc.get("users") else { return Vec::new() };
    users
        .entries()
        .iter()
        .filter_map(|(id, u)| {
            let steam_id64 = id.trim().parse::<u64>().ok().filter(|&n| n > STEAMID64_BASE)?;
            let flag = |k: &str| u.str_of(k).is_some_and(|v| v.trim() == "1");
            Some(LoginUser {
                steam_id64,
                account_name: u.str_of("AccountName").unwrap_or("").trim().to_string(),
                persona_name: u.str_of("PersonaName").unwrap_or("").trim().to_string(),
                remember_password: flag("RememberPassword"),
                most_recent: flag("MostRecent") || flag("AutoLogin"),
                timestamp: u.str_of("Timestamp").and_then(|t| t.trim().parse().ok()).unwrap_or(0),
            })
        })
        .collect()
}

/// Accounts with `active` resolved: `active_user` is the 32-bit account id
/// in `HKCU\Software\Valve\Steam\ActiveProcess\ActiveUser` (0 when Steam is
/// not signed in), `auto_login_user` the account name in
/// `HKCU\Software\Valve\Steam\AutoLoginUser` (used only when no one is
/// signed in: the account Steam will sign in as next).
pub fn accounts_from(users: &[LoginUser], active_user: Option<u32>, auto_login_user: Option<&str>) -> Vec<LauncherAccount> {
    let active_id = active_user.filter(|&a| a != 0).map(|a| STEAMID64_BASE + a as u64);
    let auto = auto_login_user.map(str::trim).filter(|s| !s.is_empty());
    let active_index = match active_id {
        Some(id) => users.iter().position(|u| u.steam_id64 == id),
        None => auto.and_then(|name| users.iter().position(|u| u.account_name.eq_ignore_ascii_case(name))),
    };
    users
        .iter()
        .enumerate()
        .map(|(i, u)| LauncherAccount {
            source: Source::Steam,
            id: u.steam_id64.to_string(),
            login: u.account_name.clone(),
            display_name: if u.persona_name.is_empty() { u.account_name.clone() } else { u.persona_name.clone() },
            remembered: u.remember_password,
            active: active_index == Some(i),
        })
        .collect()
}

/// Steam accounts known on this PC.
pub fn accounts(steam_root: &Path) -> Vec<LauncherAccount> {
    let Ok(text) = std::fs::read_to_string(steam_root.join("config").join("loginusers.vdf")) else { return Vec::new() };
    let active = registry::read_u32(Hive::CurrentUser, r"Software\Valve\Steam\ActiveProcess", "ActiveUser", registry::View::Wow64_64);
    let auto = registry::read_string(Hive::CurrentUser, r"Software\Valve\Steam", "AutoLoginUser", registry::View::Wow64_64);
    accounts_from(&parse_login_users(&text), active, auto.as_deref())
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
    art.logo = named(&["logo.png"]);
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
    art.logo = art.logo.or_else(|| flat("logo.png"));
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
                update_state: app.state_flags.map(update_state_from_flags).unwrap_or_default(),
                // `LastOwner` (undocumented): the account Steam recorded as the
                // owner of this install. It is not updated when another
                // account merely plays the game, and may be an account that
                // is not signed in on this PC (e.g. a Family Sharing lender).
                account_id: app.last_owner,
            });
        }
    }
    apply_logo_layouts(steam_root, &mut games);
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

/// Fills in where Steam itself pins each logo, from `appcache/appinfo.vdf`.
/// Games Steam has no record for keep the default position.
fn apply_logo_layouts(steam_root: &Path, games: &mut [DetectedGame]) {
    let wanted: std::collections::HashSet<u32> =
        games.iter().filter(|g| g.art.logo.is_some()).filter_map(|g| g.art.steam_app_id).collect();
    if wanted.is_empty() {
        return;
    }
    let path = steam_root.join("appcache").join("appinfo.vdf");
    let small_enough = std::fs::metadata(&path).map(|m| m.len() <= crate::appinfo::MAX_FILE_BYTES).unwrap_or(false);
    let Some(data) = small_enough.then(|| std::fs::read(&path).ok()).flatten() else { return };
    let layouts = crate::appinfo::logo_layouts(&data, &wanted);
    for game in games.iter_mut() {
        if let Some(layout) = game.art.steam_app_id.and_then(|id| layouts.get(&id)) {
            game.art.logo_layout = Some(*layout);
        }
    }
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
	"LastOwner"		"76561198000000001"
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
        assert_eq!(
            m,
            AppManifest {
                appid: 632360,
                name: "Risk of Rain 2".into(),
                installdir: "Risk of Rain 2".into(),
                state_flags: Some(4),
                last_owner: Some("76561198000000001".into()),
            }
        );
        let bare = parse_app_manifest(r#""AppState" { "appid" "1" "installdir" "x" "LastOwner" "0" }"#).unwrap();
        assert_eq!((bare.state_flags, bare.last_owner), (None, None));
        assert!(parse_app_manifest("\"AppState\" { \"name\" \"x\" }").is_none());
        assert!(parse_app_manifest("garbage {").is_none());
    }

    #[test]
    fn maps_state_flags() {
        use app_state::*;
        assert_eq!(update_state_from_flags(4), UpdateState::Current);
        assert_eq!(update_state_from_flags(4 | APP_RUNNING), UpdateState::Current);
        assert_eq!(update_state_from_flags(6), UpdateState::Available);
        assert_eq!(update_state_from_flags(4 | UPDATE_PAUSED), UpdateState::Available);
        assert_eq!(update_state_from_flags(6 | UPDATE_PAUSED | UPDATE_STARTED), UpdateState::Updating);
        assert_eq!(update_state_from_flags(1026), UpdateState::Updating);
        assert_eq!(update_state_from_flags(4 | UPDATE_RUNNING | DOWNLOADING), UpdateState::Updating);
        assert_eq!(update_state_from_flags(4 | VALIDATING), UpdateState::Updating);
        assert_eq!(update_state_from_flags(4 | FILES_MISSING), UpdateState::Unknown);
        assert_eq!(update_state_from_flags(UNINSTALLED), UpdateState::Unknown);
        assert_eq!(update_state_from_flags(0), UpdateState::Unknown);
    }

    #[test]
    fn parses_login_users_both_layouts_and_resolves_active() {
        let old = r#""users" {
            "76561198000000001" { "AccountName" "alpha" "PersonaName" "Alpha" "RememberPassword" "1" "MostRecent" "0" "AllowAutoLogin" "1" "Timestamp" "200" }
            "76561198000000002" { "AccountName" "bravo" "PersonaName" "Bravo" "RememberPassword" "0" "MostRecent" "1" "Timestamp" "100" }
        }"#;
        let new = r#""users" {
            "76561198000000003" { "AccountName" "charlie" "PersonaName" "Charlie" "RememberPassword" "1" "WantsOfflineMode" "0" "SkipOfflineModeWarning" "0" "AutoLogin" "1" "timestamp" "300" }
            "76561198000000004" { "AccountName" "delta" "PersonaName" "" "RememberPassword" "1" "WantsOfflineMode" "0" "SkipOfflineModeWarning" "0" "AutoLogin" "0" "timestamp" "400" }
            "junk" { "AccountName" "x" }
        }"#;
        let o = parse_login_users(old);
        assert_eq!(o.len(), 2);
        assert!(o[0].remember_password && !o[0].most_recent && o[0].timestamp == 200);
        assert!(!o[1].remember_password && o[1].most_recent);
        let n = parse_login_users(new);
        assert_eq!(n.len(), 2);
        assert!(n[0].most_recent && n[0].timestamp == 300 && n[0].account_name == "charlie");

        // Signed in right now (ActiveUser = 32-bit id) wins over AutoLoginUser.
        let a = accounts_from(&n, Some(4 + 39_734_272), Some("charlie"));
        assert_eq!(a.iter().map(|x| x.active).collect::<Vec<_>>(), vec![false, true]);
        assert_eq!(a[1].id, "76561198000000004");
        assert_eq!(a[1].display_name, "delta", "falls back to the login when no persona");
        assert!(a[1].remembered);
        // Not signed in: the AutoLoginUser account (case-insensitive).
        let a = accounts_from(&n, Some(0), Some("CHARLIE"));
        assert_eq!(a.iter().map(|x| x.active).collect::<Vec<_>>(), vec![true, false]);
        assert_eq!((a[0].login.as_str(), a[0].display_name.as_str(), a[0].source), ("charlie", "Charlie", Source::Steam));
        // Neither known: nobody is active.
        assert!(accounts_from(&o, None, None).iter().all(|x| !x.active));
        assert!(accounts_from(&o, Some(0), Some("nobody")).iter().all(|x| !x.active));
        assert!(parse_login_users("garbage {").is_empty());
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
        fs::write(cache.join("logo.png"), b"x").unwrap();
        fs::write(
            steam.join("appcache").join("appinfo.vdf"),
            crate::appinfo::tests::sample_file(&[(632360, "CenterCenter", "50.7", 50), (2379780, "UpperCenter", "30", 30)]),
        )
        .unwrap();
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
        assert!(ror.art.logo.as_ref().unwrap().ends_with("logo.png"));
        assert_eq!(
            ror.art.logo_layout,
            Some(gleam_core::LogoLayout { position: gleam_core::LogoPosition::CenterCenter, width_pct: 51, height_pct: 50 })
        );
        // No logo file on disk: Steam's recorded position is not looked up.
        assert_eq!((games[0].art.logo.as_ref(), games[0].art.logo_layout), (None, None));
        assert_eq!(ror.update_state, UpdateState::Current);
        assert_eq!(ror.account_id.as_deref(), Some("76561198000000001"));
        assert_eq!(games[0].update_state, UpdateState::Unknown, "no StateFlags");
        assert_eq!(games[0].account_id, None);
        assert_eq!(describe(&steam).split(' ').next(), Some("2"));
    }
}
