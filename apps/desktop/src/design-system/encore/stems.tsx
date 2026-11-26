import { useState, type ReactNode } from 'react';
import { useAction } from '../../input';
import { clamp } from '../lib';
import { cx } from './components';
import { Icon, type IconName } from './icons';
import { Button, Notice, Overlay } from './kit';
import './stems.css';

/*
 * Encore's parts for vocal splitting: FitMeter, ModelChip,
 * SplitStatus, SuggestionDialog, TimePill and ActionPill.
 */

export type FitLevel = 'fast' | 'ok' | 'slow' | 'very-slow';

export interface FitInfo {
  level: FitLevel;
  /** Number of lit steps out of 4 (4, 3, 2, 1). */
  steps: 1 | 2 | 3 | 4;
  /** User-facing word for how well a model runs on this computer. */
  word: string;
  /** Lowercase explanation fragment for dialogs and help text. */
  meaning: string;
}

/** How a measured speed (× real time) maps to a word and four-step meter. */
export function stemFit(speed: number): FitInfo {
  if (speed >= 1.3)
    return { level: 'fast', steps: 4, word: 'Runs great', meaning: 'keeps up while you sing, with room to spare' };
  if (speed >= 1.0) return { level: 'ok', steps: 3, word: 'Runs well', meaning: 'usually keeps up while you sing' };
  if (speed >= 0.5)
    return {
      level: 'slow',
      steps: 2,
      word: 'Ahead of time only',
      meaning: 'too slow to split while you sing, fine ahead of time',
    };
  return {
    level: 'very-slow',
    steps: 1,
    word: 'Struggles here',
    meaning: 'splits ahead of time, but very slowly; a lighter model is much faster here',
  };
}

const sentence = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);

/** Four-step level meter with its word for how well a model runs on this computer. */
export function FitMeter({ speed, className }: { speed: number; className?: string }) {
  const f = stemFit(speed);
  return (
    <span className={cx('enck-fit', `is-${f.level}`, className)} data-fit={f.level} data-steps={f.steps}>
      <span className="enck-fit-bars" aria-hidden="true">
        {[0, 1, 2, 3].map((i) => (
          <i key={i} className={i < f.steps ? 'is-on' : undefined} />
        ))}
      </span>
      {f.word}
    </span>
  );
}

export interface ModelChipProps {
  icon: IconName;
  text?: ReactNode;
  children?: ReactNode;
  className?: string;
}

/** Subtitle-sized chip with a 16 px icon (e.g. model quality, computer needs). */
export function ModelChip({ icon, text, children, className }: ModelChipProps) {
  return (
    <span className={cx('enck-model-chip', className)}>
      <Icon name={icon} size={16} strokeWidth={2.6} />
      {text ?? children}
    </span>
  );
}

export interface SplitStatusProps {
  icon: IconName;
  /** Main status text (may include <b> for emphasis). */
  text: ReactNode;
  /** Progress fraction 0–1; when set, shows the bar, percentage and active icon tone. */
  progress?: number;
  /** Library count shown on the right, e.g. "126 of 312 songs have a guide vocal". */
  libraryCount?: ReactNode;
  /** Override active icon tone (defaults to `progress !== undefined`). */
  running?: boolean;
  className?: string;
}

/** Status line for vocal splitting: icon, text, optional progress bar + percentage, and optional library count. */
export function SplitStatus({ icon, text, progress, libraryCount, running, className }: SplitStatusProps) {
  const hasProgress = progress !== undefined;
  const pct = hasProgress ? clamp(progress, 0, 1) : 0;
  const isRunning = running ?? hasProgress;
  return (
    <div className={cx('enck-split-status', isRunning && 'is-running', className)} role="status">
      <span className="enck-split-status-icon" aria-hidden="true">
        <Icon name={icon} size={22} />
      </span>
      <span className="enck-split-status-main">{text}</span>
      {hasProgress ? (
        <>
          <span className="enck-split-bar" aria-hidden="true">
            <i style={{ width: `${Math.max(2, pct * 100)}%` }} />
          </span>
          <b className="enck-split-pct">{Math.round(pct * 100)}%</b>
        </>
      ) : null}
      {libraryCount ? <span className="enck-split-library">{libraryCount}</span> : null}
    </div>
  );
}

export interface SuggestionChange {
  label: string;
  from: string;
  to: string;
  why?: string;
}

export interface SuggestionDialogProps {
  title: string;
  /** Measured speed (renders FitMeter + its explanation) or an object with a custom note. */
  rating?: number | { speed: number; note?: ReactNode };
  lines: ReactNode[];
  changes?: SuggestionChange[];
  changesHeading?: string;
  notice?: ReactNode;
  primaryLabel: string;
  secondaryLabel: string;
  /** Which button starts focused (default 'primary'; use 'secondary' for "Split N songs again?"). */
  initialFocus?: 'primary' | 'secondary';
  scope?: string;
  onPrimary: () => void;
  onSecondary: () => void;
  className?: string;
}

