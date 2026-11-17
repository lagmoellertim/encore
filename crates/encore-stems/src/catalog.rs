//! Stem separation model catalog (`models.toml`).
//!
//! The shipped catalog is embedded at compile time via [`EMBEDDED_CATALOG_TOML`] and validated
//! on load (unique ids, valid family/quality/needs, plain file names, HTTPS URLs, lowercase
//! 64-character SHA-256 digests, and non-zero byte sizes).

use crate::providers::Provider;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

/// The shipped catalog (`crates/encore-stems/models.toml`), embedded at compile time.
pub const EMBEDDED_CATALOG_TOML: &str = include_str!("../models.toml");

/// Validated catalog of stem separation models.
#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    #[serde(rename = "model", default)]
    pub models: Vec<ModelEntry>,
}

/// One model entry in the catalog.
#[derive(Debug, Clone, Deserialize)]
pub struct ModelEntry {
    /// Stable identifier (`[a-z0-9-]+`).
    pub id: String,
    /// Display name shown in the UI (`"SCNet"`, `"Duality Karaoke"`, `"Duality"`).
    pub name: String,
    /// Separation adapter family.
    #[serde(flatten)]
    pub family: Family,
    /// Qualitative separation tier shown on the model row chip.
    pub quality: Quality,
    /// Hardware tier hint shown on the model row chip before a speed test.
    pub needs: Needs,
    /// Files downloaded into `<models_dir>/<id>/`. The first file is the ONNX graph; external
    /// `.onnx.data` weight files keep their exact name.
    pub files: Vec<FileEntry>,
    /// SPDX license identifier of the model weights.
    pub license: String,
    /// License audit status.
    pub license_status: LicenseStatus,
    /// Execution providers supported by this model (measured in doc-36).
    #[serde(default)]
    pub runs_on: Vec<Provider>,
    /// Reference vocal SDR in dB (informational).
    #[serde(default)]
    pub sdr_vocals: Option<f64>,
    /// Optional human-readable notes.
    #[serde(default)]
    pub notes: Option<String>,
}

/// One downloadable file belonging to a [`ModelEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Separation quality tier (doc-37: Good / Very good / Best).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quality {
    Good,
    VeryGood,
    Best,
}

/// Computer capability tier (doc-37: Any computer / Fast computer / Very fast computer).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Needs {
    Any,
    Fast,
    VeryFast,
}

/// Audit status of a model's weights license.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LicenseStatus {
    Clean,
    Conflicting,
    Unclear,
}

/// Separation adapter family (one adapter in [`crate::separate`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "kebab-case")]
pub enum Family {
    /// Musetric host-STFT Mel-Band RoFormer core (`stft_repr` in, complex `masks` out).
    /// Supports both 1-mask (vocals) and 2-mask (vocals + backing) models.
    RoformerCore,
    /// SCNet (`mix_spec` in, `stems_spec` out; n_fft 4096, hop 1024, rectangular window).
    Scnet,
    /// Test and harness fake family: vocals = mix at half level, no ONNX Runtime.
    /// Compiled only with the `fake-model` feature and refused in release builds.
    #[cfg(feature = "fake-model")]
    Fake,
}

impl Catalog {
    /// Loads and validates the embedded shipped catalog (`models.toml`).
    pub fn embedded() -> Result<Self> {
        Self::parse(EMBEDDED_CATALOG_TOML)
    }

