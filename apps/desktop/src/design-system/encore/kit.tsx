import {
  createElement,
  useCallback,
  useEffect,
  useRef,
  useState,
  type AnchorHTMLAttributes,
  type ButtonHTMLAttributes,
  type CSSProperties,
  type HTMLAttributes,
  type ReactNode,
} from 'react';
import { ScopeProvider, useAction, useInputDevice } from '../../input';
import { MIC_COLORS, clamp, type GlyphAction, type MicColor, type MicNumber } from '../lib';
import { Glyph, cx, type Hint } from './components';
import { Emoji } from './emoji';
import { Icon, type IconName, type IconProps } from './icons';
import { micColor, micColorName } from './mics';
import { inputTileLayout, stepMicColor } from './logic';

/*
 * Encore's screen and control components (2026-11-14). They keep the props of the components the screens were
 * built with, so a screen moves to Encore by importing from here; the markup and the look are Encore's (kit.css).
 *
 * Focus: the one element with pad or keyboard focus gets `is-focus` (its ivory ring) and `data-focus` (what the
 * harness counts). With the mouse in use the ring is hidden; hover never draws it.
 */

/** The props a focused element carries. */
const focusAttrs = (focused: boolean | undefined) => (focused ? { 'data-focus': '' } : {});

// ---------------------------------------------------------------------------------------------- hints

/** The controls strip pinned to the bottom of a screen: one glyph and label per thing the input does. */
export function HintBar({ hints, children, className }: { hints: Hint[]; children?: ReactNode; className?: string }) {
  const { device } = useInputDevice();
  return (
    <footer className={cx('enc-hints enck-hintbar', className)} role="note" aria-label="Controls">
      <div>
        {hints.map((h, i) => {
          const actions = h.actions ?? (h.action ? [h.action] : []);
          const clickable = device === 'mouse' && !!h.onClick;
          return (
            <span
              key={i}
              className={cx('enc-hint', clickable && 'is-clickable')}
              onClick={clickable ? h.onClick : undefined}
            >
              {actions.length ? <Glyph action={actions.length === 1 ? actions[0] : actions} /> : null}
              {h.label}
            </span>
          );
        })}
      </div>
      {children ? <div>{children}</div> : null}
    </footer>
  );
}

// ---------------------------------------------------------------------------------------------- screen

export interface ScreenProps {
  title?: ReactNode;
  /** Muted text after the title, e.g. a count. */
  count?: ReactNode;
  /** Shows the back button. B / Esc / right-click call the same handler. */
  onBack?: () => void;
  backFocused?: boolean;
  /** Right side of the top line. */
  status?: ReactNode;
  hints?: Hint[];
  hintEnd?: ReactNode;
  /** 'none' draws no top line and no hints (a screen that lays itself out); the others draw the same top line. */
  variant?: 'none' | 'reduced' | 'full' | 'library';
  children: ReactNode;
  className?: string;
}

/** A screen on Encore's stage: top line (back, title, status), the content, the hint bar. Soft grain on black. */
export function Screen({
  title,
  count,
  onBack,
  backFocused,
  status,
  hints = [],
  hintEnd,
  variant,
  children,
  className,
}: ScreenProps) {
  return (
    <div className={cx('enc enck-screen', className)}>
      {variant === 'none' ? null : (
        <header className="enck-top">
          {onBack ? <IconButton icon="back" label="Back" size="m" onClick={onBack} focused={backFocused} /> : null}
          {title != null ? (
            <h1 className="enck-title">
              {title}
              {count != null ? <span className="enck-count">{count}</span> : null}
            </h1>
          ) : null}
          <span style={{ flex: 1 }} />
          {status ? <div className="enck-status">{status}</div> : null}
        </header>
      )}
      <main className="enck-body">{children}</main>
      {variant !== 'none' && hints.length > 0 ? <HintBar hints={hints}>{hintEnd}</HintBar> : null}
    </div>
  );
}

/**
 * The ground under a screen. Encore's ground is always the same (soft grain on black, from `.enc`), so this draws
 * nothing; it stays so screens built with a ground keep their shape.
 */
export function ScreenColor(_props: {
  color?: string | null;
  cover?: string | null;
  reduceMotionSetting?: boolean;
  className?: string;
}) {
  return null;
}

