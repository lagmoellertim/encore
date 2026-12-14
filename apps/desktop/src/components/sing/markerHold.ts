/**
 * Keeps a singer's pitch marker steady through short pitch dropouts.
 *
 * On a held note the detector loses the pitch for a hop or a few now and then: a consonant, a
 * syllable change, or a sharp dip in the mic signal (a wireless receiver hiding a lost packet).
 * Drawn as they come, those hops dim the marker, take it off the note's centre and drop its
 * glow for a frame or two, so it flickers. Within `MARKER_HOLD_MS` of song time after the last
 * voiced reading, the marker shows that reading instead. Display only: the score never sees it.
 */

/** Dropouts up to this long, in ms of song time, keep the marker as it was (issue #53). */
export const MARKER_HOLD_MS = 80;

export interface HoldReading {
  /** Song position of the reading, in ms. */
  song_ms: number;
  is_voicing: boolean;
}

export class MarkerHold<F extends HoldReading> {
  private lastVoiced = new Map<number, F>();

  /** Every new reading of one mic, oldest first. */
  add(micNumber: number, readings: F[]): void {
    for (const r of readings) {
      if (r.is_voicing) this.lastVoiced.set(micNumber, r);
    }
  }

  /** The reading to draw for a mic: its latest, or its last voiced one during a short dropout. */
  shown(micNumber: number, latest: F | undefined): F | undefined {
    if (!latest || latest.is_voicing) return latest;
    const voiced = this.lastVoiced.get(micNumber);
    if (!voiced) return latest;
    const gap = latest.song_ms - voiced.song_ms;
    return gap >= 0 && gap <= MARKER_HOLD_MS ? voiced : latest;
  }

  /** Forget every reading (after a seek or restart). */
  clear(): void {
    this.lastVoiced.clear();
  }
}
