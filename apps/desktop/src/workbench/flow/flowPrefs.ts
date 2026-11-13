import { createContext, useContext } from 'react';
import type { MotionOption } from '../globalOptions';

/*
 * What the flow's screens take from Settings and the global options (bd-p2.31.7): whether motion is reduced. FlowMode
 * provides it to the route's screen, so each screen passes the same value to its View without a prop per screen.
 */

export interface FlowPrefs {
  reduceMotion: boolean;
}

export const FlowPrefsContext = createContext<FlowPrefs>({ reduceMotion: false });

export function useFlowPrefs(): FlowPrefs {
  return useContext(FlowPrefsContext);
}

/** Motion is reduced when the global Motion option is Reduced, or when the Reduce motion setting is on. */
export function reducedMotionOf(motion: MotionOption, reduceMotionSetting: boolean): boolean {
  return motion === 'reduced' || reduceMotionSetting;
}
