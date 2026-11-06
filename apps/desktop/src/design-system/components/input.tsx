import type { ReactNode } from 'react';
import { useDevice, useInputDevice } from '../InputDevice';
import { cx, getGlyph, glyphs, type Device, type GlyphAction, type PadFamily } from '../lib';

export interface InputGlyphProps {
  /** Literal text. Prefer `action` so the label follows the last-used device. */
  label?: string;
  action?: GlyphAction;
  /** Overrides the last-used device from InputDeviceProvider. */
  device?: Device;
  /** Controller family when device === 'pad'. */
  family?: PadFamily;
  size?: 's' | 'm' | 'l';
  tone?: 'default' | 'onAccent' | 'raised';
  decorative?: boolean;
  className?: string;
}

/** A pad button, key cap or mouse hint. */
export function InputGlyph({ label, action, device: explicit, family: explicitFamily, size = 'm', tone, decorative, className }: InputGlyphProps) {
  const { glyphDevice, padFamily } = useInputDevice();
  const device = explicit ?? glyphDevice;
  const family = explicitFamily ?? (padFamily === 'steam' ? 'xbox' : padFamily);
  if (device === 'mouse') return null;
  return (
    <span
      className={cx('ah-glyph', `ah-glyph-${device}`, `ah-glyph-${size}`, tone === 'onAccent' && 'is-on-accent', tone === 'raised' && 'is-raised', className)}
      aria-hidden={decorative ? 'true' : undefined}
    >
      {label != null ? label : action ? getGlyph(action, device, family) : ''}
    </span>
  );
}

export interface Hint {
  label: string;
  /** Literal keys; only for actions not in `glyphs`. Otherwise use `action`. */
  keys?: string[];
  action?: GlyphAction;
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
export function HintBar({ hints, device: explicit, family: explicitFamily, children, className }: HintBarProps) {
  const { device: currentDevice, glyphDevice, padFamily } = useInputDevice();
  const device = explicit ?? glyphDevice;
  const family = explicitFamily ?? (padFamily === 'steam' ? 'xbox' : padFamily);
  return (
    <div className={cx('ah-hintbar', className)} role="note" aria-label="Controls">
      {hints.map((x, i) => {
        const keys = device === 'mouse' ? [] : (x.keys || (x.action ? [getGlyph(x.action, device, family)] : []));
        const isClickable = (explicit ?? currentDevice) === 'mouse' && !!x.onClick;
        return (
          <div
            key={i}
            className={cx('ah-hint', isClickable && 'cursor-pointer hover:text-white')}
            onClick={isClickable ? x.onClick : undefined}
            role={isClickable ? 'button' : undefined}
            tabIndex={-1}
          >
            {keys.map((k, j) => <InputGlyph key={j} label={k} device={device} family={family} />)}
            <span className="ah-hint-label">{x.label}</span>
          </div>
        );
      })}
      {children ? <div className="ah-hintbar-end">{children}</div> : null}
    </div>
  );
}
