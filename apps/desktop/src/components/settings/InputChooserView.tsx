import { useState, useEffect, useRef, useMemo, useCallback, type CSSProperties, type ReactNode } from 'react';
import {
  Overlay,
  Picker,
  InputTiles,
  inputTileLayout,
  Button,
  Icon,
  moveInputGrid,
  useValueEdit,
  type MicColor,
} from '../../design-system/encore';
import { useAction } from '../../input';
import type { AudioDeviceInfo, FreeInputTarget, Mic } from '../viewTypes';
import { useSource, type Source } from '../../lib/source';

/**
 * How the chooser offers Find by singing, the usual way to add a mic. A design exploration: the workbench switches
 * between them until one is chosen. button: today's secondary button. listen: listens from the start, a live line
 * on top. banner: a large Find by singing button on top, choosing by hand below it. screen: opens on a singing
 * screen; choosing by hand is a step away.
 */
export type FindBySinging = 'button' | 'listen' | 'banner' | 'screen';

export interface InputChooserViewProps {
  /** How Find by singing is offered (default: button). */
  singing?: FindBySinging;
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
  singing = 'button',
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
  const [zone, setZone] = useState<'sing' | 'iface' | 'grid' | 'buttons'>('grid');
  const [buttonIndex, setButtonIndex] = useState(1); // default 1 = Add mic / Use this input
  const [isListening, setIsListening] = useState(false);
  const [foundText, setFoundText] = useState<string | null>(null);
  const [litChannel, setLitChannel] = useState<number | null>(null);
  // What singing found, for the variants that show it on their own (listen, banner, screen)
  const [found, setFound] = useState<{ device: string; channel: number } | null>(null);
  const [heardNothing, setHeardNothing] = useState(false);
  const [cantListen, setCantListen] = useState(false);
  // listen: someone chose by hand or stopped, so it doesn't start again on its own
  const [stopped, setStopped] = useState(false);
  // screen: the singing screen, or choosing by hand
  const [stage, setStage] = useState<'sing' | 'choose'>('sing');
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
    // Singing is how most mics are added, so its control has the focus first
    setZone(singing === 'banner' || singing === 'button' ? 'sing' : singing === 'screen' ? 'buttons' : 'grid');
    setButtonIndex(singing === 'screen' ? 0 : 1);
    setFoundText(null);
    setLitChannel(null);
    setFound(null);
    setHeardNothing(false);
    setCantListen(false);
    setStopped(false);
    setStage('sing');
    // singing is fixed for the dialog's lifetime
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen, eligibleDevices, targetMic, isTaken, firstFreeInput]);

  // Closing stops listening
  useEffect(() => {
    if (!isOpen) setIsListening(false);
  }, [isOpen]);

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

  // The number of the mic on each taken input of the current device, so its tile can name it
  const usedByMap = useMemo<Record<number, number>>(() => {
    if (!currentDevice) return {};
    const map: Record<number, number> = {};
    for (const m of configuredMics) {
      if (targetMic && m.number === targetMic.number) continue;
      if (m.device_id === currentDevice.id) map[m.channel] = m.number;
    }
    return map;
  }, [currentDevice, configuredMics, targetMic]);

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
      setFound(null);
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
    setFound(null);
    setHeardNothing(false);

    let res: { device_id: string; channel: number } | null;
    try {
      res = await findVoice();
    } catch {
      // Timed out with no voice, or the lease was released
      if (isListeningRef.current) {
        setIsListening(false);
        setHeardNothing(true);
        if (singing === 'button') setFoundText('No voice heard. Sing a little louder, or choose the input.');
      }
      return;
    }

    if (!res) {
      setIsListening(false);
      setCantListen(true);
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
      setFound({ device: devName, channel: res.channel });
      setZone('buttons');
      setButtonIndex(1); // Focus primary button
    }
  }, [isListening, eligibleDevices, findVoice, singing]);

  // listen, and screen's singing step: listen as soon as there are inputs, and again after a quiet stretch
  const autoListen = singing === 'listen' || (singing === 'screen' && stage === 'sing');
  useEffect(() => {
    if (!isOpen || !autoListen || isListening || found || cantListen || stopped) return;
    if (!devices || eligibleDevices.length === 0) return;
    const timer = setTimeout(() => void handleToggleFindVoice(), 250);
    return () => clearTimeout(timer);
  }, [
    isOpen,
    autoListen,
    isListening,
    found,
    cantListen,
    stopped,
    devices,
    eligibleDevices.length,
    handleToggleFindVoice,
  ]);

  // Choosing by hand while listen listens stops it: a voice found later would jump away from the choice
  const choseByHand = useCallback(() => {
    if (singing !== 'listen') return;
    setStopped(true);
    setIsListening(false);
  }, [singing]);

  // Listen again from the start (listen's line, banner's button, screen's singing step)
  const listenAgain = useCallback(() => {
    setFound(null);
    setHeardNothing(false);
    setCantListen(false);
    setStopped(false);
    setLitChannel(null);
    if (singing !== 'listen' && singing !== 'screen') void handleToggleFindVoice();
  }, [singing, handleToggleFindVoice]);

  // The buttons at the bottom: 0 the secondary (Find by singing, or Choose the input yourself), 1 Add mic
  const singStep = singing === 'screen' && stage === 'sing';
  // button: Find by singing sits above the interface picker, so only screen keeps a button beside Add mic
  const hasSecondary = singing === 'screen';
  const hasPrimary = !singStep || found !== null;
  const hasSingZone = singing === 'listen' || singing === 'banner' || singing === 'button';

  // The loudest free input, for the singing pulse
  const loudest = useMemo(() => {
    let max = 0;
    for (const d of eligibleDevices) {
      const lv = allLevels[d.id] ?? {};
      for (const [ch, v] of Object.entries(lv)) {
        if (!isTaken(d.id, Number(ch)) && v > max) max = v;
      }
    }
    return max;
  }, [eligibleDevices, allLevels, isTaken]);

  const handleSecondary = useCallback(() => {
    if (singing === 'button') {
      void handleToggleFindVoice();
    } else if (singing === 'screen' && stage === 'sing') {
      setIsListening(false);
      setStage('choose');
      setZone('grid');
    } else if (singing === 'screen') {
      setStage('sing');
      listenAgain();
      setZone('buttons');
      setButtonIndex(0);
    }
  }, [singing, stage, handleToggleFindVoice, listenAgain]);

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
        } else if (dir === 'up' && hasSingZone) {
          setZone('sing');
        }
      } else if (zone === 'sing') {
        if (dir === 'down') setZone('iface');
      } else if (zone === 'grid') {
        const columns = inputTileLayout(currentTotalInputs).columns;
        const res = moveInputGrid(selectedChannel, dir, currentTotalInputs, usedMap, columns);
        if (res.leave === 'up') {
          setZone('iface');
        } else if (res.leave === 'down') {
          setZone('buttons');
          setButtonIndex(hasSecondary ? 0 : 1);
        } else if (res.next !== selectedChannel) {
          setSelectedChannel(res.next);
          choseByHand();
        }
      } else if (zone === 'buttons') {
        if (dir === 'left' && hasSecondary) {
          setButtonIndex(0);
        } else if (dir === 'right' && hasPrimary) {
          setButtonIndex(1);
        } else if (dir === 'up' && !singStep) {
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
      } else if (zone === 'sing') {
        if (singing === 'button') {
          void handleToggleFindVoice();
        } else if (singing === 'banner' && isListening) {
          setIsListening(false);
        } else {
          listenAgain();
        }
      } else if (zone === 'grid') {
        void handleSaveInput();
      } else if (zone === 'buttons') {
        if (buttonIndex === 0) {
          handleSecondary();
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
      : singing === 'button' || (singing === 'screen' && stage === 'choose')
        ? 'Choose the interface and input your mic is plugged into.'
        : singing === 'screen'
          ? found
            ? 'The input you sang into.'
            : 'Every free input is listening.'
          : 'Sing into your mic, or choose its input yourself.';

  const pickerRow = (
    <div
      className={`enck-row ${zone === 'iface' ? 'is-focus' : ''} ${isAdjusting ? 'is-adjusting' : ''}`}
      // Even padding on both sides, so the name and dots sit on the card's center line
      style={{ paddingInline: 20 }}
      onClick={() => {
        // A click on the row focuses it and starts adjusting (doc-5 §5 rule 3).
        setZone('iface');
        if (!isAdjusting) begin('interface', selectedDeviceIndex);
      }}
    >
      <Picker
        fill
        options={eligibleDevices.map((d) => d.display_name || d.name)}
        value={selectedDeviceIndex}
        onChange={(i) => {
          handleDeviceChange(i);
          choseByHand();
        }}
        focused={zone === 'iface'}
        adjusting={isAdjusting}
        label="Interface"
      />
    </div>
  );

  const tiles = (
    <InputTiles
      inputs={currentTotalInputs}
      selected={selectedChannel}
      used={usedMap}
      usedBy={usedByMap}
      litChannel={litChannel}
      levels={levels}
      focused={zone === 'grid'}
      onSelect={(ch) => {
        setSelectedChannel(ch);
        setZone('grid');
        choseByHand();
      }}
    />
  );

  const primaryButton = (
    <button
      type="button"
      className={`enc-btn enck-button is-primary is-l ${zone === 'buttons' && buttonIndex === 1 ? 'is-focus' : ''}`}
      onClick={() => {
        void handleSaveInput();
      }}
    >
      {targetMic ? 'Use this input' : 'Add mic'}
    </button>
  );

  const secondaryLabel =
    singing === 'button'
      ? isListening
        ? 'Listening… sing into the mic'
        : 'Find by singing'
      : singStep
        ? 'Choose the input yourself'
        : 'Find by singing';
  const secondaryButton = (
    <button
      type="button"
      className={`enc-btn enck-button is-secondary is-l ${singing === 'button' && isListening ? 'is-listening' : ''} ${zone === 'buttons' && buttonIndex === 0 ? 'is-focus' : ''}`}
      onClick={handleSecondary}
    >
      {singStep ? null : <Icon name="mic" size={28} />}
      <span>{secondaryLabel}</span>
    </button>
  );

  const buttonsRow = (
    <div className="flex items-center justify-between pt-2">
      {hasSecondary ? secondaryButton : <span />}
      {hasPrimary ? primaryButton : <span />}
    </div>
  );

  const foundName = found ? `Input ${found.channel}` : '';

  let body: ReactNode;
  if (singing === 'listen') {
    // A live line on top: listening from the start, then what it found
    const lineTitle = isListening
      ? 'Sing into the mic you want to add'
      : found
        ? `Found ${foundName}`
        : cantListen
          ? "Can't listen to the inputs right now"
          : 'Not listening';
    const lineSub = isListening
      ? 'Or choose its input below'
      : found
        ? found.device
        : cantListen
          ? 'Choose the input below'
          : 'You chose the input yourself';
    body = (
      <div className="flex flex-col gap-6">
        <div
          className={`enck-row enck-sing-line ${zone === 'sing' ? 'is-focus' : ''}`}
          onClick={() => {
            setZone('sing');
            if (!isListening) listenAgain();
          }}
        >
          <SingDisc state={isListening ? 'listening' : found ? 'found' : 'idle'} level={loudest} size={56} />
          <span className="enck-sing-text">
            <b>{lineTitle}</b>
            <span>{lineSub}</span>
          </span>
          {isListening ? null : <span className="enck-sing-action">Listen again</span>}
        </div>
        {pickerRow}
        {tiles}
        {buttonsRow}
      </div>
    );
  } else if (singing === 'banner') {
    // A large Find by singing button on top; choosing by hand underneath
    const heroTitle = isListening ? 'Listening…' : found ? `Found ${foundName}` : 'Find by singing';
    const heroSub = isListening
      ? 'Sing into the mic you want to add'
      : found
        ? `${found.device} · Press to listen again`
        : cantListen
          ? "Can't listen to the inputs right now"
          : heardNothing
            ? 'No voice heard. Sing a little louder and try again.'
            : 'Sing into your mic and it is found for you';
    body = (
      <div className="flex flex-col gap-6">
        <button
          type="button"
          className={`enc-btn enck-sing-hero ${isListening ? 'is-listening' : ''} ${zone === 'sing' ? 'is-focus' : ''}`}
          onClick={() => {
            setZone('sing');
            if (isListening) setIsListening(false);
            else listenAgain();
          }}
        >
          <SingDisc state={isListening ? 'listening' : found ? 'found' : 'idle'} level={loudest} size={72} />
          <span className="enck-sing-text">
            <b>{heroTitle}</b>
            <span>{heroSub}</span>
          </span>
        </button>
        <p className="enck-sing-or">Or choose the input yourself</p>
        {pickerRow}
        {tiles}
        {buttonsRow}
      </div>
    );
  } else if (singing === 'screen' && stage === 'sing') {
    // A screen of its own: one big listening mic
    const bigTitle = found
      ? `Found ${foundName}`
      : cantListen
        ? "Can't listen to the inputs right now"
        : 'Sing into the mic you want to add';
    const bigSub = found ? found.device : cantListen ? 'Choose the input yourself' : 'Any free input, on any interface';
    body = (
      <div className="flex flex-col gap-6">
        <div className="enck-sing-stage">
          <SingDisc state={isListening ? 'listening' : found ? 'found' : 'idle'} level={loudest} size={140} />
          <b>{bigTitle}</b>
          <span>{bigSub}</span>
        </div>
        {buttonsRow}
      </div>
    );
  } else if (singing === 'button') {
    // Find by singing first, with what it heard beside it; then the interface and its inputs
    body = (
      <div className="flex flex-col gap-6">
        <button
          type="button"
          className={`enc-btn enck-row enck-sing-line ${zone === 'sing' ? 'is-focus' : ''}`}
          onClick={() => {
            setZone('sing');
            void handleToggleFindVoice();
          }}
        >
          <SingDisc state={isListening ? 'listening' : found ? 'found' : 'idle'} level={loudest} size={56} />
          <span className="enck-sing-text">
            <b>{isListening ? 'Listening…' : found ? `Found ${foundName}` : 'Find by singing'}</b>
            <span>
              {isListening
                ? 'Sing into the mic you want to add'
                : found
                  ? found.device
                  : cantListen
                    ? "Can't listen to the inputs right now. Choose the input below."
                    : heardNothing
                      ? 'No voice heard. Sing a little louder, or choose the input below.'
                      : 'Sing into your mic and it is found for you'}
            </span>
          </span>
          <span className="enck-sing-action">{isListening ? 'Stop' : found ? 'Listen again' : 'Start'}</span>
        </button>
        <p className="enck-sing-divider">or choose the input yourself</p>
        {pickerRow}
        {tiles}
        {buttonsRow}
      </div>
    );
  } else {
    body = (
      <div className="flex flex-col gap-6">
        {pickerRow}
        {tiles}
        {/* Status / feedback line */}
        <p className="m-0 text-[21px] font-bold text-[var(--enc-text-2)] min-h-[28px]">
          {foundText ? foundText : isListening ? 'Sing into the mic you want to add.' : ' '}
        </p>
        {buttonsRow}
      </div>
    );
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
          body
        )}
      </div>
    </Overlay>
  );
}

/**
 * The singing mic: a disc with the mic, and while listening a ring that breathes and swells with the loudest free
 * input. Found: a check.
 */
function SingDisc({ state, level, size }: { state: 'listening' | 'found' | 'idle'; level: number; size: number }) {
  return (
    <span
      className={`enck-sing-disc is-${state}`}
      style={{ width: size, height: size, '--level': Math.min(1, Math.max(0, level)) } as CSSProperties}
      aria-hidden="true"
    >
      {state === 'listening' ? <i className="enck-sing-ring" /> : null}
      <Icon name={state === 'found' ? 'check' : 'mic'} size={Math.round(size * 0.46)} strokeWidth={2.4} />
    </span>
  );
}
