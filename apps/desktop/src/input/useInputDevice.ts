import { useContext } from 'react';
import { InputRouterContext } from './context';
import type { Device, PadFamily } from './types';

/**
 * Returns the currently active input device, pad family, and gamepad connection status.
 * Moved from design-system's InputDevice.tsx to be owned by the Input Router.
 */
export function useInputDevice(): {
  device: Device;
  padFamily: PadFamily;
  gamepadConnected: boolean;
} {
  const ctx = useContext(InputRouterContext);
  return {
    device: ctx?.device ?? 'pad',
    padFamily: ctx?.padFamily ?? 'generic',
    gamepadConnected: ctx?.gamepadConnected ?? false,
  };
}

/**
 * Resolve an explicit `device` prop against current active device.
 */
export function useDevice(explicit?: Device): Device {
  const { device } = useInputDevice();
  return explicit ?? device;
}
