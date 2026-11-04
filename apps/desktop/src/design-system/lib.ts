// Shared helpers and types for the After Hours design system.
// Ported from the After Hours reference bundle (window.AfterHours); see the Design System doc (Backlog doc-6).

/** Which input the player last used. Drives every glyph in the UI. */
export type Device = 'pad' | 'key' | 'mouse';

import type { PadFamily } from '../ipc/bindings';

/** Controller family of the last-used pad, as the Rust gamepad service reports it. */
export type { PadFamily };

/** Families with their own pad labels. Steam pads show Xbox labels in v1 (UI/UX Guidelines, Backlog doc-5, §4). */
type LabelFamily = Exclude<PadFamily, 'steam'>;

/** Device or pad family identifier for glyph lookup. */
export type GlyphDevice = Device | PadFamily;

/** Mic number, 1-based. Colors cycle after 8; the number stays the identity. */
export type MicNumber = number;

export type Part = 'A' | 'B' | 'C' | 'D' | string;

export type GlyphAction =
  | 'confirm'
  | 'back'
  | 'secondary'
  | 'favorite'
  | 'search'
  | 'prev'
  | 'next'
  | 'jumpPrev'
  | 'jumpNext'
  | 'options'
  | 'menu'
  | 'pause'
  | 'move'
  | 'scroll';

export interface SongArtSpec { bg: string; fg: string; cx?: number; cy?: number; cs?: number; band?: number }

export interface Song { title: string; artist: string; year?: number; duration?: string; art?: SongArtSpec }

export type Rating = 'perfect' | 'golden' | 'great' | 'good' | 'missed';

/** Pad glyph labels per controller family. */
export const padGlyphs: Record<LabelFamily, Record<GlyphAction, string>> = {
  xbox: {
    confirm: 'A',
    back: 'B',
    secondary: 'X',
    favorite: 'X',
    search: 'Y',
    prev: 'LB',
    next: 'RB',
    jumpPrev: 'LT',
    jumpNext: 'RT',
    options: '⧉',
    menu: '☰',
    pause: '☰',
    move: 'D-pad',
    scroll: 'R-stick',
  },
  playstation: {
    confirm: '✕',
    back: '○',
    secondary: '□',
    favorite: '□',
    search: '△',
    prev: 'L1',
    next: 'R1',
    jumpPrev: 'L2',
    jumpNext: 'R2',
    options: 'Create',
    menu: 'Options',
    pause: 'Options',
    move: 'D-pad',
    scroll: 'R-stick',
  },
  nintendo: {
    // Note 1: On Nintendo controllers, confirm defaults to the right face (labelled 'A'), and back to bottom face ('B').
    // With 'Confirm button: Bottom', confirm would be 'B' and back would be 'A'.
    confirm: 'A',
    back: 'B',
    secondary: 'Y',
    favorite: 'Y',
    search: 'X',
    prev: 'L',
    next: 'R',
    jumpPrev: 'ZL',
    jumpNext: 'ZR',
    options: '−',
    menu: '+',
    pause: '+',
    move: 'D-pad',
    scroll: 'R-stick',
  },
  generic: {
    confirm: 'A',
    back: 'B',
    secondary: 'X',
    favorite: 'X',
    search: 'Y',
    prev: 'LB',
    next: 'RB',
    jumpPrev: 'LT',
    jumpNext: 'RT',
    options: '⧉',
    menu: '☰',
    pause: '☰',
    move: 'D-pad',
    scroll: 'R-stick',
  },
};

/** Label of each semantic action on each device / pad family. Never hard-code button names in screens; use this. */
export const glyphs: Record<GlyphDevice, Record<GlyphAction, string>> = {
  pad: padGlyphs.generic,
  key: {
    confirm: 'Enter',
    back: 'Esc',
    secondary: 'F',
    favorite: 'F',
    search: '/',
    prev: 'Q',
    next: 'E',
    jumpPrev: 'PgUp',
    jumpNext: 'PgDn',
    options: 'S',
    menu: 'M',
    pause: 'Esc',
    move: '← ↑ → ↓',
    scroll: 'Home/End',
  },
  mouse: {
    confirm: 'Click',
    back: 'Right-click',
    secondary: 'Click',
    favorite: 'Click ♥',
    search: 'Click',
    prev: 'Click',
    next: 'Click',
    jumpPrev: 'Click',
    jumpNext: 'Click',
    options: 'Click',
    menu: 'Click',
    pause: 'Click',
    move: 'Hover',
    scroll: 'Wheel',
  },
  xbox: padGlyphs.xbox,
  playstation: padGlyphs.playstation,
  nintendo: padGlyphs.nintendo,
  generic: padGlyphs.generic,
  steam: padGlyphs.xbox,
};

/** Resolves a glyph label for an action, device, and optional pad family. */
export function getGlyph(action: GlyphAction, device: Device, padFamily?: PadFamily): string {
  if (device === 'pad') {
    const family: LabelFamily = padFamily === 'steam' ? 'xbox' : (padFamily ?? 'generic');
    return padGlyphs[family][action];
  }
  return glyphs[device][action];
}

export function cx(...parts: Array<string | false | null | undefined | 0>): string {
  return parts.filter(Boolean).join(' ');
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

export const PALETTE_HEX: Record<string, string> = {
  cyan: '#4CC9F0',
  pink: '#FF6FA5',
  amber: '#FFB547',
  violet: '#A78BFA',
  mint: '#5EE6A8',
  coral: '#FF7A59',
  blue: '#7AA2FF',
  magenta: '#E879F9',
  yellow: '#FACC15',
  orange: '#FB923C',
  white: '#FFFFFF',
  grey: '#9CA3AF',
};

/** CSS color for mic `n` or palette color string (cycles after 8 if numbered). Always show the mic number next to it. */
export function micColor(n: MicNumber | string): string {
  if (typeof n === 'string') {
    if (n.startsWith('#') || n.startsWith('rgb') || n.startsWith('var(')) return n;
    if (PALETTE_HEX[n.toLowerCase()]) return PALETTE_HEX[n.toLowerCase()];
    const parsed = parseInt(n, 10);
    if (!isNaN(parsed)) n = parsed;
    else return n;
  }
  const i = ((Math.max(1, n as number) - 1) % 8) + 1;
  return `var(--mic-${i})`;
}

export function initials(name?: string | null): string {
  return (name || '').trim().slice(0, 2).toUpperCase();
}
