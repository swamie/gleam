//! Small shared helpers: command-line parsing, path normalisation, names.

use gleam_core::LaunchSpec;
use std::path::{Path, PathBuf};

/// Splits a Windows command line the way `CommandLineToArgvW` does for
/// arguments after the program name: whitespace separates, double quotes
/// group, `2n` backslashes before a quote become `n` and toggle quoting,
/// `2n+1` become `n` plus a literal quote, other backslashes are literal.
pub fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_arg = false;
    let mut quoted = false;
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                let mut n = 0;
                while i < chars.len() && chars[i] == '\\' {
                    n += 1;
                    i += 1;
                }
                in_arg = true;
                if i < chars.len() && chars[i] == '"' {
                    cur.extend(std::iter::repeat_n('\\', n / 2));
                    if n % 2 == 1 {
                        cur.push('"');
                        i += 1;
                    }
                } else {
                    cur.extend(std::iter::repeat_n('\\', n));
                }
                continue;
            }
            '"' => {
                in_arg = true;
                if quoted && chars.get(i + 1) == Some(&'"') {
                    // "" inside quotes is a literal quote.
                    cur.push('"');
                    i += 1;
                } else {
                    quoted = !quoted;
                }
            }
            c if (c == ' ' || c == '\t') && !quoted => {
                if in_arg {
                    args.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            c => {
                in_arg = true;
                cur.push(c);
            }
        }
        i += 1;
    }
    if in_arg {
        args.push(cur);
    }
    args
}

/// Splits a full command line (program + arguments) into the program path
/// and the remaining argument string. Handles quoted program paths and
/// unquoted paths containing spaces (up to the first `.exe`).
pub fn split_command(cmd: &str) -> Option<(String, String)> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return None;
    }
    if let Some(rest) = cmd.strip_prefix('"') {
        let end = rest.find('"')?;
        let prog = rest[..end].trim().to_string();
        if prog.is_empty() {
            return None;
        }
        return Some((prog, rest[end + 1..].trim().to_string()));
    }
    let lower = cmd.to_ascii_lowercase();
    // Unquoted: the program ends at the first ".exe" followed by whitespace,
    // a slash-switch or the end of the string.
    let mut search = 0;
    while let Some(idx) = lower[search..].find(".exe") {
        let end = search + idx + 4;
        let next = lower[end..].chars().next();
        if next.is_none() || next.is_some_and(|c| c.is_whitespace() || c == '/') {
            return Some((cmd[..end].to_string(), cmd[end..].trim().to_string()));
        }
        search = end;
    }
    // No .exe: fall back to first whitespace-separated token.
    match cmd.find(char::is_whitespace) {
        Some(i) => Some((cmd[..i].to_string(), cmd[i..].trim().to_string())),
        None => Some((cmd.to_string(), String::new())),
    }
}

fn system_root() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// Parses a registry `UninstallString` (or `QuietUninstallString`) into an
/// executable launch. `MsiExec.exe /I{GUID}` is turned into `/X{GUID}` so it
/// uninstalls instead of opening the repair dialog.
pub fn parse_uninstall_string(s: &str) -> Option<LaunchSpec> {
    let (prog, rest) = split_command(s)?;
    let mut args = split_args(&rest);
    let prog_name = Path::new(&prog)
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let path = if prog_name == "msiexec.exe" || prog_name == "msiexec" {
        for a in &mut args {
            let lower = a.to_ascii_lowercase();
            if let Some(guid) = lower.strip_prefix("/i").filter(|g| g.starts_with('{')) {
                *a = format!("/X{}", &a[a.len() - guid.len()..]);
            }
        }
        // Make msiexec absolute so it does not depend on PATH.
        if Path::new(&prog).is_absolute() {
            PathBuf::from(&prog)
        } else {
            system_root().join("System32").join("msiexec.exe")
        }
    } else {
        PathBuf::from(&prog)
    };
    Some(LaunchSpec::Exe { path, args, cwd: None })
}

/// `C:/foo/bar/` -> `C:\foo\bar` (Windows only changes the separators).
pub fn normalize_path(p: &str) -> PathBuf {
    let s = p.trim().trim_matches('"');
    #[cfg(windows)]
    let s = s.replace('/', "\\");
    #[cfg(not(windows))]
    let s = s.to_string();
    let trimmed = s.trim_end_matches(['\\', '/']);
    // Keep "C:\" as is rather than turning it into "C:".
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        return PathBuf::from(format!("{trimmed}\\"));
    }
    PathBuf::from(if trimmed.is_empty() { s.as_str() } else { trimmed })
}

