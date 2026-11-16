//! GOG (Galaxy or offline installers): `HKLM\SOFTWARE\WOW6432Node\GOG.com\Games\<gameID>`
//! plus each install folder's `goggame-<gameID>.info`, which also works
//! without the registry (folders found through `<id>_is1` Uninstall entries
//! and the usual `GOG Games` folders).
//!
//! GOG games are DRM-free, so they are launched by running the primary play
//! task's exe in place, the way Playnite (default) and Heroic's gogdl do.
//! Not verified on a real install: built from fixtures and public sources.

use crate::registry::{self, Hive, RegValues, UninstallEntry, View};
use crate::standalone::{find_uninstaller, pick_main_exe_hinted};
use crate::util::{normalize_path, parse_uninstall_string, path_key, split_args};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayTask {
    pub category: String,
    pub is_primary: bool,
    pub name: String,
    pub path: String,
    pub arguments: String,
    pub working_dir: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GogInfo {
    pub game_id: String,
    pub root_game_id: String,
    pub name: String,
    pub play_tasks: Vec<PlayTask>,
}

impl GogInfo {
    /// The task GOG starts by default: a primary file task.
    pub fn primary_task(&self) -> Option<&PlayTask> {
        let file = |t: &&PlayTask| (t.kind.is_empty() || t.kind.eq_ignore_ascii_case("FileTask")) && !t.path.trim().is_empty();
        self.play_tasks.iter().filter(file).find(|t| t.is_primary)
    }

    /// DLC info files point at their base game or have no primary task.
    pub fn is_base_game(&self) -> bool {
        (self.root_game_id.is_empty() || self.root_game_id == self.game_id) && self.primary_task().is_some()
    }
}

pub fn parse_info(text: &str) -> Option<GogInfo> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    // Ids are strings in current files, numbers in some old ones.
    let id_of = |k: &str| v.get(k).map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).filter(|s| s != "null");
    let mut info: GogInfo = serde_json::from_value(v.clone()).unwrap_or_default();
    info.game_id = id_of("gameId")?;
    info.root_game_id = id_of("rootGameId").unwrap_or_default();
    (!info.game_id.is_empty()).then_some(info)
}

/// The base-game `goggame-<id>.info` in `dir` (DLCs add their own files
/// next to it). With `id`, only that file is considered.
pub fn read_info(dir: &Path, id: Option<&str>) -> Option<GogInfo> {
    if let Some(id) = id {
        let text = std::fs::read_to_string(dir.join(format!("goggame-{id}.info"))).ok()?;
        return parse_info(&text);
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            n.starts_with("goggame-") && n.ends_with(".info")
        })
        .collect();
    files.sort();
    files.into_iter().filter_map(|f| std::fs::read_to_string(f).ok()).filter_map(|t| parse_info(&t)).find(GogInfo::is_base_game)
}

/// One `GOG.com\Games\<id>` key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegGame {
    pub id: String,
    pub name: Option<String>,
    pub path: Option<String>,
    pub exe: Option<String>,
    pub launch_command: Option<String>,
    pub launch_param: Option<String>,
    pub working_dir: Option<String>,
    pub uninstall_command: Option<String>,
    pub depends_on: Option<String>,
}

pub fn reg_game(key: &str, v: &RegValues) -> RegGame {
    let s = |n: &str| registry::val(v, n).map(String::from);
    RegGame {
        id: s("gameID").unwrap_or_else(|| key.to_string()),
        name: s("gameName"),
        path: s("path"),
        exe: s("exe"),
        launch_command: s("launchCommand"),
        launch_param: s("launchParam"),
        working_dir: s("workingDir"),
        uninstall_command: s("uninstallCommand"),
        depends_on: s("dependsOn"),
    }
}

pub fn registry_games() -> Vec<RegGame> {
    let mut out: Vec<RegGame> = Vec::new();
    for view in [View::Wow64_32, View::Wow64_64] {
        for (key, v) in registry::subkeys_with_values(Hive::LocalMachine, r"SOFTWARE\GOG.com\Games", view) {
            let g = reg_game(&key, &v);
            if !out.iter().any(|x| x.id == g.id) {
                out.push(g);
            }
        }
    }
    out
}

/// `GalaxyClient.exe`, when GOG Galaxy is installed.
pub fn galaxy_client() -> Option<PathBuf> {
    let dir = registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\GOG.com\GalaxyClient\paths", "client")?;
    let exe = registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\GOG.com\GalaxyClient", "clientExecutable").unwrap_or_else(|| "GalaxyClient.exe".into());
    Some(normalize_path(&dir).join(exe)).filter(|p| p.is_file())
}

