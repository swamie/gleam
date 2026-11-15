//! Reads `ProductName` / `FileDescription` from an executable's version
//! resource (read-only, via `GetFileVersionInfoW`).

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionStrings {
    pub product_name: Option<String>,
    pub file_description: Option<String>,
}

#[cfg(windows)]
pub fn read(path: &std::path::Path) -> VersionStrings {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut handle = 0u32;
    // SAFETY: `file` is a valid NUL-terminated wide string.
    let size = unsafe { GetFileVersionInfoSizeW(file.as_ptr(), &mut handle) };
    if size == 0 {
        return VersionStrings::default();
    }
    let mut buf = vec![0u8; size as usize];
    // SAFETY: `buf` has exactly `size` bytes.
    if unsafe { GetFileVersionInfoW(file.as_ptr(), 0, size, buf.as_mut_ptr().cast()) } == 0 {
        return VersionStrings::default();
    }

    let query = |sub: &str| -> Option<(*const c_void, u32)> {
        let sub = wide(sub);
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: `buf` holds a version block filled by GetFileVersionInfoW;
        // the returned pointer points into `buf`, which outlives its use.
        let ok = unsafe { VerQueryValueW(buf.as_ptr().cast(), sub.as_ptr(), &mut ptr, &mut len) };
        (ok != 0 && !ptr.is_null() && len > 0).then_some((ptr as *const c_void, len))
    };

    let mut langs = Vec::new();
    if let Some((ptr, len)) = query(r"\VarFileInfo\Translation") {
        let n = (len / 4) as usize;
        for i in 0..n {
            // SAFETY: the translation table holds `len` bytes of (u16, u16) pairs.
            let (lang, cp) = unsafe {
                let p = (ptr as *const u16).add(i * 2);
                (p.read_unaligned(), p.add(1).read_unaligned())
            };
            langs.push(format!("{lang:04x}{cp:04x}"));
        }
    }
    for fallback in ["040904b0", "040904e4", "04090000", "000004b0"] {
        if !langs.iter().any(|l| l == fallback) {
            langs.push(fallback.to_string());
        }
    }

    let string = |name: &str| -> Option<String> {
        for lang in &langs {
            if let Some((ptr, len)) = query(&format!(r"\StringFileInfo\{lang}\{name}")) {
                // SAFETY: for string values `len` is a count of UTF-16 units.
                let units = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
                let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
                let s = String::from_utf16_lossy(&units[..end]).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    };

    VersionStrings { product_name: string("ProductName"), file_description: string("FileDescription") }
}

#[cfg(not(windows))]
pub fn read(_path: &std::path::Path) -> VersionStrings {
    VersionStrings::default()
}

/// Version strings that say nothing about which game this is.
pub fn is_meaningful(name: &str) -> bool {
    let s = crate::util::squash(name);
    if s.len() < 2 {
        return false;
    }
    const GENERIC: &[&str] = &[
        "unrealgame",
        "ue4game",
        "ue5game",
        "unrealengine",
        "bootstrappackagedgame",
        "unity",
        "unityplayer",
        "unityengine",
        "launcher",
        "game",
        "gamelauncher",
        "setup",
        "application",
        "app",
        "windows",
        "electron",
        "nodejs",
        "nwjs",
        "java",
        "javatm",
        "javaplatformse",
        "openjdkplatformbinary",
        "chromium",
        "godotengine",
        "godot",
        "gamemakerruntime",
        "renpy",
        "python",
        "love",
        "client",
        "win64",
        "shipping",
        "microsoftwindowsoperatingsystem",
    ];
    // Wrappers that sit where the game exe should be (EAC/BattlEye bootstrappers).
    const WRAPPERS: &[&str] = &["anticheat", "battleye", "bootstrapper", "crashhandler", "crashreport"];
    // Compare on ASCII letters and digits only: Windows reports some of its own
    // product names with mis-decoded symbols ("MicrosoftÂ® WindowsÂ® ...").
    let ascii: String = s.chars().filter(char::is_ascii_alphanumeric).collect();
    !GENERIC.contains(&s.as_str())
        && !GENERIC.contains(&ascii.as_str())
        && !s.ends_with("shippingexe")
        && !WRAPPERS.iter().any(|w| s.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_names_rejected() {
        assert!(!is_meaningful("UnrealGame"));
        assert!(!is_meaningful("Unity Player"));
        assert!(!is_meaningful("  "));
        assert!(!is_meaningful("Easy Anti-Cheat Bootstrapper (EOS)"));
        assert!(is_meaningful("Risk of Rain 2"));
        assert!(!is_meaningful("Microsoft® Windows® Operating System"));
        assert!(!is_meaningful("MicrosoftÂ® WindowsÂ® Operating System"));
        // Non-Latin names are still names.
        assert!(is_meaningful("原神"));
    }

    #[cfg(windows)]
    #[test]
    fn reads_system_exe() {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let v = read(&std::path::Path::new(&root).join(r"System32\notepad.exe"));
        assert!(v.product_name.is_some() || v.file_description.is_some());
    }
}
