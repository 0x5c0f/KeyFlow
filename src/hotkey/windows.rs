//! Windows global hotkey implementation.
//!
//! Uses Win32 `RegisterHotKey` with a hidden message window. The message
//! pump is non-blocking (`PeekMessageW` + short sleep) so the daemon's
//! `running_flag`/`stop` mechanism works consistently with Linux.

use crate::error::KeyflowError;
use crate::hotkey::keys::{self, Key};
use crate::hotkey::{HotkeyCallback, HotkeyManager};
use std::collections::HashMap;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, PeekMessageW, RegisterClassW,
    TranslateMessage, MSG, PM_REMOVE, WM_CLOSE, WM_HOTKEY, WM_QUIT, WNDCLASSW,
};

const WINDOW_CLASS: &str = "KeyFlowHotkeyWindow";

fn key_to_vk(key: Key) -> u16 {
    match key {
        Key::A => 0x41,
        Key::B => 0x42,
        Key::C => 0x43,
        Key::D => 0x44,
        Key::E => 0x45,
        Key::F => 0x46,
        Key::G => 0x47,
        Key::H => 0x48,
        Key::I => 0x49,
        Key::J => 0x4A,
        Key::K => 0x4B,
        Key::L => 0x4C,
        Key::M => 0x4D,
        Key::N => 0x4E,
        Key::O => 0x4F,
        Key::P => 0x50,
        Key::Q => 0x51,
        Key::R => 0x52,
        Key::S => 0x53,
        Key::T => 0x54,
        Key::U => 0x55,
        Key::V => 0x56,
        Key::W => 0x57,
        Key::X => 0x58,
        Key::Y => 0x59,
        Key::Z => 0x5A,

        Key::Digit0 => 0x30,
        Key::Digit1 => 0x31,
        Key::Digit2 => 0x32,
        Key::Digit3 => 0x33,
        Key::Digit4 => 0x34,
        Key::Digit5 => 0x35,
        Key::Digit6 => 0x36,
        Key::Digit7 => 0x37,
        Key::Digit8 => 0x38,
        Key::Digit9 => 0x39,

        Key::F1 => 0x70,
        Key::F2 => 0x71,
        Key::F3 => 0x72,
        Key::F4 => 0x73,
        Key::F5 => 0x74,
        Key::F6 => 0x75,
        Key::F7 => 0x76,
        Key::F8 => 0x77,
        Key::F9 => 0x78,
        Key::F10 => 0x79,
        Key::F11 => 0x7A,
        Key::F12 => 0x7B,
        Key::F13 => 0x7C,
        Key::F14 => 0x7D,
        Key::F15 => 0x7E,
        Key::F16 => 0x7F,
        Key::F17 => 0x80,
        Key::F18 => 0x81,
        Key::F19 => 0x82,
        Key::F20 => 0x83,
        Key::F21 => 0x84,
        Key::F22 => 0x85,
        Key::F23 => 0x86,
        Key::F24 => 0x87,

        Key::Home => 0x24,
        Key::End => 0x23,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::Up => 0x26,
        Key::Down => 0x28,
        Key::Left => 0x25,
        Key::Right => 0x27,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        Key::Tab => 0x09,
        Key::Enter => 0x0D,
        Key::Escape => 0x1B,
        Key::Backspace => 0x08,
        Key::Space => 0x20,

        Key::Minus => 0xBD,
        Key::Equal => 0xBB,
        Key::BracketLeft => 0xDB,
        Key::BracketRight => 0xDD,
        Key::Backslash => 0xDC,
        Key::Semicolon => 0xBA,
        Key::Apostrophe => 0xDE,
        Key::Grave => 0xC0,
        Key::Comma => 0xBC,
        Key::Period => 0xBE,
        Key::Slash => 0xBF,
    }
}

fn modifiers_to_win(modifiers: u16) -> u32 {
    let mut flags = MOD_NOREPEAT;
    if modifiers & keys::modifiers::SHIFT != 0 {
        flags |= MOD_SHIFT;
    }
    if modifiers & keys::modifiers::CONTROL != 0 {
        flags |= MOD_CONTROL;
    }
    if modifiers & keys::modifiers::ALT != 0 {
        flags |= MOD_ALT;
    }
    if modifiers & keys::modifiers::SUPER != 0 {
        flags |= MOD_WIN;
    }
    flags
}

// SAFETY: Win32 window-procedure ABI; invoked by the OS message loop with valid window/message parameters.
unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct WindowsHotkeyManager {
    callbacks: HashMap<i32, HotkeyCallback>,
    next_id: i32,
    running: Arc<AtomicBool>,
    hwnd: isize,
}

