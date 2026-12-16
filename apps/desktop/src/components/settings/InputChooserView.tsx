import { useState, useEffect, useRef, useMemo, useCallback } from 'react';
import {
  Overlay,
  Picker,
  InputGrid,
  Button,
  Icon,
  HintBar,
  adjustHints,
  useInputDevice,
  type Hint,
  moveInputGrid,
  useValueEdit,
  type MicColor,
} from '../../design-system/encore';
import { useAction } from '../../input';
import type { AudioDeviceInfo, FreeInputTarget, Mic } from '../viewTypes';
import { useSource, type Source } from '../../lib/source';

export interface InputChooserViewProps {
  isOpen: boolean;
  /** null for "Add a mic", or the mic whose input is changed */
  targetMic?: Mic | null;
  configuredMics: Mic[];
  /** Audio interfaces, asked for each time the chooser opens. */
  loadDevices: () => Promise<AudioDeviceInfo[]>;
  /** Live levels of the inputs, by interface id, then input number. Read while the chooser is open. */
  levels: Source<Record<string, Record<number, number>>>;
  /**
   * Listens to the free inputs while the chooser is open. Returns the function that stops listening.
   */
  listenFreeInputs: (targets: FreeInputTarget[]) => () => void;
  /** Listens to the free inputs for a voice. Resolves null when listening is not possible. Rejects on timeout. */
  findVoice: () => Promise<{ device_id: string; channel: number } | null>;
  /** Adds a mic on this input and returns its number. */
  onAddMic: (deviceId: string, channel: number) => Promise<number>;
  /** Moves a mic to this input. */
  onChangeInput: (micNumber: number, deviceId: string, channel: number) => Promise<void>;
  onAdded?: (micNumber: number) => void;
  onChangedInput?: (micNumber: number) => void;
  onClose: () => void;
}

function useStableInputs(targets: FreeInputTarget[]) {
  const [previous, setPrevious] = useState(targets);
  if (
    targets.length === previous.length &&
    targets.every((target, i) => target.device_id === previous[i].device_id && target.channel === previous[i].channel)
  ) {
    return previous;
  }
  setPrevious(targets);
  return targets;
}

