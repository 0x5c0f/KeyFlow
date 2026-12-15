//! Long-lived clipboard holder.
//!
//! On X11 the clipboard content is served by the process that owns the
//! selection. Dropping the `arboard::Clipboard` object immediately after
//! `set_text()` makes the selection unavailable for other applications, which
//! breaks paste operations and clipboard clearing. Keeping one holder alive in
//! the daemon solves both.

use std::sync::Mutex;

struct Inner {
    clipboard: Option<arboard::Clipboard>,
    /// Incremented on every set_text; used to detect a newer clipboard write
    /// so a delayed clear/restore from an older trigger cannot clobber it.
    generation: u64,
}

pub struct ClipboardHolder {
    inner: Mutex<Inner>,
}

impl ClipboardHolder {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(Inner {
                clipboard: None,
                generation: 0,
            }),
        }
    }

    fn ensure(slot: &mut Option<arboard::Clipboard>) -> Result<&mut arboard::Clipboard, String> {
        if slot.is_none() {
            let clipboard = arboard::Clipboard::new()
                .map_err(|e| format!("Failed to access clipboard: {e}"))?;
            *slot = Some(clipboard);
        }
        slot.as_mut()
            .ok_or_else(|| "Clipboard unavailable".to_string())
    }

    /// Read the current clipboard text, if it is text.
    pub fn get_text(&self) -> Option<String> {
        let mut guard = self.inner.lock().ok()?;
        let clipboard = Self::ensure(&mut guard.clipboard).ok()?;
        clipboard.get_text().ok()
    }

    /// Put `text` on the clipboard. The holder keeps ownership alive.
    /// Returns the generation of this write.
    pub fn set_text(&self, text: &str) -> Result<u64, String> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "Clipboard lock poisoned".to_string())?;
        let clipboard = Self::ensure(&mut guard.clipboard)?;
        clipboard
            .set_text(text)
            .map_err(|e| format!("Failed to set clipboard: {e}"))?;
        guard.generation = guard.generation.wrapping_add(1);
        Ok(guard.generation)
    }

    /// If the clipboard still contains `expected` and has not been written by
    /// a newer call to `set_text` (when `generation` is provided), replace it
    /// with `restore`. Returns true when the clipboard was changed.
    pub fn clear_if_unchanged(
        &self,
        expected: &str,
        restore: &str,
        generation: Option<u64>,
    ) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if let Some(generation) = generation {
            if guard.generation != generation {
                return false;
            }
        }
        let Ok(clipboard) = Self::ensure(&mut guard.clipboard) else {
            return false;
        };
        let should_replace = match clipboard.get_text() {
            Ok(current) => current == expected,
            Err(_) => true, // Cannot read — replace to be safe.
        };
        if should_replace {
            let _ = clipboard.set_text(restore);
        }
        should_replace
    }
}

impl Default for ClipboardHolder {
    fn default() -> Self {
        Self::new()
    }
}
