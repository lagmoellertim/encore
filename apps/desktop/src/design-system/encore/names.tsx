import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { MicColor, MicNumber } from '../lib';
import { Glyph, cx } from './components';
import { Emoji } from './emoji';
import { HintBar, MicTag, Overlay } from './kit';
import { Icon } from './icons';
import { micColor, micColorName, theMic } from './mics';
import { afterDelete, moveNames, startOfNames } from './namesGrid';
import { useSource, type Source } from '../../lib/source';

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
  /** When given, a third action, Change mic, hands this singer another mic (Get Ready). */
  onChangeMic?: () => void;
  /** The current singer's emoji, shown in the mic's circle. */
  emoji?: string;
  /** When given (a named singer is on the mic), an Emoji action picks theirs (Get Ready). */
  onEmoji?: () => void;
}

type Item = { kind: 'name'; name: string } | { kind: 'guest' } | { kind: 'type' } | { kind: 'mic' } | { kind: 'emoji' };
type ActionKind = 'type' | 'guest' | 'emoji' | 'mic';
const ACTION_LABEL: Record<ActionKind, string> = {
  type: 'New name',
  guest: 'Guest',
  emoji: 'Emoji',
  mic: 'Change mic',
};

const PICK_COLS = 3;

/** The plus on New name. */
function Plus() {
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
      <path d="M9 2v14M2 9h14" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" />
    </svg>
  );
}

