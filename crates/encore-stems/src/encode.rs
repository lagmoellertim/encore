//! Ogg Vorbis stem encoding via `vorbis_rs` (quality 0.5, no system dependencies).

use crate::{Error, Result};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::num::{NonZeroU32, NonZeroU8};
use std::path::Path;
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder};

/// Default Vorbis VBR quality level for written stems.
pub const OGG_QUALITY: f32 = 0.5;

/// Number of frames submitted per `encode_audio_block` call (within libvorbis's sweet spot).
const ENCODE_BLOCK_FRAMES: usize = 4096;

/// Encodes planar stereo `f32` `samples` (`[left, right]`) at `rate` Hz into an Ogg Vorbis file
/// at `path` using quality 0.5 VBR.
pub fn encode_ogg<S: AsRef<[f32]>>(samples: &[S; 2], rate: u32, path: &Path) -> Result<()> {
    let left = samples[0].as_ref();
    let right = samples[1].as_ref();
    if left.len() != right.len() {
        return Err(Error::Encode(format!(
            "stereo channel lengths differ: left={}, right={}",
            left.len(),
            right.len()
        )));
    }
    let sample_rate = NonZeroU32::new(rate)
        .ok_or_else(|| Error::Encode("sample rate must be greater than zero".to_string()))?;
    let channels = NonZeroU8::new(2).expect("2 is non-zero");

    let file = File::create(path)?;
    let writer = BufWriter::new(file);

    let mut encoder = VorbisEncoderBuilder::new(sample_rate, channels, writer)
        .map_err(|e| Error::Encode(e.to_string()))?
        .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
            target_quality: OGG_QUALITY,
        })
        .build()
        .map_err(|e| Error::Encode(e.to_string()))?;

    let total_frames = left.len();
    let mut offset = 0;
    while offset < total_frames {
        let end = (offset + ENCODE_BLOCK_FRAMES).min(total_frames);
        encoder
            .encode_audio_block([&left[offset..end], &right[offset..end]])
            .map_err(|e| Error::Encode(e.to_string()))?;
        offset = end;
    }

    let mut writer = encoder.finish().map_err(|e| Error::Encode(e.to_string()))?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_ogg_vorbis_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stem.ogg");
        let rate = 44_100u32;
        let frames = rate as usize;
        let left: Vec<f32> = (0..frames)
            .map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 0.4)
            .collect();
        let right: Vec<f32> = (0..frames)
            .map(|i| (2.0 * std::f32::consts::PI * 554.37 * i as f32 / rate as f32).sin() * 0.4)
            .collect();

        encode_ogg(&[left, right], rate, &path).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        assert!(
            bytes.len() > 1024,
            "encoded Ogg unexpectedly small: {}",
            bytes.len()
        );
        assert_eq!(&bytes[..4], b"OggS");
    }
}
