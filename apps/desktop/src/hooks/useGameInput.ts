import { useEffect, useRef, useState, useCallback } from 'react';
import { gameSound } from '../audio/gameAudio';
import { events } from '../ipc';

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
  suppressSound?: boolean;
}

// Global active input type listener so hints update everywhere
let globalInputType: InputType = 'keyboard';
const inputTypeListeners = new Set<(type: InputType) => void>();

function setGlobalInputType(type: InputType) {
  if (globalInputType !== type) {
    globalInputType = type;
    inputTypeListeners.forEach((fn) => fn(type));
  }
  if (typeof document !== 'undefined') {
    if (type === 'gamepad') {
      document.body.classList.add('cursor-none');
    } else {
      document.body.classList.remove('cursor-none');
    }
  }
}

// Ensure moving mouse restores cursor
if (typeof window !== 'undefined') {
  window.addEventListener('mousemove', () => {
    document.body.classList.remove('cursor-none');
  }, { passive: true });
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
    let unlistenPadInput: (() => void) | undefined;
    let unlistenPadDevices: (() => void) | undefined;

    events.padDevices
      .listen((e) => {
        const hasAny = e.payload.connected && e.payload.connected.length > 0;
        setGamepadConnected(hasAny);
        if (hasAny) {
          setGlobalInputType('gamepad');
        }
      })
      .then((unlisten) => {
        unlistenPadDevices = unlisten;
      })
      .catch((err) => {
        console.warn('Failed to listen to padDevices event:', err);
      });

    events.padInput
      .listen((e) => {
        const { button, pressed } = e.payload;
        setGlobalInputType('gamepad');
        setGamepadConnected(true);

        if (handlersRef.current.enabled === false) return;
        if (!pressed) return; // edge triggered on press

        const h = handlersRef.current;
        switch (button) {
          case 'south':
          case 'bottom':
          case 'a':
            if (h.onConfirm) {
              if (!h.suppressSound) gameSound.playConfirm();
              h.onConfirm();
            }
            break;

          case 'east':
          case 'right_face':
          case 'b':
            if (h.onCancel) {
              if (!h.suppressSound) gameSound.playCancel();
              h.onCancel();
            }
            break;

          case 'west':
          case 'left_face':
          case 'x':
            if (h.onActionX) {
              h.onActionX();
            }
            break;

          case 'north':
          case 'top_face':
          case 'y':
            if (h.onActionY) {
              h.onActionY();
            }
            break;

          case 'lb':
          case 'l1':
            if (h.onPrevTab) {
              if (!h.suppressSound) gameSound.playTabSwitch();
              h.onPrevTab();
            }
            break;

          case 'rb':
          case 'r1':
            if (h.onNextTab) {
              if (!h.suppressSound) gameSound.playTabSwitch();
              h.onNextTab();
            }
            break;

          case 'lt':
          case 'l2':
            if (h.onPageUp) {
              if (!h.suppressSound) gameSound.playTabSwitch();
              h.onPageUp();
            }
            break;

          case 'rt':
          case 'r2':
            if (h.onPageDown) {
              if (!h.suppressSound) gameSound.playTabSwitch();
              h.onPageDown();
            }
            break;

          case 'view':
          case 'select':
          case 'share':
          case 'options':
            if (h.onSelect) {
              h.onSelect();
            }
            break;

          case 'menu':
          case 'start':
            if (h.onStart) {
              h.onStart();
            }
            break;

          case 'up':
          case 'dpad_up':
            if (h.onNavigate) {
              if (!h.suppressSound) gameSound.playNavigate();
              h.onNavigate('up');
            }
            break;

          case 'down':
          case 'dpad_down':
            if (h.onNavigate) {
              if (!h.suppressSound) gameSound.playNavigate();
              h.onNavigate('down');
            }
            break;

          case 'left':
          case 'dpad_left':
            if (h.onNavigate) {
              if (!h.suppressSound) gameSound.playNavigate();
              h.onNavigate('left');
            }
            break;

          case 'right':
          case 'dpad_right':
            if (h.onNavigate) {
              if (!h.suppressSound) gameSound.playNavigate();
              h.onNavigate('right');
            }
            break;

          default:
            break;
        }
      })
      .then((unlisten) => {
        unlistenPadInput = unlisten;
      })
      .catch((err) => {
        console.warn('Failed to listen to padInput event:', err);
      });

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
      unlistenPadInput?.();
      unlistenPadDevices?.();
      window.removeEventListener('gamepadconnected', handleConnected);
      window.removeEventListener('gamepaddisconnected', handleDisconnected);
    };
  }, []);

  // 2. Keyboard Event Listener
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      setGlobalInputType('keyboard');

      if (handlersRef.current.enabled === false) return;

      // 1. NEVER intercept OS or browser modifier key combinations!
      // (Cmd+Q, Cmd+W, Ctrl+Q, Ctrl+W, Cmd+R, Cmd+Shift+R, Alt+F4, etc.)
      if (e.metaKey || e.ctrlKey || e.altKey) {
        return;
      }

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

      const h = handlersRef.current;

      switch (e.key) {
        case 'ArrowUp':
        case 'w':
        case 'W':
        case 'KeyW':
          if (h.onNavigate) {
            if (!h.suppressSound) gameSound.playNavigate();
            h.onNavigate('up');
            e.preventDefault();
          }
          break;

        case 'ArrowDown':
        case 's':
        case 'S':
        case 'KeyS':
          if (h.onNavigate) {
            if (!h.suppressSound) gameSound.playNavigate();
            h.onNavigate('down');
            e.preventDefault();
          }
          break;

        case 'ArrowLeft':
        case 'a':
        case 'A':
        case 'KeyA':
          if (h.onNavigate) {
            if (!h.suppressSound) gameSound.playNavigate();
            h.onNavigate('left');
            e.preventDefault();
          }
          break;

        case 'ArrowRight':
        case 'd':
        case 'D':
        case 'KeyD':
          if (h.onNavigate) {
            if (!h.suppressSound) gameSound.playNavigate();
            h.onNavigate('right');
            e.preventDefault();
          }
          break;

        case 'Enter':
        case ' ':
        case 'Space':
          if (h.onConfirm) {
            if (!h.suppressSound) gameSound.playConfirm();
            h.onConfirm();
            e.preventDefault();
          }
          break;

        case 'Escape':
        case 'Backspace':
          if (h.onCancel) {
            if (!h.suppressSound) gameSound.playCancel();
            h.onCancel();
            e.preventDefault();
          }
          break;

        // Action X: Shuffle / Surprise Me ('r'/'R'), Mode Toggle ('m'/'M'), 'Tab', 'x'/'X'
        case 'r':
        case 'R':
        case 'KeyR':
        case 'x':
        case 'X':
        case 'KeyX':
        case 'Tab':
        case 'm':
        case 'M':
        case 'KeyM':
          if (h.onActionX) {
            h.onActionX();
            e.preventDefault();
          }
          break;

        // Action Y: Search ('/'), Find ('f'/'F'), Game Y ('y'/'Y')
        case '/':
        case 'Slash':
        case 'f':
        case 'F':
        case 'KeyF':
        case 'y':
        case 'Y':
        case 'KeyY':
          if (h.onActionY) {
            h.onActionY();
            e.preventDefault();
          }
          break;

        // Previous Tab / Primary Sort Left (L1 / 'q' / '[')
        case 'q':
        case 'Q':
        case 'KeyQ':
        case '[':
        case 'BracketLeft':
          if (h.onPrevTab) {
            if (!h.suppressSound) gameSound.playTabSwitch();
            h.onPrevTab();
            e.preventDefault();
          }
          break;

        // Next Tab / Primary Sort Right (R1 / 'e' / ']')
        case 'e':
        case 'E':
        case 'KeyE':
        case ']':
        case 'BracketRight':
          if (h.onNextTab) {
            if (!h.suppressSound) gameSound.playTabSwitch();
            h.onNextTab();
            e.preventDefault();
          }
          break;

        // Sub-Playlist Prev (L2 / '1' / PageUp / '-')
        case '1':
        case 'Digit1':
        case 'PageUp':
        case '-':
        case 'Minus':
          if (h.onPageUp) {
            if (!h.suppressSound) gameSound.playTabSwitch();
            h.onPageUp();
            e.preventDefault();
          }
          break;

        // Sub-Playlist Next (R2 / '2' / PageDown / '=')
        case '2':
        case 'Digit2':
        case 'PageDown':
        case '=':
        case 'Equal':
          if (h.onPageDown) {
            if (!h.suppressSound) gameSound.playTabSwitch();
            h.onPageDown();
            e.preventDefault();
          }
          break;

        // Settings / Start (Start / 'F1' / 'p')
        case 'F1':
        case 'p':
        case 'P':
        case 'KeyP':
          if (h.onStart) {
            h.onStart();
            e.preventDefault();
          }
          break;

        // Select / View ('F2' / '`')
        case 'F2':
        case '`':
        case 'Backquote':
          if (h.onSelect) {
            h.onSelect();
            e.preventDefault();
          }
          break;

        default:
          break;
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    const handleMouseDown = () => {
      setGlobalInputType('keyboard');
    };
    window.addEventListener('mousedown', handleMouseDown);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('mousedown', handleMouseDown);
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
              if (!handlersRef.current.suppressSound) gameSound.playNavigate();
              handlersRef.current.onNavigate?.(currentDir);
              rep.direction = currentDir;
              rep.startTime = now;
              rep.lastRepeatTime = now;
            } else {
              // Holding direction: check autorepeat timing
              const elapsed = now - rep.startTime;
              if (elapsed > INITIAL_REPEAT_DELAY_MS) {
                if (now - rep.lastRepeatTime > REPEAT_INTERVAL_MS) {
                  if (!handlersRef.current.suppressSound) gameSound.playNavigate();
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

          const checkButton = (btnIdx: number, callback?: () => void, sfx?: () => void) => {
            const active = isPressed(btnIdx);
            if (active && !prev[btnIdx]) {
              if (!handlersRef.current.suppressSound && sfx) {
                sfx();
              }
              callback?.();
            }
            prev[btnIdx] = active;
          };

          checkButton(0, handlersRef.current.onConfirm, () => gameSound.playConfirm()); // A / Cross
          checkButton(1, handlersRef.current.onCancel, () => gameSound.playCancel()); // B / Circle
          checkButton(2, handlersRef.current.onActionX); // X / Square
          checkButton(3, handlersRef.current.onActionY); // Y / Triangle
          checkButton(4, handlersRef.current.onPrevTab, () => gameSound.playTabSwitch()); // LB / L1
          checkButton(5, handlersRef.current.onNextTab, () => gameSound.playTabSwitch()); // RB / R1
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
