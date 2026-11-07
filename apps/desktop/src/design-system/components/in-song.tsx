import { memo, useLayoutEffect, useRef, useState, type Key, type ReactNode } from 'react';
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

/** Room the lead-in dots take left of the line: three 16 px dots, two 9 px gaps, 22 px off. */
const LEAD_ROOM = 88;
/** A line shrinks to this share of its size on one line before it may wrap instead. */
const MIN_ONE_LINE = 0.75;
/** Balanced wrapping breaks only between words, so two lines never split the width evenly. */
const WRAP_SLACK = 0.85;

interface LyricFit {
  scale: number;
  wrap: boolean;
  nextScale: number;
}

/** One word of the line: its syllables, which never break apart. */
interface LyricWord {
  syllables: { text: string; wipe: number }[];
}

/** Groups syllables into words, keeping the spaces between them outside the words. */
function lyricWords(syllables: LyricLineProps['syllables']): (LyricWord | ' ')[] {
  const out: (LyricWord | ' ')[] = [];
  let word: LyricWord | null = null;
  const space = () => {
    word = null;
    if (out.length > 0 && out[out.length - 1] !== ' ') out.push(' ');
  };
  for (const s of syllables) {
    const wipe = clamp(s.wipe ?? 0, 0, 1);
    if (/^\s/.test(s.text)) space();
    const core = s.text.trim();
    if (core) {
      if (!word) {
        word = { syllables: [] };
        out.push(word);
      }
      word.syllables.push({ text: core, wipe });
    }
    if (/\s$/.test(s.text) && core) space();
  }
  if (out[out.length - 1] === ' ') out.pop();
  return out;
}

/**
 * Current line large with a lime syllable wipe; next line small.
 * No box background, text carries a dark edge text-shadow, lead-in dots to the left.
 *
 * A line too long for the width shrinks to fit. Once it would drop below 75% of its size, it
 * wraps onto two balanced lines instead, where the height leaves room for them.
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
  const sectionRef = useRef<HTMLElement>(null);
  const lineRef = useRef<HTMLParagraphElement>(null);
  const nextRef = useRef<HTMLParagraphElement>(null);
  const [fit, setFit] = useState<LyricFit>({ scale: 1, wrap: false, nextScale: 1 });
  const lineText = syllables.map((s) => s.text).join('');

  useLayoutEffect(() => {
    const section = sectionRef.current;
    const line = lineRef.current;
    if (!section) return;

    const measure = () => {
      const width = section.clientWidth;
      if (width <= 0) return;
      let scale = 1;
      let wrap = false;
      let nextScale = 1;

      const nextEl = nextRef.current;
      if (nextEl) {
        const base = nextSize ?? parseFloat(getComputedStyle(nextEl).fontSize);
        nextEl.style.fontSize = `${base}px`;
        const natural = nextEl.scrollWidth;
        nextScale = natural > width ? width / natural : 1;
        nextEl.style.fontSize = `${base * nextScale}px`;
      }

      if (line && lineText.trim()) {
        const base = size ?? parseFloat(getComputedStyle(line).fontSize);
        const avail = width - 2 * LEAD_ROOM;
        line.classList.remove('is-wrap');
        line.style.maxWidth = `${avail}px`;
        line.style.fontSize = `${base}px`;
        const natural = line.scrollWidth;
        const oneLine = natural > avail ? avail / natural : 1;
        scale = oneLine;
        if (oneLine < MIN_ONE_LINE) {
          const lineH = parseFloat(getComputedStyle(line).lineHeight) || base * 1.12;
          const nextH = nextEl ? nextEl.offsetHeight + 6 : 0;
          const byHeight = (section.clientHeight - nextH) / (2 * lineH);
          const twoLines = Math.min(1, byHeight, ((2 * avail) / natural) * WRAP_SLACK);
          // Try it: the words decide where the break falls, so step down until two lines fit.
          line.classList.add('is-wrap');
          for (let s = twoLines; s > oneLine; s *= 0.94) {
            line.style.fontSize = `${base * s}px`;
            const fitsWidth = line.scrollWidth <= avail + 1;
            const fitsHeight = line.offsetHeight <= 2 * lineH * s + 2;
            if (fitsWidth && fitsHeight) {
              scale = s;
              wrap = true;
              break;
            }
          }
        }
        line.classList.toggle('is-wrap', wrap);
        line.style.fontSize = `${base * scale}px`;
        line.style.maxWidth = wrap ? `${avail}px` : '';
      }

      setFit((f) =>
        f.scale === scale && f.wrap === wrap && f.nextScale === nextScale
          ? f
          : { scale, wrap, nextScale }
      );
    };

    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(section);
    let live = true;
    // Web fonts measure differently from the fallback, so measure again once they are in.
    document.fonts?.ready.then(() => live && measure());
    return () => {
      live = false;
      ro.disconnect();
    };
  }, [lineText, next, size, nextSize, height]);

  const lineSize = size ? size * fit.scale : undefined;
  const words = lyricWords(syllables);

  return (
    <section
      ref={sectionRef}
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
        <p
          ref={lineRef}
          className={cx('ah-lyrics-line', fit.wrap && 'is-wrap')}
          style={lineSize ? { fontSize: lineSize } : undefined}
        >
          {words.map((w, i) =>
            w === ' ' ? (
              ' '
            ) : (
              <span key={i} className="ah-word">
                {w.syllables.map((s, j) => {
                  const pct = Math.round(s.wipe * 100);
                  return (
                    <span key={j} className="ah-syl">
                      {s.text}
                      <span aria-hidden="true" style={{ width: `${pct}%` }}>
                        {s.text}
                      </span>
                    </span>
                  );
                })}
              </span>
            )
          )}
        </p>
      </div>
      {next ? (
        <p
          ref={nextRef}
          className="ah-lyrics-next"
          style={nextSize ? { fontSize: nextSize * fit.nextScale } : undefined}
        >
          {next}
        </p>
      ) : null}
    </section>
  );
}

