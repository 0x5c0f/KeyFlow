//! CLI command definitions using clap.

pub mod bind;
pub mod config_cmd;
pub mod encrypt;
pub mod run;
pub mod status;
pub mod stop;
pub mod unlock;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Initialize logging, parse the CLI and dispatch the selected command.
pub fn run() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let cli = Cli::parse();
    if let Some(path) = cli.config {
        let absolute = std::path::absolute(&path).unwrap_or(path);
        crate::config::set_path_override(absolute);
    }

    match cli.command {
        Commands::Run => run::execute()?,
        Commands::Stop => stop::execute()?,
        Commands::Status => status::execute()?,
        Commands::Bind(cmd) => bind::execute(cmd)?,
        Commands::Config(cmd) => config_cmd::execute(cmd)?,
        Commands::Unlock => unlock::execute()?,
        Commands::Encrypt { plaintext } => encrypt::execute(plaintext)?,
        #[cfg(target_os = "windows")]
        Commands::Autostart(cmd) => match cmd {
            AutostartCommands::Install => crate::autostart::install()?,
            AutostartCommands::Uninstall => crate::autostart::uninstall()?,
            AutostartCommands::Status => crate::autostart::status()?,
        },
    }

    Ok(())
}

#[derive(Parser)]
#[command(
    name = "keyflow",
    version,
    about = "Non-paste password input assistant"
)]
pub struct Cli {
    /// Path to the configuration file (defaults to the platform config path)
    #[arg(long, global = true, value_name = "PATH")]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the KeyFlow daemon in the foreground (listens for hotkeys)
    Run,
    /// Stop the running daemon
    Stop,
    /// Show daemon and Bitwarden status
    Status,
    /// Manage hotkey bindings
    #[command(subcommand)]
    Bind(BindCommands),
    /// Show configuration
    #[command(subcommand)]
    Config(ConfigCommands),
    /// Unlock Bitwarden vault
    Unlock,
    /// Encrypt text for use in static bindings
    Encrypt {
        /// Plaintext to encrypt (if omitted, reads from stdin)
        plaintext: Option<String>,
    },
    /// Manage per-user autostart (Windows only)
    #[cfg(target_os = "windows")]
    #[command(subcommand)]
    Autostart(AutostartCommands),
}

/// Autostart management commands (Windows only).
#[cfg(target_os = "windows")]
#[derive(Subcommand)]
pub enum AutostartCommands {
    /// Enable autostart at user logon (HKCU Run)
    Install,
    /// Disable autostart
    Uninstall,
    /// Show autostart status
    Status,
}

#[derive(Subcommand)]
pub enum BindCommands {
    /// Add a new hotkey binding
    Add {
        /// Human-readable name
        #[arg(long)]
        name: String,
        /// Hotkey to bind (e.g., F7, F8)
        #[arg(long)]
        hotkey: String,
        /// Provider type (clipboard, bitwarden, or static)
        #[arg(long)]
        provider: String,
        /// Item ID for the provider (required for bitwarden)
        #[arg(long)]
        item_id: Option<String>,
        /// Static content for provider=static
        #[arg(long)]
        content: Option<String>,
        /// Whether content is encrypted (for provider=static)
        #[arg(long, default_value = "false")]
        encrypted: bool,
        /// Input mode: auto, type, or paste
        #[arg(long)]
        input_mode: Option<String>,
        /// Cache the retrieved password for N seconds (0 = no cache)
        #[arg(long)]
        cache_secs: Option<u64>,
        /// Seconds to wait before clearing the clipboard (0 = don't clear)
        #[arg(long)]
        clipboard_clear_after_secs: Option<u64>,
        /// Path to the provider CLI binary (e.g. bw)
        #[arg(long)]
        cli_path: Option<String>,
    },
    /// Remove a binding by name
    Remove {
        /// Name of the binding to remove
        #[arg(long)]
        name: String,
    },
    /// List all bindings
    List,
}

#[derive(Subcommand)]
pub enum ConfigCommands {
    /// Show current configuration
    Show,
    /// Show config file path
    Path,
}
