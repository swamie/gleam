//! Standalone games: folder scanning, the main-exe heuristic, hand-picked
//! executables / shortcuts, and uninstaller discovery.

use crate::registry::{self, UninstallEntry};
use crate::util::{self, clean_name, file_name_lower, path_key, squash};
use crate::{lnk, verinfo, ScanError};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// How deep below a game folder the exe search goes (root = 0).
const MAX_DEPTH: usize = 4;
/// Upper bound on directory entries inspected per game folder.
const MAX_ENTRIES: usize = 20_000;

/// Directory names never descended into when looking for a game's exe.
const SKIP_DIRS: &[&str] = &[
    "redist",
    "redists",
    "_redist",
    "redistributables",
    "_commonredist",
    "commonredist",
    "directx",
    "dotnet",
    "vcredist",
    "prereqs",
    "prerequisites",
    "__installer",
    "_installer",
    "installer",
    "installers",
    "support",
    "easyanticheat",
    "easyanticheat_eos",
    "battleye",
    "engine",
    "steamapps",
    "node_modules",
    "__pycache__",
    "$recycle.bin",
    "system volume information",
    "jre",
    "crashpad",
    "crashreporter",
];

/// System / app-container folders (typically at a drive root) that are never
/// one game, so `scan_folder` does not offer them as candidates.
const SYSTEM_DIRS: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "users",
    "perflogs",
    "inetpub",
    "intel",
    "amd",
    "nvidia",
    "recovery",
    "msocache",
    "windowsapps",
    "wpsystem",
    "xboxgames",
    "onedrivetemp",
    "drivers",
];

/// True for executables that are clearly not the game itself.
pub fn is_helper_exe(file_name: &str) -> bool {
    let name = file_name.to_lowercase();
    let stem = name.strip_suffix(".exe").unwrap_or(&name);
    const PREFIXES: &[&str] = &[
        "unins",
        "uninst",
        "setup",
        "install",
        "vc_redist",
        "vcredist",
        "dxsetup",
        "dxwebsetup",
        "directx",
        "unitycrashhandler",
        "crashreport",
        "crashhandler",
        "ue4prereqsetup",
        "ue5prereqsetup",
        "ueprereqsetup",
        "launcherprereqsetup",
        "easyanticheat",
        "eac_launcher",
        "start_protected_game",
        "battleye",
        "beservice",
        "dotnet",
        "ndp4",
        "ndp_",
        "oalinst",
        "physx",
        "redist",
        "notification_helper",
        "crashpad_handler",
        "createdump",
        "report",
        "bugsplat",
        "cefsharp",
        "cefprocess",
        "qtwebengineprocess",
        "zfgamebrowser",
        "dxdiag",
        "vulkan",
        "elevate",
        "7z",
        "python",
        "pythonw",
        "java",
        "javaw",
        "steamcmd",
    ];
    const CONTAINS: &[&str] =
        &["crashhandler", "crashreport", "crashpad", "crashsender", "crashupload", "bugreport", "errorreport", "prereqsetup", "redist"];
    PREFIXES.iter().any(|p| stem.starts_with(p))
        || CONTAINS.iter().any(|c| stem.contains(c))
        || stem.ends_with("helper")
        || stem.ends_with("_setup")
        || stem.ends_with("uninstall")
        || stem.ends_with("uninstaller")
}

/// How much an exe stem resembles the game folder name.
fn name_match(stem: &str, folder: &str) -> i64 {
    let s = squash(stem);
    let f = squash(folder);
    if s.is_empty() || f.is_empty() {
        return 0;
    }
    if s == f {
        return 100;
    }
    if s.len().min(f.len()) >= 3 && (f.contains(&s) || s.contains(&f)) {
        return 60;
    }
    let tokens: Vec<String> = folder
        .split(|c: char| !c.is_alphanumeric())
        .map(|t| t.to_lowercase())
        .filter(|t| t.len() >= 3 && !["the", "and", "for", "game", "edition"].contains(&t.as_str()))
        .collect();
    if tokens.iter().any(|t| s.contains(t.as_str())) {
        return 30;
    }
    // Initials: "Call of Duty Black Ops" -> "codbo".
    let initials: String = folder.split(|c: char| !c.is_alphanumeric()).filter_map(|t| t.chars().next()).flat_map(char::to_lowercase).collect();
    if initials.len() >= 2 && s.starts_with(&initials) {
        return 20;
    }
    0
}