/**
 * Who sings on this mic: New name and Guest in a row on top, the saved names below in a grid of four that scrolls past
 * five rows (namesGrid.ts moves through both).
 */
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
  onChangeMic,
  emoji,
  onEmoji,
}: NamePickerProps) {
  const { glyphDevice } = useInputDevice();
  const [typing, setTyping] = useState(startTyping);
  const [text, setText] = useState('');
  // In the order namesGrid.ts counts them: the actions (New name, Guest, Emoji, Change mic), then the names.
  const actions: ActionKind[] = [
    'type',
    'guest',
    ...(onEmoji ? (['emoji'] as const) : []),
    ...(onChangeMic ? (['mic'] as const) : []),
  ];
  const items: Item[] = [
    ...actions.map((kind) => ({ kind })),
    ...names.map((name) => ({ kind: 'name' as const, name })),
  ];
  const [at, setAt] = useState(() => startOfNames(names, current, actions.length));
  const list = useRef<HTMLDivElement | null>(null);
  // Which edges of the scrolling list have more names past them (a fade marks each).
  const [more, setMore] = useState({ up: false, down: false });
  const field = useRef<HTMLInputElement | null>(null);
  const scope = typing ? 'name-typing' : 'name-picker';

  const choose = (item: Item) => {
    if (item.kind === 'name') onPick(item.name);
    else if (item.kind === 'guest') onPick(null);
    else if (item.kind === 'mic') onChangeMic?.();
    else if (item.kind === 'emoji') onEmoji?.();
    else setTyping(true);
  };
  // The list gets shorter by one; focus stays on the same place (the next name, or New name when none are left).
  const deleteName = (name: string) => {
    onDeleteName?.(name);
    setAt((i) => afterDelete(i, names.length, actions.length));
  };
  const focused = items[Math.min(at, items.length - 1)];
  const canDelete = !!onDeleteName && focused?.kind === 'name';
  const done = () => {
    const name = text.trim().replace(/\s+/g, ' ');
    if (name) onPick(name);
  };

  useAction('move', (dir) => setAt((i) => moveNames(i, dir, names.length, actions.length)), {
    scope: 'name-picker',
    enabled: !typing,
  });

  // The focused name stays in view as the cursor moves through a list longer than five rows.
  const measure = () => {
    const el = list.current;
    if (!el) return;
    const up = el.scrollTop > 1;
    const down = el.scrollTop + el.clientHeight < el.scrollHeight - 1;
    setMore((m) => (m.up === up && m.down === down ? m : { up, down }));
  };
  useLayoutEffect(() => {
    if (typing) return;
    if (at >= actions.length) list.current?.querySelector('[data-focus]')?.scrollIntoView({ block: 'nearest' });
    else list.current?.scrollTo({ top: 0 });
    measure();
  }, [at, typing, names.length, actions.length]);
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
          {mic ? <MicTag mic={mic} color={color} variant="dot" size={48} emoji={emoji} /> : null}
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
            <div className="enck-names-actions" style={{ gridTemplateColumns: `repeat(${actions.length}, 1fr)` }}>
              {actions.map((kind, i) => (
                <button
                  key={kind}
                  type="button"
                  className={cx('enc-btn enck-names-item', `is-${kind}`, i === at && 'is-focus')}
                  {...(i === at ? { 'data-focus': '' } : {})}
                  onPointerEnter={() => setAt(i)}
                  onClick={() => choose(items[i])}
                >
                  {kind === 'type' ? (
                    <Plus />
                  ) : kind === 'mic' ? (
                    <Icon name="mic" size={20} strokeWidth={2.4} />
                  ) : kind === 'emoji' ? (
                    <span className="enck-names-emoji" aria-hidden="true">
                      <Emoji emoji={emoji ?? '🙂'} />
                    </span>
                  ) : null}
                  <span className="enck-names-label">{ACTION_LABEL[kind]}</span>
                </button>
              ))}
            </div>
            {names.length > 0 ? (
              <div
                ref={list}
                className={cx(
                  'enck-names-grid enck-names-list',
                  more.up && 'has-more-up',
                  more.down && 'has-more-down'
                )}
                onScroll={measure}
              >
                {names.map((name, k) => {
                  const i = actions.length + k;
                  const elsewhere = takenBy[name];
                  const deletable = !!onDeleteName;
                  return (
                    <div
                      key={name}
                      className={cx('enck-names-cell', deletable && 'is-deletable', i === at && 'is-focus')}
                      onPointerEnter={() => setAt(i)}
                    >
                      <button
                        type="button"
                        className={cx(
                          'enc-btn enck-names-item is-name',
                          i === at && 'is-focus',
                          name === current && 'is-current'
                        )}
                        {...(i === at ? { 'data-focus': '' } : {})}
                        onClick={() => onPick(name)}
                      >
                        <span className="enck-names-label">{name}</span>
                        {elsewhere ? (
                          <span title={`On ${theMic(elsewhere.color)}`}>
                            <MicTag
                              mic={elsewhere.mic}
                              color={elsewhere.color}
                              variant="dot"
                              size={26}
                              label={`On ${theMic(elsewhere.color)}`}
                            />
                          </span>
                        ) : null}
                      </button>
                      {deletable ? (
                        <button
                          type="button"
                          className="enc-btn enck-names-delete"
                          aria-label={`Delete the name ${name}`}
                          title="Delete name"
                          onClick={() => deleteName(name)}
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
            ) : null}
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
  /**
   * The mics to choose from, by number. `holder` is who sings on a mic already (a name, or null for a guest); picking
   * such a mic swaps. Without it the mic is free.
   */
  mics: { number: MicNumber; color?: MicColor; holder?: string | null }[];
  /** The mic the singer has now (Change mic): marked, and not a choice. */
  current?: MicNumber;
  /** The heading; "Which mic?" when absent. */
  title?: string;
  /** Mics picking up a voice now: each lights up, and a mic that starts hearing one takes the cursor. */
  voiced?: Source<number[]>;
  onPick: (mic: MicNumber) => void;
  onClose: () => void;
  /** Opens right after another picker closed (Get Ready's name picker): no second fade-in, see Overlay. */
  continued?: boolean;
}

const NO_VOICES: Source<number[]> = { get: () => [], set: () => {}, subscribe: () => () => {} };

/**
 * Which mic: each mic as its colour, so whoever holds it finds it at a glance. Saying something into a mic lights it up
 * and moves the cursor to it, so the mic in your hand is the one A picks even when its colour is hard to tell.
 */
export function MicPicker({ mics, current, title = 'Which mic?', voiced, onPick, onClose, continued }: MicPickerProps) {
  const pickable = (i: number) => !!mics[i] && mics[i].number !== current;
  const [at, setAt] = useState(() =>
    Math.max(
      0,
      mics.findIndex((_, i) => pickable(i))
    )
  );
  const heard = useSource(voiced ?? NO_VOICES);
  // A mic that starts hearing a voice takes the cursor (not the singer's own mic: that isn't a choice).
  const before = useRef<number[]>(heard);
  useEffect(() => {
    const started = heard.find((n) => !before.current.includes(n) && n !== current);
    before.current = heard;
    if (started === undefined) return;
    const i = mics.findIndex((m) => m.number === started);
    if (i >= 0) setAt(i);
  }, [heard, mics, current]);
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
  useAction('confirm', () => pickable(at) && onPick(mics[at].number), { scope: 'mic-picker' });

  return (
    <Overlay title={title} scope="mic-picker" onClose={onClose} continued={continued}>
      <div className="enck-names">
        <h2>{title}</h2>
        {voiced ? <p className="enck-micpick-tip">Say something into the mic you're holding</p> : null}
        <div className="enck-names-grid">
          {mics.map((m, i) => {
            const isCurrent = m.number === current;
            const note = isCurrent ? 'Now' : m.holder !== undefined ? `Swap with ${m.holder ?? 'the guest'}` : null;
            return (
              <button
                key={m.number}
                type="button"
                className={cx(
                  'enc-btn enck-names-item enck-micpick',
                  i === at && 'is-focus',
                  isCurrent && 'is-current-mic',
                  heard.includes(m.number) && 'is-voiced'
                )}
                style={{ '--mic': micColor(m.color) } as CSSProperties}
                {...(i === at ? { 'data-focus': '' } : {})}
                aria-label={note ? `${micColorName(m.color)}, ${note.toLowerCase()}` : micColorName(m.color)}
                disabled={isCurrent}
                onPointerEnter={() => setAt(i)}
                onClick={() => onPick(m.number)}
              >
                <MicTag mic={m.number} color={m.color} variant="dot" size={48} />
                <span className="enck-micpick-text">
                  <span className="enck-names-label">{micColorName(m.color)}</span>
                  {note ? <span className="enck-micpick-note">{note}</span> : null}
                </span>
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
