import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Source } from '../../lib/source';

/*
 * The song card's preview lane: the song's notes for the preview, scrolling right to
 * left past a fixed playhead in time with the preview audio. Notes left of the playhead are ink and the ones ahead
 * faint, so a note fills in as it crosses (two copies of the notes, each clipped to its side of the playhead).
 *
 * The position comes from the container a few times a second; between updates the lane runs on from the last one,
 * so it moves smoothly. While the preview isn't playing (the rest, fast scrolling, after it ends) and with reduce
 * motion, the lane holds still with the playhead at the preview's start.
 */

export interface LaneNote {
  start_ms: number;
  end_ms: number;
  /** MIDI note number. */
  pitch: number;
}

/** Seconds of melody across the lane, and where the playhead sits. */
const WINDOW_MS = 10000;
const PLAYHEAD = 0.36;
const HEIGHT = 52;
const BAR = 7;
/** The pitch scale fits the notes from a window before the preview's start to this far after it. */
const FIT_MS = 40000;
/** The lane draws only the notes of one stretch at a time (plus a window either side), and moves on to the next
 * stretch as the preview reaches it, so a long song never puts hundreds of notes on the card. */
const STRETCH_MS = 20000;
/** A position update this close to where the lane already is doesn't move it, so the lane never stutters. */
const DRIFT_MS = 120;

function pitchRange(notes: LaneNote[], from: number, to: number): [number, number] {
  let lo = Infinity;
  let hi = -Infinity;
  for (const n of notes)
    if (n.end_ms > from && n.start_ms < to) {
      lo = Math.min(lo, n.pitch);
      hi = Math.max(hi, n.pitch);
    }
  if (!Number.isFinite(lo)) return [58, 66];
  // A narrow phrase stays in the middle instead of filling the lane.
  const pad = Math.max(0, 8 - (hi - lo)) / 2;
  return [lo - pad, hi + pad];
}

export function PreviewLane({
  notes,
  startMs,
  position,
  playing,
  still,
}: {
  /** The focused song's notes (Part A), or null while they load or for a broken song: an empty lane. */
  notes: LaneNote[] | null;
  /** Where the preview starts, in song time. */
  startMs: number;
  /** The preview's position in song time. */
  position?: Source<number>;
  playing: boolean;
  /** Reduce motion or a still frame. */
  still: boolean;
}) {
  const laneRef = useRef<HTMLDivElement>(null);
  const pastRef = useRef<HTMLDivElement>(null);
  const aheadRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [stretch, setStretch] = useState(0);
  const stretchRef = useRef(0);

  useLayoutEffect(() => {
    const el = laneRef.current;
    if (!el) return;
    setWidth(el.offsetWidth);
    const ro = new ResizeObserver(() => setWidth(el.offsetWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const pxPerMs = width / WINDOW_MS;
  const playheadPx = width * PLAYHEAD;

  const range = useMemo(
    () => (notes ? pitchRange(notes, startMs - WINDOW_MS, startMs + FIT_MS) : null),
    [notes, startMs]
  );

  const bars = useMemo(() => {
    if (!notes || !range || !width) return null;
    const [lo, hi] = range;
    const usable = HEIGHT - BAR - 12;
    const from = startMs + stretch * STRETCH_MS - WINDOW_MS;
    const to = startMs + (stretch + 1) * STRETCH_MS + WINDOW_MS;
    return notes
      .filter((n) => n.end_ms > from && n.start_ms < to)
      .map((n) => {
        const p = Math.max(lo, Math.min(hi, n.pitch));
        return (
          <i
            key={n.start_ms}
            style={{
              left: (n.start_ms - startMs) * pxPerMs,
              width: Math.max(4, (n.end_ms - n.start_ms) * pxPerMs),
              top: 6 + (1 - (p - lo) / (hi - lo)) * usable,
            }}
          />
        );
      });
  }, [notes, range, startMs, stretch, width, pxPerMs]);

  useEffect(() => {
    const showStretch = (ms: number) => {
      const next = Math.max(0, Math.floor((ms - startMs) / STRETCH_MS));
      if (next !== stretchRef.current) {
        stretchRef.current = next;
        setStretch(next);
      }
    };
    const place = (ms: number) => {
      showStretch(ms);
      const t = `translate3d(${playheadPx - (ms - startMs) * pxPerMs}px, 0, 0)`;
      if (pastRef.current) pastRef.current.style.transform = t;
      if (aheadRef.current) aheadRef.current.style.transform = t;
    };
    if (!playing || still || !position || !width) {
      place(startMs);
      return;
    }
    let anchor = { ms: position.get(), at: performance.now() };
    const unsubscribe = position.subscribe(() => {
      const now = performance.now();
      const next = position.get();
      const shown = anchor.ms + (now - anchor.at);
      if (Math.abs(next - shown) > DRIFT_MS) anchor = { ms: next, at: now };
    });
    let raf = 0;
    const tick = (now: number) => {
      place(anchor.ms + (now - anchor.at));
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      unsubscribe();
    };
  }, [playing, still, position, startMs, width, pxPerMs, playheadPx]);

  const pct = PLAYHEAD * 100;
  return (
    <div ref={laneRef} className="encl-lane" aria-hidden="true">
      <div className="encl-lane-layer is-ahead" style={{ clipPath: `inset(0 0 0 ${pct}%)` }}>
        <div ref={aheadRef} className="encl-lane-track">
          {bars}
        </div>
      </div>
      <div className="encl-lane-layer" style={{ clipPath: `inset(0 ${100 - pct}% 0 0)` }}>
        <div ref={pastRef} className="encl-lane-track">
          {bars}
        </div>
      </div>
      <div className="encl-playhead" style={{ left: `${pct}%` }} />
    </div>
  );
}
