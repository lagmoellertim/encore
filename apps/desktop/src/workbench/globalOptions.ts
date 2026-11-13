import type { PadFamily } from '../input/types';

/*
 * Global options apply to every frame at once: which input glyphs show, whether motion is reduced, and the
 * shape of the window the frames are drawn in. They live in the address (g.input, g.motion, g.window) and are
 * remembered per browser as the default for addresses that don't carry them.
 */

export type InputOption = 'auto' | 'keyboard' | 'playstation' | 'xbox' | 'nintendo';
export type MotionOption = 'full' | 'reduced';
export type WindowOption = '16x9' | '16x10' | '21x9' | '4x3' | '1280x720';

export interface GlobalOptions {
  input: InputOption;
  motion: MotionOption;
  window: WindowOption;
}

export const DEFAULT_GLOBALS: GlobalOptions = { input: 'auto', motion: 'full', window: '16x9' };

export const INPUT_OPTIONS: { id: InputOption; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'keyboard', label: 'Keyboard' },
  { id: 'playstation', label: 'PlayStation' },
  { id: 'xbox', label: 'Xbox' },
  { id: 'nintendo', label: 'Nintendo' },
];
export const MOTION_OPTIONS: { id: MotionOption; label: string }[] = [
  { id: 'full', label: 'Full' },
  { id: 'reduced', label: 'Reduced' },
];
export const WINDOW_OPTIONS: { id: WindowOption; label: string }[] = [
  { id: '16x9', label: '16:9' },
  { id: '16x10', label: '16:10' },
  { id: '21x9', label: '21:9' },
  { id: '4x3', label: '4:3' },
  { id: '1280x720', label: '1280×720' },
];

/** The size of one frame in stage pixels, per window shape. */
export const WINDOW_SIZES: Record<WindowOption, { width: number; height: number }> = {
  '16x9': { width: 1920, height: 1080 },
  '21x9': { width: 2560, height: 1080 },
  '4x3': { width: 1440, height: 1080 },
  '16x10': { width: 1920, height: 1200 },
  '1280x720': { width: 1280, height: 720 },
};

export function frameSize(window: WindowOption): { width: number; height: number } {
  return WINDOW_SIZES[window];
}

const STORAGE_KEY = 'workbench.globals';

/** The last choice in this browser, or the defaults. Storage may be unavailable. */
export function rememberedGlobals(): GlobalOptions {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (raw) return readGlobals(new URLSearchParams(raw), DEFAULT_GLOBALS);
  } catch {
    // Not remembered; the defaults apply.
  }
  return DEFAULT_GLOBALS;
}

export function rememberGlobals(globals: GlobalOptions): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, buildGlobalParams(globals).slice(1));
  } catch {
    // Not remembered; the options still work for this page.
  }
}

/** Reads the global options from an address. Missing or unknown values come from `fallback`. */
export function readGlobals(params: URLSearchParams, fallback: GlobalOptions): GlobalOptions {
  const pick = <T extends string>(value: string | null, allowed: { id: T }[], current: T): T =>
    allowed.some((o) => o.id === value) ? (value as T) : current;
  return {
    input: pick(params.get('g.input'), INPUT_OPTIONS, fallback.input),
    motion: pick(params.get('g.motion'), MOTION_OPTIONS, fallback.motion),
    window: pick(params.get('g.window'), WINDOW_OPTIONS, fallback.window),
  };
}

/** The global options as address parameters, with a leading `&`. */
export function buildGlobalParams(globals: GlobalOptions): string {
  const params = new URLSearchParams();
  params.set('g.input', globals.input);
  params.set('g.motion', globals.motion);
  params.set('g.window', globals.window);
  return '&' + params.toString();
}

/**
 * The input the frames should show, as overrides for their InputRouter. Auto returns nothing, so the frames
 * follow the last device as in the app. The override changes only the glyphs: input still works.
 */
export function inputOverride(input: InputOption): { forceGlyphDevice?: 'key' | 'pad'; forcePadFamily?: PadFamily } {
  switch (input) {
    case 'auto':
      return {};
    case 'keyboard':
      return { forceGlyphDevice: 'key' };
    case 'playstation':
      return { forceGlyphDevice: 'pad', forcePadFamily: 'playstation' };
    case 'xbox':
      return { forceGlyphDevice: 'pad', forcePadFamily: 'xbox' };
    case 'nintendo':
      return { forceGlyphDevice: 'pad', forcePadFamily: 'nintendo' };
  }
}
