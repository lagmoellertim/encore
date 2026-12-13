use encore_stems::separate::{
    chunk_identity_db, ROFORMER_DEFAULT_SEG, ROFORMER_DEFAULT_STRIDE, SAMPLE_RATE, SCNET_FADE,
    SCNET_SEG, SCNET_STRIDE,
};
use encore_stems::{trapezoidal, triangular};
use std::io::Write;
use std::path::Path;

/// Writes a 16-bit stereo PCM WAV file at `rate` Hz for testing.
fn write_stereo_wav(path: &Path, rate: u32, left: &[f32], right: &[f32]) {
    assert_eq!(left.len(), right.len());
    let frames = left.len();
    let data_bytes = (frames * 2 * 2) as u32;
    let riff_size = 36 + data_bytes;

    let mut f = std::fs::File::create(path).expect("create test wav");
    f.write_all(b"RIFF").unwrap();
    f.write_all(&riff_size.to_le_bytes()).unwrap();
    f.write_all(b"WAVE").unwrap();
    f.write_all(b"fmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap(); // PCM chunk size
    f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM format
    f.write_all(&2u16.to_le_bytes()).unwrap(); // stereo
    f.write_all(&rate.to_le_bytes()).unwrap();
    f.write_all(&(rate * 4).to_le_bytes()).unwrap(); // byte rate
    f.write_all(&4u16.to_le_bytes()).unwrap(); // block align
    f.write_all(&16u16.to_le_bytes()).unwrap(); // bits per sample
    f.write_all(b"data").unwrap();
    f.write_all(&data_bytes.to_le_bytes()).unwrap();

    let mut pcm = Vec::with_capacity(data_bytes as usize);
    for i in 0..frames {
        let l = (left[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        pcm.extend_from_slice(&l.to_le_bytes());
        pcm.extend_from_slice(&r.to_le_bytes());
    }
    f.write_all(&pcm).unwrap();
}

fn synthetic_stereo(frames: usize) -> [Vec<f32>; 2] {
    let left: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            (2.0 * std::f32::consts::PI * 220.0 * t).sin() * 0.35
                + (2.0 * std::f32::consts::PI * 554.37 * t).sin() * 0.2
                + (((i * 7919) % 1000) as f32 / 1000.0 - 0.5) * 0.15
        })
        .collect();
    let right: Vec<f32> = (0..frames)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            (2.0 * std::f32::consts::PI * 330.0 * t).sin() * 0.35
                + (2.0 * std::f32::consts::PI * 659.25 * t).sin() * 0.2
                + (((i * 6271) % 1000) as f32 / 1000.0 - 0.5) * 0.15
        })
        .collect();
    [left, right]
}

#[test]
fn chunking_selftest_reconstructs_below_minus_140_db_for_both_families() {
    // 25 seconds: covers multiple overlapping chunks for both roformer-core and scnet plans.
    let mix = synthetic_stereo(SAMPLE_RATE as usize * 25);

    let roformer_weights = triangular(ROFORMER_DEFAULT_SEG);
    let roformer_db = chunk_identity_db(
        &mix,
        ROFORMER_DEFAULT_SEG,
        ROFORMER_DEFAULT_STRIDE,
        &roformer_weights,
    );
    assert!(
        roformer_db < -140.0,
        "roformer-core chunking reconstruction residual {roformer_db:.2} dB >= -140 dB"
    );

    let scnet_weights = trapezoidal(SCNET_SEG, SCNET_FADE);
    let scnet_db = chunk_identity_db(&mix, SCNET_SEG, SCNET_STRIDE, &scnet_weights);
    assert!(
        scnet_db < -140.0,
        "scnet chunking reconstruction residual {scnet_db:.2} dB >= -140 dB"
    );
}

