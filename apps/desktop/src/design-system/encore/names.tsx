import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { MicColor, MicNumber } from '../lib';
import { Glyph, cx } from './components';
import { HintBar, MicTag, Overlay } from './kit';
import { micColor, micColorName, theMic } from './mics';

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
  /** When given, a name can be taken off the name list: its × with the mouse, Delete (Y on a pad) on the focused one. */
  onDeleteName?: (name: string) => void;
  onClose: () => void;
  /** Opens right after another picker closed (Get Ready's Which mic?): no second fade-in, see Overlay. */
  continued?: boolean;
}

type Item = { kind: 'name'; name: string } | { kind: 'guest' } | { kind: 'type' };

const PICK_COLS = 3;

/** Who sings on this mic: the name list, Guest and Type a name. */
export function NamePicker({
  mic,
  startTyping = false,
  color,
  names,
  current,
  takenBy = {},
  onPick,
  onDeleteName,
  onClose,
  continued,
}: NamePickerProps) {
  const { glyphDevice } = useInputDevice();
  const [typing, setTyping] = useState(startTyping);
  const [text, setText] = useState('');
  const items: Item[] = [
    ...names.map((name) => ({ kind: 'name' as const, name })),
    { kind: 'guest' },
    { kind: 'type' },
  ];
  const [at, setAt] = useState(() => Math.max(0, current ? names.indexOf(current) : 0));
  const field = useRef<HTMLInputElement | null>(null);
  const scope = typing ? 'name-typing' : 'name-picker';

  const choose = (item: Item) => {
    if (item.kind === 'name') onPick(item.name);
    else if (item.kind === 'guest') onPick(null);
    else setTyping(true);
  };
  // The list gets shorter by one; focus stays on the same place (the next name, or Guest).
  const deleteName = (name: string) => {
    onDeleteName?.(name);
    setAt((i) => Math.min(i, items.length - 2));
  };
  const focused = items[Math.min(at, items.length - 1)];
  const canDelete = !!onDeleteName && focused?.kind === 'name';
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
  useAction('search', () => focused?.kind === 'name' && deleteName(focused.name), {
    scope: 'name-picker',
    enabled: !typing && canDelete,
  });

  // On a keyboard the field takes the letters; Enter finishes, Escape goes back to the list.
  const keyboard = glyphDevice === 'key';
  useEffect(() => {
    if (typing && keyboard) field.current?.focus();
  }, [typing, keyboard]);

  return (
    <Overlay
      title={mic ? `Who sings on ${theMic(color)}?` : 'New player'}
      scope={scope}
      onClose={typing && !startTyping ? () => setTyping(false) : onClose}
      continued={continued}
    >
      <div className="enck-names" style={{ '--mic': micColor(color) } as CSSProperties}>
        <h2>
          {mic ? <MicTag mic={mic} color={color} variant="dot" size={48} /> : null}
          {!mic ? 'New player' : typing ? 'Type a name' : `Who sings on ${theMic(color)}?`}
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
                const label = item.kind === 'name' ? item.name : item.kind === 'guest' ? 'Guest' : 'Type a name';
                const elsewhere = item.kind === 'name' ? takenBy[item.name] : undefined;
                const deletable = !!onDeleteName && item.kind === 'name';
                return (
                  <div
                    key={`${item.kind}-${label}`}
                    className={cx('enck-names-cell', deletable && 'is-deletable', i === at && 'is-focus')}
                    onPointerEnter={() => setAt(i)}
                  >
                    <button
                      type="button"
                      className={cx(
                        'enc-btn enck-names-item',
                        `is-${item.kind}`,
                        i === at && 'is-focus',
                        item.kind === 'name' && item.name === current && 'is-current'
                      )}
                      {...(i === at ? { 'data-focus': '' } : {})}
                      onClick={() => choose(item)}
                    >
                      <span className="enck-names-label">{label}</span>
                      {elsewhere ? (
                        <span title={`On ${theMic(elsewhere.color)}`}>
                          <MicTag
                            mic={elsewhere.mic}
                            color={elsewhere.color}
                            variant="dot"
                            size={30}
                            label={`On ${theMic(elsewhere.color)}`}
                          />
                        </span>
                      ) : null}
                    </button>
                    {deletable ? (
                      <button
                        type="button"
                        className="enc-btn enck-names-delete"
                        aria-label={`Delete the name ${label}`}
                        title="Delete name"
                        onClick={() => deleteName(label)}
                      >
                        <svg width="12" height="12" viewBox="0 0 14 14" aria-hidden="true">
                          <path
                            d="M2 2l10 10M12 2 2 12"
                            stroke="currentColor"
                            strokeWidth="2.4"
                            strokeLinecap="round"
                          />
                        </svg>
                      </button>
                    ) : null}
                  </div>
                );
              })}
            </div>
            <HintBar
              hints={[
                { action: 'move', label: 'Move' },
                { action: 'confirm', label: 'Choose' },
                ...(canDelete ? [{ action: 'search' as const, label: 'Delete name' }] : []),
                { action: 'back', label: 'Cancel' },
              ]}
            />
          </>
        )}
      </div>
    </Overlay>
  );
}

