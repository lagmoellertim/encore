import { useCallback, useRef, useState } from 'react';
import type { Hint } from './components';

/*
 * Edit-mode helper for value controls (sliders, steppers, pickers).
 * Screens own the keys and save the value; the helper owns the adjust/finish/cancel state and the hints.
 */

export interface ValueEditState<T = number> {
  id: string;
  was: T;
}

export function useValueEdit<T = number>() {
  const [adjusting, setAdjusting] = useState<ValueEditState<T> | null>(null);
  const adjustingRef = useRef<ValueEditState<T> | null>(null);
  adjustingRef.current = adjusting;

  const begin = useCallback((id: string, current: T) => {
    const next = { id, was: current };
    adjustingRef.current = next;
    setAdjusting(next);
  }, []);

  const finish = useCallback(() => {
    adjustingRef.current = null;
    setAdjusting(null);
  }, []);

  const cancel = useCallback((): T | undefined => {
    const was = adjustingRef.current?.was;
    adjustingRef.current = null;
    setAdjusting(null);
    return was;
  }, []);

  return {
    adjusting,
    begin,
    finish,
    cancel,
  };
}

/** The hints shown while adjusting a value control: Adjust on move, Done on confirm, Cancel on back. */
export function adjustHints(): Hint[] {
  return [
    { action: 'move', label: 'Adjust' },
    { action: 'confirm', label: 'Done' },
    { action: 'back', label: 'Cancel' },
  ];
}
