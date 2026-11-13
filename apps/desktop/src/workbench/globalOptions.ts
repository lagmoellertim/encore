import type { PadFamily } from '../input/types';
import type { MicStatus } from '../ipc/bindings';

/*
 * The environment (bd-p2.32.5): mics, library and the toggles, read from and written to the address as e.* parameters.
 */
export const MIC_MAX = 12;
/** The song counts the Library menu offers. 0 is the empty library. */
export const SONG_COUNTS = [0, 5, 40, 10000] as const;

export type MicCount = 'scenario' | number;
export type SongCount = 'scenario' | number;
/** A mic that is not connected, or needs identifying. Mics not listed are connected. */
export type MicOverrides = Partial<Record<number, Exclude<MicStatus, 'connected'>>>;

export interface Environment {
  mics: MicCount;
  /** The mics' statuses set here, or 'scenario' to keep each frame's own. */
  statuses: MicOverrides | 'scenario';
  songs: SongCount;
  /** Long song titles and artists, and the 24-character singer name. */
  long: boolean;
  /** Songs without cover art. */
  noCovers: boolean;
}

export const DEFAULT_ENVIRONMENT: Environment = {
  mics: 'scenario',
  statuses: 'scenario',
  songs: 'scenario',
  long: false,
  noCovers: false,
};

const int = (raw: string): number | null => {
  if (raw.trim() === '') return null;
  const n = Number(raw);
  return Number.isInteger(n) ? n : null;
};

/** Reads the environment from an address. Missing or unknown values come from `fallback`. */
export function readEnvironment(params: URLSearchParams, fallback: Environment): Environment {
  const rawMics = params.get('e.mics');
  const rawSongs = params.get('e.songs');
  const rawMissing = params.get('e.missing');
  const rawIdentify = params.get('e.identify');
  const flag = (name: string, current: boolean) => {
    const raw = params.get(name);
    return raw === '1' ? true : raw === '0' ? false : current;
  };

  let mics: MicCount = fallback.mics;
  if (rawMics === 'scenario') mics = 'scenario';
  else if (rawMics !== null && int(rawMics) !== null) mics = Math.min(MIC_MAX, Math.max(0, int(rawMics)!));

  let songs: SongCount = fallback.songs;
  if (rawSongs === 'scenario') songs = 'scenario';
  else if (rawSongs !== null && int(rawSongs) !== null && (SONG_COUNTS as readonly number[]).includes(int(rawSongs)!)) {
    songs = int(rawSongs)!;
  }

  let statuses: MicOverrides | 'scenario' = fallback.statuses;
  if (rawMissing !== null || rawIdentify !== null) {
    const scenarioMissing = rawMissing === 'scenario' || rawMissing === null;
    const scenarioIdentify = rawIdentify === 'scenario' || rawIdentify === null;
    if (scenarioMissing && scenarioIdentify) statuses = 'scenario';
    else {
      const out: MicOverrides = {};
      for (const n of numbersOf(rawMissing)) out[n] = 'missing';
      for (const n of numbersOf(rawIdentify)) out[n] = 'needs_identifying';
      statuses = out;
    }
  }

  return {
    mics,
    statuses,
    songs,
    long: flag('e.long', fallback.long),
    noCovers: flag('e.nocovers', fallback.noCovers),
  };
}

function numbersOf(raw: string | null): number[] {
  if (!raw || raw === 'scenario') return [];
  return raw
    .split(',')
    .map((s) => int(s))
    .filter((n): n is number => n !== null && n >= 1 && n <= MIC_MAX);
}

