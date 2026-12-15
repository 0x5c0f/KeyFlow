//! Windows input implementation using Win32 `SendInput`.
//!
//! - mouse position/click through `GetCursorPos` / `SetCursorPos` + `SendInput`
//! - typing defaults to `KEYEVENTF_UNICODE` (layout independent, supports
//!   Chinese/emoji), with an optional `scancode` strategy for legacy apps,
//!   RDP/VNC clients or consoles that ignore Unicode injection
//! - clipboard paste sends Ctrl+V through `SendInput`
//! - waits for physical modifier keys to be released before injecting input
//! - enables Per-Monitor-V2 DPI awareness so cursor coordinates are physical
//!   pixels on high-DPI / multi-monitor setups

use crate::config::binding::TypeStrategy;
use crate::error::InputError;
use crate::input::{InputEngine, InputOptions};
use std::mem::size_of;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, MapVirtualKeyW, SendInput, VkKeyScanExW, INPUT, INPUT_0,
    INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE,
    KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT, VK_TAB, VK_V,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

const DEFAULT_FOCUS_DELAY_MS: u64 = 120;
const DEFAULT_TYPE_DELAY_MS: u64 = 2;
const KEY_RELEASE_POLL_MS: u64 = 5;
const CLICK_MOVE_SETTLE_MS: u64 = 10;

pub struct WindowsInputEngine {
    focus_delay_ms: u64,
    char_delay_ms: u64,
    type_strategy: TypeStrategy,
}

impl WindowsInputEngine {
    pub fn new(options: InputOptions) -> Self {
        ensure_dpi_awareness();
        Self {
            focus_delay_ms: options.focus_delay_ms.unwrap_or(DEFAULT_FOCUS_DELAY_MS),
            char_delay_ms: options.type_delay_ms.unwrap_or(DEFAULT_TYPE_DELAY_MS),
            type_strategy: options.type_strategy,
        }
    }
}

impl Default for WindowsInputEngine {
    fn default() -> Self {
        Self::new(InputOptions::default())
    }
}

