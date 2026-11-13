import type { LibrarySection, SongSummary } from '../../lib/libraryTypes';

/* Pure grid math for the Library: the layout of the tiles and sections, and which of them are on screen. */

/** The sort stops, in the order View cycles them. "Last played" is an extra stop on Recently played only. */
export const SORT_STOPS = [
  'Relevance',
  'Title A–Z',
  'Artist A–Z',
  'Newest first',
  'Oldest first',
  'Recently added',
];

/** Room around the grid for the focus ring, which sits 8 px outside the cover. */
export const RING_BLEED = 12;
/** Fades over the grid, measured from its top and bottom edges. */
export const TOP_FADE_END = 48;
export const BOTTOM_FADE = 34;
export const RING_OUTSET = 8;
export const VIEWPORT_HEIGHT = 800;
const OVERSCAN_PX = 600;

export interface VirtualRow {
  rowIndex: number;
  y: number;
  sectionIndex: number;
  startIndex: number;
  count: number;
}

export interface GridSection {
  label: string;
  y: number;
  firstIndex: number;
  count: number;
  firstRowIndex: number;
  rowCount: number;
}

export interface GridLayout {
  isSectioned: boolean;
  totalSongs: number;
  rows: VirtualRow[];
  sections: GridSection[];
  totalHeight: number;
  numCols: number;
  tw: number;
  th: number;
  gx: number;
  gy: number;
  rh: number;
  gutWidth: number;
}

export interface SongPosition {
  row: number;
  col: number;
  x: number;
  y: number;
}

/** Stage reference width 1920, content width 1728. Grid viewport width = 1224 px. */
export function buildLayout(
  totalSongs: number,
  sections: LibrarySection[],
  isSectioned: boolean
): GridLayout {
  const numCols = isSectioned ? 5 : 6;
  const tw = isSectioned ? 192 : 180;
  const th = tw + 74;
  const gx = 28;
  const gy = 40;
  const rh = th + gy;
  const gutWidth = isSectioned ? 150 : 0;
  const dividerHeight = 78;

  const rows: VirtualRow[] = [];
  const secs: GridSection[] = [];

  let currentY = 10;

  if (!isSectioned) {
    const totalRows = Math.ceil(totalSongs / numCols);
    for (let r = 0; r < totalRows; r++) {
      const startIndex = r * numCols;
      const count = Math.min(numCols, totalSongs - startIndex);
      rows.push({ rowIndex: r, y: currentY, sectionIndex: -1, startIndex, count });
      currentY += r < totalRows - 1 ? rh : th;
    }
  } else {
    sections.forEach((sec, sIdx) => {
      if (sIdx > 0) {
        currentY += dividerHeight;
      }
      const secFirstRow = rows.length;
      const secRows = Math.ceil(sec.count / numCols);

      secs.push({
        label: sec.label,
        y: currentY,
        firstIndex: sec.offset,
        count: sec.count,
        firstRowIndex: secFirstRow,
        rowCount: secRows,
      });

      for (let r = 0; r < secRows; r++) {
        const startIndex = sec.offset + r * numCols;
        const count = Math.min(numCols, sec.count - r * numCols);
        rows.push({ rowIndex: rows.length, y: currentY, sectionIndex: sIdx, startIndex, count });
        currentY += r < secRows - 1 ? rh : th;
      }
    });
  }

  return {
    isSectioned,
    totalSongs,
    rows,
    sections: secs,
    totalHeight: currentY + 16,
    numCols,
    tw,
    th,
    gx,
    gy,
    rh,
    gutWidth,
  };
}

/** Row, column and position of a song in the grid, or null when it is not in the list. */
export function positionOf(layout: GridLayout, songIdx: number): SongPosition | null {
  const { totalSongs, isSectioned, numCols, rows, tw, gx, gutWidth, sections } = layout;
  if (songIdx < 0 || songIdx >= totalSongs) return null;
  if (!isSectioned) {
    const row = Math.floor(songIdx / numCols);
    const col = songIdx % numCols;
    const r = rows[row];
    if (!r) return null;
    return { row, col, x: 2 + col * (tw + gx), y: r.y };
  }

  // Sectioned: binary search section
  let low = 0;
  let high = sections.length - 1;
  let targetSec: GridSection | null = null;
  while (low <= high) {
    const mid = (low + high) >> 1;
    const s = sections[mid];
    if (songIdx < s.firstIndex) {
      high = mid - 1;
    } else if (songIdx >= s.firstIndex + s.count) {
      low = mid + 1;
    } else {
      targetSec = s;
      break;
    }
  }

  if (!targetSec) return null;

  const relIndex = songIdx - targetSec.firstIndex;
  const rowInSec = Math.floor(relIndex / numCols);
  const col = relIndex % numCols;
  const rowIndex = targetSec.firstRowIndex + rowInSec;
  const r = rows[rowIndex];
  if (!r) return null;

  return { row: rowIndex, col, x: gutWidth + col * (tw + gx), y: r.y };
}

/**
 * The songs and sections inside the viewport plus overscan. The focused song is always included so
 * its ring is never lost.
 */
export function visibleRange(
  layout: GridLayout,
  scrollOffset: number,
  focusedIndex: number
): { visibleSongIndices: number[]; visibleSections: GridSection[] } {
  const { rows, totalSongs, rh, sections } = layout;
  if (rows.length === 0 || totalSongs === 0) {
    return { visibleSongIndices: [], visibleSections: [] };
  }

  const startY = Math.max(0, scrollOffset - OVERSCAN_PX);
  const endY = scrollOffset + VIEWPORT_HEIGHT + OVERSCAN_PX;

  let minR = 0;
  let maxR = rows.length - 1;

  let l = 0;
  let h = rows.length - 1;
  while (l <= h) {
    const m = (l + h) >> 1;
    if (rows[m].y + rh >= startY) {
      minR = m;
      h = m - 1;
    } else {
      l = m + 1;
    }
  }

  l = minR;
  h = rows.length - 1;
  while (l <= h) {
    const m = (l + h) >> 1;
    if (rows[m].y <= endY) {
      maxR = m;
      l = m + 1;
    } else {
      h = m - 1;
    }
  }

  const indices: number[] = [];
  for (let r = minR; r <= maxR; r++) {
    const row = rows[r];
    for (let c = 0; c < row.count; c++) {
      indices.push(row.startIndex + c);
    }
  }

  if (focusedIndex >= 0 && focusedIndex < totalSongs && !indices.includes(focusedIndex)) {
    indices.push(focusedIndex);
  }

  const visibleSections = sections.filter((sec) => {
    const secEndY = sec.y + sec.rowCount * rh;
    return secEndY >= startY && sec.y <= endY;
  });

  return { visibleSongIndices: indices, visibleSections };
}

/** Song objects by index, for the tiles the View draws. */
export type SongMap = Map<number, SongSummary>;
