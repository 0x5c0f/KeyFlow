//! Linux X11 input implementation using the XTEST extension directly.
//!
//! Compared to enigo's x11rb backend this implementation:
//! - uses a single persistent X11 connection;
//! - resolves keysyms against the current keyboard layout (level 0/1 of the
//!   current XKB group) and presses Shift instead of temporarily remapping the
//!   global keyboard map for every uppercase/symbol character;
//! - only falls back to a controlled keyboard-map remap for characters that
//!   are not present in the active layout at all, keeping the remapped keysyms
//!   in place long enough for clients to translate the key events before
//!   restoring the map;
//! - can wait until all physical keys are released before typing.

use crate::error::InputError;
use crate::input::{InputEngine, InputOptions};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xkb::ConnectionExt as _;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, ModMask, Window, BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT,
    KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// Delay (ms) between synthetic key events. Passed to XTestFakeInput, which
/// makes the server pace event processing without sleeping our thread.
const KEY_DELAY_MS: u32 = 1;
/// Delay (ms) before the synthetic click press/release.
const CLICK_DELAY_MS: u32 = 2;
/// Time to wait after clicking for the target application to settle focus.
const CLICK_SETTLE_MS: u64 = 60;
/// Time to keep remapped keysyms in place so clients can translate the key
/// events (clients may lazily query the server keyboard map on MappingNotify).
const REMAP_SETTLE_MS: u64 = 120;
/// XKB device spec for the core keyboard (`XkbUseCoreKbd`).
const XKB_USE_CORE_KBD: u16 = 0x0100;
/// Poll interval while waiting for physical keys to be released.
const KEY_RELEASE_POLL_MS: u64 = 5;

pub struct X11InputEngine {
    state: Mutex<Option<X11State>>,
    click_settle_ms: u64,
    key_delay_ms: u32,
}

struct X11State {
    conn: RustConnection,
    root: Window,
}

impl X11State {
    fn connect() -> Result<Self, String> {
        let (conn, screen_num) = RustConnection::connect(None)
            .map_err(|e| format!("Failed to connect to X11 display: {e}"))?;
        let root = conn
            .setup()
            .roots
            .get(screen_num)
            .map(|screen| screen.root)
            .ok_or_else(|| "X11 screen not found".to_string())?;
        Ok(Self { conn, root })
    }
}

impl X11InputEngine {
    pub fn new(options: InputOptions) -> Self {
        let click_settle_ms = options.focus_delay_ms.unwrap_or(CLICK_SETTLE_MS);
        let key_delay_ms = options
            .type_delay_ms
            .and_then(|ms| u32::try_from(ms).ok())
            .unwrap_or(KEY_DELAY_MS);
        Self {
            state: Mutex::new(None),
            click_settle_ms,
            key_delay_ms,
        }
    }

    fn with_state<T>(
        &self,
        make_err: impl Fn(String) -> InputError,
        f: impl FnOnce(&mut X11State) -> Result<T, InputError>,
    ) -> Result<T, InputError> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| make_err("X11 state mutex poisoned".to_string()))?;
        if guard.is_none() {
            *guard = Some(X11State::connect().map_err(&make_err)?);
        }
        let state = guard
            .as_mut()
            .ok_or_else(|| make_err("X11 state unavailable".to_string()))?;
        f(state)
    }
}

/// Keycodes of modifier keys that could alter simulated input (Shift, Control,
/// Alt/Mod1, Super/Mod4, AltGr/Mod5).
fn modifier_keycodes(state: &mut X11State) -> Result<Vec<u8>, InputError> {
    let modmap = state
        .conn
        .get_modifier_mapping()
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?
        .reply()
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
    let per_modifier = usize::from(modmap.keycodes_per_modifier());
    let mut keycodes = Vec::new();
    if per_modifier == 0 {
        return Ok(keycodes);
    }
    for row in [0usize, 2, 3, 6, 7] {
        let start = row * per_modifier;
        if let Some(row_keycodes) = modmap.keycodes.get(start..start + per_modifier) {
            keycodes.extend(row_keycodes.iter().copied().filter(|&kc| kc != 0));
        }
    }
    Ok(keycodes)
}

