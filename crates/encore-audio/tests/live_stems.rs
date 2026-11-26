//! Live stems tests.
//!
//! Verifies:
//! 1. The coverage map marks and reads blocks, in any order.
//! 2. Separately written segments join with an equal-power crossfade, whatever the write order.
//! 3. The engine plays the stems where they are covered and the full mix where they are not,
//!    switching back and forth, and after a seek.

use encore_audio::{
    AudioEngine, CoverageMap, LiveStems, StreamingAudio, COVERAGE_BLOCK_FRAMES,
    LIVE_CROSSFADE_FRAMES,
};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const SR: u32 = 44_100;

fn sine_planar(freq: f32, amp: f32, start: usize, frames: usize, sr: u32) -> [Vec<f32>; 2] {
    let v: Vec<f32> = (0..frames)
        .map(|i| ((start + i) as f32 * freq * std::f32::consts::TAU / sr as f32).sin() * amp)
        .collect();
    [v.clone(), v]
}

fn constant_planar(value: f32, frames: usize) -> [Vec<f32>; 2] {
    [vec![value; frames], vec![value; frames]]
}

fn full_mix(total_frames: usize, freq: f32) -> StreamingAudio {
    let planar = sine_planar(freq, 0.5, 0, total_frames, SR);
    LiveStems::fallback_from_planar_mix(&planar, SR)
}

/// Zero crossings in a 10 ms window at `frame` of a mono rendering: about 9 for 440 Hz, 20 for 1 kHz.
fn crossings_at(rendered: &[f32], frame: usize) -> usize {
    let left = |i: usize| rendered[(frame + i) * 2];
    (0..440)
        .filter(|&i| {
            let (a, b) = (left(i), left(i + 1));
            (a <= 0.0 && b > 0.0) || (a >= 0.0 && b < 0.0)
        })
        .count()
}

fn is_stems_tone(c: usize) -> bool {
    (7..=11).contains(&c)
}

fn is_mix_tone(c: usize) -> bool {
    (18..=22).contains(&c)
}

fn render(engine: &AudioEngine, frames: usize) -> Vec<f32> {
    let block = 256usize;
    let mut out = Vec::with_capacity(frames * 2);
    let mut buf = vec![0.0f32; block * 2];
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        engine.render_samples(&mut buf[..n * 2]);
        out.extend_from_slice(&buf[..n * 2]);
        done += n;
    }
    out
}

#[test]
fn coverage_map_marks_and_reads_blocks_in_any_order() {
    let total = COVERAGE_BLOCK_FRAMES * 3 + 100; // last block is short
    let map = CoverageMap::new(total);
    assert_eq!(map.covered_frames(), 0);
    assert!(!map.is_covered(0));

    // Out of order: the last (short) block first.
    assert!(map.mark_block(3));
    assert_eq!(
        map.covered_frames(),
        100,
        "a short last block counts its own frames"
    );
    assert!(!map.mark_block(3), "marking twice does not count twice");
    assert!(map.mark_block(1));
    assert!(map.is_covered(COVERAGE_BLOCK_FRAMES + 5));
    assert!(!map.is_covered(0));
    assert!(!map.is_covered(COVERAGE_BLOCK_FRAMES * 2));

    assert!(map.range_covered(COVERAGE_BLOCK_FRAMES, COVERAGE_BLOCK_FRAMES * 2));
    assert!(
        !map.range_covered(0, COVERAGE_BLOCK_FRAMES + 1),
        "a range touching block 0 is not covered"
    );
    assert_eq!(
        map.first_uncovered_from(COVERAGE_BLOCK_FRAMES),
        Some(COVERAGE_BLOCK_FRAMES * 2)
    );
    assert_eq!(map.first_uncovered_from(0), Some(0));

    map.mark_range(0, total);
    assert!(map.is_complete());
    assert_eq!(map.covered_frames(), total);
    assert_eq!(map.first_uncovered_from(0), None);
}

