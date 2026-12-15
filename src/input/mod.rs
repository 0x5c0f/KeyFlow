//! Input simulation — keyboard and mouse control.

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub mod keyboard;
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub mod mouse;

#[cfg(target_os = "windows")]
pub mod win;
#[cfg(target_os = "linux")]
pub mod x11;

use crate::config::binding::TypeStrategy;
use crate::error::InputError;

/// Platform-independent input tuning options.
#[derive(Debug, Clone, Copy)]
pub struct InputOptions {
    pub focus_delay_ms: Option<u64>,
    pub type_delay_ms: Option<u64>,
    pub type_strategy: TypeStrategy,
}

impl Default for InputOptions {
    fn default() -> Self {
        Self {
            focus_delay_ms: None,
            type_delay_ms: None,
            type_strategy: TypeStrategy::Unicode,
        }
    }
}

/// Trait for input simulation (keyboard + mouse).
pub trait InputEngine: Send + Sync {
    /// Get the current mouse cursor position.
    fn get_mouse_position(&self) -> Result<(i32, i32), InputError>;

    /// Click at the specified screen coordinates.
    fn click_at(&self, x: i32, y: i32) -> Result<(), InputError>;

    /// Type text by simulating keystrokes.
    fn type_text(&self, text: &str) -> Result<(), InputError>;

    /// Paste text from clipboard by simulating Ctrl+V.
    fn paste_from_clipboard(&self) -> Result<(), InputError>;

    /// Wait (up to `timeout_ms`) until modifier keys have been physically
    /// released before simulating input. Returns true when they are released.
    fn wait_for_key_release(&self, timeout_ms: u64) -> bool {
        let _ = timeout_ms;
        true
    }
}

/// Create the platform-appropriate InputEngine.
pub fn create_engine(options: InputOptions) -> Box<dyn InputEngine> {
    #[cfg(target_os = "linux")]
    {
        Box::new(x11::X11InputEngine::new(options))
    }

    #[cfg(target_os = "windows")]
    {
        Box::new(win::WindowsInputEngine::new(options))
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = options;
        Box::new(EnigoEngine::new())
    }
}

/// InputEngine implementation using the `enigo` crate (non-Linux/Windows only).
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
struct EnigoEngine;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
impl EnigoEngine {
    fn new() -> Self {
        Self
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
impl InputEngine for EnigoEngine {
    fn wait_for_key_release(&self, timeout_ms: u64) -> bool {
        // Preserve the historical fixed delay on non-Linux platforms.
        std::thread::sleep(std::time::Duration::from_millis(timeout_ms.min(300)));
        true
    }

    fn get_mouse_position(&self) -> Result<(i32, i32), InputError> {
        mouse::get_mouse_position()
    }

    fn click_at(&self, x: i32, y: i32) -> Result<(), InputError> {
        mouse::click_at(x, y)
    }

    fn type_text(&self, text: &str) -> Result<(), InputError> {
        keyboard::type_text(text)
    }

    fn paste_from_clipboard(&self) -> Result<(), InputError> {
        keyboard::paste_from_clipboard()
    }
}
