import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { commands, events } from '../ipc';
import type { PadInputEvent } from '../ipc/bindings';
import { gameSound } from '../audio/gameAudio';
import { InputRouterContext } from './context';
import type {
  Action,
  ActionHandler,
  ActionOptions,
  ConfirmButtonSetting,
  Device,
  GlyphDevice,
  Direction,
  PadFamily,
} from './types';

const INITIAL_REPEAT_DELAY_MS = 320;
const REPEAT_INTERVAL_MS = 110;
const MOUSE_MOVE_THRESHOLD_PX = 6;
/** Window event (DEV builds only) that carries a PadInputEvent as `detail`. */
export const DEV_PAD_EVENT = 'encore:pad-input';
type PadInputPayload = PadInputEvent;

interface RegisteredAction {
  handler: ActionHandler;
  scope: string;
  enabled: boolean;
  suppressSound: boolean;
}

export interface InputRouterProps {
  children: ReactNode;
  confirmButtonSetting?: ConfirmButtonSetting;
  /**
   * When false the router ignores keys, pad and pointer events and focusables ignore hover and click,
   * so a frame that is shown but not played can't steal input. Default true.
   */
  enabled?: boolean;
  /**
   * For previews: shows this device's glyphs whatever input arrives. Input still works; the app
   * itself never sets it.
   */
  forceGlyphDevice?: GlyphDevice;
  /** For previews: shows this pad family's glyphs whatever pad arrives. See forceGlyphDevice. */
  forcePadFamily?: PadFamily;
  /**
   * For previews: reports the device as this one for everything, layout and glyphs, whatever arrives, so a
   * screen lays itself out as with a controller. Input still works, keys included, and a real pad still acts.
   * The app itself never sets it.
   */
  forceDevice?: 'pad';
}

function playUiSound(kind: 'navigate' | 'confirm' | 'cancel' | 'tab') {
  if (isTauri()) {
    commands.uiSound(kind).catch(() => {});
  } else {
    switch (kind) {
      case 'navigate':
        gameSound.playNavigate();
        break;
      case 'confirm':
        gameSound.playConfirm();
        break;
      case 'cancel':
        gameSound.playCancel();
        break;
      case 'tab':
        gameSound.playTabSwitch();
        break;
    }
  }
}

// The mouse is back after the keyboard or a pad: the item under the pointer gets the hover it missed while hover was
// held back, so it takes the focus straight away. A mouseover with no relatedTarget reads to React as the pointer
// coming in from outside, so onMouseEnter and onPointerEnter fire on the item (and its parents).
const hoverUnderPointer = (x: number, y: number) => {
  const el = document.elementFromPoint(x, y);
  if (!el) return;
  const init = { bubbles: true, cancelable: true, clientX: x, clientY: y, relatedTarget: null };
  el.dispatchEvent(new PointerEvent('pointerover', { ...init, pointerType: 'mouse', isPrimary: true }));
  el.dispatchEvent(new MouseEvent('mouseover', init));
};

