//! On-disk cache of interrupted vocal splits (doc-37 vocal splitting: a paused split resumes).
//!
//! Each song keeps its partial work in `<cache>/partial/<song_id>/`:
//! - `meta.json`: what the work was made with and the audio file it belongs to,
//! - `coverage.bin`: one byte per coverage block (1 = written),
//! - `vocals.f32` and `instrumental.f32`: planar f32, left channel then right, full length.
//!
//! The mix is not stored: a resumed split decodes the audio again. `meta.json` is written last,
//! so an entry only looks valid once every file of it is in place.

use encore_audio::{LiveStems, COVERAGE_BLOCK_FRAMES};
use encore_stems::SAMPLE_RATE;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Layout version of an entry. An entry with another version is dropped.
pub const PARTIAL_FORMAT_VERSION: u32 = 1;

/// Total size of the partial folder. Over it, the least recently written entries go first.
pub const PARTIAL_CAP_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Entries older than this are removed when the app starts.
pub const PARTIAL_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;

const META_FILE: &str = "meta.json";
const COVERAGE_FILE: &str = "coverage.bin";
const VOCALS_FILE: &str = "vocals.f32";
const INSTRUMENTAL_FILE: &str = "instrumental.f32";

/// Identity and settings of one song's partial work.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartialMeta {
    pub version: u32,
    pub song_id: String,
    pub model_id: String,
    pub audio_path: String,
    /// The audio file's size and modified time (unix ms) when the work was made. A change to
    /// either invalidates the entry.
    pub audio_size: u64,
    pub audio_mtime_ms: i64,
    pub total_frames: usize,
    pub sample_rate: u32,
    /// Run on and Speed the work was made with. Logged on resume; a change doesn't discard it.
    pub run_on: String,
    pub speed: String,
    pub covered_frames: usize,
    /// When the entry was written (unix ms). The cap evicts by this, oldest first.
    pub saved_at_ms: i64,
}

/// The folder that holds every song's partial work, under the stems cache folder.
pub fn root(cache_dir: &Path) -> PathBuf {
    cache_dir.join("partial")
}

