import { useEffect, useRef, useState, useCallback } from 'react';

export type InputType = 'keyboard' | 'gamepad';

export interface GameInputHandlers {
  onNavigate?: (direction: 'up' | 'down' | 'left' | 'right') => void;
  onConfirm?: () => void; // A / Enter / Space
  onCancel?: () => void; // B / Escape
  onActionX?: () => void; // X / Tab / M (toggle multiplayer)
  onActionY?: () => void; // Y / Slash (search)
  onPrevTab?: () => void; // LB / Q / [
  onNextTab?: () => void; // RB / E / ]
  onPageUp?: () => void; // LT / PageUp
  onPageDown?: () => void; // RT / PageDown
  onStart?: () => void; // Start / Menu / F1
  onSelect?: () => void; // Select / View / P
  enabled?: boolean;
}

// Global active input type listener so hints update everywhere
let globalInputType: InputType = 'keyboard';
const inputTypeListeners = new Set<(type: InputType) => void>();

function setGlobalInputType(type: InputType) {
  if (globalInputType !== type) {
    globalInputType = type;
    inputTypeListeners.forEach((fn) => fn(type));
  }
}

export function useActiveInputType(): InputType {
  const [type, setType] = useState<InputType>(globalInputType);

  useEffect(() => {
    inputTypeListeners.add(setType);
    return () => {
      inputTypeListeners.delete(setType);
    };
  }, []);

  return type;
}

interface RepeatState {
  direction: 'up' | 'down' | 'left' | 'right' | null;
  startTime: number;
  lastRepeatTime: number;
}

const INITIAL_REPEAT_DELAY_MS = 320;
const REPEAT_INTERVAL_MS = 110;

