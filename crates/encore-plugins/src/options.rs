use crate::manifest::{Manifest, OptionSpec, OptionType};
use encore_store::{Store, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error, specta::Type)]
#[error("{message}")]
pub struct OptionsError {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub message: String,
}

impl OptionsError {
    pub fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: Some(key.into()),
            message: message.into(),
        }
    }

    pub fn general(message: impl Into<String>) -> Self {
        Self {
            key: None,
            message: message.into(),
        }
    }
}

impl From<StoreError> for OptionsError {
    fn from(e: StoreError) -> Self {
        Self::general(e.to_string())
    }
}

/// Compute default value for an option.
pub fn default_value_for_spec(spec: &OptionSpec) -> Value {
    if let Some(ref def) = spec.default {
        return def.clone();
    }
    match spec.r#type {
        OptionType::Checkbox => json!(false),
        OptionType::Text => json!(""),
        OptionType::Password => json!(""),
        OptionType::Select => {
            if let Some(ref choices) = spec.choices {
                if let Some(first) = choices.first() {
                    return json!(first.value);
                }
            }
            json!("")
        }
        OptionType::Multiselect => json!([]),
    }
}

/// Load options formatted for the frontend:
/// - Password values are masked to `{ "set": bool }`
/// - Missing declared keys get their default
/// - Undeclared keys in `stored` are dropped
pub fn load_options_for_frontend(
    manifest: &Manifest,
    stored: &HashMap<String, Value>,
) -> HashMap<String, Value> {
    let mut result = HashMap::new();

    for spec in &manifest.options {
        let key = &spec.key;
        if spec.r#type == OptionType::Password {
            let is_set = match stored.get(key) {
                Some(Value::String(s)) => !s.is_empty(),
                _ => false,
            };
            result.insert(key.clone(), json!({ "set": is_set }));
        } else if let Some(val) = stored.get(key) {
            result.insert(key.clone(), val.clone());
        } else {
            result.insert(key.clone(), default_value_for_spec(spec));
        }
    }

    result
}

/// Load options formatted for the plugin process:
/// - Includes full unmasked password strings
/// - Missing declared keys get their default
/// - Undeclared keys in `stored` are dropped
pub fn load_options_for_plugin(
    manifest: &Manifest,
    stored: &HashMap<String, Value>,
) -> HashMap<String, Value> {
    let mut result = HashMap::new();

    for spec in &manifest.options {
        let key = &spec.key;
        if let Some(val) = stored.get(key) {
            result.insert(key.clone(), val.clone());
        } else {
            result.insert(key.clone(), default_value_for_spec(spec));
        }
    }

    result
}

