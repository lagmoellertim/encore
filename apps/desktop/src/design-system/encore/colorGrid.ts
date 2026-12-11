/*
 * Moving through the mic color grid (MicColorGrid): cells by index, `columns` to a row. A step goes one cell
 * in the direction, skipping cells that can't be picked (colors other mics use), and stops at the grid's edge: it
 * never wraps. No imports, so its test runs on plain node.
 */

/** One row per shade (base, light, dark), so each column is one colour. */
export const MIC_COLOR_GRID_COLUMNS = 12;

export type GridDirection = 'left' | 'right' | 'up' | 'down';

/** The cell a step from `index` lands on, or `index` itself when no pickable cell lies that way. */
export function moveColorGrid(
  index: number,
  direction: GridDirection,
  count: number,
  blocked: (index: number) => boolean,
  columns: number = MIC_COLOR_GRID_COLUMNS
): number {
  const dx = direction === 'left' ? -1 : direction === 'right' ? 1 : 0;
  const dy = direction === 'up' ? -1 : direction === 'down' ? 1 : 0;
  const rows = Math.ceil(count / columns);
  let x = index % columns;
  let y = Math.floor(index / columns);
  for (;;) {
    x += dx;
    y += dy;
    if (x < 0 || x >= columns || y < 0 || y >= rows) return index;
    const next = y * columns + x;
    if (next < count && !blocked(next)) return next;
  }
}
