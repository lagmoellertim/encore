import type { DeviceCalibrationResult, Mic } from '../../ipc/bindings';

/*
 * What Calibrate latency shows. The container fills it from the Rust events (clicks, results); the View
 * draws it from a source. Pure: no IPC, so the View can import it.
 */

export type CalibrationStep = 'prep' | 'measuring' | 'results';

export interface CalibrationProgress {
  step: CalibrationStep;
  clickCount: number;
  isPulsing: boolean;
  /** Per interface id: one entry per click, true when that interface heard it. */
  heardClicks: Record<string, boolean[]>;
  /** Per interface id: the result of the calibration. */
  results: Record<string, DeviceCalibrationResult>;
}

export const INITIAL_CALIBRATION: CalibrationProgress = {
  step: 'prep',
  clickCount: 0,
  isPulsing: false,
  heardClicks: {},
  results: {},
};

/** One row of the calibration overlay: an audio interface and the connected mics on it. */
export interface ActiveInterface {
  id: string;
  name: string;
  mics: Mic[];
}

/** The interfaces with at least one connected mic, in mic-number order. */
export function activeInterfaces(mics: Mic[]): ActiveInterface[] {
  const connected = mics.filter((m) => m.status !== 'missing');
  const map = new Map<string, ActiveInterface>();

  for (const mic of connected) {
    const devId = mic.device_id;
    if (!map.has(devId)) {
      map.set(devId, {
        id: devId,
        name: mic.device_name || devId,
        mics: [],
      });
    }
    map.get(devId)!.mics.push(mic);
  }

  const list = Array.from(map.values());
  for (const item of list) {
    item.mics.sort((a, b) => a.number - b.number);
  }
  list.sort((a, b) => (a.mics[0]?.number ?? 0) - (b.mics[0]?.number ?? 0));
  return list;
}
