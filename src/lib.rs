//! KeyFlow — Non-paste password input assistant
//!
//! Simulates keystrokes to bypass paste-disabled password fields.
//! Integrates with Bitwarden CLI for secure password retrieval.

pub mod autostart;
pub mod cli;
pub mod clipboard_holder;
pub mod config;
pub mod crypto;
pub mod daemon;
pub mod error;
pub mod hotkey;
pub mod input;
#[cfg(target_os = "linux")]
pub mod linux_state;
pub mod provider;
#[cfg(target_os = "windows")]
pub mod windows_ipc;
