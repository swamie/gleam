//! Steam's `appcache/appinfo.vdf`, read-only: where Steam pins each game's
//! logo over its library art, and how large.
//!
//! The file is a list of apps, each a binary key/value tree. Only the
//! `logo_position` block is of interest; everything else is skipped. An
//! unknown file version or anything malformed just yields fewer results.

use gleam_core::{LogoLayout, LogoPosition};
use std::collections::{HashMap, HashSet};

/// Keys are written inline.
const MAGIC_V28: u32 = 0x0756_4428;
/// Keys are indexes into a string table at the end of the file.
const MAGIC_V29: u32 = 0x0756_4429;
/// Bytes between an entry's size field and its key/value tree: state, last
/// update, access token, text hash, change number, binary hash.
const ENTRY_HEADER: usize = 4 + 4 + 8 + 20 + 4 + 20;
const MAX_DEPTH: usize = 32;
/// Steam's own file is a few megabytes.
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// The logo layouts Steam records for the apps in `wanted`.
pub fn logo_layouts(data: &[u8], wanted: &HashSet<u32>) -> HashMap<u32, LogoLayout> {
    let mut out = HashMap::new();
    if wanted.is_empty() {
        return out;
    }
    let mut r = Reader { data, pos: 0 };
    let Some(magic) = r.u32() else { return out };
    if r.u32().is_none() {
        return out; // universe
    }
    let strings = match magic {
        MAGIC_V28 => None,
        MAGIC_V29 => match r.u64().and_then(|offset| string_table(data, offset)) {
            Some(table) => Some(table),
            None => return out,
        },
        _ => return out,
    };

    while out.len() < wanted.len() {
        let (Some(appid), Some(size)) = (r.u32(), r.u32()) else { break };
        if appid == 0 {
            break;
        }
        let start = r.pos;
        let Some(end) = start.checked_add(size as usize).filter(|end| *end <= data.len()) else { break };
        if wanted.contains(&appid) && size as usize > ENTRY_HEADER {
            let mut body = Reader { data: &data[..end], pos: start + ENTRY_HEADER };
            let mut found = Found::default();
            // A tree that turns out to be malformed still keeps what was read.
            let _ = walk(&mut body, strings.as_deref(), 0, false, &mut found);
            if let Some(position) = found.position {
                out.insert(appid, LogoLayout::clamped(position, found.width.unwrap_or(50.0), found.height.unwrap_or(50.0)));
            }
        }
        r.pos = end;
    }
    out
}

#[derive(Default)]
struct Found {
    position: Option<LogoPosition>,
    width: Option<f64>,
    height: Option<f64>,
}

