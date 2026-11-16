//! Riot Games: `<ProgramData>\Riot Games\RiotClientInstalls.json` for the
//! client and `Metadata\<product>.<patchline>\*.product_settings.yaml` for
//! installed products.

use crate::registry::UninstallEntry;
use crate::standalone::pick_main_exe_hinted;
use crate::util::normalize_path;
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn riot_data_dir() -> PathBuf {
    std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\ProgramData")).join("Riot Games")
}

/// `RiotClientServices.exe` from `RiotClientInstalls.json`.
pub fn parse_client_installs(json: &str) -> Vec<PathBuf> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json.trim_start_matches('\u{feff}')) else { return Vec::new() };
    ["rc_default", "rc_live", "rc_beta"].iter().filter_map(|k| v.get(*k).and_then(|x| x.as_str())).map(normalize_path).collect()
}

pub fn client_exe(data_dir: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(data_dir.join("RiotClientInstalls.json")).ok()?;
    parse_client_installs(&text).into_iter().find(|p| p.is_file())
}

/// Top-level scalar `key: value` pairs of a simple YAML document. Nested
/// maps and lists are skipped; quoted values are unescaped.
pub fn parse_yaml_top_level(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        if line.starts_with([' ', '\t', '-', '#']) || line.trim().is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(':') else { continue };
        let k = k.trim().trim_matches('"').to_string();
        let v = v.trim();
        if v.is_empty() || (v.starts_with(['{', '[']) && !v.starts_with("{}") && !v.starts_with("[]")) {
            continue;
        }
        let value = if let Some(inner) = v.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            let mut s = String::new();
            let mut chars = inner.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    match chars.next() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some(o) => s.push(o),
                        None => {}
                    }
                } else {
                    s.push(c);
                }
            }
            s
        } else if let Some(inner) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            inner.replace("''", "'")
        } else {
            v.split(" #").next().unwrap_or(v).trim().to_string()
        };
        out.insert(k, value);
    }
    out
}

fn product_display_name(product: &str) -> Option<&'static str> {
    Some(match product {
        "valorant" => "VALORANT",
        "league_of_legends" => "League of Legends",
        "bacon" => "Legends of Runeterra",
        "lion" => "2XKO",
        "teamfighttactics" => "Teamfight Tactics",
        _ => return None,
    })
}

/// Known main exes, relative to the product install folder.
fn product_exe(product: &str) -> &'static [&'static str] {
    match product {
        "valorant" => &["VALORANT.exe", r"ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe"],
        "league_of_legends" => &["LeagueClient.exe", r"Game\League of Legends.exe"],
        "bacon" => &["LoR.exe"],
        _ => &[],
    }
}

