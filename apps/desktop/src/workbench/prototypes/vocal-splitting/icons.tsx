/*
 * Exploration icons for vocal splitting, drawn like Encore's Icon (24 grid, round caps, 2.2 stroke). On promotion
 * they move into design-system/encore/icons.tsx.
 */

/** Two waveforms, one above the other: a song split into the singer and the music. Reads as two tracks at 3 m,
 * not as an arrow. */
export function SplitIcon({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 7.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0" />
      <path d="M3 16.5c1.5-2.5 3-2.5 4.5 0s3 2.5 4.5 0 3-2.5 4.5 0 3 2.5 4.5 0" />
    </svg>
  );
}

/** A speedometer: what computer a model needs. Arc, needle and hub, so it reads at 22 px from 3 m. */
export function GaugeIcon({ size = 24 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3.5 17.5a8.5 8.5 0 1 1 17 0" />
      <path d="M12 17.5 16.5 10" />
      <circle cx="12" cy="17.5" r="1.6" fill="currentColor" />
    </svg>
  );
}

/** An hourglass with sand left at the top: something is still being made and takes a while. */
export function HourglassIcon({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M6 3h12M6 21h12" />
      <path d="M7 3c0 4.5 5 6 5 9s-5 4.5-5 9M17 3c0 4.5-5 6-5 9s5 4.5 5 9" />
      <path d="M9.2 7h5.6L12 10z" fill="currentColor" stroke="none" />
      <path d="M12 17.2l3.6 2.3H8.4z" fill="currentColor" stroke="none" />
    </svg>
  );
}
