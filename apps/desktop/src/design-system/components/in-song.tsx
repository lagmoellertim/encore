import { memo, type Key, type ReactNode } from 'react';
import { clamp, cx, micColor, type MicColor, type MicNumber, type Part, type Rating } from '../lib';
import { Icon } from './foundations';

const RATING: Record<Rating, string> = {
  perfect: 'Perfect!',
  great: 'Great!',
  good: 'Good',
};

export interface RatingPopProps {
  rating: Rating;
  children?: ReactNode;
  className?: string;
}

/** Encouraging pop-up word (600 ms) as a plain word. Change its `key` to replay. */
export function RatingPop({ rating = 'perfect', children, className }: RatingPopProps) {
  return (
    <span className={cx('ah-pop', `ah-pop-${rating}`, className)} role="status">
      {children || RATING[rating]}
    </span>
  );
}

export interface ScoreCardProps {
  name: string;
  mic: MicNumber;
  color?: MicColor;
  score?: number | string;
  rating?: Rating;
  ratingKey?: Key;
  /** Narrow form for 5 or more mics in one row. */
  narrow?: boolean;
  /** Dimmed card (e.g. silent mic or missing mic). */
  dimmed?: boolean;
  /** Not scored state (e.g. missing mic or guest without score). */
  notScored?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

/** One per active mic, all in one row on the singing screen. No rank or avatar. */
export const ScoreCard = memo(function ScoreCard({
  name,
  mic,
  color = 'cyan',
  score = 0,
  rating,
  ratingKey,
  narrow,
  dimmed,
  notScored,
  className,
  style,
}: ScoreCardProps) {
  const c = color
    ? color.startsWith('#') || color.startsWith('rgb') || color.startsWith('var(')
      ? color
      : micColor(color as MicColor)
    : 'var(--mic-cyan)';
  const isNs = notScored || score === 'Not scored';
  const numericScore = typeof score === 'number' ? score : Number(String(score).replace(/,/g, ''));
  const isMax = !isNaN(numericScore) && numericScore >= 10000;
  const shown = isNs
    ? 'Not scored'
    : typeof score === 'number'
    ? (Math.round(score / 10) * 10).toLocaleString()
    : score;

  return (
    <div
      className={cx(
        'ah-score',
        narrow && 'is-narrow',
        dimmed && 'is-dimmed',
        className,
      )}
      style={style}
      aria-label={`${name}, mic ${mic}, ${shown}`}
    >
      <span className="ah-score-strip" style={{ background: c }} aria-hidden="true" />
      <div className="ah-score-r1">
        <span className="ah-score-chip" style={{ background: c }} aria-hidden="true">
          {mic}
        </span>
        <span className="ah-score-name">{name}</span>
      </div>
      <div className="ah-score-r2">
        <span className={cx('ah-score-value', isMax && 'is-max', isNs && 'is-not-scored')}>
          {shown}
        </span>
        {rating ? <RatingPop key={ratingKey} rating={rating} /> : null}
      </div>
    </div>
  );
});

export interface PitchNote {
  /** seconds */
  start: number;
  /** seconds */
  dur: number;
  /** 0 (low) – 11 (high) */
  pitch: number;
  gold?: boolean;
  state?: 'future' | 'hit' | 'miss' | 'active';
  fill?: number;
}

export interface PitchBubble {
  mic: MicNumber;
  color?: MicColor;
  pitch: number;
  active?: boolean;
  /** recent pitches, newest first */
  trail?: number[];
}

export interface PitchLaneProps {
  notes: PitchNote[];
  /** Song time in seconds. */
  now: number;
  /** One bubble per singer on this part, in mic colors with the mic number inside. */
  bubbles?: PitchBubble[];
  /** Omit for Together (single lane). */
  part?: Part;
  /** Singers on this part; empty means the guide vocal covers it. */
  singers?: { name: string; mic: MicNumber; color?: MicColor }[];
  height?: number;
  width?: number;
  nowX?: number;
  pxPerSec?: number;
  className?: string;
}

/**
 * DOM reference implementation of a pitch lane: one lane per PART, never per person.
 * Kept as a gallery reference. Its now line is 60% ink.
 */
export function PitchLane({
  notes,
  now = 0,
  bubbles = [],
  part,
  singers = [],
  height = 252,
  width = 1728,
  nowX = 420,
  pxPerSec = 300,
  className,
}: PitchLaneProps) {
  const H = height;
  const yOf = (pitch: number) => H - 30 - (pitch / 11) * (H - 60);
  const noteEls: ReactNode[] = [];
  const stars: ReactNode[] = [];
  notes.forEach((n, i) => {
    const x = nowX + (n.start - now) * pxPerSec;
    const w = n.dur * pxPerSec - 8;
    if (x + w < -40 || x > width + 40) return;
    const state = n.state || (n.start >= now ? 'future' : 'hit');
    const fill = n.fill ?? (state === 'future' || state === 'miss' ? 0 : clamp((now - n.start) / n.dur, 0, 1));
    noteEls.push(
      <span
        key={`n${i}`}
        className={cx('ah-note', `is-${state}`, n.gold && 'is-gold')}
        style={{ left: Math.round(x), top: Math.round(yOf(n.pitch) - 13), width: Math.round(w) }}
      >
        <span className="ah-note-fill" style={{ width: `${Math.round(fill * 100)}%` }} />
      </span>,
    );
    if (n.gold) {
      stars.push(
        <Icon
          key={`s${i}`}
          name="star"
          size={28}
          filled
          className="ah-note-star"
          style={{ left: Math.round(x + w - 6), top: Math.round(yOf(n.pitch) - 40) }}
        />,
      );
    }
  });
  const bubbleEls: ReactNode[] = [];
  const trails: ReactNode[] = [];
  bubbles.forEach((b, i) => {
    const c = b.color ? micColor(b.color) : undefined;
    const bx = nowX - i * 10;
    (b.trail || []).forEach((tp, k) => {
      const s = Math.max(6, 16 - k);
      trails.push(
        <span
          key={`t${i}-${k}`}
          className="ah-trail"
          style={{
            left: Math.round(bx - (k + 1) * 15),
            top: Math.round(yOf(tp)),
            width: s,
            height: s,
            background: c,
            opacity: Number((0.7 - k * 0.055).toFixed(2)),
          }}
        />,
      );
    });
    bubbleEls.push(
      <span
        key={`b${i}`}
        className={cx('ah-bubble', b.active === false && 'is-idle')}
        style={{ left: bx, top: Math.round(yOf(b.pitch)), background: c, boxShadow: c ? `0 0 0 3px ${c}` : undefined }}
      >
        {b.mic}
      </span>,
    );
  });
  return (
    <section className={cx('ah-lane', className)} style={{ height: H }} aria-label={`${part ? `Part ${part}` : 'Everyone'} pitch lane`}>
      {[1, 3, 5, 7, 9, 11].map((r) => <span key={`g${r}`} className="ah-lane-grid" style={{ top: Math.round(yOf(r)) }} />)}
      <span className="ah-lane-now" style={{ left: nowX }} aria-hidden="true" />
      {noteEls}
      {stars}
      {trails}
      {bubbleEls}
      <span className="ah-lane-label">
        {part ? <span className="ah-part">Part {part}</span> : null}
        {singers.map((s, i) => (
          <span key={i} className="ah-lane-who">
            <i style={{ background: s.color ? micColor(s.color) : undefined }} />
            {s.name}
          </span>
        ))}
        {singers.length === 0 ? <span className="ah-lane-guide">Guide vocal sings this part</span> : null}
      </span>
    </section>
  );
}

export interface LyricLineProps {
  syllables: { text: string; /** 0–1 sung */ wipe?: number }[];
  next?: string;
  /** 0–3 count-in dots */
  leadIn?: number;
  /** Current line font size in px */
  size?: number;
  /** Next line font size in px */
  nextSize?: number;
  height?: number | string;
  className?: string;
}

/**
 * Current line large with a lime syllable wipe; next line small.
 * No box background, text carries a dark edge text-shadow, lead-in dots to the left.
 */
export function LyricLine({
  syllables,
  next,
  leadIn = 0,
  size,
  nextSize,
  height,
  className,
}: LyricLineProps) {
  const lead = clamp(leadIn, 0, 3);
  return (
    <section
      className={cx('ah-lyrics', className)}
      aria-live="polite"
      aria-label="Lyrics"
      style={height ? { height } : undefined}
    >
      <div className="ah-lyrics-main">
        <div className="ah-leads" aria-hidden="true">
          {/* Dots go out from the left, so the last one left is the one next to the text. */}
          {[3, 2, 1].map((k) => (
            <i key={k} className={cx('ah-lead-dot', lead >= k && 'is-on')} />
          ))}
        </div>
        <p className="ah-lyrics-line" style={size ? { fontSize: size } : undefined}>
          {syllables.map((s, i) => {
            const w = Math.round(clamp(s.wipe ?? 0, 0, 1) * 100);
            return (
              <span key={i} className="ah-syl">
                {s.text}
                <span aria-hidden="true" style={{ width: `${w}%` }}>
                  {s.text}
                </span>
              </span>
            );
          })}
        </p>
      </div>
      {next ? (
        <p className="ah-lyrics-next" style={nextSize ? { fontSize: nextSize } : undefined}>
          {next}
        </p>
      ) : null}
    </section>
  );
}

