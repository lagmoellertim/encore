import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { MicColor, MicNumber } from '../lib';
import { Glyph, TabTrack, cx } from './components';
import { Emoji } from './emoji';
import { HintBar, MicTag, Overlay } from './kit';
import { Icon } from './icons';
import { micColor } from './mics';
import { moveNames, type NamesDirection } from './namesGrid';
import { OnScreenKeyboard } from './names';
import { EMOJI_CATEGORIES, categoryOf, searchEmojis } from '../../lib/emojis';

/*
 * A player's emoji (2026-12-13): the singer's circle and name on top with No emoji beside them, then a tab track of the
 * categories led by Search (the Library's bar: LB RB walk it, the pill slides), then the chosen category's emojis in a
 * grid of eight that keeps the height of five rows and scrolls past them. Search finds the list's emojis by their
 * words, and any emoji typed or pasted into it (Win + . on a keyboard) can be picked too; its results stand in for a
 * category until another tab is picked. An emoji another singer in the round has is shown but can't be picked.
 */

const EMOJI_COLUMNS = 8;
/** Search's key in the tab track (no category has this name). */
const SEARCH_TAB = '\u0000search';
const CATEGORY_NAMES = EMOJI_CATEGORIES.map((c) => c.name);
const CATEGORY_EMOJIS = EMOJI_CATEGORIES.map((c) => c.emojis.map(([e]) => e));

/** A step in the grid from `at`; up from the top row stays (the tabs are walked with LB RB, not the stick). */
function moveEmoji(at: number, direction: NamesDirection, count: number): number {
  if (count === 0) return at;
  if (at < 0) return 0;
  if (direction === 'up' && at < EMOJI_COLUMNS) return at;
  return moveNames(at, direction, count, 0, EMOJI_COLUMNS);
}

export interface EmojiPickerProps {
  /** Whose emoji this is. */
  name: string;
  mic?: MicNumber;
  color?: MicColor;
  /** Their emoji now, if any. */
  current?: string;
  /** Emojis other singers in this round have, with who has each. */
  taken?: Record<string, string>;
  /** An emoji, or null for none. */
  onPick: (emoji: string | null) => void;
  onClose: () => void;
  /** Opens right after another picker closed (the name picker): no second fade-in, see Overlay. */
  continued?: boolean;
}

