//! Starting games: protocol URLs and executables, always run in place through
//! the OS shell. Nothing here writes to disk.

use super::RuntimeError;
use crate::{clients, procs};
use gleam_core::{LaunchSpec, Source};
use std::path::Path;
use std::time::{Duration, Instant};

/// Opens a URL with the OS shell or starts an executable in place
/// (detached; Gleam does not wait for it).
///
/// Executables go through `ShellExecuteExW`, so targets that need elevation
/// get a UAC prompt, and `.lnk` / `.bat` / `.cmd` files work too. The working
/// directory is `cwd`, or the executable's folder when `cwd` is `None`
/// (for a `.lnk` the shortcut's own working directory is kept).
pub fn run(spec: &LaunchSpec) -> Result<(), RuntimeError> {
    match spec {
        LaunchSpec::Url { url } => {
            let url = url.trim();
            validate_url(url)?;
            sys::open_url(url)
        }
        LaunchSpec::Exe { path, args, cwd } => {
            if !path.is_file() {
                return Err(RuntimeError::Other(format!("{} does not exist", path.display())));
            }
            let kind = TargetKind::of(path);
            let dir = match cwd {
                Some(dir) => {
                    if !dir.is_dir() {
                        return Err(RuntimeError::Other(format!(
                            "the working folder {} does not exist",
                            dir.display()
                        )));
                    }
                    Some(dir.clone())
                }
                // A shortcut carries its own working directory; let it win.
                None if kind == TargetKind::Shortcut => None,
                None => path.parent().filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf),
            };
            let params = join_args(args, kind == TargetKind::Batch)?;
            sys::start(path, args, &params, dir.as_deref())
        }
    }
}

/// Progress reports from [`start_game`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchNote {
    /// The store client was not running and is being started first.
    StartingClient,
    /// The client is up but the game has not appeared yet; it is most likely
    /// waiting for the user (a sign-in, an update, a prompt).
    WaitingForClient,
    /// The client was opened on the game's page, but it will not start the
    /// game for another program: the user has to press Play in the client.
    PressPlayInClient,
}

/// How long the Riot Client gets to start a game by itself before Gleam
/// tells the user to press Play there.
const RIOT_AUTO_LAUNCH_WAIT: Duration = Duration::from_secs(20);

/// Starts a game and, for store clients that need it, sees the launch through.
///
/// Most launches are a single [`run`]. Two clients need more care:
///
/// - **Battle.net** ignores `--exec="launch …"` unless it is already running
///   and loaded, so it is started first and given time to come up.
///   The launch command is sent again at growing intervals until
///   `game_running` reports the game, the client is closed, or about four
///   minutes have passed.
/// - **Riot Client**: Riot has switched off starting a game from a
///   `--launch-product` request (its log reports the server-side flag
///   `autoLaunch.disabled`). The request still opens the client on the
///   game's page, so it is sent once; if the game has not started shortly
///   after, the caller is told the user must press Play there. Sending it
///   again would only pull the client's window to the front.
///
/// This call can block for minutes, so run it off the UI thread. `note` is
/// called from the same thread.
pub fn start_game(
    source: Source,
    spec: &LaunchSpec,
    game_running: &dyn Fn() -> bool,
    note: &dyn Fn(LaunchNote),
) -> Result<(), RuntimeError> {
    let secs = |list: &[u64]| list.iter().map(|s| Duration::from_secs(*s)).collect::<Vec<_>>();
    match (source, spec) {
        (Source::BattleNet, LaunchSpec::Exe { path, args, .. }) if is_named(path, "battle.net.exe") && !args.is_empty() => {
            if clients::running_pids(Source::BattleNet).is_empty() {
                note(LaunchNote::StartingClient);
                run(&LaunchSpec::Exe { path: path.clone(), args: Vec::new(), cwd: None })?;
                // Loaded once its window is up. A client set to start in the
                // tray never shows one, so settle for "running" after a while.
                wait_until(Duration::from_secs(45), || {
                    procs::has_visible_window(&clients::running_pids(Source::BattleNet))
                });
                if clients::running_pids(Source::BattleNet).is_empty() {
                    return Err(RuntimeError::Other("Battle.net did not start".into()));
                }
                std::thread::sleep(Duration::from_secs(5));
            }
            send_until_running(
                &|| run(spec),
                game_running,
                &|| !clients::running_pids(Source::BattleNet).is_empty(),
                note,
                &secs(&[20, 20, 30, 30, 40, 40, 40]),
                "Battle.net",
            )
        }
        (Source::Riot, LaunchSpec::Exe { path, args, .. })
            if is_named(path, "riotclientservices.exe") && args.iter().any(|a| a.starts_with("--launch-product")) =>
        {
            send_once_then_hand_over(&|| run(spec), game_running, note, RIOT_AUTO_LAUNCH_WAIT)
        }
        _ => run(spec),
    }
}

