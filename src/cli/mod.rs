//! CLI command definitions using clap.

pub mod run;
pub mod stop;
pub mod status;
pub mod bind;
pub mod config_cmd;
pub mod unlock;
pub mod encrypt;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "keyflow", version, about = "Non-paste password input assistant")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the KeyFlow daemon (listens for hotkeys)
    Run {
        /// Run as background daemon
        #[arg(long)]
        daemon: bool,
    },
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
