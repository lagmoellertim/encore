import type { SingSong } from './singModel';

/*
 * The finale: when the song's last note has been sung, sparkles burst from each lane's now-line (where the last
 * notes end) and a few more twinkle across the stage. Pure, so its test runs on plain node; FinaleSparkles draws it.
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

export interface Sparkle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  /** Seconds before it shows (the stage's twinkles come in one after another). */
  delay: number;
  /** Seconds left, and how long it lives in all. */
  life: number;
  span: number;
  size: number;
  color: string;
  /** Where in its twinkle it starts, so the sparkles don't blink together. */
  phase: number;
}

export interface FinaleLane {
  x: number;
  y: number;
  w: number;
  h: number;
  nowX: number;
}

const GOLD = '#FFC23D';
const IVORY = '#F4EFE6';

/**
 * The sparkles of one finale: a burst from each lane's now-line, in gold, ivory and the singers' colours, and twinkles
 * scattered over the stage. `rand` is Math.random in the app, a fixed sequence in the test.
 */
export function spawnFinale(
  lanes: FinaleLane[],
  stage: { width: number; height: number },
  colors: string[],
  rand: () => number = Math.random
): Sparkle[] {
  const palette = [GOLD, GOLD, IVORY, ...colors];
  const pick = () => palette[Math.floor(rand() * palette.length)];
  const out: Sparkle[] = [];
  for (const lane of lanes) {
    const cy = lane.y + lane.h / 2;
    for (let i = 0; i < 34; i++) {
      const angle = rand() * Math.PI * 2;
      const speed = 140 + rand() * 420;
      const span = 1.1 + rand() * 0.9;
      out.push({
        x: lane.nowX,
        y: cy + (rand() - 0.5) * lane.h * 0.3,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed * 0.75,
        delay: rand() * 0.12,
        life: span,
        span,
        size: 5 + rand() * 9,
        color: pick(),
        phase: rand() * Math.PI * 2,
      });
    }
  }
  for (let i = 0; i < 42; i++) {
    const span = 0.7 + rand() * 0.8;
    out.push({
      x: stage.width * (0.04 + rand() * 0.92),
      y: stage.height * (0.06 + rand() * 0.8),
      vx: 0,
      vy: -10 - rand() * 25,
      delay: 0.15 + rand() * 1.3,
      life: span,
      span,
      size: 4 + rand() * 10,
      color: pick(),
      phase: rand() * Math.PI * 2,
    });
  }
  return out;
}

/** Moves the sparkles on by `dt` seconds: they slow down, drift up a little and fade; the spent ones are dropped. */
export function stepSparkles(sparkles: Sparkle[], dt: number): Sparkle[] {
  const drag = Math.exp(-2.6 * dt);
  const next: Sparkle[] = [];
  for (const s of sparkles) {
    if (s.delay > 0) {
      next.push({ ...s, delay: Math.max(0, s.delay - dt) });
      continue;
    }
    const life = s.life - dt;
    if (life <= 0) continue;
    next.push({ ...s, x: s.x + s.vx * dt, y: s.y + s.vy * dt, vx: s.vx * drag, vy: s.vy * drag - 18 * dt, life });
  }
  return next;
}

/** How bright a sparkle is now, 0 to 1: it comes in fast, fades out over its life and twinkles on the way. */
export function sparkleAlpha(s: Sparkle, t: number): number {
  if (s.delay > 0) return 0;
  const age = s.span - s.life;
  const fadeIn = Math.min(1, age / 0.08);
  const fadeOut = Math.min(1, s.life / (s.span * 0.6));
  const twinkle = 0.65 + 0.35 * Math.sin(t * 14 + s.phase);
  return Math.max(0, Math.min(1, fadeIn * fadeOut * twinkle));
}
