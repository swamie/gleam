//! Launches games, watches their processes for playtime, and resolves artwork.
//! Never writes inside a game or launcher directory; artwork is only ever
//! copied *into* Gleam's own art directory.
//!
//! - [`launch`]: runs a [`gleam_core::LaunchSpec`] in place through the OS shell.
//! - [`monitor`]: a background thread that turns the process list into
//!   `Started` / `Tick` / `Stopped` playtime events.
//! - [`art`]: finds hero / cover / icon art (local hints, Steam's public CDN,
//!   the exe's own icon) and caches copies under Gleam's art directory.

#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Other(String),
}

pub mod art;
pub mod clients;
pub mod epic_playtime;
mod imaging;
pub mod launch;
pub mod monitor;
mod official_art;
pub mod procs;
pub mod steam_switch;
mod net;
#[cfg(windows)]
mod win_icon;