/// How to ask a game's launcher to update it WITHOUT starting it, for the
/// launchers where Gleam knows a way. `None` means the launcher only
/// updates a game as part of starting it.
///
/// - **Steam**: `steam://validate/<appid>`. Steam has no "update" link, but
///   asking it to validate an installed game makes it check the files and
///   then download and apply the pending update, with no click in Steam and
///   without starting the game (verified against Steam's content log).
/// - **Battle.net**: `battlenet://<CODE>` opens the client on the game's
///   page, where its own Update button is. The code is the one already used
///   to launch the game (`--exec=launch <CODE>`).
pub fn update_request(source: Source, source_id: &str, launch: &LaunchSpec) -> Option<LaunchSpec> {
    match source {
        Source::Steam => {
            let app_id: u32 = source_id.trim().parse().ok()?;
            Some(LaunchSpec::Url { url: format!("steam://validate/{app_id}") })
        }
        Source::BattleNet => {
            let LaunchSpec::Exe { args, .. } = launch else { return None };
            let code = args.iter().find_map(|a| a.strip_prefix("--exec=launch "))?.trim();
            let ok = !code.is_empty() && code.len() <= 16 && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            ok.then(|| LaunchSpec::Url { url: format!("battlenet://{code}") })
        }
        _ => None,
    }
}

fn is_named(path: &Path, file_name: &str) -> bool {
    path.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(file_name))
}

/// Polls `done` until it is true or `timeout` passes.
fn wait_until(timeout: Duration, done: impl Fn() -> bool) -> bool {
    let step = Duration::from_millis(500).min(timeout / 4).max(Duration::from_millis(1));
    let end = Instant::now() + timeout;
    loop {
        if done() {
            return true;
        }
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(step);
    }
}

/// Sends a launch command once. If the game has not appeared after `wait`,
/// the rest is up to the user: report that and return successfully.
fn send_once_then_hand_over(
    send: &dyn Fn() -> Result<(), RuntimeError>,
    game_running: &dyn Fn() -> bool,
    note: &dyn Fn(LaunchNote),
    wait: Duration,
) -> Result<(), RuntimeError> {
    if game_running() {
        return Ok(());
    }
    send()?;
    if !wait_until(wait, game_running) {
        note(LaunchNote::PressPlayInClient);
    }
    Ok(())
}

/// Sends a launch command, waits, and sends it again until the game shows up.
/// `waits[n]` is how long to wait after the n-th send.
fn send_until_running(
    send: &dyn Fn() -> Result<(), RuntimeError>,
    game_running: &dyn Fn() -> bool,
    client_running: &dyn Fn() -> bool,
    note: &dyn Fn(LaunchNote),
    waits: &[Duration],
    client: &str,
) -> Result<(), RuntimeError> {
    for (attempt, wait) in waits.iter().enumerate() {
        if game_running() {
            return Ok(());
        }
        send()?;
        if wait_until(*wait, game_running) {
            return Ok(());
        }
        // The user closed the client: they changed their mind.
        if !client_running() {
            return Err(RuntimeError::Other(format!("{client} was closed before the game started")));
        }
        if attempt == 0 {
            note(LaunchNote::WaitingForClient);
        }
    }
    Err(RuntimeError::Other(format!(
        "{client} is open but the game did not start. Finish any sign-in or update there, then press Play again."
    )))
}

