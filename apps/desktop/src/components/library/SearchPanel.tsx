import { useEffect, useRef, type CSSProperties } from 'react';
import type { SongSummary } from '../viewTypes';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { Glyph, SearchIcon, cardColor, cx } from '../../design-system/encore';

export const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
/** Keys after the letters: Space, Delete, Clear. */
export const WIDE_KEYS = ['Space', 'Delete', 'Clear'] as const;
export const KEY_COLS = 7;

export type SearchFocus = { zone: 'keys'; key: number } | { zone: 'results'; row: number };

/**
 * Search: live results by title or artist, recent searches while it is empty. On a controller the letters come from
 * an on-screen letter grid; on a keyboard the field is a real text field to type in, and the grid isn't shown.
 */
export function SearchPanel({
  query,
  results,
  recent,
  focus,
  typing,
  onType,
  onKey,
  onUseRecent,
  onPickResult,
  onClose,
}: {
  query: string;
  results: SongSummary[];
  recent: string[];
  focus: SearchFocus;
  /** True on the keyboard: type into the field, no letter grid. */
  typing: boolean;
  onType: (text: string) => void;
  /** A letter, or one of WIDE_KEYS, by its index in LETTERS then WIDE_KEYS. */
  onKey: (key: number) => void;
  onUseRecent: (text: string) => void;
  onPickResult: (song: SongSummary) => void;
  onClose: () => void;
}) {
  const empty = !query.trim();
  const keyOn = (k: number) => focus.zone === 'keys' && focus.key === k;
  const field = useRef<HTMLInputElement | null>(null);
  // The field keeps the keyboard while focus is in the field. Once focus moves to a result, the field lets go, so
  // keys reach the app (F favorites the result, Enter sings it) instead of typing into the query.
  useEffect(() => {
    if (!typing) return;
    if (focus.zone === 'results') field.current?.blur();
    else field.current?.focus();
  }, [typing, focus.zone]);

  return (
    <div className="encl-search" role="search">
      <div className="encl-field">
        <SearchIcon size={28} color="#F4EFE6" />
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
            {empty ? <span className="encl-placeholder">Song or artist</span> : null}
          </span>
        )}
        <span className="encl-res-count">
          {empty ? '' : `${results.length} ${results.length === 1 ? 'song' : 'songs'}`}
        </span>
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
              Matches titles and artists as you type, so two or three letters are usually enough. Press ▶ to jump to the
              results.
            </p>
          </div>
        )}

        <div className="encl-results" aria-label="Results">
          {results.map((s, row) => (
            <button
              key={s.id}
              type="button"
              className={cx('enc-btn encl-result', focus.zone === 'results' && focus.row === row && 'is-on')}
              {...(focus.zone === 'results' && focus.row === row ? { 'data-focus': '' } : {})}
              style={{ '--song-of-row': cardColor(s) } as CSSProperties}
              onClick={() => onPickResult(s)}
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
          ))}
          {!empty && results.length === 0 ? (
            <div className="encl-no-results">Nothing matches “{query}”. Try fewer letters, or the artist's name.</div>
          ) : null}
          {empty ? (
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
        </div>
      </div>
    </div>
  );
}
