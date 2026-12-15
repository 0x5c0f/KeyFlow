use crate::provider::bitwarden;
use anyhow::Result;

pub fn execute() -> Result<()> {
    // Check Bitwarden status
    let bw = bitwarden::resolve_bw_cli(None);
    let bw_status = bitwarden::bw_command(&bw).args(["status"]).output();

    match bw_status {
        Ok(output) => {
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
        Err(_) => {
            println!("Bitwarden: bw CLI not found");
        }
    }

    #[cfg(target_os = "windows")]
    {
        match crate::windows_ipc::running_pid() {
            Some(pid) => println!("Agent:     running (pid {pid})"),
            None => println!("Agent:     not running"),
        }
    }

    // Check config: when an agent/daemon is running, report the config path it
    // actually loaded (it may have been started with a custom --config).
    #[cfg(target_os = "windows")]
    let config_path = if crate::windows_ipc::running_pid().is_some() {
        crate::windows_ipc::read_agent_config().unwrap_or_else(crate::config::Config::default_path)
    } else {
        crate::config::Config::default_path()
    };
    #[cfg(not(target_os = "windows"))]
    let config_path = crate::config::Config::default_path();
    if config_path.exists() {
        println!("Config:    {}", config_path.display());
    } else {
        println!("Config:    not found (run: keyflow config show)");
    }

    Ok(())
}
