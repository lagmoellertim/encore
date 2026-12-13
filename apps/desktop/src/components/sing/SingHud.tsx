import { useCallback, useEffect, useMemo, useRef, type CSSProperties, type MouseEvent } from 'react';
import type { SingLayout } from './singLayout';
import type { SingSource } from './singSource';
import type { SingSong, SingSongSummary, SingTimelineGap } from './singModel';
import type { MicColor, Rating } from '../../design-system/lib';
import { useSource } from '../../lib/source';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { cx, Emoji, Glyph, micColor } from '../../design-system/encore';

/*
 * Sing's HUD in Encore's language (2026-11-14), on singLayout: the score bar along the top, the song overview
 * under it, the title in the lower left for the first seconds, and the skip offer in the lower right. What each
 * shows and when follows the earlier HUD and overview.
 */

const RATING_LABEL: Record<Rating, string> = { perfect: 'Perfect!', great: 'Great!', good: 'Good' };

function time(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

const score = (n: number) => Math.round(n).toLocaleString('en-US');

/** Sparkles from a box for a Perfect line with its golden notes sung through. */
const GOLD_SPARKS = 10;

/**
 * A singer's box pops when a line of theirs is rated Perfect (as "Perfect!" shows): a flash of their colour and a small
 * size pop; when the line's golden notes were all sung through, it flashes gold and throws a few sparkles. It never re-renders: it listens to source.perfect and starts browser
 * animations on the box (transform and opacity only), and the sparkles remove themselves when done. With reduced
 * motion only the flash shows.
 */
function PerfectPop({ source, mic }: { source: SingSource; mic: number }) {
  const flashRef = useRef<HTMLSpanElement | null>(null);
  useEffect(
    () =>
      source.perfect.subscribe(() => {
        const pop = source.perfect.get();
        const flash = flashRef.current;
        const card = flash?.parentElement;
        if (!pop || pop.mic !== mic || !flash || !card) return;
        flash.classList.toggle('is-gold', pop.golden);
        for (const a of flash.getAnimations()) a.cancel();
        flash.animate([{ opacity: 0 }, { opacity: 1, offset: 0.15 }, { opacity: 0 }], {
          duration: pop.golden ? 900 : 600,
          easing: 'ease-out',
        });
        if (flash.closest('.is-still')) return;
        for (const a of card.getAnimations()) a.cancel();
        card.animate(
          [
            { transform: 'scale(1)' },
            { transform: `scale(${pop.golden ? 1.07 : 1.045})`, offset: 0.3 },
            { transform: 'scale(1)' },
          ],
          { duration: 380, easing: 'cubic-bezier(0.2, 0.8, 0.3, 1)' }
        );
        if (pop.golden) sparkle(card);
      }),
    [source, mic]
  );
  return <span ref={flashRef} className="encs-card-flash" aria-hidden="true" />;
}

function sparkle(card: HTMLElement) {
  const w = card.offsetWidth;
  const h = card.offsetHeight;
  for (let i = 0; i < GOLD_SPARKS; i++) {
    const spark = document.createElement('span');
    spark.className = 'encs-card-spark';
    // From along the box, out past its edge in every direction.
    const x = (0.1 + 0.8 * Math.random()) * w;
    const y = (0.2 + 0.6 * Math.random()) * h;
    const angle = (i / GOLD_SPARKS) * Math.PI * 2 + Math.random() * 0.6;
    const dist = 24 + Math.random() * 30;
    const dx = Math.cos(angle) * dist;
    const dy = Math.sin(angle) * dist * 0.8;
    spark.style.left = `${x}px`;
    spark.style.top = `${y}px`;
    card.appendChild(spark);
    spark.animate(
      [
        { transform: 'translate(-50%, -50%) scale(0.3) rotate(0deg)', opacity: 1 },
        { transform: `translate(calc(-50% + ${dx}px), calc(-50% + ${dy}px)) scale(1) rotate(90deg)`, opacity: 0 },
      ],
      {
        duration: 550 + Math.random() * 350,
        delay: Math.random() * 120,
        easing: 'cubic-bezier(0.2, 0.7, 0.3, 1)',
        fill: 'backwards',
      }
    ).onfinish = () => spark.remove();
  }
}

export function ScoreBar({
  layout,
  source,
  missingMics,
  showRatings,
}: {
  layout: SingLayout;
  source: SingSource;
  missingMics: Set<number>;
  showRatings: boolean;
}) {
  const { scoreBar } = layout;
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);
  const scores = useSource(source.scores);
  const ratings = useSource(source.ratings);

  return (
    <div className="encs-scorebar" style={{ left: scoreBar.x, top: scoreBar.y, width: scoreBar.w, height: scoreBar.h }}>
      <div className="encs-cards">
        {scoreBar.cards.map((card) => {
          const mic = card.singer.micNumber;
          const missing = missingMics.has(mic);
          const rating = ratings[mic];
          const shown = showRatings && rating?.rating && !missing ? rating.rating : null;
          return (
            <div
              key={mic}
              data-mic={mic}
              className={cx('encs-card', card.isNarrow && 'is-narrow', (missing || rating?.silent) && 'is-dim')}
              style={
                {
                  '--mic': micColor(card.singer.color as MicColor),
                  marginLeft: card.gapBefore ? 26 : undefined,
                } as CSSProperties
              }
            >
              <PerfectPop source={source} mic={mic} />
              <span className="encs-chip">
                {card.singer.emoji ? (
                  <span className="encs-chip-emoji">
                    <Emoji emoji={card.singer.emoji} />
                  </span>
                ) : (
                  mic
                )}
              </span>
              <span className="encs-card-text">
                {/* A line rating pops in next to the name for a moment, in the mic's colour; the name stays */}
                <span className="encs-card-line">
                  <span className="encs-card-name">{card.singer.name}</span>
                  {shown ? (
                    <span key={rating.id} className={cx('encs-pop', `is-${shown}`)}>
                      {RATING_LABEL[shown]}
                    </span>
                  ) : null}
                </span>
                <b className="encs-card-score">{missing ? 'Not scored' : score(scores[mic]?.score ?? 0)}</b>
              </span>
            </div>
          );
        })}
      </div>
      <div className="encs-time">
        <b>{time(positionMs)}</b>
        <span>/ {time(durationMs)}</span>
      </div>
    </div>
  );
}

