/* Icons the Results screen needs that the design system does not have yet. Paths are from the HTML prototype. */

const PATHS = {
  target: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 8a4 4 0 1 0 0 8a4 4 0 0 0 0-8z',
  note: 'M9 18V5l11-2v13 M9 18a3 3 0 1 1-6 0a3 3 0 0 1 6 0z M20 16a3 3 0 1 1-6 0a3 3 0 0 1 6 0z',
  trophy: 'M8 4h8v5a4 4 0 0 1-8 0z M8 6H4v1a4 4 0 0 0 4 4 M16 6h4v1a4 4 0 0 1-4 4 M12 13v4 M8 20h8',
  crown: 'M3 18 5 6.5l4.5 4.5L12 4l2.5 7L19 6.5 21 18z',
  up: 'M12 19V5 M5 12l7-7 7 7',
} as const;

export type ResultsIconName = keyof typeof PATHS;

/** A 24-unit stroked icon. Fill and stroke follow `color` through the design system's svg rule. */
export function ResultsIcon({ name, size = 22, filled = false, className }: { name: ResultsIconName; size?: number; filled?: boolean; className?: string }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true" className={className} style={filled ? { fill: 'currentColor', stroke: 'currentColor' } : undefined}>
      <path d={PATHS[name]} />
    </svg>
  );
}
