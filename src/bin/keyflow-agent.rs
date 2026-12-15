//! Background agent for autostart (Windows subsystem: no console window).
//!
//! This executable is an internal helper managed by `keyflow.exe`. It only
//! runs when invoked with `--managed` (the autostart entry and `keyflow.exe`
//! pass that flag). Double-clicking it directly shows a short message and
//! exits instead of silently starting a background process.

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use anyhow::Result;
use keyflow::config::Config;
use std::fs::OpenOptions;
use std::path::PathBuf;

fn parse_config_arg(args: &[String]) -> Option<PathBuf> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--config" {
            return iter.next().map(PathBuf::from);
        }
        if let Some(value) = arg.strip_prefix("--config=") {
            return Some(PathBuf::from(value));
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn show_managed_only_message() {
    use std::ptr;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};

    let text = concat!(
        "KeyFlow Agent 是 keyflow.exe 管理的后台进程，不能直接双击启动。\n\n",
        "请使用：\n",
        "  keyflow.exe autostart install  （注册开机自启并立即启动）\n",
        "  keyflow.exe run                （前台运行，查看日志）\n",
        "  keyflow.exe stop               （停止后台 Agent）\n\n",
        "详见 INSTALL-WINDOWS.md。"
    );
    let text_wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let caption_wide: Vec<u16> = "KeyFlow Agent"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: both strings are live NUL-terminated UTF-16 vectors; MessageBoxW only reads them and requires no parent window.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text_wide.as_ptr(),
            caption_wide.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn init_logging() {
    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"));
    builder.filter_module("enigo", log::LevelFilter::Warn);
    if let Some(dir) = dirs::data_local_dir().map(|d| d.join("keyflow")) {
        if std::fs::create_dir_all(&dir).is_ok() {
            let path: PathBuf = dir.join("keyflow.log");
            if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
                builder.target(env_logger::Target::Pipe(Box::new(file)));
            }
        }
    }
    builder.init();
}

fn run() -> Result<()> {
    let config_path = Config::default_path();
    let config = Config::load(&config_path)?;
    keyflow::daemon::run(config)?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let managed = args.iter().any(|arg| arg == "--managed");
    if !managed {
        #[cfg(target_os = "windows")]
        show_managed_only_message();
        #[cfg(not(target_os = "windows"))]
        eprintln!(
            "keyflow-agent is an internal background process managed by keyflow.exe; \
             use `keyflow autostart install` or `keyflow run` instead."
        );
        return;
    }

    if let Some(path) = parse_config_arg(&args) {
        let absolute = std::path::absolute(&path).unwrap_or(path);
        keyflow::config::set_path_override(absolute);
    }

    init_logging();
    if let Err(e) = run() {
        log::error!("KeyFlow agent failed: {e}");
        std::process::exit(1);
    }
}
