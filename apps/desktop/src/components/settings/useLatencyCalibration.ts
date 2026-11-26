import { useEffect, useMemo, useRef } from 'react';
import { createSource, useSource, type Source } from '../../lib/source';
import type { Mic } from '../../ipc/bindings';
import {
  deviceSetLatency,
  latencyCalibrateCancel,
  latencyCalibrateStart,
  listenLatencyCalibrationClick,
  listenLatencyCalibrationClickPlayed,
  listenLatencyCalibrationResult,
} from '../../services/api';
import { activeInterfaces, INITIAL_CALIBRATION, type CalibrationProgress } from './calibrationModel';

/*
 * The container side of Calibrate latency: runs the measurement in Rust, follows its click and result
 * events and keeps the progress in a source the View draws. Also exposes window.__setCalibrateState for the
 * capture, so the three moments can be shot without a speaker.
 */

export interface LatencyCalibration {
  progress: Source<CalibrationProgress>;
  onOpen: () => void;
  onStart: (deviceIds: string[]) => void;
  onCancel: () => void;
  onSave: () => Promise<void>;
}

export function useLatencyCalibration(
  mics: Mic[],
  addToast: (message: string, options?: { type?: 'success' | 'warning' | 'error' }) => void
): LatencyCalibration {
  const progress = useMemo(() => createSource<CalibrationProgress>(INITIAL_CALIBRATION), []);
  const { step } = useSource(progress);

  const micsRef = useRef(mics);
  micsRef.current = mics;
  const pulseTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const update = (patch: Partial<CalibrationProgress>) => progress.set({ ...progress.get(), ...patch });

  // Clicks and results, while a measurement runs
  useEffect(() => {
    if (step !== 'measuring') return;

    let unlistenPlayed: (() => void) | null = null;
    let unlistenClick: (() => void) | null = null;
    let unlistenResult: (() => void) | null = null;

    // The beat moves when a click goes out, so the dot fills with the sound.
    void listenLatencyCalibrationClickPlayed((evt) => {
      update({ clickCount: evt.click_index + 1, isPulsing: true });
      if (pulseTimerRef.current) clearTimeout(pulseTimerRef.current);
      pulseTimerRef.current = setTimeout(() => update({ isPulsing: false }), 150);
    }).then((un) => {
      unlistenPlayed = un;
    });

    // 600 ms later: which interfaces heard that click.
    void listenLatencyCalibrationClick((evt) => {
      const cur = progress.get();
      const heardClicks = { ...cur.heardClicks };
      for (const dev of activeInterfaces(micsRef.current)) {
        heardClicks[dev.id] = [...(heardClicks[dev.id] || []), evt.devices.includes(dev.id)];
      }
      update({ heardClicks });
    }).then((un) => {
      unlistenClick = un;
    });

    void listenLatencyCalibrationResult((evt) => {
      const results: CalibrationProgress['results'] = {};
      for (const res of evt.results) {
        results[res.device_id] = res;
      }
      update({ results, step: 'results', isPulsing: false });
    }).then((un) => {
      unlistenResult = un;
    });

    return () => {
      if (unlistenPlayed) unlistenPlayed();
      if (unlistenClick) unlistenClick();
      if (unlistenResult) unlistenResult();
      if (pulseTimerRef.current) {
        clearTimeout(pulseTimerRef.current);
        pulseTimerRef.current = null;
      }
      // A pulse cut short by the step change would leave the last dot enlarged.
      if (progress.get().isPulsing) update({ isPulsing: false });
    };
    // update reads only the source and the ref, so it is the same across renders
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  // Closed during a measurement, or left the screen: cancel it in Rust
  useEffect(() => {
    return () => {
      if (progress.get().step === 'measuring') {
        latencyCalibrateCancel().catch(console.warn);
      }
    };
  }, [progress]);

  // Test hook for the capture: set any part of the progress
  useEffect(() => {
    window.__setCalibrateState = (state: Partial<CalibrationProgress>) => {
      const { step: nextStep, clickCount, isPulsing, heardClicks, results } = state;
      update({
        ...(nextStep !== undefined ? { step: nextStep } : {}),
        ...(clickCount !== undefined ? { clickCount } : {}),
        ...(isPulsing !== undefined ? { isPulsing } : {}),
        ...(heardClicks !== undefined ? { heardClicks } : {}),
        ...(results !== undefined ? { results } : {}),
      });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [progress]);

  return {
    progress,
    onOpen: () => progress.set({ ...INITIAL_CALIBRATION }),
    onStart: (deviceIds) => {
      const heardClicks: Record<string, boolean[]> = {};
      for (const id of deviceIds) heardClicks[id] = [];
      update({ step: 'measuring', clickCount: 0, isPulsing: false, heardClicks, results: {} });
      latencyCalibrateStart(deviceIds).catch((err) => {
        console.warn('Failed to start latency calibration:', err);
      });
    },
    onCancel: () => {
      latencyCalibrateCancel().catch((e) => {
        console.warn('Failed to cancel latency calibration:', e);
      });
      update({ step: 'prep' });
    },
    onSave: async () => {
      const results = progress.get().results;
      const goodDevIds: string[] = [];
      for (const [devId, res] of Object.entries(results)) {
        if (res.good && res.median_ms != null) {
          try {
            await deviceSetLatency(devId, res.median_ms, true);
            goodDevIds.push(devId);
          } catch (err) {
            console.warn(`Failed to save latency for device ${devId}:`, err);
          }
        }
      }

      // Update mock mics if in testing / dev-harness
      if (typeof window.__setConfiguredMics === 'function') {
        const updated = micsRef.current.map((m) => {
          if (goodDevIds.includes(m.device_id)) {
            const res = results[m.device_id];
            if (res && res.median_ms != null) {
              return { ...m, latency_ms: res.median_ms, calibrated: true };
            }
          }
          return m;
        });
        window.__setConfiguredMics(updated);
      }

      addToast('Latency saved.', { type: 'success' });
    },
  };
}
