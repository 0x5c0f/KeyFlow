# KeyFlow

English | [简体中文](README.md)

A non-paste password input assistant — bypass paste-disabled password fields by simulating keyboard input, with support for normal paste mode in editors.

## Use Cases

- Any input field that disables paste functionality
- Integration with password managers like Bitwarden
- Formatted paste in normal editors
- Quick input of fixed text (email addresses, API keys, etc.)

## How It Works

1. Hover the mouse over the target input field
2. Press a global hotkey (e.g., F7)
3. KeyFlow automatically: captures mouse position → clicks to focus → retrieves password → inputs text
4. Based on `input_mode` configuration:
   - `type` (default): simulates keyboard input character by character, bypasses paste-disabled fields
   - `paste`: clipboard + Ctrl+V paste, preserves formatting

## System Requirements

| Platform | Status | Dependency |
|----------|--------|------------|
| Linux (X11) | ✅ Supported | None (pure Rust X11 backend) |
| Linux (Wayland) | ❌ Not supported | — |
| macOS | ❌ Not supported (platform interface reserved) | — |
| Windows | ✅ Supported (10/11) | None (Win32 SendInput; per-user background agent) |

> **Note:** The Linux X11 version implements both global hotkeys and keyboard/mouse injection with pure Rust `x11rb` (XTEST), with no additional system dependencies. Input is resolved against the current keyboard layout (Shift / CapsLock / multiple layouts), so uppercase letters and symbols no longer modify the global keyboard map.
>
> **Windows note:** The Windows build uses `RegisterHotKey` for global hotkeys and `SendInput` for keyboard/mouse injection, running as a per-user background process (not a Windows Service). To type into elevated (administrator) windows, run KeyFlow elevated as well (UIPI restriction).

## Installation

### Build from Source

```bash
git clone https://github.com/0x5c0f/keyflow.git
cd keyflow
make build
make install  # Install to ~/.local/bin/ (no sudo required)
```

### Install from Tarball

```bash
# Download and extract
tar -xzf keyflow-*-x86_64-linux.tar.gz
cd keyflow-*-x86_64-linux

# One-click install (binary + config + systemd service)
make install

# Uninstall
make uninstall

# Upgrade (stop → install → start)
make upgrade
```

### systemd Service (Recommended)

After installation, the systemd user service is automatically enabled for auto-start and process supervision:

```bash
# Start service
systemctl --user start keyflow

# Check status
systemctl --user status keyflow

# View logs
journalctl --user -u keyflow -f

# Check KeyFlow status (daemon state/PID/active config path)
keyflow status
```

On Linux, `keyflow run` uses a single-instance state file at `$XDG_RUNTIME_DIR/keyflow/keyflow.pid` (fallback `~/.local/state/keyflow`); the systemd unit creates/cleans the directory via `RuntimeDirectory=keyflow`. `keyflow status` shows `Daemon: running (pid X)` or `not running` and the config path actually loaded by the daemon. For a custom config, override the unit with `systemctl --user edit keyflow` and set `ExecStart=... run --config /path/to/keyflow.toml`.

### Windows

Download `keyflow-*-windows-x86_64.zip` from a release and extract:

- `keyflow.exe` — CLI tool
- `keyflow-agent.exe` — internal background agent managed by `keyflow.exe` (double-clicking it shows a notice and exits)
- `stop` writes `%LOCALAPPDATA%\keyflow\stop.request` for a graceful exit and falls back to terminating by PID; `autostart uninstall` also stops a running agent
- `keyflow.toml.example`, `README.md`, `INSTALL-WINDOWS.md`

Config path: `%APPDATA%\keyflow\keyflow.toml` (any path can be selected with the global `--config <PATH>` option)

```powershell
# Run in the foreground (debug/first test)
.\keyflow.exe run

# Stop from another terminal (or Ctrl+C in the foreground window)
.\keyflow.exe stop

# Per-user autostart via HKCU Run (no administrator required)
.\keyflow.exe autostart install   # register HKCU Run and start the agent immediately
.\keyflow.exe autostart status
.\keyflow.exe autostart uninstall   # remove autostart and stop a running agent
```

Log file: `%LOCALAPPDATA%\keyflow\keyflow.log`

Windows notes:

- No Windows Service is used (Session 0 isolation prevents services from injecting input into the user desktop); a per-user interactive-session process is used instead.
- Typing into elevated windows requires running KeyFlow elevated (UIPI silently drops otherwise); UAC secure desktop prompts cannot be automated.
- `type` mode defaults to Unicode `SendInput` (`KEYEVENTF_UNICODE`), supporting CJK/emoji. For RDP/VNC/legacy consoles that ignore Unicode injection, set `type_strategy = "scancode"` in `[settings]`.
- Per-Monitor-V2 DPI awareness is enabled automatically for high-DPI/multi-monitor setups.
- Passwords written to the clipboard are marked to be excluded from Windows clipboard history/cloud sync.
- `paste` mode sends `Ctrl+V` on Windows.

