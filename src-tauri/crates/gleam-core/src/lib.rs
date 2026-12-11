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
    Ubisoft,
    Gog,
    Rockstar,
    Xbox,
    Standalone,
}

impl Source {
    /// Every source that has an importable library (i.e. everything but standalone).
    pub const LIBRARIES: [Source; 8] = [
        Source::Steam,
        Source::Epic,
        Source::BattleNet,
        Source::Riot,
        Source::Ubisoft,
        Source::Gog,
        Source::Rockstar,
        Source::Xbox,
    ];

    /// Stable identifier, identical to the serde representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Steam => "steam",
            Source::Epic => "epic",
            Source::BattleNet => "battlenet",
            Source::Riot => "riot",
            Source::Ubisoft => "ubisoft",
            Source::Gog => "gog",
            Source::Rockstar => "rockstar",
            Source::Xbox => "xbox",
            Source::Standalone => "standalone",
        }
    }

    pub fn parse(s: &str) -> Option<Source> {
        Some(match s {
            "steam" => Source::Steam,
            "epic" => Source::Epic,
            "battlenet" => Source::BattleNet,
            "riot" => Source::Riot,
            "ubisoft" => Source::Ubisoft,
            "gog" => Source::Gog,
            "rockstar" => Source::Rockstar,
            "xbox" => Source::Xbox,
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
            Source::Ubisoft => "Ubisoft Connect",
            Source::Gog => "GOG",
            Source::Rockstar => "Rockstar Games",
            Source::Xbox => "Xbox",
            Source::Standalone => "Standalone",
        }
    }
}

/// Whether the installed copy of a game is current, as far as the launcher's
/// own local records say. Gleam never contacts a launcher's servers for this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateState {
    /// The launcher's records give no answer (or Gleam can't read them).
    #[default]
    Unknown,
    /// Fully installed and up to date.
    Current,
    /// An update is required before the game can be played.
    Available,
    /// An update or install is downloading / being applied right now.
    Updating,
}

impl UpdateState {
    pub fn as_str(self) -> &'static str {
        match self {
            UpdateState::Unknown => "unknown",
            UpdateState::Current => "current",
            UpdateState::Available => "available",
            UpdateState::Updating => "updating",
        }
    }

    pub fn parse(s: &str) -> UpdateState {
        match s {
            "current" => UpdateState::Current,
            "available" => UpdateState::Available,
            "updating" => UpdateState::Updating,
            _ => UpdateState::Unknown,
        }
    }
}

/// An account a launcher knows about on this PC. Read from the launcher's
/// own records; Gleam never sees or stores a password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherAccount {
    pub source: Source,
    /// Stable id within the launcher (Steam: the 64-bit SteamID as a string).
    pub id: String,
    /// The sign-in name (Steam: account name).
    pub login: String,
    /// The public / profile name, when the launcher records one.
    pub display_name: String,
    /// The launcher holds a remembered session for it, so it can be switched
    /// to without typing a password.
    pub remembered: bool,
    /// This is the account currently signed in (or the one the launcher will
    /// sign in as when it next starts).
    pub active: bool,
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

/// Where a game's logo is pinned over its splash art. The five places
/// Steam's own library uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LogoPosition {
    #[default]
    BottomLeft,
    UpperLeft,
    CenterCenter,
    UpperCenter,
    BottomCenter,
}

impl LogoPosition {
    /// Reads Steam's `pinned_position` value.
    pub fn from_steam(s: &str) -> Option<LogoPosition> {
        Some(match s {
            "BottomLeft" => LogoPosition::BottomLeft,
            "UpperLeft" => LogoPosition::UpperLeft,
            "CenterCenter" => LogoPosition::CenterCenter,
            "UpperCenter" => LogoPosition::UpperCenter,
            "BottomCenter" => LogoPosition::BottomCenter,
            _ => return None,
        })
    }
}

/// Where a logo sits and how big it may be: a box of `width_pct` by
/// `height_pct` percent of the splash area, pinned at `position`, with the
/// logo fitted inside it. The same model Steam uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoLayout {
    pub position: LogoPosition,
    /// 1 to 100.
    pub width_pct: u8,
    /// 1 to 100.
    pub height_pct: u8,
}

impl Default for LogoLayout {
    /// Steam's default for a game that records no position.
    fn default() -> Self {
        LogoLayout { position: LogoPosition::BottomLeft, width_pct: 50, height_pct: 50 }
    }
}

impl LogoLayout {
    /// A layout with both sizes forced into 1..=100.
    pub fn clamped(position: LogoPosition, width_pct: f64, height_pct: f64) -> LogoLayout {
        let pct = |v: f64| if v.is_finite() { v.round().clamp(1.0, 100.0) as u8 } else { 50 };
        LogoLayout { position, width_pct: pct(width_pct), height_pct: pct(height_pct) }
    }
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
    /// The game's title as a transparent image, drawn over the splash art.
    pub logo: Option<PathBuf>,
    /// Where the launcher itself places that logo, when it records it.
    pub logo_layout: Option<LogoLayout>,
    /// Steam app id, when known; lets the resolver use Steam's public CDN.
    pub steam_app_id: Option<u32>,
    /// Official splash-art URL that the launcher's own files point to
    /// (e.g. Epic's local catalogue cache).
    pub hero_url: Option<String>,
    /// Official cover-art URL from the same kind of source.
    pub cover_url: Option<String>,
    /// Microsoft Store product id (Xbox games); lets the resolver ask the
    /// Store's public catalogue for artwork.
    pub store_id: Option<String>,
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
    /// Whether the launcher says the game needs an update.
    #[serde(default)]
    pub update_state: UpdateState,
    /// Id of the launcher account this install belongs to, when the launcher
    /// records it (see [`LauncherAccount::id`]). Steam: the manifest's `LastOwner`.
    #[serde(default)]
    pub account_id: Option<String>,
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
    /// True when `cover_art` is an image the user chose.
    pub has_custom_cover: bool,
    /// Absolute path of the logo drawn over the splash art (the user's own
    /// wins over the one Gleam found).
    pub logo_art: Option<String>,
    pub has_custom_logo: bool,
    /// Where the logo sits: the user's choice, else the launcher's, else the default.
    pub logo_layout: LogoLayout,
    /// True when `logo_layout` was set by the user.
    pub has_custom_logo_layout: bool,
    pub playtime_secs: u64,
    /// Unix timestamp in seconds.
    pub last_played: Option<i64>,
    pub added_at: i64,
    /// True while one of the game's processes is running.
    pub running: bool,
    pub update_state: UpdateState,
    /// The launcher account this game should be played on, if known
    /// (see [`LauncherAccount::id`]). Pre-filled from the launcher, user-editable.
    pub account_id: Option<String>,
}
