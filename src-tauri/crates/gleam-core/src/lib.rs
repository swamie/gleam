//! Shared data model for Gleam.
//!
//! Everything here is plain data. The scanners crate produces [`DetectedGame`]s,
//! the app crate persists them as [`Game`]s, and the runtime crate launches
//! [`LaunchSpec`]s and watches processes. All structs serialise as camelCase so
//! they can cross the Tauri IPC boundary unchanged.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Where a game came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Steam,
    Epic,
    BattleNet,
    Riot,
    Standalone,
}

impl Source {
    /// Every source that has an importable library (i.e. everything but standalone).
    pub const LIBRARIES: [Source; 4] = [Source::Steam, Source::Epic, Source::BattleNet, Source::Riot];

    /// Stable identifier, identical to the serde representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Steam => "steam",
            Source::Epic => "epic",
            Source::BattleNet => "battlenet",
            Source::Riot => "riot",
            Source::Standalone => "standalone",
        }
    }

    pub fn parse(s: &str) -> Option<Source> {
        Some(match s {
            "steam" => Source::Steam,
            "epic" => Source::Epic,
            "battlenet" => Source::BattleNet,
            "riot" => Source::Riot,
            "standalone" => Source::Standalone,
            _ => return None,
        })
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Source::Steam => "Steam",
            Source::Epic => "Epic Games",
            Source::BattleNet => "Battle.net",
            Source::Riot => "Riot Games",
            Source::Standalone => "Standalone",
        }
    }
}

/// How to start (or uninstall) something. Gleam never touches game files; it
/// only ever opens a URL with the OS shell or runs an executable in place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum LaunchSpec {
    /// A protocol URL handed to the OS shell, e.g. `steam://rungameid/588650`.
    Url { url: String },
    /// An executable run in place.
    Exe {
        path: PathBuf,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        cwd: Option<PathBuf>,
    },
}

/// Read-only pointers to artwork a scanner found on disk, plus anything that
/// helps the art resolver find more.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ArtHints {
    /// Wide splash / hero image.
    pub hero: Option<PathBuf>,
    /// Portrait or header cover image.
    pub cover: Option<PathBuf>,
    /// Small square icon.
    pub icon: Option<PathBuf>,
    /// Steam app id, when known; lets the resolver use Steam's public CDN.
    pub steam_app_id: Option<u32>,
}

/// A game found by a scanner, not yet in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGame {
    pub source: Source,
    /// Stable id within the source: Steam app id, Epic AppName, Battle.net
    /// product uid, Riot product id, or the lower-cased exe path for standalone.
    pub source_id: String,
    pub name: String,
    pub install_dir: PathBuf,
    /// The game's main executable, when it can be determined.
    #[serde(default)]
    pub exe_path: Option<PathBuf>,
    pub launch: LaunchSpec,
    #[serde(default)]
    pub uninstall: Option<LaunchSpec>,
    #[serde(default)]
    pub art: ArtHints,
    /// Playtime already recorded by the source launcher, if it exposes one.
    #[serde(default)]
    pub imported_playtime_secs: Option<u64>,
    /// Last-played unix timestamp (seconds) recorded by the source launcher.
    #[serde(default)]
    pub imported_last_played: Option<i64>,
}

/// Whether a launcher is installed on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub source: Source,
    pub installed: bool,
    pub client_path: Option<PathBuf>,
    /// Human-readable note, e.g. "3 library folders on C:, D:, F:".
    pub detail: Option<String>,
}

/// A game in the Gleam library, as shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub name: String,
    pub source: Source,
    pub source_id: String,
    pub install_dir: Option<String>,
    pub exe_path: Option<String>,
    pub launch: LaunchSpec,
    pub uninstall: Option<LaunchSpec>,
    /// Absolute path of the splash art to show (custom art wins over automatic).
    pub hero_art: Option<String>,
    pub cover_art: Option<String>,
    pub icon: Option<String>,
    pub has_custom_art: bool,
    pub playtime_secs: u64,
    /// Unix timestamp in seconds.
    pub last_played: Option<i64>,
    pub added_at: i64,
    /// True while one of the game's processes is running.
    pub running: bool,
}
