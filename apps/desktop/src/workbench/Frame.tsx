import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { Stage, StageSizeContext } from '../design-system/encore';
import { FocusProvider } from '../focus';

export interface FrameProps {
  children: ReactNode;
  /** Pauses motion inside the frame, as the Reduce motion setting does. */
  reduceMotion?: boolean;
  /** The frame's size in stage pixels. Default 1920×1080; the workbench's window option changes it. */
  width?: number;
  height?: number;
}

/**
 * One configuration of a screen, drawn at 1920×1080 inside its own FocusProvider and scaled
 * to the largest 16:9 box that fits the parent (which must have a size of its own).
 * An InputRouter has to sit above it; the canvas puts a disabled one above each frame.
 */
export function Frame({ children, reduceMotion, width = 1920, height = 1080 }: FrameProps) {
  const W = width;
  const H = height;
  const hostRef = useRef<HTMLDivElement | null>(null);
  const [scale, setScale] = useState(0);

  useLayoutEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    // Layout size, not getBoundingClientRect: a frame inside the canvas sits in a scaled box.
    const fit = () => {
      const width = host.offsetWidth;
      const height = host.offsetHeight;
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
  }, [W, H]);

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
            // clip, not hidden: a focus() or scrollIntoView inside the screen must not scroll the frame box.
            overflow: 'clip',
          }}
        >
          <div style={{ width: W, height: H, transform: `scale(${scale})`, transformOrigin: '0 0', position: 'relative' }}>
            <StageSizeContext.Provider value={{ width: W, height: H }}>
              <FocusProvider>
                <Stage reduceMotion={reduceMotion}>{children}</Stage>
              </FocusProvider>
            </StageSizeContext.Provider>
          </div>
        </div>
      ) : null}
    </div>
  );
}