#[test]
fn segments_written_out_of_order_join_with_equal_power_crossfade() {
    let total = COVERAGE_BLOCK_FRAMES * 8;
    let split = COVERAGE_BLOCK_FRAMES * 4;
    let ctx = 3000usize;
    let left_value = 1.0f32;
    let right_value = 0.0f32;

    // Left segment [0, split) with context to the right; right segment [split, total) with context.
    let left_ext = 0..(split + ctx);
    let right_ext = (split - ctx)..total;
    let left_out = constant_planar(left_value, left_ext.len());
    let right_out = constant_planar(right_value, right_ext.len());

    let write = |order_left_first: bool| {
        let live = LiveStems::from_planar_mix(&constant_planar(0.5, total), SR);
        let write_left = |live: &LiveStems| {
            live.write_segment(
                left_ext.start,
                [&left_out[0], &left_out[1]],
                [&left_out[0], &left_out[1]],
                0..split,
            )
        };
        let write_right = |live: &LiveStems| {
            live.write_segment(
                right_ext.start,
                [&right_out[0], &right_out[1]],
                [&right_out[0], &right_out[1]],
                split..total,
            )
        };
        if order_left_first {
            write_left(&live);
            write_right(&live);
        } else {
            write_right(&live);
            write_left(&live);
        }
        assert!(live.coverage.is_complete());
        live.planar_stems()
    };

    let (vocals_a, inst_a) = write(true);
    let (vocals_b, _) = write(false);

    assert_eq!(
        vocals_a[0].len(),
        total,
        "joined stems cover the whole song"
    );
    assert_eq!(inst_a[1].len(), total);
    assert_eq!(
        vocals_a, vocals_b,
        "the join does not depend on which segment was written first"
    );

    // Well inside each segment: the segment's own values.
    assert_eq!(vocals_a[0][10], left_value);
    assert_eq!(vocals_a[0][total - 10], right_value);
    // Across the join the value falls from the left to the right, staying in range.
    let join = &vocals_a[0][split..split + LIVE_CROSSFADE_FRAMES];
    assert!(
        (join[0] - 1.0).abs() < 0.01,
        "the crossfade starts on the left segment: {}",
        join[0]
    );
    assert!(
        join.last().unwrap().abs() < 0.01,
        "the crossfade ends on the right segment"
    );
    assert!(
        join.windows(2).all(|w| w[1] <= w[0] + 1e-6),
        "the fade is monotonic"
    );
    // Equal power: the squares of the two weights add up to 1 (here a = cos, b = sin of the same angle).
    let mid = split + LIVE_CROSSFADE_FRAMES / 2;
    let mid_value = vocals_a[0][mid];
    assert!(
        (mid_value - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01,
        "mid-fade is about 0.707: {mid_value}"
    );
    // The right side of the join is exact after the fade.
    assert_eq!(vocals_a[0][split + LIVE_CROSSFADE_FRAMES + 1], right_value);
    // Instrumental and vocals are joined the same way.
    assert_eq!(inst_a[0][split + LIVE_CROSSFADE_FRAMES], right_value);
}

#[test]
fn engine_switches_stems_to_mix_on_a_gap_and_back_once_covered() {
    // Offline: renders without opening the output device, so the test is silent.
    let engine = AudioEngine::new_offline(SR, None);
    let total = SR as usize * 8;
    let live = LiveStems::new(total, SR, full_mix(total, 1000.0));

    // Stems exist for the first second only (440 Hz). Everything else is the mix (1 kHz).
    let first = sine_planar(440.0, 0.5, 0, SR as usize, SR);
    live.write_segment(
        0,
        [&first[0], &first[1]],
        [&first[0], &first[1]],
        0..SR as usize,
    );

    let session = live.create_session(1.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));

    // Play past the gap: the stems run out at 1 s, the mix plays from about 0.9 s.
    let rendered = render(&engine, (SR as usize * 12) / 10);
    assert!(
        is_stems_tone(crossings_at(&rendered, SR as usize / 4)),
        "stems at 0.25 s"
    );
    assert!(
        is_mix_tone(crossings_at(&rendered, SR as usize * 11 / 10)),
        "mix in the gap at 1.1 s"
    );
    assert!(
        live.playhead_frame.load(Ordering::Acquire) > SR as usize,
        "the playhead is reported to the separator"
    );

    // The separator catches up: 1 s to 8 s covered. Within the next 5 s it switches back.
    let rest = sine_planar(440.0, 0.5, SR as usize, total - SR as usize, SR);
    live.write_segment(
        SR as usize,
        [&rest[0], &rest[1]],
        [&rest[0], &rest[1]],
        SR as usize..total,
    );
    let rendered = render(&engine, SR as usize / 2);
    assert!(
        is_stems_tone(crossings_at(&rendered, SR as usize * 3 / 10)),
        "stems once 5 s ahead is covered"
    );
}

