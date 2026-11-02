import type { ReactNode } from 'react';
import {
  InputRouter,
  useDevice,
  useInputDevice,
  type Device,
  type PadFamily,
} from '../input';

export { useDevice, useInputDevice };
export type { Device, PadFamily };

/**
 * Backward compatibility wrapper for InputRouter.
 */
export function InputDeviceProvider({ children }: { children: ReactNode }) {
  return <InputRouter>{children}</InputRouter>;
}
