//! Xbox app / Microsoft Store (PC Game Pass, GDK) games.
//!
//! Source of truth is the per-user AppX repository,
//! `HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages\<PackageFullName>`
//! → `PackageRootFolder`. Only packages registered for the current user can
//! be started through `shell:AppsFolder`, so that list decides what is a
//! launchable install. A package is a *game* when its root holds a
//! `MicrosoftGame.config` (the GDK game manifest); ordinary Store apps have
//! none and are skipped.
//!
//! For GDK installs `PackageRootFolder` (`C:\Program Files\WindowsApps\<full
//! name>`) is a junction to `<drive>:\<XboxGames folder>\<Title>\Content`;
//! the junction is resolved so `install_dir` is the real folder holding the
//! exe. Which folder each drive uses is recorded in the hidden
//! `<drive>:\.GamingRoot` file.

use crate::registry::{self, Hive, View};
use crate::util::{path_key, real_path};
use crate::xml;
use gleam_core::{ArtHints, DetectedGame, LaunchSpec, Source};
use std::path::{Path, PathBuf};

const REPOSITORY: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// A package registered for the current user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredPackage {
    pub full_name: String,
    pub root: PathBuf,
    pub display_name: Option<String>,
}

/// The fields of `MicrosoftGame.config` Gleam uses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameConfig {
    pub identity_name: String,
    pub display_name: Option<String>,
    /// `(exe name relative to Content, Id)`, PC executables first.
    pub executables: Vec<(String, Option<String>)>,
    pub store_id: Option<String>,
    pub title_id: Option<String>,
    pub logo: Option<String>,
    pub splash: Option<String>,
}

pub fn parse_game_config(text: &str) -> Option<GameConfig> {
    let root = xml::parse(text)?;
    if !xml::local(&root.name).eq_ignore_ascii_case("Game") {
        return None;
    }
    let identity_name = root.child("Identity")?.attr("Name")?.trim().to_string();
    if identity_name.is_empty() {
        return None;
    }
    let visuals = root.child("ShellVisuals");
    let mut executables: Vec<(String, Option<String>, bool)> = root
        .child("ExecutableList")
        .map(|l| {
            l.children_named("Executable")
                .filter(|e| e.attr("IsDevOnly").is_none_or(|v| !v.eq_ignore_ascii_case("true")))
                .filter_map(|e| {
                    let name = e.attr("Name")?.trim().to_string();
                    let pc = e.attr("TargetDeviceFamily").is_none_or(|f| f.eq_ignore_ascii_case("PC"));
                    (!name.is_empty()).then(|| (name, e.attr("Id").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()), pc))
                })
                .collect()
        })
        .unwrap_or_default();
    executables.sort_by_key(|e| !e.2);
    let attr = |n: &str| visuals.and_then(|v| v.attr(n)).map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    Some(GameConfig {
        identity_name,
        display_name: attr("DefaultDisplayName").filter(|s| !s.starts_with("ms-resource:")),
        executables: executables.into_iter().map(|(n, id, _)| (n, id)).collect(),
        store_id: root.child_text("StoreId").map(String::from),
        title_id: root.child_text("TitleId").map(String::from),
        logo: attr("Square150x150Logo").or_else(|| attr("StoreLogo")),
        splash: attr("SplashScreenImage"),
    })
}

