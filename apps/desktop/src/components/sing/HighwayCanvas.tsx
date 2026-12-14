import { useEffect, useRef, useCallback, useMemo } from 'react';
import { PitchTrail, TRAIL_SECONDS, traceSmooth, withAlpha } from './pitchTrail';
import { MarkerHold } from './markerHold';
import { addCredits, noteKey, type NoteFills } from './noteFills';
import type { SingLayout, LaneLayout } from './singLayout';
import type { SingSource } from './singSource';
import type { SingPitchFrame, SingSong } from './singModel';
import { displaySyllable } from './lyricText';
import { finaleGlow } from './finale';
import { MIC_COLORS, emojiArt, isMicColor, micColorName } from '../../design-system/encore';

/*
 * The Sing highway in Encore's language (2026-11-14), with the earlier highway's behaviour, layout and timing. Lanes are warm stage panels without a stroke, notes
 * are dark capsules with an ivory edge, golden notes are Encore yellow, a singer's pitch is a round dot in the
 * mic's colour with an ink ring, and lane labels are Encore pills.
 */

const INK = '#14110F';
const IVORY = '#F4EFE6';
const GOLD = '#FFC23D';
const DISPLAY = "'Bricolage Grotesque Variable', 'Bricolage Grotesque', system-ui, sans-serif";
const BODY = "'Inter Variable', Inter, system-ui, sans-serif";

export interface HighwayCanvasProps {
  layout: SingLayout;
  song: SingSong;
  /** The clock (read once per drawn frame, so notes move at the display's own rate) and the pitch frames. */
  source: SingSource;
  missingMics?: Set<number>;
  keyShift?: number;
  reduceMotion?: boolean;
  /** Counts up when the finale sparkles go off: the lane panel lights up for a moment (finaleGlow). */
  finale?: number;
  /** The light's tint: the singer's colour when one person sings; warm white when absent. */
  finaleColor?: string;
}

/** The fewest semitones a lane shows top to bottom; a part with a wider range shows all of it. */
const WINDOW_SEMITONES = 14;

/** A lane's pitch range: fixed for the whole song (as SingStar keeps it), not moved line by line. */
interface PitchWindow {
  center: number;
  span: number;
}

/** Each part's window from its lowest and highest note over the whole song, with a semitone spare at each end. */
function songWindows(song: SingSong, keyShift: number): Map<number, PitchWindow> {
  const out = new Map<number, PitchWindow>();
  song.parts.forEach((part, i) => {
    let lo = Infinity;
    let hi = -Infinity;
    for (const line of part.lines)
      for (const n of line.notes) {
        if (n.note_type === 'Freestyle') continue;
        lo = Math.min(lo, n.pitch);
        hi = Math.max(hi, n.pitch);
      }
    if (!Number.isFinite(lo)) {
      lo = 58;
      hi = 58;
    }
    out.set(i, { center: (lo + hi) / 2 + keyShift, span: Math.max(WINDOW_SEMITONES, hi - lo + 2) });
  });
  return out;
}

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

const MIC_HEX_COLORS: Record<string, string> = MIC_COLORS;

function resolveColor(c?: string): string {
  if (!c) return MIC_COLORS.grey;
  if (typeof c === 'string' && (c.startsWith('#') || c.startsWith('rgb'))) return c;
  const key = String(c).toLowerCase().replace(/^mic-/, '');
  return MIC_HEX_COLORS[key] || MIC_COLORS.grey;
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

function capsule(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number) {
  ctx.beginPath();
  ctx.roundRect(x, y - h / 2, Math.max(h, w), h, h / 2);
}

function drawStar(ctx: CanvasRenderingContext2D, x: number, y: number, r: number) {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const a = -Math.PI / 2 + (i * Math.PI) / 5;
    const rr = i % 2 ? r * 0.45 : r;
    ctx[i ? 'lineTo' : 'moveTo'](x + Math.cos(a) * rr, y + Math.sin(a) * rr);
  }
  ctx.closePath();
  ctx.fillStyle = GOLD;
  ctx.fill();
  ctx.lineWidth = 2;
  ctx.strokeStyle = INK;
  ctx.stroke();
  ctx.fill();
}

