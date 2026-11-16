//! What Gleam knows about each store client's own processes, used to tell
//! whether a client is running and to minimise its windows once a game is up.

use crate::procs::Proc;
use gleam_core::Source;

/// How to recognise a store client's processes.
#[derive(Debug, Clone, Copy)]
pub struct ClientProfile {
    /// Lower-cased process names without `.exe`.
    pub names: &'static [&'static str],
    /// When set, the executable path must also contain this (lower-case)
    /// text. Used for clients whose process name is too generic to trust.
    pub path_contains: Option<&'static str>,
}

/// The client behind `source`, or `None` for standalone games.
pub fn profile(source: Source) -> Option<ClientProfile> {
    let (names, path_contains): (&'static [&'static str], Option<&'static str>) = match source {
        Source::Steam => (&["steam", "steamwebhelper"], None),
        Source::Epic => (&["epicgameslauncher", "epicwebhelper"], None),
        Source::BattleNet => (&["battle.net"], None),
        Source::Riot => (&["riot client", "riotclientux", "riotclientuxrender", "riotclientservices"], None),
        Source::Ubisoft => (&["upc", "ubisoftconnect", "uplaywebcore"], None),
        Source::Gog => (&["galaxyclient", "galaxyclient helper"], None),
        Source::Rockstar => (&["launcher", "launcherpatcher", "socialclubhelper"], Some("rockstar games")),
        Source::Xbox => (&["xboxpcapp", "xboxapp"], None),
        Source::Standalone => return None,
    };
    Some(ClientProfile { names, path_contains })
}

impl ClientProfile {
    pub fn matches(&self, process: &Proc) -> bool {
        if !self.names.contains(&process.stem.as_str()) {
            return false;
        }
        match self.path_contains {
            None => true,
            Some(needle) => process
                .exe
                .as_ref()
                .is_some_and(|exe| exe.to_string_lossy().to_lowercase().contains(needle)),
        }
    }

    /// Pids of this client's processes in a process snapshot.
    pub fn pids(&self, processes: &[Proc]) -> Vec<u32> {
        processes.iter().filter(|p| self.matches(p)).map(|p| p.pid).collect()
    }
}

/// Pids of `source`'s client that are running right now.
pub fn running_pids(source: Source) -> Vec<u32> {
    match profile(source) {
        Some(profile) => profile.pids(&crate::procs::list()),
        None => Vec::new(),
    }
}

/// Minimises the windows of `source`'s client. Returns how many were minimised.
pub fn minimise(source: Source) -> usize {
    crate::procs::minimise_windows(&running_pids(source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn proc_(stem: &str, exe: Option<&str>) -> Proc {
        Proc { pid: 1, stem: stem.into(), exe: exe.map(PathBuf::from) }
    }

    #[test]
    fn every_library_source_has_a_profile() {
        for source in Source::LIBRARIES {
            assert!(profile(source).is_some(), "{source:?}");
        }
        assert!(profile(Source::Standalone).is_none());
    }

    #[test]
    fn generic_names_need_the_right_folder() {
        let rockstar = profile(Source::Rockstar).unwrap();
        assert!(rockstar.matches(&proc_("launcher", Some(r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe"))));
        assert!(!rockstar.matches(&proc_("launcher", Some(r"C:\Games\Other\Launcher.exe"))));
        assert!(!rockstar.matches(&proc_("launcher", None)));

        let steam = profile(Source::Steam).unwrap();
        assert!(steam.matches(&proc_("steamwebhelper", None)));
        assert!(!steam.matches(&proc_("steamservice", None)));
    }
}