### Development Mode

```bash
make build
# Binary at target/debug/keyflow
```

## Quick Start

### 1. View Help

```bash
keyflow --help
```

### 2. Configure Bitwarden (Optional)

```bash
# Install Bitwarden CLI
npm install -g @bitwarden/cli

# First login
bw login

# Unlock and save session (interactive password input)
keyflow unlock
```

### 3. Add Hotkey Bindings

```bash
# Clipboard + character input (bypass paste-disabled fields)
keyflow bind add --name "my-server" --hotkey "F7" --provider clipboard

# Bitwarden + character input
keyflow bind add --name "vnc-server" --hotkey "F8" --provider bitwarden --item-id "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"

# Static text (plaintext)
keyflow bind add --name "Email" --hotkey "F9" --provider static --content "user@example.com"

# Static text (encrypted)
keyflow bind add --name "API Key" --hotkey "F10" --provider static --content "enc:v1:xxx" --encrypted

# Combination keys
keyflow bind add --name "secure" --hotkey "Ctrl+Shift+F7" --provider clipboard

# Optional: input mode / cache duration / clipboard clear delay
keyflow bind add --name "editor-paste" --hotkey "F11" --provider clipboard --input-mode paste
keyflow bind add --name "cached-password" --hotkey "F12" --provider bitwarden --item-id "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" --input-mode type --cache-secs 300 --clipboard-clear-after-secs 5
```

### Hotkey Format

Single keys and combinations supported, modifiers connected with `+`:

| Format | Example | Description |
|--------|---------|-------------|
| Single key | `F7` | Function keys |
| Modifier+key | `Ctrl+F7` | Single modifier |
| Multi-modifier+key | `Ctrl+Shift+F7` | Multiple modifiers |
| Modifier+letter | `Ctrl+P` | Modifier + regular key |

**Supported modifiers:** `Ctrl`, `Shift`, `Alt`, `Super`

**Supported keys:** `F1`-`F24`, `A`-`Z`, `0`-`9`, `Space`, `Tab`, `Esc`, `Enter`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, arrow keys, punctuation

View bindings:
```bash
keyflow bind list
```

### 4. Start Daemon

```bash
# Foreground (debugging / log output)
keyflow run

# Background: on Linux prefer the systemd user service
systemctl --user start keyflow

# Windows background/autostart: keyflow.exe autostart install (see the Windows section)
```

### 5. Usage

1. Hover mouse over target input field
2. Press F7 (or your configured hotkey)
3. Password is input automatically

## Input Modes

Each binding can configure `input_mode` to control how text is delivered:

| Mode | Behavior | Use Case |
|------|----------|----------|
| `auto` | Default, equivalent to `type` | Safe default when not configured |
| `type` | Character-by-character keyboard input | Paste-disabled fields (VNC, password boxes) |
| `paste` | Clipboard paste (Ctrl+V in normal apps; terminal shortcuts Ctrl+Shift+V / Shift+Insert in terminals) | Normal editors and terminals (preserves formatting) |

**Configuration Example:**

```toml
# Character input (bypass paste-disabled fields)
[[bindings]]
name = "VNC Password"
hotkey = "F7"
provider = "clipboard"
input_mode = "type"

# Paste mode (preserves formatting)
[[bindings]]
name = "Editor Paste"
hotkey = "F8"
provider = "clipboard"
input_mode = "paste"
```

## Static Text Input

In addition to retrieving content from clipboard or Bitwarden, you can define text directly in the configuration file:

### Plaintext Mode

```toml
[[bindings]]
name = "Email Address"
hotkey = "F7"
provider = "static"
content = "user@example.com"
```

### Encrypted Mode

For sensitive content (like API keys), you can use encrypted storage:

1. Set an encryption key in the configuration file:

```toml
[settings]
encryption_key = "your-secret-key"
```

2. Use `keyflow encrypt` command to encrypt content:

```bash
keyflow encrypt "your-api-key"
# Output: enc:v1:aGVsbG8gd29ybGQ...
```

3. Use encrypted content in bindings:

```toml
[[bindings]]
name = "API Key"
hotkey = "F8"
provider = "static"
content = "enc:v1:aGVsbG8gd29ybGQ..."
encrypted = true
```

**Security Note:** The encryption key is stored in the configuration file, alongside the encrypted content. This provides basic protection against casual viewing of the configuration file.

## Clipboard Clearing

Each binding can independently configure clipboard clearing time:

