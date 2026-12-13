import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import type { SongSummary, StoreSong } from '../viewTypes';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { GhostRow, Glyph, SearchIcon, SourceRow, cardColor, cx, type SourceRowState } from '../../design-system/encore';

export const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
/** Keys after the letters: Space, Delete, Clear. */
export const WIDE_KEYS = ['Space', 'Delete', 'Clear'] as const;
export const KEY_COLS = 7;

/** Focus in search: a key of the letter grid (or the field), or a result row by its key ("lib:<id>", "src:<key>"). */
export type SearchFocus = { zone: 'keys'; key: number } | { zone: 'results'; key: string };

/** The next page of the sources' part loads when focus is this many source rows from its end. */
export const NEAR_END = 5;
/** The results box keeps this padding on each side for the focus ring (library.css .encl-results). */
const RING = 6;
/** A row and its gap, for "near the end" while the wheel scrolls. */
const ROW_STEP = 88;

export const libKey = (s: SongSummary) => `lib:${s.id}`;
export const srcKey = (s: StoreSong) => `src:${s.key}`;

/**
 * Search: your songs, then the songs on your song sources that you don't have, in one list with no cap (doc-33
 * part 9). The sources' part comes a page at a time. On a controller the letters come from an on-screen letter grid;
 * on a keyboard the field is a real text field to type in, and the grid isn't shown.
 *
 * The list moves with translate3d and doesn't follow on its own: the pad and keys move it only as far as needed to
 * show the focused row with its whole ring; hover moves focus without moving it; the wheel scrolls it freely without
 * moving focus, and near the end asks for the next page as focus would. The Library never names a source.
 */
