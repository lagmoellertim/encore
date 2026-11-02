import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { useActiveInputType } from '../hooks/useGameInput';
import type { Device } from './lib';

const InputDeviceContext = createContext<Device | null>(null);

const CURSOR_HIDE_MS = 3000;
// Ignore tiny pointer jitter so a resting mouse does not steal the glyphs back from the pad.
const MOUSE_MOVE_THRESHOLD_PX = 6;

/**
 * Tracks the input the player touched last (pad, keyboard or mouse) and hides the cursor
 * CURSOR_HIDE_MS after another device takes over. Every After Hours component that shows a
 * glyph reads this, so a screen inside the provider never has to pass `device` by hand.
 */
export function InputDeviceProvider({ children }: { children: ReactNode }) {
  const gameInput = useActiveInputType();
  const [device, setDevice] = useState<Device>(gameInput === 'gamepad' ? 'pad' : 'key');
  const lastPointer = useRef<{ x: number; y: number } | null>(null);

  // useGameInput owns gamepad polling; mirror its pad/keyboard switches.
  useEffect(() => {
    setDevice(gameInput === 'gamepad' ? 'pad' : 'key');
  }, [gameInput]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      setDevice('key');
    };
    const onPointerMove = (e: PointerEvent) => {
      const prev = lastPointer.current;
      lastPointer.current = { x: e.clientX, y: e.clientY };
      if (!prev) return;
      if (Math.abs(e.clientX - prev.x) + Math.abs(e.clientY - prev.y) >= MOUSE_MOVE_THRESHOLD_PX) setDevice('mouse');
    };
    const onPointerDown = () => setDevice('mouse');
    window.addEventListener('keydown', onKey, { capture: true, passive: true });
    window.addEventListener('pointermove', onPointerMove, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    window.addEventListener('wheel', onPointerDown, { passive: true });
    return () => {
      window.removeEventListener('keydown', onKey, { capture: true });
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('wheel', onPointerDown);
    };
  }, []);

  useEffect(() => {
    if (device === 'mouse') {
      document.body.classList.remove('ah-cursor-hidden');
      return;
    }
    const t = window.setTimeout(() => document.body.classList.add('ah-cursor-hidden'), CURSOR_HIDE_MS);
    return () => window.clearTimeout(t);
  }, [device]);

  return <InputDeviceContext.Provider value={device}>{children}</InputDeviceContext.Provider>;
}

/** The last-used input device. Falls back to 'pad' outside an InputDeviceProvider. */
export function useInputDevice(): Device {
  return useContext(InputDeviceContext) ?? 'pad';
}

/** Resolve an explicit `device` prop against the context. */
export function useDevice(explicit?: Device): Device {
  const ctx = useInputDevice();
  return explicit ?? ctx;
}
