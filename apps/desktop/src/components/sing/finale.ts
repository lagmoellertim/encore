import type { SingSong } from './singModel';

/*
 * The finale: when the song's last note has been sung, a few sparkles fly out from each lane's now-line (where the
 * last notes end). Pure, so its test runs on plain node; FinaleSparkles draws them as a CSS animation.
 */

/** Where the song's last note ends, in song time; null for a song without notes. */
export function lastNoteEnd(song: SingSong): number | null {
  let end: number | null = null;
  for (const p of song.parts)
    for (const l of p.lines) if (l.notes.length > 0 && (end === null || l.end_ms > end)) end = l.end_ms;
  return end;
}

/** A step of playback longer than this is a seek, not singing: seeking past the end shows no sparkles. */
const MAX_STEP_MS = 1500;

/** Playback just went past the last note while playing (not by a seek, not backwards). */
export function crossedFinale(prevMs: number, nowMs: number, endMs: number | null): boolean {
  return endMs !== null && prevMs < endMs && nowMs >= endMs && nowMs - prevMs < MAX_STEP_MS;
}

/**
 * One sparkle. A `fly` star flies out from the now-line by (dx, dy); a `twinkle` pops in and out where it is; a
 * `flash` is the soft glow at the now-line as the burst starts. Delay and duration in seconds, size in px.
 */
export interface Spark {
  kind: 'fly' | 'twinkle' | 'flash';
  x: number;
  y: number;
  dx: number;
  dy: number;
  delay: number;
  duration: number;
  size: number;
  color: string;
}

export interface FinaleLane {
  x: number;
  y: number;
  w: number;
  h: number;
  nowX: number;
}

/** How long the lane panel stays lit after the finale starts. */
export const GLOW_MS = 1600;
const GLOW_RISE_MS = 150;
const GLOW_HOLD_MS = 500;

/**
 * How lit the lane panel is (0 to 1), `ms` after the finale started: up in 150 ms, held to half a second, then eased
 * back out by GLOW_MS. Zero before and after.
 */
export function finaleGlow(ms: number): number {
  if (!(ms >= 0) || ms >= GLOW_MS) return 0;
  if (ms < GLOW_RISE_MS) return 1 - (1 - ms / GLOW_RISE_MS) ** 2;
  if (ms < GLOW_HOLD_MS) return 1;
  const t = (ms - GLOW_HOLD_MS) / (GLOW_MS - GLOW_HOLD_MS);
  return 1 - t * t * (3 - 2 * t);
}

/** Stars per lane in the burst and in the second wave, twinkles in all, and at most this many lanes sparkle. */
export const BURST_PER_LANE = 20;
export const WAVE_PER_LANE = 10;
export const TWINKLES = 24;
const MAX_LANES = 3;
/** The last sparkle is over by then (s): the latest twinkle's delay plus its duration. */
export const FINALE_SECONDS = 2;

const GOLD = '#FFC23D';
const IVORY = '#F4EFE6';

/**
 * The sparkles of one finale, at most ~115 small elements: for each lane a flash and a burst of stars round its
 * now-line, a smaller second wave a moment later, and twinkles over the lanes for a second after. In gold, ivory and
 * the singers' colours. `rand` is Math.random in the app, a fixed sequence in the test.
 */
export function spawnFinale(lanes: FinaleLane[], colors: string[], rand: () => number = Math.random): Spark[] {
  const palette = [GOLD, GOLD, IVORY, IVORY, ...colors];
  const pick = () => palette[Math.floor(rand() * palette.length)];
  const ms = (s: number) => Math.round(s * 1000) / 1000;
  const shown = lanes.slice(0, MAX_LANES);
  const out: Spark[] = [];
  const ring = (lane: FinaleLane, count: number, reach: [number, number], size: [number, number], at: number) => {
    const y = lane.y + lane.h / 2;
    for (let i = 0; i < count; i++) {
      const angle = ((i + rand() * 0.7) / count) * Math.PI * 2;
      const r = reach[0] + rand() * (reach[1] - reach[0]);
      out.push({
        kind: 'fly',
        x: lane.nowX,
        y,
        dx: Math.round(Math.cos(angle) * r),
        dy: Math.round(Math.sin(angle) * r * 0.7),
        delay: ms(at + rand() * 0.12),
        duration: ms(0.85 + rand() * 0.35),
        size: Math.round(size[0] + rand() * (size[1] - size[0])),
        color: pick(),
      });
    }
  };
  for (const lane of shown) {
    out.push({
      kind: 'flash',
      x: lane.nowX,
      y: lane.y + lane.h / 2,
      dx: 0,
      dy: 0,
      delay: 0,
      duration: 0.6,
      size: Math.round(Math.min(260, lane.h * 0.9)),
      color: GOLD,
    });
    ring(lane, BURST_PER_LANE, [110, 330], [12, 28], 0);
    ring(lane, WAVE_PER_LANE, [50, 160], [8, 16], 0.25);
  }
  if (shown.length) {
    for (let i = 0; i < TWINKLES; i++) {
      const lane = shown[i % shown.length];
      out.push({
        kind: 'twinkle',
        x: Math.round(lane.x + lane.w * (0.05 + rand() * 0.9)),
        y: Math.round(lane.y + lane.h * (0.1 + rand() * 0.8)),
        dx: 0,
        dy: 0,
        delay: ms(0.1 + rand() * 1.0),
        duration: ms(0.6 + rand() * 0.3),
        size: Math.round(10 + rand() * 18),
        color: pick(),
      });
    }
  }
  return out;
}