/// Opens `path` in the system file manager.
pub fn open_folder(path: &Path) -> Result<(), RuntimeError> {
    if !path.is_dir() {
        return Err(RuntimeError::Other(format!("{} is not a folder", path.display())));
    }
    sys::open_folder(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Program,
    Batch,
    Shortcut,
}

impl TargetKind {
    fn of(path: &Path) -> TargetKind {
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        match ext.as_deref() {
            Some("bat") | Some("cmd") => TargetKind::Batch,
            Some("lnk") => TargetKind::Shortcut,
            _ => TargetKind::Program,
        }
    }
}

/// Accepts `scheme:rest` where the scheme is at least two characters (so a
/// drive letter like `C:\` is never treated as a URL).
fn validate_url(url: &str) -> Result<(), RuntimeError> {
    let bad = || RuntimeError::Other(format!("\"{url}\" is not a valid launch URL"));
    let (scheme, rest) = url.split_once(':').ok_or_else(bad)?;
    let mut chars = scheme.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let rest_ok = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !first_ok || !rest_ok || scheme.len() < 2 || rest.is_empty() || url.chars().any(char::is_control) {
        return Err(bad());
    }
    Ok(())
}

/// Builds a command line from `args` following the rules of
/// `CommandLineToArgvW` / the MSVC runtime, so every program receives exactly
/// the strings in `args`.
///
/// `cmd.exe` (which runs `.bat` / `.cmd`) re-parses the line with different
/// rules; quoting protects `& | < > ^ ( )`, but `%`, `!`, `"` and line breaks
/// cannot be passed safely, so they are refused for batch files.
pub(crate) fn join_args(args: &[String], for_batch: bool) -> Result<String, RuntimeError> {
    let mut out = String::new();
    for arg in args {
        if arg.contains('\0') {
            return Err(RuntimeError::Other("a launch argument contains a NUL character".into()));
        }
        if for_batch && arg.chars().any(|c| matches!(c, '%' | '!' | '"' | '\r' | '\n')) {
            return Err(RuntimeError::Other(format!(
                "the argument {arg:?} cannot be passed safely to a batch file"
            )));
        }
        if !out.is_empty() {
            out.push(' ');
        }
        quote_arg(arg, for_batch, &mut out);
    }
    Ok(out)
}

fn quote_arg(arg: &str, for_batch: bool, out: &mut String) {
    let needs_quotes = arg.is_empty()
        || arg.chars().any(|c| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '"'))
        || (for_batch && arg.chars().any(|c| matches!(c, '&' | '|' | '<' | '>' | '^' | '(' | ')' | ',' | ';' | '=')));
    if !needs_quotes {
        out.push_str(arg);
        return;
    }
    if for_batch {
        // cmd.exe has no backslash escapes and `"` was refused above, so
        // plain quoting is exact (`%~1` strips the quotes again).
        out.push('"');
        out.push_str(arg);
        out.push('"');
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                // Backslashes before a quote are doubled, plus one for the quote.
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                backslashes = 0;
                out.push(c);
            }
        }
    }
    // Trailing backslashes are doubled so they don't escape the closing quote.
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
}

#[cfg(windows)]
mod sys {
    use crate::RuntimeError;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows::core::PCWSTR;
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn open_url(url: &str) -> Result<(), RuntimeError> {
        shell_execute(OsStr::new(url), "", None).map_err(|code| describe(code, Target::Url(url)))
    }

    pub fn start(path: &Path, _args: &[String], params: &str, dir: Option<&Path>) -> Result<(), RuntimeError> {
        shell_execute(path.as_os_str(), params, dir).map_err(|code| describe(code, Target::File(path)))
    }

    pub fn open_folder(path: &Path) -> Result<(), RuntimeError> {
        shell_execute(path.as_os_str(), "", None).map_err(|code| describe(code, Target::File(path)))
    }

