//! Click and pop regression tests. Each scenario is ignored until the subtask that
//! fixes it lands; that subtask removes its `#[ignore]`. Run them all with `--include-ignored`.
//!
//! Each scenario renders the offline engine in callback-sized buffers, changes something between
//! buffers the way the app does (start, pause, seek, key change, preview switch, UI sound...), and
//! checks the output for clicks.
//!
//! A click is a sudden change of slope. The test signals are sines, whose second difference
//! `x[n] - 2x[n-1] + x[n-2]` stays below `A * (2*pi*f/sr)^2` (about 0.002 for the signals here),
//! while a step or a cut of the same signal is two orders of magnitude larger. Smooth fades of a
//! few milliseconds stay far below the limit.

const MUSIC_HEADROOM: f32 = encore_audio::loudness::UNMEASURED_SONG_GAIN;
use encore_audio::{
    open_audio_streams_from_raw, AudioEngine, RawSongAudio, SongSession, StreamingAudio,
    UiSoundKind,
};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

const SR: u32 = 48_000;
/// Frames per render call, like a typical CoreAudio buffer.
const BLOCK: usize = 256;
/// Largest second difference allowed in the output.
const CLICK_LIMIT: f32 = 0.02;

fn sine(freq: f32, amp: f32, seconds: f32, sr: u32) -> Vec<f32> {
    let frames = (seconds * sr as f32) as usize;
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let v = (i as f32 * freq * std::f32::consts::TAU / sr as f32).sin() * amp;
        out.push(v);
        out.push(v);
    }
    out
}

fn stream(samples: Vec<f32>, sr: u32) -> StreamingAudio {
    let frames = samples.len() / 2;
    StreamingAudio {
        sample_rate: sr,
        samples: Arc::new(parking_lot::RwLock::new(samples)),
        decoded_frames: Arc::new(AtomicUsize::new(frames)),
        is_finished: Arc::new(AtomicBool::new(true)),
        total_frames: Arc::new(AtomicUsize::new(frames)),
    }
}

/// Collects everything the engine renders.
struct Tape {
    engine: Arc<AudioEngine>,
    out: Vec<f32>,
}

impl Tape {
    fn new(engine: Arc<AudioEngine>) -> Self {
        Self {
            engine,
            out: Vec::new(),
        }
    }

    fn render_ms(&mut self, ms: f32) {
        let frames = (ms / 1000.0 * SR as f32) as usize;
        let mut buf = vec![0.0f32; BLOCK * 2];
        let mut done = 0;
        while done < frames {
            let n = BLOCK.min(frames - done);
            self.engine.render_samples(&mut buf[..n * 2]);
            self.out.extend_from_slice(&buf[..n * 2]);
            done += n;
        }
    }

    /// The worst second difference and the frame it is at.
    fn worst(&self) -> (f32, usize) {
        let mut worst = (0.0f32, 0usize);
        for ch in 0..2 {
            let x: Vec<f32> = self.out.iter().skip(ch).step_by(2).copied().collect();
            for n in 2..x.len() {
                let d = (x[n] - 2.0 * x[n - 1] + x[n - 2]).abs();
                if d > worst.0 {
                    worst = (d, n);
                }
            }
        }
        worst
    }

    fn peak(&self) -> f32 {
        self.out.iter().fold(0.0f32, |a, v| a.max(v.abs()))
    }

    fn assert_click_free(&self, what: &str) {
        assert!(
            self.out.iter().all(|v| v.is_finite()),
            "{what}: output is not finite"
        );
        let (d, at) = self.worst();
        assert!(
            d < CLICK_LIMIT,
            "{what}: click of {d:.4} at {:.1} ms (limit {CLICK_LIMIT})",
            at as f32 * 1000.0 / SR as f32
        );
    }

