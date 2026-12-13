use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub const SUPPORTED_API_VERSION: u32 = 1;
pub const MAX_ICON_SIZE_BYTES: u64 = 1_048_576; // 1 MB

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ManifestError {
    #[error("Made for a different version of the app")]
    UnsupportedApi(u32),
    #[error("{0}")]
    ValidationError(String),
    #[error("Failed to parse plugin.toml: {0}")]
    TomlError(String),
    #[error("Failed to read manifest file: {0}")]
    IoError(String),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CommandResolutionError {
    #[error("Needs {0}")]
    NotFound(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ChoiceSpec {
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum OptionType {
    Checkbox,
    Text,
    Password,
    Select,
    Multiselect,
}

impl std::str::FromStr for OptionType {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "checkbox" => Ok(OptionType::Checkbox),
            "text" => Ok(OptionType::Text),
            "password" => Ok(OptionType::Password),
            "select" => Ok(OptionType::Select),
            "multiselect" => Ok(OptionType::Multiselect),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct OptionSpec {
    pub key: String,
    pub r#type: OptionType,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<ChoiceSpec>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunEntry {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginMeta {
    pub id: String,
    pub name: String,
    pub version: semver::Version,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct SourceSpec {
    #[serde(default)]
    pub sorts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub api: u32,
    pub plugin: PluginMeta,
    pub run: HashMap<String, RunEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<HashMap<String, RunEntry>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceSpec>,
    #[serde(default)]
    pub options: Vec<OptionSpec>,
}

// Intermediate raw deserialization structs to allow flexible parsing and detailed validation
#[derive(Debug, Deserialize)]
struct RawManifest {
    api: Option<i64>,
    plugin: Option<RawPluginMeta>,
    run: Option<HashMap<String, RawRunEntry>>,
    setup: Option<HashMap<String, RawRunEntry>>,
    source: Option<RawSourceSpec>,
    #[serde(default)]
    options: Option<Vec<RawOptionSpec>>,
}

#[derive(Debug, Deserialize)]
struct RawSourceSpec {
    #[serde(default)]
    sorts: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct RawPluginMeta {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    description: Option<String>,
    homepage: Option<String>,
    icon: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawRunEntry {
    command: Option<String>,
    #[serde(default)]
    args: Option<Vec<String>>,
    #[serde(default)]
    env: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
struct RawOptionSpec {
    key: Option<String>,
    r#type: Option<String>,
    label: Option<String>,
    help: Option<String>,
    required: Option<bool>,
    default: Option<Value>,
    choices: Option<Vec<RawChoiceSpec>>,
    placeholder: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawChoiceSpec {
    value: Option<String>,
    label: Option<String>,
}

impl Manifest {
    /// Parse a `plugin.toml` string and validate all fields.
    pub fn parse(toml_str: &str) -> Result<Self, ManifestError> {
        let raw: RawManifest =
            toml::from_str(toml_str).map_err(|e| ManifestError::TomlError(e.to_string()))?;

        // 1. API validation
        let api = match raw.api {
            Some(v) if v == SUPPORTED_API_VERSION as i64 => SUPPORTED_API_VERSION,
            Some(v) => return Err(ManifestError::UnsupportedApi(v as u32)),
            None => {
                return Err(ManifestError::ValidationError(
                    "api: missing api field".to_string(),
                ))
            }
        };

        // 2. Plugin metadata validation
        let raw_plugin = raw.plugin.ok_or_else(|| {
            ManifestError::ValidationError("plugin: missing [plugin] table".to_string())
        })?;

        let id = raw_plugin.id.ok_or_else(|| {
            ManifestError::ValidationError("plugin.id: missing id field".to_string())
        })?;
        validate_plugin_id(&id)?;

        let name = raw_plugin.name.ok_or_else(|| {
            ManifestError::ValidationError("plugin.name: missing name field".to_string())
        })?;
        validate_plugin_name(&name)?;

        let version_str = raw_plugin.version.ok_or_else(|| {
            ManifestError::ValidationError("plugin.version: missing version field".to_string())
        })?;
        let version = semver::Version::parse(&version_str).map_err(|e| {
            ManifestError::ValidationError(format!(
                "plugin.version: invalid semver '{version_str}': {e}"
            ))
        })?;

        // 3. Run table validation
        let raw_run = raw.run.ok_or_else(|| {
            ManifestError::ValidationError("run: at least one run entry is required".to_string())
        })?;
        if raw_run.is_empty() {
            return Err(ManifestError::ValidationError(
                "run: at least one run entry is required".to_string(),
            ));
        }

        let mut validated_run = HashMap::new();
        for (run_key, raw_entry) in raw_run {
            validate_run_key(&run_key)?;
            let command = raw_entry.command.ok_or_else(|| {
                ManifestError::ValidationError(format!(
                    "run.{run_key}.command: missing command field"
                ))
            })?;
            validate_command_path(&run_key, &command)?;

            validated_run.insert(
                run_key,
                RunEntry {
                    command,
                    args: raw_entry.args.unwrap_or_default(),
                    env: raw_entry.env.unwrap_or_default(),
                },
            );
        }

        // 3b. Setup table validation (optional)
        let validated_setup = if let Some(raw_setup) = raw.setup {
            let mut map = HashMap::new();
            for (setup_key, raw_entry) in raw_setup {
                validate_setup_key(&setup_key)?;
                let command = raw_entry.command.ok_or_else(|| {
                    ManifestError::ValidationError(format!(
                        "setup.{setup_key}.command: missing command field"
                    ))
                })?;
                validate_command_path(&setup_key, &command)?;

                map.insert(
                    setup_key,
                    RunEntry {
                        command,
                        args: raw_entry.args.unwrap_or_default(),
                        env: raw_entry.env.unwrap_or_default(),
                    },
                );
            }
            Some(map)
        } else {
            None
        };

        // 3c. Source table validation (optional)
        let validated_source = if let Some(raw_source) = raw.source {
            let sorts = raw_source.sorts.unwrap_or_default();
            for s in &sorts {
                if s.trim().is_empty() {
                    return Err(ManifestError::ValidationError(
                        "source.sorts: sort names cannot be empty".to_string(),
                    ));
                }
            }
            Some(SourceSpec { sorts })
        } else {
            None
        };

        // 4. Options validation
        let mut validated_options = Vec::new();
        let mut seen_keys = HashSet::new();

        if let Some(raw_options) = raw.options {
            for raw_opt in raw_options {
                let opt_key = raw_opt.key.ok_or_else(|| {
                    ManifestError::ValidationError("options: missing key field".to_string())
                })?;
                validate_option_key(&opt_key)?;

                if !seen_keys.insert(opt_key.clone()) {
                    return Err(ManifestError::ValidationError(format!(
                        "options.{opt_key}: duplicate option key"
                    )));
                }

                let type_str = raw_opt.r#type.ok_or_else(|| {
                    ManifestError::ValidationError(format!(
                        "options.{opt_key}.type: missing type field"
                    ))
                })?;
                let opt_type = match type_str.parse::<OptionType>() {
                    Ok(t) => t,
                    Err(_) => {
                        return Err(ManifestError::ValidationError(format!(
                            "options.{opt_key}.type: unknown option type '{type_str}'"
                        )))
                    }
                };

                let label = raw_opt.label.ok_or_else(|| {
                    ManifestError::ValidationError(format!(
                        "options.{opt_key}.label: missing label field"
                    ))
                })?;
                if label.is_empty() || label.chars().count() > 40 {
                    return Err(ManifestError::ValidationError(format!(
                        "options.{opt_key}.label: must be 1-40 characters"
                    )));
                }

                // Validate choices for select and multiselect
                let choices = match opt_type {
                    OptionType::Select | OptionType::Multiselect => {
                        let raw_choices = raw_opt.choices
                            .ok_or_else(|| ManifestError::ValidationError(format!("options.{opt_key}.choices: select and multiselect require at least one choice")))?;
                        if raw_choices.is_empty() {
                            return Err(ManifestError::ValidationError(format!("options.{opt_key}.choices: select and multiselect require at least one choice")));
                        }

                        let mut seen_choice_values = HashSet::new();
                        let mut valid_choices = Vec::new();

                        for c in raw_choices {
                            let val = c.value.ok_or_else(|| {
                                ManifestError::ValidationError(format!(
                                    "options.{opt_key}.choices: choice missing value field"
                                ))
                            })?;
                            let lbl = c.label.ok_or_else(|| {
                                ManifestError::ValidationError(format!(
                                    "options.{opt_key}.choices: choice missing label field"
                                ))
                            })?;
                            if !seen_choice_values.insert(val.clone()) {
                                return Err(ManifestError::ValidationError(format!(
                                    "options.{opt_key}.choices: duplicate choice value '{val}'"
                                )));
                            }
                            valid_choices.push(ChoiceSpec {
                                value: val,
                                label: lbl,
                            });
                        }
                        Some(valid_choices)
                    }
                    _ => None,
                };

                // Validate default value if provided
                if let Some(ref def_val) = raw_opt.default {
                    validate_option_default(&opt_key, opt_type, def_val, choices.as_deref())?;
                }

                validated_options.push(OptionSpec {
                    key: opt_key,
                    r#type: opt_type,
                    label,
                    help: raw_opt.help,
                    required: raw_opt.required.unwrap_or(false),
                    default: raw_opt.default,
                    choices,
                    placeholder: raw_opt.placeholder,
                });
            }
        }

        Ok(Manifest {
            api,
            plugin: PluginMeta {
                id,
                name,
                version,
                description: raw_plugin.description,
                homepage: raw_plugin.homepage,
                icon: raw_plugin.icon,
            },
            run: validated_run,
            setup: validated_setup,
            source: validated_source,
            options: validated_options,
        })
    }

    /// Load and parse `plugin.toml` from a plugin folder, validating its icon.
    /// If the icon is invalid or missing, it logs a warning and loads with `icon = None`.
    pub fn load_from_dir(dir: &Path) -> Result<Self, ManifestError> {
        let manifest_path = dir.join("plugin.toml");
        let content = fs::read_to_string(&manifest_path).map_err(|e| {
            ManifestError::IoError(format!("Could not read {}: {e}", manifest_path.display()))
        })?;
        let mut manifest = Self::parse(&content)?;
        manifest.validate_icon(dir);
        Ok(manifest)
    }

    /// Validates the icon file inside `plugin_dir`.
    /// If invalid (missing, not PNG/SVG, >1MB, non-square), logs a warning and sets `self.plugin.icon = None`.
    pub fn validate_icon(&mut self, plugin_dir: &Path) -> Option<PathBuf> {
        let icon_path_str = {
            let i = self.plugin.icon.as_ref()?;
            i.clone()
        };

        // Check if icon path leaves folder
        if icon_path_str.contains("..")
            || icon_path_str.starts_with('/')
            || icon_path_str.starts_with('\\')
        {
            tracing::warn!("Plugin icon '{}' leaves the plugin folder", icon_path_str);
            self.plugin.icon = None;
            return None;
        }

        let full_path = plugin_dir.join(&icon_path_str);
        if !full_path.is_file() {
            tracing::warn!(
                "Plugin icon '{}' does not exist at '{}'",
                icon_path_str,
                full_path.display()
            );
            self.plugin.icon = None;
            return None;
        }

        let metadata = match fs::metadata(&full_path) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!("Plugin icon '{}' cannot read metadata: {e}", icon_path_str);
                self.plugin.icon = None;
                return None;
            }
        };

        if metadata.len() > MAX_ICON_SIZE_BYTES {
            tracing::warn!(
                "Plugin icon '{}' exceeds 1 MB limit (size: {} bytes)",
                icon_path_str,
                metadata.len()
            );
            self.plugin.icon = None;
            return None;
        }

        let ext = full_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if ext == "png" {
            let bytes = match fs::read(&full_path) {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!("Plugin icon '{}' cannot read PNG bytes: {e}", icon_path_str);
                    self.plugin.icon = None;
                    return None;
                }
            };
            if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
                tracing::warn!("Plugin icon '{}' is not a valid PNG", icon_path_str);
                self.plugin.icon = None;
                return None;
            }
            let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
            let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
            if width != height || width < 256 {
                tracing::warn!(
                    "Plugin icon '{}' PNG must be square and at least 256x256, found {}x{}",
                    icon_path_str,
                    width,
                    height
                );
                self.plugin.icon = None;
                return None;
            }
        } else if ext == "svg" {
            let text = match fs::read_to_string(&full_path) {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!("Plugin icon '{}' cannot read SVG text: {e}", icon_path_str);
                    self.plugin.icon = None;
                    return None;
                }
            };
            if !svg_has_square_aspect(&text) {
                tracing::warn!(
                    "Plugin icon '{}' SVG does not have square dimensions or viewBox",
                    icon_path_str
                );
                self.plugin.icon = None;
                return None;
            }
        } else {
            tracing::warn!(
                "Plugin icon '{}' has unsupported extension '{}' (must be png or svg)",
                icon_path_str,
                ext
            );
            self.plugin.icon = None;
            return None;
        }

        Some(full_path)
    }

    /// Select the run entry matching the current OS and architecture:
    /// `<os>-<arch>`, then `<os>`, then `default`.
    pub fn run_for(&self, os: &str, arch: &str) -> Option<&RunEntry> {
        self.run_for_target(os, arch).map(|(_, entry)| entry)
    }

    /// Select the run entry and key matching the current OS and architecture.
    pub fn run_for_target(&self, os: &str, arch: &str) -> Option<(&str, &RunEntry)> {
        let os_arch = format!("{os}-{arch}");
        if let Some((k, entry)) = self.run.get_key_value(&os_arch) {
            return Some((k.as_str(), entry));
        }
        if let Some((k, entry)) = self.run.get_key_value(os) {
            return Some((k.as_str(), entry));
        }
        if let Some((k, entry)) = self.run.get_key_value("default") {
            return Some((k.as_str(), entry));
        }
        None
    }

    /// Select the setup entry matching the current OS and architecture:
    /// `<os>-<arch>`, then `<os>`, then `default`.
    pub fn setup_for(&self, os: &str, arch: &str) -> Option<&RunEntry> {
        self.setup_for_target(os, arch).map(|(_, entry)| entry)
    }

    /// Select the setup entry and key matching the current OS and architecture.
    pub fn setup_for_target(&self, os: &str, arch: &str) -> Option<(&str, &RunEntry)> {
        let setup = self.setup.as_ref()?;
        let os_arch = format!("{os}-{arch}");
        if let Some((k, entry)) = setup.get_key_value(&os_arch) {
            return Some((k.as_str(), entry));
        }
        if let Some((k, entry)) = setup.get_key_value(os) {
            return Some((k.as_str(), entry));
        }
        if let Some((k, entry)) = setup.get_key_value("default") {
            return Some((k.as_str(), entry));
        }
        None
    }
}

fn validate_plugin_id(id: &str) -> Result<(), ManifestError> {
    if id.len() < 2 || id.len() > 32 {
        return Err(ManifestError::ValidationError(
            "plugin.id: must be 2-32 characters, start with a lowercase letter, and contain only lowercase letters, digits, and hyphens".to_string()
        ));
    }
    let first = id.chars().next().unwrap();
    if !first.is_ascii_lowercase() {
        return Err(ManifestError::ValidationError(
            "plugin.id: must be 2-32 characters, start with a lowercase letter, and contain only lowercase letters, digits, and hyphens".to_string()
        ));
    }
    for ch in id.chars() {
        if !ch.is_ascii_lowercase() && !ch.is_ascii_digit() && ch != '-' {
            return Err(ManifestError::ValidationError(
                "plugin.id: must be 2-32 characters, start with a lowercase letter, and contain only lowercase letters, digits, and hyphens".to_string()
            ));
        }
    }
    Ok(())
}

fn validate_plugin_name(name: &str) -> Result<(), ManifestError> {
    let char_count = name.chars().count();
    if !(1..=40).contains(&char_count) {
        return Err(ManifestError::ValidationError(
            "plugin.name: must be 1-40 characters".to_string(),
        ));
    }
    Ok(())
}

fn validate_run_key(key: &str) -> Result<(), ManifestError> {
    if key == "default" {
        return Ok(());
    }
    let valid_oses = ["macos", "windows", "linux"];
    let valid_arches = ["x86_64", "aarch64"];

    if valid_oses.contains(&key) {
        return Ok(());
    }

    if let Some((os_part, arch_part)) = key.split_once('-') {
        if valid_oses.contains(&os_part) && valid_arches.contains(&arch_part) {
            return Ok(());
        }
    }

    Err(ManifestError::ValidationError(format!(
        "run.{key}: invalid run target key (must be <os>-<arch>, <os>, or default)"
    )))
}

fn validate_setup_key(key: &str) -> Result<(), ManifestError> {
    if key == "default" {
        return Ok(());
    }
    let valid_oses = ["macos", "windows", "linux"];
    let valid_arches = ["x86_64", "aarch64"];

    if valid_oses.contains(&key) {
        return Ok(());
    }

    if let Some((os_part, arch_part)) = key.split_once('-') {
        if valid_oses.contains(&os_part) && valid_arches.contains(&arch_part) {
            return Ok(());
        }
    }

    Err(ManifestError::ValidationError(format!(
        "setup.{key}: invalid setup target key (must be <os>-<arch>, <os>, or default)"
    )))
}

fn validate_command_path(run_key: &str, command: &str) -> Result<(), ManifestError> {
    if command.contains('/') || command.contains('\\') {
        // Path inside plugin folder
        if command.starts_with('/') || command.starts_with('\\') {
            return Err(ManifestError::ValidationError(format!(
                "run.{run_key}.command: command path must stay inside the plugin folder"
            )));
        }
        // Check Windows drive prefix
        if command.len() >= 2 && command.chars().nth(1) == Some(':') {
            return Err(ManifestError::ValidationError(format!(
                "run.{run_key}.command: command path must stay inside the plugin folder"
            )));
        }
        // Check for .. segments
        for seg in command.split(['/', '\\']) {
            if seg == ".." {
                return Err(ManifestError::ValidationError(format!(
                    "run.{run_key}.command: command path must stay inside the plugin folder"
                )));
            }
        }
    }
    Ok(())
}

fn validate_option_key(key: &str) -> Result<(), ManifestError> {
    if key.is_empty() {
        return Err(ManifestError::ValidationError(
            "options: key cannot be empty".to_string(),
        ));
    }
    let first = key.chars().next().unwrap();
    if !first.is_ascii_alphabetic() {
        return Err(ManifestError::ValidationError(
            format!("options.{key}.key: must start with a letter and contain only alphanumeric characters and underscores")
        ));
    }
    for ch in key.chars() {
        if !ch.is_ascii_alphanumeric() && ch != '_' {
            return Err(ManifestError::ValidationError(
                format!("options.{key}.key: must start with a letter and contain only alphanumeric characters and underscores")
            ));
        }
    }
    Ok(())
}

fn validate_option_default(
    key: &str,
    opt_type: OptionType,
    val: &Value,
    choices: Option<&[ChoiceSpec]>,
) -> Result<(), ManifestError> {
    match opt_type {
        OptionType::Checkbox => {
            if !val.is_boolean() {
                return Err(ManifestError::ValidationError(format!(
                    "options.{key}.default: expected boolean"
                )));
            }
        }
        OptionType::Text | OptionType::Password => {
            if !val.is_string() {
                return Err(ManifestError::ValidationError(format!(
                    "options.{key}.default: expected string"
                )));
            }
        }
        OptionType::Select => {
            let s = val.as_str().ok_or_else(|| {
                ManifestError::ValidationError(format!("options.{key}.default: expected string"))
            })?;
            let valid = choices.is_some_and(|cs| cs.iter().any(|c| c.value == s));
            if !valid {
                return Err(ManifestError::ValidationError(format!(
                    "options.{key}.default: default value '{s}' is not in choices"
                )));
            }
        }
        OptionType::Multiselect => {
            let arr = val.as_array().ok_or_else(|| {
                ManifestError::ValidationError(format!(
                    "options.{key}.default: expected array of strings"
                ))
            })?;
            for item in arr {
                let s = item.as_str().ok_or_else(|| {
                    ManifestError::ValidationError(format!(
                        "options.{key}.default: expected array of strings"
                    ))
                })?;
                let valid = choices.is_some_and(|cs| cs.iter().any(|c| c.value == s));
                if !valid {
                    return Err(ManifestError::ValidationError(format!(
                        "options.{key}.default: default value '{s}' is not in choices"
                    )));
                }
            }
        }
    }
    Ok(())
}

fn svg_has_square_aspect(svg: &str) -> bool {
    // Check viewBox
    if let Some(pos) = svg.find("viewBox") {
        let after = &svg[pos..];
        if let Some(start_quote) = after.find(['"', '\'']) {
            let quote_char = after.as_bytes()[start_quote] as char;
            let val_str = &after[start_quote + 1..];
            if let Some(end_quote) = val_str.find(quote_char) {
                let box_str = &val_str[..end_quote];
                let parts: Vec<f64> = box_str
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                if parts.len() == 4 {
                    let w = parts[2];
                    let h = parts[3];
                    return (w - h).abs() < 0.001 && w > 0.0;
                }
            }
        }
    }

    // Fallback: check width and height attributes
    let width = extract_svg_attr(svg, "width");
    let height = extract_svg_attr(svg, "height");
    if let (Some(w), Some(h)) = (width, height) {
        return (w - h).abs() < 0.001 && w > 0.0;
    }

    false
}

fn extract_svg_attr(svg: &str, attr: &str) -> Option<f64> {
    let pattern = format!("{attr}=");
    let pos = svg.find(&pattern)?;
    let after = &svg[pos + pattern.len()..];
    let quote = after.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let val_str = &after[1..];
    let end = val_str.find(quote)?;
    let num_str = &val_str[..end]
        .trim_end_matches("px")
        .trim_end_matches("pt")
        .trim();
    num_str.parse().ok()
}

/// Tools that release builds ship next to the app executable, as Tauri sidecars
/// (Platforms doc §3.2), with the environment variable that overrides each.
/// A plugin command naming one of them runs the app's copy before one on `PATH`.
pub const BUNDLED_TOOLS: &[(&str, &str)] = &[("uv", "ENCORE_UV")];

/// Where the bundled copy of `command` is, or `None` when `command` isn't a
/// bundled tool or no place has it:
/// 1. the tool's override variable (`ENCORE_UV`), when it names a file;
/// 2. `<command>` (`<command>.exe` on Windows) in each of `dirs`, in order
///    ([`bundled_tool_dirs`] for the running app).
///
/// Takes the variable's value and the folders as arguments so tests don't depend on
/// the process; [`bundled_tool_path`] reads them from the running app.
pub fn bundled_tool_candidate(
    command: &str,
    is_windows: bool,
    override_value: Option<&std::ffi::OsStr>,
    dirs: &[PathBuf],
) -> Option<PathBuf> {
    if !BUNDLED_TOOLS.iter().any(|(name, _)| *name == command) {
        return None;
    }
    if let Some(value) = override_value.filter(|v| !v.is_empty()) {
        let p = PathBuf::from(value);
        if p.is_file() {
            return Some(p);
        }
    }
    let file_name = if is_windows {
        format!("{command}.exe")
    } else {
        command.to_string()
    };
    dirs.iter()
        .map(|dir| dir.join(&file_name))
        .find(|p| p.is_file())
}

/// The folders a bundled tool can be in, for an app executable in `exe_dir`:
/// - `exe_dir` itself: the macOS `.app`, the Windows installers and portable zip, the
///   AppImage, the Linux tarball and the Flatpak (Tauri sidecars and copies next to `encore`).
/// - On Linux also `<exe_dir>/../lib/encore`: the `.deb` installs `encore` in `/usr/bin` and
///   its uv in `/usr/lib/encore`, out of the way of a distro's own `/usr/bin/uv`.
pub fn bundled_tool_dirs(exe_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![exe_dir.to_path_buf()];
    dirs.extend(platform_tool_dirs(exe_dir));
    dirs
}

#[cfg(target_os = "linux")]
fn platform_tool_dirs(exe_dir: &Path) -> Vec<PathBuf> {
    exe_dir
        .parent()
        .map(|prefix| vec![prefix.join("lib").join("encore")])
        .unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn platform_tool_dirs(_exe_dir: &Path) -> Vec<PathBuf> {
    Vec::new()
}

/// [`bundled_tool_candidate`] for the running app: its override variable and
/// [`bundled_tool_dirs`] of `std::env::current_exe()`.
pub fn bundled_tool_path(command: &str, is_windows: bool) -> Option<PathBuf> {
    let var = BUNDLED_TOOLS
        .iter()
        .find(|(name, _)| *name == command)
        .map(|(_, var)| *var)?;
    let override_value = std::env::var_os(var);
    let dirs = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(bundled_tool_dirs))
        .unwrap_or_default();
    bundled_tool_candidate(command, is_windows, override_value.as_deref(), &dirs)
}

/// The environment a plugin process gets so that it finds the bundled tools too, not
/// only its own `command`: each tool's override variable (`ENCORE_UV`) set to its file,
/// and the tools' folders put before `path` (the app's `PATH`). An app opened from
/// Finder or the Start menu has no `uv` on `PATH`, so without this a plugin that runs
/// `uv` itself fails there.
///
/// `tools` pairs each override variable with the tool's file; [`bundled_tools_env`]
/// passes the running app's. Empty when no tool was found.
pub fn bundled_tool_env(
    tools: &[(&str, PathBuf)],
    path: Option<&std::ffi::OsStr>,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    if tools.is_empty() {
        return Vec::new();
    }
    let mut env: Vec<(std::ffi::OsString, std::ffi::OsString)> = tools
        .iter()
        .map(|(var, file)| (var.into(), file.into()))
        .collect();

    let mut dirs: Vec<PathBuf> = Vec::new();
    for (_, file) in tools {
        if let Some(dir) = file.parent() {
            if !dirs.iter().any(|d| d == dir) {
                dirs.push(dir.to_path_buf());
            }
        }
    }
    let existing: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    let joined = std::env::join_paths(
        dirs.iter()
            .chain(existing.iter().filter(|p| !dirs.contains(p))),
    );
    if let Ok(joined) = joined {
        env.push(("PATH".into(), joined));
    }
    env
}

/// [`bundled_tool_env`] for the running app: every bundled tool [`bundled_tool_path`]
/// finds, and the app's `PATH`.
pub fn bundled_tools_env() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let tools: Vec<(&str, PathBuf)> = BUNDLED_TOOLS
        .iter()
        .filter_map(|(name, var)| bundled_tool_path(name, cfg!(windows)).map(|p| (*var, p)))
        .collect();
    bundled_tool_env(&tools, std::env::var_os("PATH").as_deref())
}

/// Resolves a command string:
/// - If `command` contains `/`, it is treated as a relative path inside `plugin_dir`.
///   On Windows, `.exe` is appended if missing.
/// - If `command` has no `/` and is a bundled tool (`uv`), the app's copy comes first
///   ([`bundled_tool_path`]).
/// - Otherwise a bare `command` is looked up on `PATH` with `which`.
/// - If not found, returns `Err(CommandResolutionError::NotFound(command))`.
pub fn resolve_command(
    command: &str,
    plugin_dir: &Path,
    is_windows: bool,
) -> Result<PathBuf, CommandResolutionError> {
    if command.contains('/') || (is_windows && command.contains('\\')) {
        let mut path_str = command.to_string();
        if is_windows && !path_str.to_lowercase().ends_with(".exe") {
            path_str.push_str(".exe");
        }
        let full_path = plugin_dir.join(path_str);
        if full_path.is_file() || full_path.exists() {
            Ok(full_path)
        } else {
            Err(CommandResolutionError::NotFound(command.to_string()))
        }
    } else {
        if let Some(bundled) = bundled_tool_path(command, is_windows) {
            return Ok(bundled);
        }
        #[cfg(debug_assertions)]
        {
            if let Ok(path) = std::env::var(format!("CARGO_BIN_EXE_{command}")) {
                let p = PathBuf::from(path);
                if p.is_file() {
                    return Ok(p);
                }
            }
            if let Ok(mut exe_dir) = std::env::current_exe() {
                exe_dir.pop();
                let candidate = if is_windows {
                    exe_dir.join(format!("{command}.exe"))
                } else {
                    exe_dir.join(command)
                };
                if candidate.is_file() {
                    return Ok(candidate);
                }
                if exe_dir.file_name().and_then(|f| f.to_str()) == Some("deps") {
                    exe_dir.pop();
                    let candidate = if is_windows {
                        exe_dir.join(format!("{command}.exe"))
                    } else {
                        exe_dir.join(command)
                    };
                    if candidate.is_file() {
                        return Ok(candidate);
                    }
                }
            }
            let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            for _ in 0..5 {
                let candidate = if is_windows {
                    dir.join("target/debug").join(format!("{command}.exe"))
                } else {
                    dir.join("target/debug").join(command)
                };
                if candidate.is_file() {
                    return Ok(candidate);
                }
                if !dir.pop() {
                    break;
                }
            }
        }
        which::which(command).map_err(|_| CommandResolutionError::NotFound(command.to_string()))
    }
}
