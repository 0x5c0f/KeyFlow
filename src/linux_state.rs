//! Linux daemon state: single-instance lock and status information.
//!
//! The state file lives in `$XDG_RUNTIME_DIR/keyflow` (created and cleaned by
//! systemd's `RuntimeDirectory=keyflow` when running as a user service), with
//! a fallback to `$XDG_STATE_HOME/keyflow` or `~/.local/state/keyflow`.
//! It contains the daemon PID and the absolute config path in two lines, and
//! is held under an exclusive advisory file lock while the daemon runs.

use std::fs::{self, File, OpenOptions, Permissions, TryLockError};
use std::io::{Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const PID_FILE: &str = "keyflow.pid";
const ACQUIRE_RETRIES: usize = 8;

fn state_dir() -> PathBuf {
    if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !runtime.is_empty() {
            return PathBuf::from(runtime).join("keyflow");
        }
    }
    if let Some(state) = std::env::var_os("XDG_STATE_HOME") {
        if !state.is_empty() {
            return PathBuf::from(state).join("keyflow");
        }
    }
    if let Some(home) = dirs::home_dir() {
        return home.join(".local/state/keyflow");
    }
    PathBuf::from(".keyflow")
}

fn pid_path_in(dir: &Path) -> PathBuf {
    dir.join(PID_FILE)
}

fn read_pid_from(path: &Path) -> Option<u32> {
    fs::read_to_string(path).ok().and_then(|s| {
        s.lines()
            .next()
            .and_then(|line| line.trim().parse::<u32>().ok())
    })
}

pub fn read_pid() -> Option<u32> {
    read_pid_from(&pid_path_in(&state_dir()))
}

/// Config path recorded by the running daemon.
pub fn read_agent_config() -> Option<PathBuf> {
    fs::read_to_string(pid_path_in(&state_dir()))
        .ok()
        .and_then(|s| {
            s.lines()
                .nth(1)
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
        })
}

fn process_is_keyflow(pid: u32) -> bool {
    // `/proc/<pid>/comm` is truncated to 15 chars but "keyflow" fits.
    if let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm")) {
        let comm = comm.trim();
        if comm == "keyflow" || comm.starts_with("keyflow") {
            return true;
        }
    }
    if let Ok(exe) = fs::read_link(format!("/proc/{pid}/exe")) {
        if let Some(name) = exe.file_name().and_then(|n| n.to_str()) {
            return name.starts_with("keyflow");
        }
    }
    false
}

fn same_file(file: &File, path: &Path) -> bool {
    let Ok(file_meta) = file.metadata() else {
        return false;
    };
    let Ok(path_meta) = fs::metadata(path) else {
        return false;
    };
    file_meta.dev() == path_meta.dev() && file_meta.ino() == path_meta.ino()
}

fn state_is_locked(path: &Path) -> bool {
    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        Err(_) => false,
    }
}

fn running_pid_in(dir: &Path) -> Option<u32> {
    let path = pid_path_in(dir);
    if !path.exists() {
        return None;
    }
    let pid = read_pid_from(&path)?;
    if !process_is_keyflow(pid) {
        return None;
    }
    if state_is_locked(&path) {
        Some(pid)
    } else {
        None
    }
}

/// PID of the running daemon, if the state file is locked by a live KeyFlow
/// process.
pub fn running_pid() -> Option<u32> {
    running_pid_in(&state_dir())
}

fn ensure_state_dir(dir: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true).mode(0o700);
    builder
        .create(dir)
        .map_err(|e| format!("Failed to create state dir {}: {e}", dir.display()))?;
    // Tighten permissions if the directory already existed with a looser mode.
    fs::set_permissions(dir, Permissions::from_mode(0o700))
        .map_err(|e| format!("Failed to set permissions on {}: {e}", dir.display()))?;
    Ok(())
}

/// Guard returned by [`acquire`], removing the state file on normal exit.
///
/// The `File` field keeps the exclusive advisory lock held until the guard is
/// dropped (field drop happens after `Drop::drop`).
#[derive(Debug)]
pub struct StateGuard {
    path: PathBuf,
    _file: File,
}