export function EmojiPicker({ name, mic, color, current, taken = {}, onPick, onClose, continued }: EmojiPickerProps) {
  const { glyphDevice } = useInputDevice();
  const keyboard = glyphDevice === 'key';
  const [query, setQuery] = useState('');
  const [typing, setTyping] = useState(false);
  const [category, setCategory] = useState(() => Math.max(0, categoryOf(current)));
  const results = useMemo(() => searchEmojis(query), [query]);
  const searching = typing || query !== '';
  const shown = searching ? results : CATEGORY_EMOJIS[category];
  // The focused emoji's place in `shown`; -1 while typing a search, until the pointer or a step picks one.
  const [at, setAt] = useState(() => Math.max(0, CATEGORY_EMOJIS[category].indexOf(current ?? '')));
  const list = useRef<HTMLDivElement | null>(null);
  const field = useRef<HTMLInputElement | null>(null);
  const [more, setMore] = useState({ up: false, down: false });
  const scope = typing ? 'emoji-typing' : 'emoji-picker';

  const focusedEmoji = at >= 0 ? shown[at] : undefined;
  const choose = (k: number) => {
    const emoji = shown[k];
    if (emoji && !taken[emoji]) onPick(emoji);
  };
  const openSearch = () => {
    setTyping(true);
    setAt(-1);
  };
  const openCategory = (i: number) => {
    setTyping(false);
    setQuery('');
    setCategory(i);
    setAt(Math.max(0, CATEGORY_EMOJIS[i].indexOf(current ?? '')));
  };
  // Done with the search: back to the grid, on the first emoji found; an empty search goes back to the category.
  const searched = () => {
    if (!query) return openCategory(category);
    setTyping(false);
    setAt(0);
  };

  const input = { scope: 'emoji-picker', enabled: !typing };
  useAction('move', (dir) => setAt((i) => moveEmoji(i, dir, shown.length)), input);
  useAction('confirm', () => choose(at), input);
  useAction('search', openSearch, input);
  useAction('secondary', () => onPick(null), input);
  // LB RB walk the track: Search, then the categories. LB from the first category opens the search.
  useAction('prev', () => (searching ? undefined : category > 0 ? openCategory(category - 1) : openSearch()), input);
  useAction('next', () => openCategory(searching ? 0 : Math.min(CATEGORY_NAMES.length - 1, category + 1)), input);

  const measure = () => {
    const el = list.current;
    if (!el) return;
    const up = el.scrollTop > 1;
    const down = el.scrollTop + el.clientHeight < el.scrollHeight - 1;
    setMore((m) => (m.up === up && m.down === down ? m : { up, down }));
  };
  useLayoutEffect(() => {
    if (typing && !keyboard) return;
    if (at >= 0) list.current?.querySelector('[data-focus]')?.scrollIntoView({ block: 'nearest' });
    else list.current?.scrollTo({ top: 0 });
    measure();
  }, [at, typing, keyboard, shown]);
  useEffect(() => {
    if (typing && keyboard) field.current?.focus();
  }, [typing, keyboard]);

  // The circle tries the focused emoji on, unless another singer has it.
  const preview = typing && !keyboard ? current : focusedEmoji && !taken[focusedEmoji] ? focusedEmoji : current;
  const empty = query ? `No emoji found for “${query}”` : 'Type to find an emoji';

  return (
    <Overlay
      title={`Emoji for ${name}`}
      scope={scope}
      onClose={typing ? () => (query ? searched() : openCategory(category)) : onClose}
      continued={continued}
    >
      <div className="enck-names enck-emojis" style={{ '--mic': micColor(color) } as CSSProperties}>
        <div className="enck-emojis-head">
          <h2>
            {mic ? <MicTag mic={mic} color={color} variant="dot" size={56} emoji={preview} /> : null}
            <span className="enck-names-label">Emoji for {name}</span>
          </h2>
          {typing ? null : (
            <button
              type="button"
              className={cx('enc-btn enc-pill-btn enck-emojis-none', !current && 'is-current')}
              aria-pressed={!current}
              onClick={() => onPick(null)}
            >
              <Glyph action="secondary" kind="small-box" />
              No emoji
            </button>
          )}
        </div>
        <nav className="enck-emojis-tabs" aria-label="Search and categories">
          <Glyph action="prev" kind="small-box" />
          <TabTrack
            tabs={CATEGORY_NAMES}
            lead={{
              key: SEARCH_TAB,
              content: <Icon name="search" size={20} strokeWidth={2.4} />,
              label: 'Search emojis',
            }}
            active={searching ? SEARCH_TAB : CATEGORY_NAMES[category]}
            onPick={(t) => (t === SEARCH_TAB ? openSearch() : openCategory(CATEGORY_NAMES.indexOf(t)))}
          />
          <Glyph action="next" kind="small-box" />
        </nav>
        {typing ? (
          <>
            <div className="enck-names-field">
              <Icon name="search" size={28} strokeWidth={2.6} className="enck-emojis-field-icon" />
              {keyboard ? (
                <input
                  ref={field}
                  value={query}
                  maxLength={40}
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="Search"
                  aria-label="Search emojis"
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setAt(-1);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      e.stopPropagation();
                      searched();
                    }
                  }}
                />
              ) : (
                <span aria-live="polite">
                  {query}
                  <span className="enck-caret" aria-hidden="true" />
                  {query ? null : <span className="enck-names-placeholder">Search</span>}
                </span>
              )}
            </div>
            {keyboard ? (
              // The emojis found so far, under the field: a click picks one straight away.
              <EmojiGrid
                results={query ? results : []}
                taken={taken}
                current={current}
                at={at}
                list={list}
                more={more}
                onScroll={measure}
                onHover={setAt}
                onChoose={choose}
                empty={empty}
              />
            ) : (
              <OnScreenKeyboard
                scope="emoji-typing"
                onChar={(ch) => setQuery((t) => (t.length < 40 ? t + ch.toLowerCase() : t))}
                onDelete={() => setQuery((t) => t.slice(0, -1))}
                onDone={searched}
              />
            )}
            <HintBar
              hints={
                keyboard
                  ? [{ label: 'Enter  Done' }, { action: 'back', label: 'Back to the emojis' }]
                  : [
                      { action: 'confirm', label: 'Type' },
                      { action: 'menu', label: 'Done' },
                      { action: 'back', label: 'Back to the emojis' },
                    ]
              }
            />
          </>
        ) : (
          <>
            <EmojiGrid
              results={shown}
              taken={taken}
              current={current}
              at={at}
              list={list}
              more={more}
              onScroll={measure}
              onHover={setAt}
              onChoose={choose}
              empty={empty}
            />
            <HintBar
              hints={[
                { action: 'move', label: 'Move' },
                { action: 'confirm', label: 'Choose' },
                { actions: ['prev', 'next'], label: 'Categories' },
                { action: 'search', label: 'Search', onClick: openSearch },
                { action: 'back', label: 'Cancel', onClick: onClose },
              ]}
            />
          </>
        )}
      </div>
    </Overlay>
  );
}

