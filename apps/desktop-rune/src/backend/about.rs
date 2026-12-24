//! Settings › About: What's new, Licences and Credits.
//!
//! - What's new reads CHANGELOG.md, which ships inside the app (release-please writes it from
//!   GitHub's release notes). The notes of an update that is not installed yet come with the update
//!   (latest.json's `notes`, the same changelog), see `crate::updates`.
//! - Licences reads about/licences.json, written by `scripts/licences.ts` from `cargo metadata` and
//!   the app's npm packages, and the licence texts beside it.
//! - Credits reads about/credits.json (written by hand) and about/contributors.json (written by
//!   `scripts/contributors.ts` from GitHub when a release is prepared).

use encore_store::Store;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

const CHANGELOG: &str = include_str!("../../../../CHANGELOG.md");
const LICENCES: &str = include_str!("../../../desktop/src-tauri/about/licences.json");
const CREDITS: &str = include_str!("../../../desktop/src-tauri/about/credits.json");
const CONTRIBUTORS: &str = include_str!("../../../desktop/src-tauri/about/contributors.json");
const OWN_LICENCE: &str = include_str!("../../../../LICENSE");

/// The store key of the version that ran last, to tell that an update just happened.
const LAST_RUN_KEY: &str = "last_run_version";

/// The kinds of change the app shows. Its own groups, not GitHub's release categories: Performance
/// becomes Improved; Reverts and uncategorised entries are left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Breaking,
    New,
    Improved,
    Fixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeGroup {
    pub kind: ChangeKind,
    pub items: Vec<String>,
}

/// One version's notes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    /// `YYYY-MM-DD`, when the changelog gives one.
    pub date: Option<String>,
    /// In the order breaking, new, improved, fixed; empty groups are left out.
    pub groups: Vec<ChangeGroup>,
}

fn kind_of(heading: &str) -> Option<ChangeKind> {
    let h = heading.to_lowercase();
    if h.contains("breaking") {
        Some(ChangeKind::Breaking)
    } else if h.contains("feature") {
        Some(ChangeKind::New)
    } else if h.contains("performance") || h.contains("improve") {
        Some(ChangeKind::Improved)
    } else if h.contains("fix") {
        Some(ChangeKind::Fixed)
    } else {
        None
    }
}

/// "* fix(sing): notes fill by @someone in https://…/pull/7" -> "Notes fill".
fn clean_item(line: &str) -> String {
    let mut text = line.trim_start_matches(['*', '-']).trim();
    if let Some(i) = text.rfind(" by @") {
        if text[i..].contains(" in https://") {
            text = &text[..i];
        }
    }
    // The conventional commit type and scope: "feat(scope)!: ", "fix: ".
    if let Some(colon) = text.find(": ") {
        let head = &text[..colon];
        let ty = head.split('(').next().unwrap_or("").trim_end_matches('!');
        if !ty.is_empty() && ty.chars().all(|c| c.is_ascii_lowercase()) && !head.contains(' ') {
            text = &text[colon + 2..];
        }
    }
    let mut chars = text.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Reads a changelog in release-please's layout: `## <version> (<date>)` per release, `### <category>`
/// headings and `* ` entries under them. Newest first, as the file is.
pub fn parse_changelog(markdown: &str) -> Vec<Release> {
    let mut releases: Vec<Release> = Vec::new();
    let mut kind: Option<ChangeKind> = None;
    for line in markdown.lines() {
        let line = line.trim_end();
        if let Some(rest) = line.strip_prefix("## ") {
            let mut words = rest.split_whitespace();
            let first = words.next().unwrap_or("").trim_start_matches(['[', 'v']);
            let first = first.split(']').next().unwrap_or(first);
            if version_key(first).is_some() {
                let date = rest
                    .find('(')
                    .and_then(|i| rest[i + 1..].split(')').next())
                    .filter(|d| d.len() == 10 && d.as_bytes()[4] == b'-')
                    .map(str::to_string);
                releases.push(Release {
                    version: first.to_string(),
                    date,
                    groups: Vec::new(),
                });
            }
            // "## What's Changed", "## New Contributors": no category until the next "###".
            kind = None;
        } else if let Some(heading) = line.strip_prefix("### ") {
            kind = kind_of(heading);
        } else if line.starts_with("* ") || line.starts_with("- ") {
            let (Some(kind), Some(release)) = (kind, releases.last_mut()) else {
                continue;
            };
            let item = clean_item(line);
            if item.is_empty() {
                continue;
            }
            match release.groups.iter_mut().find(|g| g.kind == kind) {
                Some(group) => group.items.push(item),
                None => release.groups.push(ChangeGroup {
                    kind,
                    items: vec![item],
                }),
            }
        }
    }
    for r in &mut releases {
        r.groups.sort_by_key(|g| g.kind as u8);
    }
    releases
}

/// `1.2.3` -> (1, 2, 3); a pre-release or build suffix is ignored.
pub fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let key = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(key)
}

