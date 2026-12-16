//! Input simulation — keyboard and mouse control.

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
        Box::new(UnsupportedInputEngine)
    }
}

/// Placeholder for platforms without an implemented input backend.
///
/// The interface is kept so a future platform backend can be added without
/// changing the daemon or CLI layers. Linux X11 and Windows are the supported
/// platforms today.
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
struct UnsupportedInputEngine;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
impl InputEngine for UnsupportedInputEngine {
    fn get_mouse_position(&self) -> Result<(i32, i32), InputError> {
        Err(InputError::MousePositionFailed(
            unsupported_platform_message(),
        ))
    }

    fn click_at(&self, _x: i32, _y: i32) -> Result<(), InputError> {
        Err(InputError::ClickFailed(unsupported_platform_message()))
    }

    fn type_text(&self, _text: &str) -> Result<(), InputError> {
        Err(InputError::KeystrokeFailed(unsupported_platform_message()))
    }

    fn paste_from_clipboard(&self) -> Result<(), InputError> {
        Err(InputError::KeystrokeFailed(unsupported_platform_message()))
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn unsupported_platform_message() -> String {
    format!(
        "KeyFlow input simulation is only supported on Linux X11 and Windows (current OS: {})",
        std::env::consts::OS
    )
}
