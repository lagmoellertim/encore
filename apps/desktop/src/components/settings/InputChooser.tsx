import React, { useState, useEffect, useRef, useMemo, useCallback } from 'react';
import {
  Overlay,
  Picker,
  InputGrid,
  Button,
  Icon,
  moveInputGrid,
  meterLevel,
  type MicColor,
} from '../../design-system';
import { useAction } from '../../input';
import {
  inputDevicesList,
  micsListen,
  micsRelease,
  micFirstVoice,
  micAdd,
  micSetInput,
  type AudioDeviceInfo,
  type Mic,
  type FreeInputTarget,
} from '../../services/api';
import { events } from '../../ipc/bindings';

export interface InputChooserProps {
  isOpen: boolean;
  targetMic?: Mic | null; // null for "Add a mic", or a Mic object for "Change input"
  configuredMics: Mic[];
  onClose: () => void;
  onAdded?: (micNumber: number) => void;
  onChangedInput?: (micNumber: number) => void;
}

export function InputChooser({
  isOpen,
  targetMic,
  configuredMics,
  onClose,
  onAdded,
  onChangedInput,
}: InputChooserProps) {
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedDeviceIndex, setSelectedDeviceIndex] = useState(0);
  const [selectedChannel, setSelectedChannel] = useState(1);
  const [zone, setZone] = useState<'iface' | 'grid' | 'buttons'>('grid');
  const [buttonIndex, setButtonIndex] = useState(1); // default 1 = Add mic / Use this input
  const [isListening, setIsListening] = useState(false);
  const [foundText, setFoundText] = useState<string | null>(null);
  const [litChannel, setLitChannel] = useState<number | null>(null);
  const [levels, setLevels] = useState<Record<number, number>>({});

  const leaseIdRef = useRef<string | null>(null);
  // Resolves with the lease once micsListen answers, so Find by singing works right after opening
  const leaseReadyRef = useRef<Promise<string | null> | null>(null);
  const isListeningRef = useRef(false);
  isListeningRef.current = isListening;

  // Fetch audio input devices when opened
  useEffect(() => {
    if (!isOpen) return;
    if ((window as any).__mockAudioDevices) {
      setDevices((window as any).__mockAudioDevices);
      return;
    }
    inputDevicesList().then((devs) => {
      setDevices(devs || []);
    }).catch(console.warn);
  }, [isOpen]);

  // Compute taken channels map for each device
  // A channel is taken if another mic is assigned to (device_id, channel)
  const isTaken = useCallback(
    (devId: string, channel: number): MicColor | null => {
      const other = configuredMics.find(
        (m) =>
          (!targetMic || m.number !== targetMic.number) &&
          m.device_id === devId &&
          m.channel === channel
      );
      return other ? other.color : null;
    },
    [configuredMics, targetMic]
  );

  // Eligible interfaces: interfaces that have at least one free input (or is targetMic's interface)
  const eligibleDevices = useMemo(() => {
    return devices.filter((d) => {
      if (targetMic && targetMic.device_id === d.id) return true;
      const total = Math.max(1, d.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(d.id, c)) return true;
      }
      return false;
    });
  }, [devices, isTaken, targetMic]);

  // Initialize selected device and channel when eligibleDevices change or isOpen
  useEffect(() => {
    if (!isOpen || eligibleDevices.length === 0) return;

    let initDevIdx = 0;
    if (targetMic) {
      const idx = eligibleDevices.findIndex((d) => d.id === targetMic.device_id);
      if (idx >= 0) initDevIdx = idx;
    }
    setSelectedDeviceIndex(initDevIdx);

    const dev = eligibleDevices[initDevIdx];
    if (dev) {
      if (targetMic && targetMic.device_id === dev.id) {
        setSelectedChannel(targetMic.channel);
      } else {
        const total = Math.max(1, dev.max_channels);
        let firstFree = 1;
        for (let c = 1; c <= total; c++) {
          if (!isTaken(dev.id, c)) {
            firstFree = c;
            break;
          }
        }
        setSelectedChannel(firstFree);
      }
    }
    setZone('grid');
    setButtonIndex(1);
    setFoundText(null);
    setLitChannel(null);
  }, [isOpen, eligibleDevices, targetMic, isTaken]);

  const currentDevice = eligibleDevices[selectedDeviceIndex] as AudioDeviceInfo | undefined;
  const currentTotalInputs = currentDevice ? Math.max(1, currentDevice.max_channels) : 1;

  // Used map for current device
  const usedMap = useMemo<Record<number, MicColor>>(() => {
    if (!currentDevice) return {};
    const map: Record<number, MicColor> = {};
    for (let c = 1; c <= currentTotalInputs; c++) {
      const col = isTaken(currentDevice.id, c);
      if (col) map[c] = col;
    }
    return map;
  }, [currentDevice, currentTotalInputs, isTaken]);

  const freeCount = useMemo(() => {
    return currentTotalInputs - Object.keys(usedMap).length;
  }, [currentTotalInputs, usedMap]);

  // Selected device ref for event listeners
  const currentDevIdRef = useRef<string | undefined>(currentDevice?.id);
  currentDevIdRef.current = currentDevice?.id;

  // Start listening lease for all free inputs on open
  useEffect(() => {
    if (!isOpen || eligibleDevices.length === 0) return;

    let unlisten: (() => void) | undefined;
    let cancelOnCleanup: (() => void) | undefined;
    const freeTargets: FreeInputTarget[] = [];
    devices.forEach((d) => {
      const total = Math.max(1, d.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(d.id, c)) {
          freeTargets.push({ device_id: d.id, channel: c });
        }
      }
    });

    if (freeTargets.length > 0) {
      let cancelled = false;
      leaseReadyRef.current = micsListen({ mics: freeTargets, mode: 'level' })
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
      cancelOnCleanup = () => {
        cancelled = true;
      };

      events.micLevels
        .listen((e) => {
          const curId = currentDevIdRef.current;
          if (!curId) return;
          const map: Record<number, number> = {};
          for (const item of e.payload) {
            if (item.device_id === curId) {
              map[item.channel] = meterLevel(item.rms);
            }
          }
          setLevels(map);
        })
        .then((fn) => {
          unlisten = fn;
        })
        .catch(console.warn);
    }

    return () => {
      if (unlisten) unlisten();
      cancelOnCleanup?.();
      leaseReadyRef.current = null;
      if (leaseIdRef.current) {
        micsRelease(leaseIdRef.current).catch(console.warn);
        leaseIdRef.current = null;
      }
    };
  }, [isOpen, devices, eligibleDevices.length, isTaken]);

  // Stepping device
  const handleDeviceChange = useCallback(
    (idx: number) => {
      setSelectedDeviceIndex(idx);
      const nextDev = eligibleDevices[idx];
      if (nextDev) {
        const total = Math.max(1, nextDev.max_channels);
        let firstFree = 1;
        for (let c = 1; c <= total; c++) {
          if (!isTaken(nextDev.id, c)) {
            firstFree = c;
            break;
          }
        }
        setSelectedChannel(firstFree);
      }
      setFoundText(null);
    },
    [eligibleDevices, isTaken]
  );

  // Saving: Add mic or Change input
  const handleSaveInput = useCallback(async () => {
    if (!currentDevice) return;
    try {
      if (targetMic) {
        await micSetInput(targetMic.number, currentDevice.id, selectedChannel);
        onChangedInput?.(targetMic.number);
      } else {
        const micNum = await micAdd(currentDevice.id, selectedChannel, null);
        onAdded?.(micNum);
      }
      onClose();
    } catch (e) {
      console.warn('Failed to save mic input:', e);
    }
  }, [currentDevice, selectedChannel, targetMic, onAdded, onChangedInput, onClose]);

  // Voice detection ("Find by singing")
  const handleToggleFindVoice = useCallback(async () => {
    if (isListening) {
      setIsListening(false);
      return;
    }

    setIsListening(true);
    setFoundText(null);

    const leaseId = leaseIdRef.current ?? (await leaseReadyRef.current);
    if (!leaseId) {
      setIsListening(false);
      setFoundText("Can't listen to the inputs right now. Choose the input instead.");
      return;
    }

    try {
      const res = await micFirstVoice(leaseId, 10000, []);
      if (!isListeningRef.current) return; // User stopped listening in the meantime

      setIsListening(false);
      // Find the device in eligibleDevices
      const devIdx = eligibleDevices.findIndex((d) => d.id === res.device_id);
      if (devIdx >= 0) {
        setSelectedDeviceIndex(devIdx);
        setSelectedChannel(res.channel);
        setLitChannel(res.channel);
        const devName = eligibleDevices[devIdx].display_name || eligibleDevices[devIdx].name;
        setFoundText(`Found ${devName} · Input ${res.channel}`);
        setZone('buttons');
        setButtonIndex(1); // Focus primary button
      }
    } catch (e) {
      // Timed out with no voice, or the lease was released
      if (isListeningRef.current) {
        setIsListening(false);
        setFoundText('No voice heard. Sing a little louder, or choose the input.');
      }
    }
  }, [isListening, eligibleDevices]);

  // Input actions (scope: 'input-chooser')
  useAction(
    'move',
    (dir) => {
      if (eligibleDevices.length === 0) return;

      if (zone === 'iface') {
        if (dir === 'left') {
          const nextIdx = (selectedDeviceIndex - 1 + eligibleDevices.length) % eligibleDevices.length;
          handleDeviceChange(nextIdx);
        } else if (dir === 'right') {
          const nextIdx = (selectedDeviceIndex + 1) % eligibleDevices.length;
          handleDeviceChange(nextIdx);
        } else if (dir === 'down') {
          setZone('grid');
        }
      } else if (zone === 'grid') {
        const res = moveInputGrid(selectedChannel, dir, currentTotalInputs, usedMap);
        if (res.leave === 'up') {
          setZone('iface');
        } else if (res.leave === 'down') {
          setZone('buttons');
          setButtonIndex(0);
        } else if (res.next !== selectedChannel) {
          setSelectedChannel(res.next);
        }
      } else if (zone === 'buttons') {
        if (dir === 'left') {
          setButtonIndex(0);
        } else if (dir === 'right') {
          setButtonIndex(1);
        } else if (dir === 'up') {
          setZone('grid');
        }
      }
    },
    { scope: 'input-chooser' }
  );

  useAction(
    'confirm',
    () => {
      if (eligibleDevices.length === 0) {
        onClose();
        return;
      }
      if (zone === 'iface') {
        setZone('grid');
      } else if (zone === 'grid') {
        handleSaveInput();
      } else if (zone === 'buttons') {
        if (buttonIndex === 0) {
          handleToggleFindVoice();
        } else {
          handleSaveInput();
        }
      }
    },
    { scope: 'input-chooser' }
  );

  useAction('back', onClose, { scope: 'input-chooser' });

  if (!isOpen) return null;

  const title = targetMic ? 'Change input' : 'Add a mic';

  return (
    <Overlay title={title} scope="input-chooser" onClose={onClose}>
      <div
        className="ah-overlay-card"
        style={{
          width: 1120,
          maxWidth: 1120,
          boxSizing: 'border-box',
        }}
      >
        <div className="flex flex-col gap-2">
          <h2 className="ah-overlay-title">{title}</h2>
          <p className="text-white/60 text-[22px] font-medium m-0">
            {eligibleDevices.length === 0
              ? 'No free inputs. Plug in a mic, then try again.'
              : 'Choose the interface and input your mic is plugged into.'}
          </p>
        </div>

        {eligibleDevices.length === 0 ? (
          <div className="flex justify-end pt-4">
            <Button
              action="confirm"
              variant="primary"
              size="l"
              focused={true}
              onClick={onClose}
            >
              Close
            </Button>
          </div>
        ) : (
          <div className="flex flex-col gap-6">
            {/* Interface Picker Row */}
            <div
              className={`ah-setting flex items-center justify-between p-4 rounded-2xl bg-white/5 border border-white/10 ${
                zone === 'iface' ? 'is-focused' : ''
              }`}
              onClick={() => setZone('iface')}
            >
              <span className="text-[24px] font-bold text-white">Interface</span>
              <Picker
                options={eligibleDevices.map((d) => d.display_name || d.name)}
                value={selectedDeviceIndex}
                onChange={handleDeviceChange}
                focused={zone === 'iface'}
                label="Interface"
              />
              <span className="text-[21px] text-white/50 font-medium">
                {freeCount} of {currentTotalInputs} free
              </span>
            </div>

            {/* InputGrid */}
            <div className="flex flex-col gap-4">
              <InputGrid
                inputs={currentTotalInputs}
                selected={selectedChannel}
                used={usedMap}
                litChannel={litChannel}
                levels={levels}
                focused={zone === 'grid'}
                onSelect={(ch) => {
                  setSelectedChannel(ch);
                  setZone('grid');
                }}
              />

              {/* Selected input level meter */}
              <div className="flex items-center gap-6 text-[24px] font-extrabold text-white">
                <span className="min-w-[120px]">Input {selectedChannel}</span>
                <div className="flex-1 h-3 rounded-full bg-white/10 overflow-hidden">
                  <div
                    className="h-full rounded-full transition-all duration-75"
                    style={{
                      width: `${Math.round((levels[selectedChannel] ?? 0) * 100)}%`,
                      background: 'var(--ink, #fff)',
                    }}
                  />
                </div>
              </div>
            </div>

            {/* Status / feedback line */}
            <p className="m-0 text-[21px] font-bold text-white/70 min-h-[28px]">
              {foundText
                ? foundText
                : isListening
                ? 'Sing into the mic you want to add.'
                : '\u00A0'}
            </p>

            {/* Buttons Row */}
            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                className={`ah-btn ah-btn-secondary ah-btn-l flex items-center gap-3 px-8 h-14 rounded-2xl font-extrabold text-[22px] border-2 transition-all ${
                  isListening
                    ? 'border-lime-400 text-lime-400'
                    : 'border-white/20 text-white hover:bg-white/10'
                } ${zone === 'buttons' && buttonIndex === 0 ? 'is-focused ring-4 ring-lime-400' : ''}`}
                onClick={handleToggleFindVoice}
              >
                <Icon name="mic" size={28} />
                <span>{isListening ? 'Listening… sing into the mic' : 'Find by singing'}</span>
              </button>

              <button
                type="button"
                className={`ah-btn ah-btn-primary ah-btn-l px-10 h-14 rounded-2xl font-black text-[22px] transition-all bg-lime-400 text-black ${
                  zone === 'buttons' && buttonIndex === 1 ? 'is-focused ring-4 ring-white' : ''
                }`}
                onClick={handleSaveInput}
              >
                {targetMic ? 'Use this input' : 'Add mic'}
              </button>
            </div>
          </div>
        )}
      </div>
    </Overlay>
  );
}