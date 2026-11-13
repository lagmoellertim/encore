import { useLayoutEffect, useRef, type CSSProperties, type ChangeEventHandler, type MutableRefObject, type ReactNode, type Ref } from 'react';
import { useDevice } from '../InputDevice';
import { clamp, cx, MIC_COLORS, micColor, type Device, type GlyphAction, type MicColor, type PadFamily } from '../lib';
import { IconButton } from './actions';
import { Icon, type IconName, type IconProps } from './foundations';
import { InputGlyph } from './input';
import { PreviewIndicator } from './songs';

export interface SegmentedProps {
  options: (string | { label: string; description?: string })[];
  value?: number;
  onChange?: (index: number) => void;
  /** `accent` uses lime for the selected value — only if nothing else on screen is lime. */
  tone?: 'light' | 'accent';
  block?: boolean;
  focusedIndex?: number;
  label?: string;
  className?: string;
}

/** Mode and difficulty choosers (Together / Duet / Battle). */
export function Segmented({ options, value = 0, onChange, tone, block, focusedIndex, label, className }: SegmentedProps) {
  return (
    <div className={cx('ah-seg', tone === 'accent' && 'is-accent', block && 'is-block', className)} role="radiogroup" aria-label={label}>
      {options.map((o, i) => {
        const text = typeof o === 'string' ? o : o.label;
        const desc = typeof o === 'string' ? null : o.description;
        return (
          <button
            key={i}
            type="button"
            role="radio"
            className={cx('ah-seg-opt', 'ah-int', focusedIndex === i && 'ah-focused')}
            aria-checked={i === value}
            onClick={() => onChange?.(i)}
          >
            <span>{text}</span>
            {desc ? <small>{desc}</small> : null}
          </button>
        );
      })}
    </div>
  );
}

export interface ToggleProps { checked: boolean; onChange?: (checked: boolean) => void; label: string; focused?: boolean; className?: string }

export function Toggle({ checked, onChange, label, focused, className }: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      className={cx('ah-toggle', 'ah-int', focused && 'ah-focused', className)}
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange?.(!checked)}
    >
      <span className="ah-toggle-knob" />
    </button>
  );
}

export interface SliderProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange?: (value: number) => void;
  label?: string;
  focused?: boolean;
  format?: (v: number) => string;
  className?: string;
}

/** −/+ stepper slider. Left/right on the focused row changes it in place (the screen wires the keys). */
export function Slider({ value, min = 0, max = 100, step = 10, onChange, label, focused, format, className }: SliderProps) {
  const v = clamp(value ?? min, min, max);
  const pct = ((v - min) / (max - min)) * 100;
  const set = (n: number) => {
    const next = clamp(n, min, max);
    if (next !== v) onChange?.(next);
  };
  const trackRef = useRef<HTMLDivElement>(null);
  // Click or drag on the track: the pointer's spot, snapped to the slider's steps.
  const setFromPointer = (clientX: number) => {
    const rect = trackRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0) return;
    const raw = min + clamp((clientX - rect.left) / rect.width, 0, 1) * (max - min);
    set(min + Math.round((raw - min) / step) * step);
  };
  const setFromPointerRef = useRef(setFromPointer);
  setFromPointerRef.current = setFromPointer;
  return (
    <div className={cx('ah-slider', focused && 'is-focused', className)}>
      <button type="button" className="ah-step ah-int" aria-label={`Decrease ${label || ''}`} onClick={() => set(v - step)}>−</button>
      <div
        ref={trackRef}
        className="ah-slider-track"
        role="slider"
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={v}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          setFromPointer(e.clientX);
          // Follow the pointer anywhere on the page until it's released, so a drag past either
          // end pins the value there and a release off the track still ends the drag.
          const move = (ev: PointerEvent) => setFromPointerRef.current(ev.clientX);
          const end = () => {
            window.removeEventListener('pointermove', move);
            window.removeEventListener('pointerup', end);
            window.removeEventListener('pointercancel', end);
          };
          window.addEventListener('pointermove', move);
          window.addEventListener('pointerup', end);
          window.addEventListener('pointercancel', end);
        }}
        onClick={(e) => {
          e.stopPropagation();
          setFromPointer(e.clientX);
        }}
      >
        <div className="ah-slider-fill" style={{ width: `${pct}%` }} />
        <span className="ah-slider-knob" style={{ left: `${pct}%` }} />
      </div>
      <button type="button" className="ah-step ah-int" aria-label={`Increase ${label || ''}`} onClick={() => set(v + step)}>+</button>
      <span className="ah-slider-value">{format ? format(v) : v}</span>
    </div>
  );
}