/** A raised surface. `sunken` is a quieter one with an optional overline. */
export function Panel({
  tone = 'default',
  label,
  showLabel,
  as = 'div',
  className,
  children,
  ...rest
}: HTMLAttributes<HTMLElement> & {
  tone?: 'default' | 'sunken';
  label?: string;
  showLabel?: boolean;
  as?: keyof HTMLElementTagNameMap;
}) {
  return createElement(
    as,
    { ...rest, className: cx('enck-panel', tone === 'sunken' && 'is-sunken', className), 'aria-label': label },
    label && showLabel !== false && tone === 'sunken' ? <span className="enck-overline">{label}</span> : null,
    children
  );
}

/** Vertical section list (Settings). The current section is filled ivory; the pad's focus rings its item. */
export function SideNav({
  items,
  value = 0,
  onChange,
  focusedIndex,
  width,
  label,
  className,
}: {
  items: { label: string; icon?: IconProps['name'] }[];
  value?: number;
  onChange?: (index: number) => void;
  focusedIndex?: number;
  width?: number;
  label?: string;
  className?: string;
}) {
  return (
    <nav className={cx('enck-nav', className)} aria-label={label || 'Sections'} style={width ? { width } : undefined}>
      {items.map((it, i) => (
        <button
          key={i}
          type="button"
          className={cx('enc-btn enck-nav-item', i === value && 'is-current', focusedIndex === i && 'is-focus')}
          {...focusAttrs(focusedIndex === i)}
          aria-current={i === value ? 'page' : undefined}
          onClick={() => onChange?.(i)}
        >
          {it.icon ? <Icon name={it.icon} size={24} strokeWidth={2.2} /> : null}
          <span>{it.label}</span>
        </button>
      ))}
    </nav>
  );
}

// ---------------------------------------------------------------------------------------------- actions

export interface ButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  /** `primary` is the one ivory button where a screen commits something. */
  variant?: 'primary' | 'secondary' | 'ghost';
  size?: 'm' | 'l' | 'xl';
  /** Shows this action's glyph on the last pad or keyboard used. */
  action?: GlyphAction;
  icon?: IconProps['name'];
  focused?: boolean;
  block?: boolean;
  href?: string;
  children?: ReactNode;
}

export function Button({
  variant = 'primary',
  size = 'l',
  action,
  icon,
  focused,
  block,
  href,
  disabled,
  className,
  children,
  ...rest
}: ButtonProps) {
  const cls = cx(
    'enc-btn enck-button',
    `is-${variant}`,
    `is-${size}`,
    block && 'is-block',
    focused && 'is-focus',
    disabled && 'is-disabled',
    className
  );
  const kids = (
    <>
      {action ? <Glyph action={action} /> : null}
      {icon ? <Icon name={icon} size={size === 'm' ? 20 : 24} /> : null}
      <span>{children}</span>
    </>
  );
  if (href && !disabled) {
    return (
      <a {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)} href={href} className={cls} {...focusAttrs(focused)}>
        {kids}
      </a>
    );
  }
  return (
    <button type="button" {...rest} className={cls} disabled={disabled} {...focusAttrs(focused)}>
      {kids}
    </button>
  );
}

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: IconProps['name'];
  /** Required accessible name. */
  label: string;
  size?: 's' | 'm' | 'l';
  pressed?: boolean;
  filledWhenPressed?: boolean;
  focused?: boolean;
}

export function IconButton({
  icon,
  label,
  size = 'l',
  pressed,
  filledWhenPressed,
  focused,
  className,
  ...rest
}: IconButtonProps) {
  const filled = !!pressed && filledWhenPressed !== false && (icon === 'heart' || icon === 'star');
  return (
    <button
      type="button"
      {...rest}
      className={cx('enc-btn enck-iconbtn', `is-${size}`, focused && 'is-focus', className)}
      {...focusAttrs(focused)}
      aria-label={label}
      aria-pressed={pressed == null ? undefined : pressed}
    >
      <Icon
        name={icon}
        size={size === 's' ? 18 : size === 'm' ? 24 : 30}
        filled={filled}
        strokeWidth={size === 's' ? 2.8 : 2.4}
      />
    </button>
  );
}

// ---------------------------------------------------------------------------------------------- people

