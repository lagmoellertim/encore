import { createSource, type Source } from '../../lib/source.ts';
import type { MicColor, Rating } from '../../design-system/lib';
import type { SingPitchFrame, SingSong } from './singModel';
import { PlaybackClock } from './playbackClock.ts';

/**
 * Live Sing data as sources. The highway, HUD, lyrics and overview read a
 * SingSource; the container (useSingSession) fills it from IPC events.
 * Nothing in this file imports IPC, services or the shell.
 */

/** The song position on the clock every display frame reads. PlaybackClock implements it. */
export interface SingClock {
  now(now?: number): number;
  readonly isPlaying: boolean;
}

export interface SingScore {
  score: number;
  combo: number;
}
export type SingScores = Record<number, SingScore>;

export interface SingerRatingState {
  rating: Rating | null;
  untilMs: number;
  id: number;
  silent?: boolean;
}
export type SingRatings = Record<number, SingerRatingState>;

/** The last line sung Perfect: whose mic, and whether its golden notes were all sung through. A new object each time, so each one is heard. */
export interface PerfectLinePop {
  mic: number;
  golden: boolean;
}

export type AutoPauseState =
  | { type: 'mic'; micNumber: number; micName?: string; micColor?: MicColor; isBack: boolean }
  | { type: 'output' }
  | null;

/** The pitch frames: the latest per mic, and the log the highway drains once per drawn frame. */
export interface SingFrames {
  latest(): Record<number, SingPitchFrame>;
  /** Every frame per mic since the last drain; the log is emptied. */
  drain(): Record<number, SingPitchFrame[]>;
  push(micNumber: number, frame: SingPitchFrame): void;
  reset(): void;
}

export interface SingSource {
  clock: SingClock;
  /** Song position in 100 ms steps, for readers that don't draw every display frame. */
  position: Source<number>;
  duration: Source<number>;
  paused: Source<boolean>;
  frames: SingFrames;
  scores: Source<SingScores>;
  /** Ratings per mic, set when a line ends. */
  ratings: Source<SingRatings>;
  /** Set when a line ends rated Perfect: the singer's box pops (ScoreBar). */
  perfect: Source<PerfectLinePop | null>;
}

/**
 * Bounded while nothing draws (about 10 s of frames at 94 Hz). The highway builds note fills from
 * this log, so a stalled or throttled display must not lose frames.
 */
const FRAME_LOG_LIMIT = 1024;

export function createSingFrames(): SingFrames {
  let latestByMic: Record<number, SingPitchFrame> = {};
  let logByMic: Record<number, SingPitchFrame[]> = {};
  return {
    latest: () => latestByMic,
    drain() {
      const out = logByMic;
      logByMic = {};
      return out;
    },
    push(micNumber, frame) {
      latestByMic = { ...latestByMic, [micNumber]: frame };
      const log = (logByMic[micNumber] ??= []);
      log.push(frame);
      if (log.length > FRAME_LOG_LIMIT) log.splice(0, log.length - FRAME_LOG_LIMIT);
    },
    reset() {
      latestByMic = {};
      logByMic = {};
    },
  };
}

/** A source with nothing in it yet. The producer fills it. */
export function createSingSource(clock: SingClock, durationMs = 0): SingSource {
  return {
    clock,
    position: createSource(0),
    duration: createSource(durationMs),
    paused: createSource(false),
    frames: createSingFrames(),
    scores: createSource<SingScores>({}),
    ratings: createSource<SingRatings>({}),
    perfect: createSource<PerfectLinePop | null>(null),
  };
}

export interface ScriptedSinger {
  micNumber: number;
  partIndex: number;
  /** Every how many notes the singer misses (default 6). A smaller number is a weaker singer. */
  missEvery?: number;
}

export interface ScriptedSingSource extends SingSource {
  /** Plays from the current position in real time. */
  play(): void;
  /** Holds the song where it is: the clock stops and no frames arrive. */
  hold(): void;
  seek(positionMs: number): void;
}

