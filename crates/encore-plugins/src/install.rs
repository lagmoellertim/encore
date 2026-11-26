use crate::manifest::{Manifest, ManifestError, MAX_ICON_SIZE_BYTES};
use crate::registry::{PluginInfo, PluginStatus};
use encore_store::{PluginStateRecord, Store, StoreError};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("This zip isn't a plugin")]
    NotAPlugin,
    #[error("Manifest error: {0}")]
    Manifest(#[from] ManifestError),
    #[error("Insecure path in zip: {0}")]
    InsecurePath(String),
    #[error("Zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Store error: {0}")]
    Store(#[from] StoreError),
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipInfo {
    pub manifest: Manifest,
    pub icon_path: Option<PathBuf>,
}

pub fn compute_sha256(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

pub fn compute_file_sha256(path: &Path) -> Result<String, std::io::Error> {
    let bytes = fs::read(path)?;
    Ok(compute_sha256(&bytes))
}

/// Inspect a plugin zip file without unpacking it.
/// Finds `plugin.toml` at top level or inside one top-level directory.
/// Validates manifest and extracts icon (if present and valid) into `<cache_root>/plugins/.zips/`.
pub fn inspect_zip(zip_path: &Path, cache_root: &Path) -> Result<ZipInfo, InstallError> {
    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    let (root_prefix, toml_index) = find_plugin_toml(&mut archive)?;

    // Read and parse plugin.toml
    let mut toml_entry = archive.by_index(toml_index)?;
    let mut toml_str = String::new();
    toml_entry.read_to_string(&mut toml_str)?;
    drop(toml_entry);

    let manifest = Manifest::parse(&toml_str)?;

    // Handle icon extraction if specified
    let mut icon_path = None;
    if let Some(ref icon_rel) = manifest.plugin.icon {
        let zip_icon_entry = format!("{}{}", root_prefix, icon_rel);
        if let Ok(mut entry) = archive.by_name(&zip_icon_entry) {
            if entry.size() <= MAX_ICON_SIZE_BYTES {
                let mut bytes = Vec::with_capacity(entry.size() as usize);
                if entry.read_to_end(&mut bytes).is_ok() {
                    let ext = Path::new(icon_rel)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();

                    let is_valid = if ext == "png" {
                        validate_png_bytes(&bytes)
                    } else if ext == "svg" {
                        validate_svg_bytes(&bytes)
                    } else {
                        false
                    };

                    if is_valid {
                        let zips_dir = cache_root.join("plugins").join(".zips");
                        let _ = fs::create_dir_all(&zips_dir);
                        let file_name = format!(
                            "{}-{}.{}",
                            manifest.plugin.id,
                            compute_sha256(&bytes)[..8].to_string(),
                            ext
                        );
                        let dest = zips_dir.join(file_name);
                        if fs::write(&dest, &bytes).is_ok() {
                            icon_path = Some(dest);
                        }
                    } else {
                        tracing::warn!("Plugin zip icon '{}' failed validation", icon_rel);
                    }
                }
            } else {
                tracing::warn!("Plugin zip icon '{}' exceeds 1 MB", icon_rel);
            }
        }
    }

    Ok(ZipInfo {
        manifest,
        icon_path,
    })
}

/// Install or update a plugin from a zip file:
/// - Unpacks into `<plugins_root>/.installing/<id>/`
/// - Refuses absolute paths and `..` before writing anything
/// - Sets executable bit on run commands on Unix
/// - Atomically replaces `<plugins_root>/<id>/`
/// - Preserves data folder and options across updates
/// - Sets enabled = false in store
pub fn install_zip(
    zip_path: &Path,
    plugins_root: &Path,
    cache_root: &Path,
    store: &Store,
) -> Result<PluginInfo, InstallError> {
    let ZipInfo { manifest, .. } = inspect_zip(zip_path, cache_root)?;
    let id = &manifest.plugin.id;

    let file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let (root_prefix, _) = find_plugin_toml(&mut archive)?;

    // 1. Pass 1: Security check on all zip paths before writing anything
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let raw_name = entry.name().to_string();

        if is_metadata_entry(&raw_name) {
            continue;
        }

        if !root_prefix.is_empty() {
            if raw_name == root_prefix || raw_name == root_prefix.trim_end_matches('/') {
                continue;
            }
            if !raw_name.starts_with(&root_prefix) {
                return Err(InstallError::InsecurePath(format!(
                    "File outside root directory: {raw_name}"
                )));
            }
        }

        let rel_path = &raw_name[root_prefix.len()..];
        if rel_path.is_empty() {
            continue;
        }

        // Check for absolute or traversal
        if rel_path.starts_with('/') || rel_path.starts_with('\\') {
            return Err(InstallError::InsecurePath(format!(
                "Absolute path: {rel_path}"
            )));
        }
        if rel_path.len() >= 2 && rel_path.as_bytes()[1] == b':' {
            return Err(InstallError::InsecurePath(format!(
                "Drive letter: {rel_path}"
            )));
        }
        for seg in rel_path.split(['/', '\\']) {
            if seg == ".." {
                return Err(InstallError::InsecurePath(format!(
                    "Traversal segment: {rel_path}"
                )));
            }
        }
        if Path::new(rel_path).is_absolute() {
            return Err(InstallError::InsecurePath(format!(
                "Absolute path: {rel_path}"
            )));
        }
    }

    // 2. Pass 2: Unpack into .installing/<id>/
    let installing_root = plugins_root.join(".installing");
    let temp_dir = installing_root.join(id);
    if temp_dir.exists() {
        let _ = fs::remove_dir_all(&temp_dir);
    }
    fs::create_dir_all(&temp_dir)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let raw_name = entry.name().to_string();

        if is_metadata_entry(&raw_name) {
            continue;
        }
        if !root_prefix.is_empty()
            && (raw_name == root_prefix || raw_name == root_prefix.trim_end_matches('/'))
        {
            continue;
        }

        let rel_path = &raw_name[root_prefix.len()..];
        if rel_path.is_empty() {
            continue;
        }

        let dest_path = temp_dir.join(rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&dest_path)?;
        } else {
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut outfile = fs::File::create(&dest_path)?;
            std::io::copy(&mut entry, &mut outfile)?;
        }
    }

    // 3. Set executable bit on run and setup commands on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for run_entry in manifest.run.values() {
            if run_entry.command.contains('/') {
                let cmd_path = temp_dir.join(&run_entry.command);
                if cmd_path.is_file() {
                    let mut perms = fs::metadata(&cmd_path)?.permissions();
                    perms.set_mode(0o755);
                    let _ = fs::set_permissions(&cmd_path, perms);
                }
            }
        }
        if let Some(setup_map) = &manifest.setup {
            for setup_entry in setup_map.values() {
                if setup_entry.command.contains('/') {
                    let cmd_path = temp_dir.join(&setup_entry.command);
                    if cmd_path.is_file() {
                        let mut perms = fs::metadata(&cmd_path)?.permissions();
                        perms.set_mode(0o755);
                        let _ = fs::set_permissions(&cmd_path, perms);
                    }
                }
            }
        }
    }

    // 4. Atomic directory replacement
    let target_dir = plugins_root.join(id);
    if target_dir.exists() {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let backup_dir = installing_root.join(format!("{}_old_{}", id, ts));
        fs::rename(&target_dir, &backup_dir)?;
        if let Err(e) = fs::rename(&temp_dir, &target_dir) {
            let _ = fs::rename(&backup_dir, &target_dir);
            return Err(InstallError::Io(e));
        }
        let _ = fs::remove_dir_all(&backup_dir);
    } else {
        fs::rename(&temp_dir, &target_dir)?;
    }

    // 5. Newly installed or updated plugin is off
    store.set_plugin_state(&PluginStateRecord {
        id: id.clone(),
        enabled: false,
        manifest_sha256: String::new(),
        command_sha256: String::new(),
    })?;

    Ok(PluginInfo {
        id: manifest.plugin.id.clone(),
        name: manifest.plugin.name.clone(),
        version: manifest.plugin.version.to_string(),
        description: manifest.plugin.description.clone(),
        homepage: manifest.plugin.homepage.clone(),
        icon: manifest.plugin.icon.clone(),
        state: PluginStatus::Off,
        message: None,
        can_turn_on: true,
        readiness: None,
        target: None,
        source: manifest.source.clone(),
        options: manifest.options.clone(),
    })
}

