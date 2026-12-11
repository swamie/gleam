//! Manual checks against the real machine.
//!
//! ```text
//! cargo run -p gleam-runtime --example try -- art <steam-app-id> [out-dir]
//! cargo run -p gleam-runtime --example try -- art-name "<game name>" [out-dir]
//! cargo run -p gleam-runtime --example try -- icon <exe> [out.png]
//! cargo run -p gleam-runtime --example try -- watch <exe-or-install-dir> [seconds]
//! cargo run -p gleam-runtime --example try -- run <exe> [args...]
//! cargo run -p gleam-runtime --example try -- url <url>
//! cargo run -p gleam-runtime --example try -- open <folder>
//! ```

use gleam_core::{ArtHints, LaunchSpec, Source};
use gleam_runtime::art::{self, ArtRequest};
use gleam_runtime::launch;
use gleam_runtime::monitor::{Monitor, Tracked};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned();
    match arg(0).as_deref() {
        Some("art") => {
            let id: u32 = arg(1).and_then(|s| s.parse().ok()).expect("usage: art <steam-app-id> [out-dir]");
            let hints = ArtHints { steam_app_id: Some(id), ..ArtHints::default() };
            resolve(format!("steam-{id}"), String::new(), Source::Steam, hints, None, arg(2));
        }
        Some("art-name") => {
            let name = arg(1).expect("usage: art-name <name> [out-dir]");
            resolve("by-name".into(), name, Source::Standalone, ArtHints::default(), None, arg(2));
        }
        Some("icon") => {
            let exe = PathBuf::from(arg(1).expect("usage: icon <exe> [out.png]"));
            let out = arg(2).map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("gleam-icon.png"));
            let started = Instant::now();
            match art::extract_icon_png(&exe) {
                Some(png) => {
                    std::fs::write(&out, &png).expect("write");
                    let (w, h) = image_size(&png);
                    println!("{} -> {} ({w}x{h}, {} bytes, {:?})", exe.display(), out.display(), png.len(), started.elapsed());
                }
                None => println!("no icon could be extracted from {}", exe.display()),
            }
        }
        Some("watch") => {
            let target = PathBuf::from(arg(1).expect("usage: watch <exe-or-dir> [seconds]"));
            let secs: u64 = arg(2).and_then(|s| s.parse().ok()).unwrap_or(30);
            let tracked = if target.is_dir() {
                Tracked { id: "target".into(), install_dir: Some(target.clone()), exe_path: None }
            } else {
                Tracked { id: "target".into(), install_dir: None, exe_path: Some(target.clone()) }
            };
            let t0 = Instant::now();
            let monitor = Monitor::spawn(Duration::from_secs(1), move |e| {
                println!("[{:>6.2}s] {e:?}", t0.elapsed().as_secs_f64());
            });
            monitor.set_tracked(vec![tracked]);
            println!("watching {} for {secs} s (interval 1 s)", target.display());
            std::thread::sleep(Duration::from_secs(secs));
            println!("running at exit: {:?}", monitor.running());
        }
        Some("run") => {
            let path = PathBuf::from(arg(1).expect("usage: run <exe> [args...]"));
            let spec = LaunchSpec::Exe { path, args: args[2..].to_vec(), cwd: None };
            report(launch::run(&spec));
        }
        Some("echo-test") => {
            // Runs the args_echo example through launch::run with awkward
            // arguments and checks they arrive unchanged.
            let path = PathBuf::from(arg(1).expect("usage: echo-test <path to args_echo.exe>"));
            let tricky: Vec<String> = ["plain", "two words", "", "C:\\Program Files\\", "say \"hi\"", "a\\\\\"b", "ünï cødé", "a&b|c"]
                .iter()
                .map(|s| s.to_string())
                .collect();
            let out = std::env::temp_dir().join("args_echo.txt");
            let _ = std::fs::remove_file(&out);
            let spec = LaunchSpec::Exe { path: path.clone(), args: tricky.clone(), cwd: None };
            report(launch::run(&spec));
            let deadline = Instant::now() + Duration::from_secs(10);
            while !out.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(100));
            }
            std::thread::sleep(Duration::from_millis(200));
            let text = std::fs::read_to_string(&out).unwrap_or_default();
            print!("{text}");
            let expected = format!("args={tricky:?}");
            println!("args match: {}", text.lines().any(|l| l == expected));
            let parent = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
            println!("cwd is exe folder: {}", text.lines().next() == Some(&format!("cwd={parent}")));
        }
        Some("url") => report(launch::run(&LaunchSpec::Url { url: arg(1).expect("usage: url <url>") })),
        Some("open") => report(launch::open_folder(Path::new(&arg(1).expect("usage: open <folder>")))),
        _ => eprintln!("commands: art <app-id> | art-name <name> | icon <exe> | watch <path> [secs] | run <exe> [args] | url <url> | open <dir>"),
    }
}

fn resolve(key: String, name: String, source: Source, hints: ArtHints, exe: Option<PathBuf>, out: Option<String>) {
    let dir = out.map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("gleam-art-try"));
    let req = ArtRequest { key, name, source, source_id: String::new(), exe_path: exe, hints };
    for pass in ["first", "second (cached)"] {
        let started = Instant::now();
        let got = art::resolve(&req, &dir, true);
        println!("{pass} pass took {:?}", started.elapsed());
        for (slot, path) in [("hero", &got.hero), ("cover", &got.cover), ("icon", &got.icon)] {
            match path {
                Some(p) => {
                    let bytes = std::fs::read(p).unwrap_or_default();
                    let (w, h) = image_size(&bytes);
                    println!("  {slot:5} {} ({} bytes, {w}x{h})", p.display(), bytes.len());
                }
                None => println!("  {slot:5} -"),
            }
        }
    }
}

fn image_size(bytes: &[u8]) -> (u32, u32) {
    image_dims(bytes).unwrap_or((0, 0))
}

/// Width/height from a PNG or JPEG header, without extra dependencies.
fn image_dims(b: &[u8]) -> Option<(u32, u32)> {
    if b.starts_with(b"\x89PNG") && b.len() > 24 {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some((w, h));
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < b.len() {
            if b[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = b[i + 1];
            let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
            if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
                let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
                return Some((w, h));
            }
            i += 2 + len;
        }
    }
    None
}

fn report(result: Result<(), gleam_runtime::RuntimeError>) {
    match result {
        Ok(()) => println!("ok"),
        Err(e) => println!("error: {e}"),
    }
}
