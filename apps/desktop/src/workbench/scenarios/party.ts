import type { GetReadySlot, Difficulty, Mic, MicStatus } from '../../ipc/bindings';
import { MIC_COLORS } from '../../design-system/lib';

/*
 * Mock mics and singers, typed as the IPC types (Mic, GetReadySlot) from ipc/bindings.ts.
 * Mic colors are the core set: the first eight entries of the palette, in order. Past eight, colors cycle
 * and the mic number carries identity. Deterministic like songs.ts.
 */

export const CORE_MIC_COLORS = MIC_COLORS.slice(0, 8);

/** Singer names for party(n). Slot 0 gets a 24-character name, slot 2 is a guest with no name. */
const NAMES = ['Esperanza Marisol Ortega', 'Ben', 'Cleo', 'Dev', 'Eli', 'Fay', 'Gus', 'Hana', 'Ian', 'Juno', 'Kit', 'Leo'];
const DIFFICULTIES: Difficulty[] = ['normal', 'hard', 'easy', 'normal', 'medium', 'strict'];

/** Mic `number` (1-based) gets the status the scenario shows: with four or more mics, 2 is missing and 3 needs identifying. */
function statusOf(number: number, count: number): MicStatus {
  if (count >= 4 && number === 2) return 'missing';
  if (count >= 4 && number === 3) return 'needs_identifying';
  return 'connected';
}

/** `count` mics, numbered 1..count, in the core colors in order. */
export function mics(count: number): Mic[] {
  return Array.from({ length: count }, (_, i) => {
    const number = i + 1;
    const status = statusOf(number, count);
    const iface = Math.ceil(number / 4);
    return {
      number,
      device_id: `usb-audio-${iface}`,
      device_name: `USB Audio Device (${iface})`,
      channel: ((number - 1) % 4) + 1,
      gain: 0.5,
      color: CORE_MIC_COLORS[i % CORE_MIC_COLORS.length],
      connected: status !== 'missing',
      status,
      latency_ms: 40 + number * 5,
      calibrated: number % 2 === 0,
    };
  });
}

/** Static live levels (0 to 1) by mic number for a snapshot. Missing mics read zero. */
export function levelsFor(micList: Mic[]): Record<number, number> {
  const out: Record<number, number> = {};
  for (const mic of micList) out[mic.number] = mic.connected ? 0.15 + ((mic.number * 37) % 70) / 100 : 0;
  return out;
}

export interface Party {
  mics: Mic[];
  /** One slot per mic, in mic order. A null singer is a guest with no name. */
  slots: GetReadySlot[];
  /** Static levels by mic number; useMockLevel animates them in focus mode. */
  levels: Record<number, number>;
}

/** A party of `count` mics with singers. Pass overrides to replace any part of it. */
export function party(count: number, overrides: Partial<Party> = {}): Party {
  const micList = mics(count);
  const slots: GetReadySlot[] = micList.map((mic, i) => ({
    mic_number: mic.number,
    part_index: 0,
    singer: i === 0 ? NAMES[0] : i === 2 ? null : NAMES[i % NAMES.length],
    difficulty: DIFFICULTIES[i % DIFFICULTIES.length],
  }));
  return { mics: micList, slots, levels: levelsFor(micList), ...overrides };
}