fn is_key_down(keys: &[u8; 32], keycode: u8) -> bool {
    let byte_index = usize::from(keycode / 8);
    let bit_index = keycode % 8;
    keys.get(byte_index)
        .map(|byte| (byte & (1 << bit_index)) != 0)
        .unwrap_or(false)
}

impl Default for X11InputEngine {
    fn default() -> Self {
        Self::new(InputOptions::default())
    }
}

impl InputEngine for X11InputEngine {
    fn get_mouse_position(&self) -> Result<(i32, i32), InputError> {
        self.with_state(InputError::MousePositionFailed, |state| {
            let reply = state
                .conn
                .query_pointer(state.root)
                .map_err(|e| InputError::MousePositionFailed(e.to_string()))?
                .reply()
                .map_err(|e| InputError::MousePositionFailed(e.to_string()))?;
            Ok((i32::from(reply.root_x), i32::from(reply.root_y)))
        })
    }

    fn click_at(&self, x: i32, y: i32) -> Result<(), InputError> {
        let x = i16::try_from(x)
            .map_err(|_| InputError::ClickFailed(format!("x coordinate out of range: {x}")))?;
        let y = i16::try_from(y)
            .map_err(|_| InputError::ClickFailed(format!("y coordinate out of range: {y}")))?;

        self.with_state(InputError::ClickFailed, |state| {
            // Absolute motion (detail 0), then left button click.
            state
                .conn
                .xtest_fake_input(MOTION_NOTIFY_EVENT, 0, CLICK_DELAY_MS, x11rb::NONE, x, y, 0)
                .map_err(|e| InputError::ClickFailed(e.to_string()))?;
            state
                .conn
                .xtest_fake_input(BUTTON_PRESS_EVENT, 1, CLICK_DELAY_MS, state.root, 0, 0, 0)
                .map_err(|e| InputError::ClickFailed(e.to_string()))?;
            state
                .conn
                .xtest_fake_input(BUTTON_RELEASE_EVENT, 1, CLICK_DELAY_MS, state.root, 0, 0, 0)
                .map_err(|e| InputError::ClickFailed(e.to_string()))?;
            state
                .conn
                .sync()
                .map_err(|e| InputError::ClickFailed(e.to_string()))?;
            Ok(())
        })?;

        std::thread::sleep(Duration::from_millis(self.click_settle_ms));
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<(), InputError> {
        self.with_state(InputError::KeystrokeFailed, |state| {
            inject_text(state, text, false, self.key_delay_ms)
        })
    }

    fn paste_from_clipboard(&self) -> Result<(), InputError> {
        self.with_state(InputError::KeystrokeFailed, |state| {
            let class = focused_window_class(state);
            match select_paste_shortcut(class.as_deref()) {
                PasteShortcut::CtrlV => inject_text(state, "v", true, self.key_delay_ms),
                PasteShortcut::CtrlShiftV => {
                    send_paste_shortcut(state, 0x76, true, true, self.key_delay_ms)
                }
                PasteShortcut::ShiftInsert => {
                    send_paste_shortcut(state, 0xFF63, false, true, self.key_delay_ms)
                }
            }
        })
    }

    fn wait_for_key_release(&self, timeout_ms: u64) -> bool {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let modifier_keycodes =
            match self.with_state(InputError::KeystrokeFailed, modifier_keycodes) {
                Ok(keycodes) => keycodes,
                Err(_) => return true,
            };
        loop {
            let released = self
                .with_state(InputError::KeystrokeFailed, |state| {
                    let reply = state
                        .conn
                        .query_keymap()
                        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?
                        .reply()
                        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
                    Ok(modifier_keycodes
                        .iter()
                        .all(|&keycode| !is_key_down(&reply.keys, keycode)))
                })
                .unwrap_or(true);
            if released {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(KEY_RELEASE_POLL_MS));
        }
    }
}

/// Snapshot of the current X11 keyboard layout.
struct Keymap {
    min_keycode: u8,
    max_keycode: u8,
    keysyms_per_keycode: usize,
    keysyms: Vec<u32>,
    /// Current XKB group (0-based).
    group: usize,
    caps_lock: bool,
    shift_keycode: Option<u8>,
    ctrl_keycode: Option<u8>,
}

impl Keymap {
    fn query(state: &mut X11State) -> Result<Self, InputError> {
        let setup = state.conn.setup();
        let min_keycode = setup.min_keycode;
        let max_keycode = setup.max_keycode;
        let count = max_keycode.saturating_sub(min_keycode).saturating_add(1);

        let mapping = state
            .conn
            .get_keyboard_mapping(min_keycode, count)
            .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?
            .reply()
            .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
        let keysyms_per_keycode = usize::from(mapping.keysyms_per_keycode);
        if keysyms_per_keycode == 0 {
            return Err(InputError::KeystrokeFailed(
                "X11 returned an empty keyboard mapping".to_string(),
            ));
        }

        let modmap = state
            .conn
            .get_modifier_mapping()
            .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?
            .reply()
            .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
        let per_modifier = usize::from(modmap.keycodes_per_modifier());
        let modifier_keycode = |row: usize| -> Option<u8> {
            if per_modifier == 0 {
                return None;
            }
            let start = row * per_modifier;
            modmap
                .keycodes
                .get(start..start + per_modifier)?
                .iter()
                .copied()
                .find(|&keycode| keycode != 0)
        };
        // Modifier rows: 0=Shift, 1=Lock, 2=Control, 3=Mod1 ... 7=Mod5.
        let shift_keycode = modifier_keycode(0);
        let ctrl_keycode = modifier_keycode(2);

        // XKB state gives the effective group and locked modifiers. The XKB
        // extension has to be negotiated first; fall back to the pointer mask
        // (which includes the Lock modifier) when it is unavailable.
        let mut xkb_available = false;
        if let Ok(cookie) = state.conn.xkb_use_extension(1, 0) {
            if let Ok(reply) = cookie.reply() {
                xkb_available = reply.supported;
            }
        }
        let (mut caps_lock, raw_group) = if xkb_available {
            match state.conn.xkb_get_state(XKB_USE_CORE_KBD) {
                Ok(cookie) => match cookie.reply() {
                    Ok(reply) => {
                        let locked: u16 = reply.locked_mods.into();
                        let caps = locked & u16::from(ModMask::LOCK) != 0;
                        (caps, u8::from(reply.group))
                    }
                    Err(_) => (false, 0),
                },
                Err(_) => (false, 0),
            }
        } else {
            (false, 0)
        };
        if !xkb_available {
            if let Ok(cookie) = state.conn.query_pointer(state.root) {
                if let Ok(reply) = cookie.reply() {
                    let mask: u16 = reply.mask.into();
                    caps_lock = mask & u16::from(ModMask::LOCK) != 0;
                }
            }
        }

        // Each XKB group occupies two columns (level 0 and level 1) in the
        // core keyboard mapping for standard two-level keys.
        let max_group = keysyms_per_keycode / 2;
        let group = if usize::from(raw_group) < max_group {
            usize::from(raw_group)
        } else {
            0
        };

        Ok(Self {
            min_keycode,
            max_keycode,
            keysyms_per_keycode,
            keysyms: mapping.keysyms,
            group,
            caps_lock,
            shift_keycode,
            ctrl_keycode,
        })
    }