    /// Loads and validates a catalog from a TOML file on disk.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Self::parse(&text)
            .map_err(|e| Error::Catalog(format!("in {}: {e}", path.display())))
    }

    /// Parses and validates a catalog from TOML text.
    pub fn parse(text: &str) -> Result<Self> {
        let catalog: Catalog =
            toml::from_str(text).map_err(|e| Error::Catalog(format!("invalid TOML: {e}")))?;
        catalog.validate()?;
        Ok(catalog)
    }

    /// Looks up a model entry by its stable `id`.
    pub fn get(&self, id: &str) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }

    fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        for m in &self.models {
            let ctx = || format!("model `{}`", m.id);
            if m.id.is_empty()
                || !m
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(Error::Catalog(format!(
                    "{}: id must contain only lowercase letters, digits and dashes",
                    ctx()
                )));
            }
            if !ids.insert(m.id.as_str()) {
                return Err(Error::Catalog(format!("{}: duplicate model id", ctx())));
            }
            if m.name.trim().is_empty() {
                return Err(Error::Catalog(format!("{}: name must not be empty", ctx())));
            }
            if m.license.trim().is_empty() {
                return Err(Error::Catalog(format!(
                    "{}: license must not be empty",
                    ctx()
                )));
            }
            if m.runs_on.is_empty() {
                return Err(Error::Catalog(format!(
                    "{}: runs_on must list at least one provider",
                    ctx()
                )));
            }

            #[cfg(feature = "fake-model")]
            let is_fake = m.family == Family::Fake;
            #[cfg(not(feature = "fake-model"))]
            let is_fake = false;

            if !is_fake {
                if m.files.is_empty() {
                    return Err(Error::Catalog(format!(
                        "{}: needs at least one file",
                        ctx()
                    )));
                }
                if !m.files[0].name.ends_with(".onnx") {
                    return Err(Error::Catalog(format!(
                        "{}: the first file must be the .onnx graph",
                        ctx()
                    )));
                }
            }

            for f in &m.files {
                if f.name.is_empty()
                    || f.name.contains('/')
                    || f.name.contains('\\')
                    || f.name.starts_with('.')
                {
                    return Err(Error::Catalog(format!(
                        "{}: file name `{}` must be a plain file name",
                        ctx(),
                        f.name
                    )));
                }
                if !is_fake && !f.url.starts_with("https://") {
                    return Err(Error::Catalog(format!(
                        "{}: `{}` must be downloaded over https",
                        ctx(),
                        f.name
                    )));
                }
                if f.sha256.len() != 64
                    || !f
                        .sha256
                        .chars()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                {
                    return Err(Error::Catalog(format!(
                        "{}: `{}` needs a 64-character lowercase hex SHA-256",
                        ctx(),
                        f.name
                    )));
                }
                if f.size == 0 {
                    return Err(Error::Catalog(format!(
                        "{}: `{}` needs a non-zero size in bytes",
                        ctx(),
                        f.name
                    )));
                }
            }
        }
        Ok(())
    }
}

impl ModelEntry {
    /// Constructs a synthetic `fake` model entry for tests and the dev harness.
    #[cfg(feature = "fake-model")]
    pub fn fake() -> Self {
        Self {
            id: "fake".to_string(),
            name: "Fake".to_string(),
            family: Family::Fake,
            quality: Quality::Good,
            needs: Needs::Any,
            files: Vec::new(),
            license: "MIT".to_string(),
            license_status: LicenseStatus::Clean,
            runs_on: vec![Provider::Cpu],
            sdr_vocals: None,
            notes: Some("Test-only fake model (vocals = 0.5 * mix).".to_string()),
        }
    }

    /// File name of the ONNX graph (the first file entry), if any.
    pub fn graph(&self) -> Option<&str> {
        self.files.first().map(|f| f.name.as_str())
    }