/** A mic: its number on its colour (a disc), or "Mic N" with the mic icon in its colour (a label). */
export function MicTag({
  mic,
  color,
  variant = 'label',
  status = 'connected',
  label,
  size,
  className,
  emoji,
}: {
  mic: MicNumber;
  color?: MicColor;
  /** The singer's emoji: shown in the dot instead of the mic (and in the number's place). */
  emoji?: string;
  /** label: icon and "Mic n"; number: the round dot with the number (Settings); dot: the round dot with a mic. */
  variant?: 'label' | 'number' | 'dot';
  status?: 'connected' | 'missing' | 'needs_identifying';
  label?: string;
  size?: number;
  className?: string;
}) {
  const c = micColor(color);
  if (variant === 'dot') {
    // A mic as people see it: its colour. The number is only its slot (Settings → Mics shows it).
    const px = size ?? 44;
    return (
      <span
        className={cx(
          'enck-micnum is-dot',
          status === 'missing' && 'is-missing',
          status === 'needs_identifying' && 'is-identifying',
          className
        )}
        style={{ '--mic': c, width: size, height: size } as CSSProperties}
        role="img"
        aria-label={label ?? `${micColorName(color)} mic`}
      >
        {emoji ? (
          <span className="enck-micnum-emoji" style={{ fontSize: Math.round(px * 0.56) }} aria-hidden="true">
            <Emoji emoji={emoji} />
          </span>
        ) : (
          <Icon name="mic" size={Math.round(px * 0.5)} strokeWidth={2.4} />
        )}
      </span>
    );
  }
  if (variant === 'number') {
    return (
      <span
        className={cx(
          'enck-micnum',
          status === 'missing' && 'is-missing',
          status === 'needs_identifying' && 'is-identifying',
          className
        )}
        style={
          {
            '--mic': c,
            width: size,
            height: size,
            ...(size ? { fontSize: Math.max(16, Math.round(size * 0.46)) } : {}),
          } as CSSProperties
        }
      >
        {emoji ? (
          <span className="enck-micnum-emoji">
            <Emoji emoji={emoji} />
          </span>
        ) : (
          mic
        )}
      </span>
    );
  }
  return (
    <span className={cx('enck-mictag', className)} style={{ color: c }}>
      <Icon name="mic" size={22} strokeWidth={2.4} />
      {label || `Mic ${mic}`}
    </span>
  );
}

// ---------------------------------------------------------------------------------------------- controls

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
  adjusting?: boolean;
  onFocus?: () => void;
  onClick?: () => void;
  onPointerEnter?: () => void;
  children?: ReactNode;
  className?: string;
}

/** A settings row: the label left, one control (Slider, Picker, Toggle, Stepper) right; or an action or a row that opens a page. */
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
  adjusting,
  onFocus,
  onClick,
  onPointerEnter,
  children,
  className,
}: SettingRowProps) {
  const effectiveLead =
    lead ??
    (action && icon ? (
      <span className="enck-row-icon">
        <Icon name={icon} size={24} />
      </span>
    ) : null);
  const click = () => {
    onFocus?.();
    onClick?.();
  };
  const handleEnter = onPointerEnter ?? onFocus;
  return (
    <div
      className={cx(
        'enck-row',
        action && 'is-action',
        tone === 'danger' && 'is-danger',
        dimmed && 'is-dimmed',
        focused && 'is-focus',
        adjusting && 'is-adjusting',
        className
      )}
      {...focusAttrs(focused)}
      onClick={click}
      onPointerEnter={handleEnter}
      onMouseEnter={handleEnter}
    >
      {effectiveLead ? <div className="enck-row-lead">{effectiveLead}</div> : null}
      <button
        type="button"
        className="enc-btn enck-row-label"
        onClick={(e) => {
          e.stopPropagation();
          click();
        }}
      >
        <span className="enck-row-title">{label}</span>
        {sub ? <span className="enck-row-sub">{sub}</span> : null}
      </button>
      {children ? <div className="enck-row-control">{children}</div> : null}
      {detail ? <span className="enck-row-detail">{detail}</span> : null}
      {opens ? <Icon name="forward" size={24} className="enck-row-chev" /> : null}
    </div>
  );
}

/** An on/off switch: a pill with a knob, ivory when on. */
export function Toggle({
  checked,
  onChange,
  label,
  className,
}: {
  checked: boolean;
  onChange?: (checked: boolean) => void;
  label: string;
  focused?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      className={cx('enc-btn enck-toggle', checked && 'is-on', className)}
      aria-checked={checked}
      aria-label={label}
      onClick={(e) => {
        e.stopPropagation();
        onChange?.(!checked);
      }}
    >
      <span className="enck-toggle-knob" />
      <span className="enck-toggle-text">{checked ? 'On' : 'Off'}</span>
    </button>
  );
}

