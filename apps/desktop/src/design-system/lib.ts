// Shared helpers and types for the After Hours design system.
// Ported from the After Hours reference bundle (window.AfterHours); see the Design System doc (doc-6).

/** Which input the player last used. Drives every glyph in the UI. */
export type Device = 'pad' | 'key' | 'mouse';

import type { PadFamily, MicColor } from '../ipc/bindings';
import tokens from './tokens.json';

/** Controller family of the last-used pad, as the Rust gamepad service reports it. */
export type { PadFamily, MicColor };

/** Families with their own pad labels. Steam pads show Xbox labels in v1 (UI/UX Guidelines, doc-5, §4). */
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
  | 'scroll'
  | 'random';

export interface SongArtSpec { bg: string; fg: string; cx?: number; cy?: number; cs?: number; band?: number }

export interface Song {
  title: string;
  artist: string;
  year?: number;
  duration?: string;
  art?: SongArtSpec;
  favorite?: boolean;
  broken?: boolean;
}

export type Rating = 'perfect' | 'great' | 'good';

/** Pad glyph labels per controller family. InputGlyph draws the shape and symbol for each label. */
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
    options: 'View',
    menu: 'Menu',
    pause: 'Menu',
    random: 'Menu',
    move: 'D-pad',
    scroll: 'R-stick',
  },
  playstation: {
    confirm: 'Cross',
    back: 'Circle',
    secondary: 'Square',
    favorite: 'Square',
    search: 'Triangle',
    prev: 'L1',
    next: 'R1',
    jumpPrev: 'L2',
    jumpNext: 'R2',
    options: 'Create',
    menu: 'Options',
    pause: 'Options',
    random: 'Options',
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
    options: 'Minus',
    menu: 'Plus',
    pause: 'Plus',
    random: 'Plus',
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
    options: 'View',
    menu: 'Menu',
    pause: 'Menu',
    random: 'Menu',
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
    random: 'R',
    move: 'Arrows',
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
    random: 'Click',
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

/**
 * Live mic RMS (0–1, linear) to a meter fill (0–1) on a dB scale: -50 dB and below is empty,
 * -6 dB is full. Linear RMS of normal singing is only 0.02–0.2, which would barely move a bar.
 */
export function meterLevel(rms: number): number {
  if (!(rms > 0)) return 0;
  const db = 20 * Math.log10(rms);
  return clamp((db + 50) / 44, 0, 1);
}

const micTokens = tokens.color.tokens.filter((t) => t.name.startsWith('mic-'));

/** All 12 palette colors in order from tokens.json with key and hex. */
export const MIC_COLORS: MicColor[] = micTokens.map(
  (t) => t.name.replace(/^mic-/, '') as MicColor,
);

export const MIC_COLOR_ENTRIES: Array<{ key: MicColor; hex: string }> = micTokens.map((t) => ({
  key: t.name.replace(/^mic-/, '') as MicColor,
  hex: t.value,
}));

const MIC_HEX_MAP = new Map<string, string>(
  MIC_COLOR_ENTRIES.map((e) => [e.key, e.hex]),
);

/** Hex value for a mic color key, derived from tokens.json with no hard-coded hex. */
export function micHex(key: MicColor | string): string {
  return MIC_HEX_MAP.get(key.toLowerCase()) || '#5B8CFF';
}

/**
 * CSS custom property for a mic color key: `var(--mic-<key>)`.
 * Accepts ONLY palette keys.
 */
export function micColor(key: MicColor): string {
  return `var(--mic-${key})`;
}

export function initials(name?: string | null): string {
  return (name || '').trim().slice(0, 2).toUpperCase();
}
