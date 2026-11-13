import { useMemo } from 'react';
import type { SingLayout } from './singLayout';
import type { SingSource } from './singSource';
import { useClockPosition } from './useClockPosition';
import type { SingSong, SingTimelineModel } from './singModel';
import { LyricLine } from '../../design-system';
import { displayLine } from './lyricText';

type SingLine = SingSong['parts'][number]['lines'][number];

/** The line as shown, tildes and all fixed up. */
const lineText = (l: SingLine) => displayLine(l.notes.map((n) => n.lyric)).join('');

export interface SingLyricsProps {
  layout: SingLayout;
  song: SingSong;
  /** The syllable wipe moves every display frame, so the lyrics read the smooth clock. */
  source: SingSource;
  timeline?: SingTimelineModel | null;
}

export function SingLyrics({ layout, song, source, timeline }: SingLyricsProps) {
  const positionMs = useClockPosition(source.clock);
  // First sung note across the entire song (for title suppression)
  const firstSongLineStartMs = useMemo(() => {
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

  const titleUp =
    positionMs < 4000 &&
    (firstSongLineStartMs === null || firstSongLineStartMs - positionMs > 1000);

  const currentGap = useMemo(() => {
    if (!timeline?.gaps) return null;
    return (
      timeline.gaps.find((g) => positionMs >= g.start_ms && positionMs < g.end_ms) || null
    );
  }, [timeline, positionMs]);

  return (
    <div className="absolute inset-0 pointer-events-none z-10 select-none">
      {layout.lyrics.map((block, idx) => {
        const part = song.parts[block.partIndex] || song.parts[0];
        const lines = part?.lines || [];

        const act = lines.find(
          (l) => positionMs >= l.start_ms && positionMs <= l.end_ms
        );
        const nx = lines.find((l) => l.start_ms > positionMs);
        const prev = [...lines].reverse().find((l) => l.end_ms <= positionMs);

        let mode: 'line' | 'up' | 'blank' = 'blank';
        let syllables: { text: string; wipe?: number }[] = [];
        let nextText = '';
        let leadIn = 0;

        if (act) {
          mode = 'line';
          const texts = displayLine(act.notes.map((n) => n.lyric));
          syllables = act.notes.map((n, i) => {
            const start = n.start_ms;
            const dur = Math.max(1, n.duration_ms);
            const wipe = Math.min(1, Math.max(0, (positionMs - start) / dur));
            return {
              text: texts[i],
              wipe,
            };
          });
          nextText = nx ? lineText(nx) : '';
        } else if (currentGap && currentGap.kind === 'outro') {
          mode = 'blank';
          syllables = [];
          nextText = '';
        } else if (currentGap && nx && currentGap.end_ms - positionMs <= 5000) {
          // Last 5 seconds of a gap > 10s: upcoming line appears in main position
          mode = 'up';
          syllables = displayLine(nx.notes.map((n) => n.lyric)).map((text) => ({ text, wipe: 0 }));
          const after = lines[lines.indexOf(nx) + 1];
          nextText = after ? lineText(after) : '';
          const leftSec = (nx.start_ms - positionMs) / 1000;
          if (leftSec <= 3 && leftSec > 0) {
            leadIn = Math.min(3, Math.max(1, Math.ceil(leftSec)));
          }
        } else if (currentGap) {
          // Gap > 10s with > 5s remaining: only next line shows small (unless title is showing)
          mode = 'blank';
          syllables = [];
          nextText = !titleUp && nx ? lineText(nx) : '';
        } else if (nx) {
          // Normal inter-line space
          mode = 'up';
          syllables = displayLine(nx.notes.map((n) => n.lyric)).map((text) => ({ text, wipe: 0 }));
          const after = lines[lines.indexOf(nx) + 1];
          nextText = after ? lineText(after) : '';

          // Lead-in dots count last 3s before a line that follows a rest (>= 3s)
          const restSec = prev ? (nx.start_ms - prev.end_ms) / 1000 : nx.start_ms / 1000;
          const leftSec = (nx.start_ms - positionMs) / 1000;
          if (restSec >= 3 && leftSec <= 3 && leftSec > 0) {
            leadIn = Math.min(3, Math.max(1, Math.ceil(leftSec)));
          }
        } else {
          mode = 'blank';
          syllables = [];
          nextText = '';
        }

        // Title preview suppression
        if (titleUp && mode !== 'line') {
          nextText = '';
        }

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
