use crate::config::Config;
use crate::provider::bitwarden;
use anyhow::Result;
use std::process::Stdio;
use std::time::{Duration, Instant};

const BW_STATUS_TIMEOUT: Duration = Duration::from_secs(2);

enum BwStatusResult {
    Output(std::process::Output),
    Timeout,
}

fn run_bw_status(bw: &str) -> Result<BwStatusResult, std::io::Error> {
    let mut child = bitwarden::bw_command(bw)
        .args(["status"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let start = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            let output = child.wait_with_output()?;
            return Ok(BwStatusResult::Output(output));
        }
        if start.elapsed() >= BW_STATUS_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(BwStatusResult::Timeout);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn execute() -> Result<()> {
    #[cfg(target_os = "windows")]
    let running_pid = crate::windows_ipc::running_pid();
    #[cfg(target_os = "linux")]
    let running_pid = crate::linux_state::running_pid();
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    let running_pid: Option<u32> = None;

    let config_path = if running_pid.is_some() {
        #[cfg(target_os = "windows")]
        {
            crate::windows_ipc::read_agent_config().unwrap_or_else(Config::default_path)
        }
        #[cfg(target_os = "linux")]
        {
            crate::linux_state::read_agent_config().unwrap_or_else(Config::default_path)
        }
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            Config::default_path()
        }
    } else {
        Config::default_path()
    };

    // Avoid spawning the (often slow) Bitwarden CLI when the config has no
    // bitwarden bindings at all. When it is needed, bound the call so a stuck
    // CLI cannot hang `keyflow status`.
    match Config::load(&config_path) {
        Ok(config) => {
            let bitwarden_binding = config.bindings.iter().find(|b| b.provider == "bitwarden");
            if let Some(binding) = bitwarden_binding {
                let bw = bitwarden::resolve_bw_cli(binding.cli_path.clone());
                match run_bw_status(&bw) {
                    Ok(BwStatusResult::Output(output)) => {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        println!(
                            "Bitwarden: {}",
                            if stdout.contains("\"unlocked\"") {
                                "unlocked"
                            } else if stdout.contains("\"locked\"") {
                                "locked (run: keyflow unlock)"
                            } else {
                                "not logged in"
                            }
                        );
                    }
                    Ok(BwStatusResult::Timeout) => {
                        println!("Bitwarden: timeout (bw status did not finish within 2s)");
                    }
                    Err(_) => println!("Bitwarden: bw CLI not found"),
                }
            } else {
                println!("Bitwarden: not configured (no bitwarden bindings)");
            }
        }
        Err(_) => {
            println!("Bitwarden: not checked (config unavailable)");
        }
    }

    #[cfg(target_os = "windows")]
    {
        match running_pid {
            Some(pid) => println!("Agent:     running (pid {pid})"),
            None => println!("Agent:     not running"),
        }
    }
    #[cfg(target_os = "linux")]
    {
        match running_pid {
            Some(pid) => println!("Daemon:    running (pid {pid})"),
            None => println!("Daemon:    not running"),
        }
    }

    if config_path.exists() {
        println!("Config:    {}", config_path.display());
    } else {
        println!("Config:    not found (run: keyflow config show)");
    }

    Ok(())
}
