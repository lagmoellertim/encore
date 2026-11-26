import type { MicColor } from '../../ipc/bindings.ts';

/*
 * Encore's mic colours. A mic's colour belongs to the mic and travels with it (the G1 board). Red, blue, green and
 * yellow are the board's four; the others are picked to sit with them at the same brightness, so dark ink reads on
 * every one.
 */
export const MIC_COLORS: Record<MicColor, string> = {
  red: '#FF6B4A',
  blue: '#4C7DFF',
  green: '#2FBF8F',
  yellow: '#FFC23D',
  orange: '#FF9A3D',
  purple: '#9C7BFF',
  pink: '#FF6FB5',
  cyan: '#3CC8E0',
  white: '#F4EFE6',
  grey: '#A39B91',
  mint: '#7FE0B8',
  magenta: '#E05CE0',
};

export function micColor(color: MicColor | undefined): string {
  return (color && MIC_COLORS[color]) || MIC_COLORS.grey;
}
