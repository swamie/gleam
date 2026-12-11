//! Epic Games Launcher: `<ProgramData>\Epic\EpicGamesLauncher\Data\Manifests\*.item`.

use crate::registry::{self, Hive};
use crate::standalone::pick_main_exe_hinted;
use crate::util::{normalize_path, split_command};
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct EpicItem {
    pub display_name: String,
    pub install_location: String,
    pub launch_executable: String,
    pub app_name: String,
    pub catalog_namespace: String,
    pub catalog_item_id: String,
    pub app_categories: Vec<String>,
    pub main_game_app_name: String,
    #[serde(rename = "bIsIncompleteInstall")]
    pub is_incomplete_install: bool,
    #[serde(rename = "bIsApplication")]
    pub is_application: Option<bool>,
}

impl EpicItem {
    /// Games only: no engines, plugins, DLC/add-ons or half-finished installs.
    pub fn is_game(&self) -> bool {
        if self.is_incomplete_install || self.app_name.is_empty() || self.install_location.trim().is_empty() {
            return false;
        }
        if self.is_application == Some(false) {
            return false;
        }
        let cats: Vec<String> = self.app_categories.iter().map(|c| c.to_ascii_lowercase()).collect();
        if !cats.iter().any(|c| c == "games") {
            return false;
        }
        if cats.iter().any(|c| matches!(c.as_str(), "addons" | "plugins" | "engines" | "hidden" | "digitalextras" | "dlc")) {
            return false;
        }
        // Add-ons point at their parent game.
        self.main_game_app_name.is_empty() || self.main_game_app_name == self.app_name
    }

    pub fn launch_url(&self) -> String {
        format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            self.catalog_namespace, self.catalog_item_id, self.app_name
        )
    }
}

pub fn parse_item(text: &str) -> Option<EpicItem> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// The `Data` folder (holding `Manifests`).
pub fn data_dir() -> Option<PathBuf> {
    let from_reg = registry::read_string_any(Hive::LocalMachine, r"SOFTWARE\Epic Games\EpicGamesLauncher", "AppDataPath")
        .map(|p| normalize_path(&p));
    let program_data = std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let default = program_data.join("Epic").join("EpicGamesLauncher").join("Data");
    from_reg.into_iter().chain(Some(default)).find(|p| p.join("Manifests").is_dir())
}

/// `EpicGamesLauncher.exe`, from the protocol handler or well-known paths.
pub fn client_exe() -> Option<PathBuf> {
    let from_handler = registry::read_string(
        Hive::ClassesRoot,
        r"com.epicgames.launcher\shell\open\command",
        "",
        registry::View::Wow64_64,
    )
    .and_then(|cmd| split_command(&cmd))
    .map(|(prog, _)| PathBuf::from(prog));
    let wellknown = ["ProgramFiles(x86)", "ProgramFiles"].into_iter().filter_map(std::env::var_os).map(|pf| {
        PathBuf::from(pf).join(r"Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe")
    });
    from_handler.into_iter().chain(wellknown).find(|p| p.is_file())
}

/// Official artwork links for one catalogue entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CatalogArt {
    /// Portrait box art (`DieselGameBoxTall`).
    pub cover_url: Option<String>,
    /// Wide key art (`DieselGameBox`).
    pub hero_url: Option<String>,
}

/// Reads the launcher's own catalogue cache (`Data\Catalog\catcache.bin`,
/// base64-encoded JSON) and returns the artwork links it holds, keyed by
/// lower-cased app name and by `namespace:catalog item id`. Read-only: the
/// links are only collected here; nothing is downloaded.
pub fn parse_catalog_cache(bytes: &[u8]) -> std::collections::HashMap<String, CatalogArt> {
    use base64::Engine;
    let mut out = std::collections::HashMap::new();
    let text: Vec<u8> = bytes.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(text) else { return out };
    let Ok(serde_json::Value::Array(items)) = serde_json::from_slice::<serde_json::Value>(&decoded) else { return out };
    for item in &items {
        let mut art = CatalogArt::default();
        for image in item.get("keyImages").and_then(|v| v.as_array()).into_iter().flatten() {
            let (Some(kind), Some(url)) = (image.get("type").and_then(|v| v.as_str()), image.get("url").and_then(|v| v.as_str())) else {
                continue;
            };
            if !url.starts_with("https://") {
                continue;
            }
            match kind {
                "DieselGameBoxTall" => art.cover_url = Some(url.to_string()),
                "DieselGameBox" => art.hero_url = Some(url.to_string()),
                _ => {}
            }
        }
        if art == CatalogArt::default() {
            continue;
        }
        let str_of = |key: &str| item.get(key).and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
        let (namespace, id) = (str_of("namespace"), str_of("id"));
        if !namespace.is_empty() && !id.is_empty() {
            out.insert(format!("{namespace}:{id}"), art.clone());
        }
        for release in item.get("releaseInfo").and_then(|v| v.as_array()).into_iter().flatten() {
            if let Some(app) = release.get("appId").and_then(|v| v.as_str()).filter(|a| !a.is_empty()) {
                out.entry(app.to_ascii_lowercase()).or_insert_with(|| art.clone());
            }
        }
    }
    out
}

