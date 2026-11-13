import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { Stage, StageSizeContext } from '../design-system';
import { FocusProvider } from '../focus';

const W = 1920;
const H = 1080;

export interface FrameProps {
  children: ReactNode;
}

/**
 * One configuration of a screen, drawn at 1920×1080 inside its own FocusProvider and scaled
 * to the largest 16:9 box that fits the parent (which must have a size of its own).
 * An InputRouter has to sit above it.
 */
export function Frame({ children }: FrameProps) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [scale, setScale] = useState(0);

  useLayoutEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const fit = () => {
      const { width, height } = host.getBoundingClientRect();
      setScale(width > 0 && height > 0 ? Math.min(width / W, height / H) : 0);
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(host);
    window.addEventListener('resize', fit);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', fit);
    };
  }, []);

  return (
    <div ref={hostRef} style={{ position: 'absolute', inset: 0 }}>
      {scale > 0 ? (
        <div
          data-workbench-frame
          style={{
            position: 'absolute',
            left: '50%',
            top: '50%',
            width: W * scale,
            height: H * scale,
            marginLeft: (-W * scale) / 2,
            marginTop: (-H * scale) / 2,
            overflow: 'hidden',
          }}
        >
          <div style={{ width: W, height: H, transform: `scale(${scale})`, transformOrigin: '0 0', position: 'relative' }}>
            <StageSizeContext.Provider value={{ width: W, height: H }}>
              <FocusProvider>
                <Stage>{children}</Stage>
              </FocusProvider>
            </StageSizeContext.Provider>
          </div>
        </div>
      ) : null}
    </div>
  );
}