impl Found {
    fn set(&mut self, key: &[u8], value: f64) {
        match key {
            b"width_pct" => self.width = Some(value),
            b"height_pct" => self.height = Some(value),
            _ => {}
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let bytes = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(bytes)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Option<u64> {
        self.take(8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes)
    }

    /// A zero-terminated string, without the terminator.
    fn cstr(&mut self) -> Option<&'a [u8]> {
        let rest = self.data.get(self.pos..)?;
        let len = rest.iter().position(|b| *b == 0)?;
        self.pos += len + 1;
        Some(&rest[..len])
    }
}

fn string_table(data: &[u8], offset: u64) -> Option<Vec<&[u8]>> {
    let mut r = Reader { data, pos: usize::try_from(offset).ok()? };
    let count = r.u32()? as usize;
    // Every string takes at least its terminator.
    if count > data.len().saturating_sub(r.pos) {
        return None;
    }
    let mut table = Vec::with_capacity(count);
    for _ in 0..count {
        table.push(r.cstr()?);
    }
    Some(table)
}

/// Walks one map of the tree up to its end marker, collecting the values of
/// the first `logo_position` map it meets.
fn walk<'a>(r: &mut Reader<'a>, strings: Option<&[&'a [u8]]>, depth: usize, inside: bool, found: &mut Found) -> Option<()> {
    if depth > MAX_DEPTH {
        return None;
    }
    loop {
        let kind = r.u8()?;
        if kind == 0x08 {
            return Some(());
        }
        let key: &[u8] = match strings {
            Some(table) => table.get(r.u32()? as usize).copied()?,
            None => r.cstr()?,
        };
        match kind {
            0x00 => {
                let enter = found.position.is_none() && key == b"logo_position";
                walk(r, strings, depth + 1, enter, found)?;
            }
            0x01 => {
                let value = r.cstr()?;
                if inside {
                    let text = std::str::from_utf8(value).unwrap_or("");
                    if key == b"pinned_position" {
                        found.position = LogoPosition::from_steam(text);
                    } else if let Ok(number) = text.trim().parse::<f64>() {
                        found.set(key, number);
                    }
                }
            }
            0x02 => {
                let value = r.u32()? as i32;
                if inside {
                    found.set(key, f64::from(value));
                }
            }
            // float, pointer, colour
            0x03 | 0x04 | 0x06 => {
                r.take(4)?;
            }
            // wide string: 16-bit units up to a zero unit
            0x05 => loop {
                let unit = r.take(2)?;
                if unit == [0, 0] {
                    break;
                }
            },
            // 64-bit integers
            0x07 | 0x0A => {
                r.take(8)?;
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Builds a version-29 file. Each app is `(appid, pinned, width, height)`;
    /// the width is written as text and the height as an integer, as Steam
    /// does both.
    pub(crate) fn sample_file(apps: &[(u32, &str, &str, i32)]) -> Vec<u8> {
        let keys = ["appinfo", "appid", "common", "name", "library_assets", "logo_position", "pinned_position", "width_pct", "height_pct", "gameid", "icon"];
        let key = |name: &str| (keys.iter().position(|k| *k == name).unwrap() as u32).to_le_bytes();
        let mut entries = Vec::new();
        for (appid, pinned, width, height) in apps {
            let mut tree = Vec::new();
            let map = |tree: &mut Vec<u8>, name: &str| {
                tree.push(0x00);
                tree.extend(key(name));
            };
            let text = |tree: &mut Vec<u8>, name: &str, value: &str| {
                tree.push(0x01);
                tree.extend(key(name));
                tree.extend(value.as_bytes());
                tree.push(0);
            };
            map(&mut tree, "appinfo");
            tree.push(0x02);
            tree.extend(key("appid"));
            tree.extend(appid.to_le_bytes());
            map(&mut tree, "common");
            text(&mut tree, "name", "A Game");
            tree.push(0x07);
            tree.extend(key("gameid"));
            tree.extend(u64::from(*appid).to_le_bytes());
            map(&mut tree, "library_assets");
            text(&mut tree, "icon", "en");
            if !pinned.is_empty() {
                map(&mut tree, "logo_position");
                text(&mut tree, "pinned_position", pinned);
                text(&mut tree, "width_pct", width);
                tree.push(0x02);
                tree.extend(key("height_pct"));
                tree.extend(height.to_le_bytes());
                tree.push(0x08);
            }
            tree.extend([0x08, 0x08, 0x08, 0x08]); // library_assets, common, appinfo, root

            entries.extend(appid.to_le_bytes());
            entries.extend(((ENTRY_HEADER + tree.len()) as u32).to_le_bytes());
            entries.extend([0u8; ENTRY_HEADER]);
            entries.extend(tree);
        }
        entries.extend(0u32.to_le_bytes());

        let mut file = Vec::new();
        file.extend(MAGIC_V29.to_le_bytes());
        file.extend(1u32.to_le_bytes());
        file.extend(((16 + entries.len()) as u64).to_le_bytes());
        file.extend(entries);
        file.extend((keys.len() as u32).to_le_bytes());
        for k in keys {
            file.extend(k.as_bytes());
            file.push(0);
        }
        file
    }

    #[test]
    fn reads_the_layout_of_wanted_apps() {
        let file = sample_file(&[
            (730, "BottomLeft", "50.512393149848585", 100),
            (10, "", "", 0),
            (632360, "CenterCenter", "102.86", 50),
            (99, "UpperCenter", "40", 30),
        ]);
        let wanted: HashSet<u32> = [730, 10, 632360, 12345].into_iter().collect();
        let got = logo_layouts(&file, &wanted);
        assert_eq!(got.len(), 2);
        assert_eq!(got[&730], LogoLayout { position: LogoPosition::BottomLeft, width_pct: 51, height_pct: 100 });
        // Steam records widths a little over 100; they are capped.
        assert_eq!(got[&632360], LogoLayout { position: LogoPosition::CenterCenter, width_pct: 100, height_pct: 50 });
        assert!(logo_layouts(&file, &HashSet::new()).is_empty());
    }

    #[test]
    fn damaged_or_unknown_files_give_nothing_and_never_panic() {
        let file = sample_file(&[(730, "BottomLeft", "50", 50)]);
        let wanted: HashSet<u32> = [730].into_iter().collect();
        for cut in 0..file.len() {
            let _ = logo_layouts(&file[..cut], &wanted);
        }
        let mut other_version = file.clone();
        other_version[0] = 0x20;
        assert!(logo_layouts(&other_version, &wanted).is_empty());
        let mut bad_table = file.clone();
        bad_table[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(logo_layouts(&bad_table, &wanted).is_empty());
        let mut bad_type = file.clone();
        let at = 16 + 8 + ENTRY_HEADER;
        bad_type[at] = 0x7f;
        assert!(logo_layouts(&bad_type, &wanted).is_empty());
        assert!(logo_layouts(b"", &wanted).is_empty());
    }
}
