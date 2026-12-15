use crate::config::Config;
use crate::daemon;
use anyhow::Result;

pub fn execute() -> Result<()> {
    let config_path = Config::default_path();
    let config = Config::load(&config_path)?;
    daemon::run(config)?;
    Ok(())
}