/** A singer's pitch: a round dot in the mic's colour with an ink ring; an ivory halo while on the note. */
const EMOJI_FONT = "'Segoe UI Emoji', 'Apple Color Emoji', 'Noto Color Emoji', sans-serif";
// Colour emoji glyphs are slow to draw: each emoji is drawn once per size into a small canvas, then copied every frame.
const emojiImages = new Map<string, HTMLCanvasElement>();
function emojiImage(emoji: string, px: number): HTMLCanvasElement {
  const key = `${emoji}|${px}`;
  let img = emojiImages.get(key);
  if (!img) {
    const dpr = Math.min(3, Math.max(1, window.devicePixelRatio || 1));
    const size = Math.ceil(px * 1.4);
    img = document.createElement('canvas');
    img.width = Math.ceil(size * dpr);
    img.height = Math.ceil(size * dpr);
    const c = img.getContext('2d')!;
    c.scale(dpr, dpr);
    c.font = `${px}px ${EMOJI_FONT}`;
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    c.fillText(emoji, size / 2, size / 2 + px * 0.06);
    emojiImages.set(key, img);
  }
  return img;
}
// The bundled emoji images (emoji.tsx), loaded on first use; until one has loaded the font draws the emoji.
const artImages = new Map<string, HTMLImageElement>();
function emojiArtImage(emoji: string): HTMLImageElement | null {
  const src = emojiArt(emoji);
  if (!src) return null;
  let img = artImages.get(src);
  if (!img) {
    img = new Image();
    img.decoding = 'async';
    img.src = src;
    artImages.set(src, img);
  }
  return img.complete && img.naturalWidth > 0 ? img : null;
}
/** The emoji centred on (cx, y), about `px` tall. */
function drawEmoji(ctx: CanvasRenderingContext2D, emoji: string, cx: number, y: number, px: number) {
  const art = emojiArtImage(emoji);
  if (art) {
    const side = px * 1.2;
    ctx.drawImage(art, cx - side / 2, y - side / 2, side, side);
    return;
  }
  const img = emojiImage(emoji, Math.round(px));
  const size = Math.ceil(Math.round(px) * 1.4);
  ctx.drawImage(img, cx - size / 2, y - size / 2, size, size);
}

