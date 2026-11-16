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

#[test]
fn mp3_ogg_flac_and_wav_previews_still_decode() {
    check_preview_decodes(&fixture("sine.mp3"), "MP3");
    check_preview_decodes(&fixture("sine.ogg"), "OGG Vorbis");
    check_preview_decodes(&fixture("sine.flac"), "FLAC");
    check_preview_decodes(&fixture("sine.wav"), "WAV");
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
        let on_counted_test = std::thread::current().name() == Some(COUNTED_TEST);
        if on_counted_test
            && record.target().starts_with("symphonia")
            && record.level() <= log::Level::Info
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
    // Deterministic noise, so the test always sees the same bytes.
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let noise: Vec<u8> = (0..64 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect();
    let dir = std::env::temp_dir().join(format!("encore-preview-noise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("noise.mp3");
    std::fs::write(&path, &noise).unwrap();

    let _ = log::set_logger(&LINES);
    log::set_max_level(log::LevelFilter::Trace);
    LINES.0.lock().unwrap().clear();

    assert!(
        decode_all_interleaved(&path).is_err(),
        "noise must not decode"
    );
    assert!(
        open_preview_stream(&path, 0.0, Arc::new(AtomicBool::new(false))).is_err(),
        "noise must not stream"
    );

    let lines = LINES.0.lock().unwrap().clone();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        lines.len() <= 3,
        "symphonia wrote {} lines for noise: {:?}",
        lines.len(),
        lines.iter().take(5).collect::<Vec<_>>()
    );
}
