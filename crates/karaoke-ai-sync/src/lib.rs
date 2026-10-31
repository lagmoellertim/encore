pub mod audio_dsp;
pub mod lrclib;
pub mod pipeline;

pub use audio_dsp::{decode_audio_file, separate_vocal_and_instrumental, write_wav_file, DecodedAudio};
pub use lrclib::{parse_lrc_lyrics, parse_lrc_timestamp, LrcLibClient, LrcLibResponse};
pub use pipeline::{AutoSyncPipeline, AutoSyncResult};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cce_vocal_separation() {
        let sample_rate = 44100;
        let num_samples = 44100; // 1 second

        // Synthetic stereo:
        // Center vocal (same in both channels): 440 Hz
        // Left guitar: 880 Hz
        // Right synth: 220 Hz
        let mut left = Vec::with_capacity(num_samples);
        let mut right = Vec::with_capacity(num_samples);

        for i in 0..num_samples {
            let t = i as f32 / sample_rate as f32;
            let vocal = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5;
            let guitar = (2.0 * std::f32::consts::PI * 880.0 * t).sin() * 0.3;
            let synth = (2.0 * std::f32::consts::PI * 220.0 * t).sin() * 0.3;

            left.push(vocal + guitar);
            right.push(vocal + synth);
        }

        let audio = DecodedAudio {
            sample_rate,
            channels: 2,
            samples_left: left,
            samples_right: right,
        };

        let (instrumental, vocals) = separate_vocal_and_instrumental(&audio);
        assert_eq!(instrumental.len(), num_samples);
        assert_eq!(vocals.len(), num_samples);

        // Calculate energy of vocal signal vs instrumental signal
        let voc_energy: f32 = vocals.iter().map(|&x| x * x).sum();
        assert!(voc_energy > 0.0);
    }
}
