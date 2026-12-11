import type { SingSong, SingTimelineModel } from './singModel';

/** The music has to go on at least this long after the last note for Sing to offer to skip it. */
export const SONG_END_MIN_MS = 5000;

/**
 * The timeline with the song's end as an outro gap: from the last note to the end of the audio. The timeline from the
 * backend ends where the chart's notes end (it doesn't know the audio's length), so the end is added here from the
 * playing audio's duration. A timeline that already has an outro is kept as it is.
 */
export function withSongEnd(
  timeline: SingTimelineModel | null,
  song: SingSong,
  durationMs: number
): SingTimelineModel | null {
  if (timeline?.gaps.some((g) => g.kind === 'outro')) return timeline;
  let lastEnd: number | null = null;
  for (const p of song.parts)
    for (const l of p.lines) if (l.notes.length > 0 && (lastEnd === null || l.end_ms > lastEnd)) lastEnd = l.end_ms;
  if (lastEnd === null || !(durationMs - lastEnd >= SONG_END_MIN_MS)) return timeline;
  return {
    gaps: [...(timeline?.gaps ?? []), { kind: 'outro', start_ms: lastEnd, end_ms: durationMs, landing_ms: null }],
  };
}