    fn keysym_at(&self, keycode: u8, column: usize) -> Option<u32> {
        if column >= self.keysyms_per_keycode || keycode < self.min_keycode {
            return None;
        }
        let index = usize::from(keycode - self.min_keycode) * self.keysyms_per_keycode + column;
        self.keysyms.get(index).copied()
    }

    /// Resolve `keysym` to `(keycode, shift)` using the current group's level 0
    /// and level 1 columns.
    fn resolve(&self, keysym: u32) -> Option<(u8, bool)> {
        if keysym == 0 {
            return None;
        }
        let col0 = self.group * 2;
        let col1 = col0 + 1;

        // Prefer an unshifted mapping, then a shifted one.
        if col0 < self.keysyms_per_keycode {
            for keycode in self.min_keycode..=self.max_keycode {
                if self.keysym_at(keycode, col0) == Some(keysym) {
                    return Some((keycode, false));
                }
            }
        }
        if col1 < self.keysyms_per_keycode {
            for keycode in self.min_keycode..=self.max_keycode {
                if self.keysym_at(keycode, col1) == Some(keysym) {
                    return Some((keycode, true));
                }
            }
        }
        None
    }

    fn is_alpha_keycode(&self, keycode: u8) -> bool {
        self.keysym_at(keycode, self.group * 2)
            .map(is_alpha_keysym)
            .unwrap_or(false)
    }

