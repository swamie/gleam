//! Process and window helpers: finding launcher processes, closing a running
//! game, and minimising launcher windows. Nothing here touches the disk.

use super::RuntimeError;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// One running process.
#[derive(Debug, Clone)]
pub struct Proc {
    pub pid: u32,
    /// Lower-cased file name without `.exe`.
    pub stem: String,
    /// `None` when the path can't be read (protected processes).
    pub exe: Option<PathBuf>,
}

/// A snapshot of the process list (names and executable paths only).
pub fn list() -> Vec<Proc> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    system
        .processes()
        .values()
        .map(|p| Proc {
            pid: p.pid().as_u32(),
            stem: stem(&p.name().to_string_lossy()),
            exe: p.exe().filter(|e| !e.as_os_str().is_empty()).map(|e| e.to_path_buf()),
        })
        .collect()
}

pub(crate) fn stem(name: &str) -> String {
    let lower = name.to_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

/// How a "stop game" request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StopOutcome {
    /// Nothing was running.
    NotRunning,
    /// Every process exited after being asked to close.
    Closed,
    /// At least one process ignored the request and was ended forcibly.
    Forced,
}

/// Closes the given processes: first by asking their windows to close (the
/// same as clicking the X), then, for whatever is still alive after `grace`,
/// by ending the process. Fails when a process cannot be ended at all
/// (typically one protected by anti-cheat or running as administrator).
pub fn stop(pids: &[u32], grace: Duration) -> Result<StopOutcome, RuntimeError> {
    let alive: Vec<u32> = pids.iter().copied().filter(|p| sys::is_alive(*p)).collect();
    if alive.is_empty() {
        return Ok(StopOutcome::NotRunning);
    }
    sys::request_close(&alive);

    let deadline = Instant::now() + grace;
    loop {
        if alive.iter().all(|p| !sys::is_alive(*p)) {
            return Ok(StopOutcome::Closed);
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    let mut refused = 0;
    for pid in alive.iter().copied().filter(|p| sys::is_alive(*p)) {
        if !sys::terminate(pid) {
            refused += 1;
        }
    }
    // Give Windows a moment to tear the processes down before judging.
    std::thread::sleep(Duration::from_millis(400));
    if refused > 0 && alive.iter().any(|p| sys::is_alive(*p)) {
        return Err(RuntimeError::Other(
            "Windows would not let Gleam close this game (it may be protected by anti-cheat or running as administrator). Close it from inside the game."
                .into(),
        ));
    }
    Ok(StopOutcome::Forced)
}

/// Minimises every ordinary top-level window owned by `pids` without giving
/// it focus. Returns how many windows were minimised.
pub fn minimise_windows(pids: &[u32]) -> usize {
    if pids.is_empty() {
        return 0;
    }
    sys::minimise(pids)
}

/// True when one of `pids` owns a visible top-level window.
pub fn has_visible_window(pids: &[u32]) -> bool {
    !pids.is_empty() && sys::has_window(pids)
}

#[cfg(windows)]
mod sys {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_TIMEOUT, WPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, PostMessageW, ShowWindowAsync, GWL_EXSTYLE, GW_OWNER, SW_SHOWMINNOACTIVE, WM_CLOSE,
        WS_EX_TOOLWINDOW,
    };

    struct Search<'a> {
        pids: &'a [u32],
        found: Vec<HWND>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` is the `Search` passed to EnumWindows below, which
        // outlives the enumeration.
        let search = &mut *(lparam.0 as *mut Search);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if search.pids.contains(&pid) && IsWindowVisible(hwnd).as_bool() {
            search.found.push(hwnd);
        }
        BOOL(1)
    }

    /// Visible top-level windows owned by any of `pids`.
    fn windows_of(pids: &[u32]) -> Vec<HWND> {
        let mut search = Search { pids, found: Vec::new() };
        // SAFETY: the callback only runs during this call.
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut search as *mut Search as isize));
        }
        search.found
    }

    pub fn has_window(pids: &[u32]) -> bool {
        !windows_of(pids).is_empty()
    }

    pub fn request_close(pids: &[u32]) {
        for hwnd in windows_of(pids) {
            // SAFETY: posting a message to a window handle is always sound;
            // a stale handle just makes the call fail.
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn minimise(pids: &[u32]) -> usize {
        let mut count = 0;
        for hwnd in windows_of(pids) {
            // SAFETY: read-only window queries followed by an async show request.
            unsafe {
                let owned = GetWindow(hwnd, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false);
                let tool = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
                let untitled = GetWindowTextLengthW(hwnd) == 0;
                if owned || tool || untitled || IsIconic(hwnd).as_bool() {
                    continue;
                }
                if ShowWindowAsync(hwnd, SW_SHOWMINNOACTIVE).as_bool() {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn is_alive(pid: u32) -> bool {
        // SAFETY: plain handle open / wait / close.
        unsafe {
            match OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(handle) => {
                    let alive = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
                    let _ = CloseHandle(handle);
                    alive
                }
                // Access denied means it exists but is protected; anything
                // else (invalid parameter) means the pid is gone.
                Err(e) => e.code() == windows::core::HRESULT::from_win32(5),
            }
        }
    }

    pub fn terminate(pid: u32) -> bool {
        // SAFETY: plain handle open / terminate / close.
        unsafe {
            match OpenProcess(PROCESS_TERMINATE, false, pid) {
                Ok(handle) => {
                    let ok = TerminateProcess(handle, 1).is_ok();
                    let _ = CloseHandle(handle);
                    ok
                }
                Err(_) => false,
            }
        }
    }
}

#[cfg(not(windows))]
mod sys {
    pub fn has_window(_pids: &[u32]) -> bool {
        false
    }
    pub fn request_close(_pids: &[u32]) {}
    pub fn minimise(_pids: &[u32]) -> usize {
        0
    }
    pub fn is_alive(_pid: u32) -> bool {
        false
    }
    pub fn terminate(_pid: u32) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_are_lower_case_without_extension() {
        assert_eq!(stem("Battle.net.exe"), "battle.net");
        assert_eq!(stem("steamwebhelper.EXE"), "steamwebhelper");
        assert_eq!(stem("Riot Client"), "riot client");
    }

    #[test]
    fn stopping_nothing_reports_not_running() {
        // Pid 0 is the idle process and can never be opened; an absurd pid is gone.
        assert_eq!(stop(&[], Duration::from_millis(10)).unwrap(), StopOutcome::NotRunning);
        assert_eq!(stop(&[0xFFFF_FFF0], Duration::from_millis(10)).unwrap(), StopOutcome::NotRunning);
    }

    #[cfg(windows)]
    #[test]
    fn a_windowless_process_is_force_closed_after_the_grace_period() {
        // `ping` has no window to close, so only the forced path can end it.
        let mut child = std::process::Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("spawn ping");
        let outcome = stop(&[child.id()], Duration::from_millis(300)).unwrap();
        assert_eq!(outcome, StopOutcome::Forced);
        let status = child.wait().expect("wait");
        assert!(!status.success());
    }

    #[test]
    fn the_process_list_contains_this_test() {
        let me = std::process::id();
        assert!(list().iter().any(|p| p.pid == me));
    }
}