/** − [track] + value. Left and right on the focused row change it (the screen wires the keys); click or drag the track. */
export function Slider({
  value,
  min = 0,
  max = 100,
  step = 10,
  onChange,
  label,
  format,
  adjusting,
  className,
}: {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange?: (value: number) => void;
  label?: string;
  focused?: boolean;
  adjusting?: boolean;
  format?: (v: number) => string;
  className?: string;
}) {
  const v = clamp(value ?? min, min, max);
  const pct = ((v - min) / (max - min)) * 100;
  const set = (n: number) => {
    const next = clamp(n, min, max);
    if (next !== v) onChange?.(next);
  };
  const trackRef = useRef<HTMLDivElement>(null);
  const fromPointer = (clientX: number) => {
    const r = trackRef.current?.getBoundingClientRect();
    if (!r || r.width <= 0) return;
    const raw = min + clamp((clientX - r.left) / r.width, 0, 1) * (max - min);
    set(min + Math.round((raw - min) / step) * step);
  };
  const fromPointerRef = useRef(fromPointer);
  fromPointerRef.current = fromPointer;
  return (
    <div className={cx('enck-slider', adjusting && 'is-adjusting', className)} onClick={(e) => e.stopPropagation()}>
      <button
        type="button"
        className="enc-btn enck-step"
        aria-label={`Lower ${label || ''}`}
        disabled={v <= min}
        onClick={() => set(v - step)}
      >
        −
      </button>
      <div
        ref={trackRef}
        className="enck-slider-track"
        role="slider"
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={v}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          fromPointer(e.clientX);
          const move = (ev: PointerEvent) => fromPointerRef.current(ev.clientX);
          const end = () => {
            window.removeEventListener('pointermove', move);
            window.removeEventListener('pointerup', end);
            window.removeEventListener('pointercancel', end);
          };
          window.addEventListener('pointermove', move);
          window.addEventListener('pointerup', end);
          window.addEventListener('pointercancel', end);
        }}
      >
        <span className="enck-slider-fill" style={{ width: `${pct}%` }} />
      </div>
      <button
        type="button"
        className="enc-btn enck-step"
        aria-label={`Raise ${label || ''}`}
        disabled={v >= max}
        onClick={() => set(v + step)}
      >
        +
      </button>
      <span className="enck-value">{format ? format(v) : v}</span>
    </div>
  );
}

/** ‹ value ›: picks one of a few options and wraps (the only list that wraps). */
export function Picker({
  options,
  value = 0,
  onChange,
  label,
  adjusting,
  fill,
  className,
}: {
  options: string[];
  value?: number;
  onChange?: (index: number) => void;
  label?: string;
  focused?: boolean;
  adjusting?: boolean;
  /** Takes the whole width: arrows at the ends, the value centered between them, so a longer name moves nothing. */
  fill?: boolean;
  className?: string;
}) {
  const i = clamp(value, 0, Math.max(0, options.length - 1));
  const set = (n: number) => onChange?.((n + options.length) % options.length);
  return (
    <div
      className={cx('enck-picker', fill && 'is-fill', adjusting && 'is-adjusting', className)}
      role="group"
      aria-label={label}
      onClick={(e) => e.stopPropagation()}
    >
      <button type="button" className="enc-btn enck-step" aria-label="Previous option" onClick={() => set(i - 1)}>
        <Icon name="back" size={18} strokeWidth={2.8} />
      </button>
      <span className="enck-picker-value" aria-live="polite">
        <b>{options[i]}</b>
        <span className="enck-picker-dots" aria-hidden="true">
          {options.map((_, j) => (
            <i key={j} className={j === i ? 'is-on' : undefined} />
          ))}
        </span>
      </span>
      <button type="button" className="enc-btn enck-step" aria-label="Next option" onClick={() => set(i + 1)}>
        <Icon name="forward" size={18} strokeWidth={2.8} />
      </button>
    </div>
  );
}