/// Validate and prepare options to be persisted in SQLite:
/// - A save may carry only some keys (Settings saves each change on its own): a missing key keeps its
///   stored value, or its default when none is stored. `required` only refuses an empty value that is given,
///   so two required options can be filled in one after the other.
/// - Validates types, required fields, choices against manifest
/// - Emits error messages "Fill in <label>" and "Choose <label>"
/// - For password:
///   - missing key or `{ "set": ... }`: keeps existing stored password
///   - `""`: clears password (refuses if required)
///   - string: updates password
pub fn prepare_options_for_save(
    manifest: &Manifest,
    input_values: &HashMap<String, Value>,
    existing_stored: &HashMap<String, Value>,
) -> Result<HashMap<String, Value>, OptionsError> {
    let mut to_save = HashMap::new();

    for spec in &manifest.options {
        let key = &spec.key;
        let label = &spec.label;

        if spec.r#type != OptionType::Password && !input_values.contains_key(key) {
            let kept = existing_stored
                .get(key)
                .cloned()
                .unwrap_or_else(|| default_value_for_spec(spec));
            to_save.insert(key.clone(), kept);
            continue;
        }

        match spec.r#type {
            OptionType::Password => {
                let input_val = input_values.get(key);
                let is_unspecified = match input_val {
                    None | Some(Value::Null) => true,
                    Some(Value::Object(obj)) => obj.contains_key("set"),
                    _ => false,
                };

                let final_pwd = if is_unspecified {
                    // Retain existing password from store if present
                    match existing_stored.get(key) {
                        Some(Value::String(existing_pwd)) => existing_pwd.clone(),
                        _ => String::new(),
                    }
                } else if let Some(Value::String(s)) = input_val {
                    s.clone()
                } else {
                    return Err(OptionsError::new(key, format!("Fill in {}", label)));
                };

                if spec.required && !is_unspecified && final_pwd.is_empty() {
                    return Err(OptionsError::new(key, format!("Fill in {}", label)));
                }

                to_save.insert(key.clone(), json!(final_pwd));
            }
            OptionType::Text => {
                let val = match input_values.get(key) {
                    Some(v) => v,
                    None => {
                        let def = default_value_for_spec(spec);
                        if spec.required && def.as_str().map_or(true, |s| s.is_empty()) {
                            return Err(OptionsError::new(key, format!("Fill in {}", label)));
                        }
                        to_save.insert(key.clone(), def);
                        continue;
                    }
                };

                let s = val
                    .as_str()
                    .ok_or_else(|| OptionsError::new(key, format!("Fill in {}", label)))?;

                if spec.required && s.is_empty() {
                    return Err(OptionsError::new(key, format!("Fill in {}", label)));
                }

                to_save.insert(key.clone(), json!(s));
            }
            OptionType::Checkbox => {
                let val = match input_values.get(key) {
                    Some(v) => v,
                    None => {
                        to_save.insert(key.clone(), default_value_for_spec(spec));
                        continue;
                    }
                };

                let b = val
                    .as_bool()
                    .ok_or_else(|| OptionsError::new(key, format!("Choose {}", label)))?;

                to_save.insert(key.clone(), json!(b));
            }
            OptionType::Select => {
                let choices = spec.choices.as_deref().unwrap_or(&[]);
                let val = match input_values.get(key) {
                    Some(v) => v,
                    None => {
                        let def = default_value_for_spec(spec);
                        to_save.insert(key.clone(), def);
                        continue;
                    }
                };

                let s = val
                    .as_str()
                    .ok_or_else(|| OptionsError::new(key, format!("Choose {}", label)))?;

                if spec.required && s.is_empty() {
                    return Err(OptionsError::new(key, format!("Choose {}", label)));
                }

                if !choices.iter().any(|c| c.value == s) {
                    return Err(OptionsError::new(key, format!("Choose {}", label)));
                }

                to_save.insert(key.clone(), json!(s));
            }
            OptionType::Multiselect => {
                let choices = spec.choices.as_deref().unwrap_or(&[]);
                let val = match input_values.get(key) {
                    Some(v) => v,
                    None => {
                        let def = default_value_for_spec(spec);
                        to_save.insert(key.clone(), def);
                        continue;
                    }
                };

                let arr = val
                    .as_array()
                    .ok_or_else(|| OptionsError::new(key, format!("Choose {}", label)))?;

                if spec.required && arr.is_empty() {
                    return Err(OptionsError::new(key, format!("Choose {}", label)));
                }

                let mut validated_items = Vec::new();
                for item in arr {
                    let s = item
                        .as_str()
                        .ok_or_else(|| OptionsError::new(key, format!("Choose {}", label)))?;
                    if !choices.iter().any(|c| c.value == s) {
                        return Err(OptionsError::new(key, format!("Choose {}", label)));
                    }
                    validated_items.push(json!(s));
                }

                to_save.insert(key.clone(), json!(validated_items));
            }
        }
    }

    Ok(to_save)
}

/// High-level option saving: reads existing options from Store, validates against Manifest,
/// stores in Store, and returns frontend-formatted options.
pub fn save_plugin_options(
    store: &Store,
    manifest: &Manifest,
    input_values: &HashMap<String, Value>,
) -> Result<HashMap<String, Value>, OptionsError> {
    let existing = store.get_plugin_options(&manifest.plugin.id)?;
    let to_save = prepare_options_for_save(manifest, input_values, &existing)?;
    store.set_plugin_options(&manifest.plugin.id, &to_save)?;
    Ok(load_options_for_frontend(manifest, &to_save))
}
