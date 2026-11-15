//! Read-only parser for Windows shell links (`.lnk`, MS-SHLLINK).
//!
//! Only what Gleam needs: the target path, arguments and working directory.
//! The target comes from (in order) the LinkInfo local path, the
//! environment-variable data block, or the relative path.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shortcut {
    pub target: Option<PathBuf>,
    pub arguments: Option<String>,
    pub working_dir: Option<String>,
}

const HAS_ID_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
const HAS_NAME: u32 = 0x4;
const HAS_RELATIVE_PATH: u32 = 0x8;
const HAS_WORKING_DIR: u32 = 0x10;
const HAS_ARGUMENTS: u32 = 0x20;
const HAS_ICON_LOCATION: u32 = 0x40;
const IS_UNICODE: u32 = 0x80;

fn u16_at(b: &[u8], off: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(off..off + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(off..off + 4)?.try_into().ok()?))
}

fn cstr_at(b: &[u8], off: usize) -> Option<String> {
    let rest = b.get(off..)?;
    let end = rest.iter().position(|&c| c == 0)?;
    // ANSI code page: decode as Latin-1-ish, good enough for ASCII paths.
    Some(rest[..end].iter().map(|&c| c as char).collect())
}

fn wstr_at(b: &[u8], off: usize) -> Option<String> {
    let mut units = Vec::new();
    let mut i = off;
    loop {
        let u = u16_at(b, i)?;
        if u == 0 {
            break;
        }
        units.push(u);
        i += 2;
    }
    Some(String::from_utf16_lossy(&units))
}

/// Expands `%VAR%` references using the current environment (read-only).
pub fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn parse(bytes: &[u8], lnk_path: Option<&Path>) -> Option<Shortcut> {
    if u32_at(bytes, 0)? != 0x4C {
        return None;
    }
    let flags = u32_at(bytes, 0x14)?;
    let mut pos = 0x4C;
    let mut idlist_target = None;
    if flags & HAS_ID_LIST != 0 {
        let len = u16_at(bytes, pos)? as usize;
        idlist_target = bytes.get(pos + 2..pos + 2 + len).and_then(parse_id_list);
        pos += 2 + len;
    }
    let mut local: Option<String> = None;
    if flags & HAS_LINK_INFO != 0 {
        let base = pos;
        let size = u32_at(bytes, base)? as usize;
        let header = u32_at(bytes, base + 4)? as usize;
        let li_flags = u32_at(bytes, base + 8)?;
        if li_flags & 0x1 != 0 {
            let suffix_off = u32_at(bytes, base + 24)? as usize;
            let (path, suffix) = if header >= 0x24 {
                let lb_u = u32_at(bytes, base + 28)? as usize;
                let sf_u = u32_at(bytes, base + 32)? as usize;
                (wstr_at(bytes, base + lb_u), if sf_u > 0 { wstr_at(bytes, base + sf_u) } else { None })
            } else {
                (None, None)
            };
            let path = path.or_else(|| cstr_at(bytes, base + u32_at(bytes, base + 16).unwrap_or(0) as usize));
            let suffix = suffix.or_else(|| cstr_at(bytes, base + suffix_off));
            if let Some(mut p) = path.filter(|p| !p.is_empty()) {
                if let Some(s) = suffix.filter(|s| !s.is_empty()) {
                    if !p.ends_with('\\') {
                        p.push('\\');
                    }
                    p.push_str(&s);
                }
                local = Some(p);
            }
        }
        pos = base + size;
    }
    let unicode = flags & IS_UNICODE != 0;
    let read_string =|pos: &mut usize| -> Option<String> {
        let count = u16_at(bytes, *pos)? as usize;
        *pos += 2;
        let s = if unicode {
            let raw = bytes.get(*pos..*pos + count * 2)?;
            let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            *pos += count * 2;
            String::from_utf16_lossy(&units)
        } else {
            let raw = bytes.get(*pos..*pos + count)?;
            *pos += count;
            raw.iter().map(|&c| c as char).collect()
        };
        Some(s)
    };
    let mut relative = None;
    let mut working_dir = None;
    let mut arguments = None;
    if flags & HAS_NAME != 0 {
        read_string(&mut pos)?;
    }
    if flags & HAS_RELATIVE_PATH != 0 {
        relative = read_string(&mut pos);
    }
    if flags & HAS_WORKING_DIR != 0 {
        working_dir = read_string(&mut pos).filter(|s| !s.is_empty());
    }
    if flags & HAS_ARGUMENTS != 0 {
        arguments = read_string(&mut pos).filter(|s| !s.trim().is_empty());
    }
    if flags & HAS_ICON_LOCATION != 0 {
        read_string(&mut pos);
    }
    // Extra data blocks: look for the environment variable block.
    let mut env_target = None;
    while let Some(size) = u32_at(bytes, pos) {
        let size = size as usize;
        if size < 8 {
            break;
        }
        if u32_at(bytes, pos + 4) == Some(0xA000_0001) {
            // 260 bytes ANSI, then 520 bytes unicode.
            env_target = wstr_at(bytes, pos + 8 + 260).filter(|s| !s.is_empty()).or_else(|| cstr_at(bytes, pos + 8));
        }
        pos += size;
    }

    let relative_target = relative.and_then(|rel| Some(lnk_path?.parent()?.join(rel)));
    let candidates: Vec<PathBuf> = [local.map(PathBuf::from), env_target.map(|s| PathBuf::from(expand_env(&s))), idlist_target.map(PathBuf::from), relative_target]
        .into_iter()
        .flatten()
        .collect();
    // First candidate that exists, else the first one at all.
    let target = candidates.iter().find(|p| p.exists()).cloned().or_else(|| candidates.into_iter().next());
    Some(Shortcut { target, arguments, working_dir: working_dir.map(|w| expand_env(&w)) })
}