/** − value +: a signed value (the key). */
export function Stepper({
  value,
  min = -6,
  max = 6,
  step = 1,
  onChange,
  format,
  sub,
  label,
  adjusting,
  className,
}: {
  value: number;
  min?: number;
  max?: number;
  step?: number;
  onChange?: (value: number) => void;
  format?: (value: number) => string;
  sub?: ReactNode;
  label?: string;
  focused?: boolean;
  adjusting?: boolean;
  className?: string;
}) {
  const v = clamp(value ?? 0, min, max);
  const set = (n: number) => onChange?.(clamp(n, min, max));
  const shown = format ? format(v) : v > 0 ? `+${v}` : v < 0 ? `−${Math.abs(v)}` : '0';
  return (
    <div
      className={cx('enck-stepper', adjusting && 'is-adjusting', className)}
      role="group"
      aria-label={label}
      onClick={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        className="enc-btn enck-step"
        aria-label={`Lower ${label || 'value'}`}
        disabled={v <= min}
        onClick={() => set(v - step)}
      >
        −
      </button>
      <span className="enck-value">
        <span>{shown}</span>
        {sub ? <small className="enck-value-sub">{sub}</small> : null}
      </span>
      <button
        type="button"
        className="enc-btn enck-step"
        aria-label={`Raise ${label || 'value'}`}
        disabled={v >= max}
        onClick={() => set(v + step)}
      >
        +
      </button>
    </div>
  );
}

/** ‹ swatch + colour name ›: the mic colours, wrapping, skipping the ones other mics have. */
export function MicColorPicker({
  value,
  onChange,
  taken = [],
  label = 'Mic color',
  adjusting,
  className,
}: {
  value: MicColor;
  onChange?: (color: MicColor) => void;
  taken?: (MicColor | (string & {}))[];
  label?: string;
  focused?: boolean;
  adjusting?: boolean;
  className?: string;
}) {
  const step = (delta: number) => {
    const next = stepMicColor(value, delta, taken);
    if (next !== value) onChange?.(next);
  };
  return (
    <div
      className={cx('enck-picker enck-color-picker', adjusting && 'is-adjusting', className)}
      role="group"
      aria-label={label}
      onClick={(e) => e.stopPropagation()}
    >
      <button type="button" className="enc-btn enck-step" aria-label="Previous color" onClick={() => step(-1)}>
        <Icon name="back" size={18} strokeWidth={2.8} />
      </button>
      <span className="enck-picker-value is-color" aria-live="polite">
        <i className="enck-swatch" style={{ background: micColor(value) }} aria-hidden="true" />
        <b>{micColorName(value)}</b>
      </span>
      <button type="button" className="enc-btn enck-step" aria-label="Next color" onClick={() => step(1)}>
        <Icon name="forward" size={18} strokeWidth={2.8} />
      </button>
    </div>
  );
}

/**
 * A mic's colour (replaces MicColorPicker on the mic page): a chip with the colour's dot and name, and while
 * `open` a small panel under it with every colour in a 12 × 3 grid (the base colours, then their light and dark
 * shades, so each column is one colour). Colours other mics use are darkened and can't be
 * picked. The screen owns the keys (moveColorGrid) and applies a colour as the cursor moves, so the cursor is the
 * mic's colour. Mouse: the chip opens and closes the panel, a dot picks and closes, a click outside closes.
 */
export function MicColorGrid({
  value,
  taken = [],
  open = false,
  onPick,
  onOpen,
  onClose,
  label = 'Mic color',
  className,
}: {
  value: MicColor;
  taken?: (MicColor | (string & {}))[];
  open?: boolean;
  onPick?: (color: MicColor) => void;
  onOpen?: () => void;
  /** The panel closes (Done, a pick or a click outside), keeping the colour shown. */
  onClose?: () => void;
  label?: string;
  className?: string;
}) {
  const rootRef = useRef<HTMLDivElement>(null);
  const takenSet = new Set(taken.map((t) => t.toLowerCase()));
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(e.target as Node)) onCloseRef.current?.();
    };
    window.addEventListener('pointerdown', outside, true);
    return () => window.removeEventListener('pointerdown', outside, true);
  }, [open]);
  return (
    <div
      ref={rootRef}
      className={cx('enck-colorgrid', open && 'is-open', className)}
      onClick={(e) => e.stopPropagation()}
    >
      <button
        type="button"
        className="enc-btn enck-colorchip"
        aria-label={`${label}: ${micColorName(value)}`}
        aria-expanded={open}
        onClick={() => (open ? onClose?.() : onOpen?.())}
      >
        <i className="enck-colordot is-chip" style={{ background: micColor(value) }} aria-hidden="true" />
        <b>{micColorName(value)}</b>
      </button>
      {open ? (
        <div className="enck-colorpop" role="dialog" aria-label={label}>
          <div className="enck-colorpop-grid" role="listbox" aria-label={label}>
            {MIC_COLORS.map((c) => {
              const isTaken = takenSet.has(c);
              const current = c === value;
              return (
                <button
                  key={c}
                  type="button"
                  role="option"
                  aria-selected={current}
                  aria-label={isTaken ? `${micColorName(c)}, used by another mic` : micColorName(c)}
                  className={cx('enc-btn enck-colordot', current && 'is-current', isTaken && 'is-taken')}
                  style={{ background: micColor(c) }}
                  disabled={isTaken}
                  onClick={() => {
                    onPick?.(c);
                    onClose?.();
                  }}
                />
              );
            })}
          </div>
          <b className="enck-colorpop-name" aria-live="polite">
            {micColorName(value)}
          </b>
        </div>
      ) : null}
    </div>
  );
}

