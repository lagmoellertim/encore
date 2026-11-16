//! Previews decode whatever the decoder reads, whatever the file's name says (doc-33 decision 27):
//! USDB serves AAC in an MP4 container under a `.mp3` name. Its own test binary, because it installs
//! a `log` logger to count what symphonia writes for a file it can't read.

use encore_audio::{decode_all_interleaved, open_preview_stream};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/preview")
        .join(name)
}

/// Deterministic bytes, so a test always sees the same file. `0xFF` is swapped out: it starts an
/// MPEG frame, and junk with frame syncs in it would test the mp3 reader's resync, not this.
fn junk(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            match (state >> 24) as u8 {
                0xFF => 0xFE,
                b => b,
            }
        })
        .collect()
}

/// A scratch folder for one test, removed when it's dropped.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(test: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("encore-preview-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// The fixtures are 0.5 s of a 440 Hz tone at 44.1 kHz; decoders may pad a little.
fn assert_half_second_of_tone(sample_rate: u32, samples: &[f32], what: &str) {
    assert!(!samples.is_empty(), "{what} decoded to nothing");
    let frames = samples.len() / 2;
    let seconds = frames as f64 / sample_rate as f64;
    assert!(
        (0.45..=0.7).contains(&seconds),
        "{what} is {seconds:.3} s, expected about 0.5 s"
    );
    assert!(
        samples.iter().any(|s| s.abs() > 0.05),
        "{what} decoded to silence"
    );
}

/// Plays `path` as a preview would: streamed from the start, and whole, which a key shift needs.
fn check_preview_decodes(path: &Path, what: &str) {
    let (rate, whole) = decode_all_interleaved(path).unwrap_or_else(|e| panic!("{what}: {e:#}"));
    assert_half_second_of_tone(rate, &whole, what);

    let (stream, start_frame) = open_preview_stream(path, 0.0, Arc::new(AtomicBool::new(false)))
        .unwrap_or_else(|e| panic!("{what} can't stream: {e:#}"));
    assert_eq!(start_frame, 0, "{what} starts at its first frame");
    assert_eq!(
        stream.sample_rate, rate,
        "{what}: streamed and whole decodes disagree on the rate"
    );
}

#[test]
fn aac_in_mp4_named_mp3_decodes_for_preview() {
    check_preview_decodes(&fixture("aac_in_mp4.mp3"), "AAC in MP4 named .mp3");
}

/// Writes 0.5 s of a 440 Hz tone as a 44.1 kHz, 16-bit, stereo PCM WAV, so the test needs no
/// committed `.wav` (the repo's `.gitignore` ignores them outside a few named folders).
fn write_sine_wav(path: &Path) {
    const RATE: u32 = 44_100;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    const FRAMES: u32 = RATE / 2;
    let block_align = CHANNELS * BITS / 8;
    let data_len = FRAMES * block_align as u32;

    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&CHANNELS.to_le_bytes());
    bytes.extend_from_slice(&RATE.to_le_bytes());
    bytes.extend_from_slice(&(RATE * block_align as u32).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&BITS.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for frame in 0..FRAMES {
        let t = frame as f64 / RATE as f64;
        let sample =
            ((2.0 * std::f64::consts::PI * 440.0 * t).sin() * 0.5 * i16::MAX as f64) as i16;
        for _ in 0..CHANNELS {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
    }
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn mp3_ogg_flac_and_wav_previews_still_decode() {
    let scratch = ScratchDir::new("formats");
    let wav = scratch.0.join("sine.wav");
    write_sine_wav(&wav);

    check_preview_decodes(&fixture("sine.mp3"), "MP3");
    check_preview_decodes(&fixture("sine.ogg"), "OGG Vorbis");
    check_preview_decodes(&fixture("sine.flac"), "FLAC");
    check_preview_decodes(&wav, "WAV");
}

#[test]
fn mp3_with_junk_before_its_first_frame_still_decodes() {
    let scratch = ScratchDir::new("junk-mp3");
    let mut bytes = junk(2048);
    bytes.extend(std::fs::read(fixture("sine_no_id3.mp3")).unwrap());
    let path = scratch.0.join("junk.mp3");
    std::fs::write(&path, &bytes).unwrap();
    check_preview_decodes(&path, "MP3 with 2 KB of junk and no ID3 tag");
}

/// Collects what symphonia writes through `log`, which its readers use for junk and warnings.
struct SymphoniaLines(Mutex<Vec<String>>);

static LINES: SymphoniaLines = SymphoniaLines(Mutex::new(Vec::new()));

/// The test whose lines are counted: the other tests of this binary run at the same time.
const COUNTED_TEST: &str = "random_bytes_named_mp3_fail_quietly";

impl log::Log for SymphoniaLines {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        // Measured at the default filter (lib.rs: symphonia=error), so only symphonia's errors
        // count as lines the log would hold.
        let on_counted_test = std::thread::current().name() == Some(COUNTED_TEST);
        if on_counted_test
            && record.target().starts_with("symphonia")
            && record.level() <= log::Level::Error
        {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", record.level(), record.args()));
        }
    }

    fn flush(&self) {}
}

#[test]
fn random_bytes_named_mp3_fail_quietly() {
    let scratch = ScratchDir::new("noise");
    let path = scratch.0.join("noise.mp3");
    std::fs::write(&path, junk(64 * 1024)).unwrap();

    let _ = log::set_logger(&LINES);
    log::set_max_level(log::LevelFilter::Trace);

    // Each failed open is counted on its own: a preview that can't be read logs a few lines, however
    // big the file is.
    LINES.0.lock().unwrap().clear();
    assert!(
        decode_all_interleaved(&path).is_err(),
        "noise must not decode"
    );
    assert_few_lines("decoding noise");

    LINES.0.lock().unwrap().clear();
    assert!(
        open_preview_stream(&path, 0.0, Arc::new(AtomicBool::new(false))).is_err(),
        "noise must not stream"
    );
    assert_few_lines("streaming noise");
}

fn assert_few_lines(what: &str) {
    let lines = LINES.0.lock().unwrap().clone();
    assert!(
        lines.len() <= 3,
        "symphonia wrote {} error lines {what}: {:?}",
        lines.len(),
        lines.iter().take(5).collect::<Vec<_>>()
    );
}
