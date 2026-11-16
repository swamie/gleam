//! Playtime tracking by watching the process list.
//!
//! One background thread polls the process list every `interval`, works out
//! which tracked games have a process running ([`match_running`]), and feeds
//! that into a small state machine ([`Tracker`]) that produces
//! `Started` / `Tick` / `Stopped` events. Both are pure and unit-tested; the
//! thread itself only glues them to `sysinfo` and the clock.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, Weak};
use std::time::{Duration, Instant};

/// A library game the monitor should watch for.
#[derive(Debug, Clone)]
pub struct Tracked {
    pub id: String,
    pub install_dir: Option<PathBuf>,
    pub exe_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorEvent {
    /// A process belonging to the game appeared.
    Started { id: String },
    /// The game was running for another `secs` seconds since the last
    /// `Started`/`Tick` for this id. Summing every `secs` gives playtime.
    Tick { id: String, secs: u64 },
    /// No process belonging to the game is left. Sent after the final `Tick`.
    Stopped { id: String },
}

/// Handle to the background process watcher. Cheap to clone.
///
/// The watcher thread stops shortly after the last handle is dropped.
#[derive(Clone)]
pub struct Monitor {
    shared: Arc<Shared>,
}

struct Shared {
    /// A replacement watch list waiting to be picked up by the thread.
    pending: Mutex<Option<Vec<Tracked>>>,
    running: Mutex<Vec<String>>,
    /// Process ids seen for each running game at the last poll.
    pids: Mutex<HashMap<String, Vec<u32>>>,
    /// Never sent on; dropping it (with the last handle) wakes the thread so
    /// it can exit without waiting out its sleep.
    _stop: mpsc::Sender<()>,
}

impl Monitor {
    /// Starts the watcher thread. `on_event` is called from that thread.
    pub fn spawn<F>(interval: Duration, on_event: F) -> Monitor
    where
        F: Fn(MonitorEvent) + Send + 'static,
    {
        let interval = interval.max(Duration::from_millis(10));
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let shared = Arc::new(Shared {
            pending: Mutex::new(None),
            running: Mutex::new(Vec::new()),
            pids: Mutex::new(HashMap::new()),
            _stop: stop_tx,
        });
        let weak = Arc::downgrade(&shared);
        let spawned = std::thread::Builder::new()
            .name("gleam-process-monitor".into())
            .spawn(move || watch(weak, stop_rx, interval, on_event));
        if let Err(e) = spawned {
            eprintln!("gleam-runtime: could not start the process monitor: {e}");
        }
        Monitor { shared }
    }

    /// Replaces the set of games to watch.
    pub fn set_tracked(&self, games: Vec<Tracked>) {
        *lock(&self.shared.pending) = Some(games);
    }

    /// Ids of the games that are running right now.
    pub fn running(&self) -> Vec<String> {
        lock(&self.shared.running).clone()
    }

