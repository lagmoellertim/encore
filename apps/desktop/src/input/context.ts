import { createContext, useContext } from 'react';
import type { Action, ActionHandler, ActionOptions, Device, GlyphDevice, PadFamily } from './types';

export interface InputRouterContextValue {
  /** False inside <InputRouter enabled={false}>: nothing reacts to input there. */
  enabled: boolean;
  device: Device;
  glyphDevice: GlyphDevice;
  padFamily: PadFamily;
  gamepadConnected: boolean;
  scopeStack: string[];
  pushScope: (scope: string) => void;
  popScope: (scope: string) => void;
  registerAction: (action: Action, handler: ActionHandler, options?: ActionOptions) => () => void;
  triggerAction: (action: Action, arg?: unknown) => boolean;
}

export const InputRouterContext = createContext<InputRouterContextValue | null>(null);

export const ScopeContext = createContext<string>('screen');

export function useInputRouterContext(): InputRouterContextValue {
  const ctx = useContext(InputRouterContext);
  if (!ctx) {
    throw new Error('useInputRouterContext must be used within an <InputRouter>');
  }
  return ctx;
}
