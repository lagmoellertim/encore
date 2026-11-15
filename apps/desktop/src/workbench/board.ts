/*
 * The board: the pages of the overview and the frames on them. Each frame has its own place, name and configuration
 * (scenario, idea, knobs). The pages live in src/workbench/board.json, read and written through the dev server, so they
 * are committed and an agent can edit them like a canvas file; an edit from outside reaches an open workbench live.
 * Which page is open is remembered per browser. Pages a browser kept before the file existed move into it once.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import type { CanvasItem } from './pins';

export interface BoardPage {
  id: string;
  name: string;
  items: CanvasItem[];
}

export interface Board {
  pages: BoardPage[];
  active: string;
}

const BOARD_URL = '/__workbench/board';
const BOARD_EVENT = 'workbench:board';
/** The board as each browser kept it before board.json; read once, to move its pages into the file. */
const LEGACY_KEY = 'workbench.board.v1';
const MIGRATED_KEY = 'workbench.board.migrated';
const ACTIVE_KEY = 'workbench.board.active';
const UNDO_LIMIT = 60;
const SAVE_DELAY = 250;

let counter = 0;
export function newId(prefix: string): string {
  counter += 1;
  return `${prefix}-${Date.now().toString(36)}${counter.toString(36)}${Math.random().toString(36).slice(2, 5)}`;
}

function isItem(v: any): v is CanvasItem {
  return (
    v &&
    typeof v.key === 'string' &&
    typeof v.screen === 'string' &&
    typeof v.name === 'string' &&
    Number.isFinite(v.x) &&
    Number.isFinite(v.y) &&
    v.spec &&
    typeof v.spec.scenario === 'string' &&
    typeof v.spec.idea === 'string' &&
    typeof v.spec.knobs === 'object'
  );
}

function cleanPages(raw: unknown): BoardPage[] {
  if (!Array.isArray(raw)) return [];
  return raw
    .filter((p: any) => p && typeof p.id === 'string' && typeof p.name === 'string' && Array.isArray(p.items))
    .map((p: any) => ({ id: p.id, name: p.name, items: p.items.filter(isItem) }));
}

/** The pages in board.json, or null when there is no file yet. Throws when the dev server can't be reached. */
export async function fetchBoardPages(): Promise<BoardPage[] | null> {
  const res = await fetch(BOARD_URL, { cache: 'no-store' });
  if (res.status === 404) return null;
  const type = res.headers.get('content-type') ?? '';
  if (!res.ok || !type.includes('json')) throw new Error(`Loading the board failed: ${res.status}`);
  return cleanPages((await res.json())?.pages);
}

let saveTimer: ReturnType<typeof setTimeout> | null = null;
let pendingPages: BoardPage[] | null = null;
function flushSave() {
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = null;
  const pages = pendingPages;
  pendingPages = null;
  if (!pages) return;
  fetch(BOARD_URL, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ pages }), keepalive: true }).catch(() => {
    // Not saved; the next change tries again.
  });
}
function savePages(pages: BoardPage[]): void {
  pendingPages = pages;
  if (saveTimer) clearTimeout(saveTimer);
  saveTimer = setTimeout(flushSave, SAVE_DELAY);
}
if (typeof window !== 'undefined') window.addEventListener('pagehide', flushSave);

function storageGet(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}
function storageSet(key: string, value: string): void {
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // Not remembered in this browser.
  }
}

/** The page this browser had open last, if the board still has it. */
export function rememberedActive(pages: BoardPage[]): string {
  const id = storageGet(ACTIVE_KEY);
  return pages.some((p) => p.id === id) ? id! : pages[0]?.id ?? 'overview';
}

/**
 * Adds the pages this browser kept before board.json, once per browser. A page whose name matches one in the file gets the
 * frames it lacks (by key); other pages are added. Returns the file's pages unchanged when there is nothing to move. With
 * `migrate` false (board.json could not be loaded) the pages are shown but the browser is not marked as moved.
 */
export function withLegacyPages(filePages: BoardPage[], migrate = true): BoardPage[] {
  if (storageGet(MIGRATED_KEY)) return filePages;
  if (migrate) storageSet(MIGRATED_KEY, '1');
  let local: BoardPage[] = [];
  try {
    local = cleanPages(JSON.parse(storageGet(LEGACY_KEY) ?? 'null')?.pages);
  } catch {
    local = [];
  }
  if (local.length === 0) return filePages;
  const out = filePages.map((p) => ({ ...p, items: [...p.items] }));
  for (const page of local) {
    const same = out.find((p) => p.id === page.id || p.name.trim().toLowerCase() === page.name.trim().toLowerCase());
    if (!same) {
      out.push(page);
      continue;
    }
    const keys = new Set(same.items.map((i) => i.key));
    same.items.push(...page.items.filter((i) => !keys.has(i.key)));
  }
  return out;
}

