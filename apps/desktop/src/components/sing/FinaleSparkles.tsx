import { useEffect, useState, type CSSProperties } from 'react';
import { FINALE_SECONDS, spawnFinale, type FinaleLane, type Spark } from './finale';

/** How long the sparkles stay on the page: until the last one is over. */
const SHOWN_MS = FINALE_SECONDS * 1000 + 100;

/**
 * The finale's sparkles over the lanes (finale.ts): a flash, two rings of stars and a scatter of twinkles, about a
 * hundred small elements that each animate once in CSS (only transform and opacity move, so the browser animates them
 * without repainting, with no canvas and no per-frame script) and are removed after FINALE_SECONDS. Each new `burst`
 * (a counter) sets off one.
 */
export function FinaleSparkles({ burst, lanes, colors }: { burst: number; lanes: FinaleLane[]; colors: string[] }) {
  const [sparks, setSparks] = useState<Spark[]>([]);
  useEffect(() => {
    if (burst === 0) return;
    setSparks(spawnFinale(lanes, colors));
    const done = window.setTimeout(() => setSparks([]), SHOWN_MS);
    return () => window.clearTimeout(done);
    // Only a new burst sets sparkles off; the lanes and colours are read as they are then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [burst]);

  if (sparks.length === 0) return null;
  return (
    <div className="encs-finale" aria-hidden="true">
      {sparks.map((s, i) => (
        <span
          key={`${burst}-${i}`}
          className={`encs-spark is-${s.kind}`}
          style={
            {
              left: s.x,
              top: s.y,
              width: s.size,
              height: s.size,
              '--c': s.color,
              '--dx': `${s.dx}px`,
              '--dy': `${s.dy}px`,
              animationDelay: `${s.delay}s`,
              animationDuration: `${s.duration}s`,
            } as CSSProperties
          }
        />
      ))}
    </div>
  );
}
