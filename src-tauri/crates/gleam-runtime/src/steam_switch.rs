//! Switching which remembered account Steam signs in as.
//!
//! This is the ONE place where Gleam changes a launcher's own settings, and
//! it only happens when the user asks for an account switch. No password is
//! read, stored or typed: Steam already holds a remembered session for every
//! account that was signed in with "Remember me", and it picks which one to
//! use from two settings, which is all this module touches:
//!
//! - `config/loginusers.vdf`: the per-account `AutoLogin` flag (`MostRecent`
//!   and `AllowAutoLogin` in older Steam versions),
//! - registry `HKCU\Software\Valve\Steam\AutoLoginUser`.
//!
//! Steam must not be running while they change, so it is asked to shut down
//! first. Game files and everything else in Steam's folder are left alone.

use crate::launch;
use crate::procs;
use crate::RuntimeError;
use gleam_core::LaunchSpec;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long Steam gets to shut down cleanly.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(45);

/// Makes `steam_id` (sign-in name `login`) the account Steam signs in as the
/// next time it starts. If Steam is running it is shut down first; it is NOT
/// started again here (launching a `steam://` URL or `steam.exe` does that).
///
/// A copy of the original `loginusers.vdf` is kept in `backup_dir` (a folder
/// of Gleam's own).
pub fn switch_account(steam_dir: &Path, steam_id: &str, login: &str, backup_dir: &Path) -> Result<(), RuntimeError> {
    let users_file = steam_dir.join("config").join("loginusers.vdf");
    let original = std::fs::read_to_string(&users_file)
        .map_err(|e| RuntimeError::Other(format!("could not read Steam's account list: {e}")))?;
    // Work out the edit before touching anything, so an unknown account
    // fails without Steam having been closed.
    let edited = set_auto_login(&original, steam_id)
        .ok_or_else(|| RuntimeError::Other("Steam has no remembered sign-in for that account on this PC".into()))?;

    shut_down(steam_dir)?;

    std::fs::create_dir_all(backup_dir)?;
    std::fs::write(backup_dir.join("steam-loginusers.backup.vdf"), &original)?;
    if edited != original {
        // Write beside the original and swap, so Steam never sees half a file.
        let temp = users_file.with_extension("vdf.gleam-tmp");
        std::fs::write(&temp, &edited)?;
        if let Err(e) = std::fs::rename(&temp, &users_file) {
            let _ = std::fs::remove_file(&temp);
            return Err(RuntimeError::Other(format!("could not update Steam's account list: {e}")));
        }
    }
    sys::set_auto_login_user(login)
}