/// Whether `a` is a later version than `b`. Unreadable versions are never later.
pub fn is_newer(a: &str, b: &str) -> bool {
    matches!((version_key(a), version_key(b)), (Some(a), Some(b)) if a > b)
}

/// The notes of the bundled changelog, read once.
pub fn changelog() -> &'static [Release] {
    static PARSED: OnceLock<Vec<Release>> = OnceLock::new();
    PARSED.get_or_init(|| parse_changelog(CHANGELOG))
}

/// The releases of `notes` an update to `target` brings to someone on `current`, newest first.
pub fn releases_between(notes: &str, current: &str, target: &str) -> Vec<Release> {
    parse_changelog(notes)
        .into_iter()
        .filter(|r| is_newer(&r.version, current) && !is_newer(&r.version, target))
        .collect()
}

/// Remembers this run's version and returns the version that ran before it, when that one was older:
/// Encore was just updated. Nothing on the first run, or when an older build runs after a newer one.
pub fn record_run(store: &Store, current: &str) -> Option<String> {
    let previous = store
        .get_setting(LAST_RUN_KEY)
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<String>(&raw).ok());
    if previous.as_deref() != Some(current) {
        let value = serde_json::to_string(current).unwrap_or_default();
        if let Err(e) = store.set_setting(LAST_RUN_KEY, &value) {
            tracing::warn!("Couldn't remember the version that ran: {e}");
        }
    }
    previous.filter(|p| is_newer(current, p))
}

/// What the About section knows besides updates, read once by the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AboutInfo {
    pub version: String,
    /// The version that ran before this one, when Encore was just updated from it.
    pub updated_from: Option<String>,
    /// Every release up to this one, newest first.
    pub releases: Vec<Release>,
}

/// Managed state: the version Encore was updated from at this launch.
pub struct AboutState {
    pub updated_from: Option<String>,
}

pub fn about_info(version: &str, updated_from: Option<String>) -> AboutInfo {
    AboutInfo {
        version: version.to_string(),
        updated_from,
        releases: changelog()
            .iter()
            .filter(|r| !is_newer(&r.version, version))
            .cloned()
            .collect(),
    }
}