/// The folder of one song's partial work.
pub fn entry_dir(cache_dir: &Path, song_id: &str) -> PathBuf {
    root(cache_dir).join(song_id)
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

/// Size and modified time (unix ms) of an audio file.
pub fn audio_fingerprint(path: &Path) -> std::io::Result<(u64, i64)> {
    let meta = std::fs::metadata(path)?;
    let mtime = meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    Ok((meta.len(), mtime))
}

/// Bytes an entry takes for `total_frames`: both stems as f32 (two channels each), the coverage
/// bytes and a little for the meta file.
pub fn estimated_bytes(total_frames: usize) -> u64 {
    let blocks = total_frames.div_ceil(COVERAGE_BLOCK_FRAMES) as u64;
    total_frames as u64 * 2 * 4 * 2 + blocks + 4096
}

/// Total size of the files in an entry folder.
pub fn dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

pub fn read_meta(dir: &Path) -> Result<PartialMeta, String> {
    let text = std::fs::read_to_string(dir.join(META_FILE)).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Every entry folder under `cache_dir` with its meta (an error when it is unreadable).
pub fn list(cache_dir: &Path) -> Vec<(PathBuf, Result<PartialMeta, String>)> {
    let Ok(entries) = std::fs::read_dir(root(cache_dir)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .map(|dir| {
            let meta = read_meta(&dir);
            (dir, meta)
        })
        .collect()
}

fn tmp_name(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Writes `bytes` to `<path>.tmp`, syncs it, then renames it over `path`.
fn write_then_rename(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = tmp_name(path);
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Planar f32 bytes of an interleaved stereo buffer: left channel, then right.
fn write_planar(path: &Path, interleaved: &[f32], total: usize) -> std::io::Result<()> {
    let mut out = Vec::with_capacity(total * 8);
    for channel in 0..2 {
        for frame in 0..total {
            out.extend_from_slice(&interleaved[frame * 2 + channel].to_le_bytes());
        }
    }
    write_then_rename(path, &out)
}

/// Reads a planar f32 file into an interleaved stereo buffer of `total` frames.
fn read_planar_into(
    path: &Path,
    total: usize,
    target: &parking_lot::RwLock<Vec<f32>>,
) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() != total * 8 {
        return Err(format!(
            "{} has {} bytes, expected {}",
            path.display(),
            bytes.len(),
            total * 8
        ));
    }
    let mut buf = target.write();
    if buf.len() != total * 2 {
        return Err("the stem buffer has another length".to_string());
    }
    for channel in 0..2 {
        for frame in 0..total {
            let at = (channel * total + frame) * 4;
            let sample = f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
            buf[frame * 2 + channel] = sample;
        }
    }
    Ok(())
}

#[cfg(test)]
/// Frames covered by the blocks flagged in a coverage file (block lengths are the last one short).
fn frames_of_blocks(flags: &[u8], total: usize) -> usize {
    flags
        .iter()
        .enumerate()
        .filter(|(_, &f)| f == 1)
        .map(|(block, _)| {
            let start = block * COVERAGE_BLOCK_FRAMES;
            COVERAGE_BLOCK_FRAMES.min(total.saturating_sub(start))
        })
        .sum()
}

#[cfg(test)]
/// Covered frames recorded on disk for an entry, read from its coverage file.
pub fn coverage_frames_on_disk(dir: &Path, total: usize) -> Option<usize> {
    let flags = std::fs::read(dir.join(COVERAGE_FILE)).ok()?;
    if flags.len() != total.div_ceil(COVERAGE_BLOCK_FRAMES) {
        return None;
    }
    Some(frames_of_blocks(&flags, total))
}

/// Writes the entry for `live` into `dir`, replacing what was there. Returns the bytes written.
///
/// The meta file goes first (removed) and last (written), so a crash in between leaves no entry
/// that looks valid.
pub fn save(dir: &Path, meta: &PartialMeta, live: &LiveStems) -> std::io::Result<u64> {
    std::fs::create_dir_all(dir)?;
    match std::fs::remove_file(dir.join(META_FILE)) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }

    let total = live.total_frames;
    let blocks = total.div_ceil(COVERAGE_BLOCK_FRAMES);
    let flags: Vec<u8> = (0..blocks)
        .map(|b| u8::from(live.coverage.is_covered(b * COVERAGE_BLOCK_FRAMES)))
        .collect();
    write_then_rename(&dir.join(COVERAGE_FILE), &flags)?;
    write_planar(&dir.join(VOCALS_FILE), &live.vocals.samples.read(), total)?;
    write_planar(
        &dir.join(INSTRUMENTAL_FILE),
        &live.instrumental.samples.read(),
        total,
    )?;

    let json = serde_json::to_vec_pretty(meta).map_err(std::io::Error::other)?;
    write_then_rename(&dir.join(META_FILE), &json)?;
    Ok(dir_bytes(dir))
}

/// Rebuilds the live stems of an entry on top of the song's decoded `mix`. The error names what
/// does not match.
pub fn load(dir: &Path, meta: &PartialMeta, mix: &[Vec<f32>; 2]) -> Result<LiveStems, String> {
    let total = meta.total_frames;
    if mix[0].len() != total || mix[1].len() != total {
        return Err("the decoded audio has another length".to_string());
    }
    let live = LiveStems::from_planar_mix(mix, SAMPLE_RATE);

    let flags = std::fs::read(dir.join(COVERAGE_FILE)).map_err(|e| e.to_string())?;
    if flags.len() != total.div_ceil(COVERAGE_BLOCK_FRAMES) || flags.iter().any(|&f| f > 1) {
        return Err("the coverage file does not match".to_string());
    }
    for (block, &flag) in flags.iter().enumerate() {
        if flag == 1 {
            live.coverage.mark_block(block);
        }
    }
    if live.coverage.covered_frames() != meta.covered_frames {
        return Err("the covered length does not match the meta file".to_string());
    }

    read_planar_into(&dir.join(VOCALS_FILE), total, &live.vocals.samples)?;
    read_planar_into(
        &dir.join(INSTRUMENTAL_FILE),
        total,
        &live.instrumental.samples,
    )?;
    Ok(live)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimated_bytes_for_a_three_minute_song_is_about_127_mb() {
        let total = 180 * SAMPLE_RATE as usize;
        let bytes = estimated_bytes(total);
        assert!((126_000_000..129_000_000).contains(&bytes), "{bytes}");
    }

    #[test]
    fn frames_of_blocks_counts_the_short_last_block() {
        let total = COVERAGE_BLOCK_FRAMES + 10;
        assert_eq!(frames_of_blocks(&[1, 0], total), COVERAGE_BLOCK_FRAMES);
        assert_eq!(frames_of_blocks(&[0, 1], total), 10);
        assert_eq!(frames_of_blocks(&[1, 1], total), total);
    }
}