    /// Process ids that belonged to game `id` at the last poll (empty when it
    /// is not running). At most one poll interval out of date.
    pub fn pids(&self, id: &str) -> Vec<u32> {
        lock(&self.shared.pids).get(id).cloned().unwrap_or_default()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The monitor thread.
fn watch<F>(shared: Weak<Shared>, stop: mpsc::Receiver<()>, interval: Duration, on_event: F)
where
    F: Fn(MonitorEvent),
{
    let mut system = sysinfo::System::new();
    let mut real_paths = RealPaths::default();
    let mut matcher = Matcher::new(&[]);
    let mut tracker = Tracker::new(interval);
    let mut last_poll: Option<Instant> = None;
    let mut busy = Duration::ZERO;

    loop {
        if let Some(last) = last_poll {
            let wait = (last + interval).saturating_duration_since(Instant::now());
            match stop.recv_timeout(wait) {
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                // Disconnected: every `Monitor` handle is gone.
                _ => return,
            }
        }
        let poll_start = Instant::now();
        let elapsed = last_poll.map_or(Duration::ZERO, |last| poll_start - last);

        let Some(shared) = shared.upgrade() else { return };
        if let Some(games) = lock(&shared.pending).take() {
            matcher = Matcher::new(&games);
        }
        let processes = if matcher.is_empty() { Vec::new() } else { list_processes(&mut system, &mut real_paths) };
        let by_game = matcher.running_pids(&processes);
        let running: HashSet<String> = by_game.keys().cloned().collect();
        let events = tracker.step(&running, &matcher.ids, elapsed, busy);
        *lock(&shared.pids) = by_game;
        // Publish before notifying, so a callback that asks `running()` sees
        // the new state.
        *lock(&shared.running) = tracker.running_ids();
        drop(shared);

        for event in events {
            let call = std::panic::AssertUnwindSafe(|| on_event(event));
            if std::panic::catch_unwind(call).is_err() {
                eprintln!("gleam-runtime: a monitor event handler panicked");
            }
        }
        // Time spent on this poll, including slow callbacks. The next poll
        // happens no earlier than `interval` after this one started, so the
        // gap we should expect is `max(interval, busy)`.
        busy = poll_start.elapsed();
        last_poll = Some(poll_start);
    }
}

/// Remembers where executables started through a folder link really live.
///
/// Xbox / Microsoft Store games are started through
/// `C:\Program Files\WindowsApps\<package>`, which is a link to the real
/// install folder (e.g. `D:\XboxGames\<Title>\Content`), and Windows reports
/// the link path for the process. Resolving it lets the game be matched to
/// its install folder. Only paths under `WindowsApps` are resolved, and each
/// one only once.
#[derive(Default)]
struct RealPaths {
    cache: HashMap<PathBuf, Option<PathBuf>>,
}

impl RealPaths {
    fn resolve(&mut self, exe: &Path) -> PathBuf {
        if !exe.to_string_lossy().to_lowercase().contains("\\windowsapps\\") {
            return exe.to_path_buf();
        }
        if self.cache.len() > 512 {
            self.cache.clear();
        }
        self.cache
            .entry(exe.to_path_buf())
            .or_insert_with(|| std::fs::canonicalize(exe).ok())
            .clone()
            .unwrap_or_else(|| exe.to_path_buf())
    }
}

/// Refreshes only the process list and each process's executable path.
fn list_processes(system: &mut sysinfo::System, real_paths: &mut RealPaths) -> Vec<ProcessInfo> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
        .processes()
        .values()
        .map(|p| ProcessInfo {
            pid: p.pid().as_u32(),
            name: p.name().to_string_lossy().into_owned(),
            exe_path: p.exe().filter(|e| !e.as_os_str().is_empty()).map(|e| real_paths.resolve(e)),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Helper processes
// ---------------------------------------------------------------------------

/// Executables that live in game folders but are not "the game running":
/// crash reporters, installers / redistributables and uninstallers.
/// Patterns are matched against the lower-cased file name without `.exe`.
/// An exact match on a game's own `exe_path` is never filtered.
mod helpers {
    pub const PREFIXES: &[&str] = &[
        // crash handlers / reporters
        "unitycrashhandler",
        "crashreportclient",
        "bssndrpt",
        // installers and redistributables
        "vc_redist",
        "vcredist",
        "ue4prereqsetup",
        "ueprereqsetup",
        "dxsetup",
        "dxwebsetup",
        "dotnetfx",
        "ndp4",
        "oalinst",
        "physx_",
        "redist",
        // uninstallers
        "unins",
        "uninstall",
    ];
    pub const CONTAINS: &[&str] =
        &["crashhandler", "crash_handler", "crashreport", "crashpad", "crashsender", "errorreporter"];
    pub const SUFFIXES: &[&str] = &["_setup", "-setup", " setup", "installer", "_install", "uninstaller"];
    pub const EXACT: &[&str] = &["setup", "install", "werfault"];
}

/// True for processes that should never count as a game running.
pub(crate) fn is_helper(file_name: &str) -> bool {
    let lower = file_name.to_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    helpers::EXACT.contains(&stem)
        || helpers::PREFIXES.iter().any(|p| stem.starts_with(p))
        || helpers::CONTAINS.iter().any(|p| stem.contains(p))
        || helpers::SUFFIXES.iter().any(|p| stem.ends_with(p))
}

// ---------------------------------------------------------------------------
// Matching processes to games (pure)
// ---------------------------------------------------------------------------

/// One entry of the process list.
#[derive(Debug, Clone)]
pub(crate) struct ProcessInfo {
    pub pid: u32,
    /// File name as reported by the OS, e.g. `Game.exe`.
    pub name: String,
    /// `None` when the path can't be read (protected / anti-cheat processes).
    pub exe_path: Option<PathBuf>,
}

/// Which tracked games have at least one process in `processes`.
///
/// A process belongs to a game when its executable equals the game's
/// `exe_path`, or lies inside the game's `install_dir` (compared by path
/// components, case-insensitively; with nested install dirs the deepest one
/// wins). When the executable path is unknown the process name is compared
/// with the file name of `exe_path`. Helper processes are ignored.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn match_running(tracked: &[Tracked], processes: &[ProcessInfo]) -> HashSet<String> {
    Matcher::new(tracked).running(processes)
}

/// Normalised path: lower-cased components without `\\?\` prefixes, `.` or
/// empty parts, with `..` applied.
pub(crate) fn components(path: &Path) -> Vec<String> {
    let raw = path.to_string_lossy().replace('/', "\\");
    let rest = if let Some(unc) = raw.strip_prefix("\\\\?\\UNC\\") {
        unc
    } else if let Some(r) = raw.strip_prefix("\\\\?\\").or_else(|| raw.strip_prefix("\\??\\")) {
        r
    } else {
        raw.as_str()
    };
    let mut out: Vec<String> = Vec::new();
    for part in rest.split('\\') {
        // Windows ignores trailing spaces and dots in path components.
        let part = if part == "." || part == ".." { part } else { part.trim_end_matches([' ', '.']) };
        match part {
            "" | "." => {}
            ".." => {
                if out.len() > 1 {
                    out.pop();
                }
            }
            p => out.push(p.to_lowercase()),
        }
    }
    out
}

fn exe_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

/// Install dirs so broad that "everything under it" would mean unrelated
/// programs: a drive root, the Windows folder, Program Files, a user profileâ€¦
fn too_broad(dir: &[String]) -> bool {
    match dir {
        [] | [_] => true,
        [_, w, ..] if w == "windows" => true,
        [_, p] if matches!(p.as_str(), "program files" | "program files (x86)" | "programdata" | "users") => true,
        [_, u, _] if u == "users" => true,
        [_, u, _, f] if u == "users" && matches!(f.as_str(), "desktop" | "downloads" | "documents" | "appdata") => true,
        _ => false,
    }
}

/// Pre-normalised watch list.
struct Matcher {
    ids: HashSet<String>,
    /// Normalised full exe path -> game ids.
    by_exe: HashMap<Vec<String>, Vec<String>>,
    /// (install dir components, id), deepest first.
    dirs: Vec<(Vec<String>, String)>,
    /// Lower-cased exe stem -> game ids (fallback when a process path is unreadable).
    by_name: HashMap<String, Vec<String>>,
}

impl Matcher {
    fn new(tracked: &[Tracked]) -> Matcher {
        let mut m = Matcher { ids: HashSet::new(), by_exe: HashMap::new(), dirs: Vec::new(), by_name: HashMap::new() };
        for game in tracked {
            m.ids.insert(game.id.clone());
            if let Some(exe) = &game.exe_path {
                let comps = components(exe);
                if let Some(file) = comps.last() {
                    m.by_name.entry(exe_stem(file)).or_default().push(game.id.clone());
                    m.by_exe.entry(comps).or_default().push(game.id.clone());
                }
            }
            if let Some(dir) = &game.install_dir {
                let comps = components(dir);
                if !too_broad(&comps) {
                    m.dirs.push((comps, game.id.clone()));
                }
            }
        }
        m.dirs.sort_by_key(|d| std::cmp::Reverse(d.0.len()));
        m
    }

    fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    fn running(&self, processes: &[ProcessInfo]) -> HashSet<String> {
        self.running_pids(processes).into_keys().collect()
    }

    /// Like [`Matcher::running`], with the process ids behind each game.
    fn running_pids(&self, processes: &[ProcessInfo]) -> HashMap<String, Vec<u32>> {
        let mut out: HashMap<String, Vec<u32>> = HashMap::new();
        for p in processes {
            match &p.exe_path {
                Some(exe) => {
                    let comps = components(exe);
                    if let Some(ids) = self.by_exe.get(&comps) {
                        for id in ids {
                            out.entry(id.clone()).or_default().push(p.pid);
                        }
                        continue;
                    }
                    let file = comps.last().map(String::as_str).unwrap_or(p.name.as_str());
                    if is_helper(file) {
                        continue;
                    }
                    // `dirs` is sorted deepest first: take every dir of the
                    // first (deepest) matching length.
                    let mut best: Option<usize> = None;
                    for (dir, id) in &self.dirs {
                        if best.is_some_and(|len| dir.len() < len) {
                            break;
                        }
                        if comps.len() > dir.len() && comps.starts_with(dir) {
                            best = Some(dir.len());
                            out.entry(id.clone()).or_default().push(p.pid);
                        }
                    }
                }
                None => {
                    if p.name.is_empty() || is_helper(&p.name) {
                        continue;
                    }
                    // Only trust a bare name when exactly one game uses it.
                    if let Some([id]) = self.by_name.get(&exe_stem(&p.name)).map(Vec::as_slice) {
                        out.entry(id.clone()).or_default().push(p.pid);
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Session state machine (pure)
// ---------------------------------------------------------------------------

/// Polls a game may be missing before its session ends.
pub(crate) const GRACE_POLLS: u32 = 2;

#[derive(Debug, Clone, Default)]
struct Session {
    /// Counted but not yet reported time (sub-second remainder).
    carry: Duration,
    /// Time elapsed while the game was missing; only counted if it comes back.
    pending: Duration,
    /// Consecutive polls without a process.
    missed: u32,
}

/// Turns successive "which games are running" snapshots into events.
pub(crate) struct Tracker {
    interval: Duration,
    sessions: HashMap<String, Session>,
}

impl Tracker {
    pub(crate) fn new(interval: Duration) -> Tracker {
        Tracker { interval, sessions: HashMap::new() }
    }

    /// Extra delay beyond the expected poll gap that is taken to mean the
    /// PC was suspended (sleep / hibernate) in between.
    fn suspend_slack(&self) -> Duration {
        (self.interval * 3).max(Duration::from_secs(10))
    }

    /// Advances by one poll.
    ///
    /// - `running`: tracked games that have a process now.
    /// - `tracked`: every game currently watched; sessions of other ids end at once.
    /// - `elapsed`: time since the previous poll.
    /// - `busy`: how long the previous poll itself took (scan + callbacks),
    ///   so a slow callback is not mistaken for the PC sleeping.
    pub(crate) fn step(
        &mut self,
        running: &HashSet<String>,
        tracked: &HashSet<String>,
        elapsed: Duration,
        busy: Duration,
    ) -> Vec<MonitorEvent> {
        let expected = self.interval.max(busy);
        let counted = if elapsed > expected + self.suspend_slack() { Duration::ZERO } else { elapsed };

        let mut events = Vec::new();
        let mut ids: Vec<String> = self.sessions.keys().cloned().collect();
        ids.sort();
        for id in ids {
            if !tracked.contains(&id) {
                self.sessions.remove(&id);
                events.push(MonitorEvent::Stopped { id });
                continue;
            }
            let session = self.sessions.get_mut(&id).expect("listed above");
            if running.contains(&id) {
                let total = session.carry + session.pending + counted;
                let secs = total.as_secs();
                session.carry = total - Duration::from_secs(secs);
                session.pending = Duration::ZERO;
                session.missed = 0;
                events.push(MonitorEvent::Tick { id, secs });
            } else {
                session.missed += 1;
                session.pending += counted;
                if session.missed >= GRACE_POLLS {
                    // The grace period (and any sub-second remainder) is not playtime.
                    self.sessions.remove(&id);
                    events.push(MonitorEvent::Stopped { id });
                }
            }
        }

        let mut started: Vec<&String> = running.iter().filter(|id| !self.sessions.contains_key(*id)).collect();
        started.sort();
        for id in started {
            if tracked.contains(id) {
                self.sessions.insert(id.clone(), Session::default());
                events.push(MonitorEvent::Started { id: id.clone() });
            }
        }
        events
    }

    /// Games currently in a session (including ones inside the grace period).
    pub(crate) fn running_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.sessions.keys().cloned().collect();
        ids.sort();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, dir: Option<&str>, exe: Option<&str>) -> Tracked {
        Tracked { id: id.into(), install_dir: dir.map(PathBuf::from), exe_path: exe.map(PathBuf::from) }
    }

    fn proc_(name: &str, exe: Option<&str>) -> ProcessInfo {
        ProcessInfo { pid: 1, name: name.into(), exe_path: exe.map(PathBuf::from) }
    }

    fn set(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|s| s.to_string()).collect()
    }

    // ---- matching ----

    #[test]
    fn matches_inside_install_dir_case_insensitively() {
        let games = [game("foo", Some("D:\\Games\\Foo"), None)];
        let procs = [proc_("foo.exe", Some("d:\\GAMES\\foo\\bin\\x64\\Foo.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["foo"]));
    }

    #[test]
    fn prefix_that_is_not_a_component_does_not_match() {
        let games = [game("foo", Some("D:\\Games\\Foo"), None)];
        let procs = [proc_("bar.exe", Some("D:\\Games\\FooBar\\bar.exe"))];
        assert!(match_running(&games, &procs).is_empty());
        // Nor does the directory itself, or a file next to it.
        let procs = [proc_("Foo", Some("D:\\Games\\Foo"))];
        assert!(match_running(&games, &procs).is_empty());
    }

    #[test]
    fn trailing_separators_and_forward_slashes_are_normalised() {
        let games = [game("foo", Some("D:/Games/Foo/"), None)];
        let procs = [proc_("foo.exe", Some("\\\\?\\D:\\Games\\Foo\\foo.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["foo"]));
    }

    #[test]
    fn nested_install_dirs_longest_wins() {
        let games = [
            game("outer", Some("D:\\Games\\Collection"), None),
            game("inner", Some("D:\\Games\\Collection\\Episode2"), None),
        ];
        let procs = [proc_("ep2.exe", Some("D:\\Games\\Collection\\Episode2\\ep2.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["inner"]));
        let procs = [proc_("menu.exe", Some("D:\\Games\\Collection\\menu.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["outer"]));
    }

    #[test]
    fn exact_exe_match() {
        let games = [game("a", None, Some("C:\\Tools\\Game\\run.exe"))];
        assert_eq!(match_running(&games, &[proc_("run.exe", Some("c:\\tools\\game\\RUN.EXE"))]), set(&["a"]));
        assert!(match_running(&games, &[proc_("other.exe", Some("C:\\Tools\\Game\\other.exe"))]).is_empty());
    }

    #[test]
    fn exact_exe_beats_a_broader_install_dir() {
        let games = [game("dir", Some("D:\\Games\\Pack"), None), game("exe", None, Some("D:\\Games\\Pack\\b\\b.exe"))];
        let procs = [proc_("b.exe", Some("D:\\Games\\Pack\\b\\b.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["exe"]));
    }

    #[test]
    fn helpers_are_ignored() {
        let games = [game("foo", Some("D:\\Games\\Foo"), Some("D:\\Games\\Foo\\Foo.exe"))];
        for helper in [
            "UnityCrashHandler64.exe",
            "CrashReportClient.exe",
            "BsSndRpt64.exe",
            "vc_redist.x64.exe",
            "DXSETUP.exe",
            "UE4PrereqSetup_x64.exe",
            "EasyAntiCheat_Setup.exe",
            "unins000.exe",
            "Uninstall.exe",
            "crashpad_handler.exe",
            "MyGameCrashHandler.exe",
        ] {
            let path = format!("D:\\Games\\Foo\\sub\\{helper}");
            let procs = [proc_(helper, Some(&path))];
            assert!(match_running(&games, &procs).is_empty(), "{helper} should be ignored");
        }
        assert!(!is_helper("Foo.exe"));
        assert!(!is_helper("Launcher.exe"));
        assert!(!is_helper("Sunset.exe"));
    }

    #[test]
    fn exact_exe_match_is_never_filtered_as_helper() {
        let games = [game("odd", None, Some("D:\\Games\\Odd\\setup.exe"))];
        let procs = [proc_("setup.exe", Some("D:\\Games\\Odd\\setup.exe"))];
        assert_eq!(match_running(&games, &procs), set(&["odd"]));
    }

    #[test]
    fn name_fallback_when_exe_path_unreadable() {
        let games = [game("ac", Some("D:\\Games\\AC"), Some("D:\\Games\\AC\\Protected.exe"))];
        assert_eq!(match_running(&games, &[proc_("protected.EXE", None)]), set(&["ac"]));
        assert!(match_running(&games, &[proc_("other.exe", None)]).is_empty());
        // A readable path elsewhere with the same name does not count.
        assert!(match_running(&games, &[proc_("Protected.exe", Some("C:\\Else\\Protected.exe"))]).is_empty());
    }

    #[test]
    fn ambiguous_name_fallback_matches_nothing() {
        let games = [
            game("a", None, Some("D:\\A\\Game.exe")),
            game("b", None, Some("D:\\B\\Game.exe")),
        ];
        assert!(match_running(&games, &[proc_("Game.exe", None)]).is_empty());
    }

    #[test]
    fn overly_broad_install_dirs_are_ignored() {
        let games = [
            game("root", Some("C:\\"), None),
            game("sys", Some("C:\\Windows\\System32"), None),
            game("pf", Some("C:\\Program Files"), None),
        ];
        let procs = [
            proc_("svchost.exe", Some("C:\\Windows\\System32\\svchost.exe")),
            proc_("app.exe", Some("C:\\Program Files\\App\\app.exe")),
        ];
        assert!(match_running(&games, &procs).is_empty());
    }

    #[test]
    fn components_normalise() {
        assert_eq!(components(Path::new("C:\\A\\.\\b\\..\\C\\")), vec!["c:", "a", "c"]);
        assert_eq!(components(Path::new("\\\\?\\UNC\\srv\\share\\x")), vec!["srv", "share", "x"]);
    }

    // ---- state machine ----

    const I: Duration = Duration::from_secs(5);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn ticks(events: &[MonitorEvent]) -> u64 {
        events.iter().map(|e| if let MonitorEvent::Tick { secs, .. } = e { *secs } else { 0 }).sum()
    }

    fn started(id: &str) -> MonitorEvent {
        MonitorEvent::Started { id: id.into() }
    }
    fn tick(id: &str, secs: u64) -> MonitorEvent {
        MonitorEvent::Tick { id: id.into(), secs }
    }
    fn stopped(id: &str) -> MonitorEvent {
        MonitorEvent::Stopped { id: id.into() }
    }

    #[test]
    fn start_tick_stop_with_grace() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(I);
        assert_eq!(t.step(&set(&[]), &tracked, Duration::ZERO, Duration::ZERO), vec![]);
        assert_eq!(t.step(&set(&["g"]), &tracked, I, ms(1)), vec![started("g")]);
        assert_eq!(t.running_ids(), vec!["g".to_string()]);
        assert_eq!(t.step(&set(&["g"]), &tracked, I, ms(1)), vec![tick("g", 5)]);
        assert_eq!(t.step(&set(&["g"]), &tracked, I, ms(1)), vec![tick("g", 5)]);
        // First miss: still considered running, nothing reported.
        assert_eq!(t.step(&set(&[]), &tracked, I, ms(1)), vec![]);
        assert_eq!(t.running_ids(), vec!["g".to_string()]);
        // Second consecutive miss: stopped, grace time not counted.
        assert_eq!(t.step(&set(&[]), &tracked, I, ms(1)), vec![stopped("g")]);
        assert!(t.running_ids().is_empty());
    }

    #[test]
    fn brief_absence_does_not_split_a_session() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(I);
        t.step(&set(&["g"]), &tracked, Duration::ZERO, Duration::ZERO);
        assert_eq!(t.step(&set(&[]), &tracked, I, ms(1)), vec![]);
        // Launcher handed over to the game: the session continues and the
        // gap is counted, because the session never ended.
        assert_eq!(t.step(&set(&["g"]), &tracked, I, ms(1)), vec![tick("g", 10)]);
    }

    #[test]
    fn sub_second_remainders_are_carried() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(ms(700));
        t.step(&set(&["g"]), &tracked, Duration::ZERO, Duration::ZERO);
        let mut total = 0;
        for _ in 0..100 {
            let ev = t.step(&set(&["g"]), &tracked, ms(700), ms(1));
            assert_eq!(ev.len(), 1);
            total += ticks(&ev);
        }
        assert_eq!(total, 70);
    }

    #[test]
    fn suspend_gap_is_not_counted() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(I);
        t.step(&set(&["g"]), &tracked, Duration::ZERO, Duration::ZERO);
        assert_eq!(ticks(&t.step(&set(&["g"]), &tracked, I, ms(1))), 5);
        // Eight hours asleep: the session continues but the gap is dropped.
        assert_eq!(t.step(&set(&["g"]), &tracked, Duration::from_secs(8 * 3600), ms(1)), vec![tick("g", 0)]);
        assert_eq!(ticks(&t.step(&set(&["g"]), &tracked, I, ms(1))), 5);
    }

    #[test]
    fn slow_callback_is_not_mistaken_for_suspend() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(I);
        t.step(&set(&["g"]), &tracked, Duration::ZERO, Duration::ZERO);
        // The previous poll's callback took 60 s, so the gap was 60 s of real time.
        let ev = t.step(&set(&["g"]), &tracked, Duration::from_secs(60), Duration::from_secs(60));
        assert_eq!(ev, vec![tick("g", 60)]);
        // Moderate jitter is still counted.
        let ev = t.step(&set(&["g"]), &tracked, Duration::from_secs(9), ms(1));
        assert_eq!(ev, vec![tick("g", 9)]);
    }

    #[test]
    fn untracking_a_running_game_stops_it_immediately() {
        let mut t = Tracker::new(I);
        t.step(&set(&["a", "b"]), &set(&["a", "b"]), Duration::ZERO, Duration::ZERO);
        let ev = t.step(&set(&["b"]), &set(&["b"]), I, ms(1));
        assert_eq!(ev, vec![stopped("a"), tick("b", 5)]);
        assert_eq!(t.running_ids(), vec!["b".to_string()]);
    }

    #[test]
    fn untracked_ids_never_start() {
        let mut t = Tracker::new(I);
        assert!(t.step(&set(&["x"]), &set(&[]), Duration::ZERO, Duration::ZERO).is_empty());
        assert!(t.running_ids().is_empty());
    }

    #[test]
    fn several_games_are_independent() {
        let tracked = set(&["a", "b"]);
        let mut t = Tracker::new(I);
        assert_eq!(t.step(&set(&["a"]), &tracked, Duration::ZERO, Duration::ZERO), vec![started("a")]);
        assert_eq!(t.step(&set(&["a", "b"]), &tracked, I, ms(1)), vec![tick("a", 5), started("b")]);
        assert_eq!(t.step(&set(&["b"]), &tracked, I, ms(1)), vec![tick("b", 5)]);
        assert_eq!(t.step(&set(&["b"]), &tracked, I, ms(1)), vec![stopped("a"), tick("b", 5)]);
    }

    #[test]
    fn restart_after_stop_is_a_new_session() {
        let tracked = set(&["g"]);
        let mut t = Tracker::new(ms(500));
        t.step(&set(&["g"]), &tracked, Duration::ZERO, Duration::ZERO);
        assert_eq!(t.step(&set(&["g"]), &tracked, ms(500), ms(1)), vec![tick("g", 0)]);
        t.step(&set(&[]), &tracked, ms(500), ms(1));
        assert_eq!(t.step(&set(&[]), &tracked, ms(500), ms(1)), vec![stopped("g")]);
        // The 0.5 s remainder of the old session is dropped.
        assert_eq!(t.step(&set(&["g"]), &tracked, ms(500), ms(1)), vec![started("g")]);
        assert_eq!(t.step(&set(&["g"]), &tracked, ms(500), ms(1)), vec![tick("g", 0)]);
    }

    #[test]
    fn monitor_handle_drop_ends_thread_and_set_tracked_works() {
        let (tx, rx) = mpsc::channel();
        let m = Monitor::spawn(ms(20), move |e| {
            let _ = tx.send(e);
        });
        let m2 = m.clone();
        m2.set_tracked(vec![game("nothing", None, Some("Z:\\no\\such\\thing.exe"))]);
        std::thread::sleep(ms(100));
        assert!(m.running().is_empty());
        drop(m);
        drop(m2);
        // The thread drops the event sender when it exits.
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match rx.recv_timeout(ms(50)) {
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => assert!(Instant::now() < deadline, "monitor thread did not exit"),
            }
        }
    }
}