impl Drop for StateGuard {
    fn drop(&mut self) {
        // Only remove the path if it still refers to the inode we locked;
        // never unlink a state file owned by a newer process.
        if same_file(&self._file, &self.path) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn acquire_in(dir: &Path, config_path: &Path) -> Result<StateGuard, String> {
    ensure_state_dir(dir)?;
    let path = pid_path_in(dir);

    for _ in 0..ACQUIRE_RETRIES {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(&path)
            .map_err(|e| format!("Failed to open state file {}: {e}", path.display()))?;

        match file.try_lock() {
            Ok(()) => {
                // The path may have been unlinked/replaced between open() and
                // try_lock(). Verify the locked fd still names the current
                // path; otherwise release and retry so only one live inode can
                // ever hold the instance lock.
                if !same_file(&file, &path) {
                    drop(file);
                    continue;
                }
                file.set_permissions(Permissions::from_mode(0o600))
                    .map_err(|e| {
                        format!(
                            "Failed to set permissions on state file {}: {e}",
                            path.display()
                        )
                    })?;
                let pid = std::process::id();
                let content = format!("{pid}\n{}\n", config_path.display());
                file.set_len(0)
                    .and_then(|_| file.seek(SeekFrom::Start(0)).map(|_| ()))
                    .and_then(|_| file.write_all(content.as_bytes()))
                    .and_then(|_| file.flush())
                    .map_err(|e| format!("Failed to write state file {}: {e}", path.display()))?;
                return Ok(StateGuard { path, _file: file });
            }
            Err(TryLockError::WouldBlock) => {
                let existing = read_pid_from(&path);
                return Err(match existing {
                    Some(pid) => format!("KeyFlow daemon is already running (pid {pid})"),
                    None => "KeyFlow daemon is already running".to_string(),
                });
            }
            Err(TryLockError::Error(e)) => {
                return Err(format!("Failed to lock state file {}: {e}", path.display()));
            }
        }
    }

    Err("Failed to acquire single-instance state file (contended); please retry".to_string())
}

/// Acquire the single-instance lock/state file for this daemon.
pub fn acquire(config_path: &Path) -> Result<StateGuard, String> {
    acquire_in(&state_dir(), config_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "keyflow-linux-state-{}-{}-{}",
            std::process::id(),
            tag,
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn acquire_is_single_instance_and_cleans_up() {
        let dir = temp_dir("single");
        let config = Path::new("/tmp/keyflow-test.toml");
        let guard = acquire_in(&dir, config).expect("first acquire should succeed");
        assert_eq!(running_pid_in(&dir), Some(std::process::id()));
        assert_eq!(read_pid_from(&pid_path_in(&dir)), Some(std::process::id()));

        let err = acquire_in(&dir, config).expect_err("second acquire should fail");
        assert!(err.contains("already running"), "unexpected error: {err}");

        drop(guard);
        assert!(!pid_path_in(&dir).exists());
        assert_eq!(running_pid_in(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_pid_file_is_ignored_and_replaced() {
        let dir = temp_dir("stale");
        fs::create_dir_all(&dir).unwrap();
        fs::write(pid_path_in(&dir), "999999\n/tmp/stale.toml\n").unwrap();
        assert_eq!(running_pid_in(&dir), None);

        let guard = acquire_in(&dir, Path::new("/tmp/active.toml")).unwrap();
        assert_eq!(running_pid_in(&dir), Some(std::process::id()));
        let content = fs::read_to_string(pid_path_in(&dir)).unwrap();
        assert!(content.contains("/tmp/active.toml"));
        drop(guard);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_dir_and_file_permissions_are_restricted() {
        use std::os::unix::fs::MetadataExt;
        let dir = temp_dir("perm");
        let guard = acquire_in(&dir, Path::new("/tmp/perm.toml")).unwrap();
        let dir_mode = fs::metadata(&dir).unwrap().mode() & 0o777;
        let file_mode = fs::metadata(pid_path_in(&dir)).unwrap().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);
        drop(guard);
        let _ = fs::remove_dir_all(&dir);
    }
}