/// Resolves the on-disk casing of an existing path (read-only), stripping
/// the `\\?\` verbatim prefix Windows adds. Falls back to the input.
pub fn real_path(p: &Path) -> PathBuf {
    match std::fs::canonicalize(p) {
        Ok(c) => {
            let s = c.to_string_lossy();
            if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
                PathBuf::from(format!(r"\\{rest}"))
            } else if let Some(rest) = s.strip_prefix(r"\\?\") {
                PathBuf::from(rest)
            } else {
                c
            }
        }
        Err(_) => p.to_path_buf(),
    }
}

/// Lower-cased comparison key for a path: separators unified, trailing
/// separators removed.
pub fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    s.trim_end_matches('\\').to_string()
}

/// Lower-case alphanumerics only: "Call of Duty® Black Ops" -> "callofdutyblackops".
pub fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Turns a folder or file name into a display name:
/// `Risk_of_Rain-2` -> `Risk of Rain 2`, `MyGame.v1.2` stays readable.
pub fn clean_name(raw: &str) -> String {
    let replaced: String = raw.chars().map(|c| if c == '_' || c == '.' { ' ' } else { c }).collect();
    let mut out = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    // Drop a trailing "-Win64-Shipping" style suffix.
    for suffix in ["-Win64-Shipping", "-WinGDK-Shipping", "-Shipping", " x64", " Win64"] {
        if out.len() > suffix.len() && out.to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()) {
            out.truncate(out.len() - suffix.len());
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        raw.to_string()
    } else {
        out
    }
}

pub fn file_name_lower(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_windows() {
        assert_eq!(split_args(r#"--lang=enUS --uid=zeus --displayname="Call of Duty""#), vec![
            "--lang=enUS",
            "--uid=zeus",
            "--displayname=Call of Duty"
        ]);
        assert_eq!(split_args(r#""a b" c"#), vec!["a b", "c"]);
        assert_eq!(split_args(r#"a\\\"b"#), vec![r#"a\"b"#]);
        assert_eq!(split_args(r"C:\path\x"), vec![r"C:\path\x"]);
        assert_eq!(split_args("  "), Vec::<String>::new());
        assert_eq!(split_args(r#""""#), vec![""]);
    }

    #[test]
    fn parses_quoted_uninstall_string() {
        let s = r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=prometheus --displayname="Overwatch""#;
        let LaunchSpec::Exe { path, args, cwd } = parse_uninstall_string(s).unwrap() else { panic!() };
        assert_eq!(path, PathBuf::from(r"C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe"));
        assert_eq!(args, vec!["--lang=enUS", "--uid=prometheus", "--displayname=Overwatch"]);
        assert_eq!(cwd, None);
    }

    #[test]
    fn parses_unquoted_uninstall_string_with_spaces() {
        let s = r"C:\Program Files\My Game\uninstall.exe /S";
        let LaunchSpec::Exe { path, args, .. } = parse_uninstall_string(s).unwrap() else { panic!() };
        assert_eq!(path, PathBuf::from(r"C:\Program Files\My Game\uninstall.exe"));
        assert_eq!(args, vec!["/S"]);
        let LaunchSpec::Exe { path, args, .. } = parse_uninstall_string(r"C:\Games\unins000.exe").unwrap() else { panic!() };
        assert_eq!(path, PathBuf::from(r"C:\Games\unins000.exe"));
        assert!(args.is_empty());
    }

    #[test]
    fn parses_msiexec() {
        let LaunchSpec::Exe { path, args, .. } =
            parse_uninstall_string("MsiExec.exe /I{7071F849-BABD-4184-9FED-0F63317BE2A3}").unwrap()
        else {
            panic!()
        };
        assert!(path.to_string_lossy().to_lowercase().ends_with("msiexec.exe"));
        assert!(path.is_absolute() || cfg!(not(windows)));
        assert_eq!(args, vec!["/X{7071F849-BABD-4184-9FED-0F63317BE2A3}"]);
        let LaunchSpec::Exe { args, .. } = parse_uninstall_string("MsiExec.exe /X{ABC}").unwrap() else { panic!() };
        assert_eq!(args, vec!["/X{ABC}"]);
        assert!(parse_uninstall_string("   ").is_none());
    }

    #[test]
    fn names() {
        assert_eq!(clean_name("Risk_of_Rain__2"), "Risk of Rain 2");
        assert_eq!(clean_name("Game-Win64-Shipping"), "Game");
        assert_eq!(squash("Call of Duty® Black-Ops"), "callofdutyblackops");
    }

    #[cfg(windows)]
    #[test]
    fn normalizes() {
        assert_eq!(normalize_path("C:/Riot Games/Riot Client/"), PathBuf::from(r"C:\Riot Games\Riot Client"));
        assert_eq!(normalize_path("D:/"), PathBuf::from(r"D:\"));
        assert_eq!(path_key(Path::new(r"E:/RIOT/Valorant\")), r"e:\riot\valorant");
    }
}
