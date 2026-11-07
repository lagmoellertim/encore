import { useCallback, useMemo } from 'react';
import type { OverviewLayout } from './singLayout';
import type { Song } from '../../types';

export interface SongOverviewProps {
  layout: OverviewLayout;
  song: Song;
  positionMs: number;
  durationMs: number;
  onSeek?: (positionMs: number) => void;
}

export function SongOverview({
  layout,
  song,
  positionMs,
  durationMs,
  onSeek,
}: SongOverviewProps) {
  const totalMs = durationMs || song.total_duration_ms || 1;

  // Compute merged phrases across all parts
  const phrases = useMemo(() => {
    const intervals: [number, number][] = [];
    for (const part of song.parts) {
      for (const line of part.lines) {
        if (line.notes.length > 0) {
          intervals.push([line.start_ms, line.end_ms]);
        }
      }
    }
    intervals.sort((a, b) => a[0] - b[0]);
    const merged: [number, number][] = [];
    for (const [start, end] of intervals) {
      const last = merged[merged.length - 1];
      if (last && start - last[1] < 250) {
        last[1] = Math.max(last[1], end);
      } else {
        merged.push([start, end]);
      }
    }
    return merged;
  }, [song]);

  const handleClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (!onSeek) return;
      const rect = e.currentTarget.getBoundingClientRect();
      const clickX = e.clientX - rect.left;
      const ratio = Math.max(0, Math.min(1, clickX / rect.width));
      onSeek(ratio * totalMs);
    },
    [onSeek, totalMs]
  );

  const markerPct = Math.max(0, Math.min(100, (positionMs / totalMs) * 100));

  return (
    <div
      className="absolute cursor-pointer select-none group z-20 flex items-center"
      style={{
        left: layout.x,
        top: layout.y - 7,
        width: layout.w,
        height: layout.h + 14, // 28px click target
      }}
      onClick={handleClick}
      role="slider"
      aria-label="Song progress overview"
      aria-valuemin={0}
      aria-valuemax={totalMs}
      aria-valuenow={positionMs}
    >
      {/* 14px track */}
      <div
        className="w-full relative rounded-full overflow-hidden"
        style={{
          height: layout.h,
          backgroundColor: 'rgba(13, 11, 20, 0.68)',
        }}
      >
        {/* Phrases */}
        {phrases.map(([start, end], idx) => {
          const leftPct = (start / totalMs) * 100;
          const widthPct = Math.max(0.2, ((end - start) / totalMs) * 100);
          const isPassed = end <= positionMs;
          const isCurrent = start <= positionMs && end > positionMs;

          return (
            <div
              key={idx}
              className="absolute top-[3px] bottom-[3px] rounded-full transition-colors"
              style={{
                left: `${leftPct}%`,
                width: `${widthPct}%`,
                backgroundColor: isPassed
                  ? '#F5F2FA'
                  : isCurrent
                  ? 'rgba(245, 242, 250, 0.7)'
                  : 'rgba(245, 242, 250, 0.38)',
              }}
            />
          );
        })}

        {/* Passed progress mask */}
        <div
          className="absolute inset-y-0 left-0 bg-white/10 pointer-events-none"
          style={{ width: `${markerPct}%` }}
        />
      </div>

      {/* White marker with dark border */}
      <div
        className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 pointer-events-none"
        style={{ left: `${markerPct}%` }}
      >
        <div className="w-[7px] h-[22px] bg-[rgba(13,11,20,0.85)] rounded-sm flex items-center justify-center">
          <div className="w-[4px] h-[18px] bg-white rounded-[1px]" />
        </div>
      </div>
    </div>
  );
}
