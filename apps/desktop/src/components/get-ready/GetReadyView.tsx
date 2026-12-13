import {
  forwardRef,
  useEffect,
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from 'react';
import type { Difficulty, GetReadyPart, GetReadySlot, Mic, Song, SongSummary } from '../viewTypes';
import type { Direction } from '../../input/types';
import type { Source } from '../../lib/source';
import { ScopeProvider, useAction } from '../../input';
import { nearestInDirection, toRectLike } from '../../focus/geometry';
import {
  cardColor,
  minutes,
  micColor,
  Glyph,
  Hint,
  Marquee,
  MicTag,
  theMic,
  MicPicker,
  NamePicker,
  EmojiPicker,
  cx,
  InSlots,
  type ScreenSlots,
  Stepper,
  Slider,
  TimePill,
  ActionPill,
  useValueEdit,
  adjustHints,
} from '../../design-system/encore';
import { createPortal } from 'react-dom';
import { withChangedMic } from './slotMics';
import { emojiOf, roundEmojis, takenEmojis } from '../../lib/emojis';
import './get-ready.css';

/*
 * The Encore Get Ready (2026-11-14), converted from the canvas board "G1 · Get ready". A View: the song, its parts,
 * the slots (mic, singer, difficulty) and the mics come in as props; changes go out as the app's Get Ready callbacks.
 * Only focus and a lifted slot live here. Input follows the app's Get Ready: X picks up and places, Y removes, B puts
 * back or leaves, A uses what has focus. Where the board has no pad path: ◀ ▶ changes the singer, LB RB the
 * difficulty, LT RT the key, View plays the preview, Menu starts.
 */

export type NotifyOptions = { type?: 'info' | 'error' | 'success' };

/** Vocal splitting state for the Vocals row while a song has no guide vocal yet. */
export type VocalSplitState = { state: 'waiting'; readyInS: number } | { state: 'not-queued' };

/** Formats remaining split time: "13 s" under a minute, else "N min" rounded up. */
export function formatVocalSplitTime(readyInS: number): string {
  const secs = Math.max(0, Math.ceil(readyInS));
  return secs < 60 ? `${secs} s` : `${Math.ceil(secs / 60)} min`;
}

/** What the screen shows, with no sources or callbacks. */
export interface GetReadyData {
  /** The event running now: the round will count for it (for singers with a name). */
  eventName?: string | null;
  /** The song's screen color, or the default. */
  screenColor: string;
  song: Song | null;
  summary: SongSummary | null;
  /** The cover's playable URL, or null for the placeholder art. */
  coverUrl: string | null;
  parts: GetReadyPart[];
  slots: GetReadySlot[];
  mics: Mic[];
  /** The name list, most recently used first. */
  names: string[];
  currentKey: number;
  lastKey: number | null;
  guideVocalPct: number;
  hasVocalTrack: boolean;
  /** Vocal splitting state while the song has no guide vocal yet. */
  vocalSplit?: VocalSplitState;
  previewPlaying: boolean;
  reduceMotion?: boolean;
}

/** One callback per thing the player does. */
export interface GetReadyCallbacks {
  onBack: () => void;
  onStart: () => void;
  onKeyChange: (key: number) => void;
  onGuideVocalChange: (pct: number) => void;
  onTogglePreview: () => void;
  onStopPreview: () => void;
  /** Slot changes while a slot is lifted or dragged: shown, not saved. */
  onSlotsPreview: (slots: GetReadySlot[]) => void;
  /** A finished change to the slots: saved. */
  onSlotsCommit: (slots: GetReadySlot[]) => void;
  /** A mic was picked from the add list. The View then opens its singer picker. */
  onAddMic: (micNumber: number, partIndex: number) => void;
  onNameUsed: (name: string) => void;
  /** A name was taken off the name list (Delete name in the name picker). */
  onNameDeleted: (name: string) => void;
  onNotify: (message: string, opts?: NotifyOptions) => void;
}

export interface GetReadyViewProps
  extends
    GetReadyData,
    Partial<Pick<GetReadyCallbacks, 'onStopPreview' | 'onAddMic' | 'onNotify'>>,
    Omit<GetReadyCallbacks, 'onStopPreview' | 'onAddMic' | 'onNotify'> {
  /** Meter values by mic number, 0 to 1 (not drawn by the Encore Get Ready yet). */
  levels?: Source<Record<number, number>>;
  /** Mic numbers that are voiced now: Which mic? lights them up and moves to one that starts hearing a voice. */
  voiced?: Source<number[]>;
  /** Holds animations still (a canvas frame). */
  still?: boolean;
  /** False while another screen has the input (the song stage). Default true. */
  active?: boolean;
  /** Draw into the song stage's frame instead of a screen of its own. */
  frame?: ScreenSlots;
  /** How loud the mics play through the speakers, 0 to 100; 0 is off. */
  singersPct: number;
  /** Changes how loud the mics play through the speakers. */
  onSingersChange: (pct: number) => void;
  /** Called when the player chooses "Split vocals" on a not-queued song. */
  onSplitVocals?: () => void;
  /** Each name's emoji, shown in their mic's circle. */
  emojis?: Record<string, string>;
  /** Gives a name its emoji (null takes it away). */
  onEmojiPick?: (name: string, emoji: string | null) => void;
}

/** Imperative handle the container uses for its test and capture helpers. */
export interface GetReadyViewHandle {
  openPicker: (micNumber: number, afterAdd?: boolean) => void;
  /** Opens Which mic? for the singer on this mic (Change mic). */
  openChangeMic: (micNumber: number) => void;
  openAddList: (partIndex: number) => void;
  addMic: (micNumber: number, partIndex: number) => void;
  closeOverlays: () => void;
  pickUpSlot: (micNumber: number) => void;
  placeSlot: () => void;
  putBackSlot: () => void;
  moveLiftedSlot: (dir: Direction) => void;
  removeSlot: (micNumber: number) => void;
  setFocus: (id: string) => void;
  getFocusedId: () => string;
}

/** The three levels the app offers; medium and strict show as their nearest. */
const LEVELS: { id: Difficulty; label: string }[] = [
  { id: 'easy', label: 'Easy' },
  { id: 'normal', label: 'Normal' },
  { id: 'hard', label: 'Hard' },
];
const levelOf = (d: Difficulty) => (d === 'easy' ? 0 : d === 'hard' || d === 'strict' ? 2 : 1);
/** Key steps −6 … +6; the engine accepts the same range. */
const KEY_RANGE = 6;
/** The guide vocal moves in steps of 10%. */
const VOCAL_STEP = 10;

type Focus =
  | { kind: 'key' }
  | { kind: 'vocals' }
  | { kind: 'singers' }
  | { kind: 'preview' }
  | { kind: 'slot'; mic: number }
  | { kind: 'add'; part: number }
  | { kind: 'start' };
const sameFocus = (a: Focus, b: Focus) =>
  a.kind === b.kind &&
  (a.kind !== 'slot' || a.mic === (b as { mic: number }).mic) &&
  (a.kind !== 'add' || a.part === (b as { part: number }).part);

/** The card's meta line has room for one genre: a list like "Nu Metal, Rap Rock" shows its first. */
export function firstGenre(genre: string | null | undefined): string | null {
  return genre?.split(/[,;/|]/)[0]?.trim() || null;
}

function partLabel(part: GetReadyPart, index: number, count: number) {
  if (count === 1) return { name: 'Everyone', note: 'one melody, sung together' };
  const voice = part.voice_label ? `${part.voice_label} voice` : '';
  return { name: part.name_from_file ?? `Part ${index + 1}`, note: voice };
}

function Arrow({ dir }: { dir: 'left' | 'right' }) {
  return (
    <svg width="10" height="12" viewBox="0 0 12 14" aria-hidden="true">
      <path
        d={dir === 'left' ? 'M9 1 3 7l6 6' : 'm3 1 6 6-6 6'}
        fill="none"
        stroke="currentColor"
        strokeWidth="2.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

/** The song card on Get Ready, in the song's colour: cover, details, the key, the guide vocal and the chorus preview. */
/** The card's controls the pad's focus can be on. */
type CardControl = 'key' | 'vocals' | 'singers' | 'preview';

export function GetReadyCard({
  summary,
  coverUrl,
  duet,
  currentKey,
  guideVocalPct,
  hasVocalTrack,
  vocalSplit,
  previewPlaying,
  focused,
  adjustingKey,
  adjustingVocals,
  adjustingSingers,
  onKeyChange,
  onGuideVocalChange,
  onSplitVocals,
  onTogglePreview,
  onFocusKey,
  onFocusVocals,
  onHoverKey,
  onHoverVocals,
  singersPct,
  onSingersChange,
  onFocusSingers,
  onHoverSingers,
  onHoverPreview,
  nav,
}: {
  summary: SongSummary | null;
  coverUrl: string | null;
  duet: boolean;
  currentKey: number;
  /** How loud the song's own vocal plays under the singers, 0 to 100. */
  guideVocalPct: number;
  /** Whether the song has a vocal track to play under the singers. */
  hasVocalTrack: boolean;
  /** Vocal splitting state while the song has no guide vocal yet. */
  vocalSplit?: VocalSplitState;
  previewPlaying: boolean;
  /** The control the pad's focus is on, if any. */
  focused?: CardControl | null;
  adjustingKey?: boolean;
  adjustingVocals?: boolean;
  adjustingSingers?: boolean;
  onKeyChange: (key: number) => void;
  onGuideVocalChange: (pct: number) => void;
  onSplitVocals?: () => void;
  onTogglePreview: () => void;
  onFocusKey?: () => void;
  onFocusVocals?: () => void;
  onHoverKey?: () => void;
  onHoverVocals?: () => void;
  /** How loud the mics play through the speakers, 0 to 100. */
  singersPct: number;
  onSingersChange: (pct: number) => void;
  onFocusSingers?: () => void;
  onHoverSingers?: () => void;
  onHoverPreview?: () => void;
  /** Marks a control for the arrows' spatial move (see GetReadyView). */
  nav?: (control: CardControl) => Record<string, string>;
}) {
  const navOf = (c: CardControl) => nav?.(c) ?? {};
  const vocals = Math.round(guideVocalPct);
  const splitTime = vocalSplit?.state === 'waiting' ? formatVocalSplitTime(vocalSplit.readyInS) : null;
  return (
    <aside className="encg-card" aria-label="Song">
      {coverUrl ? (
        <img src={coverUrl} alt={summary ? `Cover of ${summary.title}` : ''} />
      ) : (
        <span className="encg-cover-none" aria-hidden="true" />
      )}
      <div className="encg-meta">
        <div className="encg-meta-line">
          {[
            firstGenre(summary?.genre),
            summary?.year,
            summary ? minutes(summary.duration_ms) : null,
            duet ? 'Duet' : 'Solo',
          ]
            .filter(Boolean)
            .map((v, i) => (
              <span key={i}>
                {i ? (
                  <span className="encg-meta-dot" aria-hidden="true">
                    ·
                  </span>
                ) : null}
                {v}
              </span>
            ))}
        </div>
        <h1 className="encg-title">
          <Marquee key={summary?.id}>{summary?.title ?? ''}</Marquee>
        </h1>
        <div className="encg-artist">
          <Marquee key={summary?.id}>{summary?.artist ?? ''}</Marquee>
        </div>
      </div>

      <div className="encg-controls">
        <div className="encg-adjust">
          <div
            className={cx(
              'encg-setting',
              focused === 'key' && !adjustingKey && 'is-focus',
              adjustingKey && 'is-adjusting'
            )}
            {...(focused === 'key' && !adjustingKey ? { 'data-focus': '' } : {})}
            {...navOf('key')}
            onClick={() => onFocusKey?.()}
            onMouseEnter={() => onHoverKey?.()}
          >
            <span className="encg-setting-label">Key</span>
            <Stepper
              label="Key"
              value={currentKey}
              min={-KEY_RANGE}
              max={KEY_RANGE}
              step={1}
              format={(v) => (v === 0 ? 'Original' : v > 0 ? `+${v}` : `−${Math.abs(v)}`)}
              adjusting={adjustingKey}
              onChange={onKeyChange}
            />
          </div>
          {hasVocalTrack ? (
            <div
              className={cx(
                'encg-setting',
                focused === 'vocals' && !adjustingVocals && 'is-focus',
                adjustingVocals && 'is-adjusting'
              )}
              {...(focused === 'vocals' && !adjustingVocals ? { 'data-focus': '' } : {})}
              {...navOf('vocals')}
              onClick={() => onFocusVocals?.()}
              onMouseEnter={() => onHoverVocals?.()}
            >
              <span className="encg-setting-label">Vocals</span>
              <Slider
                label="Guide vocal"
                value={vocals}
                min={0}
                max={100}
                step={VOCAL_STEP}
                format={(v) => (v === 0 ? 'Off' : `${v}%`)}
                adjusting={adjustingVocals}
                onChange={onGuideVocalChange}
              />
            </div>
          ) : vocalSplit ? (
            <div
              className={cx(
                'encg-setting',
                vocalSplit.state === 'waiting' && 'is-waiting',
                focused === 'vocals' && 'is-focus'
              )}
              {...(focused === 'vocals' ? { 'data-focus': '' } : {})}
              {...navOf('vocals')}
              aria-live="polite"
              onClick={() => onFocusVocals?.()}
              onMouseEnter={() => onHoverVocals?.()}
            >
              <span className="encg-setting-label">Vocals</span>
              {vocalSplit.state === 'waiting' && vocalSplit.readyInS <= 0 ? (
                <TimePill pending ariaLabel="Vocals almost ready" />
              ) : vocalSplit.state === 'waiting' && splitTime ? (
                <TimePill time={splitTime} ariaLabel={`Vocals ready in ${splitTime}`} />
              ) : (
                <ActionPill
                  icon="split"
                  label="Split vocals"
                  onClick={() => {
                    onFocusVocals?.();
                    onSplitVocals?.();
                  }}
                />
              )}
            </div>
          ) : null}
          <div
            className={cx(
              'encg-setting',
              focused === 'singers' && !adjustingSingers && 'is-focus',
              adjustingSingers && 'is-adjusting'
            )}
            {...(focused === 'singers' && !adjustingSingers ? { 'data-focus': '' } : {})}
            {...navOf('singers')}
            onClick={() => onFocusSingers?.()}
            onMouseEnter={() => onHoverSingers?.()}
          >
            <span className="encg-setting-label">Singers</span>
            <Slider
              label="Singers"
              value={Math.round(singersPct)}
              min={0}
              max={100}
              step={VOCAL_STEP}
              format={(v) => (v === 0 ? 'Off' : `${v}%`)}
              adjusting={adjustingSingers}
              onChange={onSingersChange}
            />
          </div>
        </div>
        <button
          type="button"
          className={cx('enc-btn encg-preview', previewPlaying && 'is-on', focused === 'preview' && 'is-focus')}
          {...(focused === 'preview' ? { 'data-focus': '' } : {})}
          {...navOf('preview')}
          aria-pressed={previewPlaying}
          onClick={onTogglePreview}
          onMouseEnter={() => onHoverPreview?.()}
        >
          <Glyph action="options" />
          {previewPlaying ? (
            <span className="encg-eq" aria-hidden="true">
              <span />
              <span />
              <span />
              <span />
            </span>
          ) : null}
          <span>Preview</span>
        </button>
      </div>
    </aside>
  );
}

export const GetReadyView = forwardRef<GetReadyViewHandle, GetReadyViewProps>(function GetReadyView(props, ref) {
  const { summary, parts, slots, mics, names, currentKey, previewPlaying } = props;
  const duet = parts.length > 1;
  const micBy = useMemo(() => new Map(mics.map((m) => [m.number, m] as const)), [mics]);

  const [focus, setFocus] = useState<Focus>({ kind: 'start' });
  const { adjusting, begin, finish, cancel } = useValueEdit<number>();
  const [held, setHeld] = useState<{ mic: number; before: GetReadySlot[] } | null>(null);
  const [extraNames, setExtraNames] = useState<string[]>([]);
  // The mic whose singer is being picked in the name picker (A on a singer row, or a click on its name).
  const [naming, setNaming] = useState<number | null>(null);
  const [namingContinued, setNamingContinued] = useState(false);
  // The flag is for the one hand-over; a name picker opened later fades in as usual.
  if (naming === null && namingContinued) setNamingContinued(false);
  // The part a singer is being added to while Which mic? is open (Add singer with more than one mic free).
  const [pickingMic, setPickingMic] = useState<number | null>(null);
  // The mic whose singer is being handed another mic (Change mic), and whether it opened from the name picker.
  const [changingMic, setChangingMic] = useState<number | null>(null);
  const [changeContinued, setChangeContinued] = useState(false);
  // The mic whose singer picks their emoji, and whether it opened from the name picker (Emoji, or right after New name).
  const [emojiFor, setEmojiFor] = useState<number | null>(null);
  const [emojiContinued, setEmojiContinued] = useState(false);
  const overlayOpen =
    naming !== null ||
    pickingMic !== null ||
    changingMic !== null ||
    (emojiFor !== null && !!slots.find((s) => s.mic_number === emojiFor)?.singer);
  const emojis = props.emojis ?? {};
  const roundSingers = slots.map((s) => ({ mic: s.mic_number, name: s.singer }));
  // Each mic's emoji in this round: one emoji per round, the first singer who has it keeps it (lib/emojis.ts).
  const slotEmojis = roundEmojis(roundSingers, emojis);
  const openEmoji = (mic: number, continued: boolean) => {
    setNaming(null);
    setEmojiContinued(continued);
    setEmojiFor(mic);
  };
  const allNames = useMemo(() => [...names, ...extraNames.filter((n) => !names.includes(n))], [names, extraNames]);

  const freeMics = mics.filter(
    (m) => m.connected && m.status === 'connected' && !slots.some((s) => s.mic_number === m.number)
  );
  const canAdd = freeMics.length > 0;

  const vocalSplit = props.hasVocalTrack ? undefined : props.vocalSplit;
  const hasVocalsRow = props.hasVocalTrack || vocalSplit !== undefined;

  useEffect(() => {
    if (adjusting?.id === 'vocals' && !props.hasVocalTrack) finish();
  }, [adjusting?.id, props.hasVocalTrack, finish]);

  const hoverFocus = (next: Focus) => {
    if (!held && !adjusting && !overlayOpen) setFocus(next);
  };

  /** Focus order: each part's rows then its Add button, part after part, then Start. */
  // Focus order: the card's Key and Vocals first (above the singers), then each part's rows and its Add button, then Start.
  const order: Focus[] = [{ kind: 'key' }];
  if (hasVocalsRow) order.push({ kind: 'vocals' });
  order.push({ kind: 'singers' });
  order.push({ kind: 'preview' });
  parts.forEach((_, p) => {
    slots.filter((s) => s.part_index === p).forEach((s) => order.push({ kind: 'slot', mic: s.mic_number }));
    order.push({ kind: 'add', part: p });
  });
  order.push({ kind: 'start' });
  const focusAt = Math.max(
    0,
    order.findIndex((f) => sameFocus(f, focus))
  );
  const isFocus = (f: Focus) => sameFocus(order[focusAt], f);

  const update = (mic: number, patch: Partial<GetReadySlot>) =>
    props.onSlotsCommit(slots.map((s) => (s.mic_number === mic ? { ...s, ...patch } : s)));
  const stepLevel = (slot: GetReadySlot, d: number) => {
    const at = levelOf(slot.difficulty) + d;
    if (at >= 0 && at < LEVELS.length) update(slot.mic_number, { difficulty: LEVELS[at].id });
  };
  const remove = (mic: number) => {
    const at = focusAt;
    props.onSlotsCommit(slots.filter((s) => s.mic_number !== mic));
    const next = order.filter((f) => !(f.kind === 'slot' && f.mic === mic))[Math.min(at, order.length - 2)];
    if (next) setFocus(next);
  };
  // Add singer: Which mic? when more than one is free (the mic is handed to whoever sings), then Who sings?
  const addSinger = (part: number) => {
    if (!canAdd) return;
    if (freeMics.length === 1) addOnMic(part, freeMics[0].number);
    else setPickingMic(part);
  };
  const addOnMic = (part: number, mic: number) => {
    // Picked in Which mic?: the name picker takes over its veil instead of opening a second time.
    setNamingContinued(pickingMic !== null);
    setPickingMic(null);
    const added: GetReadySlot = { mic_number: mic, part_index: part, singer: null, difficulty: 'normal' };
    props.onSlotsCommit([...slots, added]);
    setFocus({ kind: 'slot', mic });
    setNaming(mic);
  };

  // Change mic: a free mic is taken, a mic someone sings on swaps (slotMics.ts).
  const changeMic = (from: number, to: number) => {
    setChangingMic(null);
    if (from === to) return;
    const next = withChangedMic(slots, from, to);
    // Rows are keyed by mic: the singers stay where they are, so their rows don't glide.
    noGlide.current.add(from).add(to);
    props.onSlotsCommit(next);
    setFocus({ kind: 'slot', mic: to });
  };
  const openChangeMic = (mic: number, fromNames: boolean) => {
    setChangeContinued(fromNames);
    setNaming(null);
    setChangingMic(mic);
  };

  // Lifting: up and down swap with the neighbour in the same part; left and right change part. Shown, saved on drop.
  const moveHeld = (mic: number, dir: string) => {
    const at = slots.findIndex((s) => s.mic_number === mic);
    const s = slots[at];
    if (!s) return;
    const next = slots.slice();
    if (dir === 'up' || dir === 'down') {
      const same = slots.map((x, k) => (x.part_index === s.part_index ? k : -1)).filter((k) => k >= 0);
      const to = same[same.indexOf(at) + (dir === 'up' ? -1 : 1)];
      if (to == null) return;
      next[at] = slots[to];
      next[to] = s;
    } else {
      const part = s.part_index + (dir === 'left' ? -1 : 1);
      if (!duet || part < 0 || part >= parts.length) return;
      next[at] = { ...s, part_index: part };
    }
    props.onSlotsPreview(next);
  };
  const pickUp = (mic: number) => {
    setHeld({ mic, before: slots });
    setFocus({ kind: 'slot', mic });
  };
  const drop = () => {
    if (!held) return;
    if (drag.current) endMouseDrag();
    props.onSlotsCommit(slots);
    setHeld(null);
  };
  const putBack = () => {
    if (!held) return;
    if (drag.current) endMouseDrag();
    props.onSlotsPreview(held.before);
    setHeld(null);
  };

  /*
   * Mouse drag: the same pick up and place, but smooth. Pressing a row (not its buttons; the grip counts) and moving a
   * few px lifts it: a copy follows the pointer freely, and the row's place in the list becomes a gap that moves to
   * wherever the copy would land (in its part or the other one), the rows around it gliding aside. Letting go places
   * it, the row gliding from the pointer into the gap; Esc puts it back. Window listeners read the latest slots and
   * props through refs.
   */
  const latest = useRef({ slots, props });
  latest.current = { slots, props };
  const partsBox = useRef<HTMLDivElement | null>(null);
  const ghostRef = useRef<HTMLDivElement | null>(null);
  const ghostPos = useRef({ x: 0, y: 0 });
  const [mouseDrag, setMouseDrag] = useState<{ mic: number; width: number; height: number } | null>(null);
  const drag = useRef<{
    mic: number;
    x: number;
    y: number;
    row: HTMLElement;
    grabX: number;
    grabY: number;
    active: boolean;
    before: GetReadySlot[];
  } | null>(null);
  const skipClick = useRef(false);
  /** Where a row should glide from on the next layout (a dropped row: from the pointer copy). */
  const glideFrom = useRef(new Map<number, { x: number; y: number }>());
  /** Rows that changed mic in place (Change mic): no glide on the next layout. */
  const noGlide = useRef(new Set<number>());

  const placeAt = (mic: number, x: number, y: number) => {
    const box = partsBox.current;
    const { slots: current, props: p } = latest.current;
    const moving = current.find((s) => s.mic_number === mic);
    if (!box || !moving) return;
    const partEls = [...box.querySelectorAll<HTMLElement>('[data-part]')];
    if (!partEls.length) return;
    let at = partEls.findIndex((el) => {
      const r = el.getBoundingClientRect();
      return x >= r.left && x <= r.right;
    });
    if (at < 0) at = x < partEls[0].getBoundingClientRect().left ? 0 : partEls.length - 1;
    const part = Number(partEls[at].dataset.part);
    const rows = [...partEls[at].querySelectorAll<HTMLElement>('[data-mic]')].filter(
      (el) => Number(el.dataset.mic) !== mic
    );
    let pos = rows.findIndex((el) => {
      const r = el.getBoundingClientRect();
      return y < r.top + r.height / 2;
    });
    if (pos < 0) pos = rows.length;
    const others = current.filter((s) => s.mic_number !== mic);
    const inPart = others.filter((s) => s.part_index === part);
    const index =
      pos < inPart.length
        ? others.indexOf(inPart[pos])
        : inPart.length
          ? others.indexOf(inPart[inPart.length - 1]) + 1
          : others.length;
    const next = [...others.slice(0, index), { ...moving, part_index: part }, ...others.slice(index)];
    const changed = next.some(
      (s, i) => s.mic_number !== current[i]?.mic_number || s.part_index !== current[i]?.part_index
    );
    if (changed) p.onSlotsPreview(next);
  };

  /** The pointer, as the copy's top-left in the parts box's own px (the screen may be scaled to fit the window). */
  const moveGhost = (clientX: number, clientY: number) => {
    const box = partsBox.current;
    const d = drag.current;
    if (!box || !d) return;
    const r = box.getBoundingClientRect();
    const scale = r.width / (box.offsetWidth || r.width);
    ghostPos.current = { x: (clientX - r.left) / scale - d.grabX, y: (clientY - r.top) / scale - d.grabY };
    if (ghostRef.current)
      ghostRef.current.style.transform = `translate(${ghostPos.current.x}px, ${ghostPos.current.y}px)`;
  };

  const endMouseDrag = () => {
    drag.current = null;
    setMouseDrag(null);
    document.body.style.removeProperty('cursor');
  };

  const onRowPointerDown = (e: React.PointerEvent<HTMLElement>, mic: number) => {
    if (e.button !== 0 || held) return;
    const target = e.target as HTMLElement;
    if (target.closest('button') && !target.closest('.encg-grip')) return;
    const row = e.currentTarget;
    const box = partsBox.current;
    const rr = row.getBoundingClientRect();
    const scale = box ? box.getBoundingClientRect().width / (box.offsetWidth || 1) : 1;
    drag.current = {
      mic,
      x: e.clientX,
      y: e.clientY,
      row,
      grabX: (e.clientX - rr.left) / scale,
      grabY: (e.clientY - rr.top) / scale,
      active: false,
      before: latest.current.slots,
    };
    const move = (ev: PointerEvent) => {
      const d = drag.current;
      if (!d) return;
      if (!d.active) {
        if (Math.hypot(ev.clientX - d.x, ev.clientY - d.y) < 6) return;
        d.active = true;
        setHeld({ mic, before: d.before });
        setFocus({ kind: 'slot', mic });
        setMouseDrag({ mic, width: d.row.offsetWidth, height: d.row.offsetHeight });
        document.body.style.cursor = 'grabbing';
      }
      moveGhost(ev.clientX, ev.clientY);
      placeAt(mic, ev.clientX, ev.clientY);
    };
    const stop = (place: boolean) => {
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
      window.removeEventListener('pointercancel', cancel);
      const d = drag.current;
      if (!d?.active) {
        drag.current = null;
        return;
      }
      skipClick.current = true;
      const { slots: current, props: p } = latest.current;
      // The row glides from where the copy was let go into its place.
      glideFrom.current.set(mic, { ...ghostPos.current });
      if (place) p.onSlotsCommit(current);
      else p.onSlotsPreview(d.before);
      setHeld(null);
      endMouseDrag();
    };
    const up = () => stop(true);
    const cancel = () => stop(false);
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
    window.addEventListener('pointercancel', cancel);
  };

  // Rows glide to new places instead of jumping: after every layout, a row whose place changed animates from where it
  // was (or from the dropped copy) to where it is. Positions are in the parts box's own px.
  const lastPlace = useRef(new Map<number, { x: number; y: number }>());
  useLayoutEffect(() => {
    const box = partsBox.current;
    if (!box) return;
    const reduce = props.still || (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false);
    const now = new Map<number, { x: number; y: number }>();
    box.querySelectorAll<HTMLElement>('[data-mic]').forEach((el) => {
      const mic = Number(el.dataset.mic);
      const at = { x: el.offsetLeft, y: el.offsetTop };
      now.set(mic, at);
      const dropped = glideFrom.current.get(mic);
      const from = dropped ?? lastPlace.current.get(mic);
      if (
        reduce ||
        noGlide.current.has(mic) ||
        !from ||
        (Math.abs(from.x - at.x) < 0.5 && Math.abs(from.y - at.y) < 0.5)
      )
        return;
      el.getAnimations().forEach((a) => a.id === 'encg-glide' && a.cancel());
      const dx = from.x - at.x;
      const dy = from.y - at.y;
      // The glide moves the row with `translate`, which adds to the lift (`transform`: raised and a touch larger) rather
      // than replacing it, so a lifted row keeps its size while it glides.
      let anim: Animation;
      if (dropped) {
        // A dropped row starts exactly as the lifted copy looked (raised, a touch larger, shadow, mic outline) and
        // lowers into its place as it arrives, so nothing changes in one frame.
        const rest = getComputedStyle(el);
        const lifted = rest.getPropertyValue('--mic').trim() || rest.outlineColor;
        anim = el.animate(
          [
            {
              translate: `${dx}px ${dy}px`,
              transform: 'translateY(-4px) scale(1.015)',
              boxShadow: '0 18px 36px rgba(0, 0, 0, 0.55)',
              backgroundColor: '#3a3330',
              outlineColor: lifted,
            },
            {
              translate: '0px 0px',
              transform: rest.transform,
              boxShadow: rest.boxShadow,
              backgroundColor: rest.backgroundColor,
              outlineColor: rest.outlineColor,
            },
          ],
          { duration: 320, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
        );
      } else {
        anim = el.animate([{ translate: `${dx}px ${dy}px` }, { translate: '0px 0px' }], {
          duration: 200,
          easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
        });
      }
      anim.id = 'encg-glide';
    });
    glideFrom.current.clear();
    noGlide.current.clear();
    lastPlace.current = now;
  });
  // The copy appears on the render after the drag starts: put it under the pointer at once.
  useLayoutEffect(() => {
    if (mouseDrag && ghostRef.current)
      ghostRef.current.style.transform = `translate(${ghostPos.current.x}px, ${ghostPos.current.y}px)`;
  }, [mouseDrag]);

  /** A click that ends a drag isn't a click. */
  const clicked = () => {
    if (!skipClick.current) return true;
    skipClick.current = false;
    return false;
  };
  const setVocals = (pct: number) => {
    if (props.hasVocalTrack) props.onGuideVocalChange(Math.max(0, Math.min(100, Math.round(pct))));
  };
  const setSingers = (pct: number) => {
    props.onSingersChange(Math.max(0, Math.min(100, Math.round(pct))));
  };
  const setKey = (k: number) => {
    // Clamp rather than reject, so a saved key outside the range still steps back into it.
    const next = Math.max(-KEY_RANGE, Math.min(KEY_RANGE, k));
    if (next !== currentKey) props.onKeyChange(next);
  };
  // Without singers the song plays with its lyrics and nobody scored.
  const start = () => props.onStart();

  // For the container's test and capture helpers (window.__getReady), with the earlier handle's names.
  const idOf = (f: Focus) =>
    f.kind === 'slot' ? `slot-${f.mic}` : f.kind === 'add' ? `add-${f.part}` : f.kind === 'vocals' ? 'guide' : f.kind;
  const focusOf = (id: string): Focus | null => {
    const [kind, n] = id.split('-');
    if (kind === 'slot') return { kind: 'slot', mic: Number(n) };
    if (kind === 'add') return { kind: 'add', part: Number(n) };
    if (kind === 'guide' || kind === 'vocals') return { kind: 'vocals' };
    if (kind === 'key' || kind === 'start' || kind === 'singers' || kind === 'preview') return { kind };
    return null;
  };
  // Every control the arrows can reach carries this; a move goes to the nearest one on screen in that direction.
  const navUid = useId();
  const navAttr = (f: Focus): Record<string, string> => ({ 'data-grnav': `${navUid}|${idOf(f)}` });
  const moveSpatially = (dir: Direction) => {
    const els = new Map<string, HTMLElement>();
    for (const el of document.querySelectorAll<HTMLElement>('[data-grnav]')) {
      const v = el.getAttribute('data-grnav') ?? '';
      if (v.startsWith(`${navUid}|`)) els.set(v.slice(navUid.length + 1), el);
    }
    const here = els.get(idOf(focused));
    if (!here) return setFocus(order.find((f) => els.has(idOf(f))) ?? order[0]);
    // Two areas: the card's controls, and the singers with Start. Up and down stay in one; left and right cross.
    const areaOf = (f: Focus) =>
      f.kind === 'key' || f.kind === 'vocals' || f.kind === 'singers' || f.kind === 'preview' ? 'card' : 'singers';
    const next = nearestInDirection(
      toRectLike(here.getBoundingClientRect()),
      order
        .filter((f) => !sameFocus(f, focused))
        .flatMap((f) => {
          const el = els.get(idOf(f));
          if (!el || (el as HTMLButtonElement).disabled) return [];
          const r = el.getBoundingClientRect();
          return r.width || r.height ? [{ item: f, rect: toRectLike(r), group: areaOf(f) }] : [];
        }),
      dir,
      areaOf(focused)
    );
    if (next) setFocus(next);
  };

  useImperativeHandle(ref, () => ({
    openPicker: (mic: number) => setNaming(mic),
    openChangeMic: (mic: number) => openChangeMic(mic, false),
    openAddList: (part: number) => addSinger(part),
    addMic: (_mic: number, part: number) => addSinger(part),
    closeOverlays: () => {
      setNaming(null);
      setEmojiFor(null);
      setChangingMic(null);
      setPickingMic(null);
    },
    pickUpSlot: (mic: number) => pickUp(mic),
    placeSlot: () => drop(),
    putBackSlot: () => putBack(),
    moveLiftedSlot: (dir: Direction) => {
      if (held) moveHeld(held.mic, dir);
    },
    removeSlot: (mic: number) => remove(mic),
    setFocus: (id: string) => {
      finish();
      const f = focusOf(id);
      if (f) setFocus(f);
    },
    getFocusedId: () => idOf(order[focusAt]),
  }));

  /* ---- Input ---- */
  const focused = order[focusAt];
  const focusedSlot = focused.kind === 'slot' ? slots.find((s) => s.mic_number === focused.mic) : undefined;
  const input = { scope: 'get-ready', enabled: props.active !== false && !overlayOpen };
  useAction(
    'move',
    (dir) => {
      if (held) return moveHeld(held.mic, dir);
      if (adjusting) {
        if (dir === 'left' || dir === 'right') {
          if (adjusting.id === 'key') {
            setKey(currentKey + (dir === 'left' ? -1 : 1));
          } else if (adjusting.id === 'vocals') {
            setVocals(props.guideVocalPct + (dir === 'left' ? -VOCAL_STEP : VOCAL_STEP));
          } else if (adjusting.id === 'singers') {
            setSingers((props.singersPct ?? 0) + (dir === 'left' ? -VOCAL_STEP : VOCAL_STEP));
          }
        }
        return;
      }

      moveSpatially(dir);
    },
    input
  );
  useAction(
    'confirm',
    () => {
      if (held) return drop();
      if (adjusting) return finish();
      if (focused.kind === 'key') return begin('key', currentKey);
      if (focused.kind === 'vocals') {
        if (props.hasVocalTrack) return begin('vocals', props.guideVocalPct);
        if (vocalSplit?.state === 'not-queued') props.onSplitVocals?.();
        return;
      }
      if (focused.kind === 'singers') return begin('singers', props.singersPct ?? 0);
      if (focused.kind === 'preview') return props.onTogglePreview();
      if (focused.kind === 'add') addSinger(focused.part);
      else if (focused.kind === 'start') start();
      else if (focusedSlot) setNaming(focusedSlot.mic_number);
    },
    input
  );
  useAction(
    'secondary',
    () => {
      if (held) drop();
      else if (focusedSlot) pickUp(focusedSlot.mic_number);
    },
    input
  );
  useAction(
    'search',
    () => {
      if (!held && focusedSlot) remove(focusedSlot.mic_number);
    },
    input
  );
  useAction(
    'back',
    () => {
      if (held) return putBack();
      if (adjusting) {
        const was = cancel();
        if (was !== undefined) {
          if (adjusting.id === 'key') setKey(was);
          else if (adjusting.id === 'vocals') setVocals(was);
          else if (adjusting.id === 'singers') setSingers(was);
        }
        return;
      }
      props.onBack();
    },
    input
  );
  useAction('prev', () => !held && !adjusting && focusedSlot && stepLevel(focusedSlot, -1), input);
  useAction('next', () => !held && !adjusting && focusedSlot && stepLevel(focusedSlot, 1), input);
  useAction('jumpPrev', () => !adjusting && setKey(currentKey - 1), input);
  useAction('jumpNext', () => !adjusting && setKey(currentKey + 1), input);
  useAction('options', () => props.onTogglePreview(), input);
  useAction('menu', () => !held && !adjusting && start(), input);

  /* ---- Drawing ---- */
  const heldSlot = held ? slots.find((s) => s.mic_number === held.mic) : undefined;
  const showFocus = props.active !== false && !held && !overlayOpen;

  /** One singer row; `ghost` is the copy that follows the mouse while a row is dragged. */
  const renderRow = (slot: GetReadySlot, ghost: boolean) => {
    const mic = micBy.get(slot.mic_number);
    const isHeld = held?.mic === slot.mic_number;
    const missing = !mic || !mic.connected || mic.status === 'missing';
    const identify = mic?.status === 'needs_identifying';
    // While the mouse drags this row, its place in the list is an empty gap and a copy follows the pointer.
    const isGap = !ghost && mouseDrag?.mic === slot.mic_number;
    const level = levelOf(slot.difficulty);
    const who = slot.singer ?? 'Guest';
    return (
      <div
        key={ghost ? 'ghost' : slot.mic_number}
        className={cx(
          'encg-row',
          (ghost || (isHeld && !isGap)) && 'is-held',
          isGap && 'is-gap',
          ghost && 'is-ghost',
          showFocus && !ghost && isFocus({ kind: 'slot', mic: slot.mic_number }) && 'is-focus'
        )}
        style={{ '--mic': micColor(mic?.color) } as CSSProperties}
        data-mic={ghost ? undefined : slot.mic_number}
        {...(ghost ? {} : navAttr({ kind: 'slot', mic: slot.mic_number }))}
        {...(showFocus && !ghost && isFocus({ kind: 'slot', mic: slot.mic_number }) ? { 'data-focus': '' } : {})}
        aria-hidden={ghost || undefined}
        onPointerDown={ghost ? undefined : (e) => onRowPointerDown(e, slot.mic_number)}
        onClick={
          ghost ? undefined : () => clicked() && !held && (finish(), setFocus({ kind: 'slot', mic: slot.mic_number }))
        }
        onMouseEnter={ghost ? undefined : () => hoverFocus({ kind: 'slot', mic: slot.mic_number })}
      >
        {props.levels && !ghost && !missing ? <VoiceFill levels={props.levels} mic={slot.mic_number} /> : null}
        <button
          type="button"
          className="enc-btn encg-grip"
          aria-label={isHeld ? `Place ${who}` : `Pick up ${who}`}
          aria-pressed={isHeld}
          onClick={() => clicked() && (isHeld ? drop() : pickUp(slot.mic_number))}
        >
          <svg width="14" height="22" viewBox="0 0 14 22" aria-hidden="true" fill="currentColor">
            <circle cx="4" cy="4" r="2" />
            <circle cx="10" cy="4" r="2" />
            <circle cx="4" cy="11" r="2" />
            <circle cx="10" cy="11" r="2" />
            <circle cx="4" cy="18" r="2" />
            <circle cx="10" cy="18" r="2" />
          </svg>
        </button>
        {/* The mic dot hands this singer another mic (Which mic?). */}
        <button
          type="button"
          className="enc-btn encg-micbtn"
          aria-label={`Change the mic for ${who}`}
          title="Change mic"
          disabled={!!held || ghost}
          onClick={(e) => {
            e.stopPropagation();
            if (!clicked()) return;
            finish();
            setFocus({ kind: 'slot', mic: slot.mic_number });
            openChangeMic(slot.mic_number, false);
          }}
        >
          <MicTag
            mic={slot.mic_number}
            color={mic?.color}
            variant="dot"
            emoji={ghost ? emojiOf(emojis, slot.singer) : slotEmojis[slot.mic_number]}
            status={missing ? 'missing' : identify ? 'needs_identifying' : 'connected'}
          />
        </button>
        {/* The name opens the name picker, as A does on the row. */}
        <button
          type="button"
          className="enc-btn encg-stepper encg-player"
          aria-label={`Who sings on ${theMic(mic?.color)}: ${who}`}
          aria-haspopup="dialog"
          disabled={!!held || ghost}
          onClick={(e) => {
            e.stopPropagation();
            if (!clicked()) return;
            finish();
            setFocus({ kind: 'slot', mic: slot.mic_number });
            setNaming(slot.mic_number);
          }}
        >
          <span style={{ minWidth: 0, flex: 1 }}>
            <span className={cx('encg-player-name', !slot.singer && 'is-guest')}>
              <Marquee active={isFocus({ kind: 'slot', mic: slot.mic_number })}>{who}</Marquee>
            </span>
            {missing ? <span className="encg-player-note is-warn">Mic not connected</span> : null}
            {identify ? <span className="encg-player-note is-warn">Say something into it to find it</span> : null}
          </span>
        </button>
        <>
          <div className="encg-stepper encg-diff">
            <button
              type="button"
              className="enc-btn encg-arrow"
              aria-label="Easier"
              disabled={level === 0}
              onClick={() => stepLevel(slot, -1)}
            >
              <Arrow dir="left" />
            </button>
            <span className="encg-diff-value">
              <span>{LEVELS[level].label}</span>
              <span className="encg-diff-bars" aria-hidden="true">
                {LEVELS.map((_, k) => (
                  <span key={k} className={k <= level ? 'is-on' : undefined} />
                ))}
              </span>
            </span>
            <button
              type="button"
              className="enc-btn encg-arrow"
              aria-label="Harder"
              disabled={level === LEVELS.length - 1}
              onClick={() => stepLevel(slot, 1)}
            >
              <Arrow dir="right" />
            </button>
          </div>
          <button
            type="button"
            className="enc-btn encg-remove"
            aria-label={`Remove ${who} from this song`}
            onClick={() => remove(slot.mic_number)}
          >
            <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
              <path d="M2 2l10 10M12 2 2 12" stroke="#CFC7BC" strokeWidth="2.2" strokeLinecap="round" />
            </svg>
          </button>
        </>
      </div>
    );
  };

  const top = (
    <header className="encg-top">
      <ol className="enc-steps" aria-label="Steps">
        <li>Pick a song</li>
        <li className="is-rule" aria-hidden="true" />
        <li className="is-now" aria-current="step">
          Get ready
        </li>
        <li className="is-rule" aria-hidden="true" />
        <li>Sing</li>
      </ol>
    </header>
  );
  const card = (
    <GetReadyCard
      summary={summary}
      coverUrl={props.coverUrl}
      duet={duet}
      currentKey={currentKey}
      guideVocalPct={props.guideVocalPct}
      hasVocalTrack={props.hasVocalTrack}
      vocalSplit={vocalSplit}
      previewPlaying={previewPlaying}
      focused={
        !showFocus
          ? null
          : focused.kind === 'key' ||
              focused.kind === 'vocals' ||
              focused.kind === 'singers' ||
              focused.kind === 'preview'
            ? focused.kind
            : null
      }
      adjustingKey={adjusting?.id === 'key'}
      adjustingVocals={adjusting?.id === 'vocals'}
      adjustingSingers={adjusting?.id === 'singers'}
      singersPct={props.singersPct}
      onSingersChange={setSingers}
      onFocusSingers={() => {
        if (adjusting?.id !== 'singers') {
          setFocus({ kind: 'singers' });
          begin('singers', props.singersPct ?? 0);
        }
      }}
      onHoverSingers={() => hoverFocus({ kind: 'singers' })}
      onHoverPreview={() => hoverFocus({ kind: 'preview' })}
      nav={(c) => navAttr({ kind: c })}
      onKeyChange={setKey}
      onGuideVocalChange={setVocals}
      onSplitVocals={props.onSplitVocals}
      onTogglePreview={props.onTogglePreview}
      onFocusKey={() => {
        if (adjusting?.id !== 'key') {
          setFocus({ kind: 'key' });
          begin('key', currentKey);
        }
      }}
      onHoverKey={() => hoverFocus({ kind: 'key' })}
      onFocusVocals={() => {
        if (adjusting?.id !== 'vocals') {
          setFocus({ kind: 'vocals' });
          begin('vocals', props.guideVocalPct);
        }
      }}
      onHoverVocals={() => hoverFocus({ kind: 'vocals' })}
    />
  );
  const body = (
    <section className="encg-singers" aria-label="Singers">
      <div className="encg-head">
        <h2>Who sings what?</h2>
        <span className="encg-head-hint">
          {heldSlot ? (
            <>
              Moving {heldSlot.singer ?? 'the guest'} — place with <Glyph action="secondary" />
            </>
          ) : (
            'Each singer picks a mic'
          )}
        </span>
      </div>

      <div
        ref={partsBox}
        className="encg-parts"
        style={{ gridTemplateColumns: `repeat(${parts.length}, minmax(0, 1fr))` }}
      >
        {parts.map((part, p) => {
          const label = partLabel(part, p, parts.length);
          const rows = slots.filter((s) => s.part_index === p);
          return (
            <div
              key={part.part_index}
              data-part={part.part_index}
              className={cx('encg-part', heldSlot && duet && heldSlot.part_index === p && 'is-target')}
            >
              <div className="encg-part-head">
                <div>
                  <span className="encg-part-name">{label.name}</span>
                  {label.note ? <span className="encg-part-note">{label.note}</span> : null}
                </div>
                <span className="encg-part-count">
                  {rows.length} {rows.length === 1 ? 'singer' : 'singers'}
                </span>
              </div>

              {rows.map((slot) => renderRow(slot, false))}

              {rows.length === 0 ? <div className="encg-nobody">Nobody on this part yet</div> : null}

              <button
                type="button"
                className={cx('enc-btn encg-add', showFocus && isFocus({ kind: 'add', part: p }) && 'is-focus')}
                {...(showFocus && isFocus({ kind: 'add', part: p }) ? { 'data-focus': '' } : {})}
                {...navAttr({ kind: 'add', part: p })}
                disabled={!canAdd}
                onClick={() => addSinger(p)}
                onMouseEnter={() => hoverFocus({ kind: 'add', part: p })}
              >
                {canAdd ? '+ Add singer' : 'All mics are taken'}
              </button>
            </div>
          );
        })}
        {mouseDrag && heldSlot ? (
          <div ref={ghostRef} className="encg-ghost" style={{ width: mouseDrag.width, height: mouseDrag.height }}>
            {renderRow(heldSlot, true)}
          </div>
        ) : null}
      </div>

      <div className="encg-bench">
        <span className="encg-mic-status">
          {freeMics.length ? `${freeMics.length} ${freeMics.length === 1 ? 'mic' : 'mics'} free` : 'All mics in use'}
        </span>
        {props.eventName ? (
          <span className="encg-start-note encg-event-note">
            <span className="encg-event-dot" aria-hidden="true" />
            {slots.some((s) => !s.singer)
              ? `Guests don't count for ${props.eventName}`
              : `Counts for ${props.eventName}`}
          </span>
        ) : null}
        {vocalSplit?.state === 'waiting' ? (
          <span className="encg-start-note">Starts with the original singer</span>
        ) : null}
        {/* Start sits with the singers, so the hint bar below stays one slim row */}
        <button
          type="button"
          {...(showFocus && isFocus({ kind: 'start' }) ? { 'data-focus': '' } : {})}
          {...navAttr({ kind: 'start' })}
          className={cx('enc-btn encg-start', showFocus && isFocus({ kind: 'start' }) && 'is-focus')}
          onClick={start}
          onMouseEnter={() => hoverFocus({ kind: 'start' })}
        >
          <Glyph action="menu" />
          <span>{slots.length ? 'Start singing' : 'Start without singers'}</span>
        </button>
      </div>
    </section>
  );
  const hints = adjusting ? (
    <footer className="enc-hints">
      <div>
        {adjustHints().map((h) => (
          <Hint key={h.label + h.action} action={h.action ?? 'confirm'} label={h.label} />
        ))}
      </div>
    </footer>
  ) : (
    <footer className="enc-hints">
      <div>
        {held ? (
          <>
            <Hint action="move" label={duet ? 'Move up, down, between parts' : 'Move up or down'} />
            <Hint action="secondary" label="Place" />
            <Hint action="back" label="Put back" />
          </>
        ) : (
          <>
            <Hint action="move" label="Move" />
            {focused.kind === 'key' ||
            focused.kind === 'singers' ||
            (focused.kind === 'vocals' && props.hasVocalTrack) ? (
              <Hint action="confirm" label="Adjust" />
            ) : focused.kind === 'vocals' ? (
              vocalSplit?.state === 'not-queued' ? (
                <Hint action="confirm" label="Split vocals" />
              ) : null
            ) : focusedSlot ? (
              <>
                <Hint action="confirm" label="Singer" />
                <Hint action={['prev', 'next']} label="Difficulty" />
                <Hint action="secondary" label="Pick up" />
                <Hint action="search" label="Remove" />
              </>
            ) : focused.kind === 'add' ? (
              <Hint action="confirm" label="Add singer" />
            ) : focused.kind === 'start' ? (
              <Hint action="confirm" label="Start" />
            ) : null}
            <Hint action="back" label="Back" />
          </>
        )}
      </div>
      <div>
        <Hint action={['jumpPrev', 'jumpNext']} label="Key" />
        <Hint action="options" label="Preview" />
        <Hint action="menu" label="Start" />
      </div>
    </footer>
  );
  const cardTint = summary ? cardColor(summary) : '#F4EFE6';
  const songColor = { '--song': cardTint } as CSSProperties;

  // The name picker: a name another mic has moves that singer here and leaves that mic to Guest.
  const namingSlot = naming !== null ? slots.find((s) => s.mic_number === naming) : undefined;
  const takenBy: Record<string, { mic: number; color?: Mic['color'] }> = {};
  for (const s of slots)
    if (s.singer && s.mic_number !== naming)
      takenBy[s.singer] = { mic: s.mic_number, color: mics.find((m) => m.number === s.mic_number)?.color };
  // Change mic: every connected mic, with who sings on it (picking one of those swaps), and the singer's own marked.
  const changingSlot = changingMic !== null ? slots.find((s) => s.mic_number === changingMic) : undefined;
  const changeChoices = changingSlot
    ? mics
        .filter((m) => m.number === changingSlot.mic_number || (m.connected && m.status === 'connected'))
        .map((m) => {
          const on = slots.find((s) => s.mic_number === m.number);
          return { number: m.number, color: m.color, ...(on ? { holder: on.singer } : {}) };
        })
    : [];
  const emojiSlot = emojiFor !== null ? slots.find((s) => s.mic_number === emojiFor) : undefined;
  const picker = emojiSlot?.singer ? (
    <EmojiPicker
      name={emojiSlot.singer}
      mic={emojiSlot.mic_number}
      color={mics.find((m) => m.number === emojiSlot.mic_number)?.color}
      current={emojiOf(emojis, emojiSlot.singer)}
      taken={takenEmojis(roundSingers, emojis, emojiSlot.singer)}
      onPick={(emoji) => {
        props.onEmojiPick?.(emojiSlot.singer!, emoji);
        setEmojiFor(null);
      }}
      onClose={() => setEmojiFor(null)}
      continued={emojiContinued}
    />
  ) : pickingMic !== null ? (
    <MicPicker
      mics={freeMics.map((m) => ({ number: m.number, color: m.color }))}
      voiced={props.voiced}
      onPick={(mic) => addOnMic(pickingMic, mic)}
      onClose={() => setPickingMic(null)}
    />
  ) : changingSlot ? (
    <MicPicker
      title={changingSlot.singer ? `Which mic for ${changingSlot.singer}?` : 'Which mic for the guest?'}
      mics={changeChoices}
      current={changingSlot.mic_number}
      voiced={props.voiced}
      onPick={(mic) => changeMic(changingSlot.mic_number, mic)}
      onClose={() => setChangingMic(null)}
      continued={changeContinued}
    />
  ) : namingSlot ? (
    <NamePicker
      mic={namingSlot.mic_number}
      color={mics.find((m) => m.number === namingSlot.mic_number)?.color}
      names={allNames}
      current={namingSlot.singer}
      takenBy={takenBy}
      onPick={(name) => {
        props.onSlotsCommit(
          slots.map((s) =>
            s.mic_number === namingSlot.mic_number
              ? { ...s, singer: name }
              : name && s.singer === name
                ? { ...s, singer: null }
                : s
          )
        );
        if (name) {
          if (!allNames.includes(name)) setExtraNames((n) => [name, ...n]);
          props.onNameUsed(name);
        }
        setNaming(null);
        // A new player picks their emoji next (Back skips it).
        if (name && props.onEmojiPick && !allNames.includes(name) && !emojiOf(emojis, name)) {
          openEmoji(namingSlot.mic_number, true);
        }
      }}
      onDeleteName={(name) => {
        setExtraNames((n) => n.filter((x) => x !== name));
        props.onNameDeleted(name);
      }}
      onClose={() => setNaming(null)}
      continued={namingContinued}
      onChangeMic={() => openChangeMic(namingSlot.mic_number, true)}
      emoji={slotEmojis[namingSlot.mic_number]}
      onEmoji={namingSlot.singer && props.onEmojiPick ? () => openEmoji(namingSlot.mic_number, true) : undefined}
    />
  ) : null;

  if (props.frame) {
    const stage = props.frame.top.closest<HTMLElement>('.enc');
    return (
      <ScopeProvider name="get-ready">
        <InSlots
          slots={props.frame}
          pieces={{ top, body, card, hints }}
          className={cx('encg-scope', props.still && 'is-still')}
          style={songColor}
        />
        {picker && stage ? createPortal(picker, stage) : null}
      </ScopeProvider>
    );
  }
  return (
    <ScopeProvider name="get-ready">
      <div className={cx('enc encg', props.still && 'is-still')} style={songColor}>
        {top}
        <div className="encg-main">
          {card}
          {body}
        </div>
        {hints}
        {picker}
      </div>
    </ScopeProvider>
  );
});

/**
 * The mic's voice behind its singer row: a fill in the mic's colour as wide as the mic's live level, so singing into a
 * mic shows which row it is. Reads the levels source itself and sets the width directly, so the screen doesn't
 * re-render with every level.
 */
function VoiceFill({ levels, mic }: { levels: Source<Record<number, number>>; mic: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const draw = () => {
      const level = Math.max(0, Math.min(1, levels.get()[mic] ?? 0));
      ref.current?.style.setProperty('--level', String(level));
    };
    draw();
    return levels.subscribe(draw);
  }, [levels, mic]);
  return (
    <span className="encg-voice" aria-hidden="true">
      <span ref={ref} className="encg-voice-fill" />
    </span>
  );
}
