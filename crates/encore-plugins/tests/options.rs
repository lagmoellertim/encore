use encore_plugins::manifest::Manifest;
use encore_plugins::options::{
    load_options_for_frontend, load_options_for_plugin, save_plugin_options,
};
use encore_store::Store;
use serde_json::json;
use std::collections::HashMap;

const OPTIONS_MANIFEST_TOML: &str = r#"
api = 1

[plugin]
id = "test-opts"
name = "Test Options Plugin"
version = "1.0.0"

[run.default]
command = "echo"

[[options]]
key = "username"
type = "text"
label = "Username"
required = true

[[options]]
key = "token"
type = "password"
label = "API Token"
required = false

[[options]]
key = "quality"
type = "select"
label = "Video Quality"
required = true
default = "1080p"
choices = [
  { value = "1080p", label = "1080p" },
  { value = "720p", label = "720p" }
]

[[options]]
key = "tags"
type = "multiselect"
label = "Song Tags"
required = false
default = ["pop"]
choices = [
  { value = "pop", label = "Pop" },
  { value = "rock", label = "Rock" }
]

[[options]]
key = "debug_mode"
type = "checkbox"
label = "Debug Mode"
default = false
"#;

#[test]
fn test_option_defaults_and_dropping_undeclared_keys() {
    let manifest = Manifest::parse(OPTIONS_MANIFEST_TOML).expect("parse manifest");

    // Simulate stored database data having an undeclared key and missing keys
    let mut stored = HashMap::new();
    stored.insert("obsolete_key".to_string(), json!("to_be_dropped"));
    stored.insert("username".to_string(), json!("alice"));

    // 1. Frontend load
    let frontend_opts = load_options_for_frontend(&manifest, &stored);
    assert!(
        !frontend_opts.contains_key("obsolete_key"),
        "undeclared key must be dropped"
    );
    assert_eq!(frontend_opts.get("username"), Some(&json!("alice")));
    assert_eq!(frontend_opts.get("token"), Some(&json!({ "set": false })));
    assert_eq!(frontend_opts.get("quality"), Some(&json!("1080p")));
    assert_eq!(frontend_opts.get("tags"), Some(&json!(["pop"])));
    assert_eq!(frontend_opts.get("debug_mode"), Some(&json!(false)));

    // 2. Plugin load
    let plugin_opts = load_options_for_plugin(&manifest, &stored);
    assert!(
        !plugin_opts.contains_key("obsolete_key"),
        "undeclared key must be dropped"
    );
    assert_eq!(plugin_opts.get("token"), Some(&json!("")));
}

#[test]
fn test_options_validation_messages() {
    let manifest = Manifest::parse(OPTIONS_MANIFEST_TOML).expect("parse manifest");
    let store = Store::open_in_memory().expect("open store");

    // 1. Required text missing or empty -> "Fill in Username"
    let mut bad_input = HashMap::new();
    bad_input.insert("username".to_string(), json!(""));
    let err = save_plugin_options(&store, &manifest, &bad_input).unwrap_err();
    assert_eq!(err.key.as_deref(), Some("username"));
    assert_eq!(err.message, "Fill in Username");

    // 2. Text value wrong type -> "Fill in Username"
    let mut bad_type = HashMap::new();
    bad_type.insert("username".to_string(), json!(12345));
    let err = save_plugin_options(&store, &manifest, &bad_type).unwrap_err();
    assert_eq!(err.message, "Fill in Username");

    // 3. Select value not in choices -> "Choose Video Quality"
    let mut bad_select = HashMap::new();
    bad_select.insert("username".to_string(), json!("alice"));
    bad_select.insert("quality".to_string(), json!("4k"));
    let err = save_plugin_options(&store, &manifest, &bad_select).unwrap_err();
    assert_eq!(err.key.as_deref(), Some("quality"));
    assert_eq!(err.message, "Choose Video Quality");

    // 4. Multiselect value with invalid choice -> "Choose Song Tags"
    let mut bad_multi = HashMap::new();
    bad_multi.insert("username".to_string(), json!("alice"));
    bad_multi.insert("quality".to_string(), json!("1080p"));
    bad_multi.insert("tags".to_string(), json!(["jazz"]));
    let err = save_plugin_options(&store, &manifest, &bad_multi).unwrap_err();
    assert_eq!(err.key.as_deref(), Some("tags"));
    assert_eq!(err.message, "Choose Song Tags");

    // 5. Checkbox value not boolean -> "Choose Debug Mode"
    let mut bad_check = HashMap::new();
    bad_check.insert("username".to_string(), json!("alice"));
    bad_check.insert("quality".to_string(), json!("1080p"));
    bad_check.insert("debug_mode".to_string(), json!("yes"));
    let err = save_plugin_options(&store, &manifest, &bad_check).unwrap_err();
    assert_eq!(err.key.as_deref(), Some("debug_mode"));
    assert_eq!(err.message, "Choose Debug Mode");
}

