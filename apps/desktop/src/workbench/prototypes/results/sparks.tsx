import { useCallback, useMemo, useRef } from 'react';
import { useFramePaused } from '../../paused';

/* Gold and white sparks off an element, drawn on a 1920 by 1080 canvas over the stage. */

export interface SparkApi {
  burst(el: Element | null, colors: string[], count: number): void;
  clear(): void;
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  color: string;
  size: number;
  rot: number;
}

const WIDTH = 1920;
const HEIGHT = 1080;

/** The canvas and the burst function for one screen. The loop stops when no sparks are left. */
export function useSparkField() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const particles = useRef<Particle[]>([]);
  const frame = useRef(0);
  // In a canvas frame the sparks stay off: the frame is a still.
  const paused = useFramePaused();

  const draw = useCallback(() => {
    const ctx = canvasRef.current?.getContext('2d');
    if (!ctx) {
      frame.current = 0;
      return;
    }
    ctx.clearRect(0, 0, WIDTH, HEIGHT);
    particles.current = particles.current.filter((p) => p.life > 0);
    for (const p of particles.current) {
      p.x += p.vx;
      p.y += p.vy;
      p.vy += 0.32;
      p.vx *= 0.98;
      p.life -= 0.016;
      p.rot += 0.2;
      ctx.save();
      ctx.globalAlpha = Math.max(0, p.life);
      ctx.fillStyle = p.color;
      ctx.translate(p.x, p.y);
      ctx.rotate(p.rot);
      ctx.fillRect(-p.size / 2, -p.size / 4, p.size, p.size / 2);
      ctx.restore();
    }
    frame.current = particles.current.length ? requestAnimationFrame(draw) : 0;
  }, []);

  const api = useMemo<SparkApi>(
    () => ({
      burst(el, colors, count) {
        const canvas = canvasRef.current;
        if (paused || !el || !canvas) return;
        const cr = canvas.getBoundingClientRect();
        const r = el.getBoundingClientRect();
        const k = cr.width / WIDTH;
        const x = (r.left + r.width / 2 - cr.left) / k;
        const y = (r.top + r.height / 2 - cr.top) / k;
        for (let i = 0; i < count; i++) {
          const angle = Math.random() * Math.PI * 2;
          const v = 4 + Math.random() * 9;
          particles.current.push({
            x,
            y,
            vx: Math.cos(angle) * v,
            vy: Math.sin(angle) * v - 4,
            life: 1,
            color: colors[i % colors.length],
            size: 4 + Math.random() * 6,
            rot: Math.random() * 6,
          });
        }
        if (!frame.current) frame.current = requestAnimationFrame(draw);
      },
      clear() {
        particles.current = [];
      },
    }),
    [draw, paused]
  );

  return { canvasRef, api };
}
