/**
 * The song position for anything drawn every display frame (highway, lyric wipe).
 *
 * Rust reports the playhead in ticks about every 40 ms, rounded to audio buffers and with some
 * jitter. Drawing straight from the ticks moves the notes in 40 ms steps. This clock moves on
 * with real time between ticks and pulls itself gently toward each tick, so the position
 * advances smoothly at whatever rate the display refreshes. A jump bigger than a tick could
 * explain (seek, resume, restart) is taken at once.
 */
export class PlaybackClock {
  private anchorMs = 0;
  private anchorAt = 0;
  private playing = false;
  private shownMs = 0;
  private shownAt = 0;

  /** Called with every playback tick and whenever the frontend moves the playhead itself. */
  sync(positionMs: number, playing: boolean, now = performance.now()): void {
    this.anchorMs = positionMs;
    this.anchorAt = now;
    if (!playing || !this.playing) {
      // Starting, stopping or a paused seek: there is nothing to blend from.
      this.shownMs = positionMs;
      this.shownAt = now;
    }
    this.playing = playing;
  }

  /** The position to draw now. Never runs backwards by less than a jump. */
  now(now = performance.now()): number {
    if (!this.playing) {
      this.shownMs = this.anchorMs;
      this.shownAt = now;
      return this.shownMs;
    }
    const expected = this.anchorMs + (now - this.anchorAt);
    const advanced = this.shownMs + (now - this.shownAt);
    const error = expected - advanced;
    if (Math.abs(error) > JUMP_MS) {
      this.shownMs = expected;
    } else {
      // Close a tenth of the gap per 16 ms: tick jitter evens out, drift can't build up.
      const pull = Math.min(1, ((now - this.shownAt) / 16) * 0.1);
      this.shownMs = Math.max(this.shownMs, advanced + error * pull);
    }
    this.shownAt = now;
    return this.shownMs;
  }

  get isPlaying(): boolean {
    return this.playing;
  }
}

/** Bigger than any tick jitter, smaller than any seek. */
const JUMP_MS = 150;
