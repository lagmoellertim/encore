import type { CSSProperties, ReactNode } from 'react';
import { cx } from './components';
import { Icon } from './icons';
import { RowCover, StateBadge, type StoreBadgeState } from './store';
import './arriving.css';

/*
 * Encore's parts for songs on their way into the Library (doc-33 part 9, the workbench idea "Songs arrive"):
 * ArrivingMark (the ring or pie on a pending cover), arrivingLine, DownloadsChip, SourceRow and GhostRow.
 * A tile that is on its way adds `enck-pending` (and `is-failed` when it failed) around its `.encl-art`,
 * and wraps the art in `enck-arriving-art` so the mark can sit on it.
 */

export type ArrivingState = 'waiting' | 'running' | 'done' | 'failed';

const R = 30;
const CIRC = 2 * Math.PI * R;

export interface ArrivingMarkProps {
  state: ArrivingState;
  /** 0–1, for running. */
  fraction?: number;
  /** Done within the fill-in: the ring closes and fades. */
  fresh?: boolean;
  style?: 'ring' | 'pie';
  /** Reduce motion or a still frame: nothing turns, waiting is a pill, done shows nothing. */
  still?: boolean;
}

/** The progress mark on a pending cover: an 88 px ring (or pie) that fills, turns while waiting, a warning when failed. */
export function ArrivingMark({ state, fraction, fresh, style = 'ring', still }: ArrivingMarkProps) {
  if (state === 'failed') {
    return (
      <span className="enck-mark is-failed" aria-hidden="true">
        <Icon name="warning" size={40} strokeWidth={2.4} />
      </span>
    );
  }
  if (state === 'done' && (!fresh || still)) return null;
  if (state === 'waiting' && still) {
    return (
      <span className="enck-mark is-waiting-still" aria-hidden="true">
        <span className="enck-wait-pill">Waiting</span>
      </span>
    );
  }
  const p = state === 'done' ? 1 : state === 'running' ? Math.max(0, Math.min(1, fraction ?? 0)) : 0;
  const mods = cx(state === 'waiting' && 'is-waiting', state === 'done' && 'is-done');
  if (style === 'pie') {
    return (
      <span className={cx('enck-mark enck-pie', mods)} style={{ '--enck-p': p } as CSSProperties} aria-hidden="true">
        <i />
      </span>
    );
  }
  return (
    <span className={cx('enck-mark enck-ring', mods)} aria-hidden="true">
      <svg viewBox="0 0 72 72" width="88" height="88">
        <circle className="enck-ring-track" cx="36" cy="36" r={R} />
        <circle
          className="enck-ring-fill"
          cx="36"
          cy="36"
          r={R}
          strokeDasharray={state === 'waiting' ? `${CIRC * 0.22} ${CIRC}` : `${CIRC * p} ${CIRC}`}
        />
      </svg>
    </span>
  );
}

/** What a pending tile says where the artist goes: "Waiting", "<step> <n>%", "Failed", or the artist. */
export function arrivingLine(state: ArrivingState, step: string, fraction: number | undefined, artist: string): string {
  if (state === 'waiting') return 'Waiting';
  if (state === 'failed') return 'Failed';
  if (state === 'running') return `${step} ${Math.round((fraction ?? 0) * 100)}%`;
  return artist;
}

const CHIP_R = 9;
const CHIP_C = 2 * Math.PI * CHIP_R;

export interface DownloadsChipProps {
  coming: number;
  failed: number;
  /** Average progress of the songs coming in, 0–1. */
  fraction: number;
  on?: boolean;
  focused?: boolean;
  onClick?: () => void;
  onHover?: () => void;
  className?: string;
}

/** The Downloads pill in the Library's top line: a small ring and the count, a warning and the failed count. */
export function DownloadsChip({
  coming,
  failed,
  fraction,
  on,
  focused,
  onClick,
  onHover,
  className,
}: DownloadsChipProps) {
  return (
    <button
      type="button"
      className={cx('enc-btn enc-pill-btn enck-chip', on && 'is-on', className)}
      aria-label={`Downloads: ${coming} coming in${failed ? `, ${failed} failed` : ''}`}
      {...(focused ? { 'data-focus': '' } : {})}
      onClick={onClick}
      onMouseEnter={onHover}
    >
      {coming ? (
        <svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true" className="enck-chip-ring">
          <circle className="enck-ring-track" cx="12" cy="12" r={CHIP_R} />
          <circle
            className="enck-ring-fill"
            cx="12"
            cy="12"
            r={CHIP_R}
            strokeDasharray={`${CHIP_C * Math.max(0.06, Math.min(1, fraction))} ${CHIP_C}`}
          />
        </svg>
      ) : (
        <Icon name="download" size={22} />
      )}
      {coming ? <span className="enck-chip-count">{coming}</span> : null}
      {failed ? (
        <span className="enck-chip-failed">
          <Icon name="warning" size={18} strokeWidth={2.6} />
          {failed}
        </span>
      ) : null}
    </button>
  );
}

export type SourceRowState = 'get' | { kind: 'running'; step: string; fraction: number } | StoreBadgeState;

export interface SourceRowProps {
  cover?: string | null;
  title: string;
  sub?: string;
  state: SourceRowState;
  /** The row the selection is on. */
  on?: boolean;
  /** Draws the focus ring (the list has focus). */
  focused?: boolean;
  /** The row's song colour, for its outline. */
  color?: string;
  onClick?: () => void;
  onMouseMove?: (e: { clientX: number; clientY: number }) => void;
  onHover?: () => void;
  className?: string;
  style?: CSSProperties;
}

/** The Library search's 80 px row for a song on your sources: Get, a 72 px bar with "<step> <n>%", or a state pill. */
export function SourceRow(props: SourceRowProps) {
  const { state } = props;
  const kind = typeof state === 'object' && state !== null ? state.kind : state;
  let right: ReactNode;
  if (typeof state === 'object' && state !== null && state.kind === 'running') {
    const f = Math.max(0, Math.min(1, ('fraction' in state ? state.fraction : 0) ?? 0));
    right = (
      <>
        <span className="enck-row-bar" aria-hidden="true">
          <i style={{ width: `${Math.max(4, f * 100)}%` }} />
        </span>
        {'step' in state ? state.step : ''} {Math.round(f * 100)}%
      </>
    );
  } else if (kind === 'get') {
    right = (
      <span className="enck-get">
        <Icon name="download" size={20} />
        Get
      </span>
    );
  } else {
    right = <StateBadge state={state} />;
  }
  return (
    <button
      type="button"
      className={cx('enc-btn encl-result enck-src', props.on && 'is-on', props.className)}
      style={{ ...(props.color ? { '--song-of-row': props.color } : {}), ...props.style }}
      {...(props.focused ? { 'data-focus': '' } : {})}
      onClick={props.onClick}
      onMouseMove={props.onMouseMove}
      onMouseEnter={props.onHover}
    >
      <RowCover cover={props.cover} title={props.title} />
      <span className="encl-result-text">
        <span className="encl-result-title">{props.title}</span>
        {props.sub ? <span className="encl-result-sub">{props.sub}</span> : null}
      </span>
      <span className="enck-row-state">{right}</span>
    </button>
  );
}

/** A placeholder row while a page of results loads. */
export function GhostRow({ className }: { className?: string }) {
  return (
    <div className={cx('encl-result enck-ghost', className)} aria-hidden="true">
      <span className="enck-ghost-cover" />
      <span className="enck-ghost-text">
        <i />
        <i />
      </span>
    </div>
  );
}