/** Two-way suggestion dialog on an Overlay: title, optional rating line, lines, suggested changes, optional notice, two buttons. */
export function SuggestionDialog({ title, scope = 'suggestion-dialog', onSecondary, ...rest }: SuggestionDialogProps) {
  return (
    <Overlay title={title} scope={scope} onClose={onSecondary}>
      <SuggestionDialogInner title={title} scope={scope} onSecondary={onSecondary} {...rest} />
    </Overlay>
  );
}

function SuggestionDialogInner({
  title,
  rating,
  lines,
  changes,
  changesHeading = 'Suggested change',
  notice,
  primaryLabel,
  secondaryLabel,
  initialFocus = 'primary',
  scope,
  onPrimary,
  onSecondary,
  className,
}: Omit<SuggestionDialogProps, 'scope'> & { scope: string }) {
  const [on, setOn] = useState<'primary' | 'secondary'>(initialFocus);
  useAction(
    'move',
    (dir) => {
      if (dir === 'left' || dir === 'up') setOn('primary');
      else if (dir === 'right' || dir === 'down') setOn('secondary');
    },
    { scope }
  );
  useAction('confirm', () => (on === 'primary' ? onPrimary() : onSecondary()), { scope });

  const ratingSpeed = typeof rating === 'number' ? rating : rating?.speed;
  const ratingNote =
    typeof rating === 'number'
      ? sentence(stemFit(rating).meaning)
      : rating
        ? (rating.note ?? sentence(stemFit(rating.speed).meaning))
        : undefined;

  return (
    <div className={cx('enck-dialog enck-suggestion', className)}>
      <h2 className="enck-suggestion-title">{title}</h2>
      {ratingSpeed !== undefined ? (
        <div className="enck-suggestion-rating">
          <FitMeter speed={ratingSpeed} />
          <span>{ratingNote}</span>
        </div>
      ) : null}
      {lines.map((line, i) => (
        <p key={i} className="enck-suggestion-line">
          {line}
        </p>
      ))}
      {changes && changes.length > 0 ? (
        <>
          <div className="enck-overline">{changesHeading}</div>
          <dl className="enck-suggestion-changes">
            {changes.map((g) => (
              <div key={g.label}>
                <dt>
                  {g.label}
                  {g.why ? <span className="enck-suggestion-why">{g.why}</span> : null}
                </dt>
                <dd>
                  <span className="enck-suggestion-from">{g.from}</span> <Icon name="forward" size={18} /> {g.to}
                </dd>
              </div>
            ))}
          </dl>
        </>
      ) : null}
      {notice ? (
        <Notice tone="info" className="enck-suggestion-notice">
          {notice}
        </Notice>
      ) : null}
      <div className="enck-dialog-actions">
        <Button variant="primary" focused={on === 'primary'} onClick={onPrimary} onMouseEnter={() => setOn('primary')}>
          {primaryLabel}
        </Button>
        <Button
          variant="secondary"
          focused={on === 'secondary'}
          onClick={onSecondary}
          onMouseEnter={() => setOn('secondary')}
        >
          {secondaryLabel}
        </Button>
      </div>
    </div>
  );
}

export interface TimePillProps {
  /** The time left. Leave it out with `pending`. */
  time?: ReactNode;
  /** The estimate ran out but the song isn't ready yet: a turning ring instead of the hourglass and time. */
  pending?: boolean;
  ariaLabel?: string;
  className?: string;
}

/** Hourglass and remaining time pill (Get Ready Vocals row while a song is waiting or being split). */
export function TimePill({ time, pending, ariaLabel, className }: TimePillProps) {
  if (pending) {
    return (
      <span
        className={cx('enck-time-pill', 'is-pending', className)}
        role="status"
        aria-label={ariaLabel ?? 'Almost ready'}
      >
        <span className="enck-time-pill-spin" aria-hidden="true" />
      </span>
    );
  }
  return (
    <span
      className={cx('enck-time-pill', className)}
      role="timer"
      aria-label={ariaLabel ?? (typeof time === 'string' ? time : undefined)}
    >
      <Icon name="hourglass" size={20} />
      {time}
    </span>
  );
}

export interface ActionPillProps {
  icon?: IconName;
  label: ReactNode;
  onClick?: () => void;
  className?: string;
}

/** Outlined icon + label pill (Get Ready "Split vocals" action). */
export function ActionPill({ icon = 'split', label, onClick, className }: ActionPillProps) {
  const content = (
    <>
      {icon ? <Icon name={icon} size={20} /> : null}
      {label}
    </>
  );
  if (onClick) {
    return (
      <button type="button" className={cx('enc-btn enck-action-pill', className)} onClick={onClick}>
        {content}
      </button>
    );
  }
  return <span className={cx('enck-action-pill', className)}>{content}</span>;
}
