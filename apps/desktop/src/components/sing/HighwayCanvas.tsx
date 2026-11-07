import { useEffect, useRef, useCallback, type MutableRefObject } from 'react';
import type { PlaybackClock } from './playbackClock';
import { PitchTrail, TRAIL_SECONDS, traceSmooth, withAlpha } from './pitchTrail';
import type { SingLayout, LaneLayout } from './singLayout';
import type { ProcessedPitchFrame, Song, Line } from '../../types';
import { micColor, type MicColor } from '../../design-system/lib';
import { useSettings } from '../../hooks/useSettings';
import { displaySyllable } from './lyricText';

export interface HighwayCanvasProps {
  layout: SingLayout;
  song: Song;
  /** Read once per drawn frame, so notes move at the display's own rate. */
  clock: PlaybackClock;
  /** Latest pitch frame per mic, read once per drawn frame. */
  framesRef: MutableRefObject<Record<number, ProcessedPitchFrame>>;
  /** Every pitch frame per mic since the last drawn frame; emptied when drawn. */
  frameLogRef: MutableRefObject<Record<number, ProcessedPitchFrame[]>>;
  missingMics?: Set<number>;
  keyShift?: number;
  reduceMotion?: boolean;
}

const WINDOW_SEMITONES = 14;

interface Particle {
  laneX: number;
  laneY: number;
  c: string;
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
}

const MIC_HEX_COLORS: Record<string, string> = {
  red: '#FF4D5E',
  blue: '#5B8CFF',
  green: '#2FD45F',
  yellow: '#FFF04D',
  orange: '#FF8A3D',
  purple: '#9B6BFF',
  pink: '#FF8FC0',
  cyan: '#35D0F5',
  white: '#FFFFFF',
  grey: '#8E8F99',
  mint: '#6FEDC4',
  magenta: '#F050E6',
};

function resolveColor(c?: string | MicColor): string {
  if (!c) return '#35D0F5';
  if (typeof c === 'string' && (c.startsWith('#') || c.startsWith('rgb'))) return c;
  const key = String(c).toLowerCase().replace(/^mic-/, '');
  return MIC_HEX_COLORS[key] || '#35D0F5';
}

/** Capital height of the current font, measured once per size. */
const capHeights = new Map<string, number>();
function capHeight(ctx: CanvasRenderingContext2D, fontPx: number): number {
  const key = ctx.font;
  let h = capHeights.get(key);
  if (h === undefined) {
    const m = ctx.measureText('H');
    h = m.actualBoundingBoxAscent > 0 ? m.actualBoundingBoxAscent : fontPx * 0.72;
    // Only keep it once the web font is in: the fallback font measures differently.
    if (document.fonts?.check?.(key)) capHeights.set(key, h);
  }
  return h;
}

function capsule(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number
) {
  ctx.beginPath();
  ctx.roundRect(x, y - h / 2, Math.max(h, w), h, h / 2);
}

function drawStar(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number
) {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const rr = i % 2 ? r * 0.45 : r;
    ctx[i ? 'lineTo' : 'moveTo'](x + Math.cos(a) * rr, y + Math.sin(a) * rr);
  }
  ctx.closePath();
  ctx.fillStyle = '#FFC94D';
  ctx.fill();
}

function drawPointer(
  ctx: CanvasRenderingContext2D,
  cx: number,
  y: number,
  R: number,
  color: string,
  lit: boolean,
  idle: boolean
) {
  const tipX = cx + R * 1.55;
  const a = Math.acos(1 / 1.55);
  const path = () => {
    ctx.beginPath();
    ctx.arc(cx, y, R, a, -a);
    ctx.lineTo(tipX, y);
    ctx.closePath();
  };

  ctx.save();
  ctx.lineJoin = 'round';

  // Base fill with solid color (100% opaque, now line never bleeds through)
  path();
  ctx.fillStyle = color;
  ctx.fill();
  if (idle) {
    path();
    ctx.fillStyle = 'rgba(30,27,38,0.62)';
    ctx.fill();
  }

  // Outer dark border
  path();
  ctx.lineWidth = 7;
  ctx.strokeStyle = 'rgba(13,11,20,0.55)';
  ctx.stroke();

  // White glow on hit
  if (lit) {
    ctx.shadowColor = '#FFFFFF';
    ctx.shadowBlur = 16;
  }

  // Inner rim: white when voiced, #8A8694 when idle
  path();
  ctx.lineWidth = 3.5;
  ctx.strokeStyle = idle ? '#8A8694' : '#FFFFFF';
  ctx.stroke();
  ctx.shadowBlur = 0;

  // Crisp body fill inside rim
  path();
  ctx.fillStyle = color;
  ctx.fill();
  if (idle) {
    path();
    ctx.fillStyle = 'rgba(30,27,38,0.62)';
    ctx.fill();
  }

  ctx.restore();
}