/// Rebuilds a file-system path from a shell item ID list of the form
/// "My Computer" -> drive (`C:\`) -> file entries. Long names come from the
/// `0xBEEF0004` extension block, falling back to the 8.3 name.
pub fn parse_id_list(list: &[u8]) -> Option<String> {
    let mut pos = 0;
    let mut path: Option<String> = None;
    while let Some(size) = u16_at(list, pos) {
        let size = size as usize;
        if size == 0 {
            break;
        }
        let item = list.get(pos..pos + size)?;
        let kind = *item.get(2)?;
        match kind {
            0x1F => {} // root folder (CLSID), e.g. "This PC"
            0x2F | 0x23 | 0x25 | 0x29 | 0x2A | 0x2E => {
                // Drive / volume item: ASCII "C:\" at offset 3.
                let drive = cstr_at(item, 3)?;
                if drive.len() < 2 || drive.as_bytes()[1] != b':' {
                    return None;
                }
                let mut d = drive[..2].to_string();
                d.push('\\');
                path = Some(d);
            }
            k if k & 0x70 == 0x30 => {
                let base = path.as_mut()?;
                let short = cstr_at(item, 14).unwrap_or_default();
                let long = item
                    .windows(4)
                    .position(|w| w == [0x04, 0x00, 0xEF, 0xBE])
                    .and_then(|sig| sig.checked_sub(4))
                    .and_then(|start| {
                        let version = u16_at(item, start + 2)?;
                        let mut off = 18;
                        if version >= 7 {
                            off += 2 + 8 + 8;
                        }
                        if version >= 3 {
                            off += 2;
                        }
                        if version >= 9 {
                            off += 4;
                        }
                        if version >= 8 {
                            off += 4;
                        }
                        wstr_at(item, start + off)
                    })
                    .filter(|s| !s.is_empty());
                let name = long.unwrap_or(short);
                if name.is_empty() {
                    return None;
                }
                if !base.ends_with('\\') {
                    base.push('\\');
                }
                base.push_str(&name);
            }
            _ => return None, // network, known folders, etc.: not supported
        }
        pos += size;
    }
    path.filter(|p| p.len() > 3)
}

