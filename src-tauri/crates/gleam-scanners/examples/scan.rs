//! Prints what the scanners find on this machine.
//!
//! cargo run -p gleam-scanners --example scan [-- <folder or exe> ...]
//! Extra arguments: folders are run through `scan_folder`, files through
//! `standalone_from_exe`.

use gleam_core::{DetectedGame, LaunchSpec, LauncherAccount, Source};
use std::path::Path;

fn launch(l: &LaunchSpec) -> String {
    match l {
        LaunchSpec::Url { url } => url.clone(),
        LaunchSpec::Exe { path, args, cwd } => {
            let mut s = format!("{} {:?}", path.display(), args);
            if let Some(c) = cwd {
                s.push_str(&format!(" (cwd {})", c.display()));
            }
            s
        }
    }
}

/// Accounts are shown as "account A/B/C" (the order of `accounts()`) so the
/// output never contains real account names or ids.
fn account_label(id: &Option<String>, accounts: &[LauncherAccount]) -> String {
    match id {
        None => "-".into(),
        Some(id) => match accounts.iter().position(|a| &a.id == id) {
            Some(i) => format!("account {}", (b'A' + i as u8) as char),
            None => "an account not on this PC".into(),
        },
    }
}

fn print_game(g: &DetectedGame, accounts: &[LauncherAccount]) {
    println!("  - {}  [{}]", g.name, g.source_id);
    println!("      update:    {}   owner: {}", g.update_state.as_str(), account_label(&g.account_id, accounts));
    println!("      dir:       {}", g.install_dir.display());
    println!("      exe:       {}", g.exe_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "-".into()));
    println!("      launch:    {}", launch(&g.launch));
    println!("      uninstall: {}", g.uninstall.as_ref().map(launch).unwrap_or_else(|| "-".into()));
    let a = &g.art;
    let show = |p: &Option<std::path::PathBuf>| p.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "-".into());
    if a.hero.is_some() || a.cover.is_some() || a.icon.is_some() || a.steam_app_id.is_some() {
        println!("      art:       appid={:?} hero={} cover={} icon={} logo={} {:?}", a.steam_app_id, show(&a.hero), show(&a.cover), show(&a.icon), show(&a.logo), a.logo_layout);
    }
    if g.imported_playtime_secs.is_some() || g.imported_last_played.is_some() {
        println!(
            "      imported:  playtime={} last_played={:?}",
            g.imported_playtime_secs.map(|s| format!("{:.1}h", s as f64 / 3600.0)).unwrap_or_else(|| "-".into()),
            g.imported_last_played
        );
    }
}

fn main() {
    println!("== detect_all");
    for s in gleam_scanners::detect_all() {
        println!(
            "{:<11} installed={} client={} detail={}",
            s.source.display_name(),
            s.installed,
            s.client_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "-".into()),
            s.detail.unwrap_or_default()
        );
    }
    for source in Source::LIBRARIES.into_iter().chain([Source::Standalone]) {
        let accounts = gleam_scanners::accounts(source);
        println!("\n== scan({})", source.as_str());
        for (i, a) in accounts.iter().enumerate() {
            println!("  account {}: remembered={} active={}", (b'A' + i as u8) as char, a.remembered, a.active);
        }
        match gleam_scanners::scan(source) {
            Ok(games) => {
                println!("  {} game(s)", games.len());
                games.iter().for_each(|g| print_game(g, &accounts));
            }
            Err(e) => println!("  error: {e}"),
        }
    }
    for arg in std::env::args().skip(1) {
        let p = Path::new(&arg);
        if p.is_dir() {
            println!("\n== scan_folder({arg})");
            match gleam_scanners::scan_folder(p) {
                Ok(games) => {
                    println!("  {} game(s)", games.len());
                    games.iter().for_each(|g| print_game(g, &[]));
                }
                Err(e) => println!("  error: {e}"),
            }
        } else {
            println!("\n== standalone_from_exe({arg})");
            match gleam_scanners::standalone_from_exe(p) {
                Ok(g) => print_game(&g, &[]),
                Err(e) => println!("  error: {e}"),
            }
        }
    }
}
