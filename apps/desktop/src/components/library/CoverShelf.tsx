import { useEffect, useLayoutEffect, useRef, useState, type WheelEvent } from 'react';
import type { LibrarySection, SongSummary } from '../viewTypes';
import type { SongMap } from './libraryGrid';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { ArrivingMark, Marquee, arrivingLine, cx, type ArrivingState } from '../../design-system/encore';
import { ALPHABET } from './songInfo';

export const COLS = 7;

/** A song on its way, as its tile draws it: the job's state and step, or `fresh` just after it came in. */
export interface TileArrival {
  state: ArrivingState;
  step: string;
  fraction?: number;
  /** Came in a moment ago: the ring closes and fades, the cover brightens. */
  fresh?: boolean;
}
/** The grid's row gap (library.css .encl-grid). */
const ROW_GAP = 26;
/** Share of the remaining distance covered each frame: about 0.25 s to settle. */
const GLIDE = 0.2;
/** Wheel lines (Firefox) to pixels. */
const LINE_PX = 40;

/**
 * The shelf as covers, seven to a row, gliding to a pixel scroll position (Encore, 2026-11-14). Moving focus with
 * the pad or keys brings the focused row to second from the top. The wheel and trackpad scroll freely without moving
 * focus, and a clicked song is selected where it stands, scrolling only as far as needed to show it whole.
 *
 * The songs are paged: `total` tiles, of which `songs` holds the ones loaded so far. Only the rows near the view are
 * drawn, and which indices those are is reported (`onVisible`) so the container loads them; a tile not loaded yet is
 * an empty placeholder. On the sectioned sorts (A–Z) the letter rail jumps to a section and lights the focused one.
 * `still` (a canvas frame, Reduce motion) jumps instead of gliding.
 */
