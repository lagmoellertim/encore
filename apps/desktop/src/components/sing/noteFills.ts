import type { SingPitchFrame } from './singModel';

/**
 * The coloured part of each note on the highway: per note, per mic, the stretches the score
 * credited, in song seconds. They come from the credit Rust puts on each pitch frame, so the lane
 * shows exactly what scored, wherever and whenever it is drawn. Every frame since the last drawn
 * frame is added, so a slow or stalled display loses nothing.
 */
export type NoteFills = Map<string, Map<number, Array<[number, number]>>>;

/** Spans closer than this join into one, so neighbouring frames draw as one block. */
const JOIN_SECONDS = 0.02;

/**
 * The key of a note on the highway: its part, line and place in the line. Not its start time: a
 * time that crossed the IPC twice could come back a bit off, and the note's fill was never found.
 */
export function noteKey(partIndex: number, lineIndex: number, noteIndex: number): string {
  return `${partIndex}:${lineIndex}:${noteIndex}`;
}

/** Adds what each of a mic's frames earned. */
export function addCredits(fills: NoteFills, micNumber: number, frames: readonly SingPitchFrame[]): void {
  for (const frame of frames) {
    const credit = frame.credit;
    if (!credit || credit.to_ms <= credit.from_ms) continue;
    const key = noteKey(frame.active_note?.part_index ?? 0, credit.line_index, credit.note_index);
    let byMic = fills.get(key);
    if (!byMic) fills.set(key, (byMic = new Map<number, Array<[number, number]>>()));
    let spans = byMic.get(micNumber);
    if (!spans) byMic.set(micNumber, (spans = []));
    const from = credit.from_ms / 1000;
    const to = credit.to_ms / 1000;
    const last = spans[spans.length - 1];
    if (last && from - last[1] < JOIN_SECONDS && to >= last[0]) {
      last[0] = Math.min(last[0], from);
      last[1] = Math.max(last[1], to);
    } else {
      spans.push([from, to]);
    }
  }
}

/** Seconds of a note a mic has filled. */
export function filledSeconds(fills: NoteFills, key: string, micNumber: number): number {
  return (fills.get(key)?.get(micNumber) ?? []).reduce((sum, [a, b]) => sum + (b - a), 0);
}
