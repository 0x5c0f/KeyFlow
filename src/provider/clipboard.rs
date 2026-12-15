//! Clipboard-based password provider.

use crate::error::ProviderError;
use crate::provider::PasswordProvider;

/// Reads the password from the system clipboard.
pub struct ClipboardProvider;

impl ClipboardProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ClipboardProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PasswordProvider for ClipboardProvider {
    fn get_password(&self) -> Result<String, ProviderError> {
        // Serialize clipboard access with ClipboardHolder (Windows clipboard
        // is a process-global resource and concurrent opens can fail).
        let _global = crate::clipboard_holder::CLIPBOARD_LOCK
            .lock()
            .map_err(|_| ProviderError::ClipboardError("Clipboard lock poisoned".to_string()))?;
        let mut clipboard = arboard::Clipboard::new().map_err(|e| {
            ProviderError::ClipboardError(format!("Failed to access clipboard: {e}"))
        })?;

        let text = clipboard
            .get_text()
            .map_err(|e| ProviderError::ClipboardError(format!("Failed to read clipboard: {e}")))?;

        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(ProviderError::ClipboardEmpty);
        }

        Ok(text)
    }

    fn name(&self) -> &str {
        "clipboard"
    }
}
