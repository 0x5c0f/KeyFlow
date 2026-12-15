//! Windows single-instance, PID tracking and stop-request helpers.
//!
//! The stop signal is implemented as a request file under
//! `%LOCALAPPDATA%\keyflow\stop.request` which the running daemon polls.
//! Unlike named events/mutexes, this works regardless of the process
//! integrity level (elevated vs. medium) and across terminal/desktop sessions
//! of the same user.

use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

const MUTEX_NAME: &str = "Local\\KeyFlowAgentInstance";
const PID_FILE: &str = "keyflow.pid";
const STOP_REQUEST_FILE: &str = "stop.request";

static INSTANCE_HANDLE: AtomicIsize = AtomicIsize::new(0);

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn state_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("keyflow")
}

fn pid_path() -> PathBuf {
    state_dir().join(PID_FILE)
}

fn stop_request_path() -> PathBuf {
    state_dir().join(STOP_REQUEST_FILE)
}

/// Create the single-instance mutex. Returns Err if another daemon is running
/// in this session.
pub fn ensure_single_instance() -> Result<(), String> {
    // SAFETY: mutex name is a live NUL-terminated UTF-16 string; CreateMutexW returns a handle/null and GetLastError is read immediately.
    unsafe {
        let name = to_wide_null(MUTEX_NAME);
        let handle = CreateMutexW(ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            return Err(format!(
                "CreateMutexW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let err = GetLastError();
        if err == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            return Err("KeyFlow is already running".to_string());
        }
        INSTANCE_HANDLE.store(handle as isize, Ordering::SeqCst);
    }
    Ok(())
}

/// Write the current process PID and config path so `keyflow stop/status`
/// can find it and report the configuration actually in use.
pub fn write_pid_file(config_path: &Path) {
    let dir = state_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    // SAFETY: no arguments or pointers; returns the current process ID.
    let pid = unsafe { GetCurrentProcessId() };
    let content = format!("{pid}\n{}\n", config_path.display());
    let _ = fs::write(pid_path(), content);
}

pub fn remove_pid_file() {
    let _ = fs::remove_file(pid_path());
}

pub fn read_pid() -> Option<u32> {
    fs::read_to_string(pid_path()).ok().and_then(|s| {
        s.lines()
            .next()
            .and_then(|line| line.trim().parse::<u32>().ok())
    })
}

/// Config path recorded by the running agent/daemon.
pub fn read_agent_config() -> Option<PathBuf> {
    fs::read_to_string(pid_path()).ok().and_then(|s| {
        s.lines()
            .nth(1)
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
    })
}

fn process_image_name(pid: u32) -> Option<String> {
    // SAFETY: OpenProcess returns a handle/null; QueryFullProcessImageNameW writes into the live stack buffer with the supplied capacity; handle is closed on both paths.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
        let _ = CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..size as usize]).to_ascii_lowercase())
    }
}

fn looks_like_keyflow(image: &str) -> bool {
    image.ends_with("keyflow-agent.exe") || image.ends_with("keyflow.exe")
}

/// PID of the running KeyFlow daemon/agent, if the recorded process is alive
/// and is actually a KeyFlow executable.
pub fn running_pid() -> Option<u32> {
    let pid = read_pid()?;
    let image = process_image_name(pid)?;
    if looks_like_keyflow(&image) {
        Some(pid)
    } else {
        None
    }
}

/// A stop request seen by the daemon monitor loop.
pub fn consume_stop_request() -> bool {
    let path = stop_request_path();
    if path.exists() {
        let _ = fs::remove_file(&path);
        true
    } else {
        false
    }
}

fn write_stop_request() -> Result<(), String> {
    let dir = state_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create state dir: {e}"))?;
    fs::write(stop_request_path(), b"stop")
        .map_err(|e| format!("Failed to write stop request: {e}"))
}

fn clear_stop_request() {
    let _ = fs::remove_file(stop_request_path());
}

fn terminate_pid(pid: u32) -> bool {
    // SAFETY: OpenProcess returns a handle/null for the given PID; TerminateProcess is only called with a non-null handle which is closed afterwards.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return false;
        }
        let ok = TerminateProcess(handle, 1);
        let _ = CloseHandle(handle);
        ok != 0
    }
}

/// Result of a stop attempt.
#[derive(Debug, PartialEq, Eq)]
pub enum StopOutcome {
    /// The running agent consumed the stop request and exited.
    Stopped,
    /// The agent did not react in time and was terminated (PID).
    Terminated(u32),
    /// No KeyFlow daemon/agent is running.
    NotRunning,
    /// The process exists but could not be stopped (permission denied etc.).
    Failed(String),
}

/// Ask a running agent/daemon to stop gracefully, with a terminate fallback.
pub fn stop_running_agent() -> StopOutcome {
    let Some(pid) = running_pid() else {
        clear_stop_request();
        return StopOutcome::NotRunning;
    };

    if let Err(e) = write_stop_request() {
        return StopOutcome::Failed(e);
    }

    // Wait for the daemon to consume the request (it polls every 100ms) and
    // exit.
    let deadline = Instant::now() + Duration::from_millis(2500);
    while Instant::now() < deadline {
        if running_pid().is_none() {
            return StopOutcome::Stopped;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    // The process did not exit; terminate it as a fallback.
    clear_stop_request();
    if terminate_pid(pid) {
        // Give the OS a moment to reap the process, then clean up PID file.
        std::thread::sleep(Duration::from_millis(100));
        remove_pid_file();
        StopOutcome::Terminated(pid)
    } else {
        StopOutcome::Failed(format!(
            "Agent process {pid} did not respond and could not be terminated (try running as administrator)"
        ))
    }
}
