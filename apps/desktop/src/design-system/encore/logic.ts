import { MIC_COLORS, type MicColor } from '../lib';

/*
 * Pure helpers the Encore controls and the screens share (taken over unchanged): stepping a mic colour past the
 * taken ones, and moving through an interface's input grid with the pad.
 */

export function stepMicColor(current: MicColor, delta: number, taken: (MicColor | (string & {}))[] = []): MicColor {
  const normTaken = new Set(taken.map((t) => t.toLowerCase()));
  const total = MIC_COLORS.length;
  const currentIndex = MIC_COLORS.indexOf(current.toLowerCase() as MicColor);
  const start = currentIndex >= 0 ? currentIndex : 0;
  const dir = delta >= 0 ? 1 : -1;

  for (let k = 1; k <= total; k++) {
    const nextIdx = (start + dir * k + total * 10) % total;
    const candidate = MIC_COLORS[nextIdx];
    if (!normTaken.has(candidate)) {
      return candidate;
    }
  }
  return current;
}

export function moveInputGrid(
  current: number,
  direction: 'left' | 'right' | 'up' | 'down',
  totalInputs: number,
  usedChannels: Set<number> | number[] | Record<number, unknown>
): { next: number; leave?: 'up' | 'down' } {
  const usedSet =
    usedChannels instanceof Set
      ? usedChannels
      : Array.isArray(usedChannels)
        ? new Set(usedChannels)
        : new Set(Object.keys(usedChannels).map(Number));

  const free: number[] = [];
  for (let c = 1; c <= totalInputs; c++) {
    if (!usedSet.has(c)) {
      free.push(c);
    }
  }

  if (direction === 'left') {
    const earlier = free.filter((c) => c < current);
    if (earlier.length > 0) {
      return { next: earlier[earlier.length - 1] };
    }
    return { next: current };
  }

  if (direction === 'right') {
    const later = free.filter((c) => c > current);
    if (later.length > 0) {
      return { next: later[0] };
    }
    return { next: current };
  }

  if (direction === 'up') {
    const target = current - 16;
    if (target < 1) {
      return { next: current, leave: 'up' };
    }
    const sorted = [...free].sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
    if (sorted.length > 0 && Math.abs(sorted[0] - target) < 16) {
      return { next: sorted[0] };
    }
    return { next: current, leave: 'up' };
  }

  if (direction === 'down') {
    const target = current + 16;
    if (target > totalInputs) {
      return { next: current, leave: 'down' };
    }
    const sorted = [...free].sort((a, b) => Math.abs(a - target) - Math.abs(b - target));
    if (sorted.length > 0 && Math.abs(sorted[0] - target) < 16) {
      return { next: sorted[0] };
    }
    return { next: current, leave: 'down' };
  }

  return { next: current };
}