/** Writes the environment into address parameters. Every value is written, so a link keeps the same environment. */
export function writeEnvironment(params: URLSearchParams, env: Environment): void {
  params.set('e.mics', String(env.mics));
  params.set('e.songs', String(env.songs));
  params.set('e.long', env.long ? '1' : '0');
  params.set('e.nocovers', env.noCovers ? '1' : '0');
  if (env.statuses === 'scenario') {
    params.set('e.missing', 'scenario');
    params.set('e.identify', 'scenario');
  } else {
    const numbers = (status: MicStatus) =>
      Object.entries(env.statuses)
        .filter(([, s]) => s === status)
        .map(([n]) => n)
        .join(',');
    params.set('e.missing', numbers('missing'));
    params.set('e.identify', numbers('needs_identifying'));
  }
}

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
  /** The environment: mics, library and the long-names and no-covers toggles. Set in the top bar's menus. */
  environment: Environment;
}

export const DEFAULT_GLOBALS: GlobalOptions = { input: 'auto', motion: 'full', window: '16x9', environment: DEFAULT_ENVIRONMENT };

export const INPUT_OPTIONS: { id: InputOption; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'keyboard', label: 'Keyboard and mouse' },
  { id: 'playstation', label: 'PlayStation' },
  { id: 'xbox', label: 'Xbox' },
  { id: 'nintendo', label: 'Nintendo' },
];

/** The Input menu's first choice: as the app, keyboard and mouse, or a controller (then its family). */
export type InputKind = 'auto' | 'keyboard' | 'controller';
export const INPUT_KIND_OPTIONS: { id: InputKind; label: string }[] = [
  { id: 'auto', label: 'Auto' },
  { id: 'keyboard', label: 'Keyboard and mouse' },
  { id: 'controller', label: 'Controller' },
];
/** The controller families the app knows, as the glyph rows of the design system show them. */
export type PadFamilyOption = Exclude<InputOption, 'auto' | 'keyboard'>;
export const PAD_FAMILY_OPTIONS: { id: PadFamilyOption; label: string }[] = [
  { id: 'xbox', label: 'Xbox' },
  { id: 'playstation', label: 'PlayStation' },
  { id: 'nintendo', label: 'Nintendo' },
];
/** A controller is chosen when Input is set to one: picking Controller without a family shows Xbox. */
const DEFAULT_PAD_FAMILY: PadFamilyOption = 'xbox';

export function inputKindOf(input: InputOption): InputKind {
  if (input === 'auto') return 'auto';
  if (input === 'keyboard') return 'keyboard';
  return 'controller';
}

/** The Input value for a kind. Controller keeps the family already chosen, if there is one. */
export function inputForKind(kind: InputKind, current: InputOption): InputOption {
  if (kind === 'auto') return 'auto';
  if (kind === 'keyboard') return 'keyboard';
  return current === 'auto' || current === 'keyboard' ? DEFAULT_PAD_FAMILY : current;
}

/** The pad family of a chosen controller, or null when the keyboard or the app's own choice is in use. */
export function padFamilyOf(input: InputOption): PadFamilyOption | null {
  return input === 'auto' || input === 'keyboard' ? null : input;
}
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
    environment: readEnvironment(params, fallback.environment),
  };
}

/** The global options and the environment as address parameters, with a leading `&`. */
export function buildGlobalParams(globals: GlobalOptions): string {
  const params = new URLSearchParams();
  params.set('g.input', globals.input);
  params.set('g.motion', globals.motion);
  params.set('g.window', globals.window);
  writeEnvironment(params, globals.environment);
  return '&' + params.toString();
}

/**
 * The input the frames should show, as overrides for their InputRouter. Auto returns nothing, so the frames
 * follow the last device as in the app. Keyboard and mouse only changes the glyphs. A controller is simulated:
 * the frames report a pad for everything (layout and glyphs), and keys act as pad buttons. Real input still works.
 */
export function inputOverride(input: InputOption): {
  forceGlyphDevice?: 'key' | 'pad';
  forceDevice?: 'pad';
  forcePadFamily?: PadFamily;
} {
  switch (input) {
    case 'auto':
      return {};
    case 'keyboard':
      return { forceGlyphDevice: 'key' };
    case 'playstation':
    case 'xbox':
    case 'nintendo':
      return { forceDevice: 'pad', forceGlyphDevice: 'pad', forcePadFamily: input };
  }
}
