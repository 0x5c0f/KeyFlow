use anyhow::Result;

pub fn execute() -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        use crate::windows_ipc::StopOutcome;
        match crate::windows_ipc::stop_running_agent() {
            StopOutcome::Stopped => println!("KeyFlow agent stopped."),
            StopOutcome::Terminated(pid) => {
                println!("KeyFlow agent did not respond; terminated process {pid}.");
            }
            StopOutcome::NotRunning => println!("KeyFlow agent is not running."),
            StopOutcome::Failed(msg) => anyhow::bail!("Failed to stop KeyFlow agent: {msg}"),
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        println!("To stop the daemon, press Ctrl+C or send SIGTERM.");
        Ok(())
    }
}
