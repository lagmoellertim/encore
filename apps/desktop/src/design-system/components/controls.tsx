import type { ChangeEventHandler, ReactNode } from 'react';
import { useDevice } from '../InputDevice';
import { clamp, cx, type Device, type GlyphAction } from '../lib';
import { IconButton } from './actions';
import { Icon, type IconProps } from './foundations';
import { InputGlyph } from './input';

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
  const set = (n: number) => onChange?.(clamp(n, min, max));
  return (
    <div className={cx('ah-slider', focused && 'is-focused', className)}>
      <button type="button" className="ah-step ah-int" aria-label={`Decrease ${label || ''}`} onClick={() => set(v - step)}>−</button>
      <div className="ah-slider-track" role="slider" aria-label={label} aria-valuemin={min} aria-valuemax={max} aria-valuenow={v}>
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

export interface SettingRowProps { label: string; focused?: boolean; onFocus?: () => void; children?: ReactNode; className?: string }

/** A settings row: label on the left, one Slider / Picker / Toggle / Button on the right. */
export function SettingRow({ label, focused, onFocus, children, className }: SettingRowProps) {
  return (
    <div className={cx('ah-setting', focused && 'is-focused', className)}>
      <button type="button" className="ah-setting-label" onClick={onFocus}>{label}</button>
      {children}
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
}

/** The big search field; the keyboard types into it directly. */
export function SearchField({ value, defaultValue, onChange, placeholder, count, focused, label, id = 'ah-search', className }: SearchFieldProps) {
  return (
    <label htmlFor={id} className={cx('ah-search', focused && 'is-focused', className)}>
      <Icon name="search" size={36} strokeWidth={2.4} />
      <span className="ah-sr">{label || 'Search songs and artists'}</span>
      <input
        id={id}
        value={value}
        defaultValue={value == null ? defaultValue : undefined}
        onChange={onChange}
        placeholder={placeholder || 'Start typing…'}
        autoComplete="off"
      />
      {count != null ? <span className="ah-search-count">{count + (count === 1 ? ' match' : ' matches')}</span> : null}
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
  onPress?: () => void;
  ariaLabel?: string;
  className?: string;
}

/** On-screen keyboard key for pad text entry. */
export function KeyButton({ label, action, device: explicit, icon, focused, span, onPress, ariaLabel, className }: KeyButtonProps) {
  const device = useDevice(explicit);
  const wide = !!(action || icon || (label && String(label).length > 2));
  return (
    <button
      type="button"
      className={cx('ah-key', 'ah-int', wide && 'is-wide', focused && 'ah-focused', className)}
      style={span ? { gridColumn: `span ${span}` } : undefined}
      onClick={onPress}
      aria-label={ariaLabel}
    >
      {action ? <InputGlyph action={action} device={device} tone={focused ? 'onAccent' : undefined} decorative /> : null}
      {icon ? <Icon name={icon} size={30} /> : null}
      {label}
    </button>
  );
}