export function SearchPanel({
  query,
  libResults,
  srcResults,
  srcLoading,
  srcMore,
  sourcesReady,
  ownCount,
  stateOf,
  recent,
  focus,
  typing,
  still,
  onType,
  onKey,
  onUseRecent,
  onFocusRow,
  onPickRow,
  onNearEnd,
  onClose,
}: {
  query: string;
  libResults: SongSummary[];
  srcResults: StoreSong[];
  /** A page of the sources' part is on its way (two placeholder rows at the foot). */
  srcLoading: boolean;
  /** More pages can come ("+" on the count). */
  srcMore: boolean;
  /** False with no ready source: no sources part. */
  sourcesReady: boolean;
  /** Your songs, without the ones on their way. */
  ownCount: number | null;
  stateOf: (song: StoreSong) => SourceRowState;
  recent: string[];
  focus: SearchFocus;
  /** True on the keyboard: type into the field, no letter grid. */
  typing: boolean;
  still?: boolean;
  onType: (text: string) => void;
  /** A letter, or one of WIDE_KEYS, by its index in LETTERS then WIDE_KEYS. */
  onKey: (key: number) => void;
  onUseRecent: (text: string) => void;
  /** Hover or a click on a row without focus. */
  onFocusRow: (key: string) => void;
  /** A click on the focused row. */
  onPickRow: (key: string) => void;
  onNearEnd: () => void;
  onClose: () => void;
}) {
  const q = query.trim();
  const keyOn = (k: number) => focus.zone === 'keys' && focus.key === k;
  const focusKey = focus.zone === 'results' ? focus.key : null;
  const field = useRef<HTMLInputElement | null>(null);
  // The field keeps the keyboard while focus is in the field. Once focus moves to a result, the field lets go, so
  // keys reach the app (F favorites the result, Enter sings it) instead of typing into the query.
  useEffect(() => {
    if (!typing) return;
    if (focus.zone === 'results') field.current?.blur();
    else field.current?.focus();
  }, [typing, focus.zone]);

  /* ---- the list ---- */
  const listRef = useRef<HTMLDivElement | null>(null);
  const lastPointer = useRef<{ x: number; y: number } | null>(null);
  const hoverFocus = useRef(false);
  const [listY, setListY] = useState(0);
  const [glide, setGlide] = useState(true);
  // The list shows in the box's height less the ring padding on both sides, and the last row stops a ring's width
  // above the clipped edge.
  const bounds = () => {
    const list = listRef.current;
    const viewH = Math.max(0, (list?.parentElement?.clientHeight ?? 0) - 2 * RING);
    return { list, viewH, maxY: Math.max(0, (list?.scrollHeight ?? 0) + RING - viewH) };
  };
  useEffect(() => setListY(0), [q]);
  useLayoutEffect(() => {
    if (hoverFocus.current) {
      hoverFocus.current = false;
      return;
    }
    const { list, viewH, maxY } = bounds();
    const el = list?.querySelector<HTMLElement>('.encl-result.is-on');
    if (!el) return;
    const first = list?.querySelector('.encl-result:not(.enck-ghost)') === el;
    const top = first ? 0 : el.offsetTop - RING;
    const bottom = el.offsetTop + el.offsetHeight + RING;
    setGlide(true);
    setListY((y) => Math.min(maxY, Math.max(0, top < y ? top : bottom > y + viewH ? bottom - viewH : y)));
  }, [focusKey]);
  // The list got shorter (a new query, a page dropped): stay inside it.
  const rowCount = libResults.length + srcResults.length + (srcLoading ? 2 : 0);
  useLayoutEffect(() => {
    const { maxY } = bounds();
    setListY((y) => Math.min(y, maxY));
  }, [rowCount]);
  const onWheel = (e: { deltaY: number; deltaMode: number }) => {
    const { maxY } = bounds();
    const px = e.deltaMode === 1 ? e.deltaY * 40 : e.deltaY;
    setGlide(false);
    setListY((y) => Math.min(maxY, Math.max(0, y + px)));
    if (px > 0 && maxY - (listY + px) < NEAR_END * ROW_STEP) onNearEnd();
  };
  // Only a moving pointer takes focus: rows sliding under a still pointer (the list scrolling or paging, which also
  // makes the browser send mousemove) don't.
  const rowHandlers = (key: string, on: boolean) => ({
    onMouseMove: (e: { clientX: number; clientY: number }) => {
      const p = lastPointer.current;
      lastPointer.current = { x: e.clientX, y: e.clientY };
      if (on || !p || (p.x === e.clientX && p.y === e.clientY)) return;
      hoverFocus.current = true;
      onFocusRow(key);
    },
    onClick: () => (on ? onPickRow(key) : onFocusRow(key)),
  });

  const libCount = libResults.length;
  const srcCount = `${srcResults.length}${srcMore || srcLoading ? '+' : ''}`;
  const count = !q ? '' : sourcesReady ? `${libCount} yours · ${srcCount} to get` : `${libCount} yours`;
  const firstPage = srcLoading && !srcResults.length;
  // One line at most: "none of yours" only above songs to get; nothing anywhere is one message.
  let line: string | null = null;
  if (q && !libCount) {
    if (!sourcesReady) line = `Nothing matches “${q}”. Songs to get come from the plugins in Settings › Plugins.`;
    else if (srcResults.length)
      line = `None of your ${ownCount != null ? `${ownCount.toLocaleString('en')} ` : ''}songs match “${q}”.`;
    else if (!srcLoading) line = `Nothing matches “${q}”. Try the artist's name, or fewer letters.`;
  }

  return (
    <div className="encl-search" role="search">
      <div className={cx('encl-field', focus.zone === 'results' && 'is-off')}>
        <SearchIcon size={28} color="currentColor" />
        {typing ? (
          <input
            ref={field}
            className="encl-query encl-query-input"
            value={query}
            placeholder="Song or artist"
            aria-label="Song or artist"
            spellCheck={false}
            autoComplete="off"
            maxLength={40}
            onChange={(e) => onType(e.target.value)}
          />
        ) : (
          <span className="encl-query" aria-live="polite">
            <span>{query}</span>
            <span className="encl-caret" aria-hidden="true" />
            {!q ? <span className="encl-placeholder">Song or artist</span> : null}
          </span>
        )}
        <span className="encl-res-count">{count}</span>
        <button type="button" className="enc-btn encl-close" onClick={onClose}>
          <Glyph action="back" />
          Close
        </button>
      </div>

      <div className={cx('encl-search-body', typing && 'is-typing')}>
        {typing ? null : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
            <div className="encl-keys" role="group" aria-label="Letters">
              {LETTERS.map((ch, k) => (
                <button
                  key={ch}
                  type="button"
                  {...(keyOn(k) ? { 'data-focus': '' } : {})}
                  className={cx('enc-btn encl-key', keyOn(k) && 'is-on')}
                  onClick={() => onKey(k)}
                >
                  {ch}
                </button>
              ))}
            </div>
            <div className="encl-wide-keys">
              {WIDE_KEYS.map((label, w) => {
                const k = LETTERS.length + w;
                return (
                  <button
                    key={label}
                    type="button"
                    {...(keyOn(k) ? { 'data-focus': '' } : {})}
                    className={cx('enc-btn encl-wide-key', keyOn(k) && 'is-on')}
                    onClick={() => onKey(k)}
                  >
                    {label === 'Clear' ? null : <Glyph action={label === 'Space' ? 'search' : 'secondary'} />}
                    {label}
                  </button>
                );
              })}
            </div>
            <p className="encl-help">
              Finds your songs and the songs on your song sources as you type. Press ▶ to jump to the results.
            </p>
          </div>
        )}

        <div className="encl-results" aria-label="Results" onWheel={onWheel}>
          <div
            ref={listRef}
            className={cx('encl-list', (!glide || still) && 'is-wheel')}
            style={{ transform: `translate3d(0, ${-listY}px, 0)` }}
          >
            {!q && recent.length ? (
              <div className="encl-recent">
                <span className="encl-overline">Recent searches</span>
                <div>
                  {recent.map((r) => (
                    <button key={r} type="button" className="enc-btn encl-chip" onClick={() => onUseRecent(r)}>
                      {r}
                    </button>
                  ))}
                </div>
              </div>
            ) : null}
            {libCount ? (
              <div className="encl-group">
                <span className="encl-overline">Your songs</span>
                <span className="encl-group-count">{libCount}</span>
              </div>
            ) : null}
            {libResults.map((s) => {
              const key = libKey(s);
              const on = focusKey === key;
              return (
                <button
                  key={key}
                  type="button"
                  {...(on ? { 'data-focus': '' } : {})}
                  data-row-key={key}
                  className={cx('enc-btn encl-result', on && 'is-on')}
                  style={{ '--song-of-row': cardColor(s) } as CSSProperties}
                  {...rowHandlers(key, on)}
                >
                  {s.cover ? (
                    <img src={getMediaUrlSync(s.cover) ?? s.cover} alt="" />
                  ) : (
                    <span style={{ width: 60, height: 60 }} />
                  )}
                  <span className="encl-result-text">
                    <span className="encl-result-title">{s.title}</span>
                    <span className="encl-result-sub">{[s.artist, s.genre].filter(Boolean).join(' · ')}</span>
                  </span>
                  <span className="encl-result-mode">{s.is_duet ? 'Solo · Duet' : 'Solo'}</span>
                </button>
              );
            })}
            {line ? <div className="encl-none">{line}</div> : null}
            {sourcesReady && q && (srcResults.length || (srcLoading && !firstPage) || (firstPage && libCount)) ? (
              <div className="encl-group">
                <span className="encl-overline">On your song sources</span>
                <span className="encl-group-count">{srcCount}</span>
              </div>
            ) : null}
            {srcResults.map((s) => {
              const key = srcKey(s);
              const on = focusKey === key;
              return (
                <SourceRow
                  key={key}
                  cover={s.cover}
                  title={s.title}
                  // No source name: search speaks of "your song sources", never of a site.
                  sub={[s.artist, s.year].filter(Boolean).join(' · ')}
                  state={stateOf(s)}
                  on={on}
                  focused={on}
                  color={cardColor(s.color)}
                  {...rowHandlers(key, on)}
                />
              );
            })}
            {sourcesReady && q && srcLoading ? (
              <>
                <GhostRow />
                <GhostRow />
              </>
            ) : null}
          </div>
        </div>
      </div>
    </div>
  );
}