/// Registry-free candidates: `<id>_is1` Uninstall entries and the default
/// install folders (`<drive>:\GOG Games\*`, `GOG Galaxy\Games\*`).
pub fn fallback_dirs(entries: &[UninstallEntry]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = entries
        .iter()
        .filter(|e| e.key_name.strip_suffix("_is1").is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit())))
        .filter_map(|e| e.install_location.as_deref().map(normalize_path))
        .collect();
    let mut roots: Vec<PathBuf> = (b'C'..=b'Z').map(|l| PathBuf::from(format!("{}:\\GOG Games", l as char))).collect();
    roots.extend(["ProgramFiles(x86)", "ProgramFiles"].into_iter().filter_map(std::env::var_os).map(|p| PathBuf::from(p).join("GOG Galaxy").join("Games")));
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(&r) {
            out.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
    }
    out
}

fn task_launch(dir: &Path, t: &PlayTask) -> (PathBuf, LaunchSpec) {
    let exe = dir.join(normalize_path(&t.path));
    let cwd = Some(t.working_dir.trim()).filter(|w| !w.is_empty()).map(|w| dir.join(normalize_path(w))).or_else(|| exe.parent().map(Path::to_path_buf));
    (exe.clone(), LaunchSpec::Exe { path: exe, args: split_args(&t.arguments), cwd })
}

fn make(id: String, name: String, dir: PathBuf, exe_and_launch: Option<(PathBuf, LaunchSpec)>, uninstall: Option<LaunchSpec>) -> Option<DetectedGame> {
    let (exe_path, launch) = match exe_and_launch {
        Some((exe, l)) => (Some(exe).filter(|p| p.is_file()), l),
        None => {
            let exe = pick_main_exe_hinted(&dir, &[&name])?;
            let cwd = exe.parent().map(Path::to_path_buf);
            (Some(exe.clone()), LaunchSpec::Exe { path: exe, args: Vec::new(), cwd })
        }
    };
    Some(DetectedGame {
        source: Source::Gog,
        source_id: id,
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
    })
}

fn uninstall_for(id: &str, dir: &Path, entries: &[UninstallEntry], reg: Option<&RegGame>) -> Option<LaunchSpec> {
    reg.and_then(|r| r.uninstall_command.as_deref())
        .and_then(parse_uninstall_string)
        .or_else(|| {
            entries
                .iter()
                .find(|e| e.key_name.eq_ignore_ascii_case(&format!("{id}_is1")))
                .and_then(|e| e.uninstall_string.as_deref())
                .and_then(parse_uninstall_string)
        })
        .or_else(|| find_uninstaller(dir, &[]))
}

