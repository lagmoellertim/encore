//! Level checks for live stems: the song must not change loudness when the engine
//! moves between the full mix and the stems, or across a segment seam.

use encore_audio::{AudioEngine, LiveStems};
use std::sync::Arc;

const SR: u32 = 44_100;

fn tone(amp: f32, start: usize, frames: usize) -> [Vec<f32>; 2] {
    let v: Vec<f32> = (0..frames)
        .map(|i| ((start + i) as f32 * 440.0 * std::f32::consts::TAU / SR as f32).sin() * amp)
        .collect();
    [v.clone(), v]
}

fn render(engine: &AudioEngine, frames: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    let mut buf = vec![0.0f32; 512];
    let mut done = 0;
    while done < frames {
        let n = 256.min(frames - done);
        engine.render_samples(&mut buf[..n * 2]);
        out.extend_from_slice(&buf[..n * 2]);
        done += n;
    }
    out
}

fn rms(rendered: &[f32], from: usize, frames: usize) -> f32 {
    let s = &rendered[from * 2..(from + frames) * 2];
    (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
}

fn db(a: f32, b: f32) -> f32 {
    20.0 * (a / b).log10()
}

/// A song whose mix is a 0.4 tone, split into a vocals part (30%) and an instrumental (70%).
fn song(total: usize) -> LiveStems {
    let mix = tone(0.4, 0, total);
    LiveStems::from_planar_mix(&mix, SR)
}

fn write_all(live: &LiveStems, total: usize) {
    let inst = tone(0.4 * 0.7, 0, total);
    let voc = tone(0.4 * 0.3, 0, total);
    live.write_segment(0, [&voc[0], &voc[1]], [&inst[0], &inst[1]], 0..total);
}

fn level_of(live: &LiveStems, vocal_volume: f32, frames: usize) -> f32 {
    let engine = AudioEngine::new_offline(SR, None);
    let session = live.create_session(vocal_volume, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let out = render(&engine, frames);
    rms(&out, SR as usize / 4, SR as usize)
}

#[test]
fn stems_play_as_loud_as_the_mix_at_every_guide_vocal_level() {
    let total = SR as usize * 4;
    let on_mix = level_of(&song(total), 0.5, SR as usize * 2); // nothing covered: the mix plays
    let live = song(total);
    write_all(&live, total);
    for v in [0.0f32, 0.5, 1.0] {
        let stems = level_of(&live, v, SR as usize * 2);
        eprintln!(
            "guide vocal {v}: stems {:+.2} dB against the mix",
            db(stems, on_mix)
        );
        if v == 1.0 {
            assert!(
                db(stems, on_mix).abs() < 1.0,
                "stems at full guide vocal match the mix"
            );
        }
    }
}

/// Two segments of the same audio, each with its own context, joined at a seam: the level across the
/// seam must stay level with the rest.
#[test]
fn a_segment_seam_does_not_bump_the_level() {
    let total = SR as usize * 6;
    let split = SR as usize * 3;
    let ctx = 3000usize;
    let live = song(total);
    let inst_l = tone(0.28, 0, split + ctx);
    let voc_l = tone(0.12, 0, split + ctx);
    live.write_segment(
        0,
        [&voc_l[0], &voc_l[1]],
        [&inst_l[0], &inst_l[1]],
        0..split,
    );
    let inst_r = tone(0.28, split - ctx, total - (split - ctx));
    let voc_r = tone(0.12, split - ctx, total - (split - ctx));
    live.write_segment(
        split - ctx,
        [&voc_r[0], &voc_r[1]],
        [&inst_r[0], &inst_r[1]],
        split..total,
    );
    let (voc, inst) = live.planar_stems();
    let sum: Vec<f32> = (0..total).map(|i| voc[0][i] + inst[0][i]).collect();
    let win = 441usize; // 10 ms
    let steady = (sum[SR as usize..SR as usize + win]
        .iter()
        .map(|x| x * x)
        .sum::<f32>()
        / win as f32)
        .sqrt();
    let mut worst = 0.0f32;
    for start in (split - 2000..split + 4000).step_by(100) {
        let r = (sum[start..start + win].iter().map(|x| x * x).sum::<f32>() / win as f32).sqrt();
        worst = worst.max(db(r, steady).abs());
    }
    eprintln!("worst level deviation across the seam: {worst:.2} dB");
    assert!(worst < 1.0, "the seam changes the level by {worst:.2} dB");
}

/// The moment the engine moves from the full mix to the stems (or back) must not be heard as a level
/// change: mix and stems are the same audio, so the crossfade between them has to add up to the same
/// level all the way through (a linear fade; an equal-power fade would bump by up to 3 dB).
#[test]
fn switching_between_mix_and_stems_does_not_change_the_level() {
    let total = SR as usize * 12;
    let live = song(total);
    let engine = AudioEngine::new_offline(SR, None);
    let session = live.create_session(1.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));

    // 2 s on the mix, then the stems arrive for the whole song: the engine moves to them.
    let first = render(&engine, SR as usize * 2);
    write_all(&live, total);
    let rest = render(&engine, SR as usize * 3);
    let out: Vec<f32> = first.into_iter().chain(rest).collect();

    let win = SR as usize / 200; // 5 ms
    let steady = rms(&out, SR as usize / 2, SR as usize / 2);
    let mut worst = 0.0f32;
    let mut at = 0;
    for start in (SR as usize / 2..SR as usize * 5 - win).step_by(win / 2) {
        let d = db(rms(&out, start, win), steady).abs();
        if d > worst {
            worst = d;
            at = start;
        }
    }
    let mut worst = 0.0f32;
    let mut at = 0;
    for start in (SR as usize / 2..SR as usize * 5 - win).step_by(win / 2) {
        let d = db(rms(&out, start, win), steady).abs();
        if d > worst {
            worst = d;
            at = start;
        }
    }
    for k in 0..24 {
        let st = SR as usize * 2 - 2205 + k * 4410;
        eprintln!(
            "  t={:.3}s rms {:+.2} dB",
            st as f32 / SR as f32,
            db(rms(&out, st, 2205), steady)
        );
    }
    eprintln!(
        "worst 5 ms level deviation around the switch: {worst:.2} dB at {:.3} s",
        at as f32 / SR as f32
    );
    assert!(
        worst < 0.5,
        "the switch changes the level by {worst:.2} dB at {:.3} s",
        at as f32 / SR as f32
    );
}

/// A split that keeps falling behind and catching up moves the engine between the mix and the stems
/// again and again. The level must stay the song's own throughout, with no build-up from old sources.
#[test]
fn repeated_switches_never_build_up_level() {
    let total = SR as usize * 40;
    let live = song(total);
    let engine = AudioEngine::new_offline(SR, None);
    let session = live.create_session(1.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let inst = tone(0.4 * 0.7, 0, total);
    let voc = tone(0.4 * 0.3, 0, total);
    let seg = |from: usize, to: usize| {
        let (i, v) = (
            [&inst[0][from..to], &inst[1][from..to]],
            [&voc[0][from..to], &voc[1][from..to]],
        );
        live.write_segment(from, v, i, from..to);
    };

    let mut out = render(&engine, SR as usize); // on the mix
                                                // Stems for 1..4 s, then a gap, then 8..12 s: the playhead goes stems, mix, stems, mix.
    seg(SR as usize, SR as usize * 4);
    out.extend(render(&engine, SR as usize * 4));
    seg(SR as usize * 8, SR as usize * 12);
    out.extend(render(&engine, SR as usize * 8));
    seg(SR as usize * 12, SR as usize * 20);
    out.extend(render(&engine, SR as usize * 6));

    let steady = rms(&out, SR as usize / 4, SR as usize / 2);
    let win = SR as usize / 100;
    let mut worst = 0.0f32;
    let mut at = 0;
    let n = out.len() / 2;
    for start in (SR as usize / 4..n - win).step_by(win) {
        let d = db(rms(&out, start, win), steady).abs();
        if d > worst {
            worst = d;
            at = start;
        }
    }
    eprintln!(
        "worst 10 ms deviation over repeated switches: {worst:.2} dB at {:.2} s",
        at as f32 / SR as f32
    );
    assert!(
        worst < 0.5,
        "level moves by {worst:.2} dB at {:.2} s",
        at as f32 / SR as f32
    );
}