fn soft_penalty(stem: &str) -> i64 {
    let s = stem.to_lowercase();
    let mut p = 0;
    for w in ["launcher", "bootstrap", "config", "settings", "server", "editor", "benchmark", "tool", "console", "patcher", "updater", "test", "debug"] {
        if s.contains(w) {
            p += 20;
        }
    }
    p
}

#[derive(Debug)]
struct Candidate {
    path: PathBuf,
    depth: usize,
    size: u64,
    score: i64,
}

/// Bounded breadth-first listing of `.exe` files under `dir`.
fn exe_candidates(dir: &Path, max_depth: usize) -> Vec<(PathBuf, usize, u64)> {
    let mut out = Vec::new();
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0usize)]);
    let mut seen = 0usize;
    while let Some((d, depth)) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for entry in rd.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES {
                return out;
            }
            let Ok(ft) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if ft.is_dir() {
                if depth < max_depth && !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    queue.push_back((entry.path(), depth + 1));
                }
            } else if ft.is_file() && name.ends_with(".exe") {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push((entry.path(), depth, size));
            }
        }
    }
    out
}

fn rank(dir: &Path, cands: Vec<(PathBuf, usize, u64)>, hints: &[&str]) -> Vec<Candidate> {
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let names: Vec<&str> = std::iter::once(folder.as_str()).chain(hints.iter().copied()).collect();
    let mut ranked: Vec<Candidate> = cands
        .into_iter()
        .filter(|(p, _, _)| !is_helper_exe(&file_name_lower(p)))
        .map(|(path, depth, size)| {
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let matched = names.iter().map(|n| name_match(&stem, n)).max().unwrap_or(0);
            let score = matched - 25 * depth as i64 - soft_penalty(&stem);
            Candidate { path, depth, size, score }
        })
        .collect();
    ranked.sort_by(|a, b| b.score.cmp(&a.score).then(a.depth.cmp(&b.depth)).then(b.size.cmp(&a.size)).then(a.path.cmp(&b.path)));
    ranked
}

/// The most likely main executable of the game installed in `dir`.
pub fn pick_main_exe(dir: &Path) -> Option<PathBuf> {
    pick_main_exe_hinted(dir, &[])
}

/// Like [`pick_main_exe`], also matching exe names against `hints` (e.g. the
/// launcher's display name for the game, so "Counter-Strike 2" finds cs2.exe).
pub fn pick_main_exe_hinted(dir: &Path, hints: &[&str]) -> Option<PathBuf> {
    rank(dir, exe_candidates(dir, MAX_DEPTH), hints).into_iter().next().map(|c| c.path)
}

/// Is `name` an uninstaller file name we recognise?
fn is_uninstaller_name(name: &str) -> bool {
    let n = name.to_lowercase();
    if !n.ends_with(".exe") {
        return false;
    }
    let stem = &n[..n.len() - 4];
    (stem.starts_with("unins") && stem.len() == 8 && stem[5..].chars().all(|c| c.is_ascii_digit()))
        || stem == "uninstall"
        || stem == "uninst"
        || stem.starts_with("uninstall")
}

/// Finds an uninstaller for a standalone game: a known uninstaller file in
/// the folder (or one level below), else a registry Uninstall entry whose
/// `InstallLocation` is this folder.
pub fn find_uninstaller(dir: &Path, entries: &[UninstallEntry]) -> Option<LaunchSpec> {
    let mut dirs = vec![dir.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(dir) {
        dirs.extend(rd.flatten().filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false)).map(|e| e.path()));
    }
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut found: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .filter(|e| is_uninstaller_name(&e.file_name().to_string_lossy()))
            .map(|e| e.path())
            .collect();
        found.sort();
        if let Some(p) = found.into_iter().next() {
            return Some(LaunchSpec::Exe { path: p, args: Vec::new(), cwd: None });
        }
    }
    let key = path_key(dir);
    entries
        .iter()
        .filter(|e| e.install_location.as_deref().is_some_and(|l| path_key(Path::new(l.trim().trim_matches('"'))) == key))
        .find_map(|e| e.uninstall_string.as_deref().and_then(util::parse_uninstall_string))
}

/// Folders handled by a launcher scanner, or that are launchers themselves.
fn is_launcher_folder(dir: &Path) -> bool {
    let name = file_name_lower(dir);
    if name == "steamapps" {
        return true;
    }
    [
        "steamapps",
        "libraryfolder.vdf",
        ".egstore",
        ".product.db",
        "steam.exe",
        "EpicGamesLauncher.exe",
        "Battle.net Launcher.exe",
        "RiotClientServices.exe",
    ]
    .iter()
    .any(|m| dir.join(m).exists())
}

