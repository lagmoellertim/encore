import { useCallback, useMemo } from 'react';
import type { OverviewLayout } from './singLayout';
import type { SingSource } from './singSource';
import { useSource } from '../../lib/source';
import type { SingSong } from './singModel';

export interface SongOverviewProps {
  layout: OverviewLayout;
  song: SingSong;
  source: SingSource;
  onSeek?: (positionMs: number) => void;
}

export function SongOverview({ layout, song, source, onSeek }: SongOverviewProps) {
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);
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

  // Compute gold notes across all parts
  const goldenNotes = useMemo(() => {
    const gold: [number, number][] = [];
    for (const part of song.parts) {
      for (const line of part.lines) {
        for (const note of line.notes) {
          if (note.note_type === 'Golden') {
            gold.push([note.start_ms, note.end_ms]);
          }
        }
      }
    }
    return gold;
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
        {/* Layer 1: Coming (faint) phrases and gold notes across whole track */}
        <div className="absolute inset-0 pointer-events-none">
          {phrases.map(([start, end], idx) => {
            const leftPct = (start / totalMs) * 100;
            const widthPct = Math.max(0.2, ((end - start) / totalMs) * 100);
            return (
              <div
                key={`faint-${idx}`}
                className="absolute top-[3px] bottom-[3px] rounded-full"
                style={{
                  left: `${leftPct}%`,
                  width: `${widthPct}%`,
                  backgroundColor: 'rgba(245, 242, 250, 0.38)',
                }}
              />
            );
          })}
          {goldenNotes.map(([start, end], idx) => {
            const leftPct = (start / totalMs) * 100;
            const widthPct = Math.max(0.15, ((end - start) / totalMs) * 100);
            return (
              <div
                key={`gold-faint-${idx}`}
                className="absolute top-[3px] bottom-[3px] rounded-sm"
                style={{
                  left: `${leftPct}%`,
                  width: `${widthPct}%`,
                  backgroundColor: 'rgba(255, 201, 77, 0.62)',
                }}
              />
            );
          })}
        </div>

        {/* Layer 2: Passed (solid) phrases and gold notes clipped to marker */}
        <div
          className="absolute inset-y-0 left-0 overflow-hidden pointer-events-none"
          style={{ width: `${markerPct}%` }}
        >
          <div
            className="relative h-full"
            style={{ width: `${layout.w}px` }}
          >
            {phrases.map(([start, end], idx) => {
              const leftPct = (start / totalMs) * 100;
              const widthPct = Math.max(0.2, ((end - start) / totalMs) * 100);
              return (
                <div
                  key={`solid-${idx}`}
                  className="absolute top-[3px] bottom-[3px] rounded-full"
                  style={{
                    left: `${leftPct}%`,
                    width: `${widthPct}%`,
                    backgroundColor: '#F5F2FA',
                  }}
                />
              );
            })}
            {goldenNotes.map(([start, end], idx) => {
              const leftPct = (start / totalMs) * 100;
              const widthPct = Math.max(0.15, ((end - start) / totalMs) * 100);
              return (
                <div
                  key={`gold-solid-${idx}`}
                  className="absolute top-[3px] bottom-[3px] rounded-sm"
                  style={{
                    left: `${leftPct}%`,
                    width: `${widthPct}%`,
                    backgroundColor: '#FFC94D',
                  }}
                />
              );
            })}
          </div>
        </div>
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
