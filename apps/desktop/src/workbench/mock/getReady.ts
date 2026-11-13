import type { Difficulty, GetReadySlot, Mic } from '../../ipc/bindings';

/*
 * Get Ready's slots, as the workbench computes them (bd-p2.31.5). The app's container (GetReadyScreen.tsx) starts
 * each song with one slot per connected mic, in mic order, and saves every change; these helpers do the same on the
 * world's copy, so Get Ready and its single frame share the rules. Pure functions only.
 */

/** The singer names the picker offers when the world has none saved yet. */
export const DEFAULT_NAMES = ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus'];

/**
 * The default slots: one per mic, in mic order, missing mics included so Get Ready shows them as missing (the mock's
 * environment can set them). A duet puts the mics in its two parts in turn.
 */
export function defaultSlots(mics: Mic[], partCount: number): GetReadySlot[] {
  return mics.map((m, idx) => ({
    mic_number: m.number,
    part_index: partCount > 1 ? idx % partCount : 0,
    singer: null,
    difficulty: 'normal' as Difficulty,
  }));
}

/** The slots a song starts with: the saved ones, or the defaults when the song has none yet. */
export function slotsFor(saved: GetReadySlot[] | undefined, mics: Mic[], partCount: number): GetReadySlot[] {
  return saved ?? defaultSlots(mics, partCount);
}

/** Adds a mic to the slots in mic order. A mic that already has a slot is left as it is. */
export function addSlot(slots: GetReadySlot[], micNumber: number, partIndex: number): GetReadySlot[] {
  if (slots.some((s) => s.mic_number === micNumber)) return slots;
  const added: GetReadySlot = { mic_number: micNumber, part_index: partIndex, singer: null, difficulty: 'normal' };
  return [...slots, added].sort((a, b) => a.mic_number - b.mic_number);
}

/** Moves a name to the front of the list, as the picker keeps the most recently used first. */
export function withName(names: string[], name: string): string[] {
  const clean = name.trim();
  if (!clean) return names;
  return [clean, ...names.filter((n) => n.toLowerCase() !== clean.toLowerCase())];
}
