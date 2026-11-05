import { memo, type Key, type ReactNode } from 'react';
import { clamp, cx, micColor, type MicColor, type MicNumber, type Part, type Rating } from '../lib';
import { Icon } from './foundations';
import { Avatar } from './people';

const RATING: Record<Rating, string> = { perfect: 'Perfect!', golden: 'Golden!', great: 'Great', good: 'Good', missed: 'Missed' };

export interface RatingPopProps { rating: Rating; children?: ReactNode; className?: string }

/** Encouraging pop-up word (600 ms). Change its `key` to replay. */
export function RatingPop({ rating = 'perfect', children, className }: RatingPopProps) {
  return <span className={cx('ah-pop', `ah-pop-${rating}`, className)} role="status">{children || RATING[rating]}</span>;
}

export interface ScoreCardProps {
  name: string;
  mic: MicNumber;
  color?: MicColor;
  score: number | string;
  rank?: number;
  /** Rank 1 gets the gold badge unless this is false (e.g. a tie). */
  leading?: boolean;
  rating?: Rating;
  ratingKey?: Key;
  className?: string;
}

/** One per active mic, all in one row on the singing screen. */
export const ScoreCard = memo(function ScoreCard({ name, mic, color, score, rank, leading, rating, ratingKey, className }: ScoreCardProps) {
  const c = color ? micColor(color) : undefined;
  const shown = typeof score === 'number' ? (Math.round(score / 10) * 10).toLocaleString() : score;
  return (
    <div className={cx('ah-score', className)} aria-label={`${name}, mic ${mic}, ${shown} points${rank ? `, rank ${rank}` : ''}`}>
      <span className="ah-score-strip" style={{ background: c }} aria-hidden="true" />
      <Avatar name={name} mic={mic} color={color} size="s" />
      <span className="ah-score-text">
        <span className="ah-score-name"><span>{name}</span><span className="ah-score-mic" style={{ color: c }}>MIC {mic}</span></span>
        <span className="ah-score-value">{shown}</span>
      </span>
      {rank ? <span className={cx('ah-rank', rank === 1 && leading !== false && 'is-lead')}>{rank}</span> : null}
      {rating ? <RatingPop key={ratingKey} rating={rating} /> : null}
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
 * The production highway (GameplayView canvas) must match this look; see the Sing spec (aura-ccq.9).
 */
export function PitchLane({ notes, now = 0, bubbles = [], part, singers = [], height = 252, width = 1728, nowX = 420, pxPerSec = 300, className }: PitchLaneProps) {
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
      <span key={`n${i}`} className={cx('ah-note', `is-${state}`, n.gold && 'is-gold')} style={{ left: Math.round(x), top: Math.round(yOf(n.pitch) - 13), width: Math.round(w) }}>
        <span className="ah-note-fill" style={{ width: `${Math.round(fill * 100)}%` }} />
      </span>,
    );
    if (n.gold) {
      stars.push(<Icon key={`s${i}`} name="star" size={28} filled className="ah-note-star" style={{ left: Math.round(x + w - 6), top: Math.round(yOf(n.pitch) - 40) }} />);
    }
  });
  const bubbleEls: ReactNode[] = [];
  const trails: ReactNode[] = [];
  bubbles.forEach((b, i) => {
    const c = b.color ? micColor(b.color) : undefined;
    const bx = nowX - i * 10;
    (b.trail || []).forEach((tp, k) => {
      const s = Math.max(6, 16 - k);
      trails.push(<span key={`t${i}-${k}`} className="ah-trail" style={{ left: Math.round(bx - (k + 1) * 15), top: Math.round(yOf(tp)), width: s, height: s, background: c, opacity: Number((0.7 - k * 0.055).toFixed(2)) }} />);
    });
    bubbleEls.push(
      <span key={`b${i}`} className={cx('ah-bubble', b.active === false && 'is-idle')} style={{ left: bx, top: Math.round(yOf(b.pitch)), background: c, boxShadow: c ? `0 0 0 3px ${c}` : undefined }}>{b.mic}</span>,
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
        {singers.map((s, i) => <span key={i} className="ah-lane-who"><i style={{ background: s.color ? micColor(s.color) : undefined }} />{s.name}</span>)}
        {singers.length === 0 ? <span className="ah-lane-guide">Guide vocal sings this part</span> : null}
      </span>
    </section>
  );
}

export interface LyricLineProps {
  syllables: { text: string; /** 0–1 sung */ wipe?: number }[];
  /** Part badge: "A", "B" or "A + B". */
  part?: string;
  next?: string;
  nextPart?: string;
  /** 0–3 count-in dots */
  leadIn?: number;
  size?: number;
  height?: number;
  className?: string;
}

/** Current line large with a lime syllable wipe; the next line small. */
export function LyricLine({ syllables, part, next, nextPart, leadIn, size, height, className }: LyricLineProps) {
  const lead = clamp(leadIn || 0, 0, 3);
  return (
    <section className={cx('ah-lyrics', className)} aria-live="polite" aria-label="Lyrics" style={height ? { height } : undefined}>
      <div className="ah-lyrics-main">
        <div className="ah-lyrics-side" aria-hidden="true">
          {[3, 2, 1].map((k) => <span key={k} className={cx('ah-lead-dot', lead >= k && 'is-on')} />)}
          {part ? <span className="ah-lyrics-part">{part}</span> : null}
        </div>
        <p className="ah-lyrics-line" style={size ? { fontSize: size } : undefined}>
          {syllables.map((s, i) => {
            const w = Math.round(clamp(s.wipe || 0, 0, 1) * 100);
            return <span key={i} className="ah-syl">{s.text}<span aria-hidden="true" style={{ width: `${w}%` }}>{s.text}</span></span>;
          })}
        </p>
        <div className="ah-lyrics-spacer" />
      </div>
      {next ? <p className="ah-lyrics-next">{nextPart ? <span className="ah-lyrics-next-part">{nextPart}</span> : null}{next}</p> : null}
    </section>
  );
}