export interface BoardApi {
  board: Board;
  page: BoardPage;
  canUndo: boolean;
  undo: () => void;
  /** Replaces the whole board (the loaded file, or the first page's seed) and saves it. Not undoable. */
  reset: (board: Board) => void;
  selectPage: (id: string) => void;
  addPage: () => void;
  renamePage: (id: string, name: string) => void;
  removePage: (id: string) => void;
  addItem: (item: CanvasItem) => void;
  moveItem: (key: string, x: number, y: number) => void;
  renameItem: (key: string, name: string) => void;
  removeItem: (key: string) => void;
}

/** The board as state, with undo for everything that changes it (not for switching pages). Saves to board.json. */
export function useBoard(initial: () => Board): BoardApi {
  const [board, setBoard] = useState<Board>(initial);
  // The board as of the last change, so a change is worked out outside React's updaters (which may run twice).
  const current = useRef(board);
  const past = useRef<Board[]>([]);
  const [undoable, setUndoable] = useState(false);

  const commit = useCallback((next: Board, save = true) => {
    const pagesChanged = next.pages !== current.current.pages;
    current.current = next;
    setBoard(next);
    storageSet(ACTIVE_KEY, next.active);
    if (save && pagesChanged) savePages(next.pages);
  }, []);

  // board.json edited outside this workbench (by hand, an agent or another browser): take its pages, keep the open page.
  useEffect(() => {
    const hot = import.meta.hot;
    if (!hot) return;
    const onBoard = (data: { pages?: unknown }) => {
      const pages = cleanPages(data?.pages);
      if (pages.length === 0) return;
      const active = pages.some((p) => p.id === current.current.active) ? current.current.active : pages[0].id;
      commit({ pages, active }, false);
    };
    hot.on(BOARD_EVENT, onBoard);
    return () => hot.off?.(BOARD_EVENT, onBoard);
  }, [commit]);

  /** Applies a change to the board, remembers the board before it for undo, and saves. */
  const change = useCallback(
    (fn: (b: Board) => Board, remember = true) => {
      const before = current.current;
      const next = fn(before);
      if (next === before) return;
      if (remember) {
        past.current = [...past.current.slice(-(UNDO_LIMIT - 1)), before];
        setUndoable(true);
      }
      commit(next);
    },
    [commit]
  );

  const onPage = useCallback(
    (fn: (page: BoardPage) => BoardPage) =>
      change((b) => ({ ...b, pages: b.pages.map((p) => (p.id === b.active ? fn(p) : p)) })),
    [change]
  );

  const undo = useCallback(() => {
    const prev = past.current.pop();
    if (!prev) return;
    setUndoable(past.current.length > 0);
    // Stay on the page the player is on, if it still exists in the board being restored.
    commit(prev.pages.some((p) => p.id === current.current.active) ? { ...prev, active: current.current.active } : prev);
  }, [commit]);

  const reset = useCallback((next: Board) => {
    current.current = { ...current.current, pages: [] };
    commit(next);
  }, [commit]);

  const selectPage = useCallback(
    (id: string) => change((b) => (b.pages.some((p) => p.id === id) && b.active !== id ? { ...b, active: id } : b), false),
    [change]
  );

  const addPage = useCallback(
    () =>
      change((b) => {
        const page: BoardPage = { id: newId('page'), name: `Page ${b.pages.length + 1}`, items: [] };
        return { pages: [...b.pages, page], active: page.id };
      }),
    [change]
  );

  const renamePage = useCallback(
    (id: string, name: string) => {
      const trimmed = name.trim();
      if (!trimmed) return;
      change((b) => ({ ...b, pages: b.pages.map((p) => (p.id === id && p.name !== trimmed ? { ...p, name: trimmed } : p)) }));
    },
    [change]
  );

  const removePage = useCallback(
    (id: string) =>
      change((b) => {
        if (b.pages.length <= 1) return b;
        const index = b.pages.findIndex((p) => p.id === id);
        if (index < 0) return b;
        const pages = b.pages.filter((p) => p.id !== id);
        return { pages, active: b.active === id ? pages[Math.min(index, pages.length - 1)].id : b.active };
      }),
    [change]
  );

  const addItem = useCallback((item: CanvasItem) => onPage((p) => ({ ...p, items: [...p.items, item] })), [onPage]);

  const moveItem = useCallback(
    (key: string, x: number, y: number) =>
      onPage((p) => ({ ...p, items: p.items.map((i) => (i.key === key && (i.x !== x || i.y !== y) ? { ...i, x, y } : i)) })),
    [onPage]
  );

  const renameItem = useCallback(
    (key: string, name: string) => {
      const trimmed = name.trim();
      if (!trimmed) return;
      onPage((p) => ({ ...p, items: p.items.map((i) => (i.key === key && i.name !== trimmed ? { ...i, name: trimmed } : i)) }));
    },
    [onPage]
  );

  const removeItem = useCallback((key: string) => onPage((p) => ({ ...p, items: p.items.filter((i) => i.key !== key) })), [onPage]);

  const page = board.pages.find((p) => p.id === board.active) ?? board.pages[0];
  return { board, page, canUndo: undoable, undo, reset, selectPage, addPage, renamePage, removePage, addItem, moveItem, renameItem, removeItem };
}
