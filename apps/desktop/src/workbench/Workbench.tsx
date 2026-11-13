import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { InputRouter } from '../input';
import type { ConfirmButtonSetting } from '../input/types';
import {
  buildAddress,
  buildCanvasAddress,
  ideaKnobs,
  isCanvasAddress,
  isChromeless,
  parseAddress,
  parseCanvasView,
  parsePinParam,
  withIdea,
  withScreen,
  type CanvasView,
  type FrameSpec,
  type WorkbenchState,
} from './address';
import { Canvas, type CanvasOps } from './Canvas';
import { Dock, GlobalSelects } from './Dock';
import { FocusMode } from './FocusMode';
import { FlowMode } from './flow/FlowMode';
import { buildFlowAddress, isFlowAddress, parseFlowAddress, type FlowAddress } from './flow/flowAddress';
import type { WorldId } from './flow/world';
import { useGamepadBridge } from './gamepadBridge';
import { frameSize, inputOverride, readGlobals, rememberedGlobals, rememberGlobals, type GlobalOptions } from './globalOptions';
import {
  addPin,
  duplicatePin,
  layoutCanvas,
  loadPins,
  movePin,
  newPinId,
  removePin,
  renamePin,
  resolveFrame,
  savePins,
  specOf,
  type PinsFile,
} from './pins';
import { getPrototypes, WORKBENCH_MARKER } from './registry';
import './prototypes';
import './workbench.css';

type Mode = 'canvas' | 'focus' | 'flow';

const DOCK_KEY = 'workbench.dockPinned';

/** Whether the dock is pinned up, remembered per browser. Storage may be unavailable; it then starts unpinned. */
function useDockPinned() {
  const [pinned, setPinned] = useState(() => {
    try {
      return window.localStorage.getItem(DOCK_KEY) === 'true';
    } catch {
      return false;
    }
  });
  useEffect(() => {
    try {
      window.localStorage.setItem(DOCK_KEY, String(pinned));
    } catch {
      // Not remembered; the dock still works.
    }
  }, [pinned]);
  return [pinned, setPinned] as const;
}

/** Where a `pin=` address stands: waiting for the pins, opened, or naming a pin that is not there. */
type PinStatus = 'loading' | 'found' | 'missing';