export interface PickerProps { options: string[]; value?: number; onChange?: (index: number) => void; label?: string; focused?: boolean; className?: string }

/** ‹ value › picker. Loops: the only kind of list where focus/value wraps. */
export function Picker({ options, value = 0, onChange, label, focused, className }: PickerProps) {
  const i = clamp(value, 0, Math.max(0, options.length - 1));
  const set = (n: number) => onChange?.((n + options.length) % options.length);
  return (
    <div className={cx('ah-picker', focused && 'is-focused', className)} role="group" aria-label={label}>
      <IconButton icon="back" size="s" label="Previous option" onClick={() => set(i - 1)} className="ah-step" />
      <div className="ah-picker-mid">
        <span className="ah-picker-value" aria-live="polite">{options[i]}</span>
        <span className="ah-picker-dots" aria-hidden="true">
          {options.map((_, j) => <span key={j} className={j === i ? 'is-on' : ''} />)}
        </span>
      </div>
      <IconButton icon="forward" size="s" label="Next option" onClick={() => set(i + 1)} className="ah-step" />
    </div>
  );
}

export interface SettingRowProps {
  label: ReactNode;
  sub?: ReactNode;
  lead?: ReactNode;
  icon?: IconName;
  detail?: ReactNode;
  opens?: boolean;
  action?: boolean;
  tone?: 'default' | 'danger';
  dimmed?: boolean;
  focused?: boolean;
  onFocus?: () => void;
  onClick?: () => void;
  children?: ReactNode;
  className?: string;
}

/** A settings row: label on the left, one Slider / Picker / Toggle / Button on the right, or action/folder/opening variants. */
export function SettingRow({
  label,
  sub,
  lead,
  icon,
  detail,
  opens,
  action,
  tone = 'default',
  dimmed,
  focused,
  onFocus,
  onClick,
  children,
  className,
}: SettingRowProps) {
  const isDanger = tone === 'danger';
  const effectiveLead = lead ?? (action && icon ? (
    <span className="ah-setting-action-icon">
      <Icon name={icon} size={28} />
    </span>
  ) : null);

  const handleClick = () => {
    onFocus?.();
    onClick?.();
  };

  return (
    <div
      className={cx(
        'ah-setting',
        action && 'is-action',
        isDanger && 'is-danger',
        dimmed && 'is-dimmed',
        Boolean(effectiveLead) && 'has-lead',
        focused && 'is-focused',
        className,
      )}
      onClick={handleClick}
    >
      {effectiveLead ? <div className="ah-setting-lead">{effectiveLead}</div> : null}
      <button
        type="button"
        className="ah-setting-label"
        onClick={(e) => {
          e.stopPropagation();
          handleClick();
        }}
      >
        <span className="ah-setting-title">{label}</span>
        {sub ? <span className="ah-setting-sub">{sub}</span> : null}
      </button>
      {children ? <div className="ah-setting-control">{children}</div> : null}
      {detail ? <span className="ah-setting-detail">{detail}</span> : null}
      {opens ? <Icon name="forward" size={28} className="ah-setting-chev" /> : null}
    </div>
  );
}

