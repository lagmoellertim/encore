import { useEffect } from 'react';
import { DEV_PAD_EVENT } from '../input';
import type { PadButton, PadFamily, PadInputEvent } from '../ipc/bindings';

/** Standard-mapping button index to the names the Rust pad events use. */
const BUTTONS: Record<number, string> = {
  0: 'south',
  1: 'east',
  2: 'west',
  3: 'north',
  4: 'lb',
  5: 'rb',
  6: 'lt',
  7: 'rt',
  8: 'select',
  9: 'start',
  12: 'dpad_up',
  13: 'dpad_down',
  14: 'dpad_left',
  15: 'dpad_right',
};

function familyOf(id: string): PadFamily {
  const s = id.toLowerCase();
  if (s.includes('054c') || s.includes('playstation') || s.includes('dualsense') || s.includes('dualshock')) return 'playstation';
  if (s.includes('nintendo') || s.includes('057e')) return 'nintendo';
  if (s.includes('xbox') || s.includes('xinput') || s.includes('045e')) return 'xbox';
  return 'generic';
}

/**
 * A browser has no Rust pad events, so this turns the Gamepad API into the same events
 * (sent to the InputRouter as a window event). Tests can send those events themselves.
 */
export function useGamepadBridge() {
  useEffect(() => {
    if (typeof navigator === 'undefined' || !navigator.getGamepads) return;
    const down = new Map<string, boolean>();
    let raf = 0;
    const poll = () => {
      for (const pad of navigator.getGamepads()) {
        if (!pad) continue;
        for (const [index, button] of Object.entries(BUTTONS)) {
          const key = `${pad.index}:${index}`;
          const pressed = !!pad.buttons[Number(index)]?.pressed;
          if (pressed === (down.get(key) ?? false)) continue;
          down.set(key, pressed);
          const detail: PadInputEvent = {
            button: button as PadButton,
            pressed,
            value: pressed ? 1 : 0,
            family: familyOf(pad.id),
          };
          window.dispatchEvent(new CustomEvent(DEV_PAD_EVENT, { detail }));
        }
      }
      raf = requestAnimationFrame(poll);
    };
    raf = requestAnimationFrame(poll);
    return () => cancelAnimationFrame(raf);
  }, []);
}
