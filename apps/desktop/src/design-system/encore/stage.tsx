import { createContext, useContext, useLayoutEffect, useState, type ReactNode } from 'react';
import { cx } from './components';

/* The Stage: the 1920×1080 design canvas, scaled to the window (taken over from the earlier design system). */

const STAGE_W = 1920;
const STAGE_H = 1080;

/**
 * When set, a Stage fills this box (in CSS pixels) instead of the window.
 * The workbench provides it to draw a screen inside a frame; the app never does.
 */
export const StageSizeContext = createContext<{ width: number; height: number } | null>(null);

export interface StageProps {
  children: ReactNode;
  /** Mirrors the in-game "Reduce motion" setting (prefers-reduced-motion is always honoured). */
  reduceMotion?: boolean;
  className?: string;
}

/**
 * The design canvas, scaled so that 1920×1080 fits the window (min(w/1920, h/1080)),
 * and grown in the longer direction to fill the window with no black bars.
 * Every screen is laid out in 1080p pixels inside this; never design for the window size. Behind it, any window
 * shape shows the stage's warm black.
 */
export function Stage({ children, reduceMotion, className }: StageProps) {
  const box = useContext(StageSizeContext);
  const boxW = box?.width;
  const boxH = box?.height;

  const measure = () => {
    const w = boxW ?? (typeof window === 'undefined' ? 0 : window.innerWidth);
    const h = boxH ?? (typeof window === 'undefined' ? 0 : window.innerHeight);
    if (!w || !h) return null;
    const scale = Math.min(w / STAGE_W, h / STAGE_H);
    return { width: w / scale, height: h / scale, scale };
  };

  const [dimensions, setDimensions] = useState(
    () => measure() ?? { width: STAGE_W, height: STAGE_H, scale: 1 }
  );

  useLayoutEffect(() => {
    const fit = () => {
      const next = measure();
      if (next) setDimensions(next);
    };
    fit();
    if (box) return;
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [boxW, boxH]);

  return (
    <div className={cx('enc-stage-frame', box && 'is-boxed')}>
      <div
        className={cx('enc-stage', reduceMotion && 'enc-reduce-motion', className)}
        style={{
          width: dimensions.width,
          height: dimensions.height,
          transform: `scale(${dimensions.scale})`,
          transformOrigin: '0 0',
        }}
      >
        {children}
      </div>
    </div>
  );
}
