//! Daemon lifecycle management.
//!
//! The daemon loads config, registers hotkeys, and enters the event loop.
//! Each hotkey triggers: wait for key release -> click at cursor -> get
//! password -> type/paste password.

use crate::clipboard_holder::ClipboardHolder;
use crate::config::binding::InputMode;
use crate::config::Config;
use crate::error::{InputError, KeyflowError};
use crate::hotkey;
use crate::input::{self, InputEngine};
use crate::provider::{self, cached::CachedProvider, PasswordProvider};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Maximum time to wait for the user to release the hotkey/modifier keys.
const KEY_RELEASE_TIMEOUT_MS: u64 = 1500;
/// Delay after writing the clipboard and before sending Ctrl+V.
const PASTE_SETTLE_MS: u64 = 50;

/// Run the daemon with the given config.
pub fn run(config: Config) -> Result<(), KeyflowError> {
    #[cfg(target_os = "linux")]
    let _state_guard = crate::linux_state::acquire(&Config::default_path())
        .map_err(|e| KeyflowError::Io(std::io::Error::other(e)))?;

    #[cfg(target_os = "windows")]
    let _pid_guard = {
        crate::windows_ipc::ensure_single_instance()
            .map_err(|e| KeyflowError::Io(std::io::Error::other(e)))?;
        crate::windows_ipc::write_pid_file(&Config::default_path());
        struct PidFileGuard;
        impl Drop for PidFileGuard {
            fn drop(&mut self) {
                crate::windows_ipc::remove_pid_file();
            }
        }
        PidFileGuard
    };

    // Set BW_SESSION from config if available
    if let Some(ref session) = config.settings.bw_session {
        if !session.is_empty() {
            std::env::set_var("BW_SESSION", session);
            log::debug!("BW_SESSION set from config");
        }
    }

    let input_options = input::InputOptions {
        focus_delay_ms: config.settings.focus_delay_ms,
        type_delay_ms: config.settings.type_delay_ms,
        type_strategy: config
            .settings
            .type_strategy
            .unwrap_or(crate::config::binding::TypeStrategy::Unicode),
    };
    let input_engine: Arc<dyn InputEngine> = Arc::from(input::create_engine(input_options));
    let clipboard = Arc::new(ClipboardHolder::new());
    let mut hotkey_mgr = hotkey::create_hotkey_manager()?;

    // Register each binding as a hotkey
    for binding in &config.bindings {
        let provider: Option<Box<dyn PasswordProvider>> = if binding.provider == "static" {
            // Static provider requires content field
            match binding.content {
                Some(ref content) => Some(provider::create_static_provider(
                    content.clone(),
                    binding.encrypted,
                    config.settings.encryption_key.clone(),
                )),
                None => {
                    log::warn!(
                        "Skipping binding '{}': provider='static' requires 'content' field",
                        binding.name
                    );
                    continue;
                }
            }
        } else {
            provider::create_provider(&binding.provider, binding.cli_path.clone())
        };

        let provider = match provider {
            Some(p) => p,
            None => {
                log::warn!(
                    "Skipping binding '{}': unknown provider '{}'",
                    binding.name,
                    binding.provider
                );
                continue;
            }
        };

        // Wrap with cache if cache_secs is configured
        let provider: Box<dyn PasswordProvider> = match binding.cache_secs {
            Some(secs) if secs > 0 => {
                log::debug!(
                    "Binding '{}': caching enabled ({}s TTL)",
                    binding.name,
                    secs
                );
                Box::new(CachedProvider::new(provider, secs))
            }
            _ => provider,
        };
        let provider: Arc<dyn PasswordProvider> = Arc::from(provider);

        let input = Arc::clone(&input_engine);
        let clipboard = Arc::clone(&clipboard);
        let binding_name = binding.name.clone();
        let binding_hotkey = binding.hotkey.clone();
        let item_id = binding.item_id.clone();
        let clear_secs = binding
            .clipboard_clear_after_secs
            .unwrap_or(config.settings.clipboard_clear_after_secs);
        let input_mode = binding.input_mode;
        let busy = Arc::new(AtomicBool::new(false));

        let callback: hotkey::HotkeyCallback = Box::new(move || {
            if busy.swap(true, Ordering::SeqCst) {
                log::warn!(
                    "Binding '{}' is already running, ignoring trigger",
                    binding_name
                );
                return;
            }

            let input = Arc::clone(&input);
            let provider = Arc::clone(&provider);
            let clipboard = Arc::clone(&clipboard);
            let busy_guard = Arc::clone(&busy);
            let binding_name = binding_name.clone();
            let binding_hotkey = binding_hotkey.clone();
            let item_id = item_id.clone();

            std::thread::spawn(move || {
                handle_trigger(
                    &*input,
                    &*provider,
                    &clipboard,
                    &binding_name,
                    &binding_hotkey,
                    item_id.as_deref(),
                    input_mode,
                    clear_secs,
                );
                busy_guard.store(false, Ordering::SeqCst);
            });
        });

        hotkey_mgr.register(&binding.hotkey, callback)?;
    }

    log::info!("KeyFlow daemon running. Press Ctrl+C to stop.");

    // Handle Ctrl+C — call hotkey_mgr.stop() to break the event loop
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_flag_clone = stop_flag.clone();
    if let Err(e) = ctrlc::set_handler(move || {
        stop_flag_clone.store(true, Ordering::SeqCst);
    }) {
        #[cfg(target_os = "windows")]
        {
            // The background agent runs without a console; Ctrl+C handling is
            // optional there, `keyflow stop` uses the named stop event.
            log::debug!("Ctrl+C handler unavailable: {e}");
        }
        #[cfg(not(target_os = "windows"))]
        {
            return Err(KeyflowError::Io(std::io::Error::other(e.to_string())));
        }
    }

    // Run the event loop in a thread so we can monitor the stop flag
    let running = hotkey_mgr.running_flag();
    std::thread::spawn(move || {
        while !stop_flag.load(Ordering::SeqCst) {
            #[cfg(target_os = "windows")]
            {
                if crate::windows_ipc::consume_stop_request() {
                    log::info!("Stop request received, shutting down");
                    stop_flag.store(true, Ordering::SeqCst);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        running.store(false, Ordering::SeqCst);
    });

    hotkey_mgr.run()?;

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_trigger(
    input: &dyn InputEngine,
    provider: &dyn PasswordProvider,
    clipboard: &Arc<ClipboardHolder>,
    binding_name: &str,
    binding_hotkey: &str,
    item_id: Option<&str>,
    input_mode: InputMode,
    clear_secs: u64,
) {
    log::info!("=== Hotkey triggered: {binding_hotkey} ({binding_name}) ===");

    // 1. Get mouse position
    log::debug!("[{binding_name}] Step 1: Getting mouse position...");
    let (x, y) = match input.get_mouse_position() {
        Ok((x, y)) => {
            log::debug!("[{binding_name}] Mouse position: ({x}, {y})");
            (x, y)
        }
        Err(e) => {
            log::error!("[{binding_name}] Failed to get mouse position: {e}");
            return;
        }
    };

    // 2. Wait until the hotkey and modifier keys are actually released before
    //    proceeding, so that the simulated input is not combined with still
    //    held Ctrl/Shift/Alt keys.
    log::debug!("[{binding_name}] Step 2: Waiting for modifier keys to release...");
    let wait_start = Instant::now();
    if !input.wait_for_key_release(KEY_RELEASE_TIMEOUT_MS) {
        log::warn!(
            "[{binding_name}] Modifier keys still held after {} ms, aborting input",
            wait_start.elapsed().as_millis()
        );
        return;
    }
    log::debug!(
        "[{binding_name}] Modifiers released after {} ms",
        wait_start.elapsed().as_millis()
    );

    // 3. Click at mouse position to focus the target field
    log::debug!("[{binding_name}] Step 3: Clicking at ({x}, {y}) to focus target...");
    if let Err(e) = input.click_at(x, y) {
        log::error!("[{binding_name}] Failed to click: {e}");
        return;
    }
    log::debug!("[{binding_name}] Click successful, focus settled");

    // 4. Get password from provider
    log::debug!(
        "[{binding_name}] Step 4: Getting password from provider '{}'...",
        provider.name()
    );
    let password = if let Some(id) = item_id {
        log::debug!("[{binding_name}] Using item_id: {id}");
        provider.get_password_for(id)
    } else {
        provider.get_password()
    };

    let password = match password {
        Ok(p) => {
            log::debug!("[{binding_name}] Password retrieved ({} chars)", p.len());
            p
        }
        Err(e) => {
            log::error!("[{binding_name}] Failed to get password: {e}");
            return;
        }
    };

    // 5. Input text using the configured mode
    log::debug!(
        "[{binding_name}] Step 5: Input mode={input_mode:?}, text_len={}",
        password.len()
    );
    let mut clipboard_restore: Option<String> = None;
    let mut clipboard_generation: Option<u64> = None;
    let input_result = match input_mode {
        InputMode::Type | InputMode::Auto => {
            log::debug!("[{binding_name}] Typing character by character...");
            input.type_text(&password)
        }
        InputMode::Paste => {
            log::debug!("[{binding_name}] Pasting via clipboard shortcut...");
            // Save the previous clipboard content only when it may need to be
            // restored later; reading it unconditionally adds latency when
            // another clipboard manager owns the selection.
            let previous = if clear_secs > 0 {
                clipboard.get_text()
            } else {
                None
            };
            let result = match clipboard.set_text(&password) {
                Ok(generation) => {
                    clipboard_generation = Some(generation);
                    // Give X11 a moment to establish the new selection owner
                    // before the target application requests the clipboard.
                    std::thread::sleep(Duration::from_millis(PASTE_SETTLE_MS));
                    input.paste_from_clipboard()
                }
                Err(e) => Err(InputError::KeystrokeFailed(e)),
            };
            if result.is_ok() && clear_secs > 0 {
                clipboard_restore = Some(previous.unwrap_or_default());
            }
            result
        }
    };

    if let Err(e) = input_result {
        log::error!("[{binding_name}] Failed to input text: {e}");
        return;
    }

    log::info!(
        "[{binding_name}] ✓ Password typed successfully ({} chars)",
        password.len()
    );

    // 6. Restore/clear clipboard after delay (only if clipboard still contains
    //    our text). The ClipboardHolder stays alive, so the restored content
    //    remains available to other applications.
    if clear_secs > 0 {
        let secs = clear_secs;
        let name_for_clear = binding_name.to_string();
        let input_text = password.clone();
        let restore_to = clipboard_restore.unwrap_or_default();
        let generation = clipboard_generation;
        let holder = Arc::clone(clipboard);
        log::debug!(
            "[{binding_name}] Step 6: Clipboard will be restored in {secs}s (if unchanged)"
        );
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(secs));
            if holder.clear_if_unchanged(&input_text, &restore_to, generation) {
                log::debug!("[{name_for_clear}] Clipboard cleared/restored after {secs}s");
            } else {
                log::debug!("[{name_for_clear}] Clipboard changed by user, skipping clear");
            }
        });
    } else {
        log::debug!("[{binding_name}] Step 6: Clipboard clear disabled");
    }
}
