import { useRef } from 'react';
import { useActions, useInputDevice, type Direction } from '../input';

export type InputType = 'keyboard' | 'gamepad';

export interface GameInputHandlers {
  onNavigate?: (direction: 'up' | 'down' | 'left' | 'right') => void;
  onConfirm?: () => void; // A / Enter / Space
  onCancel?: () => void; // B / Escape
  onActionX?: () => void; // F / Pad X (secondary / favorite)
  onRandom?: () => void; // R / Pad Menu (random)
  onActionY?: () => void; // Y / Slash (search)
  onPrevTab?: () => void; // LB / Q / [
  onNextTab?: () => void; // RB / E / ]
  onPageUp?: () => void; // LT / PageUp
  onPageDown?: () => void; // RT / PageDown
  onStart?: () => void; // Start / Menu / F1
  onSelect?: () => void; // Select / View / P
  scope?: string;
  enabled?: boolean;
  suppressSound?: boolean;
}

export function useActiveInputType(): InputType {
  const { glyphDevice } = useInputDevice();
  return glyphDevice === 'pad' ? 'gamepad' : 'keyboard';
}

/**
 * Legacy adapter over InputRouter.
 * Maps legacy handler callbacks to semantic router actions.
 */
export function useGameInput(handlers: GameInputHandlers) {
  const { gamepadConnected } = useInputDevice();
  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;

  useActions(
    {
      move: (dir: Direction) => {
        handlersRef.current.onNavigate?.(dir);
      },
      confirm: () => {
        handlersRef.current.onConfirm?.();
      },
      back: () => {
        handlersRef.current.onCancel?.();
      },
      secondary: () => {
        handlersRef.current.onActionX?.();
      },
      search: () => {
        handlersRef.current.onActionY?.();
      },
      prev: () => {
        handlersRef.current.onPrevTab?.();
      },
      next: () => {
        handlersRef.current.onNextTab?.();
      },
      jumpPrev: () => {
        handlersRef.current.onPageUp?.();
      },
      jumpNext: () => {
        handlersRef.current.onPageDown?.();
      },
      menu: () => {
        handlersRef.current.onStart?.();
      },
      pause: () => {
        handlersRef.current.onStart?.();
      },
      options: () => {
        handlersRef.current.onSelect?.();
      },
      random: () => {
        handlersRef.current.onRandom?.();
      },
    },
    {
      scope: handlers.scope,
      enabled: handlers.enabled !== false,
      suppressSound: handlers.suppressSound ?? false,
    }
  );

  return { gamepadConnected };
}
