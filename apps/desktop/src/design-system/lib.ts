// Shared helpers and types for the After Hours design system.
// Ported 1:1 from the After Hours reference bundle (window.AfterHours); see docs/DESIGN_SYSTEM.md.

/** Which input the player last used. Drives every glyph in the UI. */
export type Device = 'pad' | 'key' | 'mouse';

/** Mic number, 1-based. Colors cycle after 8; the number stays the identity. */
export type MicNumber = number;

export type Part = 'A' | 'B';

export type GlyphAction =
  | 'confirm' | 'back' | 'favorite' | 'search' | 'prev' | 'next'
  | 'jumpPrev' | 'jumpNext' | 'menu' | 'move';

export interface SongArtSpec { bg: string; fg: string; cx?: number; cy?: number; cs?: number; band?: number }

export interface Song { title: string; artist: string; year?: number; duration?: string; art?: SongArtSpec }

export type Rating = 'perfect' | 'golden' | 'great' | 'good' | 'missed';

/** Label of each semantic action on each device. Never hard-code button names in screens; use this. */
export const glyphs: Record<Device, Record<GlyphAction, string>> = {
  pad: { confirm: 'A', back: 'B', favorite: 'X', search: 'Y', prev: 'LB', next: 'RB', jumpPrev: 'LT', jumpNext: 'RT', menu: '☰', move: 'D-pad' },
  key: { confirm: 'Enter', back: 'Esc', favorite: 'F', search: '/', prev: 'Q', next: 'E', jumpPrev: 'PgUp', jumpNext: 'PgDn', menu: 'Esc', move: '← ↑ → ↓' },
  mouse: { confirm: 'Click', back: 'Right-click', favorite: 'Click ♥', search: 'Click', prev: 'Click', next: 'Click', jumpPrev: 'Click', jumpNext: 'Click', menu: 'Esc', move: 'Hover' },
};

export function cx(...parts: Array<string | false | null | undefined | 0>): string {
  return parts.filter(Boolean).join(' ');
}

export function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

/** CSS color for mic `n` (cycles after 8). Always show the mic number next to it. */
export function micColor(n: MicNumber): string {
  const i = ((Math.max(1, n) - 1) % 8) + 1;
  return `var(--mic-${i})`;
}

export function initials(name?: string | null): string {
  return (name || '').trim().slice(0, 2).toUpperCase();
}