pub fn read(path: &Path) -> Option<Shortcut> {
    let bytes = std::fs::read(path).ok()?;
    parse(&bytes, Some(path))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn wide(s: &str) -> Vec<u8> {
        s.encode_utf16().chain(Some(0)).flat_map(|u| u.to_le_bytes()).collect()
    }

    fn counted(s: &str) -> Vec<u8> {
        let units: Vec<u16> = s.encode_utf16().collect();
        let mut v = (units.len() as u16).to_le_bytes().to_vec();
        v.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        v
    }

    /// Builds a minimal unicode .lnk with LinkInfo, working dir and arguments.
    pub fn build_lnk(target: &str, args: &str, workdir: &str) -> Vec<u8> {
        let mut b = vec![0u8; 0x4C];
        b[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
        let flags = HAS_LINK_INFO | HAS_WORKING_DIR | HAS_ARGUMENTS | IS_UNICODE;
        b[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
        // LinkInfo with header size 0x24 and unicode local base path.
        let header = 0x24u32;
        let ansi_path_off = header;
        let ansi = b"\0".to_vec(); // empty ANSI path, unicode one wins
        let ansi_suffix_off = ansi_path_off + ansi.len() as u32;
        let ansi_suffix = b"\0".to_vec();
        let uni_off = ansi_suffix_off + ansi_suffix.len() as u32;
        let uni = wide(target);
        let size = uni_off + uni.len() as u32;
        let mut li = Vec::new();
        li.extend(size.to_le_bytes());
        li.extend(header.to_le_bytes());
        li.extend(1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        li.extend(0u32.to_le_bytes()); // VolumeIDOffset
        li.extend(ansi_path_off.to_le_bytes());
        li.extend(0u32.to_le_bytes()); // network
        li.extend(ansi_suffix_off.to_le_bytes());
        li.extend(uni_off.to_le_bytes());
        li.extend(0u32.to_le_bytes()); // unicode suffix
        li.extend(ansi);
        li.extend(ansi_suffix);
        li.extend(uni);
        b.extend(li);
        b.extend(counted(workdir));
        b.extend(counted(args));
        b.extend(0u32.to_le_bytes()); // terminal block
        b
    }

    #[test]
    fn parses_target_args_and_workdir() {
        let bytes = build_lnk(r"C:\Games\Foo\Foo.exe", "-windowed -dx11", r"C:\Games\Foo");
        let s = parse(&bytes, None).unwrap();
        assert_eq!(s.target, Some(PathBuf::from(r"C:\Games\Foo\Foo.exe")));
        assert_eq!(s.arguments.as_deref(), Some("-windowed -dx11"));
        assert_eq!(s.working_dir.as_deref(), Some(r"C:\Games\Foo"));
    }

    fn file_item(short: &str, long: &str) -> Vec<u8> {
        // type 0x32, 12 bytes of size/dates/attrs, short name, then a v9 BEEF0004 block.
        let mut item = vec![0u8, 0, 0x32, 0];
        item.extend([0u8; 10]);
        item.extend(short.as_bytes());
        item.push(0);
        if item.len() % 2 == 1 {
            item.push(0);
        }
        let mut ext = Vec::new();
        ext.extend(0u16.to_le_bytes()); // size, patched below
        ext.extend(9u16.to_le_bytes()); // version
        ext.extend(0xBEEF_0004u32.to_le_bytes());
        ext.extend([0u8; 46 - 8]);
        ext.extend(wide(long));
        ext.extend(0u16.to_le_bytes());
        let ext_len = ext.len() as u16;
        ext[0..2].copy_from_slice(&ext_len.to_le_bytes());
        item.extend(ext);
        let len = item.len() as u16;
        item[0..2].copy_from_slice(&len.to_le_bytes());
        item
    }

    #[test]
    fn parses_id_list() {
        let mut list = Vec::new();
        let mut root = vec![0x14u8, 0, 0x1F, 0x50];
        root.extend([0u8; 16]);
        list.extend(root);
        let mut drive = vec![0x19u8, 0, 0x2F];
        drive.extend(b"C:\\\0");
        drive.resize(0x19, 0);
        list.extend(drive);
        list.extend(file_item("RIOTGA~1", "Riot Games"));
        list.extend(file_item("RIOTCL~1", "Riot Client"));
        list.extend(file_item("RIOTCL~1.EXE", "RiotClientServices.exe"));
        list.extend(0u16.to_le_bytes());
        assert_eq!(parse_id_list(&list).as_deref(), Some(r"C:\Riot Games\Riot Client\RiotClientServices.exe"));
        assert_eq!(parse_id_list(&[0, 0]), None);
    }

    #[test]
    fn rejects_non_lnk() {
        assert!(parse(b"not a shortcut at all, definitely not", None).is_none());
        assert!(parse(&[0x4C, 0, 0], None).is_none());
    }

    #[test]
    fn expands_env() {
        std::env::set_var("GLEAM_TEST_DIR", "X");
        assert_eq!(expand_env("%GLEAM_TEST_DIR%\\a %NOPE_NOT_SET% 50%"), "X\\a %NOPE_NOT_SET% 50%");
    }
}
