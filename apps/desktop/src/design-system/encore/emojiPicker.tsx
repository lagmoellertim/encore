import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { MicColor, MicNumber } from '../lib';
import { cx } from './components';
import { HintBar, MicTag, Overlay } from './kit';
import { Icon } from './icons';
import { micColor } from './mics';
import { moveNames } from './namesGrid';
import { OnScreenKeyboard } from './names';
import { searchEmojis } from '../../lib/emojis';

/*
 * A player's emoji (2026-12-12): Search and No emoji in a row on top, the emojis below in a grid of eight that scrolls
 * past five rows, moved through like the name picker (namesGrid.ts). Search finds the list's emojis by their words,
 * and any emoji typed or pasted into it (Win + . on a keyboard) can be picked too. An emoji another singer in the
 * round has is shown but can't be picked.
 */

const EMOJI_COLUMNS = 8;
const ACTIONS = 2;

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
  const results = useMemo(() => searchEmojis(query), [query]);
  const [at, setAt] = useState(() => {
    const i = current ? results.indexOf(current) : -1;
    return i >= 0 ? ACTIONS + i : ACTIONS;
  });
  const list = useRef<HTMLDivElement | null>(null);
  const field = useRef<HTMLInputElement | null>(null);
  const [more, setMore] = useState({ up: false, down: false });
  const scope = typing ? 'emoji-typing' : 'emoji-picker';

  const focusedEmoji = at >= ACTIONS ? results[at - ACTIONS] : undefined;
  const choose = (i: number) => {
    if (i === 0) setTyping(true);
    else if (i === 1) onPick(null);
    else {
      const emoji = results[i - ACTIONS];
      if (emoji && !taken[emoji]) onPick(emoji);
    }
  };
  // Done with the search: back to the grid, on the first emoji found (or Search when none were).
  const searched = () => {
    setTyping(false);
    setAt(results.length > 0 ? ACTIONS : 0);
  };

  useAction('move', (dir) => setAt((i) => moveNames(i, dir, results.length, ACTIONS, EMOJI_COLUMNS)), {
    scope: 'emoji-picker',
    enabled: !typing,
  });
  useAction('confirm', () => choose(at), { scope: 'emoji-picker', enabled: !typing });
  useAction('search', () => setTyping(true), { scope: 'emoji-picker', enabled: !typing });

  const measure = () => {
    const el = list.current;
    if (!el) return;
    const up = el.scrollTop > 1;
    const down = el.scrollTop + el.clientHeight < el.scrollHeight - 1;
    setMore((m) => (m.up === up && m.down === down ? m : { up, down }));
  };
  useLayoutEffect(() => {
    if (typing && !keyboard) return;
    if (at >= ACTIONS) list.current?.querySelector('[data-focus]')?.scrollIntoView({ block: 'nearest' });
    else list.current?.scrollTo({ top: 0 });
    measure();
  }, [at, typing, keyboard, results.length]);
  useEffect(() => {
    if (typing && keyboard) field.current?.focus();
  }, [typing, keyboard]);

  const preview = typing ? current : (focusedEmoji ?? current);
  const note = focusedEmoji && taken[focusedEmoji] ? `${taken[focusedEmoji]} has this one` : null;

  return (
    <Overlay
      title={`Emoji for ${name}`}
      scope={scope}
      onClose={typing ? () => setTyping(false) : onClose}
      continued={continued}
    >
      <div className="enck-names enck-emojis" style={{ '--mic': micColor(color) } as CSSProperties}>
        <h2>
          {mic ? <MicTag mic={mic} color={color} variant="dot" size={56} emoji={preview} /> : null}
          <span className="enck-names-label">Emoji for {name}</span>
        </h2>
        {typing ? (
          <>
            <div className="enck-names-field">
              {keyboard ? (
                <input
                  ref={field}
                  value={query}
                  maxLength={40}
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="Search, or type an emoji (Win + .)"
                  aria-label="Search emojis"
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setAt(0);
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
                results={results}
                taken={taken}
                current={current}
                at={at - ACTIONS}
                onHover={(k) => setAt(ACTIONS + k)}
                onChoose={(k) => choose(ACTIONS + k)}
                empty={query ? `No emoji found for “${query}”` : undefined}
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
            <div className="enck-names-actions">
              {(['search', 'none'] as const).map((kind, i) => (
                <button
                  key={kind}
                  type="button"
                  className={cx('enc-btn enck-names-item is-type', i === at && 'is-focus')}
                  {...(i === at ? { 'data-focus': '' } : {})}
                  onPointerEnter={() => setAt(i)}
                  onClick={() => choose(i)}
                >
                  {kind === 'search' ? <Icon name="search" size={20} strokeWidth={2.4} /> : null}
                  <span className="enck-names-label">
                    {kind === 'none' ? 'No emoji' : query ? `Search: ${query}` : 'Search'}
                  </span>
                </button>
              ))}
            </div>
            <EmojiGrid
              results={results}
              taken={taken}
              current={current}
              at={at - ACTIONS}
              list={list}
              more={more}
              onScroll={measure}
              onHover={(k) => setAt(ACTIONS + k)}
              onChoose={(k) => choose(ACTIONS + k)}
              empty={query ? `No emoji found for “${query}”` : undefined}
            />
            <p className="enck-emojis-note" aria-live="polite">
              {note ?? ' '}
            </p>
            <HintBar
              hints={[
                { action: 'move', label: 'Move' },
                { action: 'confirm', label: 'Choose' },
                { action: 'search', label: 'Search' },
                { action: 'back', label: 'Cancel' },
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
  if (results.length === 0) return <p className="enck-emojis-empty">{empty ?? 'No emoji found'}</p>;
  return (
    <div
      ref={list}
      className={cx(
        'enck-names-grid enck-names-list enck-emojis-grid',
        more?.up && 'has-more-up',
        more?.down && 'has-more-down'
      )}
      onScroll={onScroll}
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
            {emoji}
          </button>
        );
      })}
    </div>
  );
}
