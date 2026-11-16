#!/usr/bin/env node

/**
 * Renders the default UI sounds (48 kHz, 16-bit stereo WAV) into
 * crates/encore-audio/assets/ui-sounds/.
 *
 * Run: node tools/render-ui-sounds/render.ts
 *
 * Sound design rules (the previous set was harsh, so keep to these):
 * - Soft mallet tones: a few sine partials, upper partials die away fastest,
 *   nothing above ~3 kHz. No pitch sweeps, no triangle or square waves.
 * - Every note has a smooth raised-cosine attack (no onset click) and a
 *   natural exponential decay that reaches silence before the file ends.
 * - Fixed pitches from one key (D major pentatonic) so sounds that overlap
 *   while browsing never clash.
 * - Quiet by design: peaks well below full scale, and the most frequent
 *   sound (navigate) is the shortest and quietest.
 */

import * as fs from 'node:fs';
import * as path from 'node:path';

const SAMPLE_RATE = 48000;

// D major pentatonic, Hz.
const N = {
  D4: 293.66,
  E4: 329.63,
  Fs4: 369.99,
  A4: 440.0,
  B4: 493.88,
  D5: 587.33,
  E5: 659.25,
  Fs5: 739.99,
  A5: 880.0,
  B5: 987.77,
  D6: 1174.66,
} as const;

interface Partial {
  /** Frequency as a multiple of the note's pitch. */
  ratio: number;
  /** Amplitude relative to the fundamental. */
  amp: number;
  /** Decay time constant as a fraction of the note's decay (higher = longer). */
  decay: number;
}

/** A warm, wooden mallet: mostly fundamental, a little octave, a hint of a 3rd. */
const MALLET: Partial[] = [
  { ratio: 1, amp: 1, decay: 1 },
  { ratio: 2, amp: 0.22, decay: 0.45 },
  { ratio: 3, amp: 0.05, decay: 0.25 },
];

/** A soft bell for the start sound: slightly inharmonic upper partial, longer ring. */
const BELL: Partial[] = [
  { ratio: 1, amp: 1, decay: 1 },
  { ratio: 2, amp: 0.18, decay: 0.55 },
  { ratio: 2.76, amp: 0.06, decay: 0.3 },
];

interface Note {
  freq: number;
  /** Start time in seconds. */
  at: number;
  /** Fundamental decay time constant in seconds. */
  tau: number;
  /** Attack length in seconds. */
  attack: number;
  gain: number;
  /** -1 (left) .. 1 (right). */
  pan?: number;
  timbre?: Partial[];
  /** Small detuned copy in cents for warmth (0 = off). */
  detuneCents?: number;
}

function render(notes: Note[], peak: number): { l: Float64Array; r: Float64Array } {
  // Long enough for every note to fall ~70 dB (8 tau) after its attack.
  const end = Math.max(...notes.map((n) => n.at + n.attack + 8 * n.tau));
  const frames = Math.ceil(end * SAMPLE_RATE);
  const l = new Float64Array(frames);
  const r = new Float64Array(frames);

  for (const n of notes) {
    const timbre = n.timbre ?? MALLET;
    const pan = n.pan ?? 0;
    // Equal-power pan.
    const theta = ((pan + 1) * Math.PI) / 4;
    const gl = Math.cos(theta) * Math.SQRT2;
    const gr = Math.sin(theta) * Math.SQRT2;
    const start = Math.round(n.at * SAMPLE_RATE);
    const atk = Math.max(1, Math.round(n.attack * SAMPLE_RATE));
    const detune = n.detuneCents ? Math.pow(2, n.detuneCents / 1200) : 0;

    for (let i = 0; start + i < frames; i++) {
      const t = i / SAMPLE_RATE;
      const a = i < atk ? 0.5 * (1 - Math.cos((Math.PI * i) / atk)) : 1;
      let s = 0;
      for (const p of timbre) {
        const env = Math.exp(-t / (n.tau * p.decay));
        const w = 2 * Math.PI * n.freq * p.ratio * t;
        let v = Math.sin(w);
        if (detune) v = 0.7 * v + 0.3 * Math.sin(w * detune);
        s += p.amp * env * v;
      }
      s *= a * n.gain;
      l[start + i] += s * gl;
      r[start + i] += s * gr;
    }
  }

  // Scale to the target peak, then a short raised-cosine tail so the last
  // sample is exactly zero.
  let max = 0;
  for (let i = 0; i < frames; i++) max = Math.max(max, Math.abs(l[i]), Math.abs(r[i]));
  const k = max > 0 ? peak / max : 0;
  const tail = Math.round(0.01 * SAMPLE_RATE);
  for (let i = 0; i < frames; i++) {
    const fromEnd = frames - 1 - i;
    const f = fromEnd < tail ? 0.5 * (1 - Math.cos((Math.PI * fromEnd) / tail)) : 1;
    l[i] *= k * f;
    r[i] *= k * f;
  }
  return { l, r };
}

