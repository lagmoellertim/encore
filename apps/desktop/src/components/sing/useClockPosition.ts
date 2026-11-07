import { useEffect, useState } from 'react';
import type { PlaybackClock } from './playbackClock';

/**
 * The clock's position as state, updated once per display frame, so only the component that
 * calls this re-renders that often. A hidden window runs no animation frames, so it falls back
 * to 30 updates a second there (tests run hidden).
 */
export function useClockPosition(clock: PlaybackClock): number {
  const [pos, setPos] = useState(() => clock.now());

  useEffect(() => {
    let frame: number | null = null;
    let timer: ReturnType<typeof setInterval> | null = null;
    const update = () => setPos(clock.now());
    const loop = () => {
      update();
      frame = requestAnimationFrame(loop);
    };
    const start = () => {
      if (frame != null) cancelAnimationFrame(frame);
      if (timer != null) clearInterval(timer);
      frame = null;
      timer = null;
      if (document.hidden) timer = setInterval(update, 33);
      else frame = requestAnimationFrame(loop);
    };
    start();
    document.addEventListener('visibilitychange', start);
    return () => {
      if (frame != null) cancelAnimationFrame(frame);
      if (timer != null) clearInterval(timer);
      document.removeEventListener('visibilitychange', start);
    };
  }, [clock]);

  return pos;
}