fn make_game(install_dir: PathBuf, exe: PathBuf, name: String, entries: &[UninstallEntry]) -> DetectedGame {
    let cwd = exe.parent().map(Path::to_path_buf);
    DetectedGame {
        source: Source::Standalone,
        source_id: exe.to_string_lossy().to_lowercase(),
        name,
        uninstall: find_uninstaller(&install_dir, entries),
        install_dir,
        exe_path: Some(exe.clone()),
        launch: LaunchSpec::Exe { path: exe, args: Vec::new(), cwd },
        art: ArtHints::default(),
        imported_playtime_secs: None,
        imported_last_played: None,
        update_state: Default::default(),
        account_id: None,
    }
}

fn dir_display_name(dir: &Path) -> String {
    dir.file_name().map(|n| clean_name(&n.to_string_lossy())).unwrap_or_else(|| dir.to_string_lossy().into_owned())
}

pub fn scan_folder_with(root: &Path, entries: &[UninstallEntry]) -> Result<Vec<DetectedGame>, ScanError> {
    if !root.is_dir() {
        return Err(ScanError::Other(format!("{} is not a folder", root.display())));
    }
    let root_direct: Vec<Candidate> = rank(root, exe_candidates(root, 0), &[]);
    // The user pointed at a game folder itself (its main exe sits at the top
    // and is named like the folder): one game, not one per sub-folder.
    let root_is_game = root.parent().is_some()
        && root_direct.first().is_some_and(|c| c.score >= 60)
        && !is_launcher_folder(root);
    let mut games = Vec::new();
    if !root_is_game {
        let mut subdirs: Vec<PathBuf> = std::fs::read_dir(root)?
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .map(|e| e.path())
            .filter(|p| {
                let n = file_name_lower(p);
                !n.starts_with('.') && !n.starts_with('$') && !SKIP_DIRS.contains(&n.as_str()) && !SYSTEM_DIRS.contains(&n.as_str())
            })
            .collect();
        subdirs.sort();
        for dir in subdirs {
            if is_launcher_folder(&dir) {
                continue;
            }
            if let Some(exe) = pick_main_exe(&dir) {
                let name = dir_display_name(&dir);
                games.push(make_game(dir, exe, name, entries));
            }
        }
    }
    if games.is_empty() && !is_launcher_folder(root) {
        if let Some(c) = root_direct.into_iter().next() {
            games.push(make_game(root.to_path_buf(), c.path, dir_display_name(root), entries));
        }
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    Ok(games)
}

pub fn scan_folder(root: &Path) -> Result<Vec<DetectedGame>, ScanError> {
    let entries = registry::uninstall_entries();
    scan_folder_with(root, &entries)
}

/// Generic sub-folder names that sit between a game's root and its exe.
const GENERIC_DIRS: &[&str] = &[
    "bin",
    "bin64",
    "bin32",
    "binaries",
    "win64",
    "win32",
    "wingdk",
    "x64",
    "x86",
    "x86_64",
    "amd64",
    "game",
    "retail",
    "_retail_",
    "shipping",
    "windowsnoeditor",
];

fn is_drive_root(p: &Path) -> bool {
    p.parent().is_none() || p.parent().is_some_and(|pp| pp.as_os_str().is_empty())
}

/// The game's root folder for an exe: its parent, walking up past generic
/// folders like `bin`, `Binaries\Win64`, `x64`, `Game`.
pub fn game_root_for(exe: &Path) -> PathBuf {
    let Some(mut dir) = exe.parent().map(Path::to_path_buf) else { return PathBuf::new() };
    let mut passed_binaries = false;
    for _ in 0..4 {
        let name = file_name_lower(&dir);
        let Some(parent) = dir.parent() else { break };
        if !GENERIC_DIRS.contains(&name.as_str()) || is_drive_root(parent) {
            break;
        }
        if name == "binaries" {
            passed_binaries = true;
        }
        dir = parent.to_path_buf();
    }
    // Unreal layout: <Root>\<Project>\Binaries\Win64\X-Win64-Shipping.exe with
    // <Root>\Engine next to <Project>.
    if passed_binaries {
        if let Some(parent) = dir.parent() {
            if !is_drive_root(parent) && parent.join("Engine").is_dir() {
                dir = parent.to_path_buf();
            }
        }
    }
    dir
}

fn exe_display_name(exe: &Path, install_dir: &Path) -> String {
    let lower = file_name_lower(exe);
    if lower.ends_with(".exe") {
        let v = verinfo::read(exe);
        for s in [v.product_name, v.file_description].into_iter().flatten() {
            if verinfo::is_meaningful(&s) {
                return s.trim().to_string();
            }
        }
    }
    let folder = install_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let generic = GENERIC_DIRS.contains(&folder.to_lowercase().as_str())
        || ["live", "pbe", "games", "game", "program files", "program files (x86)", "desktop", "downloads"].contains(&folder.to_lowercase().as_str());
    if !folder.is_empty() && !generic && !is_drive_root(install_dir) {
        return clean_name(&folder);
    }
    exe.file_stem().map(|s| clean_name(&s.to_string_lossy())).unwrap_or_else(|| "Unknown game".into())
}

pub fn standalone_from_exe_with(exe: &Path, entries: &[UninstallEntry]) -> Result<DetectedGame, ScanError> {
    if !exe.is_file() {
        return Err(ScanError::Other(format!("{} is not a file", exe.display())));
    }
    let lower = file_name_lower(exe);
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "lnk" => {
            if let Some(sc) = lnk::read(exe) {
                if let Some(target) = sc.target.filter(|t| t.is_file()) {
                    let t_ext = file_name_lower(&target);
                    if t_ext.ends_with(".exe") || t_ext.ends_with(".bat") || t_ext.ends_with(".cmd") {
                        let mut game = standalone_from_exe_with(&target, entries)?;
                        let args = sc.arguments.as_deref().map(util::split_args).unwrap_or_default();
                        let cwd = sc
                            .working_dir
                            .map(|w| util::normalize_path(&w))
                            .filter(|w| w.is_dir())
                            .or_else(|| target.parent().map(Path::to_path_buf));
                        game.launch = LaunchSpec::Exe { path: target, args, cwd };
                        // The shortcut's name is usually the nicest one.
                        if let Some(stem) = exe.file_stem().map(|s| s.to_string_lossy().into_owned()) {
                            let cleaned = clean_name(&stem);
                            if verinfo::is_meaningful(&cleaned) {
                                game.name = cleaned;
                            }
                        }
                        return Ok(game);
                    }
                }
            }
            // Could not resolve: keep the shortcut itself as the launch target.
            let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
            Ok(DetectedGame {
                source: Source::Standalone,
                source_id: exe.to_string_lossy().to_lowercase(),
                name: exe.file_stem().map(|s| clean_name(&s.to_string_lossy())).unwrap_or_else(|| "Unknown game".into()),
                install_dir: dir.clone(),
                exe_path: None,
                launch: LaunchSpec::Exe { path: exe.to_path_buf(), args: Vec::new(), cwd: Some(dir) },
                uninstall: None,
                art: ArtHints::default(),
                imported_playtime_secs: None,
                imported_last_played: None,
                update_state: Default::default(),
                account_id: None,
            })
        }
        "bat" | "cmd" => {
            let dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
            let install_dir = game_root_for(exe);
            let name = exe_display_name(exe, &install_dir);
            Ok(DetectedGame {
                source: Source::Standalone,
                source_id: exe.to_string_lossy().to_lowercase(),
                name,
                exe_path: if is_drive_root(&install_dir) { None } else { pick_main_exe(&install_dir) },
                uninstall: if is_drive_root(&install_dir) { None } else { find_uninstaller(&install_dir, entries) },
                install_dir,
                launch: LaunchSpec::Exe { path: exe.to_path_buf(), args: Vec::new(), cwd: Some(dir) },
                art: ArtHints::default(),
                imported_playtime_secs: None,
                imported_last_played: None,
                update_state: Default::default(),
                account_id: None,
            })
        }
        _ => {
            let install_dir = game_root_for(exe);
            let name = exe_display_name(exe, &install_dir);
            let cwd = exe.parent().map(Path::to_path_buf);
            Ok(DetectedGame {
                source: Source::Standalone,
                source_id: exe.to_string_lossy().to_lowercase(),
                name,
                uninstall: if is_drive_root(&install_dir) { None } else { find_uninstaller(&install_dir, entries) },
                install_dir,
                exe_path: Some(exe.to_path_buf()),
                launch: LaunchSpec::Exe { path: exe.to_path_buf(), args: Vec::new(), cwd },
                art: ArtHints::default(),
                imported_playtime_secs: None,
                imported_last_played: None,
                update_state: Default::default(),
                account_id: None,
            })
        }
    }
}