/// Every game manifest in `manifests_dir`; broken files are skipped.
pub fn scan_manifests(manifests_dir: &Path) -> Vec<DetectedGame> {
    let mut games = Vec::new();
    // `<Data>\Catalog\catcache.bin` sits next to `<Data>\Manifests`.
    let catalog = manifests_dir
        .parent()
        .and_then(|data| std::fs::read(data.join("Catalog").join("catcache.bin")).ok())
        .map(|bytes| parse_catalog_cache(&bytes))
        .unwrap_or_default();
    let Ok(rd) = std::fs::read_dir(manifests_dir) else { return games };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("item")))
        .collect();
    files.sort();
    let mut seen = std::collections::HashSet::new();
    for f in files {
        let Ok(bytes) = std::fs::read(&f) else { continue };
        let Some(item) = parse_item(&String::from_utf8_lossy(&bytes)) else { continue };
        if !item.is_game() || !seen.insert(item.app_name.clone()) {
            continue;
        }
        let install_dir = normalize_path(&item.install_location);
        if !install_dir.is_dir() {
            continue;
        }
        let exe_path = Some(item.launch_executable.trim())
            .filter(|s| !s.is_empty())
            .map(|rel| install_dir.join(normalize_path(rel)))
            .filter(|p| p.is_file())
            .or_else(|| pick_main_exe_hinted(&install_dir, &[&item.display_name]));
        let catalog_art = catalog
            .get(&format!("{}:{}", item.catalog_namespace, item.catalog_item_id).to_ascii_lowercase())
            .or_else(|| catalog.get(&item.app_name.to_ascii_lowercase()))
            .cloned()
            .unwrap_or_default();
        games.push(DetectedGame {
            source: Source::Epic,
            source_id: item.app_name.clone(),
            name: if item.display_name.trim().is_empty() { item.app_name.clone() } else { item.display_name.trim().to_string() },
            install_dir,
            exe_path,
            launch: LaunchSpec::Url { url: item.launch_url() },
            // Epic has no documented URL or CLI that uninstalls a game; the
            // UI disables uninstall when this is None.
            uninstall: None,
            art: ArtHints { hero_url: catalog_art.hero_url, cover_url: catalog_art.cover_url, ..Default::default() },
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

    fn item(name: &str, app: &str, cats: &str, main: &str, incomplete: bool, loc: &str) -> String {
        format!(
            r#"{{"FormatVersion":0,"bIsIncompleteInstall":{incomplete},"LaunchExecutable":"Bin/Win64/Game.exe","DisplayName":"{name}",
               "InstallLocation":"{loc}","AppName":"{app}","CatalogNamespace":"ns","CatalogItemId":"item",
               "AppCategories":[{cats}],"MainGameAppName":"{main}","bIsApplication":true}}"#
        )
    }

    #[test]
    fn filters_non_games() {
        let g = parse_item(&item("Fortnite", "Fortnite", r#""games","applications""#, "", false, "D:\\\\Fortnite")).unwrap();
        assert!(g.is_game());
        assert_eq!(g.launch_url(), "com.epicgames.launcher://apps/ns%3Aitem%3AFortnite?action=launch&silent=true");
        let dlc = parse_item(&item("LEGO Content", "94bc", r#""hidden""#, "Fortnite", false, "D:\\\\Fortnite")).unwrap();
        assert!(!dlc.is_game());
        let addon = parse_item(&item("Addon", "abc", r#""games","addons""#, "Main", false, "x")).unwrap();
        assert!(!addon.is_game());
        let engine = parse_item(&item("UE_5.3", "UE_5.3", r#""engines""#, "", false, "x")).unwrap();
        assert!(!engine.is_game());
        let partial = parse_item(&item("Half", "Half", r#""games""#, "", true, "x")).unwrap();
        assert!(!partial.is_game());
        assert!(parse_item("{ not json").is_none());
    }

    #[test]
    fn scans_manifest_dir() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("Game");
        fs::create_dir_all(game.join("Bin").join("Win64")).unwrap();
        fs::write(game.join("Bin").join("Win64").join("Game.exe"), b"x").unwrap();
        let loc = game.to_string_lossy().replace('\\', "\\\\");
        let m = t.path().join("Manifests");
        fs::create_dir_all(&m).unwrap();
        fs::write(m.join("A.item"), item("My Game", "MyGame", r#""games""#, "", false, &loc)).unwrap();
        fs::write(m.join("B.item"), item("Content", "dlc", r#""hidden""#, "MyGame", false, &loc)).unwrap();
        fs::write(m.join("C.item"), "{ broken").unwrap();
        fs::write(m.join("D.item"), item("Gone", "Gone", r#""games""#, "", false, "Z:\\\\nope")).unwrap();
        let games = scan_manifests(&m);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].source_id, "MyGame");
        assert_eq!(games[0].name, "My Game");
        assert_eq!(games[0].exe_path.as_deref(), Some(game.join("Bin").join("Win64").join("Game.exe").as_path()));
        assert!(games[0].uninstall.is_none());
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;
    use base64::Engine;

    fn cache(json: &str) -> Vec<u8> {
        base64::engine::general_purpose::STANDARD.encode(json).into_bytes()
    }

    #[test]
    fn catalogue_cache_yields_cover_and_splash_links() {
        let bytes = cache(
            r#"[
              {"id":"ABC123","namespace":"fn","title":"Game One",
               "keyImages":[
                 {"type":"DieselGameBoxTall","url":"https://cdn1.epicgames.com/item/fn/tall.jpg","width":1200,"height":1600},
                 {"type":"DieselGameBox","url":"https://cdn1.epicgames.com/item/fn/wide.jpg","width":2560,"height":1440},
                 {"type":"Thumbnail","url":"https://cdn1.epicgames.com/item/fn/thumb.jpg"}],
               "releaseInfo":[{"appId":"GameOne","platform":["Windows"]}]},
              {"id":"zzz","namespace":"ns2","title":"Plain HTTP",
               "keyImages":[{"type":"DieselGameBoxTall","url":"http://insecure.example/tall.jpg"}],
               "releaseInfo":[{"appId":"Insecure"}]},
              {"id":"noart","namespace":"ns3","title":"No art","keyImages":[],"releaseInfo":[{"appId":"NoArt"}]}
            ]"#,
        );
        let map = parse_catalog_cache(&bytes);
        let by_app = map.get("gameone").expect("keyed by lower-cased app name");
        assert_eq!(by_app.cover_url.as_deref(), Some("https://cdn1.epicgames.com/item/fn/tall.jpg"));
        assert_eq!(by_app.hero_url.as_deref(), Some("https://cdn1.epicgames.com/item/fn/wide.jpg"));
        assert_eq!(map.get("fn:abc123"), Some(by_app), "also keyed by namespace:id");
        // Non-HTTPS links are dropped, and entries without art are not listed.
        assert!(!map.contains_key("insecure") && !map.contains_key("noart"));
    }

    #[test]
    fn a_broken_cache_is_just_empty() {
        assert!(parse_catalog_cache(b"not base64 !!!").is_empty());
        assert!(parse_catalog_cache(&cache("{\"not\":\"an array\"}")).is_empty());
        assert!(parse_catalog_cache(b"").is_empty());
        // Line-wrapped base64 still decodes.
        let wrapped: Vec<u8> = cache("[]").chunks(3).flat_map(|c| c.iter().copied().chain(*b"\r\n")).collect();
        assert!(parse_catalog_cache(&wrapped).is_empty());
    }
}