/// `<Application Id=...>` values of an `appxmanifest.xml`, in order.
pub fn parse_manifest_app_ids(text: &str) -> Vec<String> {
    let Some(root) = xml::parse(text) else { return Vec::new() };
    root.child("Applications")
        .map(|apps| apps.children_named("Application").filter_map(|a| a.attr("Id")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_default()
}

/// `Name_Version_Arch_ResourceId_PublisherId` → `Name_PublisherId`.
/// Package names cannot contain `_`, so the split is unambiguous.
pub fn family_name(full_name: &str) -> Option<String> {
    let parts: Vec<&str> = full_name.split('_').collect();
    if parts.len() != 5 || parts[0].is_empty() || parts[4].is_empty() {
        return None;
    }
    Some(format!("{}_{}", parts[0], parts[4]))
}

/// Folder names listed in a `.GamingRoot` file: `RGBX`, a little-endian u32
/// count, then that many NUL-terminated UTF-16LE paths relative to the drive
/// root (normally `XboxGames`).
pub fn parse_gaming_root(bytes: &[u8]) -> Vec<String> {
    if bytes.len() < 8 || &bytes[..4] != b"RGBX" {
        return Vec::new();
    }
    let count = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let units: Vec<u16> = bytes[8..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    units
        .split(|&u| u == 0)
        .filter(|s| !s.is_empty())
        .take(count.min(32))
        .map(String::from_utf16_lossy)
        .map(|s| s.trim().trim_matches(['\\', '/']).to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Case-insensitive lookup of a file directly inside `dir`.
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
}

fn read_text(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Game folders on every drive's Xbox games root(s):
/// `<drive>:\<root>\<Title>\Content` holding a `MicrosoftGame.config`.
pub fn content_dirs_under(root: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path().join("Content"))
        .filter(|c| find_file(c, "MicrosoftGame.config").is_some())
        .collect();
    out.sort();
    out
}

/// Xbox games roots of every fixed drive, from `.GamingRoot` files.
pub fn gaming_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        let Ok(bytes) = std::fs::read(drive.join(".GamingRoot")) else { continue };
        for rel in parse_gaming_root(&bytes) {
            let p = drive.join(rel);
            if p.is_dir() {
                out.push(p);
            }
        }
    }
    out
}

/// Packages registered for the current user (read-only registry walk).
pub fn registered_packages() -> Vec<RegisteredPackage> {
    registry::subkeys_with_values(Hive::CurrentUser, REPOSITORY, View::Wow64_64)
        .into_iter()
        .filter_map(|(full_name, v)| {
            let root = registry::val(&v, "PackageRootFolder")?;
            Some(RegisteredPackage {
                root: PathBuf::from(root),
                display_name: registry::val(&v, "DisplayName").filter(|s| !s.starts_with('@') && !s.starts_with("ms-resource:")).map(String::from),
                full_name,
            })
        })
        .collect()
}

/// Is Gaming Services (which installs GDK games) present?
pub fn gaming_services_present() -> bool {
    !registry::subkeys(Hive::LocalMachine, r"SOFTWARE\Microsoft\GamingServices", View::Wow64_64).is_empty()
}

/// A game for one registered package, or `None` for non-games.
pub fn game_from_package(pkg: &RegisteredPackage) -> Option<DetectedGame> {
    let family = family_name(&pkg.full_name)?;
    let content = real_path(&pkg.root);
    let config = parse_game_config(&read_text(&find_file(&content, "MicrosoftGame.config")?)?)?;
    let manifest_ids = find_file(&content, "AppxManifest.xml").and_then(|p| read_text(&p)).map(|t| parse_manifest_app_ids(&t)).unwrap_or_default();
    // The shell id needs the manifest's Application Id; prefer the one the
    // config names for the PC executable.
    let app_id = config
        .executables
        .iter()
        .filter_map(|(_, id)| id.as_deref())
        .find(|id| manifest_ids.iter().any(|m| m.eq_ignore_ascii_case(id)))
        .map(String::from)
        .or_else(|| manifest_ids.first().cloned())?;
    let exe_path = config.executables.iter().map(|(n, _)| content.join(n)).find(|p| p.is_file());
    let name = config
        .display_name
        .clone()
        .or_else(|| pkg.display_name.clone())
        .unwrap_or_else(|| config.identity_name.clone());
    let asset = |rel: &Option<String>| rel.as_deref().and_then(|r| Some(content.join(r)).filter(|p| p.is_file()));
    let art = ArtHints {
        hero: asset(&config.splash),
        icon: asset(&config.logo),
        store_id: config.store_id.clone().filter(|id| !id.trim().is_empty()),
        ..Default::default()
    };
    Some(DetectedGame {
        source: Source::Xbox,
        source_id: family.clone(),
        name,
        install_dir: content,
        exe_path,
        launch: LaunchSpec::Url { url: format!(r"shell:AppsFolder\{family}!{app_id}") },
        // No documented per-game uninstall command exists; the Xbox app and
        // Settings handle it.
        uninstall: None,
        art,
        imported_playtime_secs: None,
        imported_last_played: None,
        update_state: Default::default(),
        account_id: None,
    })
}

/// Games among `packages`; `content_dirs` (from the games roots) are
/// reported back if no registered package points at them.
pub fn scan_packages(packages: &[RegisteredPackage], content_dirs: &[PathBuf]) -> (Vec<DetectedGame>, Vec<PathBuf>) {
    let mut games: Vec<DetectedGame> = Vec::new();
    for pkg in packages {
        if let Some(g) = game_from_package(pkg) {
            if !games.iter().any(|x| x.source_id == g.source_id) {
                games.push(g);
            }
        }
    }
    let registered: Vec<String> = games.iter().map(|g| path_key(&g.install_dir)).collect();
    let orphans = content_dirs.iter().filter(|d| !registered.contains(&path_key(&real_path(d)))).cloned().collect();
    games.sort_by_key(|g| g.name.to_lowercase());
    (games, orphans)
}

pub fn scan() -> (Vec<DetectedGame>, Vec<PathBuf>) {
    let dirs: Vec<PathBuf> = gaming_roots().iter().flat_map(|r| content_dirs_under(r)).collect();
    scan_packages(&registered_packages(), &dirs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const CONFIG: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Game configVersion="0">
  <Identity Name="Studio.CoolRacer" Publisher="CN=Studio" Version="3.1.0.0" />
  <ExecutableList>
    <!--Populated when the package is assembled-->
    <Executable Name="Tools\Editor.exe" Id="Editor" TargetDeviceFamily="PC" IsDevOnly="true" />
    <Executable Name="CoolRacerXbox.exe" Id="XboxOnly" TargetDeviceFamily="Scarlett" />
    <Executable Name="CoolRacer.exe" Id="Coolracer" OverrideDisplayName="Cool Racer" TargetDeviceFamily="PC" />
  </ExecutableList>
  <ShellVisuals DefaultDisplayName="Cool Racer" Square150x150Logo="Logo.png" SplashScreenImage="Splash.png" />
  <TitleId>7900C3C7</TitleId>
  <StoreId>9ABCDEFGHIJK</StoreId>
</Game>"#;

    const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
  <Identity Name="Studio.CoolRacer" Publisher="CN=Studio" Version="3.1.0.0" ProcessorArchitecture="x64" />
  <Applications>
    <Application Id="Coolracer" Executable="GameLaunchHelper.exe" EntryPoint="Windows.FullTrustApplication" />
  </Applications>
</Package>"#;

    #[test]
    fn parses_config_manifest_and_names() {
        let c = parse_game_config(CONFIG).unwrap();
        assert_eq!(c.identity_name, "Studio.CoolRacer");
        assert_eq!(c.display_name.as_deref(), Some("Cool Racer"));
        assert_eq!(c.executables[0], ("CoolRacer.exe".to_string(), Some("Coolracer".to_string())));
        assert_eq!(c.executables.len(), 2, "dev-only exe dropped");
        assert_eq!(c.store_id.as_deref(), Some("9ABCDEFGHIJK"));
        assert_eq!(c.title_id.as_deref(), Some("7900C3C7"));
        assert!(parse_game_config("<Package/>").is_none());
        assert_eq!(parse_manifest_app_ids(MANIFEST), vec!["Coolracer"]);
        assert_eq!(family_name("Microsoft.MinecraftUWP_1.26.6301.0_x64__8wekyb3d8bbwe").as_deref(), Some("Microsoft.MinecraftUWP_8wekyb3d8bbwe"));
        assert_eq!(family_name("bad"), None);
    }

    #[test]
    fn parses_gaming_root() {
        let mut b = b"RGBX".to_vec();
        b.extend(1u32.to_le_bytes());
        for u in "XboxGames".encode_utf16().chain([0]) {
            b.extend(u.to_le_bytes());
        }
        assert_eq!(parse_gaming_root(&b), vec!["XboxGames"]);
        let mut custom = b"RGBX".to_vec();
        custom.extend(1u32.to_le_bytes());
        for u in r"Games\Xbox Stuff\".encode_utf16().chain([0]) {
            custom.extend(u.to_le_bytes());
        }
        assert_eq!(parse_gaming_root(&custom), vec![r"Games\Xbox Stuff"]);
        assert!(parse_gaming_root(b"nope").is_empty());
    }

    #[test]
    fn scans_registered_games_and_skips_apps() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("XboxGames");
        let game = root.join("Cool Racer").join("Content");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("MicrosoftGame.Config"), CONFIG).unwrap();
        fs::write(game.join("appxmanifest.xml"), MANIFEST).unwrap();
        fs::write(game.join("CoolRacer.exe"), b"x").unwrap();
        fs::write(game.join("Logo.png"), b"x").unwrap();
        // Unregistered leftover install, a save folder, and a plain Store app.
        let orphan = root.join("Old Game").join("Content");
        fs::create_dir_all(&orphan).unwrap();
        fs::write(orphan.join("MicrosoftGame.config"), CONFIG.replace("Studio.CoolRacer", "Studio.Old")).unwrap();
        fs::create_dir_all(root.join("GameSave").join("wgs")).unwrap();
        let app = t.path().join("WindowsApps").join("Microsoft.WindowsCalculator");
        fs::create_dir_all(&app).unwrap();
        fs::write(app.join("AppxManifest.xml"), MANIFEST.replace("Coolracer", "App")).unwrap();

        let pkgs = vec![
            RegisteredPackage { full_name: "Studio.CoolRacer_3.1.0.0_x64__abc123".into(), root: game.clone(), display_name: Some("ignored".into()) },
            RegisteredPackage { full_name: "Microsoft.WindowsCalculator_11.0.0.0_x64__8wekyb3d8bbwe".into(), root: app, display_name: Some("Calculator".into()) },
        ];
        let dirs = content_dirs_under(&root);
        assert_eq!(dirs.len(), 2);
        let (games, orphans) = scan_packages(&pkgs, &dirs);
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.name, "Cool Racer");
        assert_eq!(g.source_id, "Studio.CoolRacer_abc123");
        assert_eq!(g.launch, LaunchSpec::Url { url: r"shell:AppsFolder\Studio.CoolRacer_abc123!Coolracer".into() });
        assert_eq!(path_key(&g.install_dir), path_key(&real_path(&game)));
        assert!(g.exe_path.as_ref().unwrap().ends_with("CoolRacer.exe"));
        assert!(g.uninstall.is_none());
        assert!(g.art.icon.is_some() && g.art.hero.is_none());
        assert_eq!(orphans, vec![orphan]);
    }
}
