// Each shelf scrolls independently. Measure tile centers in viewport coordinates.
export function shelfColumn(x: number, first: number, second: number, last: number) {
  if (second <= first) return 0;
  return Math.max(0, Math.min(last, Math.round((x - first) / (second - first))));
}
