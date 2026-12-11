import type { MicColor } from '../../ipc/bindings.ts';

/*
 * Encore's mic colours. A mic's colour belongs to the mic and travels with it (the G1 board). Red, blue, green and
 * yellow are the board's four; the others are picked to sit with them at the same brightness, so dark ink reads on
 * every one. Each base colour also has a light and a dark shade, so mics that share a body colour can still be told
 * apart. The dark shades stay bright enough to read on Encore's dark panels. The order matters: new mics take the base
 * colours first, and the color grid shows the base colours on top with their light and dark shades below.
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

  'light-red': '#FFA690',
  'light-blue': '#97B4FF',
  'light-green': '#88DEC1',
  'light-yellow': '#FFDD8F',
  'light-orange': '#FFC48E',
  'light-purple': '#C7B3FF',
  'light-pink': '#FFABD3',
  'light-cyan': '#8FE2F0',
  'light-white': '#FFFFFF',
  'light-grey': '#CBC5BD',
  'light-mint': '#B8F0D8',
  'light-magenta': '#EFA0EF',

  'dark-red': '#D9472A',
  'dark-blue': '#3561E0',
  'dark-green': '#1E9A71',
  'dark-yellow': '#D99B12',
  'dark-orange': '#DB7417',
  'dark-purple': '#7B55EB',
  'dark-pink': '#DB4993',
  'dark-cyan': '#1EA2BA',
  'dark-white': '#D8CFBF',
  'dark-grey': '#7D756C',
  'dark-mint': '#4EC496',
  'dark-magenta': '#B83CBB',
};

export function micColor(color: MicColor | undefined): string {
  return (color && MIC_COLORS[color]) || MIC_COLORS.grey;
}

/** "light-blue" → "light blue", for names and sentences. */
function spoken(color: MicColor): string {
  return color.replace('-', ' ');
}

/**
 * A mic is named by its colour where people see it (Get Ready, Sing, Results): "Blue", "Light blue", "the blue mic".
 * Colours are one per mic, so they tell mics apart; the mic's number is only its slot (Settings → Mics shows it).
 */
export function micColorName(color: MicColor | (string & {}) | undefined): string {
  if (!isMicColor(color)) return 'Mic';
  const name = spoken(color);
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** "the blue mic", "the light blue mic", for sentences ("Who sings on the blue mic?"). */
export function theMic(color: MicColor | (string & {}) | undefined): string {
  return isMicColor(color) ? `the ${spoken(color)} mic` : 'the mic';
}

/** One of Encore's mic colours (an older stored colour, such as a hex code, is not). */
export function isMicColor(color: MicColor | (string & {}) | undefined): color is MicColor {
  return !!color && Object.prototype.hasOwnProperty.call(MIC_COLORS, color);
}
