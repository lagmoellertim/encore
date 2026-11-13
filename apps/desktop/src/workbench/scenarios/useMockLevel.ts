import { useEffect, useState } from 'react';
import type { Mic } from '../../ipc/bindings';
import { useFramePaused } from '../paused';

/** Level for one mic at time `seconds`, 0 to 1. Each mic has its own rate and phase, so the meters don't move in step. */
export function mockLevelAt(micNumber: number, seconds: number): number {
  const wave =
    0.5 +
    0.28 * Math.sin(seconds * (1.1 + micNumber * 0.23) + micNumber * 1.7) +
    0.12 * Math.sin(seconds * (3.7 + micNumber * 0.31) + micNumber * 0.4);
  return Math.min(1, Math.max(0, wave));
}

/** Frame interval for the meters: smooth enough to read, light enough for a full frame of re-renders. */
const TICK_MS = 50;

/**
 * Animated mic levels by mic number, for meters in focus mode. Disconnected mics stay at zero.
 * With reduceMotion, or inside a canvas frame, the levels hold still at their time-zero value, so the canvas gets no movement.
 */
export function useMockLevel(micList: Pick<Mic, 'number' | 'connected'>[], reduceMotion = false): Record<number, number> {
  const key = micList.map((m) => `${m.number}:${m.connected ? 1 : 0}`).join(',');
  // A canvas frame is a still: its meters hold like reduce motion.
  const paused = useFramePaused();
  const still = reduceMotion || paused;

  const [levels, setLevels] = useState<Record<number, number>>(() => sampleLevels(micList, 0));

  useEffect(() => {
    if (still) {
      setLevels(sampleLevels(micList, 0));
      return;
    }
    const start = Date.now();
    const timer = window.setInterval(() => {
      setLevels(sampleLevels(micList, (Date.now() - start) / 1000));
    }, TICK_MS);
    return () => window.clearInterval(timer);
    // The list is identified by `key`: a new array with the same mics keeps the same timer.
  }, [key, still]);

  return levels;
}

function sampleLevels(micList: Pick<Mic, 'number' | 'connected'>[], seconds: number): Record<number, number> {
  const out: Record<number, number> = {};
  for (const mic of micList) out[mic.number] = mic.connected ? mockLevelAt(mic.number, seconds) : 0;
  return out;
}
