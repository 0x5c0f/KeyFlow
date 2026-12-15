//! Input simulation — keyboard and mouse control.

pub mod keyboard;
pub mod mouse;

#[cfg(target_os = "linux")]
pub mod x11;

use crate::error::InputError;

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
pub fn create_engine() -> Box<dyn InputEngine> {
    #[cfg(target_os = "linux")]
    {
        Box::new(x11::X11InputEngine::new())
    }

    #[cfg(not(target_os = "linux"))]
    {
        Box::new(EnigoEngine::new())
    }
}

/// InputEngine implementation using the `enigo` crate (non-Linux only).
#[cfg(not(target_os = "linux"))]
struct EnigoEngine;

#[cfg(not(target_os = "linux"))]
impl EnigoEngine {
    fn new() -> Self {
        Self
    }
}

#[cfg(not(target_os = "linux"))]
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