#[test]
fn test_password_frontend_masking_and_updating() {
    let manifest = Manifest::parse(OPTIONS_MANIFEST_TOML).expect("parse manifest");
    let store = Store::open_in_memory().expect("open store");

    // 1. Save with a password
    let mut input = HashMap::new();
    input.insert("username".to_string(), json!("bob"));
    input.insert("token".to_string(), json!("secret_key_123"));
    input.insert("quality".to_string(), json!("720p"));

    let frontend = save_plugin_options(&store, &manifest, &input).expect("save valid options");
    assert_eq!(frontend.get("token"), Some(&json!({ "set": true })));

    let stored = store.get_plugin_options("test-opts").expect("read store");
    let plugin_opts = load_options_for_plugin(&manifest, &stored);
    assert_eq!(plugin_opts.get("token"), Some(&json!("secret_key_123")));

    // 2. Saving without password key preserves existing password
    let mut patch_no_pwd = HashMap::new();
    patch_no_pwd.insert("username".to_string(), json!("bobby"));
    patch_no_pwd.insert("quality".to_string(), json!("1080p"));

    let frontend2 = save_plugin_options(&store, &manifest, &patch_no_pwd).expect("save patch");
    assert_eq!(frontend2.get("username"), Some(&json!("bobby")));
    assert_eq!(frontend2.get("token"), Some(&json!({ "set": true })));

    let stored2 = store.get_plugin_options("test-opts").expect("read store");
    let plugin_opts2 = load_options_for_plugin(&manifest, &stored2);
    assert_eq!(
        plugin_opts2.get("token"),
        Some(&json!("secret_key_123")),
        "password retained"
    );

    // 3. Saving with "" clears the password
    let mut clear_pwd = HashMap::new();
    clear_pwd.insert("username".to_string(), json!("bobby"));
    clear_pwd.insert("token".to_string(), json!(""));
    clear_pwd.insert("quality".to_string(), json!("1080p"));

    let frontend3 = save_plugin_options(&store, &manifest, &clear_pwd).expect("clear password");
    assert_eq!(frontend3.get("token"), Some(&json!({ "set": false })));

    let stored3 = store.get_plugin_options("test-opts").expect("read store");
    let plugin_opts3 = load_options_for_plugin(&manifest, &stored3);
    assert_eq!(
        plugin_opts3.get("token"),
        Some(&json!("")),
        "password cleared"
    );
}

/// Settings saves each change on its own: a save with one key keeps the others, and two required options can be
/// filled one after the other.
#[test]
fn test_options_save_one_key_at_a_time() {
    let manifest = Manifest::parse(OPTIONS_MANIFEST_TOML).expect("parse manifest");
    let store = Store::open_in_memory().expect("open store");

    let required: Vec<&str> = manifest
        .options
        .iter()
        .filter(|o| o.required)
        .map(|o| o.key.as_str())
        .collect();
    assert!(
        required.len() >= 2,
        "the test manifest has two required options"
    );

    // A change to an optional key saves although the required ones are still empty.
    let optional = manifest
        .options
        .iter()
        .find(|o| !o.required && o.r#type != encore_plugins::OptionType::Password)
        .expect("an optional option");
    let optional_value = match optional.r#type {
        encore_plugins::OptionType::Checkbox => json!(true),
        encore_plugins::OptionType::Select => json!(optional.choices.as_ref().unwrap()[0].value),
        encore_plugins::OptionType::Multiselect => {
            json!([optional.choices.as_ref().unwrap()[0].value])
        }
        _ => json!("x"),
    };
    let mut one = HashMap::new();
    one.insert(optional.key.clone(), optional_value.clone());
    save_plugin_options(&store, &manifest, &one).expect("an optional key saves on its own");

    // The first required text saves on its own; the optional value stays.
    let mut first = HashMap::new();
    first.insert("username".to_string(), json!("ana"));
    let after =
        save_plugin_options(&store, &manifest, &first).expect("username saves before the password");
    assert_eq!(after.get("username"), Some(&json!("ana")));
    assert_eq!(after.get(&optional.key), Some(&optional_value));

    // Clearing a required value is still refused.
    let mut clear = HashMap::new();
    clear.insert("username".to_string(), json!(""));
    assert_eq!(
        save_plugin_options(&store, &manifest, &clear)
            .unwrap_err()
            .message,
        "Fill in Username"
    );
}
