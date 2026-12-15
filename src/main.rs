use anyhow::Result;
use clap::Parser;
use keyflow::cli::{Cli, Commands};

fn main() -> Result<()> {
    // Filter logs: keyflow uses user-specified level, third-party crates only show warnings.
    // This prevents sensitive data (e.g. passwords) from appearing in third-party debug logs.
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .filter_module("enigo", log::LevelFilter::Warn)
        .init();

    let cli = Cli::parse();

    if let Some(path) = cli.config {
        let absolute = std::path::absolute(&path).unwrap_or(path);
        keyflow::config::set_path_override(absolute);
    }

    match cli.command {
        Commands::Run => keyflow::cli::run::execute()?,
        Commands::Stop => keyflow::cli::stop::execute()?,
        Commands::Status => keyflow::cli::status::execute()?,
        Commands::Bind(cmd) => keyflow::cli::bind::execute(cmd)?,
        Commands::Config(cmd) => keyflow::cli::config_cmd::execute(cmd)?,
        Commands::Unlock => keyflow::cli::unlock::execute()?,
        Commands::Encrypt { plaintext } => keyflow::cli::encrypt::execute(plaintext)?,
        #[cfg(target_os = "windows")]
        Commands::Autostart(cmd) => match cmd {
            keyflow::cli::AutostartCommands::Install => keyflow::autostart::install()?,
            keyflow::cli::AutostartCommands::Uninstall => keyflow::autostart::uninstall()?,
            keyflow::cli::AutostartCommands::Status => keyflow::autostart::status()?,
        },
    }

    Ok(())
}