/// Remove a plugin: stops process, deletes plugin folder, data folder, cache folder,
/// and deletes its plugin_state and plugin_options records.
pub fn remove_plugin(
    id: &str,
    plugins_root: &Path,
    data_root: &Path,
    cache_root: &Path,
    store: &Store,
) -> Result<(), InstallError> {
    let plugin_dir = plugins_root.join(id);
    if plugin_dir.exists() {
        let _ = fs::remove_dir_all(&plugin_dir);
    }

    let data_dir = data_root.join("plugin-data").join(id);
    if data_dir.exists() {
        let _ = fs::remove_dir_all(&data_dir);
    }

    let cache_dir = cache_root.join("plugins").join(id);
    if cache_dir.exists() {
        let _ = fs::remove_dir_all(&cache_dir);
    }

    store.delete_plugin_records(id)?;
    Ok(())
}

fn find_plugin_toml<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<(String, usize), InstallError> {
    let mut candidate = None;

    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let name = entry.name().to_string();

        if is_metadata_entry(&name) {
            continue;
        }

        if name == "plugin.toml" {
            if candidate.is_some() {
                return Err(InstallError::NotAPlugin);
            }
            candidate = Some((String::new(), i));
        } else if name.ends_with("/plugin.toml") {
            let segments: Vec<&str> = name.split('/').filter(|s| !s.is_empty()).collect();
            if segments.len() == 2 {
                if candidate.is_some() {
                    return Err(InstallError::NotAPlugin);
                }
                let prefix = format!("{}/", segments[0]);
                candidate = Some((prefix, i));
            }
        }
    }

    candidate.ok_or(InstallError::NotAPlugin)
}

fn is_metadata_entry(name: &str) -> bool {
    name.starts_with("__MACOSX/") || name.starts_with("__MACOSX\\") || name.ends_with(".DS_Store")
}

fn validate_png_bytes(bytes: &[u8]) -> bool {
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return false;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    width == height && width >= 256
}

fn validate_svg_bytes(bytes: &[u8]) -> bool {
    if let Ok(svg) = std::str::from_utf8(bytes) {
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
    }
    false
}