impl WindowsHotkeyManager {
    pub fn new() -> Result<Self, KeyflowError> {
        Ok(Self {
            callbacks: HashMap::new(),
            next_id: 1,
            running: Arc::new(AtomicBool::new(false)),
            hwnd: 0,
        })
    }

    fn create_hidden_window(&mut self) -> Result<(), KeyflowError> {
        // SAFETY: creates a hidden Win32 window class/window using a live UTF-16 class name and module handle; all pointers remain valid for the duration of the calls.
        unsafe {
            let class_name = to_wide_null(WINDOW_CLASS);
            let hinstance = GetModuleHandleW(ptr::null());
            let wnd_class = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            // Registration can fail if the class already exists; CreateWindowExW
            // below will still succeed in that case.
            let _ = RegisterClassW(&wnd_class);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                ptr::null(),
                0,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );
            if hwnd.is_null() {
                return Err(KeyflowError::Io(std::io::Error::other(format!(
                    "Failed to create hidden hotkey window: {}",
                    std::io::Error::last_os_error()
                ))));
            }
            self.hwnd = hwnd as isize;
        }
        Ok(())
    }
}

impl Drop for WindowsHotkeyManager {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            let hwnd = self.hwnd as HWND;
            for &id in self.callbacks.keys() {
                // SAFETY: hwnd is a valid window created by this manager and id was registered for that window.
                unsafe {
                    UnregisterHotKey(hwnd, id);
                }
            }
            // SAFETY: hwnd is a valid hidden window owned by this manager and is destroyed once in Drop.
            unsafe {
                DestroyWindow(hwnd);
            }
        }
    }
}

impl HotkeyManager for WindowsHotkeyManager {
    fn register(&mut self, hotkey: &str, callback: HotkeyCallback) -> Result<(), KeyflowError> {
        let combo = keys::parse_hotkey(hotkey)?;
        if self.hwnd == 0 {
            self.create_hidden_window()?;
        }
        let id = self.next_id;
        self.next_id += 1;
        let vk = u32::from(key_to_vk(combo.key));
        let mods = modifiers_to_win(combo.modifiers);
        let hwnd = self.hwnd as HWND;
        // SAFETY: hwnd is a valid hidden window created by this manager; mods/vk are valid Win32 hotkey parameters.
        let ok = unsafe { RegisterHotKey(hwnd, id, mods, vk) };
        if ok == 0 {
            let os_err = std::io::Error::last_os_error();
            return Err(KeyflowError::HotkeyRegistration {
                hotkey: hotkey.to_string(),
                reason: format!(
                    "RegisterHotKey failed (vk=0x{vk:02X}, mods=0x{mods:04X}): {os_err}"
                ),
            });
        }
        self.callbacks.insert(id, callback);
        log::info!("Registered hotkey: {hotkey} (id={id}, vk=0x{vk:02X}, mods=0x{mods:04X})");
        Ok(())
    }

    fn run(&self) -> Result<(), KeyflowError> {
        self.running.store(true, Ordering::Release);
        log::info!("Hotkey manager started (Windows)");
        let hwnd = self.hwnd as HWND;
        while self.running.load(Ordering::Acquire) {
            // SAFETY: MSG is a plain C struct for which all-zero bytes are a valid value; PeekMessageW overwrites it before fields are read.
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            let mut had_message = false;
            loop {
                // SAFETY: msg is a valid out pointer and filter values are valid; PeekMessageW writes only into msg.
                let has_msg = unsafe { PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) };
                if has_msg == 0 {
                    break;
                }
                had_message = true;
                if msg.message == WM_QUIT {
                    self.running.store(false, Ordering::Release);
                    break;
                }
                if msg.message == WM_HOTKEY {
                    let id = msg.wParam as i32;
                    if let Some(callback) = self.callbacks.get(&id) {
                        log::debug!("Invoking callback for hotkey id={id}");
                        callback();
                    }
                } else if msg.message == WM_CLOSE && msg.hwnd == hwnd {
                    self.running.store(false, Ordering::Release);
                    break;
                } else {
                    // SAFETY: msg was populated by PeekMessageW for this thread's queue and is valid to translate/dispatch.
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            if !had_message {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        log::info!("Hotkey manager stopped");
        Ok(())
    }

    fn stop(&self) {
        self.running.store(false, Ordering::Release);
        if self.hwnd != 0 {
            // SAFETY: self.hwnd is a valid hidden window owned by this manager; PostMessageW is safe to call from another thread.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    self.hwnd as HWND,
                    WM_CLOSE,
                    0,
                    0,
                );
            }
        }
    }

    fn running_flag(&self) -> Arc<AtomicBool> {
        self.running.clone()
    }
}