function encodeWav({ l, r }: { l: Float64Array; r: Float64Array }): Buffer {
  const frames = l.length;
  const dataSize = frames * 4;
  const buf = Buffer.alloc(44 + dataSize);
  buf.write('RIFF', 0);
  buf.writeUInt32LE(36 + dataSize, 4);
  buf.write('WAVE', 8);
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16);
  buf.writeUInt16LE(1, 20); // PCM
  buf.writeUInt16LE(2, 22); // stereo
  buf.writeUInt32LE(SAMPLE_RATE, 24);
  buf.writeUInt32LE(SAMPLE_RATE * 4, 28);
  buf.writeUInt16LE(4, 32);
  buf.writeUInt16LE(16, 34);
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);
  const q = (v: number) => Math.max(-32768, Math.min(32767, Math.round(v * 32767)));
  for (let i = 0; i < frames; i++) {
    buf.writeInt16LE(q(l[i]), 44 + i * 4);
    buf.writeInt16LE(q(r[i]), 46 + i * 4);
  }
  return buf;
}

const ATK = 0.004;

const SOUNDS: { name: string; notes: Note[]; peak: number }[] = [
  {
    // Moving focus. Heard constantly: a tiny, soft wooden tick.
    name: 'navigate',
    peak: 0.16,
    notes: [{ freq: N.A5, at: 0, tau: 0.016, attack: 0.002, gain: 1 }],
  },
  {
    // Switching tabs: a slightly rounder, lower single note.
    name: 'tab',
    peak: 0.2,
    notes: [{ freq: N.E5, at: 0, tau: 0.03, attack: ATK, gain: 1 }],
  },
  {
    // Flipping a setting: two quick notes, a fifth up.
    name: 'toggle',
    peak: 0.2,
    notes: [
      { freq: N.D5, at: 0, tau: 0.022, attack: ATK, gain: 0.8 },
      { freq: N.A5, at: 0.045, tau: 0.03, attack: ATK, gain: 1 },
    ],
  },
  {
    // Confirm: a gentle rising pair.
    name: 'confirm',
    peak: 0.26,
    notes: [
      { freq: N.D5, at: 0, tau: 0.04, attack: ATK, gain: 0.85 },
      { freq: N.A5, at: 0.06, tau: 0.07, attack: ATK, gain: 1 },
    ],
  },
  {
    // Back / cancel: a soft falling pair, lower and darker than confirm.
    name: 'cancel',
    peak: 0.24,
    notes: [
      { freq: N.A4, at: 0, tau: 0.04, attack: ATK, gain: 1 },
      { freq: N.E4, at: 0.06, tau: 0.06, attack: ATK, gain: 0.9 },
    ],
  },
  {
    // Starting a song: a warm D major arpeggio that rings out, spread across the stereo field.
    name: 'start',
    peak: 0.3,
    notes: [
      { freq: N.D5, at: 0, tau: 0.22, attack: 0.006, gain: 0.8, pan: -0.35, timbre: BELL, detuneCents: 4 },
      { freq: N.Fs5, at: 0.08, tau: 0.22, attack: 0.006, gain: 0.75, pan: -0.1, timbre: BELL, detuneCents: 4 },
      { freq: N.A5, at: 0.16, tau: 0.24, attack: 0.006, gain: 0.75, pan: 0.1, timbre: BELL, detuneCents: 4 },
      { freq: N.D6, at: 0.24, tau: 0.3, attack: 0.006, gain: 0.7, pan: 0.35, timbre: BELL, detuneCents: 4 },
      // A quiet low root under the top note for body.
      { freq: N.D4, at: 0.24, tau: 0.3, attack: 0.01, gain: 0.35, timbre: MALLET },
    ],
  },
];

function main() {
  const targetDir = path.resolve('crates/encore-audio/assets/ui-sounds');
  fs.mkdirSync(targetDir, { recursive: true });
  for (const s of SOUNDS) {
    const wav = encodeWav(render(s.notes, s.peak));
    const dest = path.join(targetDir, `${s.name}.wav`);
    fs.writeFileSync(dest, wav);
    console.log(`Rendered ${s.name}.wav (${((wav.length - 44) / 4 / SAMPLE_RATE).toFixed(3)} s)`);
  }
}

main();