export function useGameInput(handlers: GameInputHandlers) {
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;

  const [gamepadConnected, setGamepadConnected] = useState(false);
  const repeatStateRef = useRef<RepeatState>({
    direction: null,
    startTime: 0,
    lastRepeatTime: 0,
  });

  // Track previous button states for discrete triggers (pressed vs held)
  const prevButtonsRef = useRef<{ [btn: number]: boolean }>({});

  // 1. Gamepad Connection Detection
  useEffect(() => {
    const handleConnected = (e: GamepadEvent) => {
      setGamepadConnected(true);
      setGlobalInputType('gamepad');
      console.log('Gamepad connected:', e.gamepad.id);
    };

    const handleDisconnected = () => {
      const gamepads = navigator.getGamepads ? navigator.getGamepads() : [];
      const hasAny = Array.from(gamepads).some((g) => g && g.connected);
      setGamepadConnected(hasAny);
      if (!hasAny) {
        setGlobalInputType('keyboard');
      }
    };

    window.addEventListener('gamepadconnected', handleConnected);
    window.addEventListener('gamepaddisconnected', handleDisconnected);

    // Initial check
    if (navigator.getGamepads) {
      const gps = navigator.getGamepads();
      if (Array.from(gps).some((g) => g && g.connected)) {
        setGamepadConnected(true);
      }
    }

    return () => {
      window.removeEventListener('gamepadconnected', handleConnected);
      window.removeEventListener('gamepaddisconnected', handleDisconnected);
    };
  }, []);

  // 2. Keyboard Event Listener
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      setGlobalInputType('keyboard');

      if (handlersRef.current.enabled === false) return;

      const target = e.target as HTMLElement | null;
      const isInput =
        target &&
        (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);

      // If typing in an input: only capture Escape to blur, or Enter if not handled
      if (isInput) {
        if (e.key === 'Escape') {
          target.blur();
          e.preventDefault();
        }
        return;
      }

      switch (e.key) {
        case 'ArrowUp':
        case 'KeyW':
          handlersRef.current.onNavigate?.('up');
          e.preventDefault();
          break;
        case 'ArrowDown':
        case 'KeyS':
          handlersRef.current.onNavigate?.('down');
          e.preventDefault();
          break;
        case 'ArrowLeft':
        case 'KeyA':
          handlersRef.current.onNavigate?.('left');
          e.preventDefault();
          break;
        case 'ArrowRight':
        case 'KeyD':
          handlersRef.current.onNavigate?.('right');
          e.preventDefault();
          break;
        case 'Enter':
        case 'Space':
          handlersRef.current.onConfirm?.();
          e.preventDefault();
          break;
        case 'Escape':
        case 'Backspace':
          handlersRef.current.onCancel?.();
          e.preventDefault();
          break;
        case 'Tab':
        case 'KeyM':
          handlersRef.current.onActionX?.();
          e.preventDefault();
          break;
        case '/':
        case 'Slash':
        case 'KeyF':
          handlersRef.current.onActionY?.();
          e.preventDefault();
          break;
        case 'KeyQ':
        case '[':
          handlersRef.current.onPrevTab?.();
          e.preventDefault();
          break;
        case 'KeyE':
        case ']':
          handlersRef.current.onNextTab?.();
          e.preventDefault();
          break;
        case 'PageUp':
          handlersRef.current.onPageUp?.();
          e.preventDefault();
          break;
        case 'PageDown':
          handlersRef.current.onPageDown?.();
          e.preventDefault();
          break;
        case 'F1':
          handlersRef.current.onStart?.();
          e.preventDefault();
          break;
        case 'F2':
        case 'KeyP':
          handlersRef.current.onSelect?.();
          e.preventDefault();
          break;
        default:
          break;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, []);

  // 3. Gamepad Polling Animation Loop
  useEffect(() => {
    let animId: number;

    const pollGamepad = (now: number) => {
      if (handlersRef.current.enabled !== false && navigator.getGamepads) {
        const gamepads = navigator.getGamepads();
        const gp = Array.from(gamepads).find((g) => g && g.connected);

        if (gp) {
          const isPressed = (idx: number) => {
            const btn = gp.buttons[idx];
            return typeof btn === 'object' ? btn.pressed : btn === 1.0;
          };

          // Check if any button or axis is active to switch input type
          const anyActive =
            gp.buttons.some((b) => (typeof b === 'object' ? b.pressed : b === 1.0)) ||
            Math.abs(gp.axes[0] || 0) > 0.3 ||
            Math.abs(gp.axes[1] || 0) > 0.3;

          if (anyActive) {
            setGlobalInputType('gamepad');
          }

          // Directional Navigation: D-Pad or Left Stick
          const dpadUp = isPressed(12) || (gp.axes[1] !== undefined && gp.axes[1] < -0.5);
          const dpadDown = isPressed(13) || (gp.axes[1] !== undefined && gp.axes[1] > 0.5);
          const dpadLeft = isPressed(14) || (gp.axes[0] !== undefined && gp.axes[0] < -0.5);
          const dpadRight = isPressed(15) || (gp.axes[0] !== undefined && gp.axes[0] > 0.5);

          let currentDir: 'up' | 'down' | 'left' | 'right' | null = null;
          if (dpadUp) currentDir = 'up';
          else if (dpadDown) currentDir = 'down';
          else if (dpadLeft) currentDir = 'left';
          else if (dpadRight) currentDir = 'right';

          const rep = repeatStateRef.current;
          if (currentDir) {
            if (rep.direction !== currentDir) {
              // Initial press
              handlersRef.current.onNavigate?.(currentDir);
              rep.direction = currentDir;
              rep.startTime = now;
              rep.lastRepeatTime = now;
            } else {
              // Holding direction: check autorepeat timing
              const elapsed = now - rep.startTime;
              if (elapsed > INITIAL_REPEAT_DELAY_MS) {
                if (now - rep.lastRepeatTime > REPEAT_INTERVAL_MS) {
                  handlersRef.current.onNavigate?.(currentDir);
                  rep.lastRepeatTime = now;
                }
              }
            }
          } else {
            rep.direction = null;
          }

          // Discrete Action Buttons (edge-triggered: on press only)
          const prev = prevButtonsRef.current;

          const checkButton = (btnIdx: number, callback?: () => void) => {
            const active = isPressed(btnIdx);
            if (active && !prev[btnIdx]) {
              callback?.();
            }
            prev[btnIdx] = active;
          };

          checkButton(0, handlersRef.current.onConfirm); // A / Cross
          checkButton(1, handlersRef.current.onCancel); // B / Circle
          checkButton(2, handlersRef.current.onActionX); // X / Square
          checkButton(3, handlersRef.current.onActionY); // Y / Triangle
          checkButton(4, handlersRef.current.onPrevTab); // LB / L1
          checkButton(5, handlersRef.current.onNextTab); // RB / R1
          checkButton(6, handlersRef.current.onPageUp); // LT / L2
          checkButton(7, handlersRef.current.onPageDown); // RT / R2
          checkButton(8, handlersRef.current.onSelect); // Select / Share
          checkButton(9, handlersRef.current.onStart); // Start / Menu / Options
        }
      }

      animId = requestAnimationFrame(pollGamepad);
    };

    animId = requestAnimationFrame(pollGamepad);
    return () => {
      cancelAnimationFrame(animId);
    };
  }, []);

  return { gamepadConnected };
}
