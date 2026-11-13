import { useCallback, useEffect, useRef, useState } from 'react';
import { useFramePaused } from '../../paused';

/*
 * The arrival, as results.js times it. Every value is a function of the elapsed time, so a re-render
 * never restarts it. Elapsed is Infinity when the arrival is over (or reduce motion is on).
 */

/** Rows rise 160 ms apart, each over 260 ms. */
export const STEP = 160;
export const APPEAR = 260;
/** A score counts up for 1 s, starting 160 ms after its row arrives. */
export const COUNT = 1000;
/** The highlight pops in over 320 ms. */
export const POP = 320;
/** A duet's score counts up last, over 800 ms. */
export const DUET_COUNT = 800;

const clamp = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
const ease = (x: number) => 1 - Math.pow(1 - clamp(x), 3);

export interface Motion {
  /** Row position: 0 before it arrives, 1 when it has arrived */
  appear: number;
  /** Eased count-up, 0 to 1 */
  k: number;
  /** Highlight scale: 0 hidden, 1.18 at the peak, 1 at rest */
  pop: number;
  /** The count has ended */
  done: boolean;
  /** Time since the highlight could pop, in ms (negative before it may) */
  tp: number;
}

/** A row at `idx` of `total`, in rank order. Rows arrive last place first. */
export function motionAt(elapsed: number, idx: number, total: number): Motion {
  if (!Number.isFinite(elapsed)) return { appear: 1, k: 1, pop: 1, done: true, tp: Infinity };
  const tA = elapsed - (total - 1 - idx) * STEP;
  const tC = tA - 160;
  const tP = tC - COUNT;
  const count = clamp(tC / COUNT);
  const pk = clamp(tP / POP);
  const pop = tP < 0 ? 0 : pk < 0.6 ? 1.18 * (pk / 0.6) : 1.18 - 0.18 * ((pk - 0.6) / 0.4);
  return { appear: ease(tA / APPEAR), k: ease(count), pop, done: count >= 1, tp: tP };
}

/** The duet score's eased count-up, 0 to 1. */
export function duetProgress(elapsed: number, total: number): number {
  if (!Number.isFinite(elapsed)) return 1;
  return ease((elapsed - ((total - 1) * STEP + 160 + COUNT)) / DUET_COUNT);
}

export function totalTime(total: number, duet: boolean): number {
  return (total - 1) * STEP + 160 + COUNT + POP + (duet ? DUET_COUNT : 0) + 100;
}

/**
 * The elapsed time of the arrival. `frozenMs` above zero holds it at that moment (the arrival
 * knob). `replay` restarts it whenever it changes. `finish` ends it at once.
 */
export function useArrival(total: number, duet: boolean, frozenMs: number, replay: number, reduce: boolean) {
  // A canvas frame is a still, so the arrival is over there, as with reduce motion.
  const paused = useFramePaused();
  const still = reduce || paused;
  const [elapsed, setElapsed] = useState<number>(() => (still ? Infinity : frozenMs > 0 ? frozenMs : 0));
  const stopRef = useRef<() => void>(() => {});

  useEffect(() => {
    stopRef.current = () => setElapsed(Infinity);
    if (still) {
      setElapsed(Infinity);
      return;
    }
    if (frozenMs > 0) {
      setElapsed(frozenMs);
      return;
    }
    let frame = 0;
    const start = performance.now();
    const end = totalTime(total, duet);
    const stop = () => {
      cancelAnimationFrame(frame);
      setElapsed(Infinity);
    };
    stopRef.current = stop;
    setElapsed(0);
    const tick = () => {
      const now = performance.now() - start;
      if (now > end) {
        setElapsed(Infinity);
        return;
      }
      setElapsed(now);
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [total, duet, frozenMs, replay, still]);

  const finish = useCallback(() => stopRef.current(), []);
  return { elapsed, finish };
}
