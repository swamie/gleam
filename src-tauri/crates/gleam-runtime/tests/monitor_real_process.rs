//! Watches a real, short-lived process (`ping -n 6 127.0.0.1`, about five
//! seconds) and checks the Started -> Tick... -> Stopped sequence.
#![cfg(windows)]

use gleam_runtime::monitor::{Monitor, MonitorEvent, Tracked};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn tracks_a_real_process_from_start_to_stop() {
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let ping = PathBuf::from(system_root).join("System32").join("PING.EXE");
    assert!(ping.is_file(), "{} missing", ping.display());

    let (tx, rx) = mpsc::channel();
    let monitor = Monitor::spawn(Duration::from_millis(250), move |e| {
        let _ = tx.send((Instant::now(), e));
    });
    monitor.set_tracked(vec![Tracked { id: "ping".into(), install_dir: None, exe_path: Some(ping.clone()) }]);
    std::thread::sleep(Duration::from_millis(600));
    assert!(monitor.running().is_empty(), "a ping process was already running");

    let started_at = Instant::now();
    let mut child = Command::new(&ping)
        .args(["-n", "6", "127.0.0.1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn ping");

    let mut events = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut saw_running = false;
    loop {
        let (at, event) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).expect("timed out");
        if matches!(event, MonitorEvent::Started { .. }) {
            saw_running = monitor.running() == vec!["ping".to_string()];
        }
        let done = matches!(event, MonitorEvent::Stopped { .. });
        events.push((at, event));
        if done {
            break;
        }
    }
    let status = child.wait().expect("wait");
    let lifetime = started_at.elapsed();
    assert!(status.success());
    assert!(saw_running, "running() should list the game while it runs");
    assert!(monitor.running().is_empty());

    assert_eq!(events.first().map(|e| &e.1), Some(&MonitorEvent::Started { id: "ping".into() }));
    assert_eq!(events.last().map(|e| &e.1), Some(&MonitorEvent::Stopped { id: "ping".into() }));
    let middle = &events[1..events.len() - 1];
    assert!(middle.len() >= 10, "expected many ticks, got {}", middle.len());
    let mut total = 0;
    for (_, e) in middle {
        match e {
            MonitorEvent::Tick { id, secs } => {
                assert_eq!(id, "ping");
                total += secs;
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    // ping -n 6 runs ~5 s; ticks cover first sighting .. last sighting, so a
    // little less than the lifetime, rounded down to whole seconds.
    eprintln!("ticks: {}, total {} s, process lifetime {:?}", middle.len(), total, lifetime);
    assert!((4..=6).contains(&total), "total {total} s");
    assert!(total <= lifetime.as_secs());
}
