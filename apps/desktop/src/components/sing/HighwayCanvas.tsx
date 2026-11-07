import { useEffect, useRef, useCallback } from 'react';
import type { SingLayout } from './singLayout';
import type { ProcessedPitchFrame, Song } from '../../types';
import { micColor, type MicColor } from '../../design-system/lib';

export interface HighwayCanvasProps {
  layout: SingLayout;
  song: Song;
  positionMs: number;
  frames: Record<number, ProcessedPitchFrame>;
  missingMics?: Set<number>;
  keyShift?: number;
}

const WINDOW_SEMITONES = 14;

export function HighwayCanvas({
  layout,
  song,
  positionMs,
  frames,
  missingMics,
  keyShift = 0,
}: HighwayCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const draw = useCallback(
    (_dt: number) => {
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

      const posSec = positionMs / 1000;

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

        // Center calculation for window
        let centerPitch = 60 + keyShift;
        const activeLine = lines.find((l) => positionMs >= l.start_ms && positionMs <= l.end_ms);
        const nextLine = lines.find((l) => l.start_ms > positionMs);
        const targetLine = activeLine || nextLine;
        if (targetLine && targetLine.notes.length > 0) {
          const pitches = targetLine.notes.map((n) => n.pitch + keyShift);
          centerPitch = (Math.min(...pitches) + Math.max(...pitches)) / 2;
        }

        const yOf = (pitch: number) => {
          const pad = lane.h * 0.09 + 8;
          const y =
            lane.y +
            lane.h -
            pad -
            ((pitch - (centerPitch - WINDOW_SEMITONES / 2)) / WINDOW_SEMITONES) *
              (lane.h - pad * 2);
          return Math.min(lane.y + lane.h - 6, Math.max(lane.y + 6, y));
        };

        // Draw notes
        for (const line of lines) {
          if (line.end_ms < positionMs - 2000 || line.start_ms > positionMs + 6000) continue;
          for (const note of line.notes) {
            const nStartSec = note.start_ms / 1000;
            const nEndSec = note.end_ms / 1000;
            const nx = lane.nowX + (nStartSec - posSec) * lane.pps;
            const nw = Math.max(lane.h * 0.14, (nEndSec - nStartSec) * lane.pps);
            if (nx + nw < lane.x - 20 || nx > lane.x + lane.w + 20) continue;

            const nh = Math.min(38, Math.max(30, lane.h * 0.14));
            const ny = yOf(note.pitch + keyShift);
            const isGold = note.note_type === 'Golden' || (note as any).type === 'G';
            const isFree = note.note_type === 'Freestyle' || (note as any).type === 'F';

            ctx.save();
            if (lane.kind === 'dim') ctx.globalAlpha = 0.5;

            // Note body
            ctx.beginPath();
            ctx.roundRect(nx, ny - nh / 2, nw, nh, nh / 2);
            ctx.fillStyle = isGold ? 'rgba(70,48,0,0.62)' : 'rgba(13,11,20,0.55)';
            ctx.fill();

            // Outline
            ctx.lineWidth = 3;
            ctx.setLineDash(isFree ? [8, 8] : []);
            ctx.strokeStyle = isGold ? '#FFC94D' : '#F5F2FA';
            ctx.stroke();
            ctx.setLineDash([]);

            // Syllable inside note
            const text = (note.lyric || '').trim();
            if (text) {
              ctx.textAlign = 'center';
              ctx.textBaseline = 'middle';
              ctx.font = `800 ${nh >= 36 ? 24 : nh >= 32 ? 22 : 20}px Manrope, sans-serif`;
              ctx.lineJoin = 'round';
              ctx.lineWidth = 4;
              ctx.strokeStyle = 'rgba(13,11,20,0.95)';
              ctx.strokeText(text, nx + nw / 2, ny + 1);
              ctx.fillStyle = '#F5F2FA';
              ctx.fillText(text, nx + nw / 2, ny + 1);
            }

            ctx.restore();
          }
        }

        // Draw pointers for lane mics
        const activeMics = lane.mics.filter((m) => !missingMics?.has(m.micNumber));
        if (lane.kind !== 'dim' && activeMics.length > 0) {
          const R = lane.h < 200 ? 13 : lane.h < 320 ? 15 : 18;
          activeMics.forEach((m) => {
            const frame = frames[m.micNumber];
            const pitch = frame?.display_pitch ?? 60;
            const isVoicing = frame?.is_voicing ?? false;
            const isHit = frame?.is_hit ?? false;

            const py = Math.min(lane.y + lane.h - R - 5, Math.max(lane.y + R + 5, yOf(pitch)));
            const color = micColor((m.color as MicColor) || 'cyan');

            // Pointer disc with tip pointing right
            const tipX = lane.nowX + R * 1.55;
            const a = Math.acos(1 / 1.55);

            ctx.save();
            ctx.beginPath();
            ctx.arc(lane.nowX, py, R, a, -a);
            ctx.lineTo(tipX, py);
            ctx.closePath();

            ctx.lineWidth = 7;
            ctx.strokeStyle = 'rgba(13,11,20,0.55)';
            ctx.stroke();

            if (isHit) {
              ctx.shadowColor = '#FFFFFF';
              ctx.shadowBlur = 16;
            }

            ctx.lineWidth = 3.5;
            ctx.strokeStyle = isVoicing ? '#FFFFFF' : '#8A8694';
            ctx.stroke();
            ctx.shadowBlur = 0;

            ctx.fillStyle = color;
            ctx.fill();

            if (!isVoicing) {
              ctx.fillStyle = 'rgba(30,27,38,0.62)';
              ctx.fill();
            }

            ctx.restore();
          });
        }

        ctx.restore();
      }

      ctx.restore();
    },
    [layout, song, positionMs, frames, missingMics, keyShift]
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
