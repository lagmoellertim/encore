/* Helpers the About cards share. */

/** Whether version `a` is later than `b` (`1.2.3`; a pre-release suffix is ignored). */
export function isNewer(a: string, b: string): boolean {
  const pa = a.split(/[-+]/)[0].split('.').map(Number);
  const pb = b.split(/[-+]/)[0].split('.').map(Number);
  for (let i = 0; i < 3; i++) if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pa[i] ?? 0) > (pb[i] ?? 0);
  return false;
}

const MONTHS = [
  'January',
  'February',
  'March',
  'April',
  'May',
  'June',
  'July',
  'August',
  'September',
  'October',
  'November',
  'December',
];

/** "2026-12-13" -> "13 December 2026". */
export function longDate(date: string | null): string {
  if (!date) return '';
  const [y, m, d] = date.split('-').map(Number);
  return MONTHS[m - 1] ? `${d} ${MONTHS[m - 1]} ${y}` : date;
}

/** How far Up/Down scroll, and how far a page (jumpPrev/jumpNext) goes, in px at 1080p. */
export const SCROLL_STEP = 140;
