import { useContext } from 'react';
import { InputRouterContext } from './context';
import type { Device, GlyphDevice, PadFamily } from './types';

/**
 * Returns the currently active input device, pad family, and gamepad connection status.
 * Moved from design-system's InputDevice.tsx to be owned by the Input Router.
 */
export function useInputDevice(): {
  device: Device;
  /** The last pad or keyboard used. Button hints show this, also while the mouse is in use. */
  glyphDevice: GlyphDevice;
  padFamily: PadFamily;
  gamepadConnected: boolean;
} {
  const ctx = useContext(InputRouterContext);
  return {
    device: ctx?.device ?? 'pad',
    glyphDevice: ctx?.glyphDevice ?? 'pad',
    padFamily: ctx?.padFamily ?? 'generic',
    gamepadConnected: ctx?.gamepadConnected ?? false,
  };
}

/**
 * Resolve an explicit `device` prop against the device whose glyphs are showing.
 */
export function useDevice(explicit?: Device): Device {
  const { glyphDevice } = useInputDevice();
  return explicit ?? glyphDevice;
}