export function CoverShelf({
  total,
  songs,
  index,
  sections,
  still,
  onPick,
  onHover,
  active = true,
  onVisible,
  onGliding,
  arrivalOf,
}: {
  total: number;
  songs: SongMap;
  index: number;
  /** The letter sections of an A–Z sort, or none. */
  sections: LibrarySection[];
  still?: boolean;
  onPick: (index: number) => void;
  /** The pointer moved onto a cover: focus follows it, without scrolling (hover sets focus, never scrolls). */
  onHover?: (index: number) => void;
  /** False while another screen has the input: the focused cover isn't marked as the focus. */
  active?: boolean;
  /** The indices drawn now (the rows in view and one either side). */
  onVisible: (indices: number[]) => void;
  /** True while the shelf glides, false once it settles. */
  onGliding?: (gliding: boolean) => void;
  /** The song's download, when it is on its way, failed or just came in (doc-33 part 9). */
  arrivalOf?: (song: SongSummary) => TileArrival | undefined;
}) {
  const row = Math.floor(index / COLS);
  const totalRows = Math.ceil(total / COLS);
  const windowRef = useRef<HTMLDivElement | null>(null);
  const gridRef = useRef<HTMLDivElement | null>(null);
  // Row pitch (tile + gap) and the window's inner height, measured; a guess until the first layout.
  const [pitch, setPitch] = useState(236);
  const [viewH, setViewH] = useState(760);
  const maxY = Math.max(0, totalRows * pitch - ROW_GAP - viewH);

  const [y, setY] = useState(() => Math.max(0, row - 1) * pitch);
  const yRef = useRef(y);
  const target = useRef(y);
  const frame = useRef<number | null>(null);
  const noMotion = useRef(!!still);
  const glidingRef = useRef(onGliding);
  glidingRef.current = onGliding;

  useLayoutEffect(() => {
    const el = windowRef.current;
    if (!el) return;
    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    noMotion.current = !!still || reduce;
    const measure = () => {
      const tile = gridRef.current?.firstElementChild as HTMLElement | null;
      if (tile?.offsetHeight) setPitch(tile.offsetHeight + ROW_GAP);
      setViewH(el.clientHeight - 20);
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [still]);

  const step = () => {
    const d = target.current - yRef.current;
    const next = Math.abs(d) < 0.5 ? target.current : yRef.current + d * GLIDE;
    yRef.current = next;
    setY(next);
    if (next === target.current) {
      frame.current = null;
      // data-moving: the harness waits for a glide to end before it measures (tools.settle)
      delete windowRef.current?.dataset.moving;
      glidingRef.current?.(false);
    } else frame.current = requestAnimationFrame(step);
  };
  const scrollTo = (value: number, instant = false) => {
    target.current = Math.max(0, Math.min(maxY, value));
    // A hidden window draws no frames, so a glide would never move: jump there instead.
    if (instant || noMotion.current || document.hidden) {
      if (frame.current !== null) cancelAnimationFrame(frame.current);
      frame.current = null;
      yRef.current = target.current;
      setY(target.current);
    } else if (frame.current === null && target.current !== yRef.current) {
      if (windowRef.current) windowRef.current.dataset.moving = '';
      glidingRef.current?.(true);
      frame.current = requestAnimationFrame(step);
    }
  };
  useEffect(
    () => () => {
      // Clear the handle too: React's development double mount runs this and mounts again, and a stale handle would
      // stop every later glide from starting.
      if (frame.current !== null) cancelAnimationFrame(frame.current);
      frame.current = null;
    },
    []
  );

  // Focus moved: a click scrolls only as far as needed; the pad puts the row second from the top. A new list (a new
  // total, shelf or sort) starts where its focus is without a glide.
  const clicked = useRef<number | null>(null);
  const hovered = useRef<number | null>(null);
  const lastTotal = useRef(total);
  useLayoutEffect(() => {
    if (lastTotal.current !== total) {
      lastTotal.current = total;
      clicked.current = null;
      scrollTo(Math.max(0, row - 1) * pitch, true);
      return;
    }
    if (hovered.current === index) {
      // Focus followed the pointer: nothing moves.
      hovered.current = null;
      return;
    }
    if (clicked.current === index) {
      clicked.current = null;
      const rowTop = row * pitch;
      const rowBottom = rowTop + pitch - ROW_GAP;
      if (rowTop < target.current) scrollTo(rowTop);
      else if (rowBottom > target.current + viewH) scrollTo(rowBottom - viewH);
    } else {
      scrollTo(Math.max(0, row - 1) * pitch);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [index, total]);

  const onWheel = (e: WheelEvent) => {
    const px = e.deltaMode === 1 ? e.deltaY * LINE_PX : e.deltaY;
    scrollTo(target.current + px);
  };
  const pick = (k: number) => {
    // Clicking the focused song sings it and moves nothing.
    clicked.current = k === index ? null : k;
    onPick(k);
  };

  // Draw the rows in view, plus one above and below, and tell the container which songs those are.
  const firstRow = Math.max(0, Math.floor(y / pitch) - 1);
  const lastRow = Math.min(totalRows, Math.ceil((y + viewH) / pitch) + 1);
  const first = firstRow * COLS;
  const last = Math.min(total, lastRow * COLS);
  const visibleRef = useRef(onVisible);
  visibleRef.current = onVisible;
  useEffect(() => {
    const indices: number[] = [];
    for (let k = first; k < last; k++) indices.push(k);
    visibleRef.current(indices);
  }, [first, last]);

  // The rail: each section's letter, and the one the focused song is in.
  const sectionAt = sections.findIndex((s) => index >= s.offset && index < s.offset + s.count);
  const firstOf = new Map(sections.map((s) => [s.label.toUpperCase(), s.offset] as const));
  const curLetter = sectionAt >= 0 ? sections[sectionAt].label.toUpperCase() : '';

  const tiles = [];
  for (let k = first; k < last; k++) {
    const s = songs.get(k);
    const p = s ? arrivalOf?.(s) : undefined;
    const waiting = !!p && p.state !== 'done';
    tiles.push(
      s ? (
        <button
          key={s.id}
          type="button"
          data-tile-index={k}
          data-arriving={p ? p.state : undefined}
          {...(active && k === index ? { 'data-focus': '' } : {})}
          className={cx(
            'enc-btn encl-tile',
            k === index && 'is-on',
            waiting && 'enck-pending',
            p?.state === 'failed' && 'is-failed',
            p?.state === 'done' && p.fresh && !still && 'encl-arrived'
          )}
          aria-label={
            p && waiting
              ? `${s.title} by ${s.artist}, ${arrivingLine(p.state, p.step, p.fraction, s.artist)}`
              : `${s.title} by ${s.artist}`
          }
          onClick={() => pick(k)}
          onMouseEnter={() => {
            if (k === index || !onHover) return;
            hovered.current = k;
            onHover(k);
          }}
          // A right-click focuses the song under the pointer as hovering does, so nothing moves under its menu. After the
          // wheel the pointer can rest on a song that slid under it, which fires no hover.
          onContextMenu={() => {
            if (k === index || !onHover) return;
            hovered.current = k;
            onHover(k);
          }}
        >
          <span className="enck-arriving-art">
            {s.cover ? (
              <img className="encl-art" src={getMediaUrlSync(s.cover) ?? s.cover} alt="" />
            ) : (
              <span className="encl-art" />
            )}
            {p ? <ArrivingMark state={p.state} fraction={p.fraction} fresh={p.fresh} still={still} /> : null}
          </span>
          <span className="encl-tile-text">
            <span className="encl-tile-title">
              <Marquee active={k === index}>{s.title}</Marquee>
            </span>
            <span className={cx('encl-tile-artist', waiting && 'enck-arriving-step')}>
              {p && waiting ? (
                arrivingLine(p.state, p.step, p.fraction, s.artist)
              ) : (
                <Marquee active={k === index}>{s.artist}</Marquee>
              )}
            </span>
          </span>
        </button>
      ) : (
        <span
          key={`empty-${k}`}
          data-tile-index={k}
          className={cx('encl-tile is-loading', k === index && 'is-on')}
          aria-hidden="true"
        >
          <span className="encl-art" />
          {/* Blank text lines keep a placeholder as tall as a loaded tile, so the measured row pitch is right */}
          <span className="encl-tile-text">
            <span className="encl-tile-title">&nbsp;</span>
            <span className="encl-tile-artist">&nbsp;</span>
          </span>
        </span>
      )
    );
  }

  return (
    <div className="encl-shelf">
      <div id="view" className="encl-window" ref={windowRef} onWheel={onWheel}>
        <div
          ref={gridRef}
          id="content"
          className="encl-grid"
          style={{ transform: `translate3d(0, ${firstRow * pitch - y}px, 0)` }}
        >
          {tiles}
        </div>
      </div>
      {sections.length ? (
        <nav className="encl-rail" aria-label="Jump to letter">
          {ALPHABET.map((ch) => {
            const at = firstOf.get(ch);
            return (
              <button
                key={ch}
                type="button"
                className={cx('enc-btn encl-letter', at !== undefined && 'has-songs', ch === curLetter && 'is-on')}
                onClick={() => at !== undefined && onPick(at)}
              >
                {ch}
              </button>
            );
          })}
        </nav>
      ) : null}
    </div>
  );
}