export interface SearchFieldProps {
  value?: string;
  defaultValue?: string;
  onChange?: ChangeEventHandler<HTMLInputElement>;
  placeholder?: string;
  count?: number;
  focused?: boolean;
  label?: string;
  id?: string;
  className?: string;
  /** Controlled cursor position (selectionStart and selectionEnd). */
  cursorPosition?: number;
  inputRef?: Ref<HTMLInputElement>;
  onClose?: () => void;
  showClose?: boolean;
  /** Custom close button slot. */
  closeButton?: ReactNode;
}

/** The big search field; the keyboard types into it directly. */
export function SearchField({
  value,
  defaultValue,
  onChange,
  placeholder,
  count,
  focused,
  label,
  id = 'ah-search',
  className,
  cursorPosition,
  inputRef,
  onClose,
  showClose,
  closeButton,
}: SearchFieldProps) {
  const internalInputRef = useRef<HTMLInputElement>(null);
  const resolvedRef = (inputRef as MutableRefObject<HTMLInputElement | null>) || internalInputRef;

  useLayoutEffect(() => {
    if (cursorPosition != null && resolvedRef.current) {
      resolvedRef.current.setSelectionRange(cursorPosition, cursorPosition);
    }
  }, [cursorPosition, resolvedRef]);

  const hasClose = showClose ?? (onClose != null);

  return (
    <label htmlFor={id} className={cx('ah-search', focused && 'is-focused', className)}>
      <Icon name="search" size={36} strokeWidth={2.4} />
      <span className="ah-sr">{label || 'Search songs and artists'}</span>
      <input
        ref={resolvedRef}
        id={id}
        value={value}
        defaultValue={value == null ? defaultValue : undefined}
        onChange={onChange}
        placeholder={placeholder || 'Start typing…'}
        autoComplete="off"
      />
      {count != null && count > 0 ? (
        <span className="ah-search-count">{count + (count === 1 ? ' match' : ' matches')}</span>
      ) : null}
      {closeButton ? (
        closeButton
      ) : hasClose ? (
        <IconButton
          icon="close"
          label="Close search"
          size="m"
          className="ah-search-close"
          onClick={(e) => {
            e.stopPropagation();
            onClose?.();
          }}
        />
      ) : null}
    </label>
  );
}

export interface KeyButtonProps {
  label?: ReactNode;
  /** Pad shortcut shown on the key, so it follows the pad family (LT on Xbox, L2 on PlayStation). */
  action?: GlyphAction;
  device?: Device;
  icon?: IconProps['name'];
  focused?: boolean;
  /** Grid columns to span. */
  span?: number;
  /** 'compact' (72px) for search on-screen keyboard, or 'default' (88px). */
  size?: 'default' | 'compact';
  onPress?: () => void;
  ariaLabel?: string;
  className?: string;
  style?: CSSProperties;
}

/** On-screen keyboard key for pad text entry. */
export function KeyButton({
  label,
  action,
  device: explicit,
  icon,
  focused,
  span,
  size = 'default',
  onPress,
  ariaLabel,
  className,
  style,
}: KeyButtonProps) {
  const device = useDevice(explicit);
  const wide = !!(action || icon || (label && String(label).length > 2));
  const shortcut: GlyphAction | undefined = action ?? (
    label === 'Space' ? 'jumpNext' :
    (label === '123' || label === 'ABC') ? 'jumpPrev' :
    label === 'Delete' ? 'secondary' :
    undefined
  );

  return (
    <button
      type="button"
      className={cx('ah-key', 'ah-int', size === 'compact' && 'is-compact', wide && 'is-wide', focused && 'ah-focused', className)}
      style={{
        ...(span ? { gridColumn: `span ${span}` } : {}),
        ...style,
      }}
      onClick={onPress}
      aria-label={ariaLabel}
    >
      {shortcut ? <InputGlyph action={shortcut} device={device} size={size === 'compact' ? 's' : 'm'} tone={focused ? 'onAccent' : undefined} decorative /> : null}
      {icon ? <Icon name={icon} size={size === 'compact' ? 24 : 30} /> : null}
      {label}
    </button>
  );
}

export interface StepperProps {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange?: (value: number) => void;
  format?: (value: number) => string;
  label?: string;
  focused?: boolean;
  className?: string;
}

