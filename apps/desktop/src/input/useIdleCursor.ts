import { useEffect } from 'react';

/**
 * Hides the cursor after `ms` without pointer movement while `active` (the Sing screen, so a still mouse doesn't sit
 * over the lyrics). It comes back on the next move, click or wheel. encore.css hides it under `data-cursor-idle`.
 */
export function useIdleCursor(ms: number, active = true) {
  useEffect(() => {
    if (!active) return;
    const root = document.documentElement;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const wake = () => {
      root.removeAttribute('data-cursor-idle');
      clearTimeout(timer);
      timer = setTimeout(() => root.setAttribute('data-cursor-idle', ''), ms);
    };
    wake();
    const kinds = ['pointermove', 'pointerdown', 'wheel'] as const;
    for (const k of kinds) window.addEventListener(k, wake, { passive: true });
    return () => {
      clearTimeout(timer);
      for (const k of kinds) window.removeEventListener(k, wake);
      root.removeAttribute('data-cursor-idle');
    };
  }, [ms, active]);
}
