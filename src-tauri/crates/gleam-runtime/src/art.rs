//! Artwork: finds hero / cover / icon images and caches copies under
//! `art_dir/<key>/`. Source files (scanner hints, game executables) are only
//! ever read; everything written goes into Gleam's own art directory.

use super::RuntimeError;
use crate::imaging::{self, ImageKind, MAX_IMAGE_BYTES, STORED_EXTS};
use crate::net::{self, FetchError};
use crate::official_art::{self, ArtLinks};
use gleam_core::{ArtHints, Source};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ArtRequest {
    /// Directory name under the art dir; the game's library id.
    pub key: String,
    pub name: String,
    pub source: Source,
    /// The game's id within its launcher (Riot: `<product>.<patchline>`).
    pub source_id: String,
    pub exe_path: Option<PathBuf>,
    pub hints: ArtHints,
}

/// Absolute paths inside the art dir.
#[derive(Debug, Clone, Default)]
pub struct ResolvedArt {
    pub hero: Option<PathBuf>,
    pub cover: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    /// The game's title as a transparent image.
    pub logo: Option<PathBuf>,
}

/// Steam's public CDN, newest host first.
const STEAM_CDN: &[&str] = &[
    "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps",
    "https://cdn.cloudflare.steamstatic.com/steam/apps",
];
const STORE_SEARCH: &str = "https://store.steampowered.com/api/storesearch/";
/// Size the exe icon is rendered at (the UI shows it at 24–32 px).
const ICON_SIZE: u32 = 256;
/// Icons smaller than this from a hint are only used if the exe has none.
const MIN_ICON_SIZE: u32 = 64;
/// User-chosen images may be a little larger than downloaded ones.
const MAX_CUSTOM_BYTES: u64 = 40 * 1024 * 1024;
const CUSTOM_PREFIX: &str = "custom-";
/// A user-chosen cover lives beside the splash under its own prefix, so
/// replacing one never deletes the other.
const CUSTOM_COVER_PREFIX: &str = "cover-custom-";
const CUSTOM_LOGO_PREFIX: &str = "logo-custom-";
/// Empty file left beside a splash that was downloaded from Steam.
const HERO_FROM_STEAM: &str = "hero.from-steam";

/// Finds the best artwork for a game and stores copies under
/// `art_dir/<key>/`. Only goes online when `allow_online` is true.
///
/// Slots that already have a cached file are returned as-is without any
/// further disk or network work. Failures just leave a slot `None`.
pub fn resolve(req: &ArtRequest, art_dir: &Path, allow_online: bool) -> ResolvedArt {
    let Some(key) = safe_key(&req.key) else { return ResolvedArt::default() };
    let dir = absolute(art_dir).join(key);
    let mut steam = SteamLookup { name: &req.name, app_id: req.hints.steam_app_id, searched: false, online: allow_online };
    let mut official = OfficialLookup { req, links: None, online: allow_online };

    // Order for each slot: what is already cached, a file the launcher has
    // on disk, a link the launcher's own files give, the publisher's public
    // catalogue, and finally Steam (by app id, or an exact-name match).
    let hero = guard(|| {
        cached(&dir, "hero")
            .or_else(|| from_hint(req.hints.hero.as_deref(), &dir, "hero"))
            .or_else(|| from_url(req.hints.hero_url.as_deref(), &dir, "hero", allow_online))
            .or_else(|| from_url(official.links().hero.as_deref(), &dir, "hero", allow_online))
            .or_else(|| {
                let path = steam.download(&dir, "hero", &["library_hero.jpg", "header.jpg"])?;
                let _ = fs::write(dir.join(HERO_FROM_STEAM), b"");
                Some(path)
            })
    });
    let cover = guard(|| {
        cached(&dir, "cover")
            .or_else(|| from_hint(req.hints.cover.as_deref(), &dir, "cover"))
            .or_else(|| from_url(req.hints.cover_url.as_deref(), &dir, "cover", allow_online))
            .or_else(|| from_url(official.links().cover.as_deref(), &dir, "cover", allow_online))
            // Many apps' plain 600x900 file is really 300x450; the _2x one is 600x900.
            .or_else(|| steam.download(&dir, "cover", &["library_600x900_2x.jpg", "library_600x900.jpg"]))
    });
    let icon = guard(|| resolve_icon(req, &dir));
    let logo = guard(|| {
        cached(&dir, "logo").or_else(|| from_hint(req.hints.logo.as_deref(), &dir, "logo")).or_else(|| {
            if steam_logo_fits(req, &dir) {
                steam.download(&dir, "logo", &["logo.png"])
            } else {
                None
            }
        })
    });
    ResolvedArt { hero, cover, icon, logo }
}

