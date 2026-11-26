export type Device = 'pad' | 'key' | 'mouse';
/** The devices with buttons to show. Glyphs stay on the last of these while the mouse is in use. */
export type GlyphDevice = Exclude<Device, 'mouse'>;

import type { PadFamily } from '../ipc/bindings';

export type { PadFamily };

export type Direction = 'up' | 'down' | 'left' | 'right';

export type Action =
  | 'move'
  | 'confirm'
  | 'back'
  | 'secondary'
  | 'search'
  | 'prev'
  | 'next'
  | 'jumpPrev'
  | 'jumpNext'
  | 'scroll'
  | 'options'
  | 'menu'
  | 'pause'
  | 'random';

export type ConfirmButtonSetting = 'auto' | 'bottom' | 'right';

export type ActionHandler<A extends Action = Action> = A extends 'move'
  ? (direction: Direction) => void
  : A extends 'scroll'
    ? (amount: number) => void
    : () => void;

export interface ActionOptions {
  /** Scope name this action belongs to (defaults to active ScopeProvider or 'screen'). */
  scope?: string;
  /** Whether the action handler is currently enabled (default: true). */
  enabled?: boolean;
  /** Whether to suppress automatic UI sounds for this action (default: false). */
  suppressSound?: boolean;
}

export interface InputDeviceState {
  device: Device;
  padFamily: PadFamily;
  gamepadConnected: boolean;
}