/** Signed value with arrows (‹ −2 ›). Used for Key transposition in pause and Get Ready. */
export function Stepper({
  value,
  min = -6,
  max = 6,
  step = 1,
  onChange,
  format,
  label,
  focused,
  className,
}: StepperProps) {
  const v = clamp(value ?? 0, min, max);
  const set = (n: number) => onChange?.(clamp(n, min, max));
  const displayVal = format
    ? format(v)
    : v > 0
    ? `+${v}`
    : v < 0
    ? `−${Math.abs(v)}`
    : '0';

  return (
    <div
      className={cx('ah-stepper', focused && 'is-focused', className)}
      role="group"
      aria-label={label}
    >
      <button
        type="button"
        className="ah-step ah-int"
        aria-label={`Decrease ${label || 'value'}`}
        onClick={(e) => {
          e.stopPropagation();
          set(v - step);
        }}
        disabled={v <= min}
      >
        <svg viewBox="0 0 24 24" width={26} height={26} fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M15 6l-6 6 6 6" />
        </svg>
      </button>
      <b className="ah-stepper-val">{displayVal}</b>
      <button
        type="button"
        className="ah-step ah-int"
        aria-label={`Increase ${label || 'value'}`}
        onClick={(e) => {
          e.stopPropagation();
          set(v + step);
        }}
        disabled={v >= max}
      >
        <svg viewBox="0 0 24 24" width={26} height={26} fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M9 6l6 6-6 6" />
        </svg>
      </button>
    </div>
  );
}

export interface SkipPromptProps {
  label?: string;
  action?: GlyphAction;
  device?: Device;
  family?: PadFamily;
  onClick?: () => void;
  className?: string;
  style?: CSSProperties;
}

/** Skip prompt: lime confirm glyph and label on a dark pill. Offered during gaps in singing. */
export function SkipPrompt({
  label = 'Skip break',
  action = 'confirm',
  device: explicitDevice,
  family,
  onClick,
  className,
  style,
}: SkipPromptProps) {
  const device = useDevice(explicitDevice);
  return (
    <button
      type="button"
      className={cx('ah-skip-prompt', className)}
      onClick={onClick}
      aria-label={label}
      style={style}
    >
      <InputGlyph action={action} device={device} family={family} size="m" decorative />
      <span className="ah-skip-label">{label}</span>
    </button>
  );
}

export function stepMicColor(
  current: MicColor,
  delta: number,
  taken: (MicColor | string)[] = [],
): MicColor {
  const normTaken = new Set(taken.map((t) => t.toLowerCase()));
  const total = MIC_COLORS.length;
  const currentIndex = MIC_COLORS.indexOf(current.toLowerCase() as MicColor);
  const start = currentIndex >= 0 ? currentIndex : 0;
  const dir = delta >= 0 ? 1 : -1;

  for (let k = 1; k <= total; k++) {
    const nextIdx = (start + dir * k + total * 10) % total;
    const candidate = MIC_COLORS[nextIdx];
    if (!normTaken.has(candidate)) {
      return candidate;
    }
  }
  return current;
}

export interface MicColorPickerProps {
  value: MicColor;
  onChange?: (color: MicColor) => void;
  taken?: (MicColor | string)[];
  label?: string;
  focused?: boolean;
  className?: string;
}

