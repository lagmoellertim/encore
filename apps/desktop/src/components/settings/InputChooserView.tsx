import { useState, useEffect, useRef, useMemo, useCallback } from 'react';
import {
  Overlay,
  Picker,
  InputGrid,
  Button,
  Icon,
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
  /** Calls back with the new list when interfaces are plugged in or out while the chooser is open. */
  watchDevices?: (onChange: (devices: AudioDeviceInfo[]) => void) => () => void;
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

export function InputChooserView({
  isOpen,
  targetMic,
  configuredMics,
  loadDevices,
  watchDevices,
  levels: levelsSource,
  listenFreeInputs,
  findVoice,
  onAddMic,
  onChangeInput,
  onAdded,
  onChangedInput,
  onClose,
}: InputChooserViewProps) {
  // null until the first list arrives: "still looking" is not "no inputs"
  const [devices, setDevices] = useState<AudioDeviceInfo[] | null>(null);
  const [showLoading, setShowLoading] = useState(false);
  const [selectedDeviceIndex, setSelectedDeviceIndex] = useState(0);
  const [selectedChannel, setSelectedChannel] = useState(1);
  const [zone, setZone] = useState<'iface' | 'grid' | 'buttons'>('grid');
  const [buttonIndex, setButtonIndex] = useState(1); // default 1 = Add mic / Use this input
  const [isListening, setIsListening] = useState(false);
  const [foundText, setFoundText] = useState<string | null>(null);
  const [litChannel, setLitChannel] = useState<number | null>(null);
  const { adjusting, begin, finish, cancel } = useValueEdit<number>();
  const isAdjusting = zone === 'iface' && adjusting?.id === 'interface';
  const isAdjustingRef = useRef(false);
  isAdjustingRef.current = isAdjusting;

  // Leaving the interface row or closing ends adjusting
  useEffect(() => {
    if (zone !== 'iface' || !isOpen) finish();
  }, [zone, isOpen, finish]);

  const isListeningRef = useRef(false);
  isListeningRef.current = isListening;

  // Fetch audio input devices when opened, then follow plug-ins and unplugs while open
  useEffect(() => {
    if (!isOpen) return;
    let active = true;
    setDevices(null);
    loadDevices()
      .then((devs) => {
        // A change that arrived first is newer than this answer
        if (active) setDevices((prev) => prev ?? devs ?? []);
      })
      .catch((e) => {
        console.warn(e);
        if (active) setDevices((prev) => prev ?? []);
      });
    const stopWatching = watchDevices?.((devs) => {
      if (active) setDevices(devs);
    });
    return () => {
      active = false;
      stopWatching?.();
    };
    // loadDevices and watchDevices are stable for the container's lifetime
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen]);

  // Say "Looking for inputs…" only when the list is slow, so a quick answer doesn't flash it
  useEffect(() => {
    if (!isOpen || devices !== null) {
      setShowLoading(false);
      return;
    }
    const timer = setTimeout(() => setShowLoading(true), 200);
    return () => clearTimeout(timer);
  }, [isOpen, devices]);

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
    return (devices ?? []).filter((d) => {
      if (targetMic && targetMic.device_id === d.id) return true;
      const total = Math.max(1, d.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(d.id, c)) return true;
      }
      return false;
    });
  }, [devices, isTaken, targetMic]);

  const firstFreeInput = useCallback(
    (dev: AudioDeviceInfo): number => {
      const total = Math.max(1, dev.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(dev.id, c)) return c;
      }
      return 1;
    },
    [isTaken]
  );

  // The interface on screen, by id, so a list that changes under it keeps the choice
  const selectedDeviceIdRef = useRef<string | null>(null);
  useEffect(() => {
    if (!isOpen) selectedDeviceIdRef.current = null;
  }, [isOpen]);

  // Choose the starting interface and input once there is one; after that, follow list changes
  useEffect(() => {
    if (!isOpen || eligibleDevices.length === 0) return;

    const keptIdx = eligibleDevices.findIndex((d) => d.id === selectedDeviceIdRef.current);
    if (keptIdx >= 0) {
      // Interfaces came or went, or a mic changed: stay on this interface and input if still free
      setSelectedDeviceIndex(keptIdx);
      const dev = eligibleDevices[keptIdx];
      setSelectedChannel((ch) => {
        const ownInput = targetMic && targetMic.device_id === dev.id && targetMic.channel === ch;
        if (ch <= Math.max(1, dev.max_channels) && (ownInput || !isTaken(dev.id, ch))) return ch;
        return firstFreeInput(dev);
      });
      return;
    }

    let initDevIdx = 0;
    if (targetMic) {
      const idx = eligibleDevices.findIndex((d) => d.id === targetMic.device_id);
      if (idx >= 0) initDevIdx = idx;
    }
    setSelectedDeviceIndex(initDevIdx);

    const dev = eligibleDevices[initDevIdx];
    selectedDeviceIdRef.current = dev.id;
    if (targetMic && targetMic.device_id === dev.id) {
      setSelectedChannel(targetMic.channel);
    } else {
      setSelectedChannel(firstFreeInput(dev));
    }
    setZone('grid');
    setButtonIndex(1);
    setFoundText(null);
    setLitChannel(null);
  }, [isOpen, eligibleDevices, targetMic, isTaken, firstFreeInput]);

  const currentDevice = eligibleDevices[selectedDeviceIndex] as AudioDeviceInfo | undefined;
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

  // Start listening to every free input on open
  useEffect(() => {
    if (!isOpen || !devices || eligibleDevices.length === 0) return;

    const freeTargets: FreeInputTarget[] = [];
    devices.forEach((d) => {
      const total = Math.max(1, d.max_channels);
      for (let c = 1; c <= total; c++) {
        if (!isTaken(d.id, c)) {
          freeTargets.push({ device_id: d.id, channel: c });
        }
      }
    });

    if (freeTargets.length === 0) return;
    return listenFreeInputs(freeTargets);
    // listenFreeInputs is stable for the container's lifetime
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen, devices, eligibleDevices.length, isTaken]);

  // Stepping device
  const handleDeviceChange = useCallback(
    (idx: number) => {
      setSelectedDeviceIndex(idx);
      const nextDev = eligibleDevices[idx];
      if (nextDev) {
        selectedDeviceIdRef.current = nextDev.id;
        setSelectedChannel(firstFreeInput(nextDev));
      }
      setFoundText(null);
    },
    [eligibleDevices, firstFreeInput]
  );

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
      setIsListening(false);
      return;
    }

    setIsListening(true);
    setFoundText(null);

    let res: { device_id: string; channel: number } | null;
    try {
      res = await findVoice();
    } catch {
      // Timed out with no voice, or the lease was released
      if (isListeningRef.current) {
        setIsListening(false);
        setFoundText('No voice heard. Sing a little louder, or choose the input.');
      }
      return;
    }

    if (!res) {
      setIsListening(false);
      setFoundText("Can't listen to the inputs right now. Choose the input instead.");
      return;
    }

    if (!isListeningRef.current) return; // User stopped listening in the meantime

    setIsListening(false);
    // Find the device in eligibleDevices
    const devIdx = eligibleDevices.findIndex((d) => d.id === res.device_id);
    if (devIdx >= 0) {
      selectedDeviceIdRef.current = res.device_id;
      setSelectedDeviceIndex(devIdx);
      setSelectedChannel(res.channel);
      setLitChannel(res.channel);
      const devName = eligibleDevices[devIdx].display_name || eligibleDevices[devIdx].name;
      setFoundText(`Found ${devName} · Input ${res.channel}`);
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
      if (devices === null) return; // Still looking: B closes
      if (eligibleDevices.length === 0) {
        onClose();
        return;
      }
      if (zone === 'iface') {
        if (isAdjusting) {
          finish();
        } else {
          begin('interface', selectedDeviceIndex);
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
        handleDeviceChange(was);
      }
      return;
    }
    onClose();
  }, [cancel, handleDeviceChange, onClose]);

  if (!isOpen) return null;

  const title = targetMic ? 'Change input' : 'Add a mic';
  const isLoading = devices === null;
  const subtitle = isLoading
    ? showLoading
      ? 'Looking for inputs…'
      : '\u00a0'
    : eligibleDevices.length === 0
      ? 'No free inputs. Plug in a mic and it shows up here.'
      : 'Choose the interface and input your mic is plugged into.';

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
          <h2 className="enck-h2">{title}</h2>
          <p className="text-[var(--enc-text-3)] text-[22px] font-medium m-0">{subtitle}</p>
        </div>

        {isLoading ? null : eligibleDevices.length === 0 ? (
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
                if (!isAdjusting) begin('interface', selectedDeviceIndex);
              }}
            >
              <span className="text-[24px] font-bold text-[var(--enc-ivory)]">Interface</span>
              <Picker
                options={eligibleDevices.map((d) => d.display_name || d.name)}
                value={selectedDeviceIndex}
                onChange={handleDeviceChange}
                focused={zone === 'iface'}
                adjusting={isAdjusting}
                label="Interface"
              />
              <span className="text-[21px] text-[var(--enc-text-3)] font-medium">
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
            </div>

            {/* Status / feedback line */}
            <p className="m-0 text-[21px] font-bold text-[var(--enc-text-2)] min-h-[28px]">
              {foundText ? foundText : isListening ? 'Sing into the mic you want to add.' : ' '}
            </p>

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
                <span>{isListening ? 'Listening… sing into the mic' : 'Find by singing'}</span>
              </button>

              <button
                type="button"
                className={`enc-btn enck-button is-primary is-l ${zone === 'buttons' && buttonIndex === 1 ? 'is-focus' : ''}`}
                onClick={() => {
                  void handleSaveInput();
                }}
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