    /// Runs `ShellExecuteExW("open", …)` on a fresh STA thread (the shell
    /// requires COM, and the caller's thread may already be initialised with
    /// another apartment model). Returns the Win32 error code on failure.
    fn shell_execute(file: &OsStr, params: &str, dir: Option<&Path>) -> Result<(), u32> {
        let file = wide(file);
        let params = wide(OsStr::new(params));
        let dir = dir.map(|d| wide(d.as_os_str()));
        let worker = std::thread::Builder::new().name("gleam-shell-execute".into()).spawn(move || {
            // SAFETY: plain Win32 calls; every pointer below points into
            // vectors that outlive the call.
            unsafe {
                let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                let verb = wide(OsStr::new("open"));
                let mut info = SHELLEXECUTEINFOW {
                    cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                    // NOASYNC: finish before this thread exits.
                    // FLAG_NO_UI: report errors to us instead of showing dialogs.
                    fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
                    lpVerb: PCWSTR(verb.as_ptr()),
                    lpFile: PCWSTR(file.as_ptr()),
                    lpParameters: if params.len() > 1 { PCWSTR(params.as_ptr()) } else { PCWSTR::null() },
                    lpDirectory: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
                    nShow: SW_SHOWNORMAL.0,
                    ..Default::default()
                };
                let result = ShellExecuteExW(&mut info);
                if com.is_ok() {
                    CoUninitialize();
                }
                result.map_err(|e| win32_code(e.code().0))
            }
        });
        match worker {
            Ok(handle) => handle.join().unwrap_or(Err(0)),
            Err(_) => Err(0),
        }
    }

    /// Extracts the Win32 error from an HRESULT_FROM_WIN32 value.
    fn win32_code(hr: i32) -> u32 {
        let hr = hr as u32;
        if hr & 0xFFFF_0000 == 0x8007_0000 {
            hr & 0xFFFF
        } else {
            hr
        }
    }

    enum Target<'a> {
        Url(&'a str),
        File(&'a Path),
    }

    fn describe(code: u32, target: Target<'_>) -> RuntimeError {
        let what = match &target {
            Target::Url(u) => u.to_string(),
            Target::File(p) => p.display().to_string(),
        };
        let msg = match code {
            2 | 3 => format!("{what} was not found"),
            5 => format!("access to {what} was denied"),
            1223 => "the administrator prompt was cancelled".to_string(),
            740 => format!("{what} needs administrator rights"),
            193 | 216 | 191 => format!("{what} is not a Windows program that can run on this PC"),
            1155 | 1156 => match target {
                Target::Url(u) => {
                    let scheme = u.split(':').next().unwrap_or(u);
                    format!("no app is registered to open \"{scheme}:\" links; is its launcher installed?")
                }
                Target::File(_) => format!("Windows does not know how to open {what}"),
            },
            0 => format!("Windows could not open {what}"),
            _ => {
                let text = windows::core::Error::from_hresult(windows::core::HRESULT::from_win32(code)).message();
                let text = text.trim().trim_end_matches('.');
                if text.is_empty() {
                    format!("Windows could not open {what} (error {code})")
                } else {
                    format!("Windows could not open {what}: {text} (error {code})")
                }
            }
        };
        RuntimeError::Other(msg)
    }
}

#[cfg(not(windows))]
mod sys {
    use crate::RuntimeError;
    use std::path::Path;
    use std::process::{Command, Stdio};