#[cfg(feature = "fake-model")]
#[test]
fn fake_model_separates_30s_wav_streams_in_order_and_sums_to_mix() {
    use encore_stems::separate::decode_stereo_44k;
    use encore_stems::{encode_ogg, null_db, separate, Error, ModelEntry, SeparateOptions};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let dir = tempfile::tempdir().unwrap();
    let wav_path = dir.path().join("test_30s.wav");
    let frames = SAMPLE_RATE as usize * 30;
    let raw = synthetic_stereo(frames);
    write_stereo_wav(&wav_path, SAMPLE_RATE, &raw[0], &raw[1]);

    // Decode with the same decoder so 16-bit WAV quantization is identical on both sides.
    let decoded_mix = decode_stereo_44k(&wav_path).unwrap();
    assert_eq!(decoded_mix[0].len(), frames);

    let model = ModelEntry::fake();
    let opts = SeparateOptions::new(dir.path().to_path_buf());

    let mut chunk_count = 0usize;
    let mut expected_start = 0usize;
    let mut streamed_vocals = [Vec::with_capacity(frames), Vec::with_capacity(frames)];
    let mut streamed_inst = [Vec::with_capacity(frames), Vec::with_capacity(frames)];

    let sep = separate(&wav_path, &model, &opts, |start_frame, vocals, inst| {
        assert_eq!(
            start_frame, expected_start,
            "on_chunk must be called in order with no gaps or overlaps"
        );
        assert_eq!(vocals[0].len(), vocals[1].len());
        assert_eq!(vocals[0].len(), inst[0].len());
        assert_eq!(vocals[0].len(), inst[1].len());
        assert!(!vocals[0].is_empty(), "on_chunk must not emit empty chunks");

        for c in 0..2 {
            streamed_vocals[c].extend_from_slice(vocals[c]);
            streamed_inst[c].extend_from_slice(inst[c]);
        }
        expected_start += vocals[0].len();
        chunk_count += 1;
    })
    .unwrap();

    assert!(
        chunk_count > 1,
        "expected multiple streamed chunks for 30 s"
    );
    assert_eq!(expected_start, frames, "on_chunk must cover the full track");
    assert_eq!(sep.sample_rate, SAMPLE_RATE);
    assert_eq!(sep.vocals, streamed_vocals);
    assert_eq!(sep.instrumental, streamed_inst);

    for (c, mix_ch) in decoded_mix.iter().enumerate() {
        let sum: Vec<f32> = sep.vocals[c]
            .iter()
            .zip(&sep.instrumental[c])
            .map(|(v, i)| v + i)
            .collect();
        let residual = null_db(mix_ch, &sum);
        assert!(
            residual < -120.0,
            "channel {c} vocals + instrumental null residual {residual:.2} dB >= -120 dB"
        );

        let half_mix: Vec<f32> = decoded_mix[c].iter().map(|s| s * 0.5).collect();
        let vocals_err = null_db(&half_mix, &sep.vocals[c]);
        assert!(
            vocals_err < -120.0,
            "channel {c} fake vocals deviated from half mix by {vocals_err:.2} dB"
        );
    }

    // Cancellation mid-run stops separation cleanly.
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_in_cb = Arc::clone(&cancel);
    let cancel_opts = SeparateOptions::new(dir.path().to_path_buf()).with_cancel(cancel);
    let mut chunks_before_cancel = 0usize;
    let err = separate(&wav_path, &model, &cancel_opts, |_, _, _| {
        chunks_before_cancel += 1;
        cancel_in_cb.store(true, Ordering::Relaxed);
    })
    .unwrap_err();
    assert!(
        matches!(err, Error::Cancelled),
        "expected Cancelled, got {err:?}"
    );
    assert_eq!(chunks_before_cancel, 1);

    // Encode both stems to Ogg and verify the app's Symphonia decoder plays them.
    let vocals_ogg = dir.path().join("vocals.ogg");
    let inst_ogg = dir.path().join("instrumental.ogg");
    encode_ogg(&sep.vocals, sep.sample_rate, &vocals_ogg).unwrap();
    encode_ogg(&sep.instrumental, sep.sample_rate, &inst_ogg).unwrap();

    let (v_rate, v_pcm) = encore_audio::playback::decode_all_interleaved(&vocals_ogg).unwrap();
    let (i_rate, i_pcm) = encore_audio::playback::decode_all_interleaved(&inst_ogg).unwrap();
    assert_eq!(v_rate, SAMPLE_RATE);
    assert_eq!(i_rate, SAMPLE_RATE);
    assert!(v_pcm.len() / 2 > SAMPLE_RATE as usize * 29);
    assert!(i_pcm.len() / 2 > SAMPLE_RATE as usize * 29);
}