/** An interface's inputs as numbered cells, 16 a row, each with a thin live level; inputs other mics use show their colour. */
/** Rows InputTiles shows whole; more scroll, with a peek of the next (kit.css .enck-tiles-scroll follows this). */
const INPUT_TILES_VISIBLE_ROWS = 2;

/**
 * The inputs of one interface as tiles that share the card's width: fewer inputs make wider tiles. Each tile
 * has its number and a horizontal level bar under it; wide tiles name the input ("Input 1").
 */
export function InputTiles({
  inputs,
  selected = 1,
  onSelect,
  used = {},
  usedBy = {},
  litChannel,
  levels = {},
  focused,
  className,
}: {
  inputs: number;
  selected?: number;
  onSelect?: (channel: number) => void;
  used?: Record<number, MicColor> | Map<number, MicColor>;
  /** The number of the mic on each used input, to name it on the tile. */
  usedBy?: Record<number, number>;
  litChannel?: number | null;
  levels?: Record<number, number>;
  focused?: boolean;
  className?: string;
}) {
  const usedMap: Record<number, MicColor> = used instanceof Map ? Object.fromEntries(used.entries()) : used;
  const { columns, rows } = inputTileLayout(inputs);
  const wide = columns <= 4;
  const scrolls = rows > INPUT_TILES_VISIBLE_ROWS;
  const scrollRef = useRef<HTMLDivElement>(null);
  // A taken tile's tooltip opens below it when there's no room above inside the scrolling frame
  const [tipBelow, setTipBelow] = useState<number | null>(null);
  // Encore's own scroll bar: system scroll bars on macOS stay hidden until you scroll, so nothing would say there is more
  const [thumb, setThumb] = useState({ top: 0, size: 1 });
  const measure = useCallback(() => {
    const el = scrollRef.current;
    if (!el || el.scrollHeight <= el.clientHeight) return setThumb({ top: 0, size: 1 });
    setThumb({ top: el.scrollTop / el.scrollHeight, size: el.clientHeight / el.scrollHeight });
  }, []);
  useEffect(measure, [measure, inputs, scrolls]);

  // Keep the selected input in view as the cursor moves through rows that scroll
  useEffect(() => {
    if (!scrolls) return;
    scrollRef.current?.querySelector('.enck-tile.is-selected')?.scrollIntoView({ block: 'nearest' });
  }, [scrolls, selected, inputs]);
  const tiles = [];
  for (let c = 1; c <= inputs; c++) {
    const mic = usedMap[c];
    const on = c === selected;
    tiles.push(
      <button
        key={c}
        type="button"
        className={cx(
          'enc-btn enck-tile',
          mic && 'is-used',
          on && 'is-selected',
          on && focused && 'is-focus',
          litChannel === c && 'is-lit'
        )}
        {...focusAttrs(on && focused)}
        // aria-disabled, not disabled: a disabled button gets no hover, and the hover shows who has the input
        aria-disabled={mic ? true : undefined}
        tabIndex={-1}
        aria-pressed={on}
        aria-label={`Input ${c}${mic ? `, used by ${usedBy[c] ? `Mic ${usedBy[c]}` : `the ${mic} mic`}` : ''}${litChannel === c ? ', sound coming in' : ''}`}
        onClick={() => !mic && onSelect?.(c)}
        onPointerEnter={(e) => {
          if (!mic || !scrolls || !scrollRef.current) return;
          const room = e.currentTarget.getBoundingClientRect().top - scrollRef.current.getBoundingClientRect().top;
          setTipBelow(room < 60 ? c : null);
        }}
      >
        <span className="enck-tile-label">{wide ? `Input ${c}` : c}</span>
        <span className="enck-tile-level" aria-hidden="true">
          <b style={{ width: `${Math.round(clamp(levels[c] ?? 0, 0, 1) * 100)}%` }} />
        </span>
        {mic ? (
          <span className={cx('enck-emoji-tip enck-tile-tip', tipBelow === c && 'is-below')} role="tooltip">
            {usedBy[c] ? `Used by Mic ${usedBy[c]}` : 'Used by another mic'}
          </span>
        ) : null}
      </button>
    );
  }
  return (
    <div className={cx('enck-tiles-frame', scrolls && 'is-scrolling', className)}>
      <div ref={scrollRef} className="enck-tiles-scroll" onScroll={measure}>
        <div
          className={cx('enck-tiles', wide && 'is-wide')}
          style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
          role="grid"
          aria-label="Audio inputs"
        >
          {tiles}
        </div>
      </div>
      {scrolls ? (
        <span className="enck-tiles-bar" aria-hidden="true">
          <i style={{ top: `${thumb.top * 100}%`, height: `${thumb.size * 100}%` }} />
        </span>
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------------------------- surfaces

/** Inline warning or note: says what will happen. */
export function Notice({
  tone = 'warn',
  children,
  className,
}: {
  tone?: 'warn' | 'info';
  children: ReactNode;
  className?: string;
}) {
  return (
    <span className={cx('enck-notice', `is-${tone}`, className)} role={tone === 'warn' ? 'alert' : 'status'}>
      <Icon name={tone === 'warn' ? 'warning' : 'info'} size={22} />
      <span>{children}</span>
    </span>
  );
}

export interface OverlayProps {
  title?: string;
  /** Input scope while open (default 'overlay'). */
  scope?: string;
  /** B, Esc, and a click on the dimmed stage. */
  onClose?: () => void;
  closeOnBackdrop?: boolean;
  /**
   * It follows another overlay that closed in the same moment (Get Ready's mic, then name): the veil is already
   * there, so it doesn't fade in again, and the panel's content comes in softly instead of the whole dialog.
   */
  continued?: boolean;
  children: ReactNode;
  className?: string;
}

/** A modal on a warm veil over the screen, with its own input scope; B and Esc close it. */
export function Overlay({
  title,
  scope = 'overlay',
  onClose,
  closeOnBackdrop = true,
  continued = false,
  children,
  className,
}: OverlayProps) {
  return (
    <ScopeProvider name={scope}>
      <OverlayInner
        title={title}
        scope={scope}
        onClose={onClose}
        closeOnBackdrop={closeOnBackdrop}
        className={cx(continued && 'is-continued', className)}
      >
        {children}
      </OverlayInner>
    </ScopeProvider>
  );
}

function OverlayInner({ title, scope, onClose, closeOnBackdrop, children, className }: OverlayProps) {
  useAction('back', () => onClose?.(), { scope });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose?.();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [onClose]);
  return (
    <div
      className={cx('enck-overlay', className)}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onClick={(e) => closeOnBackdrop && e.target === e.currentTarget && onClose?.()}
    >
      {children}
    </div>
  );
}

export interface DropdownMenuProps {
  /** What the list chooses ("Sort by"), for its heading and screen readers. */
  label: string;
  /** Draw the label as a heading (default true); a list of actions goes without one. */
  heading?: boolean;
  options: string[];
  /** The chosen option: ticked, and focused when the list opens. -1 for a list of actions, with no tick. */
  selected: number;
  onPick: (index: number) => void;
  /** B, Esc, the button that opened it again, or a click outside the list and its anchor. */
  onClose: () => void;
  /** The pad button that opened the list, which closes it again (default Menu). */
  toggle?: 'menu' | 'options';
  /** Input scope while open (default 'dropdown'). */
  scope?: string;
  className?: string;
}

/**
 * A short list that drops under the control that opened it (the Library's sort and song menu). Place it in a
 * positioned wrapper with that control: a click anywhere else in the wrapper doesn't count as outside. While open it
 * has the input: up and down move, A picks, B, Esc or the button that opened it close it. The pointer moves the
 * focus with it.
 */
export function DropdownMenu({ scope = 'dropdown', ...rest }: DropdownMenuProps) {
  return (
    <ScopeProvider name={scope}>
      <DropdownInner scope={scope} {...rest} />
    </ScopeProvider>
  );
}

function DropdownInner({
  label,
  options,
  selected,
  onPick,
  onClose,
  toggle = 'menu',
  heading = true,
  scope,
  className,
}: DropdownMenuProps) {
  // With the mouse only the row under the pointer lights up: none when the list opens, none once the pointer leaves
  // it. Up or down then start from the chosen row (or the end they point to).
  const { device } = useInputDevice();
  const mouse = device === 'mouse';
  const first = Math.max(0, Math.min(options.length - 1, selected));
  const [at, setAt] = useState(() => (mouse ? -1 : first));
  const box = useRef<HTMLDivElement | null>(null);
  const move = (d: number) =>
    setAt((i) => {
      if (i >= 0) return Math.max(0, Math.min(options.length - 1, i + d));
      if (selected >= 0) return first;
      return d > 0 ? 0 : options.length - 1;
    });
  useAction('move', (dir) => (dir === 'up' ? move(-1) : dir === 'down' ? move(1) : undefined), { scope });
  useAction('confirm', () => options[at] !== undefined && onPick(at), { scope });
  useAction('back', () => onClose(), { scope });
  useAction(toggle, () => onClose(), { scope });
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        closeRef.current();
      }
    };
    const onDown = (e: PointerEvent) => {
      const within = box.current?.parentElement ?? box.current;
      if (within && !within.contains(e.target as Node)) closeRef.current();
    };
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('pointerdown', onDown, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('pointerdown', onDown, true);
    };
  }, []);
  return (
    <div
      ref={box}
      className={cx('enck-dropdown', className)}
      role="listbox"
      aria-label={label}
      onPointerLeave={() => mouse && setAt(-1)}
    >
      {heading ? (
        <div className="enck-dropdown-label" aria-hidden="true">
          {label}
        </div>
      ) : null}
      {options.map((o, i) => (
        <button
          key={o}
          type="button"
          role="option"
          aria-selected={i === selected}
          className={cx('enc-btn enck-dropdown-item', i === at && 'is-focus', i === selected && 'is-on')}
          {...focusAttrs(i === at)}
          onPointerEnter={() => setAt(i)}
          onClick={() => onPick(i)}
        >
          <span>{o}</span>
          {i === selected ? <Icon name="check" size={18} strokeWidth={2.4} /> : null}
        </button>
      ))}
    </div>
  );
}