export interface MicPickerProps {
  /** The mics to choose from (the free ones), by number. */
  mics: { number: MicNumber; color?: MicColor }[];
  onPick: (mic: MicNumber) => void;
  onClose: () => void;
}

/** Which mic a new singer takes: each free mic as its colour, so whoever holds it finds it at a glance. */
export function MicPicker({ mics, onPick, onClose }: MicPickerProps) {
  const [at, setAt] = useState(0);
  useAction(
    'move',
    (dir) =>
      setAt((i) =>
        Math.max(
          0,
          Math.min(
            mics.length - 1,
            i + (dir === 'left' ? -1 : dir === 'right' ? 1 : dir === 'up' ? -PICK_COLS : PICK_COLS)
          )
        )
      ),
    { scope: 'mic-picker' }
  );
  useAction('confirm', () => mics[at] && onPick(mics[at].number), { scope: 'mic-picker' });

  return (
    <Overlay title="Which mic?" scope="mic-picker" onClose={onClose}>
      <div className="enck-names">
        <h2>Which mic?</h2>
        <div className="enck-names-grid">
          {mics.map((m, i) => (
            <button
              key={m.number}
              type="button"
              className={cx('enc-btn enck-names-item enck-micpick', i === at && 'is-focus')}
              style={{ '--mic': micColor(m.color) } as CSSProperties}
              {...(i === at ? { 'data-focus': '' } : {})}
              onPointerEnter={() => setAt(i)}
              onClick={() => onPick(m.number)}
            >
              <MicTag mic={m.number} color={m.color} variant="dot" size={48} />
              <span className="enck-names-label">{micColorName(m.color)}</span>
            </button>
          ))}
        </div>
        <HintBar
          hints={[
            { action: 'move', label: 'Move' },
            { action: 'confirm', label: 'Choose' },
            { action: 'back', label: 'Cancel' },
          ]}
        />
      </div>
    </Overlay>
  );
}

export interface TextPromptProps {
  title: string;
  /** Shown in the empty field. */
  placeholder: string;
  /** The text the field starts with (a suggestion to keep or change). */
  initial?: string;
  maxLength?: number;
  /** Finishes with the text, trimmed; an empty text doesn't finish. */
  onDone: (text: string) => void;
  onClose: () => void;
}

/**
 * A line of text to type, like the name picker's Type a name: on a keyboard the field takes the typing and Enter
 * finishes; on a pad the letter grid types and its Done (or Start) finishes.
 */
export function TextPrompt({ title, placeholder, initial = '', maxLength = 40, onDone, onClose }: TextPromptProps) {
  const { glyphDevice } = useInputDevice();
  const keyboard = glyphDevice === 'key';
  const [text, setText] = useState(initial);
  const field = useRef<HTMLInputElement | null>(null);
  const done = () => {
    const value = text.trim().replace(/\s+/g, ' ');
    if (value) onDone(value);
  };
  useEffect(() => {
    if (keyboard) field.current?.select();
  }, [keyboard]);

  return (
    <Overlay title={title} scope="text-prompt" onClose={onClose}>
      <div className="enck-names">
        <h2>{title}</h2>
        <div className="enck-names-field">
          {keyboard ? (
            <input
              ref={field}
              value={text}
              maxLength={maxLength}
              spellCheck={false}
              autoComplete="off"
              placeholder={placeholder}
              aria-label={title}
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
              {text ? null : <span className="enck-names-placeholder">{placeholder}</span>}
            </span>
          )}
        </div>
        {keyboard ? null : (
          <OnScreenKeyboard
            scope="text-prompt"
            onChar={(ch) => setText((t) => (t.length < maxLength ? t + ch : t))}
            onDelete={() => setText((t) => t.slice(0, -1))}
            onDone={done}
          />
        )}
        <HintBar
          hints={
            keyboard
              ? [{ label: 'Enter  Done' }, { action: 'back', label: 'Cancel' }]
              : [
                  { action: 'confirm', label: 'Type' },
                  { action: 'menu', label: 'Done' },
                  { action: 'back', label: 'Cancel' },
                ]
          }
        />
      </div>
    </Overlay>
  );
}
