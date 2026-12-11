/** The part of a Get Ready slot a mic change touches (GetReadySlot has these and more). */
type Slot = { mic_number: number };

/**
 * Change mic: the singer on `from` takes `to`. A free mic is simply taken; a mic someone sings on swaps, so the two
 * singers trade mics. Everything else about each singer (name, difficulty, part, place in the list) stays.
 */
export function withChangedMic<S extends Slot>(slots: S[], from: number, to: number): S[] {
  if (from === to) return slots;
  return slots.map((s) =>
    s.mic_number === from ? { ...s, mic_number: to } : s.mic_number === to ? { ...s, mic_number: from } : s
  );
}
