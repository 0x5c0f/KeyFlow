//! Configuration management for KeyFlow.

pub mod binding;

use crate::config::binding::{Binding, TypeStrategy};
use crate::error::KeyflowError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

static CONFIG_PATH_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Override the config file path for this process (set from `--config`).
pub fn set_path_override(path: PathBuf) {
    let _ = CONFIG_PATH_OVERRIDE.set(path);
}

/// Return the explicit `--config` path if one was set.
pub fn path_override() -> Option<PathBuf> {
    CONFIG_PATH_OVERRIDE.get().cloned()
}

/// Top-level configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub bindings: Vec<Binding>,
}

/// Global settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Seconds to wait before clearing clipboard after input. 0 = don't clear.
    #[serde(default = "default_clipboard_clear")]
    pub clipboard_clear_after_secs: u64,
    /// Bitwarden session key for vault access.
    /// Set via `keyflow unlock` or manually from `bw unlock --raw`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bw_session: Option<String>,
    /// Encryption key for static content.
    /// Used by `keyflow encrypt` to encrypt and by daemon to decrypt.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encryption_key: Option<String>,
    /// Delay (ms) after clicking the target before typing/pasting.
    /// None uses the platform default (Linux 60ms, Windows 120ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus_delay_ms: Option<u64>,
    /// Delay (ms) between simulated key events/characters.
    /// None uses the platform default (Linux 1ms, Windows 2ms).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_delay_ms: Option<u64>,
    /// Keyboard injection strategy for `input_mode = "type"` on Windows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_strategy: Option<TypeStrategy>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            clipboard_clear_after_secs: default_clipboard_clear(),
            bw_session: None,
            encryption_key: None,
            focus_delay_ms: None,
            type_delay_ms: None,
            type_strategy: None,
        }
    }
}

fn default_clipboard_clear() -> u64 {
    5
}

impl Config {
    /// Get the config file path (the `--config` override if set, otherwise
    /// the platform default).
    pub fn default_path() -> PathBuf {
        if let Some(path) = path_override() {
            return path;
        }
        let config_dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        config_dir.join("keyflow").join("keyflow.toml")
    }

    /// Load config from a TOML file.
    pub fn load(path: &std::path::Path) -> Result<Self, KeyflowError> {
        let content = std::fs::read_to_string(path)
            .map_err(|_| KeyflowError::ConfigNotFound(path.to_path_buf()))?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    /// Save config to a TOML file.
    pub fn save(&self, path: &std::path::Path) -> Result<(), KeyflowError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Find a binding by hotkey name.
    pub fn find_binding(&self, hotkey: &str) -> Option<&Binding> {
        self.bindings.iter().find(|b| b.hotkey == hotkey)
    }
}