/** Keeps focus and pointer on the chrome, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

export default function Workbench() {
  const prototypes = useMemo(() => getPrototypes(), []);
  const [mode, setMode] = useState<Mode>(() =>
    isFlowAddress(window.location.search) ? 'flow' : isCanvasAddress(window.location.search) ? 'canvas' : 'focus'
  );
  // The flow starts from its address; a new nonce remounts it, so each run has a fresh world and shell.
  const [flow, setFlow] = useState<{ address: FlowAddress; nonce: number }>(() => ({
    address: parseFlowAddress(window.location.search),
    nonce: 0,
  }));
  // The flow's Settings choose the confirm button for its input router; the flow reports it up.
  const [flowConfirm, setFlowConfirm] = useState<ConfirmButtonSetting>('auto');
  const [state, setState] = useState<WorkbenchState | null>(() => parseAddress(window.location.search));
  const [view, setView] = useState<CanvasView | null>(() => parseCanvasView(window.location.search));
  const [pins, setPins] = useState<PinsFile | null>(null);
  const [status, setStatus] = useState('');
  const [pinId] = useState(() => parsePinParam(window.location.search));
  const [chromeless, setChromeless] = useState(() => isChromeless(window.location.search));
  const [pinStatus, setPinStatus] = useState<PinStatus | null>(() => (parsePinParam(window.location.search) ? 'loading' : null));
  // Global options come from the address; an address without them uses the last choice in this browser.
  const [globals, setGlobalsState] = useState<GlobalOptions>(() => readGlobals(new URLSearchParams(window.location.search), rememberedGlobals()));
  const setGlobals = useCallback((next: GlobalOptions) => setGlobalsState(next), []);
  // The last global options in this browser are the default for addresses that don't carry them.
  useEffect(() => rememberGlobals(globals), [globals]);
  const [pinWarnings, setPinWarnings] = useState<string[]>([]);
  const pinsRef = useRef<PinsFile | null>(null);
  const [dockPinned, setDockPinned] = useDockPinned();
  useGamepadBridge();

  // The address always holds the whole configuration, so a reload or a copied link opens the same state.
  // It keeps its pin until that pin has opened, so the pin is not lost before the pins have loaded.
  useEffect(() => {
    if (pinStatus === 'loading' || mode === 'flow') return;
    const hidden = mode === 'focus' && chromeless ? '&chrome=0' : '';
    const next = mode === 'canvas' ? buildCanvasAddress(view, globals) : state ? buildAddress(state, globals) + hidden : '';
    if (next && next !== window.location.search) {
      window.history.replaceState(null, '', next + window.location.hash);
    }
  }, [mode, state, view, pinStatus, chromeless, globals]);

  // Browser Back and Forward move between the overview and the frames opened from it.
  useEffect(() => {
    const onPop = () => {
      const search = window.location.search;
      setChromeless(isChromeless(search));
      setGlobalsState(readGlobals(new URLSearchParams(search), rememberedGlobals()));
      if (isFlowAddress(search)) {
        setFlow((f) => ({ address: parseFlowAddress(search), nonce: f.nonce + 1 }));
        setMode('flow');
        return;
      }
      if (isCanvasAddress(search)) {
        setView((current) => parseCanvasView(search) ?? current);
        setMode('canvas');
        return;
      }
      const next = parseAddress(search);
      if (next) {
        setState(next);
        setMode('focus');
      }
    };
    window.addEventListener('popstate', onPop);
    return () => window.removeEventListener('popstate', onPop);
  }, []);

  // A `pin=` address opens that pin's configuration. A pin gone from its screen's file is reported, not guessed at.
  useEffect(() => {
    if (pinStatus !== 'loading' || !pins || !state) return;
    const proto = prototypes.find((p) => p.id === state.screen);
    const pin = pins[state.screen]?.find((p) => p.id === pinId);
    if (!proto || !pin) {
      setPinWarnings([`pin "${pinId}" is not in pins/${state.screen}.json`]);
      setPinStatus('missing');
      return;
    }
    const frame = resolveFrame(proto, specOf(pin));
    setState({ screen: state.screen, scenario: frame.scenario, idea: frame.idea, knobs: frame.knobs });
    setPinWarnings(frame.warnings.map((w) => `pin "${pin.id}": ${w}`));
    setPinStatus('found');
  }, [pinStatus, pins, state, pinId, prototypes]);

  useEffect(() => {
    let alive = true;
    loadPins()
      .then((loaded) => {
        if (!alive) return;
        pinsRef.current = loaded;
        setPins(loaded);
      })
      .catch(() => alive && setStatus('Could not load pins: is the dev server running?'));
    return () => {
      alive = false;
    };
  }, []);

  /** Applies a change to the pins: shown at once, then written to the screen's file. */
  const commit = useCallback((change: (p: PinsFile) => PinsFile) => {
    const current = pinsRef.current;
    if (!current) return;
    const next = change(current);
    if (next === current) return;
    pinsRef.current = next;
    setPins(next);
    savePins(next).then(
      () => setStatus(''),
      () => setStatus('Pins were not saved: is the dev server running?')
    );
  }, []);

  /** Opens a frame full window. It is a history entry, so Back returns to the overview. */
  const openFrame = useCallback(
    (screen: string, spec: FrameSpec) => {
      setState({ screen, ...spec });
      setMode('focus');
      window.history.pushState(null, '', buildAddress({ screen, ...spec }, globals));
    },
    [globals]
  );

  /** Returns to the overview at the pan and zoom it had. It is a history entry too, so Back leaves it again. */
  /** Play flow: the flow from Library on the Default world, as a history entry so Back returns to the overview. */
  const openFlow = useCallback(() => {
    const address: FlowAddress = { worldId: 'default', screen: 'library' };
    setFlow((f) => ({ address, nonce: f.nonce + 1 }));
    setMode('flow');
    window.history.pushState(null, '', buildFlowAddress(address, globals));
  }, [globals]);

  const restartFlow = useCallback(() => setFlow((f) => ({ address: { worldId: f.address.worldId, screen: 'library' }, nonce: f.nonce + 1 })), []);
  const changeWorld = useCallback((worldId: WorldId) => setFlow((f) => ({ address: { worldId, screen: 'library' }, nonce: f.nonce + 1 })), []);

  const openOverview = useCallback(() => {
    setMode('canvas');
    window.history.pushState(null, '', buildCanvasAddress(view, globals) + window.location.hash);
  }, [view, globals]);

  const canvasOps = useMemo<CanvasOps>(
    () => ({
      onOpen: openFrame,
      onRename: (screen, pinId, text) => commit((p) => renamePin(p, screen, pinId, text)),
      onDuplicate: (screen, pinId) => commit((p) => duplicatePin(p, screen, pinId, newPinId())),
      onUnpin: (screen, pinId) => commit((p) => removePin(p, screen, pinId)),
      onMove: (screen, pinId, to) => commit((p) => movePin(p, screen, pinId, to)),
    }),
    [openFrame, commit]
  );

  const pinCurrent = (label: string) => {
    if (!state) return;
    if (!pinsRef.current) {
      setStatus('Pins are still loading.');
      return;
    }
    commit((p) =>
      addPin(p, state.screen, {
        id: newPinId(),
        label,
        scenario: state.scenario,
        idea: state.idea,
        knobs: { ...state.knobs },
      })
    );
  };

  // The `O` key pins the dock up or lets it hide again in focus mode. It is caught before the InputRouter,
  // which never sees it, so the frame doesn't react to it.
  useEffect(() => {
    if (mode === 'canvas' || chromeless) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.key !== 'o' && e.key !== 'O') || e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      setDockPinned((pinned) => !pinned);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [mode, chromeless, setDockPinned]);

  const layout = useMemo(
    () => (pins ? layoutCanvas(prototypes, pins, frameSize(globals.window)) : null),
    [prototypes, pins, globals.window]
  );
  const proto = prototypes.find((p) => p.id === state?.screen);
  if (!state || !proto) {
    return (
      <div className="wb-empty" data-workbench={WORKBENCH_MARKER}>
        No prototypes are registered.
      </div>
    );
  }

  const statusLine = (
    <span className="wb-status" role="status">
      {status}
    </span>
  );

  return (
    <div
      className={mode !== 'canvas' ? (chromeless ? 'wb-root is-focus is-chromeless' : 'wb-root is-focus') : 'wb-root'}
      data-workbench={WORKBENCH_MARKER}
      data-pin={pinId ?? undefined}
      data-pin-state={pinStatus ?? undefined}
      data-pin-warnings={pinWarnings.join('; ') || undefined}
    >
      {mode === 'canvas' ? (
        <header className="wb-top">
          <span className="wb-title">Workbench</span>
          <button type="button" {...noFocus} onClick={openFlow}>
            Play flow
          </button>
          <GlobalSelects globals={globals} onChange={setGlobals} />
          <span className="wb-hint">Wheel zooms · drag or Space-drag pans · 0 fits · 1 shows 100% · double-click a frame to open it</span>
          {statusLine}
        </header>
      ) : null}
      <div className="wb-body">
        {mode === 'focus' ? (
          <InputRouter {...inputOverride(globals.input)}>
            <FocusMode proto={proto} state={state} chromeless={chromeless} onOverview={openOverview} globals={globals} />
            {chromeless ? null : (
              <Dock
                prototypes={prototypes}
                proto={proto}
                state={state}
                knobs={ideaKnobs(proto, state.idea)}
                pinned={dockPinned}
                status={status || undefined}
                globals={globals}
                onGlobals={setGlobals}
                onScreen={(screen) => setState(withScreen(screen))}
                onScenario={(scenario) => setState({ ...state, scenario })}
                onIdea={(idea) => setState(withIdea(state, idea))}
                onKnob={(id, value) =>
                  setState((prev) =>
                    prev && ideaKnobs(proto, prev.idea).some((k) => k.id === id)
                      ? { ...prev, knobs: { ...prev.knobs, [id]: value } }
                      : prev
                  )
                }
                onPin={pinCurrent}
              />
            )}
          </InputRouter>
        ) : mode === 'flow' ? (
          <InputRouter {...inputOverride(globals.input)} confirmButtonSetting={flowConfirm}>
            <FlowMode
              key={`${flow.address.worldId}/${flow.nonce}`}
              address={flow.address}
              globals={globals}
              pinned={dockPinned}
              onOverview={openOverview}
              onWorld={changeWorld}
              onRestart={restartFlow}
              onGlobals={setGlobals}
              onConfirmButton={setFlowConfirm}
            />
          </InputRouter>
        ) : layout ? (
          <Canvas prototypes={prototypes} layout={layout} view={view} onView={setView} ops={canvasOps} input={globals.input} />
        ) : null}
      </div>
    </div>
  );
}