#[test]
#[ignore = "requires locally downloaded scnet.int8.onnx (set ENCORE_TEST_SCNET_DIR or place in models/scnet-base)"]
fn separate_10s_with_scnet_and_encode_playable_ogg() {
    use encore_stems::separate::decode_stereo_44k;
    use encore_stems::{encode_ogg, null_db, separate, Catalog, SeparateOptions};
    use std::path::PathBuf;

    let catalog = Catalog::embedded().unwrap();
    let scnet = catalog.get("scnet-base").unwrap();
    let graph_name = scnet.graph().unwrap();

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(env_dir) = std::env::var("ENCORE_TEST_SCNET_DIR") {
        candidates.push(PathBuf::from(env_dir));
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest_dir.join("bench-data").join("models"));
    candidates.push(manifest_dir.join("models").join("scnet-base"));
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        candidates.push(
            home.join("Library")
                .join("Application Support")
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
        candidates.push(
            home.join(".local")
                .join("share")
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
    }
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local_app_data)
                .join("de.lagmoellertim.encore")
                .join("models")
                .join("scnet-base"),
        );
    }

    let model_dir = candidates
        .iter()
        .find(|d| d.join(graph_name).exists())
        .cloned()
        .unwrap_or_else(|| {
            panic!(
                "Could not find `{graph_name}` in any of {candidates:?}. \
                 Download SCNet or set ENCORE_TEST_SCNET_DIR to the folder containing {graph_name}."
            )
        });

    scnet
        .verify(&model_dir)
        .expect("SCNet file must match catalog SHA-256");

    let dir = tempfile::tempdir().unwrap();
    let wav_path = dir.path().join("clip_10s.wav");
    let frames = SAMPLE_RATE as usize * 10;
    let raw = synthetic_stereo(frames);
    write_stereo_wav(&wav_path, SAMPLE_RATE, &raw[0], &raw[1]);

    let decoded_mix = decode_stereo_44k(&wav_path).unwrap();
    let opts = SeparateOptions::new(model_dir);

    let mut expected_start = 0usize;
    let sep = separate(&wav_path, scnet, &opts, |start_frame, vocals, inst| {
        assert_eq!(start_frame, expected_start);
        assert_eq!(vocals[0].len(), inst[0].len());
        expected_start += vocals[0].len();
    })
    .expect("SCNet CPU separation succeeded");

    assert_eq!(expected_start, frames);
    for (c, mix_ch) in decoded_mix.iter().enumerate() {
        let sum: Vec<f32> = sep.vocals[c]
            .iter()
            .zip(&sep.instrumental[c])
            .map(|(v, i)| v + i)
            .collect();
        let residual = null_db(mix_ch, &sum);
        assert!(
            residual < -120.0,
            "SCNet channel {c} vocals + instrumental residual {residual:.2} dB >= -120 dB"
        );
    }

    let vocals_ogg = dir.path().join("vocals.ogg");
    let inst_ogg = dir.path().join("instrumental.ogg");
    encode_ogg(&sep.vocals, sep.sample_rate, &vocals_ogg).unwrap();
    encode_ogg(&sep.instrumental, sep.sample_rate, &inst_ogg).unwrap();

    // Verify the app's Symphonia decoder plays both Ogg files cleanly.
    let (v_rate, v_pcm) = encore_audio::playback::decode_all_interleaved(&vocals_ogg).unwrap();
    let (i_rate, i_pcm) = encore_audio::playback::decode_all_interleaved(&inst_ogg).unwrap();
    assert_eq!(v_rate, SAMPLE_RATE);
    assert_eq!(i_rate, SAMPLE_RATE);
    assert!(
        v_pcm.len() / 2 >= SAMPLE_RATE as usize * 9,
        "decoded vocals.ogg too short: {} frames",
        v_pcm.len() / 2
    );
    assert!(
        i_pcm.len() / 2 >= SAMPLE_RATE as usize * 9,
        "decoded instrumental.ogg too short: {} frames",
        i_pcm.len() / 2
    );
}

/// The splitter's input keeps a loud MP3's peaks above full scale (symphonia 0.5 clamped them at
/// ±1.0). The fixture is shared with encore-audio's `mp3_headroom` test.
#[test]
fn mp3_input_keeps_peaks_above_full_scale() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../encore-audio/tests/fixtures/hot_square.mp3");
    let [left, right] = encore_stems::separate::decode_stereo_44k(&path).unwrap();
    let peak = left
        .iter()
        .chain(&right)
        .fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak > 1.1,
        "splitter input peak {peak:.3} is clamped at full scale"
    );
}