function drawLaneBadge(
  ctx: CanvasRenderingContext2D,
  lane: LaneLayout,
  isByMic: boolean,
  isMultiPart: boolean
) {
  // Per doc-26 §Lanes:
  // "Label: top left inside the lane. With more than one part, 'Part A' and the mic chips.
  // In Per mic, the chip and the singer's name. With one part and Per part, no label."
  if (!isMultiPart && !isByMic) return;

  const partTag = isMultiPart && (!isByMic || lane.firstInPart) ? lane.partLabel : '';
  const showSinger = isByMic && lane.mics.length > 0;
  const singer = showSinger ? lane.mics[0] : null;
  const chips = isByMic ? (singer ? [singer] : []) : lane.mics;

  if (!partTag && chips.length === 0 && !singer) return;

  // Scale badge height with lane height
  const badgeH = Math.min(36, Math.max(26, Math.round(lane.h * 0.22)));
  const chipR = Math.max(9, Math.round((badgeH - 10) / 2));
  const fontSize = Math.max(13, Math.min(18, Math.round(badgeH * 0.5)));
  const chipFontSize = Math.max(11, Math.min(14, Math.round(chipR * 1.15)));

  ctx.save();
  if (lane.kind === 'dim') {
    ctx.globalAlpha = 0.6;
  }
  ctx.font = `800 ${fontSize}px Manrope, sans-serif`;
  ctx.textBaseline = 'middle';

  const padX = 14;
  const gap = 8;
  let contentW = 0;

  let partTagW = 0;
  if (partTag) {
    partTagW = ctx.measureText(partTag).width;
    contentW += partTagW;
  }

  const chipsW = chips.length > 0 ? chips.length * (chipR * 2) + (chips.length - 1) * 4 : 0;
  if (chipsW > 0) {
    if (contentW > 0) contentW += gap;
    contentW += chipsW;
  }

  let singerName = '';
  let singerW = 0;
  if (singer) {
    singerName = singer.name || `Mic ${singer.micNumber}`;
    const maxAvailable = Math.max(40, lane.nowX - lane.x - contentW - padX * 2 - gap - 20);
    singerW = ctx.measureText(singerName).width;
    if (singerW > maxAvailable) {
      while (singerName.length > 3 && ctx.measureText(singerName + '…').width > maxAvailable) {
        singerName = singerName.slice(0, -1);
      }
      singerName += '…';
      singerW = ctx.measureText(singerName).width;
    }
    if (contentW > 0) contentW += gap;
    contentW += singerW;
  }

  const totalW = contentW + padX * 2;
  const badgeX = lane.x + 14;
  const badgeY = lane.y + Math.max(6, Math.min(10, Math.round((lane.h - badgeH) / 2)));

  // Pill background
  ctx.beginPath();
  ctx.roundRect(badgeX, badgeY, totalW, badgeH, badgeH / 2);
  ctx.fillStyle = 'rgba(13, 11, 20, 0.82)';
  ctx.fill();
  ctx.strokeStyle = 'rgba(245, 242, 250, 0.15)';
  ctx.lineWidth = 1;
  ctx.stroke();

  let curX = badgeX + padX;
  const centerY = badgeY + badgeH / 2;

  if (partTag) {
    ctx.textAlign = 'left';
    ctx.fillStyle = '#F5F2FA';
    ctx.fillText(partTag, curX, centerY);
    curX += partTagW + gap;
  }

  if (chips.length > 0) {
    for (let i = 0; i < chips.length; i++) {
      const m = chips[i];
      const cx = curX + chipR;
      ctx.beginPath();
      ctx.arc(cx, centerY, chipR, 0, Math.PI * 2);
      ctx.fillStyle = resolveColor(m.color);
      ctx.fill();

      // Mic number inside chip
      ctx.font = `800 ${chipFontSize}px Manrope, sans-serif`;
      ctx.textAlign = 'center';
      ctx.fillStyle = '#0D0B14';
      ctx.fillText(String(m.micNumber), cx, centerY + 0.5);

      curX += chipR * 2 + 4;
    }
    curX -= 4;
    if (singer) curX += gap;
  }

  if (singer) {
    ctx.font = `800 ${fontSize}px Manrope, sans-serif`;
    ctx.textAlign = 'left';
    ctx.fillStyle = '#F5F2FA';
    ctx.fillText(singerName, curX, centerY);
  }

  ctx.restore();
}

