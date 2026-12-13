import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import type { SingLayout } from './singLayout';
import type { SingSource } from './singSource';
import type { SingSong, SingTimelineModel } from './singModel';
import { useClockPosition } from './useClockPosition';
import { displayLine } from './lyricText';
import { cx } from '../../design-system/encore';

/*
 * Sing's lyrics in Encore's language (2026-11-14). When each line shows, the lead-in dots and the gaps follow the
 * earlier lyrics exactly: the line in Bricolage, the sung part wiping from ivory into the logo orange,
 * the next line small in Inter under it.
 *
 * A line never runs past its lane: its type shrinks until it fits, with room on both sides for the lead-in dots
 * when the line gets them (they hang left of the centred line, so the line stays put when they go out).
 */

/** Lead-in width in em: three 0.22em dots, two 0.18em gaps and the 0.4em before the line (sing.css). */
const LEAD_IN_EM = 3 * 0.22 + 2 * 0.18 + 0.4;

type SingLine = SingSong['parts'][number]['lines'][number];
const lineText = (l: SingLine) => displayLine(l.notes.map((n) => n.lyric)).join('');

export function SingLyrics({
  layout,
  song,
  source,
  timeline,
}: {
  layout: SingLayout;
  song: SingSong;
  source: SingSource;
  timeline?: SingTimelineModel | null;
}) {
  const positionMs = useClockPosition(source.clock);
  const firstLineMs = useMemo(() => {
    let min: number | null = null;
    for (const p of song.parts)
      for (const l of p.lines) if (l.notes.length > 0 && (min === null || l.start_ms < min)) min = l.start_ms;
    return min;
  }, [song]);
  const titleUp = positionMs < 4000 && (firstLineMs === null || firstLineMs - positionMs > 1000);
  const currentGap = timeline?.gaps.find((g) => positionMs >= g.start_ms && positionMs < g.end_ms) ?? null;
  // Lines that are shown with lead-in dots, so they keep their room for them once the dots are out.
  const leadInLines = useRef(new Set<string>());

  return (
    <div className="encs-lyrics">
      {layout.lyrics.map((block, idx) => {
        const lines = (song.parts[block.partIndex] || song.parts[0])?.lines || [];
        const act = lines.find((l) => positionMs >= l.start_ms && positionMs <= l.end_ms);
        const nx = lines.find((l) => l.start_ms > positionMs);
        const prev = [...lines].reverse().find((l) => l.end_ms <= positionMs);

        let syllables: { text: string; wipe: number }[] = [];
        let nextText = '';
        let leadIn = 0;
        let shown: SingLine | null = null;
        let hasLeadIn = false;
        const upcoming = (line: SingLine) => {
          shown = line;
          syllables = displayLine(line.notes.map((n) => n.lyric)).map((text) => ({ text, wipe: 0 }));
          const after = lines[lines.indexOf(line) + 1];
          nextText = after ? lineText(after) : '';
        };

        if (act) {
          shown = act;
          const texts = displayLine(act.notes.map((n) => n.lyric));
          syllables = act.notes.map((n, i) => ({
            text: texts[i],
            wipe: Math.min(1, Math.max(0, (positionMs - n.start_ms) / Math.max(1, n.duration_ms))),
          }));
          nextText = nx ? lineText(nx) : '';
        } else if (currentGap?.kind === 'outro') {
          // nothing
        } else if (currentGap && nx && currentGap.end_ms - positionMs <= 5000) {
          upcoming(nx);
          hasLeadIn = true;
          const left = (nx.start_ms - positionMs) / 1000;
          if (left <= 3 && left > 0) leadIn = Math.min(3, Math.max(1, Math.ceil(left)));
        } else if (currentGap) {
          nextText = !titleUp && nx ? lineText(nx) : '';
        } else if (nx) {
          upcoming(nx);
          const rest = prev ? (nx.start_ms - prev.end_ms) / 1000 : nx.start_ms / 1000;
          const left = (nx.start_ms - positionMs) / 1000;
          hasLeadIn = rest >= 3;
          if (rest >= 3 && left <= 3 && left > 0) leadIn = Math.min(3, Math.max(1, Math.ceil(left)));
        }
        if (titleUp && !act) nextText = '';
        const lineKey = shown ? `${block.partIndex}:${shown.start_ms}` : '';
        if (hasLeadIn && lineKey) leadInLines.current.add(lineKey);
        const padX = block.w < 1728 ? 24 : 56;

        return (
          <div
            key={idx}
            className={cx('encs-lyric', block.kind === 'dim' && 'is-dim')}
            style={{
              left: block.x,
              top: block.y,
              width: block.w,
              height: block.h,
              padding: `0 ${padX}px`,
            }}
          >
            <FitLine
              fontSize={block.currentFontSize}
              room={block.w - 2 * padX}
              leadInRoom={leadInLines.current.has(lineKey)}
              leadIn={leadIn}
              syllables={syllables}
            />
            <p className="encs-next" style={{ fontSize: block.nextFontSize, minHeight: block.nextFontSize * 1.25 }}>
              {nextText}
            </p>
          </div>
        );
      })}
    </div>
  );
}

/** The sung line at the largest size up to `fontSize` that fits `room`, with the lead-in's room when it has one. */
function FitLine({
  fontSize,
  room,
  leadInRoom,
  leadIn,
  syllables,
}: {
  fontSize: number;
  room: number;
  leadInRoom: boolean;
  leadIn: number;
  syllables: { text: string; wipe: number }[];
}) {
  const words = useRef<HTMLSpanElement>(null);
  const [size, setSize] = useState(fontSize);
  const text = syllables.map((s) => s.text).join('');
  useLayoutEffect(() => {
    const el = words.current;
    if (!el) return;
    const fit = () => {
      const applied = parseFloat(getComputedStyle(el).fontSize) || fontSize;
      const natural = (el.offsetWidth / applied) * fontSize;
      const need = natural + (leadInRoom ? 2 * LEAD_IN_EM * fontSize : 0);
      const next = need > room && need > 0 ? Math.max(fontSize * 0.4, (fontSize * room) / need) : fontSize;
      setSize((cur) => (Math.abs(cur - next) < 0.5 ? cur : next));
    };
    fit();
    // The display face may still be loading on the first line.
    let live = true;
    void document.fonts?.ready.then(() => live && fit());
    return () => {
      live = false;
    };
  }, [text, fontSize, room, leadInRoom]);

  return (
    <p className="encs-line" style={{ fontSize: size, minHeight: fontSize * 1.15 }}>
      <span className="encs-words" ref={words}>
        {leadIn > 0 ? (
          <span className="encs-leadin" aria-label={`${leadIn}`}>
            {[3, 2, 1].map((n) => (
              <i key={n} className={cx(n <= leadIn && 'is-on')} />
            ))}
          </span>
        ) : null}
        {syllables.map((s, i) => (
          <span key={i} className="encs-syl" data-t={s.text} style={{ '--wipe': `${s.wipe * 100}%` } as CSSProperties}>
            {s.text}
          </span>
        ))}
      </span>
    </p>
  );
}
