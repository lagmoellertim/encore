/* Encore's icon set: 24 px stroke icons in currentColor (taken over from the earlier design system unchanged). */
import type { CSSProperties } from 'react';
import { cx } from './components';

const ICONS = {
  mic: 'M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v4',
  search: 'M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14z M20 20l-3.5-3.5',
  heart:
    'M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1-1.1a5.5 5.5 0 0 0-7.8 7.8l1 1.1L12 21l7.8-7.5 1-1.1a5.5 5.5 0 0 0 0-7.8z',
  star: 'm12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z',
  back: 'M15 5l-7 7 7 7',
  forward: 'M9 5l7 7-7 7',
  down: 'M6 9l6 6 6-6',
  plus: 'M12 5v14 M5 12h14',
  minus: 'M5 12h14',
  check: 'M5 12l5 5 9-10',
  close: 'M6 6l12 12 M18 6L6 18',
  play: 'M7 4l13 8-13 8z',
  pause: 'M6 4h4v16H6z M14 4h4v16h-4z',
  keyb: 'M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10',
  rotate: 'M21 12a9 9 0 1 1-3-6.7L21 8 M21 3v5h-5',
  swap: 'M7 4 3 8l4 4 M3 8h14 M17 20l4-4-4-4 M21 16H7',
  sort: 'M7 4v16 M3 16l4 4 4-4 M17 20V4 M13 8l4-4 4 4',
  gear: 'M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-2.9 1.2V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-2.9-1.2l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0-1.2-2.9H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.2-2.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3h.1a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.9-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8v.1a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z',
  sliders: 'M10 8h4 M12 21v-9 M12 8V3 M17 16h4 M19 12V3 M19 21v-5 M3 14h4 M5 10V3 M5 21v-7',
  download: 'M12 4v11 M7 10l5 5 5-5 M5 20h14',
  clock: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 7v5l3 2',
  party: 'M9 11a4 4 0 1 0 0-8a4 4 0 0 0 0 8z M2 21v-1a6 6 0 0 1 12 0v1 M16 3.5a4 4 0 0 1 0 7 M18 14a6 6 0 0 1 4 6v1',
  speaker: 'M4 9h4l5-4v14l-5-4H4z M16 9a4 4 0 0 1 0 6 M19 6a8 8 0 0 1 0 12',
  display: 'M3 5h18v12H3z M8 21h8 M12 17v4',
  gamepad:
    'M6 8h12a4 4 0 0 1 4 4v1a4 4 0 0 1-7 2.6L14 14h-4l-1 1.6A4 4 0 0 1 2 13v-1a4 4 0 0 1 4-4z M7 11v3 M5.5 12.5h3 M16 12h.01 M18 13.5h.01',
  access: 'M13.5 4.5a1.5 1.5 0 1 1-3 0a1.5 1.5 0 1 1 3 0 M5 8l7 1.5L19 8 M12 9.5V14 M9 20l3-6 3 6',
  warning: 'M12 3l10 18H2z M12 10v5 M12 18h.01',
  info: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 11v6 M12 7.5h.01',
  backspace: 'M21 5H9l-6 7 6 7h12z M12 9l6 6 M18 9l-6 6',
  folder: 'M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z',
  drive: 'M3 14h18v6H3z M3 14l3-9h12l3 9 M7 17h.01 M11 17h6',
  file: 'M6 3h8l5 5v13H6z M14 3v5h5 M9 13h7 M9 17h7',
  trash: 'M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13',
  plug: 'M9 2v5 M15 2v5 M6 7h12v4a6 6 0 0 1-12 0z M12 17v5',
  split:
    'M3 7.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0 M3 16.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0',
  gauge: 'M3.5 17.5a8.5 8.5 0 1 1 17 0 M12 17.5 16.5 10',
  hourglass: 'M6 3h12 M6 21h12 M7 3c0 4.5 5 6 5 9s-5 4.5-5 9 M17 3c0 4.5-5 6-5 9s5 4.5 5 9',
} as const;

export type IconName = keyof typeof ICONS;
export const iconNames = Object.keys(ICONS) as IconName[];

const FILLED: Partial<Record<IconName, true>> = { pause: true, play: true };
/** Extra filled details inside stroke icons: hub (with inherited stroke) or flat fill (no stroke). */
const FILLED_STROKED: Partial<Record<IconName, string>> = {
  gauge: 'M13.6 17.5a1.6 1.6 0 1 1-3.2 0a1.6 1.6 0 1 1 3.2 0z',
};
const FILLED_FLAT: Partial<Record<IconName, string>> = {
  hourglass: 'M9.2 7h5.6L12 10z M12 17.2l3.6 2.3H8.4z',
};

export interface IconProps {
  /** A name from the set, or a raw 24×24 path for one-offs (prefer adding it to the set). */
  name: IconName | (string & {});
  size?: number;
  filled?: boolean;
  strokeWidth?: number;
  /** Accessible name. Without it the icon is decorative (aria-hidden). */
  label?: string;
  className?: string;
  style?: CSSProperties;
}

/** 24px stroke icon, 2.2px round stroke, drawn in currentColor. */
export function Icon({ name, size = 24, filled, strokeWidth, label, className, style }: IconProps) {
  const isFilled = filled ?? !!FILLED[name as IconName];
  const strokedAccent = !isFilled ? FILLED_STROKED[name as IconName] : undefined;
  const flatAccent = !isFilled ? FILLED_FLAT[name as IconName] : undefined;
  return (
    <svg
      className={cx('enc-icon', className)}
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={isFilled ? 'currentColor' : 'none'}
      stroke={isFilled ? 'none' : 'currentColor'}
      strokeWidth={strokeWidth || 2.2}
      strokeLinecap="round"
      strokeLinejoin="round"
      style={style}
      aria-hidden={label ? undefined : 'true'}
      role={label ? 'img' : undefined}
      aria-label={label}
    >
      <path d={(ICONS as Record<string, string>)[name] || name} />
      {strokedAccent ? <path d={strokedAccent} fill="currentColor" /> : null}
      {flatAccent ? <path d={flatAccent} fill="currentColor" stroke="none" /> : null}
    </svg>
  );
}
