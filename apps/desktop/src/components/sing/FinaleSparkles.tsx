import { useEffect, useRef } from 'react';
import { sparkleAlpha, spawnFinale, stepSparkles, type FinaleLane, type Sparkle } from './finale';

/** A four-point star, the classic sparkle: long points up, down and to the sides, a narrow waist between them. */
function drawStar(ctx: CanvasRenderingContext2D, x: number, y: number, r: number) {
  const w = r * 0.22;
  ctx.beginPath();
  ctx.moveTo(x, y - r);
  ctx.quadraticCurveTo(x + w, y - w, x + r, y);
  ctx.quadraticCurveTo(x + w, y + w, x, y + r);
  ctx.quadraticCurveTo(x - w, y + w, x - r, y);
  ctx.quadraticCurveTo(x - w, y - w, x, y - r);
  ctx.fill();
}

/**
 * The finale's sparkles over the lanes (finale.ts). Each new `burst` (a counter) sets off one; the canvas
 * draws only while sparkles are alive, so it costs nothing the rest of the song.
 */
export function FinaleSparkles({
  burst,
  lanes,
  stage,
  colors,
}: {
  burst: number;
  lanes: FinaleLane[];
  stage: { width: number; height: number };
  colors: string[];
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const latest = useRef({ lanes, stage, colors });
  latest.current = { lanes, stage, colors };

  useEffect(() => {
    if (burst === 0) return;
    const cv = canvasRef.current;
    const ctx = cv?.getContext('2d');
    if (!cv || !ctx) return;
    const { lanes: l, stage: st, colors: c } = latest.current;
    const dpr = window.devicePixelRatio || 1;
    cv.width = Math.round(st.width * dpr);
    cv.height = Math.round(st.height * dpr);
    let sparkles: Sparkle[] = spawnFinale(l, st, c);
    let last = performance.now();
    let t = 0;
    let raf = 0;
    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      t += dt;
      sparkles = stepSparkles(sparkles, dt);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, st.width, st.height);
      ctx.globalCompositeOperation = 'lighter';
      for (const s of sparkles) {
        const a = sparkleAlpha(s, t);
        if (a <= 0) continue;
        ctx.globalAlpha = a;
        ctx.fillStyle = s.color;
        ctx.shadowColor = s.color;
        ctx.shadowBlur = s.size * 1.4;
        drawStar(ctx, s.x, s.y, s.size * (0.75 + 0.25 * a));
      }
      ctx.globalAlpha = 1;
      ctx.shadowBlur = 0;
      ctx.globalCompositeOperation = 'source-over';
      if (sparkles.length > 0) raf = requestAnimationFrame(frame);
      else ctx.clearRect(0, 0, st.width, st.height);
    };
    raf = requestAnimationFrame(frame);
    return () => {
      cancelAnimationFrame(raf);
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, cv.width, cv.height);
    };
  }, [burst]);

  return (
    <canvas
      ref={canvasRef}
      className="encs-finale"
      style={{ width: stage.width, height: stage.height }}
      aria-hidden="true"
    />
  );
}