fn ensure_dpi_awareness() {
    static INIT: OnceLock<()> = OnceLock::new();
    INIT.get_or_init(|| {
        // Per-Monitor-V2 (Windows 10 1703+). Ignore failure and keep the
        // process default if the API is unavailable.
        // SAFETY: no pointer arguments; failure is harmless and the return value is intentionally ignored.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    });
}

fn keystroke_err(msg: impl Into<String>) -> InputError {
    InputError::KeystrokeFailed(msg.into())
}

fn send_inputs(inputs: &[INPUT]) -> Result<(), InputError> {
    if inputs.is_empty() {
        return Ok(());
    }
    // SAFETY: inputs is a valid slice of INPUT structs with the correct element size and count; SendInput only reads it.
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != inputs.len() {
        let err = std::io::Error::last_os_error();
        return Err(keystroke_err(format!(
            "SendInput sent {sent}/{} events: {err}",
            inputs.len()
        )));
    }
    Ok(())
}

fn keyboard_input(vk: VIRTUAL_KEY, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode_input(unit: u16, key_up: bool) -> INPUT {
    let flags = KEYEVENTF_UNICODE | if key_up { KEYEVENTF_KEYUP } else { 0 };
    keyboard_input(0, unit, flags)
}

fn scan_code_for_vk(vk: VIRTUAL_KEY) -> u16 {
    // SAFETY: pure value-translation API with integer arguments and no pointers.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) };
    scan as u16
}

fn scancode_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
    let scan = scan_code_for_vk(vk);
    let flags = KEYEVENTF_SCANCODE | if key_up { KEYEVENTF_KEYUP } else { 0 };
    keyboard_input(0, scan, flags)
}

fn send_unicode_char(c: char) -> Result<(), InputError> {
    match c {
        '\n' | '\r' => {
            let inputs = [
                scancode_input(VK_RETURN, false),
                scancode_input(VK_RETURN, true),
            ];
            send_inputs(&inputs)
        }
        '\t' => {
            let inputs = [scancode_input(VK_TAB, false), scancode_input(VK_TAB, true)];
            send_inputs(&inputs)
        }
        '\0' => Ok(()),
        _ => {
            let mut buf = [0u16; 2];
            let encoded = c.encode_utf16(&mut buf);
            let mut inputs = Vec::with_capacity(encoded.len() * 2);
            for &unit in encoded.iter() {
                inputs.push(unicode_input(unit, false));
                inputs.push(unicode_input(unit, true));
            }
            send_inputs(&inputs)
        }
    }
}

fn send_scancode_char(c: char) -> Result<(), InputError> {
    match c {
        '\n' | '\r' => {
            let inputs = [
                scancode_input(VK_RETURN, false),
                scancode_input(VK_RETURN, true),
            ];
            return send_inputs(&inputs);
        }
        '\t' => {
            let inputs = [scancode_input(VK_TAB, false), scancode_input(VK_TAB, true)];
            return send_inputs(&inputs);
        }
        '\0' => return Ok(()),
        _ => {}
    }

    // VkKeyScanExW only works for BMP characters in the current layout.
    // Unmappable characters (e.g. CJK under a Latin layout) fall back to
    // Unicode injection instead of being dropped.
    let mut buf = [0u16; 2];
    let utf16 = c.encode_utf16(&mut buf);
    if utf16.len() != 1 {
        return send_unicode_char(c);
    }
    let ch = utf16[0];
    // SAFETY: thread id 0 requests the calling thread's layout; no pointers are involved.
    let layout = unsafe { GetKeyboardLayout(0) };
    // SAFETY: ch is a valid UTF-16 code unit and layout was returned by GetKeyboardLayout.
    let mapped = unsafe { VkKeyScanExW(ch, layout) };
    if mapped == -1 {
        return send_unicode_char(c);
    }
    let mapped = mapped as u16;
    let vk = (mapped & 0x00FF) as VIRTUAL_KEY;
    let shift_state = (mapped >> 8) as u8;
    let need_shift = shift_state & 0x01 != 0;
    let need_ctrl = shift_state & 0x02 != 0;
    let need_alt = shift_state & 0x04 != 0;

    let mut inputs = Vec::with_capacity(10);
    if need_shift {
        inputs.push(scancode_input(VK_SHIFT, false));
    }
    if need_ctrl {
        inputs.push(scancode_input(VK_CONTROL, false));
    }
    if need_alt {
        inputs.push(scancode_input(VK_MENU, false));
    }
    inputs.push(scancode_input(vk, false));
    inputs.push(scancode_input(vk, true));
    if need_alt {
        inputs.push(scancode_input(VK_MENU, true));
    }
    if need_ctrl {
        inputs.push(scancode_input(VK_CONTROL, true));
    }
    if need_shift {
        inputs.push(scancode_input(VK_SHIFT, true));
    }
    send_inputs(&inputs)
}

fn send_ctrl_v() -> Result<(), InputError> {
    let inputs = [
        scancode_input(VK_CONTROL, false),
        scancode_input(VK_V, false),
        scancode_input(VK_V, true),
        scancode_input(VK_CONTROL, true),
    ];
    send_inputs(&inputs)
}

fn modifier_down(vk: i32) -> bool {
    // SAFETY: integer virtual-key argument; no pointers or ownership constraints.
    let state = unsafe { GetAsyncKeyState(vk) };
    (state as u16 & 0x8000) != 0
}

fn send_left_click() -> Result<(), InputError> {
    let mouse_event = |flags: u32| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        mouse_event(MOUSEEVENTF_LEFTDOWN),
        mouse_event(MOUSEEVENTF_LEFTUP),
    ];
    send_inputs(&inputs)
}

impl InputEngine for WindowsInputEngine {
    fn get_mouse_position(&self) -> Result<(i32, i32), InputError> {
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: point is a valid out pointer to a live POINT on the stack.
        let ok = unsafe { GetCursorPos(&mut point) };
        if ok == 0 {
            return Err(InputError::MousePositionFailed(
                std::io::Error::last_os_error().to_string(),
            ));
        }
        Ok((point.x, point.y))
    }

    fn click_at(&self, x: i32, y: i32) -> Result<(), InputError> {
        // SAFETY: integer screen coordinates; no pointers are involved.
        let ok = unsafe { SetCursorPos(x, y) };
        if ok == 0 {
            return Err(InputError::ClickFailed(
                std::io::Error::last_os_error().to_string(),
            ));
        }
        std::thread::sleep(Duration::from_millis(CLICK_MOVE_SETTLE_MS));
        send_left_click().map_err(|e| InputError::ClickFailed(e.to_string()))?;
        std::thread::sleep(Duration::from_millis(self.focus_delay_ms));
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<(), InputError> {
        if text.is_empty() {
            return Ok(());
        }
        for c in text.chars() {
            match self.type_strategy {
                TypeStrategy::Unicode => send_unicode_char(c)?,
                TypeStrategy::Scancode => send_scancode_char(c)?,
            }
            if self.char_delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(self.char_delay_ms));
            }
        }
        Ok(())
    }

    fn paste_from_clipboard(&self) -> Result<(), InputError> {
        send_ctrl_v()
    }

    fn wait_for_key_release(&self, timeout_ms: u64) -> bool {
        const MODIFIER_KEYS: [i32; 5] = [
            VK_SHIFT as i32,
            VK_CONTROL as i32,
            VK_MENU as i32,
            VK_LWIN as i32,
            VK_RWIN as i32,
        ];
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            if MODIFIER_KEYS.iter().all(|&vk| !modifier_down(vk)) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(KEY_RELEASE_POLL_MS));
        }
    }
}
