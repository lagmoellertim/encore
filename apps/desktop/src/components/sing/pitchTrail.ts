/**
 * The fading line behind a singer's pitch marker.
 *
 * Pitch readings come from Rust every ~10.7 ms of song time but reach the webview unevenly
 * (0–16 ms apart, sometimes two at once). Each point is therefore placed at its reading's own
 * song time, shifted onto the drawing clock by a smoothed offset, instead of at the moment it
 * happened to be drawn. Placing points at draw time, and re-adding the latest reading on every
 * drawn frame, turned that jitter into a staircase.
 */

/** Seconds of trail kept behind the marker. */
export const TRAIL_SECONDS = 0.55;
/** A longer pause between two voiced readings breaks the line. */
export const TRAIL_GAP_SECONDS = 0.1;
/**
 * The clock offset is the smallest "drawing clock minus reading time" seen over this many
 * seconds of readings: the readings that arrived fastest. A reading that is drained late (at
 * song start, or after the window was hidden) only ever measures a larger offset, so it cannot
 * push the trail ahead of the marker.
 */
const OFFSET_WINDOW_SECONDS = 0.5;
/** How far the offset moves towards a new window minimum per reading, so it never steps. */
const OFFSET_EASING = 0.05;
/** Further off than this, the offset jumps instead of easing (a resync, not jitter). */
const OFFSET_SNAP_SECONDS = 0.05;

export interface TrailReading {
  /** Song position of the reading, in ms. */
  song_ms: number;
  is_voicing: boolean;
  display_pitch: number;
}

export interface TrailPoint {
  /** Position on the drawing clock, in seconds. */
  t: number;
  p: number;
}

export class PitchTrail {
  private points: TrailPoint[] = [];
  /** Drawing clock minus reading clock, in seconds. */
  private offset: number | null = null;
  /** Recent [reading time in s, measured offset] pairs, oldest first. */
  private measured: Array<[number, number]> = [];
  private lastSongMs = -Infinity;

  /** Adds readings that arrived since the last drawn frame. `nowSec` is the drawing clock. */
  add(readings: readonly TrailReading[], nowSec: number): void {
    const fresh = readings.filter((r) => {
      if (r.song_ms <= this.lastSongMs) return false; // duplicate or out of order
      this.lastSongMs = r.song_ms;
      return true;
    });
    if (fresh.length) {
      // One offset per batch, so readings drained together keep their spacing.
      for (const r of fresh) this.measured.push([r.song_ms / 1000, nowSec - r.song_ms / 1000]);
      const newest = this.lastSongMs / 1000;
      while (this.measured[0][0] < newest - OFFSET_WINDOW_SECONDS) this.measured.shift();
      const target = Math.min(...this.measured.map(([, m]) => m));
      if (this.offset === null || Math.abs(target - this.offset) > OFFSET_SNAP_SECONDS) {
        this.offset = target;
      } else {
        this.offset += (target - this.offset) * (1 - (1 - OFFSET_EASING) ** fresh.length);
      }
      for (const r of fresh) {
        // Never ahead of the drawing clock, where the marker is.
        if (r.is_voicing) this.points.push({ t: Math.min(r.song_ms / 1000 + this.offset, nowSec), p: r.display_pitch });
      }
    }
    const oldest = nowSec - TRAIL_SECONDS;
    let drop = 0;
    while (drop < this.points.length && this.points[drop].t < oldest) drop++;
    if (drop) this.points.splice(0, drop);
  }

  /** Unbroken stretches of the trail, oldest first. */
  runs(): TrailPoint[][] {
    const runs: TrailPoint[][] = [];
    let run: TrailPoint[] = [];
    for (const pt of this.points) {
      if (run.length && pt.t - run[run.length - 1].t > TRAIL_GAP_SECONDS) {
        runs.push(run);
        run = [];
      }
      run.push(pt);
    }
    if (run.length) runs.push(run);
    return runs;
  }

  clear(): void {
    this.points = [];
    this.offset = null;
    this.measured = [];
    this.lastSongMs = -Infinity;
  }
}

/** `#rgb` or `#rrggbb` with an alpha, as `rgba(...)`. Other colours are returned unchanged. */
export function withAlpha(color: string, alpha: number): string {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color);
  if (!m) return color;
  const hex = m[1].length === 3 ? [...m[1]].map((c) => c + c).join('') : m[1];
  const n = parseInt(hex, 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${alpha})`;
}

/**
 * Traces `pts` as one smooth path: a quadratic curve through the midpoints between points,
 * using each point as the control. One path means one stroke, so a semi-transparent line is
 * painted once everywhere instead of darkening where separate segments overlap.
 */
export function traceSmooth(
  ctx: Pick<CanvasRenderingContext2D, 'moveTo' | 'lineTo' | 'quadraticCurveTo'>,
  pts: readonly { x: number; y: number }[]
): void {
  if (pts.length === 0) return;
  ctx.moveTo(pts[0].x, pts[0].y);
  if (pts.length === 1) {
    ctx.lineTo(pts[0].x, pts[0].y);
    return;
  }
  for (let i = 1; i < pts.length - 1; i++) {
    const mx = (pts[i].x + pts[i + 1].x) / 2;
    const my = (pts[i].y + pts[i + 1].y) / 2;
    ctx.quadraticCurveTo(pts[i].x, pts[i].y, mx, my);
  }
  const last = pts[pts.length - 1];
  ctx.lineTo(last.x, last.y);
}