/// Steam's logos are made to sit on Steam's own text-free splash art. Splash
/// art from other publishers usually has the title painted in, so a Steam
/// logo is only fetched when the splash is Steam's as well.
fn steam_logo_fits(req: &ArtRequest, dir: &Path) -> bool {
    if req.source == Source::Steam || dir.join(HERO_FROM_STEAM).is_file() {
        return true;
    }
    // Sources with no splash art of their own: a cached splash can only have
    // come from Steam (libraries made before the marker file existed).
    matches!(req.source, Source::BattleNet | Source::Ubisoft | Source::Gog | Source::Rockstar | Source::Standalone)
        && req.hints.hero.is_none()
        && req.hints.hero_url.is_none()
        && cached(dir, "hero").is_some()
}

/// Copies a user-chosen logo into `art_dir/<key>/`; see [`import_custom`].
pub fn import_custom_logo(src: &Path, art_dir: &Path, key: &str) -> Result<PathBuf, RuntimeError> {
    import_with_prefix(src, art_dir, key, CUSTOM_LOGO_PREFIX)
}

/// Deletes Gleam's copy of the custom logo for `key`, if any.
pub fn clear_custom_logo(art_dir: &Path, key: &str) -> Result<(), RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    remove_custom_files(&absolute(art_dir).join(key), CUSTOM_LOGO_PREFIX, None)
}

/// Copies a user-chosen image into `art_dir/<key>/` under a fresh file
/// name and returns the copy's path. The original is left untouched.
pub fn import_custom(src: &Path, art_dir: &Path, key: &str) -> Result<PathBuf, RuntimeError> {
    import_with_prefix(src, art_dir, key, CUSTOM_PREFIX)
}

/// Like [`import_custom`], for the game's cover (the portrait tile).
pub fn import_custom_cover(src: &Path, art_dir: &Path, key: &str) -> Result<PathBuf, RuntimeError> {
    import_with_prefix(src, art_dir, key, CUSTOM_COVER_PREFIX)
}

/// Deletes Gleam's copy of the custom cover for `key`, if any.
pub fn clear_custom_cover(art_dir: &Path, key: &str) -> Result<(), RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    remove_custom_files(&absolute(art_dir).join(key), CUSTOM_COVER_PREFIX, None)
}

/// Forgets the automatically found splash, cover and logo for `key` (never
/// the user's own images or the icon), so the next [`resolve`] looks again.
pub fn forget_found(art_dir: &Path, key: &str) -> Result<(), RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    let dir = absolute(art_dir).join(key);
    for slot in ["hero", "cover", "logo"] {
        while let Some(path) = cached(&dir, slot) {
            fs::remove_file(path)?;
        }
    }
    match fs::remove_file(dir.join(HERO_FROM_STEAM)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    Ok(())
}

fn import_with_prefix(src: &Path, art_dir: &Path, key: &str, prefix: &str) -> Result<PathBuf, RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    let bytes = imaging::read_capped(src, MAX_CUSTOM_BYTES)?;
    let kind = imaging::sniff(&bytes)
        .filter(|k| *k != ImageKind::Ico)
        .ok_or_else(|| RuntimeError::Other(format!("{} is not a PNG, JPEG, WebP, GIF, BMP or AVIF image", src.display())))?;
    imaging::validate_with_cap(&bytes, MAX_CUSTOM_BYTES).map_err(|e| RuntimeError::Other(format!("{}: {e}", src.display())))?;

    let dir = absolute(art_dir).join(key);
    fs::create_dir_all(&dir)?;
    let mut millis = unix_millis();
    let name = loop {
        let name = format!("{prefix}{millis}.{}", kind.ext());
        if !dir.join(&name).exists() {
            break name;
        }
        millis += 1;
    };
    let copy = imaging::write_atomic(&dir, &name, &bytes)?;
    remove_custom_files(&dir, prefix, Some(&name))?;
    Ok(copy)
}