/// Every installed product under `metadata_dir`. `uninstall_entries` (from
/// HKCU, keys `Riot Game <product>.<patchline>`) supply nicer display names.
pub fn scan_metadata(metadata_dir: &Path, client: &Path, uninstall_entries: &[UninstallEntry]) -> Vec<DetectedGame> {
    let mut games = Vec::new();
    let Ok(rd) = std::fs::read_dir(metadata_dir) else { return games };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs {
        let id = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some((product, patchline)) = id.split_once('.') else { continue };
        if product.is_empty() || patchline.is_empty() || patchline.contains('.') {
            continue;
        }
        let settings = dir.join(format!("{id}.product_settings.yaml"));
        let Ok(text) = std::fs::read_to_string(&settings) else { continue };
        let yaml = parse_yaml_top_level(&text);
        let Some(full) = yaml.get("product_install_full_path").filter(|s| !s.trim().is_empty()) else { continue };
        let install_dir = normalize_path(full);
        if !install_dir.is_dir() {
            continue;
        }
        let reg_name = uninstall_entries
            .iter()
            .find(|e| e.key_name.eq_ignore_ascii_case(&format!("Riot Game {id}")))
            .and_then(|e| e.display_name.clone())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let shortcut_name = yaml
            .get("shortcut_name")
            .map(|s| s.trim_end_matches(".lnk").trim_end_matches(".LNK").trim().to_string())
            .filter(|s| !s.is_empty());
        let base = product_display_name(product).map(String::from);
        let name = reg_name.or(shortcut_name).or(base).unwrap_or_else(|| product.replace('_', " "));
        let name = if patchline != "live" && !name.to_lowercase().contains(&patchline.to_lowercase()) {
            format!("{name} ({})", patchline.to_uppercase())
        } else {
            name
        };
        let exe_path = product_exe(product)
            .iter()
            .map(|rel| install_dir.join(rel))
            .find(|p| p.is_file())
            .or_else(|| pick_main_exe_hinted(&install_dir, &[&name]));
        games.push(DetectedGame {
            source: Source::Riot,
            source_id: id.clone(),
            name,
            install_dir,
            exe_path,
            launch: LaunchSpec::Exe {
                path: client.to_path_buf(),
                args: vec![format!("--launch-product={product}"), format!("--launch-patchline={patchline}")],
                cwd: None,
            },
            uninstall: Some(LaunchSpec::Exe {
                path: client.to_path_buf(),
                args: vec![format!("--uninstall-product={product}"), format!("--uninstall-patchline={patchline}")],
                cwd: None,
            }),
            art: ArtHints {
                icon: Some(dir.join(format!("{id}.ico"))).filter(|p| p.is_file()),
                ..Default::default()
            },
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

    const VALORANT_YAML: &str = r#"auto_patching_enabled_by_player: false
dependencies:
    DirectX:
        hash: "4f90"
    vanguard: true
locale_data:
    available_locales:
    - "en_US"
    default_locale: "en_US"
patching_policy: "manual"
product_install_full_path: "INSTALL"
product_install_root: "E:/RIOT/Riot Games"
settings:
    create_shortcut: false
    locale: "en_US"
shortcut_name: "VALORANT.lnk"
should_repair: false
"#;

    #[test]
    fn parses_yaml() {
        let y = parse_yaml_top_level(VALORANT_YAML);
        assert_eq!(y.get("product_install_full_path").map(String::as_str), Some("INSTALL"));
        assert_eq!(y.get("shortcut_name").map(String::as_str), Some("VALORANT.lnk"));
        assert_eq!(y.get("should_repair").map(String::as_str), Some("false"));
        assert!(!y.contains_key("hash"));
        assert!(!y.contains_key("locale"));
        let q = parse_yaml_top_level("a: 'it''s'\nb: \"x\\\"y\"\nc: plain # note\n");
        assert_eq!(q["a"], "it's");
        assert_eq!(q["b"], "x\"y");
        assert_eq!(q["c"], "plain");
    }

    #[test]
    fn parses_client_installs() {
        let j = r#"{"associated_client":{},"rc_default":"C:/Riot Games/Riot Client/RiotClientServices.exe","rc_live":"C:/Riot Games/Riot Client/RiotClientServices.exe"}"#;
        let v = parse_client_installs(j);
        assert_eq!(v.len(), 2);
        assert!(v[0].ends_with("RiotClientServices.exe"));
        assert!(parse_client_installs("nope").is_empty());
    }

    #[test]
    fn scans_metadata() {
        let t = tempfile::tempdir().unwrap();
        let md = t.path().join("Metadata");
        let val = t.path().join("VALORANT").join("live");
        fs::create_dir_all(&val).unwrap();
        fs::write(val.join("VALORANT.exe"), b"x").unwrap();
        let install = val.to_string_lossy().replace('\\', "/");
        fs::create_dir_all(md.join("valorant.live")).unwrap();
        fs::write(md.join("valorant.live").join("valorant.live.product_settings.yaml"), VALORANT_YAML.replace("INSTALL", &install)).unwrap();
        fs::write(md.join("valorant.live").join("valorant.live.ico"), b"x").unwrap();
        // Product whose folder is gone, one without settings, client metadata.
        fs::create_dir_all(md.join("league_of_legends.pbe")).unwrap();
        fs::write(
            md.join("league_of_legends.pbe").join("league_of_legends.pbe.product_settings.yaml"),
            "product_install_full_path: \"Z:/nope\"\n",
        )
        .unwrap();
        fs::create_dir_all(md.join("bacon.live")).unwrap();
        fs::create_dir_all(md.join("Riot Client")).unwrap();
        fs::create_dir_all(md.join("league_of_legends.live.game_patch")).unwrap();
        let client = t.path().join("RiotClientServices.exe");
        let games = scan_metadata(&md, &client, &[]);
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.source_id, "valorant.live");
        assert_eq!(g.name, "VALORANT");
        assert_eq!(g.exe_path.as_deref(), Some(val.join("VALORANT.exe").as_path()));
        assert_eq!(
            g.launch,
            LaunchSpec::Exe {
                path: client.clone(),
                args: vec!["--launch-product=valorant".into(), "--launch-patchline=live".into()],
                cwd: None
            }
        );
        assert!(matches!(&g.uninstall, Some(LaunchSpec::Exe { args, .. }) if args[0] == "--uninstall-product=valorant"));
        assert!(g.art.icon.is_some());
    }
}