    /// Keycodes that have no keysym mapped at any column.
    fn unused_keycodes(&self) -> Vec<u8> {
        (self.min_keycode..=self.max_keycode)
            .filter(|&keycode| {
                (0..self.keysyms_per_keycode)
                    .all(|col| self.keysym_at(keycode, col).unwrap_or(0) == 0)
            })
            .collect()
    }
}

fn is_alpha_keysym(keysym: u32) -> bool {
    matches!(keysym,
        0x41..=0x5A | 0x61..=0x7A | 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0xFF)
}

/// Convert a char to the X11 keysym that represents it.
fn keysym_for_char(c: char) -> u32 {
    let codepoint = c as u32;
    match c {
        '\n' | '\r' => 0xFF0D, // Return
        '\t' => 0xFF09,        // Tab
        _ if (0x20..=0xFF).contains(&codepoint) => codepoint,
        _ => 0x0100_0000 | codepoint,
    }
}

/// Paste shortcut to simulate, chosen from the focused application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteShortcut {
    CtrlV,
    CtrlShiftV,
    ShiftInsert,
}

fn is_terminal_class(class: &str) -> bool {
    if class.contains("terminal") {
        return true;
    }
    class.split_whitespace().any(|token| {
        matches!(
            token,
            "xterm"
                | "uxterm"
                | "rxvt"
                | "urxvt"
                | "alacritty"
                | "kitty"
                | "konsole"
                | "terminator"
                | "tilix"
                | "wezterm"
                | "foot"
                | "st"
                | "st-256color"
                | "qterminal"
                | "lxterminal"
                | "sakura"
                | "yakuake"
                | "contour"
                | "ghostty"
                | "rio"
        ) || token.starts_with("urxvt")
    })
}

fn is_xterm_class(class: &str) -> bool {
    class
        .split_whitespace()
        .any(|token| matches!(token, "xterm" | "uxterm" | "rxvt") || token.starts_with("urxvt"))
}

/// Decide which paste shortcut to use for a focused window class.
fn select_paste_shortcut(window_class: Option<&str>) -> PasteShortcut {
    let Some(class) = window_class else {
        return PasteShortcut::CtrlV;
    };
    if !is_terminal_class(class) {
        return PasteShortcut::CtrlV;
    }
    if is_xterm_class(class) {
        PasteShortcut::ShiftInsert
    } else {
        PasteShortcut::CtrlShiftV
    }
}

/// WM_CLASS of the currently focused window, walking up to the top-level
/// window when the focus is on a child window.
fn focused_window_class(state: &mut X11State) -> Option<String> {
    let focus = state.conn.get_input_focus().ok()?.reply().ok()?.focus;
    // None (0) / PointerRoot (1) do not belong to an application window.
    if focus <= 1 {
        return None;
    }
    let mut window = focus;
    for _ in 0..8 {
        if let Some(class) = window_class(state, window) {
            return Some(class);
        }
        if window == state.root {
            break;
        }
        let tree = state.conn.query_tree(window).ok()?.reply().ok()?;
        if tree.parent == 0 || tree.parent == window {
            break;
        }
        window = tree.parent;
    }
    None
}