/** ‹ swatch + color name ›, the 12 mic colors, no dots, wraps, and skips the colors passed as taken. Same height and arrows as Picker. */
export function MicColorPicker({
  value,
  onChange,
  taken = [],
  label = 'Mic color',
  focused,
  className,
}: MicColorPickerProps) {
  const step = (delta: number) => {
    const next = stepMicColor(value, delta, taken);
    if (next !== value) {
      onChange?.(next);
    }
  };

  const displayName = value.charAt(0).toUpperCase() + value.slice(1);

  return (
    <div
      className={cx('ah-picker', 'ah-color-picker', focused && 'is-focused', className)}
      role="group"
      aria-label={label}
      tabIndex={focused ? 0 : -1}
      onKeyDown={(e) => {
        if (e.key === 'ArrowLeft') {
          e.preventDefault();
          step(-1);
        } else if (e.key === 'ArrowRight') {
          e.preventDefault();
          step(1);
        }
      }}
    >
      <IconButton
        icon="back"
        size="s"
        label="Previous color"
        onClick={() => step(-1)}
        className="ah-step"
      />
      <div className="ah-picker-mid">
        <span className="ah-picker-value ah-color-picker-value" aria-live="polite">
          <span
            className="ah-color-swatch"
            style={{ background: micColor(value) }}
            aria-hidden="true"
          />
          <span>{displayName}</span>
        </span>
      </div>
      <IconButton
        icon="forward"
        size="s"
        label="Next color"
        onClick={() => step(1)}
        className="ah-step"
      />
    </div>
  );
}

export function moveInputGrid(
  current: number,
  direction: 'left' | 'right' | 'up' | 'down',
  totalInputs: number,
  usedChannels: Set<number> | number[] | Record<number, any>,
): { next: number; leave?: 'up' | 'down' } {
  const usedSet =
    usedChannels instanceof Set
      ? usedChannels
      : Array.isArray(usedChannels)
      ? new Set(usedChannels)
      : new Set(Object.keys(usedChannels).map(Number));

  const free: number[] = [];
  for (let c = 1; c <= totalInputs; c++) {
    if (!usedSet.has(c)) {
      free.push(c);
    }
  }

  if (direction === 'left') {
    const earlier = free.filter((c) => c < current);
    if (earlier.length > 0) {
      return { next: earlier[earlier.length - 1] };
    }
    return { next: current };
  }

  if (direction === 'right') {
    const later = free.filter((c) => c > current);
    if (later.length > 0) {
      return { next: later[0] };
    }
    return { next: current };
  }

  if (direction === 'up') {
    const target = current - 16;
    if (target < 1) {
      return { next: current, leave: 'up' };
    }
    const sorted = [...free].sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
    if (sorted.length > 0 && Math.abs(sorted[0] - target) < 16) {
      return { next: sorted[0] };
    }
    return { next: current, leave: 'up' };
  }

  if (direction === 'down') {
    const target = current + 16;
    if (target > totalInputs) {
      return { next: current, leave: 'down' };
    }
    const sorted = [...free].sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
    if (sorted.length > 0 && Math.abs(sorted[0] - target) < 16) {
      return { next: sorted[0] };
    }
    return { next: current, leave: 'down' };
  }

  return { next: current };
}

export interface InputGridProps {
  /** Number of inputs on this interface (e.g. 16, 32). */
  inputs: number;
  /** Selected input channel (1-indexed). */
  selected?: number;
  onSelect?: (channel: number) => void;
  /**
   * Channels in use by other mics, mapped to mic color (e.g. { 1: 'cyan', 2: 'pink' }).
   * Used channels are dimmed and cannot be selected.
   */
  used?: Record<number, MicColor> | Map<number, MicColor>;
  /** Channel currently lit (being sung into). */
  litChannel?: number | null;
  /** Live audio levels (0–1) per channel. */
  levels?: Record<number, number>;
  focused?: boolean;
  className?: string;
}

/**
 * An interface's inputs as numbered 56 × 64 px cells, 16 per row, each with a thin live level bar.
 * Arrow keys and the pad are the screen's job (via the input router and `moveInputGrid`); the grid
 * handles clicks only, so one key press is never handled twice.
 */
