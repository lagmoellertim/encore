import { useMemo } from 'react';
import type { SingLayout } from './singLayout';
import type { SingSource } from './singSource';
import type { SongSummary, Song, SingTimeline } from '../../types';
import { useSource } from '../../lib/source';
import { ScoreCard, InputGlyph } from '../../design-system';
import type { MicColor, MicNumber } from '../../design-system/lib';
import { useSettings } from '../../hooks/useSettings';

export interface SingHudProps {
  layout: SingLayout;
  summary: SongSummary;
  song: Song;
  source: SingSource;
  missingMics: Set<number>;
  timeline?: SingTimeline | null;
  onSkip?: () => void;
  isPaused?: boolean;
}

function formatTime(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${String(sec).padStart(2, '0')}`;
}

export function SingHud({
  layout,
  summary,
  song,
  source,
  missingMics,
  timeline,
  onSkip,
  isPaused,
}: SingHudProps) {
  const { settings } = useSettings();
  const { scoreBar } = layout;
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);
  const scores = useSource(source.scores);
  const ratings = useSource(source.ratings);

  const timeStr = `${formatTime(positionMs)} / ${formatTime(durationMs)}`;

  // Find start of the first sung note across all parts
  const firstLineStartMs = useMemo(() => {
    let minStart: number | null = null;
    for (const p of song.parts) {
      for (const l of p.lines) {
        if (l.notes.length > 0 && (minStart === null || l.start_ms < minStart)) {
          minStart = l.start_ms;
        }
      }
    }
    return minStart;
  }, [song]);

  // Title: lower left for first 4 s, or until 1 s before first line
  const showTitle =
    positionMs < 4000 && (firstLineStartMs === null || firstLineStartMs - positionMs > 1000);

  // Skip offer: gaps over 10s with > 4s left (or throughout outro)
  const activeGap = useMemo(() => {
    if (!timeline?.gaps) return null;
    return (
      timeline.gaps.find(
        (g) =>
          positionMs >= g.start_ms &&
          positionMs < g.end_ms &&
          (g.kind === 'outro' || g.end_ms - positionMs > 4000)
      ) || null
    );
  }, [timeline, positionMs]);

  const skipLabel = activeGap
    ? activeGap.kind === 'intro'
      ? 'Skip intro'
      : activeGap.kind === 'break'
      ? 'Skip break'
      : 'Skip outro'
    : null;

  const showRatings = settings.line_ratings !== false;
  const reduceMotion = !!settings.reduce_motion;

  return (
    <>
      {/* Score Bar at top of safe area */}
      <div
        className="absolute z-20 flex items-stretch pointer-events-none"
        style={{
          left: scoreBar.x,
          top: scoreBar.y,
          width: scoreBar.w,
          height: scoreBar.h,
        }}
      >
        {/* Left: Score cards with 26px gap between parts */}
        <div className="flex-1 min-w-0 flex items-stretch gap-2.5 mr-4">
          {scoreBar.cards.map((card, idx) => {
            const micNum = card.singer.micNumber;
            const scoreData = scores[micNum];
            const ratingData = ratings[micNum];
            const isMissing = missingMics.has(micNum);
            const isSilent = ratingData?.silent;

            return (
              <ScoreCard
                key={micNum || idx}
                name={card.singer.name}
                mic={micNum as MicNumber}
                color={card.singer.color as MicColor}
                score={scoreData?.score ?? 0}
                rating={showRatings ? (ratingData?.rating || undefined) : undefined}
                ratingKey={ratingData?.id}
                narrow={card.isNarrow}
                dimmed={isMissing || isSilent}
                notScored={isMissing}
                style={{ marginLeft: card.gapBefore ? 26 : undefined }}
              />
            );
          })}
        </div>

        {/* Right: Time chip (158px width) */}
        <div
          className="w-[158px] h-[88px] rounded-[24px] flex items-center justify-center font-display font-bold text-white/90 text-[23px] tabular-nums select-none flex-shrink-0"
          style={{
            backgroundColor: 'rgba(13, 11, 20, 0.6)',
          }}
        >
          {timeStr}
        </div>
      </div>

      {/* Title & Artist Lower Left (first 4s, or until 1s before first line) */}
      <div
        className="absolute left-[96px] bottom-[56px] z-20 pointer-events-none"
        style={{
          opacity: showTitle ? 1 : 0,
          transition: reduceMotion ? 'none' : 'opacity 600ms ease',
          pointerEvents: 'none',
        }}
      >
        <h1
          className="text-[64px] font-black text-white leading-none tracking-tight font-display"
          style={{ textShadow: 'var(--text-edge)' }}
        >
          {summary.title}
        </h1>
        <p
          className="text-[32px] font-bold text-white/70 mt-2 font-sans"
          style={{ textShadow: 'var(--text-edge)' }}
        >
          {summary.artist}
        </p>
      </div>

      {/* Skip Prompt Bottom Right (hidden when paused or overlay is open) */}
      {!isPaused && skipLabel && onSkip ? (
        <button
          type="button"
          onClick={onSkip}
          className="absolute right-[96px] bottom-[48px] z-20 flex items-center gap-[14px] h-[64px] pl-[14px] pr-[26px] rounded-full bg-[rgba(13,11,20,0.86)] border border-white/15 text-white font-display font-extrabold text-[28px] hover:border-[var(--focus)] cursor-pointer shadow-lg select-none"
        >
          <InputGlyph action="confirm" size="m" tone="accent" decorative />
          <span>{skipLabel}</span>
        </button>
      ) : null}
    </>
  );
}
