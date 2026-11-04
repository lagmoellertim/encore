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
  /**
   * Header variant:
   * - 'full': TabBar left, status right
   * - 'reduced': Back button + song title / artist left, status right
   * - 'none': No header and no hint bar (in-song gameplay)
   * Defaults to 'full' if `tabs` is passed, 'reduced' if `artist` is passed, or standard heading.
   */
  variant?: 'full' | 'reduced' | 'none';
  /** Slot for TabBar on full header variants */
  tabs?: ReactNode;
  /** Screen heading (title-l), or song title in reduced header */
  title?: ReactNode;
  /** Secondary artist name in reduced header: "Song title — Artist" */
  artist?: ReactNode;
  /** Muted text next to the title, e.g. the song count. */
  count?: ReactNode;
  /** Shows the back button. B / Esc / right-click must call the same handler. */
  onBack?: () => void;
  backFocused?: boolean;
  /** Right side of the header: MicStrip, PartyStatus, … */
  status?: ReactNode;
  /** What each input does on this screen. Suppressed on variant === 'none'. */
  hints?: Hint[];
  hintEnd?: ReactNode;
  children: ReactNode;
  className?: string;
}

/**
 * Standard screen anatomy at 1080p, inside the TV-safe margins:
 * header (88px: back, title/tabs, status) → 32px → content → hint bar pinned to the bottom.
 */
export function Screen({
  variant,
  tabs,
  title,
  artist,
  count,
  onBack,
  backFocused,
  status,
  hints = [],
  hintEnd,
  children,
  className,
}: ScreenProps) {
  // Infer variant if not explicitly provided
  const resolvedVariant: 'full' | 'reduced' | 'none' | 'custom' =
    variant ?? (tabs ? 'full' : onBack && artist ? 'reduced' : 'custom');

  if (resolvedVariant === 'none') {
    return (
      <div className={cx('ah-screen', className)}>
        <main className="ah-screen-body">{children}</main>
      </div>
    );
  }

  const renderHeader = () => {
    if (resolvedVariant === 'full' || tabs) {
      return (
        <header className="ah-screen-header">
          <div className="ah-screen-tabs">{tabs}</div>
          <div style={{ flex: 1 }} />
          {status ? <div className="ah-screen-status">{status}</div> : null}
        </header>
      );
    }

    if (resolvedVariant === 'reduced') {
      return (
        <header className="ah-screen-header">
          {onBack ? (
            <IconButton icon="back" label="Back" size="m" onClick={onBack} focused={backFocused} />
          ) : null}
          <h1 className="ah-text-title-l ah-screen-title truncate max-w-[1100px]">
            {title}
            {artist ? <span className="ah-screen-artist">— {artist}</span> : null}
          </h1>
          <div style={{ flex: 1 }} />
          {status ? <div className="ah-screen-status">{status}</div> : null}
        </header>
      );
    }

    // Default / custom heading variant
    return (
      <header className="ah-screen-header">
        {onBack ? (
          <IconButton icon="back" label="Back" size="m" onClick={onBack} focused={backFocused} />
        ) : null}
        <h1 className="ah-text-title-l ah-screen-title">
          {title}
          {count != null ? <span className="ah-screen-count">{count}</span> : null}
        </h1>
        {status ? <div className="ah-screen-status">{status}</div> : null}
      </header>
    );
  };

  return (
    <div className={cx('ah-screen', className)}>
      {renderHeader()}
      <main className="ah-screen-body">{children}</main>
      {hints && hints.length > 0 ? <HintBar hints={hints}>{hintEnd}</HintBar> : null}
    </div>
  );
}