export function InputGrid({
  inputs,
  selected = 1,
  onSelect,
  used = {},
  litChannel,
  levels = {},
  focused,
  className,
}: InputGridProps) {
  const usedMap: Record<number, MicColor> =
    used instanceof Map ? Object.fromEntries(used.entries()) : used;

  const cells = [];
  for (let c = 1; c <= inputs; c++) {
    const isUsed = c in usedMap;
    const isSelected = c === selected;
    const isLit = litChannel === c;
    const micCol = usedMap[c];
    const lvl = clamp(levels[c] ?? 0, 0, 1);

    cells.push(
      <button
        key={c}
        type="button"
        className={cx(
          'ah-input-cell',
          isUsed && 'is-used',
          isSelected && 'is-selected',
          isLit && 'is-lit',
        )}
        disabled={isUsed}
        tabIndex={-1}
        aria-pressed={isSelected}
        aria-label={`Input ${c}${isUsed ? `, used by ${micCol} mic` : ''}${isLit ? ', active audio' : ''}`}
        onClick={() => {
          if (!isUsed) onSelect?.(c);
        }}
      >
        {isUsed && micCol ? (
          <i
            className="ah-input-dot"
            style={{ background: micColor(micCol) }}
            aria-hidden="true"
          />
        ) : null}
        <span>{c}</span>
        <span className="ah-input-lvl" aria-hidden="true">
          <b
            className="ah-input-lvl-fill"
            style={{ width: `${Math.round(lvl * 100)}%` }}
          />
        </span>
      </button>,
    );
  }

  return (
    <div
      className={cx('ah-input-grid', focused && 'is-focused', className)}
      role="grid"
      aria-label="Audio inputs"
    >
      {cells}
    </div>
  );
}

export interface SoundRowProps {
  /** 'value' (label + note over stepper/slider) or 'transport' (preview 88px row) */
  variant?: 'value' | 'transport';
  label?: string;
  sub?: ReactNode;
  focused?: boolean;
  onFocus?: () => void;
  onClick?: () => void;
  /** Transport form only: whether preview is playing */
  playing?: boolean;
  onTogglePlay?: () => void;
  /** Value form only: control element (Stepper or Slider) */
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
}

/**
 * SoundRow: an inset row on the screen color (rgba(13,11,20,.5), radius 22, no background change on focus).
 * Value form: label and note on one line over a full-width Stepper or Slider.
 * Transport form (88 px): a filled play glyph in a white circle, or a filled pause glyph in a lime circle
 * with PreviewIndicator bars at the right while playing.
 */
export function SoundRow({
  variant = 'value',
  label,
  sub,
  focused,
  onFocus,
  onClick,
  playing = false,
  onTogglePlay,
  children,
  className,
  style,
}: SoundRowProps) {
  if (variant === 'transport') {
    const isPlaying = playing;
    const playTitle = label || (isPlaying ? 'Stop preview' : 'Preview');
    return (
      <div
        className={cx(
          'ah-soundrow',
          'is-transport',
          isPlaying && 'is-playing',
          focused && 'is-focused ah-focused',
          className,
        )}
        style={style}
        role="button"
        tabIndex={0}
        onClick={() => {
          onFocus?.();
          onTogglePlay ? onTogglePlay() : onClick?.();
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onFocus?.();
            onTogglePlay ? onTogglePlay() : onClick?.();
          }
        }}
        aria-label={playTitle}
      >
        <span className="ah-soundrow-disc" aria-hidden="true">
          <Icon name={isPlaying ? 'pause' : 'play'} size={22} filled />
        </span>
        <div className="ah-soundrow-text">
          <b className="ah-soundrow-title">{playTitle}</b>
          {sub ? <span className="ah-soundrow-sub">{sub}</span> : null}
        </div>
        {isPlaying ? (
          <PreviewIndicator label="" playing={true} className="ah-soundrow-ind" />
        ) : null}
      </div>
    );
  }

  return (
    <div
      className={cx(
        'ah-soundrow',
        'is-value',
        focused && 'is-focused ah-focused',
        className,
      )}
      style={style}
      onClick={onFocus}
    >
      <div className="ah-soundrow-header">
        <b className="ah-soundrow-label">{label}</b>
        {sub ? (
          <span className={cx('ah-soundrow-sub', typeof sub === 'string' && (sub.includes('%') || sub === 'Off') && 'is-val')}>
            {sub}
          </span>
        ) : null}
      </div>
      <div className="ah-soundrow-control">
        {children}
      </div>
    </div>
  );
}