/// Deletes Gleam's copy of the custom image for `key`, if any.
pub fn clear_custom(art_dir: &Path, key: &str) -> Result<(), RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    remove_custom_files(&absolute(art_dir).join(key), CUSTOM_PREFIX, None)
}

/// Deletes everything Gleam cached for `key`.
pub fn remove_all(art_dir: &Path, key: &str) -> Result<(), RuntimeError> {
    let key = safe_key(key).ok_or_else(|| RuntimeError::Other(format!("invalid art key {key:?}")))?;
    let dir = absolute(art_dir).join(key);
    match fs::symlink_metadata(&dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        // Never follow a link out of the art dir: remove the link itself.
        Ok(meta) if meta.file_type().is_symlink() || is_reparse_point(&meta) => {
            fs::remove_dir(&dir).or_else(|_| fs::remove_file(&dir)).map_err(Into::into)
        }
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(&dir).map_err(Into::into),
        Ok(_) => fs::remove_file(&dir).map_err(Into::into),
    }
}

// ---------------------------------------------------------------------------

/// `key` is used as a single directory name inside the art dir. Anything
/// that could escape it or confuse Windows is refused.
pub(crate) fn safe_key(key: &str) -> Option<&str> {
    let ok_chars = key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if key.is_empty() || key.len() > 128 || !ok_chars || key.starts_with('.') || key.ends_with('.') {
        return None;
    }
    let stem = key.split('.').next().unwrap_or(key).to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    (!reserved).then_some(key)
}

fn absolute(dir: &Path) -> PathBuf {
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

pub(crate) fn unix_millis() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

#[cfg(windows)]
fn is_reparse_point(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_meta: &fs::Metadata) -> bool {
    false
}

/// Runs one slot's lookup; a panic in a decoder just means "no art".
fn guard(f: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok().flatten()
}

fn remove_custom_files(dir: &Path, prefix: &str, keep: Option<&str>) -> Result<(), RuntimeError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_file = entry.file_type().map(|t| t.is_file()).unwrap_or(false);
        if is_file && name.starts_with(prefix) && Some(name.as_str()) != keep {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// An already cached `dir/<slot>.<ext>`.
fn cached(dir: &Path, slot: &str) -> Option<PathBuf> {
    STORED_EXTS.iter().map(|ext| dir.join(format!("{slot}.{ext}"))).find(|p| {
        fs::metadata(p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
    })
}

/// Copies a scanner-provided image (validated) into the art dir.
fn from_hint(hint: Option<&Path>, dir: &Path, slot: &str) -> Option<PathBuf> {
    let bytes = imaging::read_capped(hint?, MAX_IMAGE_BYTES).ok()?;
    store(&bytes, dir, slot)
}

/// Downloads an official image link (HTTPS only) into the art dir. The
/// bytes are validated as an image like any other source.
fn from_url(url: Option<&str>, dir: &Path, slot: &str, online: bool) -> Option<PathBuf> {
    let url = url?;
    if !online || !url.starts_with("https://") {
        return None;
    }
    let bytes = net::get_bytes(url, MAX_IMAGE_BYTES).ok()?;
    store(&bytes, dir, slot)
}

/// Asks the publisher's public catalogue for artwork links, once per
/// [`resolve`] call and only when a slot actually needs them.
struct OfficialLookup<'a> {
    req: &'a ArtRequest,
    links: Option<ArtLinks>,
    online: bool,
}

impl OfficialLookup<'_> {
    fn links(&mut self) -> &ArtLinks {
        let (req, online) = (self.req, self.online);
        self.links.get_or_insert_with(|| {
            if !online {
                return ArtLinks::default();
            }
            match req.source {
                // Riot's id is `<product>.<patchline>`, e.g. `valorant.live`.
                Source::Riot => official_art::lookup_riot(req.source_id.split('.').next().unwrap_or("")),
                Source::Xbox => req.hints.store_id.as_deref().map(official_art::lookup_store).unwrap_or_default(),
                _ => ArtLinks::default(),
            }
        })
    }
}

/// Validates and stores image bytes as `dir/<slot>.<ext>`. Icons in `.ico`
/// form are converted to PNG.
fn store(bytes: &[u8], dir: &Path, slot: &str) -> Option<PathBuf> {
    match imaging::validate(bytes).ok()? {
        ImageKind::Ico => {
            let png = imaging::to_png(bytes).ok()?;
            imaging::write_atomic(dir, &format!("{slot}.png"), &png).ok()
        }
        kind => imaging::write_atomic(dir, &format!("{slot}.{}", kind.ext()), bytes).ok(),
    }
}

/// Resolves a Steam app id lazily (hint first, then an exact-name store
/// search) and downloads CDN art for it.
struct SteamLookup<'a> {
    name: &'a str,
    app_id: Option<u32>,
    searched: bool,
    online: bool,
}

