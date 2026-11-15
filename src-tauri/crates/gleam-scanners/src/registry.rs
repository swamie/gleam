//! Read-only registry access. Every key is opened with `KEY_READ`; nothing
//! here can write. On non-Windows targets everything returns `None`/empty.

/// One entry under `...\CurrentVersion\Uninstall`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UninstallEntry {
    pub key_name: String,
    pub display_name: Option<String>,
    pub install_location: Option<String>,
    pub uninstall_string: Option<String>,
    pub display_icon: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum Hive {
    LocalMachine,
    CurrentUser,
    ClassesRoot,
}

#[derive(Debug, Clone, Copy)]
pub enum View {
    /// The native 64-bit view.
    Wow64_64,
    /// The 32-bit (`WOW6432Node`) view.
    Wow64_32,
}

#[cfg(windows)]
mod imp {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;

    fn open(hive: Hive, path: &str, view: View) -> Option<RegKey> {
        let root = RegKey::predef(match hive {
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::ClassesRoot => HKEY_CLASSES_ROOT,
        });
        let flags = KEY_READ
            | match view {
                View::Wow64_64 => KEY_WOW64_64KEY,
                View::Wow64_32 => KEY_WOW64_32KEY,
            };
        root.open_subkey_with_flags(path, flags).ok()
    }

    fn string(key: &RegKey, name: &str) -> Option<String> {
        key.get_value::<String, _>(name).ok().map(|s| s.trim_end_matches('\0').to_string()).filter(|s| !s.trim().is_empty())
    }

    pub fn read_string(hive: Hive, path: &str, name: &str, view: View) -> Option<String> {
        string(&open(hive, path, view)?, name)
    }

    pub fn uninstall_entries() -> Vec<UninstallEntry> {
        const PATH: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
        let mut out = Vec::new();
        for (hive, view) in [
            (Hive::LocalMachine, View::Wow64_64),
            (Hive::LocalMachine, View::Wow64_32),
            (Hive::CurrentUser, View::Wow64_64),
        ] {
            let Some(root) = open(hive, PATH, view) else { continue };
            for name in root.enum_keys().flatten() {
                let Ok(k) = root.open_subkey_with_flags(&name, KEY_READ) else { continue };
                out.push(UninstallEntry {
                    display_name: string(&k, "DisplayName"),
                    install_location: string(&k, "InstallLocation"),
                    uninstall_string: string(&k, "UninstallString"),
                    display_icon: string(&k, "DisplayIcon"),
                    key_name: name,
                });
            }
        }
        out
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn read_string(_: Hive, _: &str, _: &str, _: View) -> Option<String> {
        None
    }
    pub fn uninstall_entries() -> Vec<UninstallEntry> {
        Vec::new()
    }
}

pub use imp::{read_string, uninstall_entries};

/// Reads a value from either registry view, 64-bit first.
pub fn read_string_any(hive: Hive, path: &str, name: &str) -> Option<String> {
    read_string(hive, path, name, View::Wow64_64).or_else(|| read_string(hive, path, name, View::Wow64_32))
}