pub fn standalone_from_exe(exe: &Path) -> Result<DetectedGame, ScanError> {
    let entries = registry::uninstall_entries();
    standalone_from_exe_with(exe, &entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(p: &Path, size: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![0u8; size]).unwrap();
    }

    #[test]
    fn helper_exes_are_rejected() {
        for n in [
            "unins000.exe",
            "Uninstall.exe",
            "setup.exe",
            "vc_redist.x64.exe",
            "DXSETUP.exe",
            "UnityCrashHandler64.exe",
            "CrashReportClient.exe",
            "BlackOpsColdWarCrashHandler.exe",
            "UE4PrereqSetup_x64.exe",
            "EasyAntiCheat_EOS_Setup.exe",
            "dotnetfx.exe",
            "notification_helper.exe",
            "steamwebhelper.exe",
        ] {
            assert!(is_helper_exe(n), "{n} should be rejected");
        }
        for n in ["Game.exe", "RiskOfRain2.exe", "Overwatch.exe", "Crash Bandicoot.exe"] {
            assert!(!is_helper_exe(n), "{n} should be kept");
        }
    }

    #[test]
    fn heuristic_prefers_named_shallow_large() {
        let t = tempfile::tempdir().unwrap();
        let g = t.path().join("Overwatch");
        touch(&g.join("Overwatch Launcher.exe"), 10);
        touch(&g.join("_retail_").join("Overwatch.exe"), 100);
        touch(&g.join("_retail_").join("BlizzardError.exe"), 1000);
        touch(&g.join("unins000.exe"), 5000);
        assert_eq!(pick_main_exe(&g).unwrap(), g.join("_retail_").join("Overwatch.exe"));

        let h = t.path().join("Some Game");
        touch(&h.join("bin").join("small.exe"), 10);
        touch(&h.join("bin").join("big.exe"), 1000);
        touch(&h.join("deep").join("a").join("b").join("c").join("d").join("deeper.exe"), 99999);
        assert_eq!(pick_main_exe(&h).unwrap(), h.join("bin").join("big.exe"));

        // Display-name hint: "Counter-Strike 2" -> cs2.exe over a bigger tool.
        let cs = t.path().join("Counter-Strike Global Offensive");
        touch(&cs.join("game").join("bin").join("win64").join("vconsole2.exe"), 5000);
        touch(&cs.join("game").join("bin").join("win64").join("cs2.exe"), 3000);
        assert_eq!(pick_main_exe_hinted(&cs, &["Counter-Strike 2"]).unwrap(), cs.join("game").join("bin").join("win64").join("cs2.exe"));

        let empty = t.path().join("Nothing");
        touch(&empty.join("readme.txt"), 1);
        touch(&empty.join("vcredist_x64.exe"), 1);
        assert!(pick_main_exe(&empty).is_none());
    }

    #[test]
    fn scan_folder_on_temp_tree() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        touch(&root.join("Alpha Game").join("AlphaGame.exe"), 100);
        touch(&root.join("Alpha Game").join("unins000.exe"), 100);
        touch(&root.join("beta_game").join("Binaries").join("Win64").join("Beta.exe"), 100);
        touch(&root.join("Docs").join("manual.pdf"), 1);
        touch(&root.join("SteamLibrary").join("steamapps").join("common").join("X").join("X.exe"), 1);
        touch(&root.join("Redist").join("vc_redist.x64.exe"), 1);
        touch(&root.join("Fortnite").join(".egstore").join("x.manifest"), 1);
        touch(&root.join("Fortnite").join("Fortnite.exe"), 1);
        let entries = vec![UninstallEntry {
            key_name: "beta".into(),
            install_location: Some(root.join("beta_game").to_string_lossy().into_owned() + "\\"),
            uninstall_string: Some(r#""C:\Uninst\beta.exe" /S"#.into()),
            ..Default::default()
        }];
        let games = scan_folder_with(root, &entries).unwrap();
        let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha Game", "beta game"]);
        let alpha = &games[0];
        assert_eq!(alpha.source, Source::Standalone);
        assert_eq!(alpha.exe_path.as_deref(), Some(root.join("Alpha Game").join("AlphaGame.exe").as_path()));
        assert_eq!(alpha.source_id, root.join("Alpha Game").join("AlphaGame.exe").to_string_lossy().to_lowercase());
        assert_eq!(alpha.install_dir, root.join("Alpha Game"));
        match &alpha.launch {
            LaunchSpec::Exe { path, args, cwd } => {
                assert_eq!(path, &root.join("Alpha Game").join("AlphaGame.exe"));
                assert!(args.is_empty());
                assert_eq!(cwd.as_deref(), Some(root.join("Alpha Game").as_path()));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(&alpha.uninstall, Some(LaunchSpec::Exe { path, .. }) if path.ends_with("unins000.exe")));
        if cfg!(windows) {
            assert!(matches!(&games[1].uninstall, Some(LaunchSpec::Exe { path, args, .. })
                if path == Path::new(r"C:\Uninst\beta.exe") && args == &vec!["/S".to_string()]));
        }
    }

    #[test]
    fn scan_folder_root_is_one_game() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("Lonely");
        touch(&root.join("Lonely.exe"), 10);
        touch(&root.join("data").join("level.pak"), 10);
        let games = scan_folder_with(&root, &[]).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].install_dir, root);

        // Main exe named like the folder wins even when sub-folders hold exes.
        touch(&root.join("tools").join("modkit.exe"), 10);
        let games = scan_folder_with(&root, &[]).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].exe_path.as_deref(), Some(root.join("Lonely.exe").as_path()));

        assert!(scan_folder_with(&t.path().join("missing"), &[]).is_err());
    }

    #[test]
    fn game_root_walks_up_generic_dirs() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path().join("Cool Game");
        let exe = r.join("CoolGame").join("Binaries").join("Win64").join("CoolGame-Win64-Shipping.exe");
        touch(&exe, 10);
        fs::create_dir_all(r.join("Engine")).unwrap();
        assert_eq!(game_root_for(&exe), r);
        let exe2 = t.path().join("Deadlock").join("game").join("bin").join("win64").join("project8.exe");
        touch(&exe2, 10);
        assert_eq!(game_root_for(&exe2), t.path().join("Deadlock"));
        let exe3 = t.path().join("Plain").join("plain.exe");
        touch(&exe3, 10);
        assert_eq!(game_root_for(&exe3), t.path().join("Plain"));
    }

    #[test]
    fn standalone_from_exe_and_lnk() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("Hollow_Thing").join("x64").join("HT.exe");
        touch(&exe, 10);
        touch(&t.path().join("Hollow_Thing").join("unins000.exe"), 10);
        let g = standalone_from_exe_with(&exe, &[]).unwrap();
        assert_eq!(g.name, "Hollow Thing");
        assert_eq!(g.install_dir, t.path().join("Hollow_Thing"));
        assert!(g.uninstall.is_some());
        assert_eq!(g.source_id, exe.to_string_lossy().to_lowercase());

        let lnk_path = t.path().join("Hollow Thing Deluxe.lnk");
        let bytes = crate::lnk::tests::build_lnk(&exe.to_string_lossy(), "-windowed", &t.path().to_string_lossy());
        fs::write(&lnk_path, bytes).unwrap();
        let g = standalone_from_exe_with(&lnk_path, &[]).unwrap();
        assert_eq!(g.name, "Hollow Thing Deluxe");
        assert_eq!(g.exe_path.as_deref(), Some(exe.as_path()));
        match &g.launch {
            LaunchSpec::Exe { path, args, cwd } => {
                assert_eq!(path, &exe);
                assert_eq!(args, &vec!["-windowed".to_string()]);
                assert_eq!(cwd.as_deref(), Some(t.path()));
            }
            other => panic!("{other:?}"),
        }

        let broken = t.path().join("Broken.lnk");
        fs::write(&broken, b"garbage").unwrap();
        let g = standalone_from_exe_with(&broken, &[]).unwrap();
        assert!(matches!(&g.launch, LaunchSpec::Exe { path, .. } if path == &broken));

        let bat = t.path().join("Retro Pack").join("start.bat");
        touch(&bat, 10);
        touch(&t.path().join("Retro Pack").join("dosbox.exe"), 10);
        let g = standalone_from_exe_with(&bat, &[]).unwrap();
        assert_eq!(g.name, "Retro Pack");
        assert!(matches!(&g.launch, LaunchSpec::Exe { path, .. } if path == &bat));
        assert!(standalone_from_exe_with(&t.path().join("nope.exe"), &[]).is_err());
    }
}
