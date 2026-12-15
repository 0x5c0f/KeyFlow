//! Long-lived clipboard holder.
//!
//! On X11 the clipboard content is served by the process that owns the
//! selection. Dropping the `arboard::Clipboard` object immediately after
//! `set_text()` makes the selection unavailable for other applications, which
//! breaks paste operations and clipboard clearing. Keeping one holder alive in
//! the daemon solves both.
//!
//! On Windows the clipboard content is owned by the OS, but concurrent
//! `OpenClipboard` calls from the provider and the holder can collide; all
//! clipboard access in this crate is serialized through `CLIPBOARD_LOCK`.
//! When writing text on Windows, the clipboard formats that keep passwords out
//! of Windows clipboard history (Win+V) and cloud clipboard are attached.

use std::sync::Mutex;

/// Process-wide clipboard access lock (serializes arboard and Win32 access).
pub(crate) static CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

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
        let _global = CLIPBOARD_LOCK.lock().ok()?;
        let mut guard = self.inner.lock().ok()?;
        let clipboard = Self::ensure(&mut guard.clipboard).ok()?;
        clipboard.get_text().ok()
    }

    /// Put `text` on the clipboard. The holder keeps ownership alive on X11.
    /// Returns the generation of this write.
    pub fn set_text(&self, text: &str) -> Result<u64, String> {
        let _global = CLIPBOARD_LOCK
            .lock()
            .map_err(|_| "Clipboard lock poisoned".to_string())?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "Clipboard lock poisoned".to_string())?;

        #[cfg(target_os = "windows")]
        {
            win_clipboard::set_text_with_exclusions(text)?;
            // Keep an arboard handle alive for get_text operations; on Windows
            // it is stateless, so creation failure is not fatal here.
            let _ = Self::ensure(&mut guard.clipboard);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let clipboard = Self::ensure(&mut guard.clipboard)?;
            clipboard
                .set_text(text)
                .map_err(|e| format!("Failed to set clipboard: {e}"))?;
        }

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
        let Ok(_global) = CLIPBOARD_LOCK.lock() else {
            return false;
        };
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
            #[cfg(target_os = "windows")]
            {
                let _ = win_clipboard::set_text_with_exclusions(restore);
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = clipboard.set_text(restore);
            }
        }
        should_replace
    }
}

impl Default for ClipboardHolder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "windows")]
mod win_clipboard {
    use std::ptr;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };

    const CF_UNICODETEXT: u32 = 13;

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn alloc_bytes(bytes: &[u8]) -> Option<HGLOBAL> {
        // SAFETY: Win32 global-memory allocation; bytes is a valid slice and we copy exactly bytes.len() bytes into a buffer of at least that size, then release the lock.
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if handle.is_null() {
                return None;
            }
            let ptr = GlobalLock(handle) as *mut u8;
            if ptr.is_null() {
                return None;
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            GlobalUnlock(handle);
            Some(handle)
        }
    }

    fn open_with_retry() -> bool {
        for _ in 0..20 {
            // SAFETY: a null owner window is valid for OpenClipboard; every successful open is paired with CloseClipboard in set_text_with_exclusions.
            let ok = unsafe { OpenClipboard(ptr::null_mut::<std::ffi::c_void>() as HWND) };
            if ok != 0 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// Set clipboard text and attach formats that exclude it from Windows
    /// clipboard history (Win+V) and cloud clipboard sync.
    pub fn set_text_with_exclusions(text: &str) -> Result<(), String> {
        if !open_with_retry() {
            return Err(format!(
                "OpenClipboard failed: {}",
                std::io::Error::last_os_error()
            ));
        }

        let result = (|| -> Result<(), String> {
            // SAFETY: the clipboard is currently open on this thread from open_with_retry.
            let ok = unsafe { EmptyClipboard() };
            if ok == 0 {
                return Err(format!(
                    "EmptyClipboard failed: {}",
                    std::io::Error::last_os_error()
                ));
            }

            let wide = to_wide_null(text);
            // SAFETY: wide is a live local Vec<u16>; viewing its initialized elements as bytes is valid and the slice does not outlive wide.
            let bytes = unsafe {
                std::slice::from_raw_parts(
                    wide.as_ptr() as *const u8,
                    wide.len() * std::mem::size_of::<u16>(),
                )
            };
            let text_handle = alloc_bytes(bytes).ok_or_else(|| "GlobalAlloc failed".to_string())?;
            // SAFETY: the clipboard is open and CF_UNICODETEXT expects a GMEM_MOVEABLE HGLOBAL; alloc_bytes produced one, and ownership transfers to the clipboard on success.
            let ok = unsafe { SetClipboardData(CF_UNICODETEXT, text_handle as HANDLE) };
            if ok.is_null() {
                return Err(format!(
                    "SetClipboardData failed: {}",
                    std::io::Error::last_os_error()
                ));
            }

            // Zero DWORD data excludes the content from history/cloud sync.
            let zero = [0u8; 4];
            for format_name in [
                "ExcludeClipboardContentFromMonitorProcessing",
                "CanIncludeInClipboardHistory",
                "CanUploadToCloudClipboard",
            ] {
                let name = to_wide_null(format_name);
                // SAFETY: name is a live NUL-terminated UTF-16 string for the duration of the call.
                let format = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
                if format == 0 {
                    continue;
                }
                if let Some(handle) = alloc_bytes(&zero) {
                    // SAFETY: clipboard is open; handle is a GMEM_MOVEABLE HGLOBAL containing a zero DWORD for this registered format; ownership transfers on success.
                    unsafe {
                        SetClipboardData(format, handle as HANDLE);
                    }
                }
            }
            Ok(())
        })();

        // SAFETY: clipboard was successfully opened by open_with_retry on this thread and must be closed exactly once.
        unsafe {
            CloseClipboard();
        }
        result
    }
}
