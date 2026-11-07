import { useMemo } from 'react';
import type { SingLayout } from './singLayout';
import type { SongSummary, Song, SingTimeline } from '../../types';
import type { SingerRatingState } from './useSingSession';
import { ScoreCard } from '../../design-system';
import type { MicColor, MicNumber } from '../../design-system/lib';

export interface SingHudProps {
  layout: SingLayout;
  summary: SongSummary;
  song: Song;
  positionMs: number;
  durationMs: number;
  scores: Record<number, { score: number; combo: number }>;
  ratings: Record<number, SingerRatingState>;
  missingMics: Set<number>;
  timeline?: SingTimeline | null;
  onSkip?: () => void;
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
  positionMs,
  durationMs,
  scores,
  ratings,
  missingMics,
  timeline,
  onSkip,
}: SingHudProps) {
  const { scoreBar } = layout;

  const timeStr = `${formatTime(positionMs)} / ${formatTime(durationMs)}`;

  // Title fade: first 4 seconds
  const showTitle = positionMs < 4000;

  // Skip offer
  const activeGap = useMemo(() => {
    if (!timeline?.gaps) return null;
    return (
      timeline.gaps.find(
        (g) => positionMs >= g.start_ms && positionMs < g.end_ms && g.end_ms - positionMs > 4000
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

  return (
    <>
      {/* Score Bar at top of safe area */}
      <div
        className="absolute z-20 flex items-center justify-between pointer-events-none"
        style={{
          left: scoreBar.x,
          top: scoreBar.y,
          width: scoreBar.w,
          height: scoreBar.h,
        }}
      >
        {/* Left: Score cards with 26px gap between parts */}
        <div className="flex items-center gap-3">
          {scoreBar.cards.map((card, idx) => {
            const micNum = card.singer.micNumber;
            const scoreData = scores[micNum];
            const ratingData = ratings[micNum];
            const isMissing = missingMics.has(micNum);
            const isSilent = ratingData?.silent;

            return (
              <div
                key={idx}
                className="flex items-center"
                style={{ marginLeft: card.gapBefore ? 26 : 0 }}
              >
                <ScoreCard
                  name={card.singer.name}
                  mic={micNum as MicNumber}
                  color={card.singer.color as MicColor}
                  score={scoreData?.score ?? 0}
                  rating={ratingData?.rating || undefined}
                  ratingKey={ratingData?.id}
                  narrow={card.isNarrow}
                  dimmed={isMissing || isSilent}
                  notScored={isMissing}
                />
              </div>
            );
          })}
        </div>

        {/* Right: Time chip (158px width) */}
        <div
          className="w-[158px] h-[52px] rounded-xl flex items-center justify-center font-sans font-bold text-white/90 text-xl tracking-wide select-none"
          style={{
            backgroundColor: 'rgba(13, 11, 20, 0.65)',
            border: '1px solid rgba(245, 242, 250, 0.15)',
          }}
        >
          {timeStr}
        </div>
      </div>

      {/* Title & Artist Lower Left (first 4s) */}
      <div
        className={`absolute left-[96px] bottom-[56px] z-20 pointer-events-none transition-opacity duration-600 ${
          showTitle ? 'opacity-100' : 'opacity-0'
        }`}
      >
        <h1 className="text-[64px] font-black text-white leading-none tracking-tight drop-shadow-md">
          {summary.title}
        </h1>
        <p className="text-[32px] font-bold text-white/70 mt-2 drop-shadow">
          {summary.artist}
        </p>
      </div>

      {/* Skip Prompt Bottom Right */}
      {skipLabel && onSkip ? (
        <button
          type="button"
          onClick={onSkip}
          className="absolute right-[96px] bottom-[48px] z-20 flex items-center gap-3 px-5 py-3 rounded-full bg-[rgba(13,11,20,0.85)] border border-white/20 text-white font-bold text-xl hover:border-lime-400 cursor-pointer shadow-lg select-none"
        >
          <span className="w-7 h-7 rounded-full bg-[#39FF14] text-black text-base font-black flex items-center justify-center">
            A
          </span>
          <span>{skipLabel}</span>
        </button>
      ) : null}
    </>
  );
}