    /// Mean absolute level over the last `ms` rendered.
    fn level_of_last_ms(&self, ms: f32) -> f32 {
        let n = ((ms / 1000.0 * SR as f32) as usize * 2).min(self.out.len());
        let tail = &self.out[self.out.len() - n..];
        tail.iter().map(|v| v.abs()).sum::<f32>() / n.max(1) as f32
    }
}

fn engine() -> Arc<AudioEngine> {
    AudioEngine::new_offline(SR, None)
}

fn song(freq: f32, seconds: f32) -> Arc<SongSession> {
    Arc::new(SongSession::new(
        stream(sine(freq, 0.5, seconds, SR), SR),
        None,
        0.0,
        0.0,
    ))
}

#[test]
fn song_starts_mid_waveform_without_a_pop() {
    let engine = engine();
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(20.0);
    // 5.3 ms into a 440 Hz sine is near a peak.
    let session = Arc::new(SongSession::new(
        stream(sine(440.0, 0.5, 4.0, SR), SR),
        None,
        0.0,
        5.3,
    ));
    session.play();
    engine.attach_song(Arc::clone(&session));
    tape.render_ms(200.0);
    tape.assert_click_free("start");
    assert!(
        tape.level_of_last_ms(50.0) > 0.1,
        "song is audible after its fade-in"
    );
}

