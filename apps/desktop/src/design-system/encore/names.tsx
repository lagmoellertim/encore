import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { MicColor, MicNumber } from '../lib';
import { Glyph, cx } from './components';
import { HintBar, Overlay } from './kit';
import { micColor } from './mics';

/*
 * Picking who sings (2026-11-15): the name picker Get Ready and Results share, and the on-screen keyboard it types
 * new names with. On a keyboard the field takes the typing; on a pad the letter grid does (the Library search's
 * grid). A name other mics have shows their mic, and picking it moves that singer here.
 */

const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
const WIDE = ['Space', 'Delete', 'Done'] as const;
const COLS = 7;

/** The letter grid for pad text entry: A–Z in rows of seven, then Space, Delete and Done. */
export function OnScreenKeyboard({
  scope,
  onChar,
  onDelete,
  onDone,
}: {
  scope: string;
  onChar: (ch: string) => void;
  onDelete: () => void;
  onDone: () => void;
}) {
  const [at, setAt] = useState(0);
  const total = LETTERS.length + WIDE.length;
  const press = (k: number) => {
    if (k < LETTERS.length) onChar(LETTERS[k]);
    else if (WIDE[k - LETTERS.length] === 'Space') onChar(' ');
    else if (WIDE[k - LETTERS.length] === 'Delete') onDelete();
    else onDone();
  };
  useAction(
    'move',
    (dir) =>
      setAt((k) => {
        const inWide = k >= LETTERS.length;
        if (dir === 'left') return Math.max(0, k - 1);
        if (dir === 'right') return Math.min(total - 1, k + 1);
        if (dir === 'up')
          return inWide
            ? Math.min(LETTERS.length - 1, LETTERS.length - COLS + (k - LETTERS.length) * 2)
            : Math.max(0, k - COLS);
        if (inWide) return k;
        return k + COLS < LETTERS.length
          ? k + COLS
          : LETTERS.length + Math.min(WIDE.length - 1, Math.floor((k % COLS) / 3));
      }),
    { scope }
  );
  useAction('confirm', () => press(at), { scope });
  useAction('search', () => onChar(' '), { scope });
  useAction('secondary', onDelete, { scope });
  useAction('menu', onDone, { scope });
  return (
    <div className="enck-osk" role="group" aria-label="Letters">
      <div className="enck-osk-letters">
        {LETTERS.map((ch, k) => (
          <button
            key={ch}
            type="button"
            className={cx('enc-btn enck-osk-key', k === at && 'is-focus')}
            {...(k === at ? { 'data-focus': '' } : {})}
            onClick={() => press(k)}
          >
            {ch}
          </button>
        ))}
      </div>
      <div className="enck-osk-wide">
        {WIDE.map((label, w) => {
          const k = LETTERS.length + w;
          return (
            <button
              key={label}
              type="button"
              className={cx('enc-btn enck-osk-key is-wide', k === at && 'is-focus', label === 'Done' && 'is-done')}
              {...(k === at ? { 'data-focus': '' } : {})}
              onClick={() => press(k)}
            >
              <Glyph action={label === 'Space' ? 'search' : label === 'Delete' ? 'secondary' : 'menu'} />
              {label}
            </button>
          );
        })}
      </div>
    </div>
  );
}

export interface NamePickerProps {
  /** The mic being named; absent when adding a player to the list (Get Ready's New player). */
  mic?: MicNumber;
  /** Opens straight on Type a name. */
  startTyping?: boolean;
  color?: MicColor;
  /** The name list, most recently used first. */
  names: string[];
  /** Who is on this mic now, if anyone. */
  current?: string | null;
  /** Names other mics have, with their mic, so picking one shows where it comes from. */
  takenBy?: Record<string, { mic: MicNumber; color?: MicColor }>;
  /** A name, or null for Guest. */
  onPick: (name: string | null) => void;
  /** Shown as the last choice when given (Get Ready: take the singer out of the song). */
  onRemove?: () => void;
  onClose: () => void;
}

type Item = { kind: 'name'; name: string } | { kind: 'guest' } | { kind: 'type' } | { kind: 'remove' };

const PICK_COLS = 3;