fn window_class(state: &mut X11State, window: Window) -> Option<String> {
    let reply = state
        .conn
        .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
        .ok()?
        .reply()
        .ok()?;
    if reply.format != 8 || reply.value.is_empty() {
        return None;
    }
    let value = String::from_utf8_lossy(&reply.value).to_lowercase();
    let parts: Vec<&str> = value.split('\0').filter(|part| !part.is_empty()).collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

/// Send a paste shortcut as `[Ctrl] [Shift] <keysym>`.
fn send_paste_shortcut(
    state: &mut X11State,
    keysym: u32,
    use_ctrl: bool,
    use_shift: bool,
    delay_ms: u32,
) -> Result<(), InputError> {
    let keymap = Keymap::query(state)?;
    let (keycode, raw_shift) = keymap.resolve(keysym).ok_or_else(|| {
        InputError::KeystrokeFailed(format!("Keysym 0x{keysym:X} not found in keyboard layout"))
    })?;
    let ctrl_keycode = if use_ctrl {
        Some(keymap.ctrl_keycode.ok_or_else(|| {
            InputError::KeystrokeFailed("No Control keycode found in modifier map".to_string())
        })?)
    } else {
        None
    };
    let shift_keycode = if use_shift || raw_shift {
        Some(keymap.shift_keycode.ok_or_else(|| {
            InputError::KeystrokeFailed("No Shift keycode found in modifier map".to_string())
        })?)
    } else {
        None
    };

    if let Some(ctrl) = ctrl_keycode {
        send_key(state, ctrl, true, delay_ms)?;
    }
    if let Some(shift) = shift_keycode {
        send_key(state, shift, true, delay_ms)?;
    }
    send_key(state, keycode, true, delay_ms)?;
    send_key(state, keycode, false, delay_ms)?;
    if let Some(shift) = shift_keycode {
        send_key(state, shift, false, delay_ms)?;
    }
    if let Some(ctrl) = ctrl_keycode {
        send_key(state, ctrl, false, delay_ms)?;
    }
    state
        .conn
        .sync()
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
    Ok(())
}

/// Send a single XTEST key press/release.
fn send_key(state: &X11State, keycode: u8, press: bool, delay_ms: u32) -> Result<(), InputError> {
    let event_type = if press {
        KEY_PRESS_EVENT
    } else {
        KEY_RELEASE_EVENT
    };
    state
        .conn
        .xtest_fake_input(event_type, keycode, delay_ms, state.root, 0, 0, 0)
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))
        .map(|_| ())
}

/// A single character to type: its keysym and, if already present in the
/// current layout, the keycode plus raw shift requirement.
#[derive(Clone, Copy)]
struct PlannedChar {
    keysym: u32,
    mapping: Option<(u8, bool)>,
}