#[test]
fn pause_and_resume_without_a_pop() {
    let engine = engine();
    let session = song(440.0, 4.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(200.0);

    session.pause();
    tape.render_ms(100.0);
    assert!(tape.level_of_last_ms(50.0) < 1e-4, "paused is silent");
    let paused_at = session.current_frame.load(Ordering::Relaxed);
    tape.render_ms(100.0);
    assert_eq!(
        session.current_frame.load(Ordering::Relaxed),
        paused_at,
        "the playhead stops once faded out"
    );

    session.play();
    tape.render_ms(200.0);
    tape.assert_click_free("pause/resume");
    assert!(tape.level_of_last_ms(50.0) > 0.1);
}

#[test]
fn seek_while_playing_without_a_pop() {
    let engine = engine();
    let session = song(440.0, 4.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(150.0);
    session.seek(2_000.7);
    tape.render_ms(150.0);
    tape.assert_click_free("seek");
    let pos = session.get_position_ms();
    assert!(
        (2_100.0..2_200.0).contains(&pos),
        "seek lands: position {pos} ms"
    );
}

#[test]
fn detach_while_playing_without_a_pop() {
    let engine = engine();
    let session = song(440.0, 4.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(150.0);
    session.pause();
    engine.detach_song();
    tape.render_ms(100.0);
    tape.assert_click_free("stop");
    assert!(tape.level_of_last_ms(30.0) < 1e-4);
}

#[test]
fn switching_songs_crossfades_without_a_pop() {
    let engine = engine();
    let first = song(440.0, 4.0);
    first.play();
    engine.attach_song(Arc::clone(&first));
    let mut tape = Tape::new(Arc::clone(&engine));
    // Not a whole number of cycles, so the first song is cut mid-waveform.
    tape.render_ms(151.3);
    let second = song(330.0, 4.0);
    second.play();
    engine.attach_song(second);
    tape.render_ms(200.0);
    tape.assert_click_free("song switch");
}

fn raw_song(freq: f32) -> RawSongAudio {
    RawSongAudio {
        sample_rate: SR,
        backing: Arc::new(sine(freq, 0.5, 6.0, SR)),
        vocals: None,
    }
}

#[test]
fn key_change_while_playing_crossfades_without_a_pop() {
    let engine = engine();
    let raw = raw_song(440.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
    let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);

    let (b, v) = open_audio_streams_from_raw(&raw, 3, session.get_position_ms());
    engine.attach_song(Arc::new(session.with_audio(b, v)));
    tape.render_ms(400.0);
    tape.assert_click_free("key change while playing");
    assert!(
        tape.level_of_last_ms(50.0) > 0.1,
        "transposed song is audible"
    );
}

#[test]
fn key_change_while_paused_then_resume_without_a_pop() {
    let engine = engine();
    let raw = raw_song(440.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
    let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);

    // What Sing's resume does: pause, seek back, change key, play.
    session.pause();
    tape.render_ms(100.0);
    session.seek(500.3);
    let (b, v) = open_audio_streams_from_raw(&raw, -2, session.get_position_ms());
    let retuned = Arc::new(session.with_audio(b, v));
    engine.attach_song(Arc::clone(&retuned));
    tape.render_ms(50.0);
    retuned.play();
    tape.render_ms(300.0);
    tape.assert_click_free("key change while paused");
}

#[test]
fn stop_during_a_key_change_crossfade_without_a_pop() {
    let engine = engine();
    let raw = raw_song(440.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
    let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 3, session.get_position_ms());
    engine.attach_song(Arc::new(session.with_audio(b, v)));
    tape.render_ms(30.0);
    engine.detach_song();
    tape.render_ms(100.0);
    tape.assert_click_free("stop during key crossfade");
}

#[test]
fn two_key_changes_inside_one_crossfade_without_a_pop() {
    let engine = engine();
    let raw = raw_song(440.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
    let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 2, session.get_position_ms());
    engine.attach_song(Arc::new(session.with_audio(b, v)));
    tape.render_ms(40.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 4, session.get_position_ms());
    engine.attach_song(Arc::new(session.with_audio(b, v)));
    tape.render_ms(400.0);
    tape.assert_click_free("two key changes 40 ms apart");
}

#[test]
fn two_song_switches_inside_one_fade_without_a_pop() {
    let engine = engine();
    let a = song(440.0, 4.0);
    a.play();
    engine.attach_song(Arc::clone(&a));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(151.3);
    let b = song(330.0, 4.0);
    b.play();
    engine.attach_song(b);
    tape.render_ms(5.3);
    let c = song(550.0, 4.0);
    c.play();
    engine.attach_song(c);
    tape.render_ms(100.0);
    tape.assert_click_free("two song switches 5 ms apart");
}

#[test]
fn seek_then_pause_inside_the_seek_fade_without_a_pop() {
    let engine = engine();
    let s = song(440.0, 4.0);
    s.play();
    engine.attach_song(Arc::clone(&s));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(151.3);
    s.seek(2000.7);
    tape.render_ms(3.0);
    s.pause();
    tape.render_ms(60.0);
    s.play();
    tape.render_ms(60.0);
    tape.assert_click_free("seek then pause");
}

/// Starts a key change while playing and runs `action` 30 ms into its 100 ms crossfade.
fn during_key_crossfade(what: &str, action: impl Fn(&SongSession)) {
    let engine = engine();
    let raw = raw_song(440.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 0, 0.0);
    let session = Arc::new(SongSession::new(b, v, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);
    let (b, v) = open_audio_streams_from_raw(&raw, 3, session.get_position_ms());
    let retuned = Arc::new(session.with_audio(b, v));
    engine.attach_song(Arc::clone(&retuned));
    tape.render_ms(30.0);
    action(&retuned);
    tape.render_ms(300.0);
    tape.assert_click_free(what);
}

#[test]
fn seek_during_a_key_change_crossfade_without_a_pop() {
    during_key_crossfade("seek during key crossfade", |s| s.seek(3_000.7));
}

#[test]
fn pause_during_a_key_change_crossfade_without_a_pop() {
    during_key_crossfade("pause during key crossfade", |s| s.pause());
}

#[test]
fn decoder_underrun_fades_instead_of_cracking() {
    let engine = engine();
    let samples = sine(440.0, 0.5, 4.0, SR);
    let backing = stream(samples, SR);
    // Only the first 300 ms are "decoded" so far.
    backing
        .decoded_frames
        .store(SR as usize * 3 / 10, Ordering::Release);
    backing.is_finished.store(false, Ordering::Release);
    let decoded = Arc::clone(&backing.decoded_frames);
    let finished = Arc::clone(&backing.is_finished);
    let session = Arc::new(SongSession::new(backing, None, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));

    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(500.0);
    decoded.store(SR as usize * 4, Ordering::Release);
    finished.store(true, Ordering::Release);
    tape.render_ms(300.0);
    tape.assert_click_free("underrun");
    assert!(
        tape.level_of_last_ms(50.0) > 0.1,
        "playback resumes after the stall"
    );
}

#[test]
fn stall_holds_playhead_and_resumes() {
    let engine = engine();
    let samples = sine(440.0, 0.5, 4.0, SR);
    let backing = stream(samples, SR);
    backing
        .decoded_frames
        .store(SR as usize * 3 / 10, Ordering::Release);
    backing.is_finished.store(false, Ordering::Release);
    let decoded = Arc::clone(&backing.decoded_frames);
    let finished = Arc::clone(&backing.is_finished);
    let session = Arc::new(SongSession::new(backing, None, 0.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));

    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(400.0);
    let held_pos = session.get_position_ms();
    assert!(
        (280.0..300.0).contains(&held_pos),
        "stalled within margin: {held_pos}"
    );
    tape.render_ms(100.0);
    assert_eq!(
        session.get_position_ms(),
        held_pos,
        "playhead does not move during stall"
    );

    decoded.store(SR as usize * 4, Ordering::Release);
    finished.store(true, Ordering::Release);
    tape.render_ms(200.0);
    assert!(
        session.get_position_ms() > held_pos + 150.0,
        "playback resumes from held position"
    );
}

#[test]
fn master_and_vocal_level_changes_are_smooth() {
    let engine = engine();
    let backing = stream(sine(440.0, 0.4, 4.0, SR), SR);
    let vocals = stream(sine(660.0, 0.4, 4.0, SR), SR);
    let session = Arc::new(SongSession::new(backing, Some(vocals), 1.0, 0.0));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(150.0);
    engine.set_master_gain(0.2);
    tape.render_ms(100.0);
    engine.set_master_gain(1.0);
    tape.render_ms(100.0);
    session.set_vocal_volume(0.0);
    tape.render_ms(100.0);
    session.set_vocal_volume(1.0);
    tape.render_ms(100.0);
    tape.assert_click_free("level changes");
}

#[test]
fn mute_still_reaches_exact_silence() {
    let engine = engine();
    let session = song(440.0, 4.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(100.0);
    engine.set_master_gain(0.0);
    tape.render_ms(100.0);
    tape.assert_click_free("mute");
    let tail = &tape.out[tape.out.len() - 960..];
    assert!(
        tail.iter().all(|&v| v == 0.0),
        "muted output is exactly zero"
    );
}

#[test]
fn ui_sounds_start_and_steal_voices_without_a_click() {
    let engine = engine();
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(10.0);
    engine.play_ui_sound(UiSoundKind::Navigate);
    tape.render_ms(30.0);
    tape.assert_click_free("navigate sound");

    let mut tape = Tape::new(Arc::clone(&engine));
    // Holding a direction: more presses than voices.
    for _ in 0..6 {
        engine.play_ui_sound(UiSoundKind::Start);
        tape.render_ms(6.0);
    }
    tape.render_ms(50.0);
    // Overlapping UI sounds sum; only check for cuts, not their designed attack.
    let (d, _) = tape.worst();
    assert!(d < 0.1, "voice stealing cut a sound: {d:.4}");
}

fn write_wav(path: &std::path::Path, samples: &[f32], sr: u32) {
    let data_len = (samples.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data_len as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data_len).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&2u16.to_le_bytes());
    w.extend_from_slice(&sr.to_le_bytes());
    w.extend_from_slice(&(sr * 4).to_le_bytes());
    w.extend_from_slice(&4u16.to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        w.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, w).unwrap();
}

fn temp_wavs(tag: &str, freqs: &[f32]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("encore_declick_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    freqs
        .iter()
        .map(|&f| {
            let p = dir.join(format!("{f}.wav"));
            write_wav(&p, &sine(f, 0.8, 5.0, SR), SR);
            p.to_string_lossy().to_string()
        })
        .collect()
}

#[test]
fn browsing_previews_quickly_without_a_click() {
    let engine = engine();
    let files = temp_wavs("browse", &[440.0, 330.0, 550.0, 392.0]);
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(10.0);
    // Faster than the 300 ms fade-out: each switch overtakes a preview that is still fading.
    for f in &files {
        engine
            .preview_play(f.clone(), None, Some(1_000.3), None, None)
            .unwrap();
        tape.render_ms(40.0);
    }
    engine.preview_stop();
    tape.render_ms(400.0);
    tape.assert_click_free("preview browsing");
    assert!(
        tape.level_of_last_ms(30.0) < 1e-4,
        "stopped preview is silent"
    );
}

#[test]
fn preview_key_change_without_a_click() {
    let engine = engine();
    let files = temp_wavs("retune", &[440.0]);
    let mut tape = Tape::new(Arc::clone(&engine));
    engine
        .preview_play(files[0].clone(), None, Some(500.0), None, None)
        .unwrap();
    tape.render_ms(300.0);
    engine.preview_set_key(2).unwrap();
    tape.render_ms(500.0);
    engine.preview_set_key(-1).unwrap();
    tape.render_ms(500.0);
    tape.assert_click_free("preview key change");
}

#[test]
fn loud_songs_are_limited_below_full_scale() {
    let engine = engine();
    // A song mastered hot, played at full vocal level: well past full scale before the master.
    let backing = stream(sine(220.0, 0.9, 3.0, SR), SR);
    let vocals = stream(sine(330.0, 0.9, 3.0, SR), SR);
    let session = Arc::new(SongSession::new(backing, Some(vocals), 1.0, 0.0).with_gain(0.85));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(1_000.0);
    // 1.8 in at a song gain of 0.85 is about 1.5 at the limiter, 4.5 dB of reduction: past what its 1.5 ms
    // lookahead catches exactly (it overshoots the -1 dBFS ceiling by about 0.013), still well below full scale.
    assert!(
        tape.peak() <= 0.92,
        "peak {} is above the limiter's ceiling plus its overshoot",
        tape.peak()
    );
    tape.assert_click_free("limiter");
}

#[test]
fn quiet_songs_pass_the_master_untouched() {
    let engine = engine();
    let session = Arc::new(SongSession::new(
        stream(sine(440.0, 0.85, 2.0, SR), SR),
        None,
        0.0,
        0.0,
    ));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(500.0);
    // A 0.85 sine is below the -1 dBFS ceiling and must come out at its own level (times the
    // gain of a song that has not been measured), unshaped.
    let peak = tape.out[tape.out.len() - 4_800..]
        .iter()
        .fold(0.0f32, |a, v| a.max(v.abs()));
    let expected = 0.85 * MUSIC_HEADROOM;
    assert!(
        (peak - expected).abs() < 0.002,
        "0.85 sine came out at {peak}, expected {expected}"
    );
}

#[test]
fn test_reported_output_latency_includes_lookahead() {
    let engine = engine();
    let session = Arc::new(SongSession::new(
        stream(sine(440.0, 0.5, 2.0, SR), SR),
        None,
        0.0,
        0.0,
    ));
    session.play();
    engine.attach_song(Arc::clone(&session));
    let mut tape = Tape::new(Arc::clone(&engine));
    tape.render_ms(50.0);

    let heard = *session.heard.lock();
    // Offline engine has latency None, so latency_ms should be exactly the lookahead delay (1.5 ms at 48 kHz).
    assert!(
        (heard.latency_ms - 1.5).abs() < 1e-3,
        "HeardAnchor latency_ms {} did not include the 1.5 ms lookahead delay",
        heard.latency_ms
    );
}