// ------------------------------------------------------------------------------------------- licences

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenceComponent {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub copyright: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenceGroup {
    pub id: String,
    pub name: String,
    pub components: Vec<LicenceComponent>,
    /// The licence's text, or each of them for a choice of two ("MIT or Apache 2.0").
    pub texts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Licences {
    /// Encore's own licence's name.
    pub own_licence: String,
    /// Encore's copyright line, from its LICENSE file.
    pub own_copyright: String,
    pub groups: Vec<LicenceGroup>,
}

#[derive(Deserialize)]
struct LicencesFile {
    groups: Vec<GroupFile>,
}

#[derive(Deserialize)]
struct GroupFile {
    id: String,
    name: String,
    texts: Vec<String>,
    components: Vec<LicenceComponent>,
}

/// The texts in about/licences/, by id.
fn licence_text(id: &str) -> Option<&'static str> {
    Some(match id {
        "MIT" => include_str!("../../../desktop/src-tauri/about/licences/MIT.txt"),
        "Apache-2.0" => include_str!("../../../desktop/src-tauri/about/licences/Apache-2.0.txt"),
        "MPL-2.0" => include_str!("../../../desktop/src-tauri/about/licences/MPL-2.0.txt"),
        "Unicode-3.0" => include_str!("../../../desktop/src-tauri/about/licences/Unicode-3.0.txt"),
        "BSD-3-Clause" => include_str!("../../../desktop/src-tauri/about/licences/BSD-3-Clause.txt"),
        "BSD-2-Clause" => include_str!("../../../desktop/src-tauri/about/licences/BSD-2-Clause.txt"),
        "ISC" => include_str!("../../../desktop/src-tauri/about/licences/ISC.txt"),
        "Zlib" => include_str!("../../../desktop/src-tauri/about/licences/Zlib.txt"),
        "OFL-1.1" => include_str!("../../../desktop/src-tauri/about/licences/OFL-1.1.txt"),
        "CDLA-Permissive-2.0" => include_str!("../../../desktop/src-tauri/about/licences/CDLA-Permissive-2.0.txt"),
        "ONNX-Runtime" => include_str!("../../../desktop/src-tauri/about/licences/ONNX-Runtime.txt"),
        "ONNX-Runtime-Notices" => include_str!("../../../desktop/src-tauri/about/licences/ONNX-Runtime-Notices.txt"),
        "Dawn" => include_str!("../../../desktop/src-tauri/about/licences/Dawn.txt"),
        _ => return None,
    })
}

/// The licences, with their texts. `resources` is the app's resource folder: bundled programs keep
/// their licence files there (`resource:<file>` in licences.json). A program whose file isn't there
/// (development builds don't bundle them) is left out.
pub fn licences(resources: Option<&Path>) -> Licences {
    let file: LicencesFile = serde_json::from_str(LICENCES).expect("about/licences.json is valid");
    let groups = file
        .groups
        .into_iter()
        .filter_map(|g| {
            let mut texts = Vec::new();
            for id in &g.texts {
                if let Some(name) = id.strip_prefix("resource:") {
                    let found = resources.and_then(|dir| {
                        [dir.join("binaries").join(name), dir.join(name)]
                            .into_iter()
                            .find_map(|p| std::fs::read_to_string(p).ok())
                    });
                    texts.push(found?);
                } else {
                    texts.push(licence_text(id)?.to_string());
                }
            }
            Some(LicenceGroup {
                id: g.id,
                name: g.name,
                components: g.components,
                texts,
            })
        })
        .collect();
    Licences {
        own_licence: OWN_LICENCE
            .lines()
            .next()
            .unwrap_or("MIT License")
            .trim_end_matches(" License")
            .to_string(),
        own_copyright: OWN_LICENCE
            .lines()
            .find(|l| l.starts_with("Copyright"))
            .unwrap_or_default()
            .to_string(),
        groups,
    }
}

// -------------------------------------------------------------------------------------------- credits

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Typeface {
    pub name: String,
    pub by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thanks {
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Credits {
    pub made_by: Vec<String>,
    /// GitHub usernames, as of the release.
    pub contributors: Vec<String>,
    pub typefaces: Vec<Typeface>,
    pub thanks: Vec<Thanks>,
}

#[derive(Deserialize)]
struct CreditsFile {
    made_by: Vec<String>,
    typefaces: Vec<Typeface>,
    thanks: Vec<Thanks>,
}

pub fn credits() -> Credits {
    let file: CreditsFile = serde_json::from_str(CREDITS).expect("about/credits.json is valid");
    Credits {
        made_by: file.made_by,
        contributors: serde_json::from_str(CONTRIBUTORS).expect("about/contributors.json is valid"),
        typefaces: file.typefaces,
        thanks: file.thanks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Changelog

## 0.2.0 (2026-12-13)

<!-- Release notes generated using configuration in .github/release.yml at main -->

## What's Changed
### ⚠️ Breaking changes
* feat!: drop the old song folder layout by @someone in https://github.com/o/r/pull/3
### 🚀 Features
* feat(flatpak): ready the metainfo by @lagmoellertim in https://github.com/o/r/pull/28
### 🐛 Bug fixes
* fix(get-ready): focus the start button by default by @razzeee in https://github.com/o/r/pull/15
### ⚡ Performance
* perf: scan the library faster by @someone in https://github.com/o/r/pull/9
### ↩️ Reverts
* Revert \"feat: something\" by @someone in https://github.com/o/r/pull/10

## New Contributors
* @razzeee made their first contribution in https://github.com/o/r/pull/15

**Full Changelog**: https://github.com/o/r/compare/v0.1.1...v0.2.0

## 0.1.1 (2026-12-12)

## What's Changed
### 🐛 Bug fixes
* fix: ship Dawn in every package by @lagmoellertim in https://github.com/o/r/pull/14

## 0.1.0 (2026-12-10)
";

    #[test]
    fn reads_releases_newest_first_with_dates() {
        let r = parse_changelog(SAMPLE);
        let versions: Vec<_> = r.iter().map(|r| r.version.as_str()).collect();
        assert_eq!(versions, ["0.2.0", "0.1.1", "0.1.0"]);
        assert_eq!(r[0].date.as_deref(), Some("2026-12-13"));
        assert!(r[2].groups.is_empty());
    }

    #[test]
    fn maps_github_categories_to_the_apps_own() {
        let r = &parse_changelog(SAMPLE)[0];
        let kinds: Vec<_> = r.groups.iter().map(|g| g.kind).collect();
        assert_eq!(
            kinds,
            [
                ChangeKind::Breaking,
                ChangeKind::New,
                ChangeKind::Improved,
                ChangeKind::Fixed
            ]
        );
        // Reverts and New Contributors are left out.
        let all: Vec<_> = r.groups.iter().flat_map(|g| g.items.iter()).collect();
        assert_eq!(all.len(), 4);
    }

    #[test]
    fn entries_lose_their_type_author_and_link() {
        let r = &parse_changelog(SAMPLE)[0];
        let fixed = r
            .groups
            .iter()
            .find(|g| g.kind == ChangeKind::Fixed)
            .unwrap();
        assert_eq!(fixed.items, ["Focus the start button by default"]);
        let breaking = r
            .groups
            .iter()
            .find(|g| g.kind == ChangeKind::Breaking)
            .unwrap();
        assert_eq!(breaking.items, ["Drop the old song folder layout"]);
    }

    #[test]
    fn the_bundled_changelog_reads() {
        assert!(!changelog().is_empty());
        assert!(changelog()
            .iter()
            .all(|r| version_key(&r.version).is_some()));
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
        assert_eq!(version_key("v1.2.3-rc.1"), Some((1, 2, 3)));
    }

    #[test]
    fn an_update_brings_the_releases_after_the_current_one() {
        let between: Vec<_> = releases_between(SAMPLE, "0.1.0", "0.2.0")
            .into_iter()
            .map(|r| r.version)
            .collect();
        assert_eq!(between, ["0.2.0", "0.1.1"]);
        assert!(releases_between(SAMPLE, "0.2.0", "0.2.0").is_empty());
    }

    #[test]
    fn remembers_the_version_and_tells_an_update() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(record_run(&store, "0.1.0"), None, "first run");
        assert_eq!(record_run(&store, "0.1.0"), None, "same version");
        assert_eq!(record_run(&store, "0.2.0").as_deref(), Some("0.1.0"));
        assert_eq!(record_run(&store, "0.2.0"), None, "only once");
        assert_eq!(
            record_run(&store, "0.1.0"),
            None,
            "an older build is no update"
        );
    }

    #[test]
    fn every_licence_has_its_text() {
        let file: LicencesFile = serde_json::from_str(LICENCES).unwrap();
        for g in &file.groups {
            for t in &g.texts {
                assert!(
                    t.starts_with("resource:") || licence_text(t).is_some(),
                    "{} has no text {t}",
                    g.id
                );
            }
        }
        let l = licences(None);
        assert_eq!(l.own_licence, "MIT");
        assert!(l.own_copyright.starts_with("Copyright"));
        // FFmpeg's text only ships with release builds.
        assert!(l.groups.iter().all(|g| g.id != "FFmpeg"));
        assert!(l
            .groups
            .iter()
            .any(|g| g.id == "MIT OR Apache-2.0" && g.texts.len() == 2));
    }

    #[test]
    fn credits_read() {
        let c = credits();
        assert!(!c.made_by.is_empty());
        assert!(!c.typefaces.is_empty());
    }
}