export function InputRouter({
  children,
  confirmButtonSetting = 'auto',
  enabled = true,
  forceGlyphDevice,
  forcePadFamily,
  forceDevice,
}: InputRouterProps) {
  const enabledRef = useRef(enabled);
  enabledRef.current = enabled;
  const [realDevice, setDevice] = useState<Device>('key');
  const device: Device = forceDevice ?? realDevice;
  // The device as of the last event, ahead of the render: the hover gate below reads it, so the event that brings
  // the mouse back (a click, the first move past the threshold) already counts as the mouse's.
  const liveDeviceRef = useRef<Device>(device);
  const switchDevice = useCallback(
    (next: Device) => {
      liveDeviceRef.current = forceDevice ?? next;
      setDevice(next);
    },
    [forceDevice]
  );
  const glyphDeviceRef = useRef<GlyphDevice>('key');
  if (device !== 'mouse') glyphDeviceRef.current = device;
  const [padFamily, setPadFamily] = useState<PadFamily>('generic');
  const [gamepadConnected, setGamepadConnected] = useState<boolean>(false);
  const [scopeStack, setScopeStack] = useState<string[]>(['screen']);

  const actionsRegistryRef = useRef<Map<Action, Set<RegisteredAction>>>(new Map());
  const scopeStackRef = useRef<string[]>(['screen']);
  scopeStackRef.current = scopeStack;

  const padFamilyRef = useRef<PadFamily>('generic');
  padFamilyRef.current = padFamily;

  const confirmSettingRef = useRef<ConfirmButtonSetting>('auto');
  confirmSettingRef.current = confirmButtonSetting;

  // Active held direction repeat state
  const activeDirectionRef = useRef<Direction | null>(null);
  const repeatTimeoutRef = useRef<NodeJS.Timeout | null>(null);
  const repeatIntervalRef = useRef<NodeJS.Timeout | null>(null);

  const lastPointerRef = useRef<{ x: number; y: number } | null>(null);

  useEffect(() => {
    if (!enabled) return;
    document.documentElement.setAttribute('data-input-device', device);
  }, [device, enabled]);

  // Scope Stack Management
  const pushScope = useCallback((scope: string) => {
    setScopeStack((prev) => {
      if (prev[prev.length - 1] === scope) return prev;
      return [...prev, scope];
    });
  }, []);

  const popScope = useCallback((scope: string) => {
    setScopeStack((prev) => {
      if (prev.length <= 1) return prev;
      const idx = prev.lastIndexOf(scope);
      if (idx === -1) return prev;
      const next = [...prev];
      next.splice(idx, 1);
      return next.length > 0 ? next : ['screen'];
    });
  }, []);

  // Action Registration
  const registerAction = useCallback((action: Action, handler: ActionHandler, options?: ActionOptions) => {
    const entry: RegisteredAction = {
      handler,
      scope: options?.scope ?? 'screen',
      enabled: options?.enabled !== false,
      suppressSound: options?.suppressSound ?? false,
    };

    let set = actionsRegistryRef.current.get(action);
    if (!set) {
      set = new Set();
      actionsRegistryRef.current.set(action, set);
    }
    set.add(entry);

    return () => {
      const currentSet = actionsRegistryRef.current.get(action);
      if (currentSet) {
        currentSet.delete(entry);
        if (currentSet.size === 0) {
          actionsRegistryRef.current.delete(action);
        }
      }
    };
  }, []);

  // Triggering Actions (Only top scope receives actions)
  const triggerAction = useCallback((action: Action, arg?: unknown): boolean => {
    const stack = scopeStackRef.current;
    const topScope = stack[stack.length - 1] || 'screen';

    const set = actionsRegistryRef.current.get(action);
    if (!set || set.size === 0) return false;

    const matchingHandlers: RegisteredAction[] = [];
    for (const entry of set) {
      if (entry.scope === topScope && entry.enabled) {
        matchingHandlers.push(entry);
      }
    }

    if (matchingHandlers.length === 0) {
      return false;
    }

    // Trigger matching handlers
    let soundSuppressed = false;
    for (const entry of matchingHandlers) {
      if (entry.suppressSound) soundSuppressed = true;
      try {
        (entry.handler as (arg?: unknown) => void)(arg);
      } catch (err) {
        console.error(`Error executing action handler for '${action}':`, err);
      }
    }

    // Play standard UI sound unless suppressed
    if (!soundSuppressed) {
      switch (action) {
        case 'move':
          playUiSound('navigate');
          break;
        case 'confirm':
          playUiSound('confirm');
          break;
        case 'back':
          playUiSound('cancel');
          break;
        case 'prev':
        case 'next':
          playUiSound('tab');
          break;
        default:
          break;
      }
    }

    return true;
  }, []);

  // Direction Repeat Management
  const stopRepeat = useCallback((dir?: Direction) => {
    if (dir && activeDirectionRef.current !== dir) return;
    activeDirectionRef.current = null;
    if (repeatTimeoutRef.current) {
      clearTimeout(repeatTimeoutRef.current);
      repeatTimeoutRef.current = null;
    }
    if (repeatIntervalRef.current) {
      clearInterval(repeatIntervalRef.current);
      repeatIntervalRef.current = null;
    }
  }, []);

  const startRepeat = useCallback(
    (dir: Direction) => {
      if (activeDirectionRef.current === dir) return;
      stopRepeat();

      activeDirectionRef.current = dir;
      triggerAction('move', dir);

      repeatTimeoutRef.current = setTimeout(() => {
        repeatIntervalRef.current = setInterval(() => {
          if (activeDirectionRef.current === dir) {
            triggerAction('move', dir);
          } else {
            stopRepeat();
          }
        }, REPEAT_INTERVAL_MS);
      }, INITIAL_REPEAT_DELAY_MS);
    },
    [triggerAction, stopRepeat]
  );

  // Mouse Movement & Interaction Listeners
  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      if (!enabledRef.current) return;
      const prev = lastPointerRef.current;
      lastPointerRef.current = { x: e.clientX, y: e.clientY };
      if (!prev) return;
      if (Math.abs(e.clientX - prev.x) + Math.abs(e.clientY - prev.y) >= MOUSE_MOVE_THRESHOLD_PX) {
        const wasMouse = liveDeviceRef.current === 'mouse';
        switchDevice('mouse');
        if (!wasMouse) hoverUnderPointer(e.clientX, e.clientY);
      }
    };

    const onPointerDown = () => {
      if (enabledRef.current) switchDevice('mouse');
    };
    const onWheel = () => {
      if (enabledRef.current) switchDevice('mouse');
    };

    window.addEventListener('pointermove', onPointerMove, { passive: true });
    window.addEventListener('pointerdown', onPointerDown, { passive: true });
    window.addEventListener('wheel', onWheel, { passive: true });

    return () => {
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('wheel', onWheel);
    };
  }, [switchDevice]);

  // While the keyboard or a pad is in use the cursor is hidden (encore.css), and hover does nothing: covers and rows
  // sliding under a still pointer (the list scrolling) mustn't take the focus. The hover events stop at the window,
  // before React's root sees them; clicks and the wheel pass. When the mouse moves again, hoverUnderPointer hands the
  // item under it its hover at once.
  useEffect(() => {
    if (!enabled) return;
    const gate = (e: Event) => {
      if (liveDeviceRef.current !== 'mouse') e.stopPropagation();
    };
    const kinds = [
      'mouseover',
      'mouseout',
      'mouseenter',
      'mouseleave',
      'pointerover',
      'pointerout',
      'pointerenter',
      'pointerleave',
      'mousemove',
    ];
    for (const k of kinds) window.addEventListener(k, gate, { capture: true });
    return () => {
      for (const k of kinds) window.removeEventListener(k, gate, { capture: true });
    };
  }, [enabled]);

  // Rust Gamepad Events (pad_input and pad_devices)
  useEffect(() => {
    let unlistenDevices: (() => void) | undefined;
    let unlistenInput: (() => void) | undefined;

    events.padDevices
      .listen((e) => {
        if (!enabledRef.current) return;
        const connected = e.payload.connected || [];
        const hasAny = connected.length > 0;
        setGamepadConnected(hasAny);
        if (hasAny) {
          const first = connected[0];
          setPadFamily(first.family);
          switchDevice('pad');
        }
      })
      .then((unlisten) => {
        unlistenDevices = unlisten;
      })
      .catch((err) => {
        console.warn('Failed to listen to pad_devices event:', err);
      });

    const onPadInput = (payload: PadInputPayload) => {
      if (!enabledRef.current) return;
      const { button, pressed, value, family: padFamilyOfInput } = payload;
      switchDevice('pad');
      // Set the ref too: the confirm check below must see this pad, not wait for a render.
      padFamilyRef.current = padFamilyOfInput;
      setPadFamily(padFamilyOfInput);
      setGamepadConnected(true);

      // Direction buttons / stick edges
      if (button === 'up' || button === 'dpad_up') {
        if (pressed) startRepeat('up');
        else stopRepeat('up');
        return;
      }
      if (button === 'down' || button === 'dpad_down') {
        if (pressed) startRepeat('down');
        else stopRepeat('down');
        return;
      }
      if (button === 'left' || button === 'dpad_left') {
        if (pressed) startRepeat('left');
        else stopRepeat('left');
        return;
      }
      if (button === 'right' || button === 'dpad_right') {
        if (pressed) startRepeat('right');
        else stopRepeat('right');
        return;
      }

      // Discrete buttons act on press only
      if (!pressed) return;

      // Confirm button position check
      const setting = confirmSettingRef.current;
      const family = padFamilyRef.current;
      const confirmOnBottom = setting === 'bottom' ? true : setting === 'right' ? false : family !== 'nintendo';

      switch (button) {
        case 'south':
        case 'bottom':
        case 'a':
          triggerAction(confirmOnBottom ? 'confirm' : 'back');
          break;

        case 'east':
        case 'right_face':
        case 'b':
          triggerAction(confirmOnBottom ? 'back' : 'confirm');
          break;

        case 'west':
        case 'left_face':
        case 'x':
          triggerAction('secondary');
          break;

        case 'north':
        case 'top_face':
        case 'y':
          triggerAction('search');
          break;

        case 'lb':
        case 'l1':
          triggerAction('prev');
          break;

        case 'rb':
        case 'r1':
          triggerAction('next');
          break;

        case 'lt':
        case 'l2':
          triggerAction('jumpPrev');
          break;

        case 'rt':
        case 'r2':
          triggerAction('jumpNext');
          break;

        case 'view':
        case 'select':
        case 'share':
        case 'options':
          triggerAction('options');
          break;

        case 'menu':
        case 'start':
          triggerAction('menu');
          break;

        case 'r_stick_up':
          triggerAction('scroll', -Math.max(1, Math.round((value || 1) * 3)));
          break;

        case 'r_stick_down':
          triggerAction('scroll', Math.max(1, Math.round((value || 1) * 3)));
          break;

        default:
          break;
      }
    };

    events.padInput
      .listen((e) => onPadInput(e.payload))
      .then((unlisten) => {
        unlistenInput = unlisten;
      })
      .catch((err) => {
        console.warn('Failed to listen to pad_input event:', err);
      });

    // Dev only: a browser has no Rust pad events, so previews and tests send them as a window event.
    const onWindowPad = (e: Event) => onPadInput((e as CustomEvent<PadInputPayload>).detail);
    if (import.meta.env.DEV) window.addEventListener(DEV_PAD_EVENT, onWindowPad);

    return () => {
      unlistenDevices?.();
      unlistenInput?.();
      if (import.meta.env.DEV) window.removeEventListener(DEV_PAD_EVENT, onWindowPad);
    };
  }, [triggerAction, startRepeat, stopRepeat, switchDevice]);

  // Keyboard Event Listeners
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (!enabledRef.current) return;
      switchDevice('key');

      // 1. Modifier Combinations Guard
      if (e.metaKey || e.ctrlKey || e.altKey) {
        if ((e.metaKey || e.ctrlKey) && (e.key === 'f' || e.key === 'F')) {
          e.preventDefault();
          triggerAction('search');
        }
        return;
      }

      // 2. Focused Text Field Guard
      const target = e.target as HTMLElement | null;
      const isInput =
        target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);

      if (isInput) {
        if (e.key === 'Escape') {
          target.blur();
          e.preventDefault();
          triggerAction('back');
          return;
        }
        if (e.key === 'Enter') {
          e.preventDefault();
          triggerAction('confirm');
          return;
        }
        if (e.key === 'ArrowUp') {
          e.preventDefault();
          startRepeat('up');
          return;
        }
        if (e.key === 'ArrowDown') {
          e.preventDefault();
          startRepeat('down');
          return;
        }
        if (e.key === 'Tab') {
          return;
        }

        // All printable characters, Backspace, Delete, Left, Right, Home, End
        // go directly to the text field without interception.
        return;
      }

      // 3. Global Navigation & Actions Outside Text Field
      switch (e.key) {
        case 'ArrowUp':
          e.preventDefault();
          startRepeat('up');
          break;

        case 'ArrowDown':
          e.preventDefault();
          startRepeat('down');
          break;

        case 'ArrowLeft':
          e.preventDefault();
          startRepeat('left');
          break;

        case 'ArrowRight':
          e.preventDefault();
          startRepeat('right');
          break;

        case 'Enter':
        case ' ':
        case 'Space':
          e.preventDefault();
          triggerAction('confirm');
          break;

        case 'Escape':
        case 'Backspace':
          e.preventDefault();
          triggerAction('back');
          break;

        case 'f':
        case 'F':
          e.preventDefault();
          triggerAction('secondary');
          break;

        case 'r':
        case 'R':
          e.preventDefault();
          triggerAction('random');
          break;

        case 'Tab':
          e.preventDefault();
          break;

        case '/':
        case 'Slash':
        case 'y':
        case 'Y':
        case 'Delete':
          e.preventDefault();
          triggerAction('search');
          break;

        case 'q':
        case 'Q':
        case '[':
        case 'BracketLeft':
          e.preventDefault();
          triggerAction('prev');
          break;

        case 'e':
        case 'E':
        case ']':
        case 'BracketRight':
          e.preventDefault();
          triggerAction('next');
          break;

        case 'PageUp':
        case '1':
        case 'Digit1':
        case '-':
        case 'Minus':
          e.preventDefault();
          triggerAction('jumpPrev');
          break;

        case 'PageDown':
        case '2':
        case 'Digit2':
        case '=':
        case 'Equal':
          e.preventDefault();
          triggerAction('jumpNext');
          break;

        case 'Home':
          e.preventDefault();
          triggerAction('scroll', -10);
          break;

        case 'End':
          e.preventDefault();
          triggerAction('scroll', 10);
          break;

        case 's':
        case 'S':
        case 'F2':
        case '`':
        case 'Backquote':
          e.preventDefault();
          triggerAction('options');
          break;

        case 'm':
        case 'M':
        case 'F1':
          e.preventDefault();
          triggerAction('menu');
          break;

        case 'p':
        case 'P':
          e.preventDefault();
          triggerAction('pause');
          break;

        default:
          break;
      }
    };

    const handleKeyUp = (e: KeyboardEvent) => {
      switch (e.key) {
        case 'ArrowUp':
          stopRepeat('up');
          break;
        case 'ArrowDown':
          stopRepeat('down');
          break;
        case 'ArrowLeft':
          stopRepeat('left');
          break;
        case 'ArrowRight':
          stopRepeat('right');
          break;
        default:
          break;
      }
    };

    // The keyup of a held arrow can be lost, e.g. while macOS animates into or out of fullscreen.
    // Without it the repeat runs forever, so stop it whenever the window stops getting keys.
    const handleFocusLoss = () => stopRepeat();
    const handleVisibility = () => {
      if (document.hidden) stopRepeat();
    };

    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('keyup', handleKeyUp);
    window.addEventListener('blur', handleFocusLoss);
    document.addEventListener('visibilitychange', handleVisibility);

    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('keyup', handleKeyUp);
      window.removeEventListener('blur', handleFocusLoss);
      document.removeEventListener('visibilitychange', handleVisibility);
    };
  }, [triggerAction, startRepeat, stopRepeat, switchDevice]);

  const contextValue = {
    enabled,
    device,
    glyphDevice: forceGlyphDevice ?? forceDevice ?? glyphDeviceRef.current,
    padFamily: forcePadFamily ?? padFamily,
    gamepadConnected,
    scopeStack,
    pushScope,
    popScope,
    registerAction,
    triggerAction,
  };

  useEffect(() => {
    if (enabled) window.__inputRouter = contextValue;
  }, [contextValue, enabled]);

  return <InputRouterContext.Provider value={contextValue}>{children}</InputRouterContext.Provider>;
}
