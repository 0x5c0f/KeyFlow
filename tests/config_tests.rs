use keyflow::config::binding::{Binding, InputMode};

#[test]
fn test_binding_creation() {
    let binding = Binding {
        name: "test".to_string(),
        hotkey: "F7".to_string(),
        provider: "clipboard".to_string(),
        item_id: None,
        content: None,
        encrypted: false,
        cli_path: None,
        input_mode: InputMode::default(),
        clipboard_clear_after_secs: None,
        cache_secs: None,
    };
    assert_eq!(binding.name, "test");
    assert_eq!(binding.hotkey, "F7");
    assert_eq!(binding.provider, "clipboard");
    assert!(binding.item_id.is_none());
    assert!(binding.cli_path.is_none());
    assert_eq!(binding.input_mode, InputMode::Auto);
    assert!(binding.clipboard_clear_after_secs.is_none());
}

#[test]
fn test_binding_with_item_id() {
    let binding = Binding {
        name: "bw-entry".to_string(),
        hotkey: "F8".to_string(),
        provider: "bitwarden".to_string(),
        item_id: Some("abc-123".to_string()),
        content: None,
        encrypted: false,
        cli_path: Some("/usr/local/bin/bw".to_string()),
        input_mode: InputMode::Type,
        clipboard_clear_after_secs: Some(0),
        cache_secs: Some(300),
    };
    assert_eq!(binding.item_id.as_deref(), Some("abc-123"));
    assert_eq!(binding.cli_path.as_deref(), Some("/usr/local/bin/bw"));
    assert_eq!(binding.input_mode, InputMode::Type);
    assert_eq!(binding.clipboard_clear_after_secs, Some(0));
}

use keyflow::config::{Config, Settings};

#[test]
fn test_default_settings() {
    let settings = Settings::default();
    assert_eq!(settings.clipboard_clear_after_secs, 5);
}

#[test]
fn test_config_from_toml() {
    let toml_str = r#"
[settings]
clipboard_clear_after_secs = 10

[[bindings]]
name = "test"
hotkey = "F7"
provider = "clipboard"

[[bindings]]
name = "bw"
hotkey = "F8"
provider = "bitwarden"
cli_path = "/usr/local/bin/bw"
"#;
    let config: Config = toml::from_str(toml_str).unwrap();
    assert_eq!(config.settings.clipboard_clear_after_secs, 10);
    assert_eq!(config.bindings.len(), 2);
    assert_eq!(config.bindings[0].name, "test");
    assert!(config.bindings[0].cli_path.is_none());
    assert_eq!(
        config.bindings[1].cli_path.as_deref(),
        Some("/usr/local/bin/bw")
    );
}

#[test]
fn test_config_find_binding() {
    let toml_str = r#"
[[bindings]]
name = "first"
hotkey = "F7"
provider = "clipboard"

[[bindings]]
name = "second"
hotkey = "F8"
provider = "bitwarden"
item_id = "abc"
"#;
    let config: Config = toml::from_str(toml_str).unwrap();
    assert!(config.find_binding("F7").is_some());
    assert_eq!(config.find_binding("F7").unwrap().name, "first");
    assert!(config.find_binding("F8").unwrap().item_id.is_some());
    assert!(config.find_binding("F9").is_none());
}

#[test]
fn test_config_load_save_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.toml");

    let toml_str = r#"
[settings]
clipboard_clear_after_secs = 3

[[bindings]]
name = "roundtrip"
hotkey = "F7"
provider = "clipboard"
"#;
    let config: Config = toml::from_str(toml_str).unwrap();
    config.save(&path).unwrap();

    let loaded = Config::load(&path).unwrap();
    assert_eq!(loaded.settings.clipboard_clear_after_secs, 3);
    assert_eq!(loaded.bindings[0].name, "roundtrip");
}

#[test]
fn test_config_default_path() {
    let path = Config::default_path();
    assert!(path.ends_with("keyflow/keyflow.toml"));
}

#[test]
fn test_encrypted_defaults_to_false() {
    let toml_str = r#"
[settings]
clipboard_clear_after_secs = 5

[[bindings]]
name = "test"
hotkey = "F7"
provider = "static"
content = "hello"
"#;
    let config: Config = toml::from_str(toml_str).unwrap();
    assert!(
        !config.bindings[0].encrypted,
        "encrypted should default to false when not specified"
    );
    assert_eq!(config.bindings[0].content.as_deref(), Some("hello"));
}

#[test]
fn test_input_timing_and_strategy_settings() {
    let toml_str = r#"
[settings]
clipboard_clear_after_secs = 5
focus_delay_ms = 250
type_delay_ms = 5
type_strategy = "scancode"
"#;
    let config: Config = toml::from_str(toml_str).unwrap();
    assert_eq!(config.settings.focus_delay_ms, Some(250));
    assert_eq!(config.settings.type_delay_ms, Some(5));
    assert_eq!(
        config.settings.type_strategy,
        Some(keyflow::config::binding::TypeStrategy::Scancode)
    );
}
