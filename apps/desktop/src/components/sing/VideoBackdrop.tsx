import { useMemo } from 'react';
import type { SongSummary } from '../../types';

export interface VideoBackdropProps {
  summary: SongSummary;
  videoStreamUrl?: string | null;
}

export function VideoBackdrop({ summary, videoStreamUrl }: VideoBackdropProps) {
  const coverUrl = useMemo(() => {
    if (summary.cover) {
      if (summary.cover.startsWith('http://') || summary.cover.startsWith('https://') || summary.cover.startsWith('data:')) {
        return summary.cover;
      }
      return `@fs${summary.cover}`;
    }
    return null;
  }, [summary.cover]);

  return (
    <div className="absolute inset-0 overflow-hidden pointer-events-none select-none z-0 bg-[#07051A]">
      {/* Blurred cover backdrop */}
      {coverUrl ? (
        <div
          className="absolute inset-[-40px] bg-cover bg-center filter"
          style={{
            backgroundImage: `url("${coverUrl}")`,
            filter: 'blur(26px) brightness(0.55)',
            transform: 'scale(1.08)',
          }}
        />
      ) : (
        <div className="absolute inset-0 bg-gradient-to-b from-[#1C1924] to-[#0A0814]" />
      )}

      {/* Video stream canvas/element if active */}
      {videoStreamUrl ? (
        <div className="absolute inset-0 flex items-center justify-center">
          <img
            src={videoStreamUrl}
            alt=""
            className="max-w-full max-h-full object-contain"
          />
        </div>
      ) : null}

      {/* 8% Scrim */}
      <div className="absolute inset-0 bg-black/8" />
    </div>
  );
}