/// Split the planned characters into contiguous batches, each using at most
/// `capacity` distinct unmapped keysyms. Mapped characters do not consume
/// capacity.
fn partition_batches(plan: &[PlannedChar], capacity: usize) -> Vec<(usize, usize)> {
    let mut batches = Vec::new();
    let mut start = 0usize;
    while start < plan.len() {
        let mut used: Vec<u32> = Vec::new();
        let mut end = start;
        while end < plan.len() {
            match plan[end].mapping {
                Some(_) => end += 1,
                None => {
                    let keysym = plan[end].keysym;
                    if used.contains(&keysym) {
                        end += 1;
                    } else if used.len() < capacity {
                        used.push(keysym);
                        end += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        if end == start {
            break;
        }
        batches.push((start, end));
        start = end;
    }
    batches
}

/// Apply temporary keysym overrides to a set of keycodes using a single
/// ChangeKeyboardMapping request spanning from the lowest to the highest
/// overridden keycode. Returns the changed range for restoration, or None if
/// there is nothing to override.
fn apply_keyboard_overrides(
    state: &mut X11State,
    keymap: &Keymap,
    overrides: &[(u32, u8)],
) -> Result<Option<(u8, u8)>, InputError> {
    if overrides.is_empty() {
        return Ok(None);
    }
    let first = overrides
        .iter()
        .map(|&(_, keycode)| keycode)
        .min()
        .ok_or_else(|| InputError::KeystrokeFailed("Empty keyboard override".to_string()))?;
    let last = overrides
        .iter()
        .map(|&(_, keycode)| keycode)
        .max()
        .ok_or_else(|| InputError::KeystrokeFailed("Empty keyboard override".to_string()))?;
    let count = last - first + 1;
    let per = keymap.keysyms_per_keycode;
    let mut syms = Vec::with_capacity(usize::from(count) * per);
    for keycode in first..=last {
        let base = usize::from(keycode - keymap.min_keycode) * per;
        let original = keymap
            .keysyms
            .get(base..base + per)
            .ok_or_else(|| InputError::KeystrokeFailed("Keyboard map out of range".to_string()))?;
        if let Some(&(keysym, _)) = overrides.iter().find(|&&(_, kc)| kc == keycode) {
            syms.extend(std::iter::repeat_n(keysym, per));
        } else {
            syms.extend_from_slice(original);
        }
    }
    let per_u8 = u8::try_from(per)
        .map_err(|_| InputError::KeystrokeFailed("Unsupported keysyms_per_keycode".to_string()))?;
    state
        .conn
        .change_keyboard_mapping(count, first, per_u8, &syms)
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
    Ok(Some((first, count)))
}

/// Restore a keyboard mapping range changed by `apply_keyboard_overrides`.
fn restore_keyboard_range(
    state: &mut X11State,
    keymap: &Keymap,
    first: u8,
    count: u8,
) -> Result<(), InputError> {
    let per = keymap.keysyms_per_keycode;
    let start = usize::from(first - keymap.min_keycode) * per;
    let len = usize::from(count) * per;
    let original = keymap
        .keysyms
        .get(start..start + len)
        .ok_or_else(|| InputError::KeystrokeFailed("Keyboard map out of range".to_string()))?;
    let per_u8 = u8::try_from(per)
        .map_err(|_| InputError::KeystrokeFailed("Unsupported keysyms_per_keycode".to_string()))?;
    state
        .conn
        .change_keyboard_mapping(count, first, per_u8, original)
        .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
    Ok(())
}

/// Inject `text` by simulating key presses. When `hold_ctrl` is true, the
/// Control key is held around the injected text (used for Ctrl+V paste).
fn inject_text(
    state: &mut X11State,
    text: &str,
    hold_ctrl: bool,
    delay_ms: u32,
) -> Result<(), InputError> {
    if text.is_empty() {
        return Ok(());
    }

    let keymap = Keymap::query(state)?;
    let spare_keycodes = keymap.unused_keycodes();

    let mut plan: Vec<PlannedChar> = Vec::with_capacity(text.chars().count());
    for c in text.chars() {
        let keysym = keysym_for_char(c);
        if keysym == 0 {
            continue;
        }
        let mapping = keymap.resolve(keysym);
        plan.push(PlannedChar { keysym, mapping });
    }
    if plan.is_empty() {
        return Ok(());
    }

    let needs_remap = plan.iter().any(|p| p.mapping.is_none());
    if needs_remap && spare_keycodes.is_empty() {
        return Err(InputError::KeystrokeFailed(
            "No unused keycode available to type characters not present in the current keyboard layout"
                .to_string(),
        ));
    }

    // Split the text into contiguous batches, each using at most
    // `spare_keycodes.len()` distinct unmapped keysyms, so arbitrary text
    // (e.g. long CJK clipboard content) can be typed by reusing the spare
    // keycodes batch by batch.
    let batches = partition_batches(&plan, spare_keycodes.len());
    let covered = batches.last().map(|&(_, end)| end).unwrap_or(0);
    if covered != plan.len() {
        return Err(InputError::KeystrokeFailed(
            "No unused keycode available to type characters not present in the current keyboard layout"
                .to_string(),
        ));
    }

    let ctrl_keycode = if hold_ctrl {
        Some(keymap.ctrl_keycode.ok_or_else(|| {
            InputError::KeystrokeFailed("No Control keycode found in modifier map".to_string())
        })?)
    } else {
        None
    };
    if let Some(ctrl) = ctrl_keycode {
        send_key(state, ctrl, true, delay_ms)?;
    }

    let send_result = (|| -> Result<(), InputError> {
        for &(batch_start, batch_end) in &batches {
            // Assign spare keycodes to distinct unmapped keysyms in this batch.
            let mut remap_table: Vec<(u32, u8)> = Vec::new();
            for item in &plan[batch_start..batch_end] {
                if item.mapping.is_none() && !remap_table.iter().any(|(ks, _)| *ks == item.keysym) {
                    let keycode = spare_keycodes[remap_table.len()];
                    remap_table.push((item.keysym, keycode));
                }
            }

            // Install the temporary mappings for this batch in a single
            // ChangeKeyboardMapping request (avoids broadcasting a storm of
            // MappingNotify events to all X clients).
            let changed_range = apply_keyboard_overrides(state, &keymap, &remap_table)?;

            // Send key events for this batch in order.
            for item in &plan[batch_start..batch_end] {
                let (keycode, raw_shift) = match item.mapping {
                    Some(mapping) => mapping,
                    None => {
                        let keycode = remap_table
                            .iter()
                            .find(|(ks, _)| *ks == item.keysym)
                            .map(|(_, keycode)| *keycode)
                            .ok_or_else(|| {
                                InputError::KeystrokeFailed(format!(
                                    "No keycode mapped for keysym 0x{:X}",
                                    item.keysym
                                ))
                            })?;
                        (keycode, false)
                    }
                };

                // Caps Lock toggles the case of alphabetic keys. Cancel it by
                // pressing Shift when needed (and vice versa). Shortcuts
                // (Ctrl+V) must not get an extra Shift, so skip this
                // adjustment while holding Control for a clipboard paste.
                let shift = if !hold_ctrl
                    && item.mapping.is_some()
                    && keymap.caps_lock
                    && keymap.is_alpha_keycode(keycode)
                {
                    !raw_shift
                } else {
                    raw_shift
                };

                if shift {
                    let shift_keycode = keymap.shift_keycode.ok_or_else(|| {
                        InputError::KeystrokeFailed(
                            "No Shift keycode found in modifier map".to_string(),
                        )
                    })?;
                    send_key(state, shift_keycode, true, delay_ms)?;
                    send_key(state, keycode, true, delay_ms)?;
                    send_key(state, keycode, false, delay_ms)?;
                    send_key(state, shift_keycode, false, delay_ms)?;
                } else {
                    send_key(state, keycode, true, delay_ms)?;
                    send_key(state, keycode, false, delay_ms)?;
                }
            }

            state
                .conn
                .sync()
                .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;

            if let Some((first, count)) = changed_range {
                // Give clients time to process MappingNotify and translate the
                // key events before reusing/restoring the spare keycodes.
                std::thread::sleep(Duration::from_millis(REMAP_SETTLE_MS));
                restore_keyboard_range(state, &keymap, first, count)?;
                state
                    .conn
                    .sync()
                    .map_err(|e| InputError::KeystrokeFailed(e.to_string()))?;
            }
        }
        Ok(())
    })();

    if let Some(ctrl) = ctrl_keycode {
        let _ = send_key(state, ctrl, false, delay_ms);
    }
    let _ = state.conn.sync();
    send_result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a tiny two-level, two-group keymap for tests:
    /// keycode 10 -> [a, A, a, A]
    /// keycode 11 -> [1, exclam, 1, exclam]
    /// keycode 12 -> [space, 0, space, 0]
    fn test_keymap(group: usize, caps_lock: bool) -> Keymap {
        Keymap {
            min_keycode: 10,
            max_keycode: 13,
            keysyms_per_keycode: 4,
            keysyms: vec![
                0x61, 0x41, 0x61, 0x41, // keycode 10: a A a A
                0x31, 0x21, 0x31, 0x21, // keycode 11: 1 ! 1 !
                0x20, 0x00, 0x20, 0x00, // keycode 12: space
                0x00, 0x00, 0x00, 0x00, // keycode 13: unused
            ],
            group,
            caps_lock,
            shift_keycode: Some(50),
            ctrl_keycode: Some(37),
        }
    }

    #[test]
    fn resolves_unshifted_and_shifted_keysyms() {
        let keymap = test_keymap(0, false);
        assert_eq!(keymap.resolve(0x61), Some((10, false)));
        assert_eq!(keymap.resolve(0x41), Some((10, true)));
        assert_eq!(keymap.resolve(0x31), Some((11, false)));
        assert_eq!(keymap.resolve(0x21), Some((11, true)));
        assert_eq!(keymap.resolve(0x20), Some((12, false)));
        assert_eq!(keymap.resolve(0x7A), None);
    }

    #[test]
    fn resolves_using_current_group() {
        let group0 = test_keymap(0, false);
        let group1 = test_keymap(1, false);
        assert_eq!(group0.resolve(0x61), Some((10, false)));
        assert_eq!(group1.resolve(0x61), Some((10, false)));

        // A keymap where group 1 has different keysyms.
        let mut keymap = test_keymap(1, false);
        keymap.keysyms = vec![
            0x00, 0x00, 0x61, 0x41, // keycode 10: group1 = a A
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        assert_eq!(keymap.resolve(0x61), Some((10, false)));
        assert_eq!(keymap.resolve(0x41), Some((10, true)));
    }

    #[test]
    fn caps_lock_inverts_shift_for_alpha_keys() {
        // The resolution table itself reports the raw shift requirement. The
        // capslock adjustment happens in inject_text based on is_alpha_keycode.
        let keymap = test_keymap(0, true);
        assert!(keymap.caps_lock);
        assert!(keymap.is_alpha_keycode(10));
        assert!(!keymap.is_alpha_keycode(11));
        assert!(!keymap.is_alpha_keycode(12));
    }

    #[test]
    fn finds_unused_keycodes() {
        let keymap = test_keymap(0, false);
        assert_eq!(keymap.unused_keycodes(), vec![13]);
    }

    #[test]
    fn converts_chars_to_keysyms() {
        assert_eq!(keysym_for_char('a'), 0x61);
        assert_eq!(keysym_for_char('A'), 0x41);
        assert_eq!(keysym_for_char(' '), 0x20);
        assert_eq!(keysym_for_char('!'), 0x21);
        assert_eq!(keysym_for_char('\n'), 0xFF0D);
        assert_eq!(keysym_for_char('中'), 0x0100_4E2D);
    }

    #[test]
    fn alpha_keysym_detection() {
        assert!(is_alpha_keysym(0x61));
        assert!(is_alpha_keysym(0x41));
        assert!(is_alpha_keysym(0xE9));
        assert!(!is_alpha_keysym(0x31));
        assert!(!is_alpha_keysym(0x21));
    }

    fn planned(keysym: u32, mapped: bool) -> PlannedChar {
        PlannedChar {
            keysym,
            mapping: if mapped { Some((10, false)) } else { None },
        }
    }

    #[test]
    fn partitions_batches_by_unique_unmapped_capacity() {
        let plan = vec![
            planned(0x100, false),
            planned(0x61, true),
            planned(0x101, false),
            planned(0x102, false),
            planned(0x100, false),
            planned(0x62, true),
            planned(0x103, false),
        ];
        let batches = partition_batches(&plan, 2);
        assert_eq!(batches, vec![(0, 3), (3, 6), (6, 7)]);

        // Reassembling the batches preserves the original character order.
        let mut indices: Vec<usize> = Vec::new();
        for (start, end) in batches {
            indices.extend(start..end);
        }
        assert_eq!(indices, (0..plan.len()).collect::<Vec<_>>());
    }

    #[test]
    fn mapped_characters_do_not_consume_batch_capacity() {
        let plan = vec![
            planned(0x61, true),
            planned(0x62, true),
            planned(0x63, true),
        ];
        assert_eq!(partition_batches(&plan, 0), vec![(0, 3)]);
    }

    #[test]
    fn detects_pressed_keycodes() {
        let mut keys = [0u8; 32];
        keys[37 / 8] |= 1 << (37 % 8);
        assert!(is_key_down(&keys, 37));
        assert!(!is_key_down(&keys, 38));
    }

    #[test]
    fn selects_paste_shortcut_by_window_class() {
        assert_eq!(select_paste_shortcut(None), PasteShortcut::CtrlV);
        assert_eq!(select_paste_shortcut(Some("code")), PasteShortcut::CtrlV);
        assert_eq!(
            select_paste_shortcut(Some("gnome-terminal-server gnome-terminal")),
            PasteShortcut::CtrlShiftV
        );
        assert_eq!(
            select_paste_shortcut(Some("org.gnome.terminal")),
            PasteShortcut::CtrlShiftV
        );
        assert_eq!(
            select_paste_shortcut(Some("alacritty alacritty")),
            PasteShortcut::CtrlShiftV
        );
        assert_eq!(
            select_paste_shortcut(Some("xterm xterm")),
            PasteShortcut::ShiftInsert
        );
        assert_eq!(
            select_paste_shortcut(Some("urxvt urxvt")),
            PasteShortcut::ShiftInsert
        );
    }
}