export interface ConfirmDialogProps {
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  onConfirm?: () => void;
  onCancel?: () => void;
  title?: string;
  initialFocus?: 'cancel' | 'confirm';
  className?: string;
}

/** One sentence, the danger action and Cancel; focus starts on Cancel. */
export function ConfirmDialog({ title = 'Confirm', onCancel, ...rest }: ConfirmDialogProps) {
  return (
    <Overlay title={title} scope="confirm-dialog" onClose={onCancel}>
      <ConfirmDialogInner onCancel={onCancel} {...rest} />
    </Overlay>
  );
}

function ConfirmDialogInner({
  message,
  confirmLabel = 'Confirm',
  cancelLabel = 'Cancel',
  onConfirm,
  onCancel,
  initialFocus = 'cancel',
  className,
}: Omit<ConfirmDialogProps, 'title'>) {
  const [on, setOn] = useState<'confirm' | 'cancel'>(initialFocus);
  useAction('move', (dir) => setOn(dir === 'left' || dir === 'up' ? 'confirm' : 'cancel'), { scope: 'confirm-dialog' });
  useAction('confirm', () => (on === 'confirm' ? onConfirm?.() : onCancel?.()), { scope: 'confirm-dialog' });
  return (
    <div className={cx('enck-dialog', className)} role="alertdialog" aria-modal="true">
      <p>{message}</p>
      <div className="enck-dialog-actions">
        <button
          type="button"
          className={cx('enc-btn enck-button is-danger is-l', on === 'confirm' && 'is-focus')}
          {...focusAttrs(on === 'confirm')}
          onClick={onConfirm}
          onMouseEnter={() => setOn('confirm')}
        >
          <span>{confirmLabel}</span>
        </button>
        <button
          type="button"
          className={cx('enc-btn enck-button is-secondary is-l', on === 'cancel' && 'is-focus')}
          {...focusAttrs(on === 'cancel')}
          onClick={onCancel}
          onMouseEnter={() => setOn('cancel')}
        >
          <span>{cancelLabel}</span>
        </button>
      </div>
    </div>
  );
}

/** A note that never takes focus, lower right inside the safe area, for 4 s. */
export function Toast({
  message,
  tone = 'default',
  icon,
  onClick,
  className,
}: {
  message: string;
  tone?: 'default' | 'info' | 'warn' | 'error' | 'success';
  icon?: IconProps['name'];
  onClick?: () => void;
  className?: string;
}) {
  const name: IconProps['name'] | undefined =
    icon ||
    (tone === 'warn' || tone === 'error'
      ? 'warning'
      : tone === 'success'
        ? 'star'
        : tone === 'info'
          ? 'info'
          : undefined);
  return (
    <div
      role={tone === 'error' || tone === 'warn' ? 'alert' : 'status'}
      tabIndex={-1}
      className={cx('enck-toast', `is-${tone}`, className)}
      onClick={onClick}
    >
      {name ? <Icon name={name} size={22} /> : null}
      <span>{message}</span>
    </div>
  );
}
