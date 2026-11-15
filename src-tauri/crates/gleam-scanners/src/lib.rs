//! Finds installed games. Strictly read-only: nothing in here may create,
//! move, modify or delete anything inside a game or launcher directory, and
//! the registry is only ever opened with `KEY_READ`.
//!
//! Layout: each launcher module separates *locating* (registry, well-known
//! paths) from *parsing* (functions taking a path or a string), so the
//! parsers are unit-tested against fixtures and temp dirs.

mod battlenet;
mod epic;
mod lnk;
mod registry;
mod riot;
mod standalone;
mod steam;
mod util;
mod vdf;
mod verinfo;

use gleam_core::{DetectedGame, Source, SourceStatus};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("{0} is not installed")]
    NotInstalled(&'static str),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

fn status(source: Source) -> SourceStatus {
    SourceStatus { source, installed: false, client_path: None, detail: None }
}

fn drives_of<'a>(paths: impl Iterator<Item = &'a Path>) -> String {
    let mut drives: Vec<String> = Vec::new();
    for p in paths {
        let d: String = p.to_string_lossy().chars().take(2).collect::<String>().to_uppercase();
        if !drives.contains(&d) {
            drives.push(d);
        }
    }
    drives.sort();
    drives.join(", ")
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Is this launcher installed, and where?
pub fn detect(source: Source) -> SourceStatus {
    let mut st = status(source);
    match source {
        Source::Steam => {
            if let Some(root) = steam::locate() {
                st.installed = true;
                st.client_path = Some(root.join("steam.exe")).filter(|p| p.is_file());
                st.detail = Some(steam::describe(&root));
            }
        }
        Source::Epic => {
            let data = epic::data_dir();
            let client = epic::client_exe();
            if data.is_some() || client.is_some() {
                st.installed = true;
                st.client_path = client;
                st.detail = Some(match &data {
                    Some(d) => {
                        let games = epic::scan_manifests(&d.join("Manifests"));
                        if games.is_empty() {
                            "No games installed".to_string()
                        } else {
                            format!("{} on {}", plural(games.len(), "game"), drives_of(games.iter().map(|g| g.install_dir.as_path())))
                        }
                    }
                    None => "No install manifests found".to_string(),
                });
            }
        }
        Source::BattleNet => {
            let entries = registry::uninstall_entries();
            if let Some(client) = battlenet::client_exe(&entries) {
                st.installed = true;
                let games = battlenet::scan(&entries, Some(&client));
                st.client_path = Some(client);
                st.detail = Some(if games.is_empty() {
                    "No games installed".to_string()
                } else {
                    format!("{} on {}", plural(games.len(), "game"), drives_of(games.iter().map(|g| g.install_dir.as_path())))
                });
            }
        }
        Source::Riot => {
            let data = riot::riot_data_dir();
            if let Some(client) = riot::client_exe(&data) {
                st.installed = true;
                let games = riot::scan_metadata(&data.join("Metadata"), &client, &[]);
                st.client_path = Some(client);
                st.detail = Some(if games.is_empty() {
                    "No games installed".to_string()
                } else {
                    format!("{} on {}", plural(games.len(), "game"), drives_of(games.iter().map(|g| g.install_dir.as_path())))
                });
            }
        }
        Source::Standalone => {}
    }
    st
}

/// [`detect`] for every importable launcher, in [`Source::LIBRARIES`] order.
pub fn detect_all() -> Vec<SourceStatus> {
    Source::LIBRARIES.iter().map(|s| detect(*s)).collect()
}

/// Every game installed through `source`, across all of its library folders
/// and drives. `Source::Standalone` yields an empty list.
pub fn scan(source: Source) -> Result<Vec<DetectedGame>, ScanError> {
    match source {
        Source::Steam => {
            let root = steam::locate().ok_or(ScanError::NotInstalled("Steam"))?;
            Ok(steam::scan_root(&root))
        }
        Source::Epic => {
            let data = epic::data_dir();
            if data.is_none() && epic::client_exe().is_none() {
                return Err(ScanError::NotInstalled("Epic Games"));
            }
            Ok(data.map(|d| epic::scan_manifests(&d.join("Manifests"))).unwrap_or_default())
        }
        Source::BattleNet => {
            let entries = registry::uninstall_entries();
            let client = battlenet::client_exe(&entries).ok_or(ScanError::NotInstalled("Battle.net"))?;
            Ok(battlenet::scan(&entries, Some(&client)))
        }
        Source::Riot => {
            let data = riot::riot_data_dir();
            let client = riot::client_exe(&data).ok_or(ScanError::NotInstalled("Riot Games"))?;
            let entries = registry::uninstall_entries();
            Ok(riot::scan_metadata(&data.join("Metadata"), &client, &entries))
        }
        Source::Standalone => Ok(Vec::new()),
    }
}

/// Treats each immediate sub-folder of `root` as a potential standalone game
/// and picks its most likely main executable.
pub fn scan_folder(root: &Path) -> Result<Vec<DetectedGame>, ScanError> {
    standalone::scan_folder(root)
}

/// Describes a single executable the user picked by hand.
pub fn standalone_from_exe(exe: &Path) -> Result<DetectedGame, ScanError> {
    standalone::standalone_from_exe(exe)
}