export function InputChooserView({
  isOpen,
  targetMic,
  configuredMics,
  loadDevices,
  levels: levelsSource,
  listenFreeInputs,
  findVoice,
  onAddMic,
  onChangeInput,
  onAdded,
  onChangedInput,
  onClose,
}: InputChooserViewProps) {
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState<string>();
  const [selectedChannel, setSelectedChannel] = useState(1);
  const [zone, setZone] = useState<'iface' | 'grid' | 'buttons'>('grid');
  const [buttonIndex, setButtonIndex] = useState(1); // default 1 = Add mic / Use this input
  const [isListening, setIsListening] = useState(false);
  const [foundText, setFoundText] = useState<string | null>(null);
  const [litChannel, setLitChannel] = useState<number | null>(null);
  const { device } = useInputDevice();
  const { adjusting, begin, finish, cancel } = useValueEdit<{ deviceId: string; channel: number }>();
  const isAdjusting = zone === 'iface' && adjusting?.id === 'interface';
  const isAdjustingRef = useRef(false);
  isAdjustingRef.current = isAdjusting;

  // Leaving the interface row or closing ends adjusting
  useEffect(() => {
    if (zone !== 'iface' || !isOpen) finish();
  }, [zone, isOpen, finish]);

  const search = useRef<symbol | null>(null);

  // Fetch audio input devices when opened
  useEffect(() => {
    if (!isOpen) return;
    let cancelled = false;
    loadDevices()
      .then((devs) => {
        if (!cancelled) setDevices(devs || []);
      })
      .catch(console.warn);
    return () => {
      cancelled = true;
      setDevices([]);
      setSelectedDeviceId(undefined);
    };
  }, [isOpen, loadDevices]);

  // Compute taken channels map for each device
  // A channel is taken if another mic is assigned to (device_id, channel)
  const isTaken = useCallback(
    (devId: string, channel: number): MicColor | null => {
      const other = configuredMics.find(
        (m) => (!targetMic || m.number !== targetMic.number) && m.device_id === devId && m.channel === channel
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

  const selectedDeviceIndex = eligibleDevices.findIndex((device) => device.id === selectedDeviceId);
  const currentDevice = eligibleDevices[selectedDeviceIndex];

  useEffect(() => {
    if (!isOpen || eligibleDevices.length === 0) return;
    if (currentDevice && selectedChannel <= currentDevice.max_channels && !isTaken(currentDevice.id, selectedChannel))
      return;
    const dev = currentDevice ?? eligibleDevices.find((d) => d.id === targetMic?.device_id) ?? eligibleDevices[0];
    if (dev) {
      setSelectedDeviceId(dev.id);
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
  }, [isOpen, eligibleDevices, targetMic, isTaken, currentDevice, selectedChannel]);

  const currentTotalInputs = currentDevice ? Math.max(1, currentDevice.max_channels) : 1;

  // Levels of the interface on screen
  const allLevels = useSource(levelsSource);
  const levels: Record<number, number> = (currentDevice && allLevels[currentDevice.id]) || {};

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

  const freeInputs = useMemo(() => {
    const freeTargets: FreeInputTarget[] = [];
    devices.forEach((d) => {
      const total = Math.max(1, d.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(d.id, c)) {
          freeTargets.push({ device_id: d.id, channel: c });
        }
      }
    });

    return freeTargets;
  }, [devices, isTaken]);
  const listenTargets = useStableInputs(freeInputs);

  useEffect(() => {
    if (!isOpen || !listenTargets.length) return;
    const stop = listenFreeInputs(listenTargets);
    return () => {
      search.current = null;
      setIsListening(false);
      stop();
    };
  }, [isOpen, listenTargets, listenFreeInputs]);

  // Stepping device
  const handleDeviceChange = useCallback(
    (idx: number) => {
      const nextDev = eligibleDevices[idx];
      if (nextDev) {
        setSelectedDeviceId(nextDev.id);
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
      setLitChannel(null);
      setFoundText(null);
    },
    [eligibleDevices, isTaken]
  );

  function selectChannel(channel: number) {
    setSelectedChannel(channel);
    setLitChannel(null);
    setFoundText(null);
    setZone('grid');
  }

  // Saving: Add mic or Change input
  const handleSaveInput = useCallback(async () => {
    if (!currentDevice) return;
    try {
      if (targetMic) {
        await onChangeInput(targetMic.number, currentDevice.id, selectedChannel);
        onChangedInput?.(targetMic.number);
      } else {
        const micNum = await onAddMic(currentDevice.id, selectedChannel);
        onAdded?.(micNum);
      }
      onClose();
    } catch (e) {
      console.warn('Failed to save mic input:', e);
    }
  }, [currentDevice, selectedChannel, targetMic, onAddMic, onChangeInput, onAdded, onChangedInput, onClose]);

  // Voice detection ("Find by singing")
  const handleToggleFindVoice = useCallback(async () => {
    if (isListening) {
      search.current = null;
      setIsListening(false);
      return;
    }

    const request = Symbol();
    search.current = request;
    setIsListening(true);
    setLitChannel(null);
    setFoundText(null);

    let res: { device_id: string; channel: number } | null;
    try {
      res = await findVoice();
    } catch {
      // Timed out with no voice, or the lease was released
      if (search.current === request) {
        setIsListening(false);
        setFoundText('No voice heard. Sing a little louder, or choose the input.');
      }
      return;
    }

    if (search.current !== request) return;
    if (!res) {
      setIsListening(false);
      setFoundText("Can't listen to the inputs right now. Choose the input instead.");
      return;
    }

    setIsListening(false);
    // Find the device in eligibleDevices
    const devIdx = eligibleDevices.findIndex((d) => d.id === res.device_id);
    if (devIdx >= 0) {
      setSelectedDeviceId(res.device_id);
      setSelectedChannel(res.channel);
      setLitChannel(res.channel);
      setFoundText(`Found your voice on input ${res.channel}.`);
      setZone('buttons');
      setButtonIndex(1); // Focus primary button
    }
  }, [isListening, eligibleDevices, findVoice]);

  // Input actions (scope: 'input-chooser')
  useAction(
    'move',
    (dir) => {
      if (eligibleDevices.length === 0) return;

      if (zone === 'iface') {
        if (isAdjusting) {
          if (dir === 'left') {
            const nextIdx = (selectedDeviceIndex - 1 + eligibleDevices.length) % eligibleDevices.length;
            handleDeviceChange(nextIdx);
          } else if (dir === 'right') {
            const nextIdx = (selectedDeviceIndex + 1) % eligibleDevices.length;
            handleDeviceChange(nextIdx);
          }
          // Up and down do nothing while adjusting
          return;
        }
        if (dir === 'down') {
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
          selectChannel(res.next);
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
    'secondary',
    () => {
      if (currentDevice && !isAdjusting) void handleToggleFindVoice();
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
        if (isAdjusting) {
          finish();
        } else if (currentDevice) {
          begin('interface', { deviceId: currentDevice.id, channel: selectedChannel });
        }
      } else if (zone === 'grid') {
        void handleSaveInput();
      } else if (zone === 'buttons') {
        if (buttonIndex === 0) {
          void handleToggleFindVoice();
        } else {
          void handleSaveInput();
        }
      }
    },
    { scope: 'input-chooser' }
  );

  const handleBack = useCallback(() => {
    if (isAdjustingRef.current) {
      const was = cancel();
      if (was !== undefined) {
        setSelectedDeviceId(was.deviceId);
        setSelectedChannel(was.channel);
      }
      return;
    }
    onClose();
  }, [cancel, onClose]);

  if (!isOpen) return null;

  const title = targetMic ? 'Change input' : 'Add a mic';
  const saveLabel = targetMic ? 'Use this input' : 'Add mic';
  const findLabel = isListening ? 'Stop listening' : 'Find by singing';
  const onFind = zone === 'buttons' && buttonIndex === 0;
  const hints: Hint[] = isAdjusting ? adjustHints() : [];
  if (!isAdjusting) {
    if (eligibleDevices.length) {
      hints.push({ action: 'move', label: 'Navigate' });
      hints.push({ action: 'confirm', label: zone === 'iface' ? 'Change device' : onFind ? findLabel : saveLabel });
      if (!onFind) hints.push({ action: 'secondary', label: findLabel });
    }
    hints.push({ action: 'back', label: 'Close' });
  }

  return (
    <Overlay title={title} scope="input-chooser" onClose={handleBack}>
      <div
        className="enck-veil-card"
        style={{
          width: 1120,
          maxWidth: 1120,
          boxSizing: 'border-box',
        }}
      >
        <div className="flex flex-col gap-2">
          <div className="flex items-center justify-between h-[52px]">
            <h2 className="enck-h2">{title}</h2>
            {device === 'mouse' && (
              <button type="button" className="enc-btn enck-iconbtn is-m" aria-label="Close" onClick={onClose}>
                <Icon name="close" size={26} />
              </button>
            )}
          </div>
          <p role="status" className="text-[var(--enc-text-2)] text-[22px] font-medium m-0">
            {eligibleDevices.length === 0
              ? 'No free inputs. Plug in a mic, then try again.'
              : isListening
                ? 'Listening… Sing a steady note into your mic.'
                : foundText || 'Choose a device and input, or sing to find your mic.'}
          </p>
        </div>

        {eligibleDevices.length === 0 ? (
          <div className="flex justify-end pt-4">
            <Button action="confirm" variant="primary" size="l" focused={true} onClick={onClose}>
              Close
            </Button>
          </div>
        ) : (
          <div className="flex flex-col gap-6">
            {/* Interface Picker Row */}
            <div
              className={`enck-row ${zone === 'iface' ? 'is-focus' : ''} ${isAdjusting ? 'is-adjusting' : ''}`}
              onClick={() => {
                // A click on the row focuses it and starts adjusting (doc-5 §5 rule 3).
                setZone('iface');
                if (!isAdjusting && currentDevice)
                  begin('interface', { deviceId: currentDevice.id, channel: selectedChannel });
              }}
            >
              <Picker
                className="enck-input-picker"
                options={eligibleDevices.map((d) => d.display_name || d.name)}
                value={selectedDeviceIndex}
                onChange={handleDeviceChange}
                focused={zone === 'iface'}
                adjusting={isAdjusting}
                label="Interface"
              />
            </div>

            {/* InputGrid */}
            <div className="flex flex-col gap-4">
              <div className="flex items-center justify-between">
                <b className="text-[24px]">{currentTotalInputs === 1 ? 'Input level' : 'Input levels'}</b>
                <span className="text-[21px] text-[var(--enc-text-2)] font-medium">
                  {currentTotalInputs > 1 && `${freeCount} available`}
                </span>
              </div>
              <InputGrid
                inputs={currentTotalInputs}
                selected={selectedChannel}
                used={usedMap}
                litChannel={litChannel}
                levels={levels}
                focused={zone === 'grid'}
                onSelect={selectChannel}
              />

              {/* Selected input level meter */}
              {currentTotalInputs > 4 && (
                <div className="flex items-center gap-6 text-[24px] font-extrabold text-[var(--enc-ivory)]">
                  <span className="min-w-[120px]">Input {selectedChannel}</span>
                  <div className="flex-1 h-3 rounded-full bg-[var(--enc-raised-2)] overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all duration-75"
                      style={{
                        width: `${Math.round((levels[selectedChannel] ?? 0) * 100)}%`,
                        background: 'var(--enc-ivory)',
                      }}
                    />
                  </div>
                </div>
              )}
            </div>

            {/* Buttons Row */}
            <div className="flex items-center justify-between pt-2">
              <button
                type="button"
                className={`enc-btn enck-button is-secondary is-l ${isListening ? 'is-listening' : ''} ${zone === 'buttons' && buttonIndex === 0 ? 'is-focus' : ''}`}
                onClick={() => {
                  void handleToggleFindVoice();
                }}
              >
                <Icon name="mic" size={28} />
                <span>{findLabel}</span>
              </button>

              <button
                type="button"
                className={`enc-btn enck-button is-primary is-l ${zone === 'buttons' && buttonIndex === 1 ? 'is-focus' : ''}`}
                onClick={() => {
                  void handleSaveInput();
                }}
              >
                {saveLabel}
              </button>
            </div>
          </div>
        )}
      </div>
      {device !== 'mouse' && (
        <div className="absolute inset-x-[96px] bottom-[44px] pointer-events-none">
          <HintBar hints={hints} />
        </div>
      )}
    </Overlay>
  );
}
