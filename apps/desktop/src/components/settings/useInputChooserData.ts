import { useMemo, useRef } from 'react';
import { createSource, type Source } from '../../lib/source';
import { meterLevel } from '../../design-system/lib';
import { events, type AudioDeviceInfo, type FreeInputTarget } from '../../ipc/bindings';
import {
  inputDevicesCurrent,
  listenInputDevicesChanged,
  micAdd,
  micFirstVoice,
  micsListen,
  micsRelease,
  micSetInput,
} from '../../services/api';

/*
 * The container side of the input chooser: the interfaces, the lease that listens to the free inputs,
 * their live levels (a source) and Find by singing. The View decides what to show.
 */

export interface InputChooserData {
  levels: Source<Record<string, Record<number, number>>>;
  loadDevices: () => Promise<AudioDeviceInfo[]>;
  watchDevices: (onChange: (devices: AudioDeviceInfo[]) => void) => () => void;
  listenFreeInputs: (targets: FreeInputTarget[]) => () => void;
  findVoice: () => Promise<{ device_id: string; channel: number } | null>;
  addMic: (deviceId: string, channel: number) => Promise<number>;
  changeInput: (micNumber: number, deviceId: string, channel: number) => Promise<void>;
}

export function useInputChooserData(): InputChooserData {
  const levels = useMemo(() => createSource<Record<string, Record<number, number>>>({}), []);

  const leaseIdRef = useRef<string | null>(null);
  // Resolves with the lease once micsListen answers, so Find by singing works right after opening
  const leaseReadyRef = useRef<Promise<string | null> | null>(null);

  return useMemo<InputChooserData>(
    () => ({
      levels,
      loadDevices: async () => {
        const mock = window.__mockAudioDevices;
        if (mock) return mock as AudioDeviceInfo[];
        // The list the app already keeps: it answers at once, so opening never waits for the hardware.
        return (await inputDevicesCurrent()) || [];
      },
      watchDevices: (onChange) => {
        if (window.__mockAudioDevices) return () => {};
        let stopped = false;
        let unlisten: (() => void) | undefined;
        listenInputDevicesChanged(onChange)
          .then((fn) => {
            if (stopped) fn();
            else unlisten = fn;
          })
          .catch(console.warn);
        return () => {
          stopped = true;
          unlisten?.();
        };
      },
      listenFreeInputs: (targets) => {
        let cancelled = false;
        leaseReadyRef.current = micsListen({ mics: targets, mode: 'level' })
          .then((leaseId) => {
            if (cancelled) {
              micsRelease(leaseId).catch(console.warn);
              return null;
            }
            leaseIdRef.current = leaseId;
            return leaseId;
          })
          .catch((e) => {
            console.warn(e);
            return null;
          });

        let unlisten: (() => void) | undefined;
        events.micLevels
          .listen((e) => {
            const map: Record<string, Record<number, number>> = {};
            for (const item of e.payload) {
              map[item.device_id] = { ...(map[item.device_id] || {}), [item.channel]: meterLevel(item.rms) };
            }
            levels.set(map);
          })
          .then((fn) => {
            unlisten = fn;
          })
          .catch(console.warn);

        return () => {
          if (unlisten) unlisten();
          cancelled = true;
          leaseReadyRef.current = null;
          if (leaseIdRef.current) {
            micsRelease(leaseIdRef.current).catch(console.warn);
            leaseIdRef.current = null;
          }
        };
      },
      findVoice: async () => {
        const leaseId = leaseIdRef.current ?? (await leaseReadyRef.current);
        if (!leaseId) return null;
        const res = await micFirstVoice(leaseId, 10000, []);
        return { device_id: res.device_id, channel: res.channel };
      },
      addMic: (deviceId, channel) => micAdd(deviceId, channel, null),
      changeInput: (micNumber, deviceId, channel) => micSetInput(micNumber, deviceId, channel),
    }),
    [levels]
  );
}