export function SongOverview({
  layout,
  song,
  source,
  onSeek,
}: {
  layout: SingLayout;
  song: SingSong;
  source: SingSource;
  onSeek?: (ms: number) => void;
}) {
  const ov = layout.overview;
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);
  const total = durationMs || song.total_duration_ms || 1;

  const { phrases, gold } = useMemo(() => {
    const iv: [number, number][] = [];
    const g: [number, number][] = [];
    for (const part of song.parts)
      for (const line of part.lines) {
        if (line.notes.length > 0) iv.push([line.start_ms, line.end_ms]);
        for (const n of line.notes)
          if (n.note_type === 'Golden' || n.note_type === 'RapGolden') g.push([n.start_ms, n.end_ms]);
      }
    iv.sort((a, b) => a[0] - b[0]);
    const merged: [number, number][] = [];
    for (const [a, b] of iv) {
      const last = merged[merged.length - 1];
      if (last && a - last[1] < 250) last[1] = Math.max(last[1], b);
      else merged.push([a, b]);
    }
    return { phrases: merged, gold: g };
  }, [song]);

  const seek = useCallback(
    (e: MouseEvent<HTMLDivElement>) => {
      if (!onSeek) return;
      const r = e.currentTarget.getBoundingClientRect();
      onSeek(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * total);
    },
    [onSeek, total]
  );

  const at = Math.max(0, Math.min(100, (positionMs / total) * 100));
  const bars = (cls: string) => (
    <>
      {phrases.map(([a, b], i) => (
        <span
          key={`p${i}`}
          className={cx('encs-ov-phrase', cls)}
          style={{ left: `${(a / total) * 100}%`, width: `${Math.max(0.2, ((b - a) / total) * 100)}%` }}
        />
      ))}
      {gold.map(([a, b], i) => (
        <span
          key={`g${i}`}
          className={cx('encs-ov-gold', cls)}
          style={{ left: `${(a / total) * 100}%`, width: `${Math.max(0.15, ((b - a) / total) * 100)}%` }}
        />
      ))}
    </>
  );

  return (
    <div
      className="encs-overview"
      style={{ left: ov.x, top: ov.y - 7, width: ov.w, height: ov.h + 14 }}
      onClick={seek}
      role="slider"
      aria-label="Song progress"
      aria-valuemin={0}
      aria-valuemax={total}
      aria-valuenow={positionMs}
    >
      <div className="encs-ov-track" style={{ height: ov.h }}>
        {bars('is-coming')}
        <div className="encs-ov-sung" style={{ width: `${at}%` }}>
          <div style={{ position: 'relative', width: ov.w, height: '100%' }}>{bars('is-sung')}</div>
        </div>
      </div>
      <span className="encs-ov-marker" style={{ left: `${at}%` }} />
    </div>
  );
}

export function SongTitle({ summary, shown }: { summary: SingSongSummary; shown: boolean }) {
  return (
    <div className={cx('encs-title', shown && 'is-shown')} aria-hidden={!shown}>
      {summary.cover ? <img src={getMediaUrlSync(summary.cover) ?? summary.cover} alt="" /> : null}
      <div>
        <h1>{summary.title}</h1>
        <p>{summary.artist}</p>
      </div>
    </div>
  );
}

const SKIP: Record<SingTimelineGap['kind'], string> = { intro: 'Skip intro', break: 'Skip break', outro: 'Skip end' };

export function SkipOffer({ gap, onSkip }: { gap: SingTimelineGap; onSkip: () => void }) {
  return (
    <button type="button" className="enc-btn encs-skip" onClick={onSkip}>
      <Glyph action="confirm" kind="filled" />
      {SKIP[gap.kind]}
    </button>
  );
}
