import type { SingLayout } from './singLayout';
import type { Song } from '../../types';
import { LyricLine } from '../../design-system';

export interface SingLyricsProps {
  layout: SingLayout;
  song: Song;
  positionMs: number;
}

export function SingLyrics({ layout, song, positionMs }: SingLyricsProps) {
  return (
    <div className="absolute inset-0 pointer-events-none z-10 select-none">
      {layout.lyrics.map((block, idx) => {
        const part = song.parts[block.partIndex] || song.parts[0];
        const lines = part?.lines || [];

        const activeLine = lines.find(
          (l) => positionMs >= l.start_ms && positionMs <= l.end_ms
        );
        const nextLine = lines.find((l) => l.start_ms > positionMs);

        // Calculate lead-in dots for next line if within 3s
        let leadIn = 0;
        if (!activeLine && nextLine) {
          const diffSec = (nextLine.start_ms - positionMs) / 1000;
          if (diffSec <= 3 && diffSec > 0) {
            leadIn = Math.min(3, Math.max(1, 4 - Math.ceil(diffSec)));
          }
        }

        const syllables = activeLine
          ? activeLine.notes.map((n) => {
              const start = n.start_ms;
              const dur = Math.max(1, n.duration_ms);
              const wipe = Math.min(1, Math.max(0, (positionMs - start) / dur));
              return {
                text: n.lyric,
                wipe,
              };
            })
          : nextLine
          ? nextLine.notes.map((n) => ({ text: n.lyric, wipe: 0 }))
          : [];

        const nextText = activeLine && nextLine ? nextLine.notes.map((n) => n.lyric).join('') : '';

        return (
          <div
            key={idx}
            className={`absolute flex flex-col justify-center transition-opacity ${
              block.kind === 'dim' ? 'opacity-50' : 'opacity-100'
            }`}
            style={{
              left: block.x,
              top: block.y,
              width: block.w,
              height: block.h,
              padding: block.w < 1728 ? '0 24px' : '0 56px',
            }}
          >
            <LyricLine
              syllables={syllables}
              next={nextText}
              leadIn={leadIn}
              size={block.currentFontSize}
              nextSize={block.nextFontSize}
              height={block.h}
            />
          </div>
        );
      })}
    </div>
  );
}