export function HighwayCanvas({
  layout,
  song,
  clock,
  framesRef,
  frameLogRef,
  missingMics,
  keyShift = 0,
  reduceMotion,
}: HighwayCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { settings } = useSettings();

  const prefersReduced =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;
  const isReducedMotion = reduceMotion ?? Boolean(settings.reduce_motion || prefersReduced);

  // References for state preserved across frames
  const prevPosMsRef = useRef<number>(clock.now());
  const prevKeyShiftRef = useRef<number>(keyShift);
  const hitsRef = useRef<Map<string, Map<number, Array<[number, number]>>>>(new Map());
  const trailsRef = useRef<Map<number, PitchTrail>>(new Map());
  const xOffsetsRef = useRef<Map<number, number>>(new Map());
  const partWindowsRef = useRef<Map<number, number>>(new Map());
  const particlesRef = useRef<Particle[]>([]);

  // Performance telemetry (measured for acceptance criteria)
  const perfSamplesRef = useRef<number[]>([]);

  const yOf = (pitch: number, centerPitch: number, laneY: number, laneH: number) => {
    const pad = laneH * 0.09 + 8;
    const y =
      laneY +
      laneH -
      pad -
      ((pitch - (centerPitch - WINDOW_SEMITONES / 2)) / WINDOW_SEMITONES) *
        (laneH - pad * 2);
    return Math.min(laneY + laneH - 6, Math.max(laneY + 6, y));
  };

  const updateWindow = (
    partIndex: number,
    lines: Line[],
    posMs: number,
    dt: number,
    shift: number
  ) => {
    const activeLine = lines.find((l) => posMs >= l.start_ms && posMs <= l.end_ms);
    const nextLine = lines.find((l) => l.start_ms > posMs);
    const targetLine = activeLine || nextLine;
    if (!targetLine || targetLine.notes.length === 0) return;

    const pitches = targetLine.notes.map((n) => n.pitch + shift);
    const target = (Math.min(...pitches) + Math.max(...pitches)) / 2;

    if (!partWindowsRef.current.has(partIndex)) {
      partWindowsRef.current.set(partIndex, target);
    } else if (!activeLine) {
      const current = partWindowsRef.current.get(partIndex)!;
      partWindowsRef.current.set(partIndex, current + (target - current) * Math.min(1, dt * 4));
    }
  };

  const draw = useCallback(
    (dt: number) => {
      const t0 = performance.now();
      const cv = canvasRef.current;
      if (!cv) return;
      const ctx = cv.getContext('2d');
      if (!ctx) return;

      const dpr = window.devicePixelRatio || 1;
      const w = layout.stageWidth;
      const h = layout.stageHeight;

      if (cv.width !== w * dpr || cv.height !== h * dpr) {
        cv.width = w * dpr;
        cv.height = h * dpr;
      }

      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);

      const positionMs = clock.now();
      const frames = framesRef.current;
      const posSec = positionMs / 1000;

      // Reset or trim on seek / key change / restart
      if (prevKeyShiftRef.current !== keyShift) {
        prevKeyShiftRef.current = keyShift;
        partWindowsRef.current.clear();
      }

      if (positionMs < prevPosMsRef.current - 150) {
        // Seek backward / restart count-in
        trailsRef.current.clear();
        partWindowsRef.current.clear();
        const curSec = posSec;
        for (const noteHits of hitsRef.current.values()) {
          for (const [mNum, intervals] of noteHits.entries()) {
            const trimmed = intervals
              .map(([a, b]) => [a, Math.min(b, curSec)] as [number, number])
              .filter(([a, b]) => b > a);
            if (trimmed.length === 0) {
              noteHits.delete(mNum);
            } else {
              noteHits.set(mNum, trimmed);
            }
          }
        }
      } else if (positionMs > prevPosMsRef.current + 500) {
        // Forward jump
        trailsRef.current.clear();
        partWindowsRef.current.clear();
      }

      if (positionMs < 50 && prevPosMsRef.current > 1000) {
        hitsRef.current.clear();
        trailsRef.current.clear();
        partWindowsRef.current.clear();
        particlesRef.current = [];
      }
      prevPosMsRef.current = positionMs;

      // Record hits from current frames
      for (const [micStr, frame] of Object.entries(frames)) {
        const micNum = Number(micStr);
        if (missingMics?.has(micNum)) continue;
        if (frame?.is_hit && frame?.active_note) {
          const an = frame.active_note;
          const noteKey = `${an.part_index}:${an.start_ms}`;
          let noteHits = hitsRef.current.get(noteKey);
          if (!noteHits) {
            noteHits = new Map();
            hitsRef.current.set(noteKey, noteHits);
          }
          let micIntervals = noteHits.get(micNum);
          if (!micIntervals) {
            micIntervals = [];
            noteHits.set(micNum, micIntervals);
          }
          const noteStartSec = an.start_ms / 1000;
          const noteEndSec = an.end_ms / 1000;
          const hitStart = Math.max(noteStartSec, posSec - dt);
          const hitEnd = Math.min(noteEndSec, posSec);
          if (hitEnd >= hitStart) {
            const last = micIntervals[micIntervals.length - 1];
            if (last && hitStart - last[1] < 0.08) {
              last[1] = Math.max(last[1], hitEnd);
            } else {
              micIntervals.push([hitStart, hitEnd]);
            }
          }
        }
      }

      // Update trails from every frame that arrived since the last drawn frame
      const frameLog = frameLogRef.current;
      frameLogRef.current = {};
      for (const micStr of Object.keys(frameLog)) {
        const micNum = Number(micStr);
        if (!missingMics?.has(micNum) && !trailsRef.current.has(micNum)) {
          trailsRef.current.set(micNum, new PitchTrail());
        }
      }
      // Every trail ages each frame, even when its mic sends nothing.
      for (const [micNum, trail] of trailsRef.current) {
        trail.add(missingMics?.has(micNum) ? [] : (frameLog[micNum] ?? []), posSec);
      }

      // Update particles
      if (isReducedMotion) {
        particlesRef.current = [];
      } else {
        particlesRef.current.forEach((q) => {
          q.x += q.vx * dt;
          q.y += q.vy * dt;
          q.life -= dt;
        });
        particlesRef.current = particlesRef.current.filter((q) => q.life > 0);
      }

      const isMultiPart =
        (song.parts && song.parts.length > 1) || layout.lanes.some((l) => l.partIndex > 0);
      const isByMic = layout.laneMode === 'mic';

      // Draw each lane
      for (const lane of layout.lanes) {
        ctx.save();
        const r = lane.h < 120 ? 20 : 32;
        ctx.beginPath();
        ctx.roundRect(lane.x, lane.y, lane.w, lane.h, r);
        ctx.fillStyle = 'rgba(13,11,20,0.14)';
        ctx.fill();
        ctx.strokeStyle = 'rgba(245,242,250,0.2)';
        ctx.lineWidth = 1;
        ctx.stroke();
        ctx.clip();

        // Now line (ink)
        ctx.fillStyle = 'rgba(245,242,250,0.6)';
        ctx.fillRect(lane.nowX - 1.5, lane.y, 3, lane.h);

        // Find active part and notes
        const part = song.parts[lane.partIndex] || song.parts[0];
        const lines = part?.lines || [];

        // Height window calculation
        updateWindow(lane.partIndex, lines, positionMs, dt, keyShift);
        const centerPitch = partWindowsRef.current.get(lane.partIndex) ?? (58 + keyShift);

        // Draw notes
        for (const line of lines) {
          if (line.end_ms < positionMs - 2000 || line.start_ms > positionMs + 6000) continue;
          for (const note of line.notes) {
            const nStartSec = note.start_ms / 1000;
            const nEndSec = note.end_ms / 1000;
            const nx = lane.nowX + (nStartSec - posSec) * lane.pps;
            const nw = (nEndSec - nStartSec) * lane.pps;
            const nh = Math.min(38, Math.max(30, lane.h * 0.14));
            const effectiveW = Math.max(nh, nw);
            if (nx + effectiveW < lane.x - 20 || nx > lane.x + lane.w + 20) continue;

            const ny = yOf(note.pitch + keyShift, centerPitch, lane.y, lane.h);
            const isGold =
              note.note_type === 'Golden' ||
              note.note_type === 'RapGolden' ||
              (note as any).type === 'G';
            const isFree = note.note_type === 'Freestyle' || (note as any).type === 'F';
            const past = nEndSec < posSec;

            const noteKey = `${lane.partIndex}:${note.start_ms}`;
            const noteHits = hitsRef.current.get(noteKey);
            const anyHit = lane.mics.some(
              (m) => (noteHits?.get(m.micNumber) || []).length > 0
            );

            ctx.save();
            if (lane.kind === 'dim') ctx.globalAlpha = 0.5;

            // Note body
            capsule(ctx, nx, ny, nw, nh);
            ctx.fillStyle = isGold ? 'rgba(70,48,0,0.62)' : 'rgba(13,11,20,0.55)';
            ctx.fill();

            // Multi-band fills
            ctx.save();
            capsule(ctx, nx, ny, nw, nh);
            ctx.clip();
            const bandH = nh / (lane.mics.length || 1);
            lane.mics.forEach((m, row) => {
              const intervals = noteHits?.get(m.micNumber) || [];
              intervals.forEach(([a, b]) => {
                const ax = lane.nowX + (a - posSec) * lane.pps;
                const bx = lane.nowX + (Math.min(b, posSec) - posSec) * lane.pps;
                if (bx > ax) {
                  ctx.fillStyle = resolveColor(m.color);
                  ctx.fillRect(ax, ny - nh / 2 + row * bandH, bx - ax, bandH);
                }
              });
            });
            ctx.restore();

            // Outline
            capsule(ctx, nx, ny, nw, nh);
            ctx.lineWidth = 3;
            ctx.setLineDash(isFree ? [8, 8] : []);
            ctx.strokeStyle = isGold
              ? '#FFC94D'
              : past && !anyHit && !isFree
              ? 'rgba(245,242,250,0.4)'
              : isFree
              ? 'rgba(245,242,250,0.6)'
              : '#F5F2FA';
            ctx.stroke();
            ctx.setLineDash([]);

            // Syllable inside note (dark halo, never shrinks below 20px, overflows cleanly).
            // A held note (`~`) shows no text: the bubble itself says the sound goes on.
            const word = displaySyllable(note.lyric || '').trim();
            if (word) {
              const fontPx = nh >= 36 ? 24 : nh >= 32 ? 22 : 20;
              ctx.textAlign = 'center';
              // Centred on the capital height from the alphabetic baseline: 'middle' centres
              // the font's whole em box, which sat the letters off centre in the bubble.
              ctx.textBaseline = 'alphabetic';
              ctx.font = `800 ${fontPx}px Manrope, sans-serif`;
              const textX = nx + effectiveW / 2;
              const textY = ny + capHeight(ctx, fontPx) / 2;
              ctx.lineJoin = 'round';
              ctx.lineWidth = 4;
              ctx.strokeStyle = 'rgba(13,11,20,0.95)';
              ctx.strokeText(word, textX, textY);
              ctx.fillStyle = '#F5F2FA';
              ctx.fillText(word, textX, textY);
            }

            if (isGold) {
              drawStar(ctx, nx + effectiveW - 2, ny - nh / 2 - 12, 11);
            }

            ctx.restore();
          }
        }

        const activeMics = lane.mics.filter((m) => !missingMics?.has(m.micNumber));

        // Draw trails for lane mics
        if (lane.kind !== 'dim' && activeMics.length > 0) {
          activeMics.forEach((m) => {
            const trail = trailsRef.current.get(m.micNumber);
            if (!trail) return;
            const runs = trail.runs();
            if (runs.length === 0) return;
            const color = resolveColor(m.color);
            const xOff = xOffsetsRef.current.get(m.micNumber) ?? 0;
            const headX = lane.nowX + xOff;
            const frame = frames[m.micNumber];

            // Each run is one path stroked once, faded by a gradient along time, so a
            // semi-transparent line never darkens where pieces overlap.
            const fade = ctx.createLinearGradient(headX - TRAIL_SECONDS * lane.pps, 0, headX, 0);
            fade.addColorStop(0, withAlpha(color, 0));
            fade.addColorStop(1, withAlpha(color, 0.75));
            ctx.lineWidth = lane.h < 200 ? 5 : 7;
            ctx.lineCap = 'round';
            ctx.lineJoin = 'round';
            ctx.strokeStyle = fade;
            runs.forEach((run, i) => {
              const pts = run.map((pt) => ({
                x: headX + (pt.t - posSec) * lane.pps,
                y: yOf(pt.p, centerPitch, lane.y, lane.h),
              }));
              // The newest run ends in the marker while the singer is still voicing.
              if (i === runs.length - 1 && frame?.is_voicing) {
                pts.push({ x: headX, y: yOf(frame.display_pitch, centerPitch, lane.y, lane.h) });
              }
              if (pts.length < 2) return;
              ctx.beginPath();
              traceSmooth(ctx, pts);
              ctx.stroke();
            });
          });
        }

        // Draw particles in this lane
        if (!isReducedMotion) {
          particlesRef.current.forEach((q) => {
            if (q.laneX === lane.x && q.laneY === lane.y) {
              ctx.globalAlpha = q.life / 0.5;
              ctx.fillStyle = q.c;
              ctx.beginPath();
              ctx.arc(q.x, q.y, 3.5, 0, Math.PI * 2);
              ctx.fill();
            }
          });
          ctx.globalAlpha = 1;
        }

        // Draw pointers for lane mics with multi-mic fanning
        if (lane.kind !== 'dim' && activeMics.length > 0) {
          const R = lane.h < 200 ? 13 : lane.h < 320 ? 15 : 18;
          const sorted = [...activeMics].sort((a, b) => {
            const pA = frames[a.micNumber]?.display_pitch ?? 60;
            const pB = frames[b.micNumber]?.display_pitch ?? 60;
            return (
              yOf(pA, centerPitch, lane.y, lane.h) -
              yOf(pB, centerPitch, lane.y, lane.h)
            );
          });

          let cluster = 0;
          let lastY = -999;
          sorted.forEach((m) => {
            const frame = frames[m.micNumber];
            const pitch = frame?.display_pitch ?? 60;
            const y = yOf(pitch, centerPitch, lane.y, lane.h);
            cluster = y - lastY < R * 1.5 ? cluster + 1 : 0;
            lastY = y;
            const want = Math.max(-cluster * R * 1.7, -(lane.nowX - lane.x - R * 2));
            const currentOff = xOffsetsRef.current.get(m.micNumber) ?? 0;
            const nextOff = currentOff + (want - currentOff) * Math.min(1, dt * 10);
            xOffsetsRef.current.set(m.micNumber, nextOff);
          });

          activeMics.forEach((m) => {
            const frame = frames[m.micNumber];
            const pitch = frame?.display_pitch ?? 60;
            const isVoicing = frame?.is_voicing ?? false;
            const isHit = frame?.is_hit ?? false;
            const color = resolveColor(m.color);
            const xOff = xOffsetsRef.current.get(m.micNumber) ?? 0;
            const rawY = yOf(pitch, centerPitch, lane.y, lane.h);
            const py = Math.min(lane.y + lane.h - R - 5, Math.max(lane.y + R + 5, rawY));

            if (!isReducedMotion && isHit) {
              const isGoldUnderNeedle =
                frame?.active_note?.note_type === 'Golden' ||
                frame?.active_note?.note_type === 'RapGolden' ||
                (frame?.active_note as any)?.type === 'G';
              if (Math.random() < (isGoldUnderNeedle ? 0.5 : 0.1)) {
                particlesRef.current.push({
                  laneX: lane.x,
                  laneY: lane.y,
                  c: isGoldUnderNeedle ? '#FFC94D' : '#FFFFFF',
                  x: lane.nowX + xOff + 22,
                  y: py,
                  vx: 30 + Math.random() * 120,
                  vy: (Math.random() - 0.5) * 180,
                  life: 0.5,
                });
              }
            }

            drawPointer(
              ctx,
              lane.nowX + xOff,
              py,
              R,
              color,
              isHit,
              !isVoicing
            );
          });
        }

        // Draw lane label & singer chips (doc-26 §Lanes)
        drawLaneBadge(ctx, lane, isByMic, isMultiPart);

        ctx.restore();
      }

      ctx.restore();

      const elapsed = performance.now() - t0;
      perfSamplesRef.current.push(elapsed);
      if (perfSamplesRef.current.length > 120) {
        perfSamplesRef.current.shift();
      }
      if (typeof window !== 'undefined') {
        (window as any).__highwayLastDrawMs = elapsed;
        (window as any).__highwayDraws = ((window as any).__highwayDraws ?? 0) + 1;
        (window as any).__highwaySamples = perfSamplesRef.current;
      }
    },
    // Position and pitch frames are read inside, so the loop below is started once and never
    // torn down by playback updates (which used to add extra draws outside the display's frames).
    [layout, song, clock, framesRef, frameLogRef, missingMics, keyShift, isReducedMotion]
  );

  // Hidden-window fallback loop: when document.hidden is true, requestAnimationFrame
  // doesn't fire, so fall back to setInterval.
  useEffect(() => {
    let animId: number | null = null;
    let timerId: ReturnType<typeof setInterval> | null = null;
    let lastTime = performance.now();

    const render = () => {
      const now = performance.now();
      const dt = Math.min(0.1, (now - lastTime) / 1000);
      lastTime = now;
      draw(dt);
    };

    const startLoop = () => {
      if (typeof document !== 'undefined' && document.hidden) {
        if (!timerId) {
          timerId = setInterval(render, 33);
        }
      } else {
        if (timerId) {
          clearInterval(timerId);
          timerId = null;
        }
        render();
        animId = requestAnimationFrame(startLoop);
      }
    };

    startLoop();

    const handleVisibility = () => {
      if (document.hidden) {
        if (animId) {
          cancelAnimationFrame(animId);
          animId = null;
        }
        if (!timerId) {
          timerId = setInterval(render, 33);
        }
      } else {
        if (timerId) {
          clearInterval(timerId);
          timerId = null;
        }
        animId = requestAnimationFrame(startLoop);
      }
    };

    document.addEventListener('visibilitychange', handleVisibility);
    return () => {
      if (animId) cancelAnimationFrame(animId);
      if (timerId) clearInterval(timerId);
      document.removeEventListener('visibilitychange', handleVisibility);
    };
  }, [draw]);

  return (
    <canvas
      ref={canvasRef}
      className="absolute inset-0 pointer-events-none z-10"
      style={{
        width: layout.stageWidth,
        height: layout.stageHeight,
      }}
    />
  );
}