    fn opener() -> &'static str {
        if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        }
    }

    fn spawn(mut cmd: Command) -> Result<(), RuntimeError> {
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        cmd.spawn().map(|_| ()).map_err(RuntimeError::from)
    }

    pub fn open_url(url: &str) -> Result<(), RuntimeError> {
        let mut cmd = Command::new(opener());
        cmd.arg(url);
        spawn(cmd)
    }

    pub fn start(path: &Path, args: &[String], _params: &str, dir: Option<&Path>) -> Result<(), RuntimeError> {
        // Off Windows the arguments are passed as a vector; `_params` is the
        // Windows command line and only used there.
        let mut cmd = Command::new(path);
        cmd.args(args);
        if let Some(dir) = dir {
            cmd.current_dir(dir);
        }
        spawn(cmd)
    }

    pub fn open_folder(path: &Path) -> Result<(), RuntimeError> {
        let mut cmd = Command::new(opener());
        cmd.arg(path);
        spawn(cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn join(args: &[&str]) -> String {
        join_args(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), false).unwrap()
    }

    #[test]
    fn quoting_follows_windows_rules() {
        assert_eq!(join(&[]), "");
        assert_eq!(join(&["-windowed", "-w", "1920"]), "-windowed -w 1920");
        assert_eq!(join(&[""]), "\"\"");
        assert_eq!(join(&["a b"]), "\"a b\"");
        assert_eq!(join(&["C:\\Program Files\\"]), "\"C:\\Program Files\\\\\"");
        assert_eq!(join(&["say \"hi\""]), "\"say \\\"hi\\\"\"");
        assert_eq!(join(&["a\\\\\"b"]), "\"a\\\\\\\\\\\"b\"");
        // Backslashes not followed by a quote stay literal.
        assert_eq!(join(&["C:\\dir\\file.txt"]), "C:\\dir\\file.txt");
        assert_eq!(join(&["-name=a b", "x"]), "\"-name=a b\" x");
    }

    #[test]
    fn batch_arguments_are_restricted() {
        let ok = join_args(&["a&b".to_string()], true).unwrap();
        assert_eq!(ok, "\"a&b\"");
        let dir = join_args(&["C:\\Program Files\\".to_string(), "x\\y".to_string()], true).unwrap();
        assert_eq!(dir, "\"C:\\Program Files\\\" x\\y");
        assert!(join_args(&["100%".to_string()], true).is_err());
        assert!(join_args(&["a\"b".to_string()], true).is_err());
        assert!(join_args(&["a\0".to_string()], false).is_err());
    }

    #[test]
    fn url_validation() {
        assert!(validate_url("steam://rungameid/588650").is_ok());
        assert!(validate_url("com.epicgames.launcher://apps/Fortnite?action=launch&silent=true").is_ok());
        assert!(validate_url("battlenet://WoW").is_ok());
        assert!(validate_url("C:\\Windows\\notepad.exe").is_err());
        assert!(validate_url("").is_err());
        assert!(validate_url("steam:").is_err());
        assert!(validate_url("1steam://x").is_err());
        assert!(validate_url("no scheme here").is_err());
    }

    #[test]
    fn launch_is_resent_until_the_game_appears() {
        use std::cell::Cell;
        let sends = Cell::new(0);
        let notes = Cell::new(0);
        let ms = Duration::from_millis;
        // The game shows up only after the third send.
        let result = send_until_running(
            &|| {
                sends.set(sends.get() + 1);
                Ok(())
            },
            &|| sends.get() >= 3,
            &|| true,
            &|_| notes.set(notes.get() + 1),
            &[ms(5), ms(5), ms(5), ms(5)],
            "Client",
        );
        assert!(result.is_ok());
        assert_eq!(sends.get(), 3);
        assert_eq!(notes.get(), 1, "the waiting note is sent once");
    }

    #[test]
    fn launch_gives_up_when_the_client_is_closed_or_time_runs_out() {
        use std::cell::Cell;
        let ms = Duration::from_millis;
        let sends = Cell::new(0);
        let count = || {
            sends.set(sends.get() + 1);
            Ok(())
        };
        let closed = send_until_running(&count, &|| false, &|| false, &|_| {}, &[ms(5), ms(5)], "Battle.net");
        assert!(closed.unwrap_err().to_string().contains("was closed"));
        assert_eq!(sends.get(), 1);

        sends.set(0);
        let timed_out = send_until_running(&count, &|| false, &|| true, &|_| {}, &[ms(5), ms(5)], "Battle.net");
        assert!(timed_out.unwrap_err().to_string().contains("did not start"));
        assert_eq!(sends.get(), 2);

        // Already running: nothing is sent at all.
        sends.set(0);
        assert!(send_until_running(&count, &|| true, &|| true, &|_| {}, &[ms(5)], "x").is_ok());
        assert_eq!(sends.get(), 0);
    }

    #[test]
    fn a_client_that_will_not_auto_launch_is_asked_once_then_handed_to_the_user() {
        use std::cell::Cell;
        let ms = Duration::from_millis;
        let sends = Cell::new(0);
        let notes = Cell::new(0);
        let send = || {
            sends.set(sends.get() + 1);
            Ok(())
        };
        let note = |n| {
            assert_eq!(n, LaunchNote::PressPlayInClient);
            notes.set(notes.get() + 1);
        };
        // The game never starts by itself: one send, one note, and no error.
        assert!(send_once_then_hand_over(&send, &|| false, &note, ms(10)).is_ok());
        assert_eq!((sends.get(), notes.get()), (1, 1));

        // It does start by itself (should Riot switch auto-launch back on): no note.
        sends.set(0);
        notes.set(0);
        assert!(send_once_then_hand_over(&send, &|| sends.get() >= 1, &note, ms(50)).is_ok());
        assert_eq!((sends.get(), notes.get()), (1, 0));

        // Already running: nothing is sent.
        sends.set(0);
        assert!(send_once_then_hand_over(&send, &|| true, &note, ms(10)).is_ok());
        assert_eq!(sends.get(), 0);
    }

    #[test]
    fn update_requests_exist_only_where_a_launcher_can_be_asked() {
        let url = |u: &str| LaunchSpec::Url { url: u.into() };
        let steam = url("steam://rungameid/3478870");
        assert_eq!(update_request(Source::Steam, "3478870", &steam), Some(url("steam://validate/3478870")));
        // The id must be a plain app id: nothing else may reach the link.
        assert_eq!(update_request(Source::Steam, "3478870/../x", &steam), None);
        assert_eq!(update_request(Source::Steam, "", &steam), None);

        let bnet = |arg: &str| LaunchSpec::Exe { path: PathBuf::from(r"C:\Battle.net\Battle.net.exe"), args: vec![arg.into()], cwd: None };
        assert_eq!(update_request(Source::BattleNet, "zeus", &bnet("--exec=launch ZEUS")), Some(url("battlenet://ZEUS")));
        // A game launched by its own exe (unknown product code) has no update link.
        assert_eq!(update_request(Source::BattleNet, "x", &bnet("-launch")), None);
        assert_eq!(update_request(Source::BattleNet, "x", &bnet("--exec=launch a&b")), None);
        assert_eq!(update_request(Source::BattleNet, "x", &url("battlenet://Pro")), None);

        // Launchers that only update on start.
        for source in [Source::Epic, Source::Riot, Source::Ubisoft, Source::Gog, Source::Rockstar, Source::Xbox, Source::Standalone] {
            assert_eq!(update_request(source, "1", &steam), None, "{source:?}");
        }
    }

    #[test]
    fn plain_sources_launch_once() {
        // A launch for a source without special handling is a single `run`,
        // so an invalid URL fails immediately instead of retrying.
        let spec = LaunchSpec::Url { url: "not a url".into() };
        assert!(start_game(Source::Steam, &spec, &|| false, &|_| {}).is_err());
    }

    #[test]
    fn target_kinds() {
        assert_eq!(TargetKind::of(Path::new("C:\\a\\run.BAT")), TargetKind::Batch);
        assert_eq!(TargetKind::of(Path::new("C:\\a\\run.cmd")), TargetKind::Batch);
        assert_eq!(TargetKind::of(Path::new("C:\\a\\Game.lnk")), TargetKind::Shortcut);
        assert_eq!(TargetKind::of(Path::new("C:\\a\\Game.exe")), TargetKind::Program);
    }

    #[test]
    fn missing_files_are_reported() {
        let spec = LaunchSpec::Exe { path: PathBuf::from("Z:\\definitely\\not\\here.exe"), args: vec![], cwd: None };
        let err = run(&spec).unwrap_err().to_string();
        assert!(err.contains("does not exist"), "{err}");
        assert!(open_folder(Path::new("Z:\\definitely\\not\\here")).is_err());
    }
}
