//! Real-file loudness check: measures the files listed in `ENCORE_LOUDNESS_FILES` (one path per
//! line) and, where `ffmpeg` is installed, compares with its EBU R128 meter. Ignored by default:
//!
//! ```sh
//! ENCORE_LOUDNESS_FILES="$(ls /path/to/songs/*/audio.ogg)" \
//!     cargo test -p encore-audio --test loudness_files -- --ignored --nocapture
//! ```

use encore_audio::loudness::{measure_file, song_gain_db};

/// Integrated loudness and true peak from `ffmpeg -af ebur128=peak=true`.
fn ffmpeg_ebur128(path: &str) -> Option<(f64, f64)> {
    let out = std::process::Command::new("ffmpeg")
        .args(["-nostats", "-hide_banner", "-i", path])
        .args(["-af", "ebur128=peak=true", "-f", "null", "-"])
        .output()
        .ok()?;
    let log = String::from_utf8_lossy(&out.stderr);
    let summary = &log[log.rfind("Summary:")?..];
    let value = |key: &str| -> Option<f64> {
        let at = summary.find(key)? + key.len();
        summary[at..].split_whitespace().next()?.parse().ok()
    };
    Some((value("I:")?, value("Peak:")?))
}

#[test]
#[ignore = "needs ENCORE_LOUDNESS_FILES"]
fn real_files_match_ffmpeg() {
    let files = std::env::var("ENCORE_LOUDNESS_FILES").expect("set ENCORE_LOUDNESS_FILES");
    let mut worst = 0.0f64;
    for path in files.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let started = std::time::Instant::now();
        let m = measure_file(path).expect("measure");
        let ms = started.elapsed().as_millis();
        let lufs = m.integrated_lufs.expect("loudness");
        let gain = song_gain_db(m.integrated_lufs, m.true_peak_dbtp).unwrap();
        match ffmpeg_ebur128(path) {
            Some((f_lufs, f_peak)) => {
                worst = worst.max((lufs - f_lufs).abs());
                println!(
                    "{lufs:6.2} LUFS (ffmpeg {f_lufs:6.2})  {:5.2} dBTP (ffmpeg {f_peak:5.2})  gain {gain:+5.2} dB  {ms:5} ms  {path}",
                    m.true_peak_dbtp
                );
            }
            None => println!(
                "{lufs:6.2} LUFS  {:5.2} dBTP  gain {gain:+5.2} dB  {ms:5} ms  {path}",
                m.true_peak_dbtp
            ),
        }
    }
    assert!(worst < 0.5, "differs from ffmpeg by up to {worst:.2} LU");
}