/** Who sings on this mic: the name list, Guest, Type a name, and Remove when it applies. */
export function NamePicker({
  mic,
  startTyping = false,
  color,
  names,
  current,
  takenBy = {},
  onPick,
  onRemove,
  onClose,
}: NamePickerProps) {
  const { glyphDevice } = useInputDevice();
  const [typing, setTyping] = useState(startTyping);
  const [text, setText] = useState('');
  const items: Item[] = [
    ...names.map((name) => ({ kind: 'name' as const, name })),
    { kind: 'guest' },
    { kind: 'type' },
    ...(onRemove ? [{ kind: 'remove' as const }] : []),
  ];
  const [at, setAt] = useState(() => Math.max(0, current ? names.indexOf(current) : 0));
  const field = useRef<HTMLInputElement | null>(null);
  const scope = typing ? 'name-typing' : 'name-picker';

  const choose = (item: Item) => {
    if (item.kind === 'name') onPick(item.name);
    else if (item.kind === 'guest') onPick(null);
    else if (item.kind === 'remove') onRemove?.();
    else setTyping(true);
  };
  const done = () => {
    const name = text.trim().replace(/\s+/g, ' ');
    if (name) onPick(name);
  };

  useAction(
    'move',
    (dir) =>
      setAt((i) =>
        Math.max(
          0,
          Math.min(
            items.length - 1,
            i + (dir === 'left' ? -1 : dir === 'right' ? 1 : dir === 'up' ? -PICK_COLS : PICK_COLS)
          )
        )
      ),
    { scope: 'name-picker', enabled: !typing }
  );
  useAction('confirm', () => choose(items[at]), { scope: 'name-picker', enabled: !typing });

  // On a keyboard the field takes the letters; Enter finishes, Escape goes back to the list.
  const keyboard = glyphDevice === 'key';
  useEffect(() => {
    if (typing && keyboard) field.current?.focus();
  }, [typing, keyboard]);

  return (
    <Overlay
      title={mic ? `Who sings on Mic ${mic}?` : 'New player'}
      scope={scope}
      onClose={typing && !startTyping ? () => setTyping(false) : onClose}
    >
      <div className="enck-names" style={{ '--mic': micColor(color) } as CSSProperties}>
        <h2>
          {mic ? <span className="enck-names-mic">{mic}</span> : null}
          {!mic ? 'New player' : typing ? 'Type a name' : `Who sings on Mic ${mic}?`}
        </h2>
        {typing ? (
          <>
            <div className="enck-names-field">
              {keyboard ? (
                <input
                  ref={field}
                  value={text}
                  maxLength={24}
                  spellCheck={false}
                  autoComplete="off"
                  placeholder="Name"
                  aria-label="Name"
                  onChange={(e) => setText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') {
                      e.preventDefault();
                      e.stopPropagation();
                      done();
                    }
                  }}
                />
              ) : (
                <span aria-live="polite">
                  {text}
                  <span className="enck-caret" aria-hidden="true" />
                  {text ? null : <span className="enck-names-placeholder">Name</span>}
                </span>
              )}
            </div>
            {keyboard ? null : (
              <OnScreenKeyboard
                scope="name-typing"
                onChar={(ch) => setText((t) => (t.length < 24 ? t + ch : t))}
                onDelete={() => setText((t) => t.slice(0, -1))}
                onDone={done}
              />
            )}
            <HintBar
              hints={
                keyboard
                  ? [{ label: 'Enter  Done' }, { action: 'back', label: startTyping ? 'Cancel' : 'Back to the list' }]
                  : [
                      { action: 'confirm', label: 'Type' },
                      { action: 'menu', label: 'Done' },
                      { action: 'back', label: startTyping ? 'Cancel' : 'Back to the list' },
                    ]
              }
            />
          </>
        ) : (
          <>
            <div className="enck-names-grid">
              {items.map((item, i) => {
                const label =
                  item.kind === 'name'
                    ? item.name
                    : item.kind === 'guest'
                      ? 'Guest'
                      : item.kind === 'type'
                        ? 'Type a name'
                        : 'Remove from song';
                const elsewhere = item.kind === 'name' ? takenBy[item.name] : undefined;
                return (
                  <button
                    key={`${item.kind}-${label}`}
                    type="button"
                    className={cx(
                      'enc-btn enck-names-item',
                      `is-${item.kind}`,
                      i === at && 'is-focus',
                      item.kind === 'name' && item.name === current && 'is-current'
                    )}
                    {...(i === at ? { 'data-focus': '' } : {})}
                    onPointerEnter={() => setAt(i)}
                    onClick={() => choose(item)}
                  >
                    <span className="enck-names-label">{label}</span>
                    {elsewhere ? (
                      <span
                        className="enck-names-on"
                        style={{ '--mic': micColor(elsewhere.color) } as CSSProperties}
                        title={`On Mic ${elsewhere.mic}`}
                      >
                        {elsewhere.mic}
                      </span>
                    ) : null}
                  </button>
                );
              })}
            </div>
            <HintBar
              hints={[
                { action: 'move', label: 'Move' },
                { action: 'confirm', label: 'Choose' },
                { action: 'back', label: 'Cancel' },
              ]}
            />
          </>
        )}
      </div>
    </Overlay>
  );
}
