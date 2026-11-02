import type { AnchorHTMLAttributes, ButtonHTMLAttributes, ReactNode } from 'react';
import { useDevice, useInputDevice } from '../InputDevice';
import { cx, getGlyph, glyphs, type Device, type GlyphAction, type PadFamily } from '../lib';
import { Icon, type IconProps } from './foundations';
import { InputGlyph } from './input';

export interface ButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  /** `primary` is lime: one per screen. */
  variant?: 'primary' | 'secondary' | 'ghost';
  size?: 'm' | 'l' | 'xl';
  /** Show the glyph of this action on the last-used device (hidden for mouse). */
  action?: GlyphAction;
  /** Literal glyph text; prefer `action`. */
  glyph?: string;
  device?: Device;
  /** Controller family when device === 'pad'. */
  family?: PadFamily;
  icon?: IconProps['name'];
  focused?: boolean;
  block?: boolean;
  href?: string;
  children?: ReactNode;
}

export function Button({ variant = 'primary', size = 'l', action, glyph, device: explicit, family: explicitFamily, icon, focused, block, href, disabled, className, children, ...rest }: ButtonProps) {
  const { device: currentDevice, padFamily } = useInputDevice();
  const device = explicit ?? currentDevice;
  const family = explicitFamily ?? (padFamily === 'steam' ? 'xbox' : padFamily);
  const glyphLabel = glyph ?? (action && device !== 'mouse' ? getGlyph(action, device, family) : undefined);
  const cls = cx('ah-btn', 'ah-int', `ah-btn-${variant}`, `ah-btn-${size}`, block && 'ah-btn-block', focused && 'ah-focused', disabled && 'is-disabled', className);
  const kids = (
    <>
      {glyphLabel ? (
        <InputGlyph label={glyphLabel} device={device} family={family} size={size === 'm' ? 's' : size === 'xl' ? 'l' : 'm'} tone={variant === 'primary' && !disabled ? 'onAccent' : undefined} decorative />
      ) : null}
      {icon ? <Icon name={icon} size={size === 'm' ? 22 : 30} /> : null}
      <span>{children}</span>
    </>
  );
  if (href && !disabled) {
    return <a {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)} href={href} className={cls}>{kids}</a>;
  }
  return <button type="button" {...rest} className={cls} disabled={disabled}>{kids}</button>;
}

export interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: IconProps['name'];
  /** Required accessible name. */
  label: string;
  size?: 's' | 'm' | 'l';
  pressed?: boolean;
  filledWhenPressed?: boolean;
  focused?: boolean;
  href?: string;
}

export function IconButton({ icon, label, size = 'l', pressed, filledWhenPressed, focused, href, className, ...rest }: IconButtonProps) {
  const filled = !!pressed && filledWhenPressed !== false && (icon === 'heart' || icon === 'star');
  const props = {
    className: cx('ah-iconbtn', 'ah-int', `ah-iconbtn-${size}`, focused && 'ah-focused', className),
    'aria-label': label,
    'aria-pressed': pressed == null ? undefined : pressed,
  };
  const glyph = <Icon name={icon} size={size === 's' ? 18 : size === 'm' ? 28 : 34} filled={filled} strokeWidth={size === 's' ? 2.8 : 2.2} />;
  if (href) return <a {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)} {...props} href={href}>{glyph}</a>;
  return <button type="button" {...rest} {...props}>{glyph}</button>;
}
