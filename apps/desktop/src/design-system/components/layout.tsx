import { useLayoutEffect, useState, type ReactNode } from 'react';
import { cx } from '../lib';
import { IconButton } from './actions';
import { HintBar, type Hint } from './input';

const STAGE_W = 1920;
const STAGE_H = 1080;

export interface StageProps {
  children: ReactNode;
  /** Mirrors the in-game "Reduce motion" setting (prefers-reduced-motion is always honoured). */
  reduceMotion?: boolean;
  className?: string;
}

/**
 * The 1920×1080 design canvas, scaled uniformly to fit the window (letterboxed on stage color).
 * Every After Hours screen is laid out in 1080p pixels inside this; never design for the window size.
 */
export function Stage({ children, reduceMotion, className }: StageProps) {
  const [scale, setScale] = useState(1);
  useLayoutEffect(() => {
    const fit = () => setScale(Math.min(window.innerWidth / STAGE_W, window.innerHeight / STAGE_H));
    fit();
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
  }, []);
  return (
    <div className="ah-stage-frame">
      <div
        className={cx('ah-root', 'ah-stage', reduceMotion && 'ah-reduce-motion', className)}
        style={{ width: STAGE_W, height: STAGE_H, transform: `translate(-50%, -50%) scale(${scale})` }}
      >
        {children}
      </div>
    </div>
  );
}

export interface ScreenProps {
  /** Screen heading (title-l), one per screen. Sentence case: "Choose a song". */
  title: ReactNode;
  /** Muted text next to the title, e.g. the song count. */
  count?: ReactNode;
  /** Shows the back button. B / Esc / right-click must call the same handler. */
  onBack?: () => void;
  backFocused?: boolean;
  /** Right side of the header: search pill, PartyStatus, … */
  status?: ReactNode;
  /** Required: what each input does on this screen. */
  hints: Hint[];
  hintEnd?: ReactNode;
  children: ReactNode;
  className?: string;
}

/**
 * Standard screen anatomy at 1080p, inside the TV-safe margins:
 * header (88px: back, title, status) → 32px → content → hint bar pinned to the bottom.
 */
export function Screen({ title, count, onBack, backFocused, status, hints, hintEnd, children, className }: ScreenProps) {
  return (
    <div className={cx('ah-screen', className)}>
      <header className="ah-screen-header">
        {onBack ? <IconButton icon="back" label="Back" size="m" onClick={onBack} focused={backFocused} /> : null}
        <h1 className="ah-text-title-l ah-screen-title">
          {title}
          {count != null ? <span className="ah-screen-count">{count}</span> : null}
        </h1>
        {status ? <div className="ah-screen-status">{status}</div> : null}
      </header>
      <main className="ah-screen-body">{children}</main>
      <HintBar hints={hints}>{hintEnd}</HintBar>
    </div>
  );
}
