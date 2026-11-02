#!/usr/bin/env node

/**
 * Script to render default UI sound WAV files (48 kHz, 16-bit stereo)
 * based on the Web Audio oscillators previously in gameAudio.ts.
 */

import * as fs from 'node:fs';
import * as path from 'node:path';

const SAMPLE_RATE = 48000;

function encodeWav(samplesLeft: number[], samplesRight: number[]): Buffer {
  const numFrames = samplesLeft.length;
  const numChannels = 2;
  const bytesPerSample = 2; // 16-bit
  const blockAlign = numChannels * bytesPerSample;
  const byteRate = SAMPLE_RATE * blockAlign;
  const dataSize = numFrames * blockAlign;
  const bufferSize = 44 + dataSize;

  const buf = Buffer.alloc(bufferSize);

  // RIFF header
  buf.write('RIFF', 0);
  buf.writeUInt32LE(bufferSize - 8, 4);
  buf.write('WAVE', 8);

  // fmt chunk
  buf.write('fmt ', 12);
  buf.writeUInt32LE(16, 16); // Chunk size
  buf.writeUInt16LE(1, 20); // PCM format
  buf.writeUInt16LE(numChannels, 22);
  buf.writeUInt32LE(SAMPLE_RATE, 24);
  buf.writeUInt32LE(byteRate, 28);
  buf.writeUInt16LE(blockAlign, 32);
  buf.writeUInt16LE(16, 34); // Bits per sample

  // data chunk
  buf.write('data', 36);
  buf.writeUInt32LE(dataSize, 40);

  let offset = 44;
  for (let i = 0; i < numFrames; i++) {
    const l = Math.max(-32768, Math.min(32767, Math.round(samplesLeft[i] * 32767)));
    const r = Math.max(-32768, Math.min(32767, Math.round(samplesRight[i] * 32767)));
    buf.writeInt16LE(l, offset);
    buf.writeInt16LE(r, offset + 2);
    offset += 4;
  }

  return buf;
}

function normalize(samples: number[], targetPeak = 0.85): number[] {
  let peak = 0;
  for (const s of samples) {
    const abs = Math.abs(s);
    if (abs > peak) peak = abs;
  }
  if (peak === 0) return samples;
  const scale = targetPeak / peak;
  return samples.map((s) => s * scale);
}