#[test]
fn engine_seek_into_a_gap_waits_for_the_split_then_plays_the_stems() {
    // Offline: renders without opening the output device, so the test is silent.
    let engine = AudioEngine::new_offline(SR, None);
    let total = SR as usize * 8;
    let live = LiveStems::new(total, SR, full_mix(total, 1000.0));
    let first = sine_planar(440.0, 0.5, 0, SR as usize, SR);
    live.write_segment(
        0,
        [&first[0], &first[1]],
        [&first[0], &first[1]],
        0..SR as usize,
    );

    let session = live.create_session(1.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let _ = render(&engine, SR as usize / 10);

    // Seek into the uncovered part (3.0 s): playback waits there, silent, and the playhead stays.
    session.seek(3000.0);
    let _ = render(&engine, SR as usize / 10);
    let waiting = render(&engine, SR as usize * 2);
    assert!(
        waiting.iter().all(|s| s.abs() < 1e-4),
        "silent while the split has not reached the seek point"
    );
    let held_at = session.current_frame.load(Ordering::SeqCst);
    assert!(
        (held_at as i64 - (SR as i64 * 3)).abs() < SR as i64 / 20,
        "the playhead holds at the seek point: frame {held_at}"
    );
    assert!(
        live.waiting.load(Ordering::Acquire),
        "the separator is told a seek is waiting"
    );
    assert!(
        session.state(1.0).waiting_for_split,
        "the screen is told, so it stops its clock and shows a spinner"
    );
    // The reported position does not move at all while waiting, whatever the time since the last
    // audio block (it did, by a few ms, and the notes wiggled).
    let first = session.state(1.0).position_ms;
    for _ in 0..8 {
        let _ = render(&engine, 100);
        std::thread::sleep(std::time::Duration::from_millis(3));
        assert_eq!(
            session.state(1.0).position_ms,
            first,
            "the position holds exactly while waiting"
        );
    }
    assert_eq!(
        live.playhead_frame.load(Ordering::Acquire) / (SR as usize / 10),
        30,
        "the separator is told where the playhead waits"
    );

    // The separator starts at the block holding the playhead (3.0 s is in block 32) and covers the next
    // 5 s. Playback goes on with the stems, from where it waited (never the full mix).
    let from = COVERAGE_BLOCK_FRAMES * 32;
    let rest = sine_planar(440.0, 0.5, from, total - from, SR);
    live.write_segment(
        from,
        [&rest[0], &rest[1]],
        [&rest[0], &rest[1]],
        from..total,
    );
    let rendered = render(&engine, SR as usize / 2);
    assert!(
        is_stems_tone(crossings_at(&rendered, SR as usize * 4 / 10)),
        "stems once the seek point is covered"
    );
    assert!(
        !(0..rendered.len() / 2 - 441)
            .step_by(441)
            .any(|f| is_mix_tone(crossings_at(&rendered, f))),
        "the full mix is not heard after the wait"
    );
    let resumed_at = session.current_frame.load(Ordering::SeqCst);
    assert!(resumed_at > held_at, "playback moves on after the wait");
    assert!(!live.waiting.load(Ordering::Acquire), "the wait is over");
    assert!(
        !session.state(1.0).waiting_for_split,
        "the screen is told the wait is over"
    );
}

#[test]
fn engine_seek_waits_at_most_30_seconds_for_a_split_that_never_comes() {
    let engine = AudioEngine::new_offline(SR, None);
    let total = SR as usize * 60;
    let live = LiveStems::new(total, SR, full_mix(total, 1000.0));
    let first = sine_planar(440.0, 0.5, 0, SR as usize, SR);
    live.write_segment(
        0,
        [&first[0], &first[1]],
        [&first[0], &first[1]],
        0..SR as usize,
    );

    let session = live.create_session(1.0, 0.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let _ = render(&engine, SR as usize / 10);
    session.seek(30_000.0);
    let _ = render(&engine, SR as usize / 10);

    let waiting = render(&engine, SR as usize * 29);
    assert!(
        waiting.iter().all(|s| s.abs() < 1e-4),
        "still waiting at 29 s"
    );
    assert!(
        live.waiting.load(Ordering::Acquire),
        "the separator is told a seek is waiting"
    );
    // Past 30 s the song plays on from the full mix.
    let _ = render(&engine, SR as usize * 2);
    let after = render(&engine, SR as usize / 2);
    assert!(
        is_mix_tone(crossings_at(&after, SR as usize / 4)),
        "the full mix plays once the wait times out"
    );
}

#[test]
fn segment_written_in_parts_matches_one_write_and_marks_only_full_blocks() {
    let total = COVERAGE_BLOCK_FRAMES * 6;
    let mix = sine_planar(330.0, 0.4, 0, total, SR);
    let segment_end = COVERAGE_BLOCK_FRAMES * 4;
    let ext_start = 0usize;
    let ext_len = segment_end + 1000;
    let src = sine_planar(440.0, 0.5, 0, ext_len, SR);
    let src_v = [&src[0][..], &src[1][..]];
    let src_i = [&mix[0][..ext_len], &mix[1][..ext_len]];

    // One write for the whole segment.
    let whole = LiveStems::from_planar_mix(&mix, SR);
    whole.write_segment(ext_start, src_v, src_i, 0..segment_end);
    whole.write_segment_tail(ext_start, src_v, src_i, segment_end);

    // The same segment in three parts, the cuts in the middle of blocks, as the separator emits.
    let parts = [
        0..5_000,
        5_000..(COVERAGE_BLOCK_FRAMES * 2 + 77),
        (COVERAGE_BLOCK_FRAMES * 2 + 77)..segment_end,
    ];
    let split = LiveStems::from_planar_mix(&mix, SR);
    for (k, part) in parts.iter().enumerate() {
        let chunk = [&src[0][part.start..part.end], &src[1][part.start..part.end]];
        let chunk_i = [&mix[0][part.start..part.end], &mix[1][part.start..part.end]];
        split.write_segment_part(part.start, chunk, chunk_i, part.clone(), k == 0);
        if k == 0 {
            // Block 0 is complete after the first part; block 2 is only started.
            assert!(split.coverage.is_covered(0));
            assert!(!split.coverage.is_covered(COVERAGE_BLOCK_FRAMES * 2));
        }
    }
    split.write_segment_tail(ext_start, src_v, src_i, segment_end);

    assert_eq!(
        split.coverage.covered_frames(),
        whole.coverage.covered_frames()
    );
    assert!(split.coverage.range_covered(0, segment_end));
    assert!(!split.coverage.is_covered(segment_end));
    let (vw, iw) = whole.planar_stems();
    let (vs, is) = split.planar_stems();
    assert_eq!(vw, vs, "vocals written in parts match one write");
    assert_eq!(iw, is, "instrumental written in parts matches one write");
}

/// The end of a song must end the song, even while the split is still filling parts the playhead
/// skipped: the results screen waited for the whole split ("decoder underrun held for 94928 ms").
#[test]
fn a_song_ends_at_its_end_while_the_split_is_still_incomplete() {
    let engine = AudioEngine::new_offline(SR, None);
    let total = SR as usize * 4;
    let live = LiveStems::new(total, SR, full_mix(total, 1000.0));
    // Only the last two seconds are split (the earlier parts, skipped over, come later).
    let from = COVERAGE_BLOCK_FRAMES * 22; // about 2.04 s
    let tail = sine_planar(440.0, 0.5, from, total - from, SR);
    live.write_segment(
        from,
        [&tail[0], &tail[1]],
        [&tail[0], &tail[1]],
        from..total,
    );

    let session = live.create_session(1.0, 2500.0);
    session.play();
    engine.attach_song(Arc::clone(&session));
    let rendered = render(&engine, SR as usize / 2);
    assert!(
        is_stems_tone(crossings_at(&rendered, SR as usize / 10)),
        "on the stems at 2.5 s"
    );

    // Play on to the end: the song finishes, with no wait for the rest of the split.
    let _ = render(&engine, SR as usize * 2);
    assert!(
        !live.is_finished.load(Ordering::Acquire),
        "the split is not complete"
    );
    assert!(session.state(1.0).finished, "the song finished at its end");
}
