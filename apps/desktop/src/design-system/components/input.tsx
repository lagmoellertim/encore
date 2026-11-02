import type { ReactNode } from 'react';
import { useDevice } from '../InputDevice';
import { cx, glyphs, type Device, type GlyphAction } from '../lib';

export interface InputGlyphProps {
  /** Literal text. Prefer `action` so the label follows the last-used device. */
  label?: string;
  action?: GlyphAction;
  /** Overrides the last-used device from InputDeviceProvider. */
  device?: Device;
  size?: 's' | 'm' | 'l';
  tone?: 'default' | 'onAccent' | 'raised';
  decorative?: boolean;
  className?: string;
}

/** A pad button, key cap or mouse hint. */
export function InputGlyph({ label, action, device: explicit, size = 'm', tone, decorative, className }: InputGlyphProps) {
  const device = useDevice(explicit);
  return (
    <span
      className={cx('ah-glyph', `ah-glyph-${device}`, `ah-glyph-${size}`, tone === 'onAccent' && 'is-on-accent', tone === 'raised' && 'is-raised', className)}
      aria-hidden={decorative ? 'true' : undefined}
    >
      {label != null ? label : action ? glyphs[device][action] : ''}
    </span>
  );
}

export interface Hint {
  label: string;
  /** Literal keys; only for actions not in `glyphs`. Otherwise use `action`. */
  keys?: string[];
  action?: GlyphAction;
}

export interface HintBarProps {
  hints: Hint[];
  device?: Device;
  /** Right-aligned extra content, e.g. a status line. */
  children?: ReactNode;
  className?: string;
}

/** The controls strip pinned to the bottom of every screen. */
export function HintBar({ hints, device: explicit, children, className }: HintBarProps) {
  const device = useDevice(explicit);
  return (
    <div className={cx('ah-hintbar', className)} role="note" aria-label="Controls">
      {hints.map((x, i) => {
        const keys = x.keys || (x.action ? [glyphs[device][x.action]] : []);
        return (
          <div key={i} className="ah-hint">
            {keys.map((k, j) => <InputGlyph key={j} label={k} device={device} />)}
            <span className="ah-hint-label">{x.label}</span>
          </div>
        );
      })}
      {children ? <div className="ah-hintbar-end">{children}</div> : null}
    </div>
  );
}