impl SteamLookup<'_> {
    fn app_id(&mut self) -> Option<u32> {
        if self.app_id.is_none() && !self.searched {
            self.searched = true;
            self.app_id = search_app_id(self.name);
        }
        self.app_id
    }

    /// Tries each file name in order on each CDN host. A 404 moves on to the
    /// next file; other failures try the next host.
    fn download(&mut self, dir: &Path, slot: &str, files: &[&str]) -> Option<PathBuf> {
        if !self.online {
            return None;
        }
        let id = self.app_id()?;
        for file in files {
            for host in STEAM_CDN {
                match net::get_bytes(&format!("{host}/{id}/{file}"), MAX_IMAGE_BYTES) {
                    Ok(bytes) => match store(&bytes, dir, slot) {
                        Some(path) => return Some(path),
                        None => continue,
                    },
                    Err(FetchError::NotFound) => break,
                    Err(FetchError::Failed(_)) => continue,
                }
            }
        }
        None
    }
}

/// Looks `name` up in the Steam store search and returns the app id of the
/// result whose normalised name is identical. Anything else is rejected.
fn search_app_id(name: &str) -> Option<u32> {
    let wanted = normalize_name(name);
    if wanted.is_empty() {
        return None;
    }
    // Search the name as written (minus trademark symbols); if that finds
    // nothing, search again with the normalised name, which drops edition
    // suffixes the store search would otherwise trip over.
    let plain: String = name.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut terms = vec![plain.clone()];
    if wanted != plain.to_lowercase() {
        terms.push(wanted.clone());
    }
    terms.into_iter().find_map(|term| {
        let url = format!("{STORE_SEARCH}?term={}&cc=us&l=en", net::encode_query(&term));
        pick_search_result(&net::get_json(&url).ok()?, &wanted)
    })
}

fn pick_search_result(json: &serde_json::Value, wanted: &str) -> Option<u32> {
    json.get("items")?.as_array()?.iter().find_map(|item| {
        let is_app = item.get("type").and_then(|t| t.as_str()).is_none_or(|t| t == "app");
        let name = item.get("name")?.as_str()?;
        let id = item.get("id")?.as_u64()?;
        (is_app && normalize_name(name) == wanted).then(|| u32::try_from(id).ok()).flatten()
    })
}

/// Words that may precede a trailing "Edition" and are dropped with it.
const EDITION_WORDS: &[&str] = &[
    "standard", "deluxe", "digital", "gold", "goty", "game", "of", "the", "year", "complete", "definitive",
    "ultimate", "premium", "special", "collectors", "collector", "anniversary", "enhanced", "legendary",
    "legacy", "classic", "launch", "limited", "platinum", "super", "royal",
];