function renderNavigate(): Buffer {
  const duration = 0.045;
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  let phase = 0;
  for (let i = 0; i < totalFrames; i++) {
    const t = i / SAMPLE_RATE;
    if (t > 0.045) break;

    // Freq 420 -> 220 exponential ramp over 0.04s
    const freq = t <= 0.04 ? 420 * Math.pow(220 / 420, t / 0.04) : 220;

    // Gain 0.15 -> 0.001 exponential ramp over 0.04s
    let gain = t <= 0.04 ? 0.15 * Math.pow(0.001 / 0.15, t / 0.04) : 0.001 * (1 - (t - 0.04) / 0.005);
    if (gain < 0) gain = 0;

    // Triangle wave
    phase += (2 * Math.PI * freq) / SAMPLE_RATE;
    const normPhase = (phase / (2 * Math.PI)) % 1;
    const wave = 2 * Math.abs(2 * (normPhase - Math.floor(normPhase + 0.5))) - 1;

    samples[i] = wave * gain;
  }

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function renderConfirm(): Buffer {
  const duration = 0.1;
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  let phase = 0;
  for (let i = 0; i < totalFrames; i++) {
    const t = i / SAMPLE_RATE;
    // Freq 587.33 -> 880 exponential ramp over 0.08s
    const freq = t <= 0.08 ? 587.33 * Math.pow(880 / 587.33, t / 0.08) : 880;

    // Gain 0.35 -> 0.001 exponential ramp over 0.1s
    const gain = 0.35 * Math.pow(0.001 / 0.35, t / 0.1);

    // Sine wave
    phase += (2 * Math.PI * freq) / SAMPLE_RATE;
    const wave = Math.sin(phase);

    samples[i] = wave * gain;
  }

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function renderCancel(): Buffer {
  const duration = 0.095;
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  let phase = 0;
  for (let i = 0; i < totalFrames; i++) {
    const t = i / SAMPLE_RATE;
    // Freq 260 -> 110 exponential ramp over 0.09s
    const freq = t <= 0.09 ? 260 * Math.pow(110 / 260, t / 0.09) : 110;

    // Gain 0.28 -> 0.001 exponential ramp over 0.09s
    let gain = t <= 0.09 ? 0.28 * Math.pow(0.001 / 0.28, t / 0.09) : 0.001 * (1 - (t - 0.09) / 0.005);
    if (gain < 0) gain = 0;

    // Sine wave
    phase += (2 * Math.PI * freq) / SAMPLE_RATE;
    const wave = Math.sin(phase);

    samples[i] = wave * gain;
  }

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function renderTab(): Buffer {
  const duration = 0.075;
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  let phase = 0;
  for (let i = 0; i < totalFrames; i++) {
    const t = i / SAMPLE_RATE;
    // Freq 330 -> 659.25 exponential ramp over 0.07s
    const freq = t <= 0.07 ? 330 * Math.pow(659.25 / 330, t / 0.07) : 659.25;

    // Gain 0.2 -> 0.001 exponential ramp over 0.07s
    let gain = t <= 0.07 ? 0.2 * Math.pow(0.001 / 0.2, t / 0.07) : 0.001 * (1 - (t - 0.07) / 0.005);
    if (gain < 0) gain = 0;

    // Sine wave
    phase += (2 * Math.PI * freq) / SAMPLE_RATE;
    const wave = Math.sin(phase);

    samples[i] = wave * gain;
  }

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function renderToggle(): Buffer {
  const duration = 0.065;
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  let phase = 0;
  for (let i = 0; i < totalFrames; i++) {
    const t = i / SAMPLE_RATE;
    // Freq 600 for 0.03s, then 750
    const freq = t < 0.03 ? 600 : 750;

    // Gain 0.2 -> 0.001 exponential ramp over 0.06s
    let gain = t <= 0.06 ? 0.2 * Math.pow(0.001 / 0.2, t / 0.06) : 0.001 * (1 - (t - 0.06) / 0.005);
    if (gain < 0) gain = 0;

    // Sine wave
    phase += (2 * Math.PI * freq) / SAMPLE_RATE;
    const wave = Math.sin(phase);

    samples[i] = wave * gain;
  }

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function renderStart(): Buffer {
  const notes = [523.25, 659.25, 783.99, 1046.5];
  const duration = 3 * 0.06 + 0.36; // ~0.54s
  const totalFrames = Math.ceil(duration * SAMPLE_RATE);
  const samples: number[] = new Array(totalFrames).fill(0);

  notes.forEach((freq, idx) => {
    const noteStartTime = idx * 0.06;
    const startFrame = Math.floor(noteStartTime * SAMPLE_RATE);
    const noteFrames = Math.ceil(0.36 * SAMPLE_RATE);

    let phase = 0;
    for (let f = 0; f < noteFrames; f++) {
      const idxFrame = startFrame + f;
      if (idxFrame >= totalFrames) break;

      const tNote = f / SAMPLE_RATE;
      let gain = tNote <= 0.35 ? 0.3 * Math.pow(0.001 / 0.3, tNote / 0.35) : 0.001 * (1 - (tNote - 0.35) / 0.01);
      if (gain < 0) gain = 0;

      phase += (2 * Math.PI * freq) / SAMPLE_RATE;
      const normPhase = (phase / (2 * Math.PI)) % 1;
      const wave = 2 * Math.abs(2 * (normPhase - Math.floor(normPhase + 0.5))) - 1;

      samples[idxFrame] += wave * gain;
    }
  });

  const norm = normalize(samples);
  return encodeWav(norm, norm);
}

function main() {
  const targetDir = path.resolve('crates/karaoke-audio/assets/ui-sounds');
  fs.mkdirSync(targetDir, { recursive: true });

  const sounds: { name: string; render: () => Buffer }[] = [
    { name: 'navigate.wav', render: renderNavigate },
    { name: 'confirm.wav', render: renderConfirm },
    { name: 'cancel.wav', render: renderCancel },
    { name: 'tab.wav', render: renderTab },
    { name: 'toggle.wav', render: renderToggle },
    { name: 'start.wav', render: renderStart },
  ];

  for (const s of sounds) {
    const wavBuf = s.render();
    const dest = path.join(targetDir, s.name);
    fs.writeFileSync(dest, wavBuf);
    console.log(`Rendered ${s.name} (${wavBuf.length} bytes) to ${dest}`);
  }

  console.log('Successfully rendered all 6 UI sound effects.');
}

main();