function EmojiGrid({
  results,
  taken,
  current,
  at,
  list,
  more,
  onScroll,
  onHover,
  onChoose,
  empty,
}: {
  results: string[];
  taken: Record<string, string>;
  current?: string;
  /** The focused emoji's place in `results`; outside it when no emoji has the focus. */
  at: number;
  list?: React.RefObject<HTMLDivElement | null>;
  more?: { up: boolean; down: boolean };
  onScroll?: () => void;
  onHover?: (k: number) => void;
  onChoose?: (k: number) => void;
  empty?: string;
}) {
  // Over a focused emoji another singer has: who has it, in a tip above the tile. The tip sits outside the grid, whose
  // scroll and edge fade would clip it, at the tile's place in the grid less how far the grid has scrolled.
  const holder = at >= 0 ? taken[results[at]] : undefined;
  const [tip, setTip] = useState<{ left: number; top: number; below: boolean } | null>(null);
  const place = () => {
    const grid = list?.current;
    const tile = holder ? grid?.querySelector<HTMLElement>('[data-focus]') : null;
    if (!grid || !tile) return setTip(null);
    const top = tile.offsetTop - grid.scrollTop;
    // On the top row the tip goes under the tile, over the next row, rather than across the tabs.
    const below = top < tile.offsetHeight;
    setTip({ left: tile.offsetLeft + tile.offsetWidth / 2, top: below ? top + tile.offsetHeight : top, below });
  };
  useLayoutEffect(place, [holder, at, results, list]);

  if (results.length === 0) return <p className="enck-emojis-empty">{empty ?? 'No emoji found'}</p>;
  return (
    <div className="enck-emojis-gridwrap">
      <div
        ref={list}
        className={cx(
          'enck-names-grid enck-names-list enck-emojis-grid',
          more?.up && 'has-more-up',
          more?.down && 'has-more-down'
        )}
        onScroll={() => {
          onScroll?.();
          place();
        }}
      >
        {results.map((emoji, k) => {
          const holder = taken[emoji];
          return (
            <button
              key={emoji}
              type="button"
              className={cx(
                'enc-btn enck-emoji',
                k === at && 'is-focus',
                emoji === current && 'is-current',
                holder && 'is-taken'
              )}
              {...(k === at ? { 'data-focus': '' } : {})}
              aria-label={holder ? `${emoji}, ${holder} has it` : emoji}
              aria-disabled={holder ? true : undefined}
              onPointerEnter={() => onHover?.(k)}
              onClick={() => onChoose?.(k)}
            >
              <span className="enck-emoji-glyph">
                <Emoji emoji={emoji} />
              </span>
            </button>
          );
        })}
      </div>
      {holder && tip ? (
        <span
          className={cx('enck-emoji-tip', tip.below && 'is-below')}
          role="tooltip"
          style={{ left: tip.left, top: tip.top }}
        >
          Already used by {holder}
        </span>
      ) : null}
    </div>
  );
}
