//! Per-user autostart management.
//!
//! On Windows this uses `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
//! (no administrator privileges needed) to launch `keyflow-agent.exe` in the
//! interactive user session at logon. A Windows service is intentionally not
//! used because Session 0 isolation prevents services from injecting input
//! into user desktop applications.

#[cfg(not(target_os = "windows"))]
use anyhow::Result;

#[cfg(not(target_os = "windows"))]
pub fn install() -> Result<()> {
    anyhow::bail!("autostart is currently implemented for Windows only; use systemd on Linux")
}

#[cfg(not(target_os = "windows"))]
pub fn uninstall() -> Result<()> {
    anyhow::bail!("autostart is currently implemented for Windows only; use systemd on Linux")
}

#[cfg(not(target_os = "windows"))]
pub fn status() -> Result<()> {
    anyhow::bail!("autostart is currently implemented for Windows only; use systemd on Linux")
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use anyhow::{bail, Result};
    use std::path::PathBuf;
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "KeyFlow";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn agent_path() -> Result<PathBuf> {
        let exe = std::env::current_exe()?;
        let candidate = exe.with_file_name("keyflow-agent.exe");
        if candidate.exists() {
            Ok(candidate)
        } else {
            bail!(
                "keyflow-agent.exe not found next to {}; build/install the package that includes keyflow-agent.exe",
                exe.display()
            )
        }
    }

    fn open_run_key(access: u32) -> Result<HKEY> {
        let subkey = to_wide(RUN_KEY);
        let mut hkey: HKEY = ptr::null_mut();
        // SAFETY: HKEY_CURRENT_USER is a predefined valid key, subkey is a live NUL-terminated UTF-16 string, and hkey is a valid out pointer.
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut hkey) };
        if rc != ERROR_SUCCESS {
            bail!("RegOpenKeyExW failed with error {rc}");
        }
        Ok(hkey)
    }

    pub fn install() -> Result<()> {
        let agent = agent_path()?;
        let mut command = format!("\"{}\" --managed", agent.display());
        let config_override = crate::config::path_override();
        if let Some(cfg) = &config_override {
            command.push_str(&format!(" --config \"{}\"", cfg.display()));
        }
        let value_name = to_wide(VALUE_NAME);
        let data: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: data is a live local Vec<u16>; reinterpreting its initialized elements as bytes is valid (alignment 1) and the slice is used only while data is alive.
        let data_bytes = unsafe {
            std::slice::from_raw_parts(
                data.as_ptr() as *const u8,
                data.len() * std::mem::size_of::<u16>(),
            )
        };

        let hkey = open_run_key(KEY_SET_VALUE)?;
        // SAFETY: hkey is a valid open key, value_name and data_bytes point to live buffers, and REG_SZ expects a NUL-terminated UTF-16 string.
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data_bytes.as_ptr(),
                data_bytes.len() as u32,
            )
        };
        // SAFETY: hkey was successfully opened by open_run_key and is closed exactly once here.
        unsafe {
            RegCloseKey(hkey);
        }
        if rc != ERROR_SUCCESS {
            bail!("RegSetValueExW failed with error {rc}");
        }
        println!("Autostart enabled: {command}");

        // Try to start the agent immediately as well (if not already running).
        if let Some(pid) = crate::windows_ipc::running_pid() {
            println!("KeyFlow agent is already running (pid {pid}).");
        } else {
            let mut cmd = std::process::Command::new(&agent);
            cmd.arg("--managed");
            if let Some(cfg) = &config_override {
                cmd.arg("--config").arg(cfg);
            }
            match cmd.spawn() {
                Ok(child) => {
                    let pid = child.id();
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    if crate::windows_ipc::running_pid().is_some() {
                        println!("KeyFlow agent started (pid {pid}).");
                    } else {
                        println!("Warning: KeyFlow agent exited immediately.");
                        println!(
                            "Possible causes: non-interactive session (RegisterHotKey needs an interactive desktop), or a configured hotkey is already registered by another application."
                        );
                        println!("Check %LOCALAPPDATA%\\keyflow\\keyflow.log for details.");
                    }
                }
                Err(e) => {
                    println!("Warning: failed to start KeyFlow agent: {e}");
                }
            }
        }
        println!("KeyFlow agent will start automatically at next logon (HKCU Run).");
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        let value_name = to_wide(VALUE_NAME);
        let hkey = open_run_key(KEY_SET_VALUE)?;
        // SAFETY: hkey was opened with KEY_SET_VALUE and value_name is a live NUL-terminated UTF-16 string.
        let rc = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        // SAFETY: hkey was opened by open_run_key and is closed exactly once here.
        unsafe {
            RegCloseKey(hkey);
        }
        if rc == ERROR_SUCCESS {
            println!("Autostart disabled.");
        } else if rc == 2 {
            // ERROR_FILE_NOT_FOUND
            println!("Autostart was not configured.");
        } else {
            bail!("RegDeleteValueW failed with error {rc}");
        }

        // Stop a currently running agent as well.
        use crate::windows_ipc::StopOutcome;
        match crate::windows_ipc::stop_running_agent() {
            StopOutcome::Stopped => println!("Running KeyFlow agent stopped."),
            StopOutcome::Terminated(pid) => {
                println!("KeyFlow agent did not respond; terminated process {pid}.");
            }
            StopOutcome::NotRunning => {}
            StopOutcome::Failed(msg) => eprintln!("Warning: failed to stop agent: {msg}"),
        }
        Ok(())
    }

    pub fn status() -> Result<()> {
        let value_name = to_wide(VALUE_NAME);
        let hkey = open_run_key(KEY_READ)?;
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let mut value_type = 0u32;
        // SAFETY: hkey is an open key, value_name is live, and buf/size/value_type are valid out pointers with the supplied buffer length.
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                ptr::null(),
                &mut value_type,
                buf.as_mut_ptr() as *mut u8,
                &mut size,
            )
        };
        // SAFETY: hkey was opened by open_run_key and is closed exactly once here.
        unsafe {
            RegCloseKey(hkey);
        }
        if rc != ERROR_SUCCESS {
            println!("Autostart: not configured (registry error {rc})");
            return Ok(());
        }
        let units = (size as usize) / std::mem::size_of::<u16>();
        let trimmed = &buf[..units.min(buf.len())];
        let end = trimmed
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(trimmed.len());
        let command = String::from_utf16_lossy(&trimmed[..end]);
        println!("Autostart: enabled -> {command}");
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub use windows_impl::{install, status, uninstall};
