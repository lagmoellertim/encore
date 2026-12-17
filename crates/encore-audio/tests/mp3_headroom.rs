//! Loud MP3 masters decode above full scale and must reach the engine unclipped, so loudness
//! normalisation turns down the real waveform rather than a hard-clipped one. symphonia 0.5's MP3
//! synthesis clamped every sample to ±1.0; 0.6 copies them through.
//!
//! The fixture is 0.5 s of a full-scale 220 Hz square wave, mono, 44.1 kHz, encoded at 128 kbit/s.
//! The encoder's band limit makes it ring past full scale: ffmpeg's float decoder reads a sample
//! peak of 1.25 (+1.9 dBFS). Made with:
//!
//! ```sh
//! ffmpeg -f lavfi -i "aevalsrc='if(lt(mod(t*220,1),0.5),1,-1)':s=44100:d=0.5" -ac 1 \
//!   -c:a libmp3lame -b:a 128k -map_metadata -1 -id3v2_version 0 -write_xing 0 hot_square.mp3
//! ```

use encore_audio::{
    decode_all_interleaved, open_audio_stream, open_preview_stream, StreamingAudio,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn hot_mp3() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hot_square.mp3")
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

/// The ringing peaks well above full scale; 1.1 leaves room for decoder differences but fails
/// for any decode that clamps at 1.0.
fn assert_unclipped(samples: &[f32], what: &str) {
    assert!(!samples.is_empty(), "{what} decoded nothing");
    let p = peak(samples);
    assert!(p > 1.1, "{what}: peak {p:.3} is clamped at full scale");
    assert!(p < 1.5, "{what}: peak {p:.3} is far above ffmpeg's 1.25");
}

fn wait_finished(stream: &StreamingAudio, what: &str) -> Vec<f32> {
    let started = Instant::now();
    while !stream.is_finished.load(Ordering::Acquire) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{what} never finished decoding"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    stream.samples.read().clone()
}

#[test]
fn whole_mp3_decode_keeps_peaks_above_full_scale() {
    let (rate, samples) = decode_all_interleaved(hot_mp3()).unwrap();
    assert_eq!(rate, 44_100);
    assert_unclipped(&samples, "decode_all_interleaved");
}

#[test]
fn streamed_mp3_decode_keeps_peaks_above_full_scale() {
    let stream = open_audio_stream(hot_mp3()).unwrap();
    assert_unclipped(
        &wait_finished(&stream, "open_audio_stream"),
        "open_audio_stream",
    );
}

#[test]
fn preview_mp3_decode_keeps_peaks_above_full_scale() {
    let (stream, start) =
        open_preview_stream(hot_mp3(), 0.0, Arc::new(AtomicBool::new(false))).unwrap();
    assert_eq!(start, 0);
    assert_unclipped(
        &wait_finished(&stream, "open_preview_stream"),
        "open_preview_stream",
    );
}