function drawPointer(
  ctx: CanvasRenderingContext2D,
  cx: number,
  y: number,
  R: number,
  color: string,
  lit: boolean,
  idle: boolean,
  emoji?: string
) {
  ctx.save();
  if (lit) {
    ctx.beginPath();
    ctx.arc(cx, y, R + 7, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(244,239,230,0.22)';
    ctx.fill();
  }
  ctx.beginPath();
  ctx.arc(cx, y, R, 0, Math.PI * 2);
  ctx.fillStyle = color;
  ctx.fill();
  if (idle) {
    ctx.fillStyle = 'rgba(20,17,15,0.55)';
    ctx.fill();
  }
  ctx.lineWidth = 4;
  ctx.strokeStyle = INK;
  ctx.stroke();
  if (emoji) {
    // The singer's emoji, so shades of one colour tell apart; faded with the circle while the mic is quiet.
    ctx.save();
    if (idle) ctx.globalAlpha *= 0.55;
    drawEmoji(ctx, emoji, cx, y, R * 1.25);
    ctx.restore();
  }
  if (lit) {
    ctx.beginPath();
    ctx.arc(cx, y, R + 2, 0, Math.PI * 2);
    ctx.lineWidth = 2.5;
    ctx.strokeStyle = IVORY;
    ctx.stroke();
  }
  ctx.restore();
}

function drawLaneBadge(ctx: CanvasRenderingContext2D, lane: LaneLayout, isByMic: boolean, isMultiPart: boolean) {
  // Lanes:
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
  ctx.font = `700 ${fontSize}px ${BODY}`;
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
  if (singer) {
    singerName = singer.name || (isMicColor(singer.color) ? micColorName(singer.color) : 'Guest');
    // The name may run past the now line (narrow split lanes leave little room before it); only long names shorten.
    const maxAvailable = Math.max(160, lane.nowX - lane.x - contentW - padX * 2 - gap - 20);
    let singerW = ctx.measureText(singerName).width;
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
  ctx.fillStyle = 'rgba(33, 29, 26, 0.92)';
  ctx.fill();

  let curX = badgeX + padX;
  const centerY = badgeY + badgeH / 2;

  if (partTag) {
    ctx.textAlign = 'left';
    ctx.fillStyle = '#CFC7BC';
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

      // The singer's emoji inside the chip, else the mic number
      if (m.emoji) {
        drawEmoji(ctx, m.emoji, cx, centerY, chipR * 1.3);
      } else {
        ctx.font = `800 ${chipFontSize}px ${DISPLAY}`;
        ctx.textAlign = 'center';
        ctx.fillStyle = INK;
        ctx.fillText(String(m.micNumber), cx, centerY + 0.5);
      }

      curX += chipR * 2 + 4;
    }
    curX -= 4;
    if (singer) curX += gap;
  }

  if (singer) {
    ctx.font = `600 ${fontSize}px ${BODY}`;
    ctx.textAlign = 'left';
    ctx.fillStyle = IVORY;
    ctx.fillText(singerName, curX, centerY);
  }

  ctx.restore();
}

export function HighwayCanvas({
  layout,
  song,
  source,
  missingMics,
  keyShift = 0,
  reduceMotion,
  finale = 0,
  finaleColor,
}: HighwayCanvasProps) {
  // When the finale last went off (performance.now()), for the lane panel's light.
  const finaleAtRef = useRef<number | null>(null);
  useEffect(() => {
    if (finale > 0) finaleAtRef.current = performance.now();
  }, [finale]);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const prefersReduced =
    typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;
  // The Settings "Reduce motion" comes in as a prop. Without it the system preference decides.
  const isReducedMotion = reduceMotion ?? Boolean(prefersReduced);

  // References for state preserved across frames
  const prevPosMsRef = useRef<number>(source.clock.now());
  const prevKeyShiftRef = useRef<number>(keyShift);
  const hitsRef = useRef<NoteFills>(new Map());
  const trailsRef = useRef<Map<number, PitchTrail>>(new Map());
  const markerHoldRef = useRef(new MarkerHold<SingPitchFrame>());
  // Per mic: how far behind the song clock its readings are (the mic latency scoring corrects for).
  // The marker and trail are drawn that far behind the now-line, where the voice belongs.
  const micLagSecRef = useRef(new Map<number, number>());
  const xOffsetsRef = useRef<Map<number, number>>(new Map());
  const windows = useMemo(() => songWindows(song, keyShift), [song, keyShift]);
  const particlesRef = useRef<Particle[]>([]);

  const yOf = (pitch: number, win: PitchWindow, laneY: number, laneH: number) => {
    const pad = laneH * 0.09 + 8;
    const y = laneY + laneH - pad - ((pitch - (win.center - win.span / 2)) / win.span) * (laneH - pad * 2);
    return Math.min(laneY + laneH - 6, Math.max(laneY + 6, y));
  };

  const draw = useCallback(
    (dt: number) => {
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

      const positionMs = source.clock.now();
      const latestFrames = source.frames.latest();
      const posSec = positionMs / 1000;

      // Reset or trim on seek / key change / restart
      if (prevKeyShiftRef.current !== keyShift) {
        prevKeyShiftRef.current = keyShift;
      }

      if (positionMs < prevPosMsRef.current - 150) {
        // Seek backward / restart count-in. Fills stay: the score keeps what was sung up to the
        // furthest point, and singing it again earns nothing new.
        trailsRef.current.clear();
        markerHoldRef.current.clear();
      } else if (positionMs > prevPosMsRef.current + 500) {
        // Forward jump
        trailsRef.current.clear();
        markerHoldRef.current.clear();
      }

      if (positionMs < 50 && prevPosMsRef.current > 1000) {
        hitsRef.current.clear();
        trailsRef.current.clear();
        markerHoldRef.current.clear();
        particlesRef.current = [];
      }
      prevPosMsRef.current = positionMs;

      // Every frame that arrived since the last drawn frame
      const frameLog = source.frames.drain();

      // Markers: a short pitch dropout keeps the last voiced reading, so the marker does not flicker.
      for (const [micStr, log] of Object.entries(frameLog)) markerHoldRef.current.add(Number(micStr), log);
      const frames: Record<number, SingPitchFrame> = {};
      for (const [micStr, latest] of Object.entries(latestFrames)) {
        const micNum = Number(micStr);
        const shown = markerHoldRef.current.shown(micNum, latest);
        if (shown) frames[micNum] = shown;
        if (latest) micLagSecRef.current.set(micNum, Math.max(0, (latest.song_ms - latest.mic_local_ms) / 1000));
      }

      // Note fills: exactly what the score credited, from every frame, in song time
      for (const [micStr, log] of Object.entries(frameLog)) {
        const micNum = Number(micStr);
        if (!missingMics?.has(micNum)) addCredits(hitsRef.current, micNum, log);
      }

      // Update trails from the same frames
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

      const isMultiPart = (song.parts && song.parts.length > 1) || layout.lanes.some((l) => l.partIndex > 0);
      const isByMic = layout.laneMode === 'mic';

      // Draw each lane
      for (const lane of layout.lanes) {
        ctx.save();
        const r = lane.h < 120 ? 16 : 24;
        ctx.beginPath();
        ctx.roundRect(lane.x, lane.y, lane.w, lane.h, r);
        // A warm stage panel, see-through enough to keep the light (or the video) behind it
        ctx.fillStyle = 'rgba(27,23,20,0.3)';
        ctx.fill();
        // With the finale the panel lights up: a warm light (tinted with the singer's colour), up fast and eased back
        const glow =
          finaleAtRef.current !== null && !isReducedMotion && lane.kind !== 'dim'
            ? finaleGlow(performance.now() - finaleAtRef.current)
            : 0;
        if (glow > 0) {
          ctx.globalAlpha = glow * 0.38;
          ctx.fillStyle = IVORY;
          ctx.fill();
          if (finaleColor) {
            ctx.globalAlpha = glow * 0.22;
            ctx.fillStyle = finaleColor;
            ctx.fill();
          }
          ctx.globalAlpha = 1;
        }
        ctx.clip();

        // Before the now line, what has been sung sits on a slightly deeper ground
        ctx.fillStyle = 'rgba(20,17,15,0.14)';
        ctx.fillRect(lane.x, lane.y, lane.nowX - lane.x, lane.h);

        // Now line (ivory)
        ctx.fillStyle = 'rgba(244,239,230,0.85)';
        ctx.fillRect(lane.nowX - 1.5, lane.y, 3, lane.h);

        // Find active part and notes
        const part = song.parts[lane.partIndex] || song.parts[0];
        const lines = part?.lines || [];

        // Height window calculation
        // The lane's pitch range stays put for the whole song
        const win = windows.get(lane.partIndex) ?? { center: 58 + keyShift, span: WINDOW_SEMITONES };

        // Draw notes
        for (const [lineIndex, line] of lines.entries()) {
          if (line.end_ms < positionMs - 2000 || line.start_ms > positionMs + 6000) continue;
          for (const [noteIndex, note] of line.notes.entries()) {
            const nStartSec = note.start_ms / 1000;
            const nEndSec = note.end_ms / 1000;
            const nx = lane.nowX + (nStartSec - posSec) * lane.pps;
            const nw = (nEndSec - nStartSec) * lane.pps;
            const nh = Math.min(38, Math.max(30, lane.h * 0.14));
            const effectiveW = Math.max(nh, nw);
            if (nx + effectiveW < lane.x - 20 || nx > lane.x + lane.w + 20) continue;

            const ny = yOf(note.pitch + keyShift, win, lane.y, lane.h);
            const legacyType = (note as typeof note & { type?: string }).type;
            const isGold = note.note_type === 'Golden' || note.note_type === 'RapGolden' || legacyType === 'G';
            const isFree = note.note_type === 'Freestyle' || legacyType === 'F';
            const past = nEndSec < posSec;

            const key = noteKey(lane.partIndex, lineIndex, noteIndex);
            const noteHits = hitsRef.current.get(key);
            const anyHit = lane.mics.some((m) => (noteHits?.get(m.micNumber) || []).length > 0);

            ctx.save();
            if (lane.kind === 'dim') ctx.globalAlpha = 0.5;

            // Note body
            capsule(ctx, nx, ny, nw, nh);
            ctx.fillStyle = isGold ? 'rgba(90,64,10,0.7)' : 'rgba(46,41,37,0.92)';
            ctx.fill();

            // Multi-band fills
            ctx.save();
            capsule(ctx, nx, ny, nw, nh);
            ctx.clip();
            const bandH = nh / (lane.mics.length || 1);
            // The note's time spread over its capsule: a short note is drawn wider than it lasts,
            // and a full credit must fill it whole.
            const fillX = (sec: number) => nx + ((sec - nStartSec) / (nEndSec - nStartSec || 1)) * effectiveW;
            lane.mics.forEach((m, row) => {
              const intervals = noteHits?.get(m.micNumber) || [];
              intervals.forEach(([a, b]) => {
                const ax = fillX(a);
                const bx = fillX(Math.min(b, posSec));
                if (bx > ax) {
                  ctx.fillStyle = resolveColor(m.color);
                  ctx.fillRect(ax, ny - nh / 2 + row * bandH, bx - ax, bandH);
                }
              });
            });
            ctx.restore();

            // Outline
            capsule(ctx, nx, ny, nw, nh);
            ctx.lineWidth = 2.5;
            ctx.setLineDash(isFree ? [8, 8] : []);
            ctx.strokeStyle = isGold ? GOLD : past && !anyHit && !isFree ? '#5E5750' : isFree ? '#8C847A' : '#CFC7BC';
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
              ctx.font = `700 ${fontPx}px ${BODY}`;
              const textX = nx + effectiveW / 2;
              const textY = ny + capHeight(ctx, fontPx) / 2;
              ctx.lineJoin = 'round';
              ctx.lineWidth = 4;
              ctx.strokeStyle = 'rgba(20,17,15,0.95)';
              ctx.strokeText(word, textX, textY);
              ctx.fillStyle = IVORY;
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
            const headX = lane.nowX + xOff - (micLagSecRef.current.get(m.micNumber) ?? 0) * lane.pps;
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
                y: yOf(pt.p, win, lane.y, lane.h),
              }));
              // The newest run ends in the marker while the singer is still voicing.
              if (i === runs.length - 1 && frame?.is_voicing) {
                pts.push({ x: headX, y: yOf(frame.display_pitch, win, lane.y, lane.h) });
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
            return yOf(pA, win, lane.y, lane.h) - yOf(pB, win, lane.y, lane.h);
          });

          let cluster = 0;
          let lastY = -999;
          sorted.forEach((m) => {
            const frame = frames[m.micNumber];
            const pitch = frame?.display_pitch ?? 60;
            const y = yOf(pitch, win, lane.y, lane.h);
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
            const markerX = Math.max(
              lane.x + R * 2,
              lane.nowX + xOff - (micLagSecRef.current.get(m.micNumber) ?? 0) * lane.pps
            );
            const rawY = yOf(pitch, win, lane.y, lane.h);
            const py = Math.min(lane.y + lane.h - R - 5, Math.max(lane.y + R + 5, rawY));

            if (!isReducedMotion && isHit) {
              const isGoldUnderNeedle =
                frame?.active_note?.note_type === 'Golden' ||
                frame?.active_note?.note_type === 'RapGolden' ||
                (frame?.active_note as (typeof frame.active_note & { type?: string }) | undefined)?.type === 'G';
              if (Math.random() < (isGoldUnderNeedle ? 0.5 : 0.1)) {
                particlesRef.current.push({
                  laneX: lane.x,
                  laneY: lane.y,
                  c: isGoldUnderNeedle ? GOLD : IVORY,
                  x: markerX + 22,
                  y: py,
                  vx: 30 + Math.random() * 120,
                  vy: (Math.random() - 0.5) * 180,
                  life: 0.5,
                });
              }
            }

            drawPointer(ctx, markerX, py, R, color, isHit, !isVoicing, m.emoji);
          });
        }

        // Draw lane label & singer chips
        drawLaneBadge(ctx, lane, isByMic, isMultiPart);

        ctx.restore();
      }

      ctx.restore();
    },
    // Position and pitch frames are read inside, so the loop below is started once and never
    // torn down by playback updates (which used to add extra draws outside the display's frames).
    [layout, song, source, missingMics, keyShift, isReducedMotion, windows, finaleColor]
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
    <canvas ref={canvasRef} className="encs-highway" style={{ width: layout.stageWidth, height: layout.stageHeight }} />
  );
}
