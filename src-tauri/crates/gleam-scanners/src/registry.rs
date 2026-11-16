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

    pub fn read_u32(hive: Hive, path: &str, name: &str, view: View) -> Option<u32> {
        open(hive, path, view)?.get_value::<u32, _>(name).ok()
    }

    pub fn subkeys(hive: Hive, path: &str, view: View) -> Vec<String> {
        open(hive, path, view).map(|k| k.enum_keys().flatten().collect()).unwrap_or_default()
    }

    pub fn values(hive: Hive, path: &str, view: View) -> Option<RegValues> {
        let key = open(hive, path, view)?;
        let mut out = RegValues::new();
        for (name, _) in key.enum_values().flatten() {
            let v = key
                .get_value::<String, _>(&name)
                .map(|s| s.trim_end_matches('\0').to_string())
                .ok()
                .or_else(|| key.get_value::<u32, _>(&name).ok().map(|n| n.to_string()))
                .or_else(|| key.get_value::<u64, _>(&name).ok().map(|n| n.to_string()));
            if let Some(v) = v {
                out.insert(name.to_ascii_lowercase(), v);
            }
        }
        Some(out)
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
    pub fn read_u32(_: Hive, _: &str, _: &str, _: View) -> Option<u32> {
        None
    }
    pub fn subkeys(_: Hive, _: &str, _: View) -> Vec<String> {
        Vec::new()
    }
    pub fn values(_: Hive, _: &str, _: View) -> Option<RegValues> {
        None
    }
    pub fn uninstall_entries() -> Vec<UninstallEntry> {
        Vec::new()
    }
}

pub use imp::{read_string, read_u32, subkeys, uninstall_entries, values};

/// The string and DWORD/QWORD values of one key, by lower-cased value name
/// (numbers are rendered in decimal).
pub type RegValues = std::collections::HashMap<String, String>;

/// Every sub-key of `path` (one registry view) with its values.
pub fn subkeys_with_values(hive: Hive, path: &str, view: View) -> Vec<(String, RegValues)> {
    subkeys(hive, path, view)
        .into_iter()
        .filter_map(|name| values(hive, &format!(r"{path}\{name}"), view).map(|v| (name, v)))
        .collect()
}

/// A value from a [`RegValues`] map, trimmed, `None` when empty.
pub fn val<'a>(v: &'a RegValues, name: &str) -> Option<&'a str> {
    v.get(&name.to_ascii_lowercase()).map(|s| s.trim()).filter(|s| !s.is_empty())
}

/// Reads a value from either registry view, 64-bit first.
pub fn read_string_any(hive: Hive, path: &str, name: &str) -> Option<String> {
    read_string(hive, path, name, View::Wow64_64).or_else(|| read_string(hive, path, name, View::Wow64_32))
}
