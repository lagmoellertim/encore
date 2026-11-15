import type { SongSummary } from '../../../lib/libraryTypes';

/*
 * Mock melodies for the Library card's preview lane (doc-24, 2026-11-15). Each song gets its own melody, the same every time,
 * shaped like a real UltraStar part: an intro with no notes, phrases of 4 to 9 notes with breaths between them,
 * a pitch range that is narrow for some songs and wide for others, and golden notes when the song has them.
 * Duets alternate phrases between Part A and Part B and sometimes sing one together.
 */

export interface LaneNote {
  start_ms: number;
  end_ms: number;
  /** MIDI note number. */
  pitch: number;
  golden: boolean;
}

export interface LaneMelody {
  /** Part A, and Part B for a duet. */
  parts: LaneNote[][];
  durationMs: number;
  /** Where the Library preview starts: the song's preview position, or 30% in (doc-24, Preview). */
  previewStartMs: number;
}

/** How long a Library preview plays before it loops in the workbench (the app fades out and stops). */
export const PREVIEW_MS = 30000;

function hash(id: string): number {
  let h = 2166136261;
  for (const c of id) h = Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0;
  return h;
}

/** mulberry32: a small seeded random source, 0 to 1. */
function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const cache = new Map<string, LaneMelody>();

export function melodyOf(song: SongSummary): LaneMelody {
  const hit = cache.get(song.id);
  if (hit) return hit;
  const r = rng(hash(song.id));
  const durationMs = song.duration_ms > 0 ? song.duration_ms : 200000;
  const unit = 170 + Math.round(r() * 140); // one step of the melody, in ms
  const center = 55 + Math.round(r() * 12);
  const span = 4 + Math.round(r() * 10); // half the range: narrow songs and wide ones
  const golden = song.has_golden_notes;
  const lengths = [1, 1, 1, 2, 2, 2, 3, 4, 6];

  const parts: LaneNote[][] = song.is_duet ? [[], []] : [[]];
  let t = 6000 + Math.round(r() * 9000);
  let pitch = center;
  let phrase = 0;
  while (t < durationMs - 8000) {
    const count = 4 + Math.floor(r() * 6);
    const notes: LaneNote[] = [];
    for (let i = 0; i < count; i++) {
      const len = lengths[Math.floor(r() * lengths.length)] * unit;
      const step = Math.round((r() - 0.5) * 6);
      pitch = Math.max(center - span, Math.min(center + span, pitch + step));
      notes.push({ start_ms: t, end_ms: t + len - 40, pitch, golden: golden && r() < 0.08 });
      t += len;
    }
    if (parts.length === 2) {
      const together = phrase % 5 === 4;
      const who = phrase % 2;
      if (together) {
        parts[0].push(...notes);
        parts[1].push(...notes.map((n) => ({ ...n, pitch: n.pitch + 4 })));
      } else parts[who].push(...notes.map((n) => (who ? { ...n, pitch: n.pitch + 3 } : n)));
    } else parts[0].push(...notes);
    phrase += 1;
    // A breath, and now and then an instrumental break.
    t += r() < 0.12 ? 6000 + r() * 6000 : 500 + r() * 1500;
  }

  const melody: LaneMelody = {
    parts,
    durationMs,
    previewStartMs: song.preview_start_ms ?? Math.round(durationMs * 0.3),
  };
  cache.set(song.id, melody);
  return melody;
}

/** The lowest and highest pitch of the notes in [from, to), padded so a narrow phrase doesn't fill the lane. */
export function pitchRange(parts: LaneNote[][], from: number, to: number): [number, number] {
  let lo = Infinity;
  let hi = -Infinity;
  for (const part of parts)
    for (const n of part)
      if (n.end_ms > from && n.start_ms < to) {
        lo = Math.min(lo, n.pitch);
        hi = Math.max(hi, n.pitch);
      }
  if (!Number.isFinite(lo)) return [58, 66];
  const pad = Math.max(0, 8 - (hi - lo)) / 2;
  return [lo - pad, hi + pad];
}