type ScriptedNote = {
  lineIndex: number;
  noteIndex: number;
  note: SingSong['parts'][number]['lines'][number]['notes'][number];
  missed: boolean;
};

/** Frames are made at this song-time step, about the rate Rust sends them. */
const SAMPLE_MS = 1000 / 60;
/** After a long gap (a hidden window or pause) skip ahead rather than catch up. */
const MAX_CATCH_UP_MS = 500;
/** Ratings from the scripted source stay up this long, as the live session's do. */
const RATING_MS = 1600;

/**
 * Plays a song's notes as if sung: each singer's pitch follows the note it is on with a little
 * drift, and about one note in six is missed. Frames are made from the clock when they are read,
 * so the source advances in real time and stops when held. It imports no IPC.
 */
export function createScriptedSingSource(
  timeline: Pick<SingSong, 'parts' | 'total_duration_ms'>,
  singers: ScriptedSinger[]
): ScriptedSingSource {
  const clock = new PlaybackClock();
  clock.sync(0, true);
  const base = createSingSource(clock, timeline.total_duration_ms);
  const inner = base.frames;

  // The notes each singer sings, in order, with their line index and whether the singer misses them.
  const notesByMic = new Map<number, ScriptedNote[]>();
  for (const singer of singers) {
    const part = timeline.parts[singer.partIndex] ?? timeline.parts[0];
    const notes: ScriptedNote[] = [];
    (part?.lines ?? []).forEach((line, lineIndex) =>
      line.notes.forEach((note, noteIndex) =>
        notes.push({
          lineIndex,
          noteIndex,
          note,
          missed: (noteIndex + singer.micNumber) % (singer.missEvery ?? 6) === 0,
        })
      )
    );
    notesByMic.set(singer.micNumber, notes);
  }

  let sampledTo = clock.now();
  let voiced = new Map<number, number>();
  let hit = new Map<number, number>();
  let lastPitch = new Map<number, number>();
  let lastScoreStep = -1;
  let ratedUpTo = new Map<number, number>();
  let ratingId = 0;

  const activeAt = (mic: number, songMs: number) =>
    (notesByMic.get(mic) ?? []).find((n) => songMs >= n.note.start_ms && songMs < n.note.end_ms);

  const frameAt = (mic: number, songMs: number): SingPitchFrame => {
    const active = activeAt(mic, songMs);
    const drift = Math.sin(songMs / 900 + mic) * 0.3;
    const pitch = active ? active.note.pitch + (active.missed ? 2.5 : drift) : (lastPitch.get(mic) ?? 60);
    if (active) lastPitch.set(mic, pitch);
    const voicing = active !== undefined;
    const hitNow = voicing && !active.missed;
    return {
      mic_local_ms: songMs - 45,
      song_ms: songMs,
      is_voicing: voicing,
      is_hit: hitNow,
      active_note: active
        ? {
            part_index: singersPart(mic),
            line_index: active.lineIndex,
            note_index: active.noteIndex,
            note_type: active.note.note_type,
            lyric: active.note.lyric,
            start_ms: active.note.start_ms,
            end_ms: active.note.end_ms,
            duration_ms: active.note.duration_ms,
            pitch: active.note.pitch,
          }
        : null,
      projected_pitch: pitch,
      display_pitch: pitch,
      smoothed_pitch: pitch,
      octave_offset: 0,
      raw_midi: pitch,
      filtered_midi: pitch,
      clarity: voicing ? 0.9 : 0.1,
      rms: voicing ? 0.2 : 0.01,
      glitch: null,
      credit:
        active && hitNow
          ? {
              line_index: active.lineIndex,
              note_index: active.noteIndex,
              note_start_ms: active.note.start_ms,
              from_ms: Math.max(active.note.start_ms, songMs - SAMPLE_MS),
              to_ms: Math.min(active.note.end_ms, songMs),
            }
          : null,
    };
  };

  const partByMic = new Map(singers.map((s) => [s.micNumber, s.partIndex]));
  const singersPart = (mic: number) => partByMic.get(mic) ?? 0;

  /** Rates the lines that ended since the last check, and clears ratings that have run out. */
  const updateRatings = (songMs: number) => {
    const now = performance.now();
    let ratings = base.ratings.get();
    let changed = false;
    for (const singer of singers) {
      const notes = notesByMic.get(singer.micNumber) ?? [];
      const lines = timeline.parts[singer.partIndex]?.lines ?? [];
      const from = ratedUpTo.get(singer.micNumber) ?? 0;
      let next = from;
      for (let i = from; i < lines.length && lines[i].end_ms <= songMs; i++) {
        const own = notes.filter((n) => n.lineIndex === i);
        const hits = own.filter((n) => !n.missed).length;
        const ratio = own.length ? hits / own.length : 0;
        const rating: Rating | null = ratio >= 0.9 ? 'perfect' : ratio >= 0.7 ? 'great' : ratio >= 0.4 ? 'good' : null;
        ratingId += 1;
        ratings = {
          ...ratings,
          [singer.micNumber]: { rating, untilMs: now + RATING_MS, id: ratingId, silent: hits === 0 },
        };
        changed = true;
        next = i + 1;
      }
      ratedUpTo.set(singer.micNumber, next);
    }
    for (const [mic, state] of Object.entries(ratings)) {
      if (state.rating && now > state.untilMs) {
        ratings = { ...ratings, [Number(mic)]: { ...state, rating: null } };
        changed = true;
      }
    }
    if (changed) base.ratings.set(ratings);
  };

  /** Brings the frames, position, scores and ratings up to the clock. Called when read. */
  const catchUp = () => {
    const target = clock.now();
    if (!clock.isPlaying) {
      sampledTo = target;
      return;
    }
    if (target - sampledTo > MAX_CATCH_UP_MS) sampledTo = target - MAX_CATCH_UP_MS;
    while (sampledTo + SAMPLE_MS <= target) {
      sampledTo += SAMPLE_MS;
      for (const singer of singers) {
        const frame = frameAt(singer.micNumber, sampledTo);
        inner.push(singer.micNumber, frame);
        if (frame.is_voicing) voiced.set(singer.micNumber, (voiced.get(singer.micNumber) ?? 0) + 1);
        if (frame.is_hit) hit.set(singer.micNumber, (hit.get(singer.micNumber) ?? 0) + 1);
      }
    }
    const position = Math.floor(target / 100) * 100;
    base.position.set(position);
    const step = Math.floor(target / 500);
    if (step !== lastScoreStep) {
      lastScoreStep = step;
      const scores: SingScores = {};
      for (const singer of singers) {
        const v = voiced.get(singer.micNumber) ?? 0;
        scores[singer.micNumber] = {
          score: v ? Math.round((10000 * (hit.get(singer.micNumber) ?? 0)) / v) : 0,
          combo: 0,
        };
      }
      base.scores.set(scores);
    }
    updateRatings(target);
  };

  return {
    ...base,
    frames: {
      latest() {
        catchUp();
        return inner.latest();
      },
      drain() {
        catchUp();
        return inner.drain();
      },
      push(frame, atMs) {
        inner.push(frame, atMs);
      },
      reset() {
        inner.reset();
        voiced = new Map();
        hit = new Map();
        lastPitch = new Map();
        ratedUpTo = new Map();
        lastScoreStep = -1;
      },
    },
    play() {
      clock.sync(clock.now(), true);
      sampledTo = clock.now();
      base.paused.set(false);
    },
    hold() {
      clock.sync(clock.now(), false);
      base.paused.set(true);
    },
    seek(positionMs: number) {
      clock.sync(positionMs, clock.isPlaying);
      sampledTo = positionMs;
      inner.reset();
      base.position.set(Math.floor(positionMs / 100) * 100);
    },
  };
}
