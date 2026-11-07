import type { ReactNode } from 'react';
import { useInputDevice } from '../InputDevice';
import { cx, getGlyph, type Device, type GlyphAction, type PadFamily } from '../lib';

/** The kind of control a glyph stands for. See "Input glyphs" in the Design System doc (doc-6). */
type GlyphShape = 'face' | 'bumper-l' | 'bumper-r' | 'trigger' | 'system' | 'dpad' | 'stick' | 'key';

const PAD_SHAPES: Record<string, GlyphShape> = {
  LB: 'bumper-l', L1: 'bumper-l', L: 'bumper-l',
  RB: 'bumper-r', R1: 'bumper-r', R: 'bumper-r',
  LT: 'trigger', L2: 'trigger', ZL: 'trigger',
  RT: 'trigger', R2: 'trigger', ZR: 'trigger',
  Menu: 'system', View: 'system', Options: 'system', Create: 'system', Plus: 'system', Minus: 'system',
  'D-pad': 'dpad',
  'R-stick': 'stick',
};

const THREE_LINES = <path d="M5.5 7.5H18.5M5.5 12H18.5M5.5 16.5H18.5" />;

/** Drawn legends on a 24 px grid, 2.6 px round stroke. Never use font characters for a button. */
const SYMBOLS: Record<string, ReactNode> = {
  Cross: <path d="M6.5 6.5 17.5 17.5M17.5 6.5 6.5 17.5" />,
  Circle: <circle cx="12" cy="12" r="6.6" />,
  Square: <rect x="6" y="6" width="12" height="12" rx="1" />,
  Triangle: <path d="M12 4.8 19 17H5Z" />,
  Menu: THREE_LINES,
  Options: THREE_LINES,
  View: <><rect x="4.5" y="9.5" width="10" height="10" rx="1.5" /><path d="M9.5 5.5H18a1.5 1.5 0 0 1 1.5 1.5v8.5" /></>,
  Create: <path d="M12 6.5V15M5.5 10 10 15M18.5 10 14 15" />,
  Plus: <path d="M12 6V18M6 12H18" />,
  Minus: <path d="M6 12H18" />,
  'D-pad': <path d="M9.5 4.5h5v5h5v5h-5v5h-5v-5h-5v-5h5Z" />,
  'R-stick': <><circle cx="12" cy="12" r="8.5" /><circle cx="12" cy="12" r="3" fill="currentColor" stroke="none" /></>,
  Arrows: <path d="M9 7 12 4 15 7M9 17 12 20 15 17M7 9 4 12 7 15M17 9 20 12 17 15" />,
};

export interface InputGlyphProps {
  /** A label from `glyphs`. Prefer `action` so the glyph follows the last-used device and pad family. */
  label?: string;
  action?: GlyphAction;
  /** Overrides the last-used device from InputDeviceProvider. */
  device?: Device;
  /** Controller family when device === 'pad'. */
  family?: PadFamily;
  size?: 's' | 'm' | 'l';
  /** `onAccent` on a lime fill; `accent` for a lime fill with on-focus text. */
  tone?: 'default' | 'onAccent' | 'accent';
  decorative?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

/** A pad button or key cap. Shape says which kind of control, the legend says which one. */
export function InputGlyph({ label, action, device: explicit, family: explicitFamily, size = 'm', tone, decorative, className, style }: InputGlyphProps) {
  const { glyphDevice, padFamily } = useInputDevice();
  const device = explicit ?? glyphDevice;
  if (device === 'mouse') return null;
  const name = label ?? (action ? getGlyph(action, device, explicitFamily ?? padFamily) : '');
  const symbol = SYMBOLS[name];
  const shape: GlyphShape = device === 'key' ? 'key' : (PAD_SHAPES[name] ?? 'face');
  return (
    <span
      className={cx('ah-glyph', `ah-glyph-${device}`, `ah-glyph-${size}`, symbol ? 'is-symbol' : name.length === 1 && 'is-letter', tone === 'onAccent' && 'is-on-accent', tone === 'accent' && 'is-accent', className)}
      style={style}
      data-shape={shape}
      data-glyph={name}
      role={symbol && !decorative ? 'img' : undefined}
      aria-label={symbol && !decorative ? name : undefined}
      aria-hidden={decorative ? 'true' : undefined}
    >
      {symbol ? <svg viewBox="0 0 24 24" aria-hidden="true">{symbol}</svg> : name}
    </span>
  );
}

export interface Hint {
  label: string;
  action?: GlyphAction;
  /** Several glyphs for one hint, e.g. jumpPrev and jumpNext. */
  actions?: GlyphAction[];
  onClick?: () => void;
}

export interface HintBarProps {
  hints: Hint[];
  device?: Device;
  /** Controller family when device === 'pad'. */
  family?: PadFamily;
  /** Right-aligned extra content, e.g. a status line. */
  children?: ReactNode;
  className?: string;
}

/** The controls strip pinned to the bottom of every screen. */
export function HintBar({ hints, device: explicit, family, children, className }: HintBarProps) {
  const { device: currentDevice, glyphDevice } = useInputDevice();
  const device = explicit ?? glyphDevice;
  return (
    <div className={cx('ah-hintbar', className)} role="note" aria-label="Controls">
      {hints.map((x, i) => {
        const actions = x.actions ?? (x.action ? [x.action] : []);
        const isClickable = (explicit ?? currentDevice) === 'mouse' && !!x.onClick;
        return (
          <div
            key={i}
            className={cx('ah-hint', isClickable && 'cursor-pointer hover:text-white')}
            onClick={isClickable ? x.onClick : undefined}
            role={isClickable ? 'button' : undefined}
            tabIndex={-1}
          >
            {actions.map((a) => <InputGlyph key={a} action={a} device={device} family={family} />)}
            <span className="ah-hint-label">{x.label}</span>
          </div>
        );
      })}
      {children ? <div className="ah-hintbar-end">{children}</div> : null}
    </div>
  );
}