    /// Total download size across all files in bytes.
    pub fn total_bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// Verifies that every file listed for this model exists in `dir` with the expected size
    /// and SHA-256 digest.
    pub fn verify(&self, dir: &Path) -> Result<()> {
        for f in &self.files {
            let path = dir.join(&f.name);
            let actual_size = std::fs::metadata(&path)?.len();
            if actual_size != f.size {
                return Err(Error::SizeMismatch {
                    file: f.name.clone(),
                    expected: f.size,
                    actual: actual_size,
                });
            }
            let mut hasher = Sha256::new();
            let mut file = std::fs::File::open(&path)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
            }
            let actual: String = hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            if actual != f.sha256 {
                return Err(Error::HashMismatch {
                    file: f.name.clone(),
                    expected: f.sha256.clone(),
                    actual,
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845";

    fn valid_entry(overrides: &str) -> String {
        format!(
            "[[model]]\n\
             id = \"test-model\"\n\
             name = \"Test Model\"\n\
             family = \"scnet\"\n\
             quality = \"good\"\n\
             needs = \"any\"\n\
             license = \"MIT\"\n\
             license_status = \"clean\"\n\
             runs_on = [\"cpu\"]\n\
             {overrides}\
             [[model.files]]\n\
             name = \"model.onnx\"\n\
             url = \"https://example.com/model.onnx\"\n\
             sha256 = \"{SHA}\"\n\
             size = 1024\n"
        )
    }

    #[test]
    fn embedded_catalog_lists_exact_three_models() {
        let catalog = Catalog::embedded().expect("embedded catalog must parse and validate");
        assert_eq!(catalog.models.len(), 3);

        let scnet = catalog.get("scnet-base").expect("scnet-base present");
        assert_eq!(scnet.name, "SCNet");
        assert_eq!(scnet.family, Family::Scnet);
        assert_eq!(scnet.quality, Quality::Good);
        assert_eq!(scnet.needs, Needs::Any);
        assert_eq!(scnet.runs_on, vec![Provider::Cpu, Provider::WebGpu]);
        assert_eq!(scnet.files.len(), 1);

        let kara = catalog
            .get("duality-kara2-student")
            .expect("duality-kara2-student present");
        assert_eq!(kara.name, "Duality Karaoke");
        assert_eq!(kara.family, Family::RoformerCore);
        assert_eq!(kara.quality, Quality::VeryGood);
        assert_eq!(kara.needs, Needs::Fast);
        assert_eq!(kara.runs_on, vec![Provider::Cpu, Provider::WebGpu]);
        assert_eq!(kara.files.len(), 2);

        let duality = catalog.get("duality").expect("duality present");
        assert_eq!(duality.name, "Duality");
        assert_eq!(duality.family, Family::RoformerCore);
        assert_eq!(duality.quality, Quality::Best);
        assert_eq!(duality.needs, Needs::VeryFast);
        assert_eq!(duality.runs_on, vec![Provider::Cpu, Provider::WebGpu]);
        assert_eq!(duality.files.len(), 2);
    }

    #[test]
    fn broken_entries_fail_with_clear_errors() {
        // Unknown family
        let bad_family = valid_entry("").replace("family = \"scnet\"", "family = \"spleeter\"");
        let err = Catalog::parse(&bad_family).unwrap_err().to_string();
        assert!(err.contains("invalid TOML"), "unexpected error: {err}");

        // Unknown quality
        let bad_quality = valid_entry("").replace("quality = \"good\"", "quality = \"amazing\"");
        assert!(Catalog::parse(&bad_quality).is_err());

        // Unknown needs
        let bad_needs = valid_entry("").replace("needs = \"any\"", "needs = \"quantum\"");
        assert!(Catalog::parse(&bad_needs).is_err());

        // Duplicate id
        let one = valid_entry("");
        let err = Catalog::parse(&format!("{one}\n{one}")).unwrap_err().to_string();
        assert!(err.contains("duplicate"), "unexpected error: {err}");

        // Path traversal in file name
        let traversal = one.replace("name = \"model.onnx\"", "name = \"../model.onnx\"");
        let err = Catalog::parse(&traversal).unwrap_err().to_string();
        assert!(err.contains("plain file name"), "unexpected error: {err}");

        // Plain HTTP URL
        let http = one.replace("https://", "http://");
        let err = Catalog::parse(&http).unwrap_err().to_string();
        assert!(err.contains("https"), "unexpected error: {err}");

        // Uppercase / malformed SHA-256
        let bad_sha = one.replace(SHA, &SHA.to_uppercase());
        let err = Catalog::parse(&bad_sha).unwrap_err().to_string();
        assert!(err.contains("SHA-256"), "unexpected error: {err}");

        // Zero size
        let zero_size = one.replace("size = 1024", "size = 0");
        let err = Catalog::parse(&zero_size).unwrap_err().to_string();
        assert!(err.contains("non-zero size"), "unexpected error: {err}");

        // Empty runs_on
        let empty_runs = one.replace("runs_on = [\"cpu\"]", "runs_on = []");
        let err = Catalog::parse(&empty_runs).unwrap_err().to_string();
        assert!(err.contains("runs_on"), "unexpected error: {err}");

        // First file not .onnx
        let bad_ext = one.replace("name = \"model.onnx\"", "name = \"model.bin\"");
        let err = Catalog::parse(&bad_ext).unwrap_err().to_string();
        assert!(err.contains(".onnx"), "unexpected error: {err}");
    }
}