/// Case-, punctuation-, trademark- and edition-suffix-insensitive form of a
/// game name: `"The Witcher® 3: Wild Hunt – Game of the Year Edition"` and
/// `"the witcher 3 wild hunt"` normalise to the same string.
pub(crate) fn normalize_name(name: &str) -> String {
    let mut cleaned = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '™' | '®' | '©' | '\'' | '\u{2019}' | '\u{2018}' => {}
            '&' => cleaned.push_str(" and "),
            c if c.is_alphanumeric() => cleaned.extend(c.to_lowercase()),
            _ => cleaned.push(' '),
        }
    }
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();
    // "(TM)" / "(R)" spelled out.
    words.retain(|w| !matches!(*w, "tm"));
    loop {
        let before = words.len();
        if words.len() > 1 && words.last() == Some(&"edition") {
            words.pop();
            while words.len() > 1 && words.last().is_some_and(|w| EDITION_WORDS.contains(w)) {
                words.pop();
            }
        }
        if words.len() > 2 && words.ends_with(&["directors", "cut"]) {
            words.truncate(words.len() - 2);
        }
        if words.len() > 1 && words.last() == Some(&"goty") {
            words.pop();
        }
        if words.len() == before {
            break;
        }
    }
    words.join(" ")
}

fn resolve_icon(req: &ArtRequest, dir: &Path) -> Option<PathBuf> {
    let target = dir.join("icon.png");
    if fs::metadata(&target).map(|m| m.is_file() && m.len() > 0).unwrap_or(false) {
        return Some(target);
    }
    let save = |img: &image::RgbaImage| {
        let png = imaging::encode_png(img).ok()?;
        imaging::write_atomic(dir, "icon.png", &png).ok()
    };

    let hint = req.hints.icon.as_deref().and_then(icon_from_file);
    if let Some(img) = &hint {
        if img.width().max(img.height()) >= MIN_ICON_SIZE {
            return save(img);
        }
    }
    let from_exe = req.exe_path.as_deref().filter(|p| p.is_file()).and_then(icon_from_executable);
    match (from_exe, hint) {
        (Some(img), _) | (None, Some(img)) => save(&img),
        (None, None) => None,
    }
}

/// An icon image from a file: an image (`.ico`, `.png`, …) is decoded; an
/// executable or shortcut has its icon extracted by the shell.
fn icon_from_file(path: &Path) -> Option<image::RgbaImage> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if matches!(ext.as_str(), "exe" | "dll" | "lnk") {
        return icon_from_executable(path);
    }
    let bytes = imaging::read_capped(path, MAX_IMAGE_BYTES).ok()?;
    let png = imaging::to_png(&bytes).ok()?;
    image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok().map(|i| i.into_rgba8())
}

#[cfg(windows)]
fn icon_from_executable(path: &Path) -> Option<image::RgbaImage> {
    crate::win_icon::extract(path, ICON_SIZE).map(|img| imaging::tighten_icon(img, MIN_ICON_SIZE))
}

#[cfg(not(windows))]
fn icon_from_executable(_path: &Path) -> Option<image::RgbaImage> {
    let _ = ICON_SIZE;
    None
}