/// Asks Steam to exit and waits until it has.
pub fn shut_down(steam_dir: &Path) -> Result<(), RuntimeError> {
    if !steam_running() {
        return Ok(());
    }
    let exe = steam_dir.join("steam.exe");
    launch::run(&LaunchSpec::Exe { path: exe, args: vec!["-shutdown".into()], cwd: None })?;
    let deadline = Instant::now() + SHUTDOWN_TIMEOUT;
    while steam_running() {
        if Instant::now() >= deadline {
            return Err(RuntimeError::Other(
                "Steam did not close in time (a game or a download may still be running). Close Steam and try again.".into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // Steam writes its settings on the way out; give it a moment to finish.
    std::thread::sleep(Duration::from_millis(1500));
    Ok(())
}

pub fn steam_running() -> bool {
    procs::list().iter().any(|p| p.stem == "steam")
}

/// Returns `loginusers.vdf` with `steam_id` as the account to sign in as, or
/// `None` if that account is not in the file. Only the values of the
/// auto-login keys change; every other byte is preserved.
pub(crate) fn set_auto_login(vdf: &str, steam_id: &str) -> Option<String> {
    let mut out = String::with_capacity(vdf.len() + 16);
    let mut depth = 0usize;
    let mut current: Option<String> = None;
    let mut pending: Option<String> = None;
    let mut found = false;

    for line in vdf.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == "{" {
            depth += 1;
            if depth == 2 {
                current = pending.take();
                if current.as_deref() == Some(steam_id) {
                    found = true;
                }
            }
            out.push_str(line);
            continue;
        }
        if trimmed == "}" {
            if depth == 2 {
                current = None;
            }
            depth = depth.saturating_sub(1);
            out.push_str(line);
            continue;
        }
        let quoted = quoted_spans(line);
        match (depth, quoted.as_slice()) {
            // A lone quoted string at depth 1 names the account whose block follows.
            (1, [name]) => {
                pending = Some(line[name.clone()].to_string());
                out.push_str(line);
            }
            (2, [key, value]) => {
                let is_target = current.as_deref() == Some(steam_id);
                let replacement = match line[key.clone()].to_ascii_lowercase().as_str() {
                    "autologin" | "mostrecent" => Some(if is_target { "1" } else { "0" }),
                    "allowautologin" if is_target => Some("1"),
                    _ => None,
                };
                match replacement {
                    Some(new) => {
                        out.push_str(&line[..value.start]);
                        out.push_str(new);
                        out.push_str(&line[value.end..]);
                    }
                    None => out.push_str(line),
                }
            }
            _ => out.push_str(line),
        }
    }
    found.then_some(out)
}

/// Byte ranges of the contents of each `"…"` on a line (escapes honoured).
fn quoted_spans(line: &str) -> Vec<std::ops::Range<usize>> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            while j < bytes.len() && bytes[j] != b'"' {
                if bytes[j] == b'\\' {
                    j += 1;
                }
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            spans.push(start..j);
            i = j + 1;
        } else {
            i += 1;
        }
    }
    spans
}

#[cfg(windows)]
mod sys {
    use crate::RuntimeError;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    pub fn set_auto_login_user(login: &str) -> Result<(), RuntimeError> {
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(r"Software\Valve\Steam", KEY_SET_VALUE)
            .map_err(|e| RuntimeError::Other(format!("could not open Steam's settings: {e}")))?;
        key.set_value("AutoLoginUser", &login)
            .and_then(|_| key.set_value("RememberPassword", &1u32))
            .map_err(|e| RuntimeError::Other(format!("could not update Steam's settings: {e}")))
    }
}

#[cfg(not(windows))]
mod sys {
    use crate::RuntimeError;

    pub fn set_auto_login_user(_login: &str) -> Result<(), RuntimeError> {
        Err(RuntimeError::Other("switching Steam accounts is only supported on Windows".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_LAYOUT: &str = "\"users\"\r\n{\r\n\t\"76561190000000001\"\r\n\t{\r\n\t\t\"AccountName\"\t\t\"alpha\"\r\n\t\t\"PersonaName\"\t\t\"Alpha \\\"A\\\" One\"\r\n\t\t\"RememberPassword\"\t\t\"1\"\r\n\t\t\"AutoLogin\"\t\t\"1\"\r\n\t\t\"timestamp\"\t\t\"100\"\r\n\t}\r\n\t\"76561190000000002\"\r\n\t{\r\n\t\t\"AccountName\"\t\t\"beta\"\r\n\t\t\"RememberPassword\"\t\t\"1\"\r\n\t\t\"AutoLogin\"\t\t\"0\"\r\n\t\t\"timestamp\"\t\t\"90\"\r\n\t}\r\n}\r\n";

    #[test]
    fn new_layout_moves_the_auto_login_flag() {
        let out = set_auto_login(NEW_LAYOUT, "76561190000000002").unwrap();
        let expected = NEW_LAYOUT
            .replace("\"AutoLogin\"\t\t\"1\"", "\"AutoLogin\"\t\t\"X\"")
            .replace("\"AutoLogin\"\t\t\"0\"", "\"AutoLogin\"\t\t\"1\"")
            .replace("\"AutoLogin\"\t\t\"X\"", "\"AutoLogin\"\t\t\"0\"");
        assert_eq!(out, expected);
        // Everything except the two flags is byte-for-byte identical.
        assert_eq!(out.len(), NEW_LAYOUT.len());
        assert!(out.contains("\"PersonaName\"\t\t\"Alpha \\\"A\\\" One\""));
    }

    #[test]
    fn choosing_the_current_account_changes_nothing() {
        assert_eq!(set_auto_login(NEW_LAYOUT, "76561190000000001").unwrap(), NEW_LAYOUT);
    }

    #[test]
    fn unknown_account_is_refused() {
        assert!(set_auto_login(NEW_LAYOUT, "76561190000000009").is_none());
        assert!(set_auto_login("", "76561190000000001").is_none());
    }

    #[test]
    fn old_layout_sets_most_recent_and_allow_auto_login() {
        let old = "\"users\"\n{\n\t\"1\"\n\t{\n\t\t\"AccountName\"\t\t\"a\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t\t\"AllowAutoLogin\"\t\t\"1\"\n\t}\n\t\"2\"\n\t{\n\t\t\"AccountName\"\t\t\"b\"\n\t\t\"mostrecent\"\t\t\"0\"\n\t\t\"AllowAutoLogin\"\t\t\"0\"\n\t}\n}\n";
        let out = set_auto_login(old, "2").unwrap();
        assert!(out.contains("\"MostRecent\"\t\t\"0\""));
        assert!(out.contains("\"mostrecent\"\t\t\"1\""));
        // The target is allowed to auto-login; the other account's flag is left as it was.
        assert_eq!(out.matches("\"AllowAutoLogin\"\t\t\"1\"").count(), 2);
    }

    #[test]
    fn an_account_name_that_looks_like_a_key_is_not_edited() {
        // Values are only replaced for the auto-login keys, never matched by value.
        let tricky = "\"users\"\n{\n\t\"1\"\n\t{\n\t\t\"AccountName\"\t\t\"AutoLogin\"\n\t\t\"AutoLogin\"\t\t\"0\"\n\t}\n}\n";
        let out = set_auto_login(tricky, "1").unwrap();
        assert!(out.contains("\"AccountName\"\t\t\"AutoLogin\""));
        assert!(out.contains("\"AutoLogin\"\t\t\"1\""));
    }
}
