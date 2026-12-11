/*
 * Moving through the name picker (NamePicker): a row of actions (New name, Guest and, on Get Ready, Change mic) above
 * the saved names in a grid of NAMES_COLUMNS. Positions: the actions first (0 is New name, 1 Guest, ...), then the
 * k-th name at `actions + k`. The actions share the grid's width, so up and down go between an action and the names
 * under it. A step stops at an edge: it never wraps. No imports, so its test runs on plain node.
 */

export const NAMES_COLUMNS = 4;
/** New name and Guest: the actions every name picker has. */
export const NAME_ACTIONS = 2;

export type NamesDirection = 'left' | 'right' | 'up' | 'down';

/** Where a step from `at` lands, with `count` saved names; `at` itself when nothing lies that way. */
export function moveNames(
  at: number,
  direction: NamesDirection,
  count: number,
  actions = NAME_ACTIONS,
  columns = NAMES_COLUMNS
): number {
  if (at < actions) {
    if (direction === 'left') return Math.max(0, at - 1);
    if (direction === 'right') return Math.min(actions - 1, at + 1);
    // Down: the name under the action's left edge.
    if (direction === 'down' && count > 0) return actions + Math.min(Math.ceil((at * columns) / actions), count - 1);
    return at;
  }
  const k = at - actions;
  const col = k % columns;
  if (direction === 'left') return col > 0 ? at - 1 : at;
  if (direction === 'right') return col < columns - 1 && k + 1 < count ? at + 1 : at;
  // Up from the first row: the action over this column.
  if (direction === 'up') return k < columns ? Math.floor((col * actions) / columns) : at - columns;
  // Down: the name under this one, or the last name when the row below is shorter.
  if (k + columns < count) return at + columns;
  const lastRow = Math.floor((count - 1) / columns);
  return Math.floor(k / columns) < lastRow ? actions + count - 1 : at;
}

/** Where the picker starts: the current singer's name, else the first name, else New name. */
export function startOfNames(names: string[], current?: string | null, actions = NAME_ACTIONS): number {
  const i = current ? names.indexOf(current) : -1;
  if (i >= 0) return actions + i;
  return names.length > 0 ? actions : 0;
}

/** Where focus goes after the name at `at` is deleted: the same place (the next name), or New name when none are left. */
export function afterDelete(at: number, count: number, actions = NAME_ACTIONS): number {
  const left = count - 1;
  if (left <= 0) return 0;
  return Math.min(at, actions + left - 1);
}