/// Extracts the icon of an executable as PNG bytes (for the examples and
/// diagnostics; [`resolve`] does this itself).
#[doc(hidden)]
pub fn extract_icon_png(exe: &Path) -> Option<Vec<u8>> {
    icon_from_executable(exe).and_then(|img| imaging::encode_png(&img).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::tests::{tiny_jpeg, tiny_png};

    fn request(key: &str) -> ArtRequest {
        ArtRequest {
            key: key.into(),
            name: "Test".into(),
            source: Source::Standalone,
            source_id: "test".into(),
            exe_path: None,
            hints: ArtHints::default(),
        }
    }

    #[test]
    fn name_normalisation() {
        let same = |a: &str, b: &str| assert_eq!(normalize_name(a), normalize_name(b), "{a:?} vs {b:?}");
        same("DOOM Eternal™", "Doom Eternal");
        same("The Witcher® 3: Wild Hunt – Game of the Year Edition", "The Witcher 3: Wild Hunt");
        same("Tom Clancy's Rainbow Six® Siege", "Tom Clancys Rainbow Six Siege");
        same("Assassin’s Creed Valhalla - Deluxe Edition", "Assassin's Creed® Valhalla");
        same("Red Dead Redemption 2: Ultimate Edition", "red dead redemption 2");
        same("Ratchet & Clank", "Ratchet and Clank");
        same("DEATH STRANDING DIRECTOR'S CUT", "Death Stranding");
        same("Fallout 4: GOTY", "Fallout 4");
        same("Hollow   Knight", "hollow-knight");
        assert_eq!(normalize_name("Edition"), "edition");
        assert_eq!(normalize_name("The Game Edition"), "the");
        assert_ne!(normalize_name("Hades"), normalize_name("Hades II"));
        assert_ne!(normalize_name("Portal"), normalize_name("Portal 2"));
        assert_eq!(normalize_name("™®"), "");
    }

    #[test]
    fn search_results_need_an_exact_normalised_match() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"total":3,"items":[
                {"type":"app","name":"Hades II","id":1145350},
                {"type":"app","name":"Hades","id":1145360},
                {"type":"app","name":"Hades II Original Soundtrack","id":2950840}]}"#,
        )
        .unwrap();
        assert_eq!(pick_search_result(&json, &normalize_name("HADES™")), Some(1145360));
        assert_eq!(pick_search_result(&json, &normalize_name("Hades 2")), None);
        assert_eq!(pick_search_result(&serde_json::json!({"items": []}), "x"), None);
        assert_eq!(pick_search_result(&serde_json::json!({"nope": 1}), "x"), None);
    }

    #[test]
    fn key_safety() {
        assert_eq!(safe_key("0b6f3c2e-8a1d-4b7e-9c3a-2f1e5d6c7b8a"), Some("0b6f3c2e-8a1d-4b7e-9c3a-2f1e5d6c7b8a"));
        assert_eq!(safe_key("steam_588650"), Some("steam_588650"));
        for bad in ["", ".", "..", "../x", "..\\x", "a/b", "a\\b", "C:", "C:\\x", "x..", ".hidden", "con", "NUL.txt", "com1", "a b", "a\0b"] {
            assert_eq!(safe_key(bad), None, "{bad:?}");
        }
        assert_eq!(safe_key(&"a".repeat(129)), None);
    }

    #[test]
    fn weird_keys_never_delete_outside_the_art_dir() {
        let root = tempfile::tempdir().unwrap();
        let art = root.path().join("art");
        fs::create_dir_all(&art).unwrap();
        let victim = root.path().join("victim");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("custom-1.png"), b"x").unwrap();
        fs::write(root.path().join("custom-2.png"), b"x").unwrap();
        for key in ["..", "../victim", "..\\victim", "", "/", "\\", "C:\\"] {
            assert!(remove_all(&art, key).is_err(), "{key:?}");
            assert!(clear_custom(&art, key).is_err(), "{key:?}");
            assert!(import_custom(&victim.join("custom-1.png"), &art, key).is_err(), "{key:?}");
        }
        assert!(victim.join("custom-1.png").exists());
        assert!(root.path().join("custom-2.png").exists());
        assert!(art.exists());
        // An unknown but valid key is fine and does nothing.
        remove_all(&art, "nothing-here").unwrap();
        clear_custom(&art, "nothing-here").unwrap();
    }

    #[test]
    fn hints_are_copied_and_resolve_is_idempotent() {
        let root = tempfile::tempdir().unwrap();
        let game_dir = root.path().join("game");
        fs::create_dir_all(&game_dir).unwrap();
        let hero_src = game_dir.join("splash.jpg");
        let cover_src = game_dir.join("cover.png");
        fs::write(&hero_src, tiny_jpeg()).unwrap();
        fs::write(&cover_src, tiny_png()).unwrap();
        let art = root.path().join("art");

        let mut req = request("g1");
        req.hints.hero = Some(hero_src.clone());
        req.hints.cover = Some(cover_src.clone());
        let first = resolve(&req, &art, false);
        let hero = first.hero.clone().unwrap();
        let cover = first.cover.clone().unwrap();
        assert_eq!(hero, art.join("g1").join("hero.jpg"));
        assert_eq!(cover, art.join("g1").join("cover.png"));
        assert!(hero.is_absolute());
        assert_eq!(fs::read(&hero).unwrap(), tiny_jpeg());
        assert!(first.icon.is_none());

        // Second call returns the cached copies even if the hints vanish.
        fs::remove_file(&hero_src).unwrap();
        let modified = fs::metadata(&cover).unwrap().modified().unwrap();
        let again = resolve(&req, &art, false);
        assert_eq!(again.hero, Some(hero));
        assert_eq!(again.cover, Some(cover.clone()));
        assert_eq!(fs::metadata(&cover).unwrap().modified().unwrap(), modified);
        // Source files were not touched.
        assert_eq!(fs::read(&cover_src).unwrap(), tiny_png());
    }

    #[test]
    fn logo_hint_is_copied_and_custom_logo_is_separate() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join("logo.png");
        fs::write(&src, tiny_png()).unwrap();
        let art = root.path().join("art");

        let mut req = request("g-logo");
        req.hints.logo = Some(src.clone());
        let found = resolve(&req, &art, false).logo.unwrap();
        assert_eq!(found, art.join("g-logo").join("logo.png"));
        assert_eq!(fs::read(&src).unwrap(), tiny_png(), "original untouched");

        let mine = import_custom_logo(&src, &art, "g-logo").unwrap();
        assert!(mine.file_name().unwrap().to_string_lossy().starts_with("logo-custom-"));
        // The other custom images are not touched by the logo's own reset.
        let splash = import_custom(&src, &art, "g-logo").unwrap();
        clear_custom_logo(&art, "g-logo").unwrap();
        assert!(!mine.exists() && splash.exists() && found.exists());

        // Looking again forgets the found logo, never the user's images.
        fs::write(art.join("g-logo").join(HERO_FROM_STEAM), b"").unwrap();
        forget_found(&art, "g-logo").unwrap();
        assert!(!found.exists() && splash.exists());
        assert!(!art.join("g-logo").join(HERO_FROM_STEAM).exists());
    }

    #[test]
    fn steam_logos_only_go_on_steam_splash_art() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("g");
        fs::create_dir_all(&dir).unwrap();
        let with = |source: Source| ArtRequest { source, ..request("g") };

        assert!(steam_logo_fits(&with(Source::Steam), &dir));
        // No splash at all yet: nothing to put a logo on.
        assert!(!steam_logo_fits(&with(Source::BattleNet), &dir));
        assert!(!steam_logo_fits(&with(Source::Epic), &dir));

        fs::write(dir.join("hero.jpg"), tiny_jpeg()).unwrap();
        assert!(steam_logo_fits(&with(Source::BattleNet), &dir));
        assert!(steam_logo_fits(&with(Source::Standalone), &dir));
        // Epic, Riot and Xbox have splash art of their own, title included.
        assert!(!steam_logo_fits(&with(Source::Epic), &dir));
        assert!(!steam_logo_fits(&with(Source::Riot), &dir));
        let mut own_splash = with(Source::Ubisoft);
        own_splash.hints.hero = Some(dir.join("hero.jpg"));
        assert!(!steam_logo_fits(&own_splash, &dir));

        // ...unless that splash is known to have come from Steam.
        fs::write(dir.join(HERO_FROM_STEAM), b"").unwrap();
        assert!(steam_logo_fits(&with(Source::Epic), &dir));
    }

    #[test]
    fn bogus_hints_are_ignored() {
        let root = tempfile::tempdir().unwrap();
        let fake = root.path().join("hero.jpg");
        fs::write(&fake, b"<html>this is not an image</html>").unwrap();
        let mut req = request("g2");
        req.hints.hero = Some(fake);
        req.hints.cover = Some(root.path().join("missing.png"));
        let art = root.path().join("art");
        let got = resolve(&req, &art, false);
        assert!(got.hero.is_none() && got.cover.is_none() && got.icon.is_none());
        assert!(!art.join("g2").join("hero.jpg").exists());
    }

    #[test]
    fn icon_hint_ico_is_converted_to_png() {
        let root = tempfile::tempdir().unwrap();
        let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([200, 10, 10, 128]));
        let mut ico = Vec::new();
        img.write_to(&mut io::Cursor::new(&mut ico), image::ImageFormat::Ico).unwrap();
        let src = root.path().join("game.ico");
        fs::write(&src, &ico).unwrap();
        let mut req = request("g3");
        req.hints.icon = Some(src);
        let got = resolve(&req, &root.path().join("art"), false);
        let icon = got.icon.unwrap();
        assert!(icon.ends_with("icon.png"));
        let decoded = image::open(&icon).unwrap().into_rgba8();
        assert_eq!(decoded.dimensions(), (64, 64));
        assert_eq!(decoded.get_pixel(1, 1)[3], 128);
    }

    #[cfg(windows)]
    #[test]
    fn icon_is_extracted_from_the_exe() {
        let exe = PathBuf::from(r"C:\Windows\System32\notepad.exe");
        if !exe.exists() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let mut req = request("g4");
        req.exe_path = Some(exe);
        let icon = resolve(&req, &root.path().join("art"), false).icon.unwrap();
        let decoded = image::open(&icon).unwrap().into_rgba8();
        assert!(decoded.width() >= 64);
    }

    #[test]
    fn custom_import_and_clear() {
        let root = tempfile::tempdir().unwrap();
        let art = root.path().join("art");
        let src = root.path().join("My Picture.jpeg");
        fs::write(&src, tiny_jpeg()).unwrap();
        let src_png = root.path().join("other.png");
        fs::write(&src_png, tiny_png()).unwrap();

        let first = import_custom(&src, &art, "g5").unwrap();
        let name = first.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("custom-") && name.ends_with(".jpg"), "{name}");
        assert_eq!(fs::read(&first).unwrap(), tiny_jpeg());
        assert_eq!(fs::read(&src).unwrap(), tiny_jpeg(), "original untouched");

        let second = import_custom(&src_png, &art, "g5").unwrap();
        assert_ne!(first, second);
        assert!(!first.exists(), "older custom file removed");
        assert!(second.exists());
        assert!(src_png.exists());

        // Re-importing the same file still gives a fresh name.
        let third = import_custom(&src_png, &art, "g5").unwrap();
        assert_ne!(second, third);
        assert!(!second.exists());

        // Non-images are refused and leave the current custom image alone.
        let text = root.path().join("notes.png");
        fs::write(&text, b"hello").unwrap();
        assert!(import_custom(&text, &art, "g5").is_err());
        assert!(import_custom(&root.path().join("missing.png"), &art, "g5").is_err());
        assert!(third.exists());

        // Automatic art survives clear_custom; remove_all takes everything.
        fs::write(art.join("g5").join("hero.png"), tiny_png()).unwrap();
        clear_custom(&art, "g5").unwrap();
        assert!(!third.exists());
        assert!(art.join("g5").join("hero.png").exists());
        remove_all(&art, "g5").unwrap();
        assert!(!art.join("g5").exists());
        assert!(art.exists());
    }

    #[test]
    #[ignore = "network: run with `cargo test -p gleam-runtime -- --ignored`"]
    fn online_steam_art_by_app_id() {
        let root = tempfile::tempdir().unwrap();
        let mut req = request("dauntless");
        req.source = Source::Steam;
        req.hints.steam_app_id = Some(588650);
        let got = resolve(&req, root.path(), true);
        let hero = got.hero.expect("hero");
        let cover = got.cover.expect("cover");
        assert!(hero.ends_with("hero.jpg") && cover.ends_with("cover.jpg"));
        let (w, h) = image::image_dimensions(&hero).unwrap();
        assert!(w > h, "hero is wide: {w}x{h}");
        let (w, h) = image::image_dimensions(&cover).unwrap();
        assert_eq!((w, h), (600, 900));
    }

    #[test]
    #[ignore = "network: run with `cargo test -p gleam-runtime -- --ignored`"]
    fn online_store_search_by_name() {
        assert_eq!(search_app_id("Hades"), Some(1145360));
        assert_eq!(search_app_id("Hades™ - Deluxe Edition"), Some(1145360));
        assert_eq!(search_app_id("Fortnite"), None);
        assert_eq!(search_app_id("Defense of the"), None);
    }

    #[test]
    fn offline_never_downloads() {
        let root = tempfile::tempdir().unwrap();
        let mut req = request("offline");
        req.hints.steam_app_id = Some(588650);
        let got = resolve(&req, root.path(), false);
        assert!(got.hero.is_none() && got.cover.is_none() && got.logo.is_none());
    }
}