```toml
# Global default: clear after 5 seconds
[settings]
clipboard_clear_after_secs = 5

# This binding: clear after 3 seconds
[[bindings]]
name = "Quick Clear"
hotkey = "F7"
provider = "clipboard"
clipboard_clear_after_secs = 3

# This binding: don't clear
[[bindings]]
name = "Keep Clipboard"
hotkey = "F8"
provider = "clipboard"
clipboard_clear_after_secs = 0
```

**Priority:** binding-level > global setting

**Behavior:** When the delay expires, if the clipboard still contains the input text, KeyFlow restores the clipboard content that was there before input (or clears it if the previous content was not text). If the user copied new content during the wait period, it is left untouched.

**Paste mode:** KeyFlow keeps ownership of the clipboard (X11 selection owner) during the paste, so the paste always receives the intended content and does not fail or paste stale content on the first attempt. Normal applications receive Ctrl+V; when the focused window is a terminal (GNOME Terminal, Konsole, xterm, Alacritty, kitty, etc.), KeyFlow automatically uses the terminal paste shortcut (Ctrl+Shift+V or Shift+Insert), avoiding quoted-insert behavior (`^M`) in terminals.

## CLI Commands

The global `--config <PATH>` option works with any command (defaults to the platform config path):

```bash
keyflow --config /path/to/keyflow.toml run
keyflow run --config /path/to/keyflow.toml
keyflow --config /path/to/keyflow.toml bind list
```

```
keyflow
├── run              # Start daemon in foreground (listen for hotkeys)
├── stop             # Stop daemon (Windows: stop background agent)
├── status           # Show daemon (Linux)/agent (Windows) and Bitwarden status
├── bind
│   ├── add          # Add hotkey binding
│   ├── remove       # Remove binding
│   └── list         # List all bindings
├── config
│   ├── show         # Show current configuration
│   └── path         # Show config file path
├── unlock           # Unlock Bitwarden vault
├── encrypt          # Encrypt text (for static bindings)
└── autostart        # Windows only: install / uninstall / status (supports --config)
```

## Configuration File

Config path: Linux `~/.config/keyflow/keyflow.toml`, Windows `%APPDATA%\keyflow\keyflow.toml`; any path can be selected with the global `--config <PATH>` option.

Full configuration example: [`keyflow.toml.example`](keyflow.toml.example)

```toml
[settings]
clipboard_clear_after_secs = 5
# encryption_key = "your-secret-key"  # For encrypting static binding content

[[bindings]]
name = "VNC Password"
hotkey = "F7"
provider = "bitwarden"
item_id = "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
input_mode = "type"
cache_secs = 300

[[bindings]]
name = "Editor Paste"
hotkey = "F8"
provider = "clipboard"
input_mode = "paste"
clipboard_clear_after_secs = 0

[[bindings]]
name = "Email Address"
hotkey = "F9"
provider = "static"
content = "user@example.com"
```

## Development

```bash
# Build
make build

# Run tests
make test

# Code check
make check

# Clean
make clean

# Show all available commands
make help
```

## Architecture

```
src/
├── lib.rs          # Library entry
├── main.rs         # CLI entry
├── error.rs        # Unified error types
├── crypto.rs       # Encryption/decryption (AES-256-GCM + Argon2id)
├── clipboard_holder.rs # Clipboard holder (X11 selection lifetime; Windows clipboard history exclusion)
├── autostart.rs    # Per-user autostart (Windows HKCU Run)
├── linux_state.rs  # Linux single-instance/PID and config state (XDG_RUNTIME_DIR)
├── windows_ipc.rs  # Windows single instance and stop request (Windows only)
├── config/         # Configuration management (TOML parsing)
│   ├── mod.rs      # Config, Settings
│   └── binding.rs  # Binding, InputMode
├── provider/       # Password providers
│   ├── mod.rs      # PasswordProvider trait
│   ├── clipboard.rs# Clipboard provider
│   ├── bitwarden.rs# Bitwarden CLI provider
│   ├── static_provider.rs # Static text provider
│   └── cached.rs   # Password cache wrapper
├── input/          # Input simulation
│   ├── mod.rs      # InputEngine trait + platform selection
│   ├── x11.rs      # Linux X11 backend (x11rb XTEST, layout/Shift/CapsLock aware)
│   ├── win.rs      # Windows backend (SendInput Unicode/scancode/Ctrl+V, DPI aware)
├── hotkey/         # Global hotkey management
│   ├── mod.rs      # HotkeyManager trait
│   ├── keys.rs     # Platform-agnostic hotkey parser (Key/modifier flags)
│   ├── linux.rs    # X11 implementation
│   └── windows.rs  # Windows RegisterHotKey implementation
├── daemon.rs       # Background daemon
├── bin/
│   └── keyflow-agent.rs # Windows console-less background agent (--features windows-agent)
└── cli/            # CLI command definitions
```

## License

MIT
