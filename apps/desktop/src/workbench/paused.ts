import { createContext, useContext } from 'react';

/**
 * True inside a canvas frame. A canvas frame is a still that happens to be live DOM, so the timers and
 * animations a screen runs stop there. The canvas provides it; a single frame and the flow never do.
 */
export const FramePausedContext = createContext(false);

export function useFramePaused(): boolean {
  return useContext(FramePausedContext);
}