/// Builds the game list from registry keys plus registry-free folders.
pub fn games_from(reg: &[RegGame], extra_dirs: &[PathBuf], entries: &[UninstallEntry]) -> Vec<DetectedGame> {
    let mut games: Vec<DetectedGame> = Vec::new();
    let mut seen_dirs: Vec<String> = Vec::new();
    for r in reg {
        // DLC keys name their base game in dependsOn.
        if r.depends_on.is_some() || r.id.is_empty() {
            continue;
        }
        let Some(dir) = r.path.as_deref().map(normalize_path).filter(|d| d.is_dir()) else { continue };
        let info = read_info(&dir, Some(&r.id));
        if info.as_ref().is_some_and(|i| !i.root_game_id.is_empty() && i.root_game_id != i.game_id) {
            continue;
        }
        let name = r.name.clone().or_else(|| info.as_ref().map(|i| i.name.clone()).filter(|n| !n.is_empty())).unwrap_or_else(|| r.id.clone());
        let launch = info.as_ref().and_then(|i| i.primary_task()).map(|t| task_launch(&dir, t)).or_else(|| {
            let exe = r.exe.as_deref().or(r.launch_command.as_deref()).map(normalize_path)?;
            let exe = if exe.is_absolute() { exe } else { dir.join(exe) };
            let args = r.launch_param.as_deref().map(split_args).unwrap_or_default();
            let cwd = r.working_dir.as_deref().map(normalize_path).filter(|w| w.is_dir()).or_else(|| exe.parent().map(Path::to_path_buf));
            Some((exe.clone(), LaunchSpec::Exe { path: exe, args, cwd }))
        });
        let uninstall = uninstall_for(&r.id, &dir, entries, Some(r));
        seen_dirs.push(path_key(&dir));
        if let Some(g) = make(r.id.clone(), name, dir, launch, uninstall) {
            if !games.iter().any(|x| x.source_id == g.source_id) {
                games.push(g);
            }
        }
    }
    for dir in extra_dirs {
        if !dir.is_dir() || seen_dirs.contains(&path_key(dir)) {
            continue;
        }
        let Some(info) = read_info(dir, None) else { continue };
        if games.iter().any(|g| g.source_id == info.game_id) {
            continue;
        }
        seen_dirs.push(path_key(dir));
        let name = if info.name.trim().is_empty() { info.game_id.clone() } else { info.name.trim().to_string() };
        let launch = info.primary_task().map(|t| task_launch(dir, t));
        let uninstall = uninstall_for(&info.game_id, dir, entries, None);
        if let Some(g) = make(info.game_id.clone(), name, dir.clone(), launch, uninstall) {
            games.push(g);
        }
    }
    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn info(id: &str, root: &str, name: &str, primary: bool) -> String {
        format!(
            r#"{{"buildId":"1","clientId":"x","gameId":"{id}","language":"English","languages":["en-US"],"name":"{name}",
               "playTasks":[{{"category":"game","isPrimary":{primary},"languages":["en-US"],"name":"{name}","path":"bin\\Game.exe","arguments":"-nolauncher","workingDir":"bin","type":"FileTask"}},
                            {{"category":"document","name":"Manual","path":"manual.pdf","type":"FileTask"}},
                            {{"category":"other","link":"https://example.invalid","name":"Forum","type":"URLTask"}}],
               "rootGameId":"{root}","version":1}}"#
        )
    }

    #[test]
    fn parses_info_and_dlc() {
        let base = parse_info(&info("1207658924", "1207658924", "Some RPG", true)).unwrap();
        assert!(base.is_base_game());
        let t = base.primary_task().unwrap();
        assert_eq!(t.path, r"bin\Game.exe");
        let dlc = parse_info(&info("1400000000", "1207658924", "Some RPG - DLC", false)).unwrap();
        assert!(!dlc.is_base_game());
        let numeric = parse_info(r#"{"gameId":1207658924,"name":"Old","playTasks":[]}"#).unwrap();
        assert_eq!(numeric.game_id, "1207658924");
        assert!(!numeric.is_base_game());
        assert!(parse_info("{}").is_none());
    }

    #[test]
    fn registry_and_fallback() {
        let t = tempfile::tempdir().unwrap();
        let rpg = t.path().join("Some RPG");
        fs::create_dir_all(rpg.join("bin")).unwrap();
        fs::write(rpg.join("bin").join("Game.exe"), b"x").unwrap();
        fs::write(rpg.join("unins000.exe"), b"x").unwrap();
        fs::write(rpg.join("goggame-1207658924.info"), info("1207658924", "1207658924", "Some RPG", true)).unwrap();
        fs::write(rpg.join("goggame-1400000000.info"), info("1400000000", "1207658924", "Some RPG - DLC", false)).unwrap();
        // A game known only through its folder (no registry key).
        let indie = t.path().join("Indie");
        fs::create_dir_all(indie.join("bin")).unwrap();
        fs::write(indie.join("bin").join("Game.exe"), b"x").unwrap();
        fs::write(indie.join("goggame-1111.info"), info("1111", "1111", "Indie Thing", true)).unwrap();
        // DLC-only folder and an unrelated folder.
        let dlc_only = t.path().join("DlcOnly");
        fs::create_dir_all(&dlc_only).unwrap();
        fs::write(dlc_only.join("goggame-5.info"), info("5", "4", "DLC", false)).unwrap();
        let other = t.path().join("Other");
        fs::create_dir_all(&other).unwrap();

        let mut v = RegValues::new();
        for (k, val) in [
            ("gameid", "1207658924"),
            ("gamename", "Some RPG"),
            ("path", rpg.to_str().unwrap()),
            ("uninstallcommand", r#""C:\GOG Games\Some RPG\unins000.exe""#),
        ] {
            v.insert(k.into(), val.into());
        }
        let mut dlc = v.clone();
        dlc.insert("gameid".into(), "1400000000".into());
        dlc.insert("dependson".into(), "1207658924".into());
        let reg = vec![reg_game("1207658924", &v), reg_game("1400000000", &dlc)];
        let entries = vec![UninstallEntry { key_name: "1111_is1".into(), install_location: Some(indie.to_string_lossy().into_owned()), ..Default::default() }];
        let mut extra = fallback_dirs(&entries);
        extra.extend([rpg.clone(), dlc_only, other]);
        let games = games_from(&reg, &extra, &entries);
        let ids: Vec<&str> = games.iter().map(|g| g.source_id.as_str()).collect();
        assert_eq!(ids, vec!["1111", "1207658924"]);
        let g = &games[1];
        assert_eq!(g.name, "Some RPG");
        assert_eq!(
            g.launch,
            LaunchSpec::Exe { path: rpg.join("bin").join("Game.exe"), args: vec!["-nolauncher".into()], cwd: Some(rpg.join("bin")) }
        );
        assert_eq!(g.exe_path.as_deref(), Some(rpg.join("bin").join("Game.exe").as_path()));
        assert!(matches!(&g.uninstall, Some(LaunchSpec::Exe { path, .. }) if path.ends_with("unins000.exe")));
        assert_eq!(games[0].name, "Indie Thing");
        assert!(games[0].uninstall.is_none());
    }
}
