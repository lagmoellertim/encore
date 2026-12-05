/*
 * What the file picker (doc-39) works out from its props: paths for both separators, the place a path is in, the
 * crumb trail, which files can be picked, and the texts. Pure: no IPC, so the View can import it. The shapes are
 * the generated bindings' (doc-39 "Data from Rust").
 */

export type PickerPick = 'folder' | 'file';

/** The View's own shapes, structurally the same as the generated bindings' (the container passes those in). */
export type PickerEntry = {
  name: string;
  kind: 'folder' | 'file';
  /** Folders: the non-hidden entries directly inside; none when the folder can't be read. */
  items?: number | null;
  /** Files: the size in bytes. */
  size?: number | null;
};

export type PickerPlace = {
  id: string;
  label: string;
  path: string;
  kind: 'home' | 'music' | 'downloads' | 'system' | 'drive';
  space?: { total: number; free: number } | null;
};

export type PickerListing =
  { entries: PickerEntry[]; error?: never } | { error: 'not-found' | 'no-access' | 'other'; entries?: never };

export type PathSeparator = '/' | '\\';

export function joinPath(dir: string, name: string, sep: PathSeparator): string {
  return dir.endsWith(sep) ? dir + name : dir + sep + name;
}

/** The folder above, or null at a root ("/", "C:\"). */
export function parentOf(path: string, sep: PathSeparator): string | null {
  const trimmed = path.length > 1 && path.endsWith(sep) ? path.slice(0, -1) : path;
  const at = trimmed.lastIndexOf(sep);
  if (at < 0) return null;
  const parent = trimmed.slice(0, at);
  if (parent === '') return trimmed === sep ? null : sep;
  return /^[A-Za-z]:$/.test(parent) ? parent + sep : parent;
}

/** The last part of a path. */
export function baseName(path: string, sep: PathSeparator): string {
  const trimmed = path.length > 1 && path.endsWith(sep) ? path.slice(0, -1) : path;
  return trimmed.slice(trimmed.lastIndexOf(sep) + 1);
}

const within = (path: string, root: string, sep: PathSeparator) =>
  path === root || path.startsWith(root.endsWith(sep) ? root : root + sep);

/** The place a path is in: the longest place path it starts with. */
export function placeOf(path: string, places: PickerPlace[], sep: PathSeparator): PickerPlace | undefined {
  let best: PickerPlace | undefined;
  for (const p of places) {
    if (within(path, p.path, sep) && (!best || p.path.length > best.path.length)) best = p;
  }
  return best;
}

/** True when the open folder is a place's own folder (B closes the picker there). */
export function isPlaceRoot(path: string, places: PickerPlace[]): boolean {
  return places.some((p) => p.path === path);
}

/** The crumb line: the place's label, then the folders below it; without a place, the path's parts. */
export function crumbs(path: string, place: PickerPlace | undefined, sep: PathSeparator): string[] {
  if (!place) return path.split(sep).filter(Boolean);
  return [place.label, ...path.slice(place.path.length).split(sep).filter(Boolean)];
}

/**
 * Shrinks a crumb line to one line: when `fits` says the whole trail is too wide, keeps the first crumb and as many of
 * the last ones as fit, with one "…" for the dropped middle. The last crumb is never dropped (the View ellipsizes it).
 */
export function collapseCrumbs(trail: string[], fits: (items: string[]) => boolean): string[] {
  if (trail.length <= 2 || fits(trail)) return trail;
  const first = trail[0];
  for (let keep = trail.length - 2; keep >= 1; keep--) {
    const candidate = [first, '…', ...trail.slice(trail.length - keep)];
    if (fits(candidate)) return candidate;
  }
  return [first, '…', trail[trail.length - 1]];
}

/** Whether A can use an entry: any folder; a file only when picking a file of the given types (any when none). */
export function entryIsUsable(entry: PickerEntry, pick: PickerPick, extensions: string[] | undefined): boolean {
  if (entry.kind === 'folder') return true;
  if (pick === 'folder') return false;
  if (!extensions || extensions.length === 0) return true;
  const name = entry.name.toLowerCase();
  return extensions.some((x) => name.endsWith(`.${x.replace(/^\./, '').toLowerCase()}`));
}

const oneDecimal = (n: number) => n.toFixed(1).replace(/\.0$/, '');

/** "1.4 MB", "412 KB", "3.1 GB"; never less than "1 KB". */
export function formatSize(bytes: number): string {
  if (bytes >= 1e12) return `${oneDecimal(bytes / 1e12)} TB`;
  if (bytes >= 1e9) return `${oneDecimal(bytes / 1e9)} GB`;
  if (bytes >= 1e6) return `${oneDecimal(bytes / 1e6)} MB`;
  return `${Math.max(1, Math.round(bytes / 1e3))} KB`;
}

/** "96 GB free"; a terabyte and up in TB with one decimal. */
export function formatFree(free: number): string {
  const text = free >= 1e12 ? `${oneDecimal(free / 1e12)} TB` : `${Math.max(0, Math.round(free / 1e9))} GB`;
  return `${text} free`;
}

export function formatItems(n: number): string {
  return `${n} ${n === 1 ? 'item' : 'items'}`;
}

/** The share of a drive in use, 0 to 1. */
export function usedShare(space: { total: number; free: number }): number {
  if (space.total <= 0) return 0;
  return Math.min(1, Math.max(0, (space.total - space.free) / space.total));
}

export function defaultEmptyText(pick: PickerPick, extensions: string[] | undefined): string {
  if (pick === 'folder') return 'No folders in here.';
  const types = (extensions ?? []).map((x) => `.${x.replace(/^\./, '')}`);
  return types.length ? `No ${types.join(', ')} files in here.` : 'No files in here.';
}

export const ERROR_TEXT = "Encore can't open this folder. Choose another folder.";
