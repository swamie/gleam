//! Starting games: protocol URLs and executables, always run in place through
//! the OS shell. Nothing here writes to disk.

use super::RuntimeError;
use gleam_core::LaunchSpec;
use std::path::Path;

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
