import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { InputRouter } from '../input';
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
import { FocusMode } from './FocusMode';
import { useGamepadBridge } from './gamepadBridge';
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

type Mode = 'canvas' | 'focus';
/** Where a `pin=` address stands: waiting for pins.json, opened, or naming a pin that is not there. */
type PinStatus = 'loading' | 'found' | 'missing';

/** Keeps focus and pointer on the chrome, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

export default function Workbench() {
  const prototypes = useMemo(() => getPrototypes(), []);
  const [mode, setMode] = useState<Mode>(() => (isCanvasAddress(window.location.search) ? 'canvas' : 'focus'));
  const [state, setState] = useState<WorkbenchState | null>(() => parseAddress(window.location.search));
  const [view, setView] = useState<CanvasView | null>(() => parseCanvasView(window.location.search));
  const [pins, setPins] = useState<PinsFile | null>(null);
  const [status, setStatus] = useState('');
  const [label, setLabel] = useState('');
  const [pinId] = useState(() => parsePinParam(window.location.search));
  const [chromeless] = useState(() => isChromeless(window.location.search));
  const [pinStatus, setPinStatus] = useState<PinStatus | null>(() => (parsePinParam(window.location.search) ? 'loading' : null));
  const [pinWarnings, setPinWarnings] = useState<string[]>([]);
  const pinsRef = useRef<PinsFile | null>(null);
  useGamepadBridge();

  // The address always holds the whole configuration, so a reload or a copied link opens the same state.
  // It keeps its pin until that pin has opened, so the pin is not lost before pins.json has loaded.
  useEffect(() => {
    if (pinStatus === 'loading') return;
    const hidden = mode === 'focus' && chromeless ? '&chrome=0' : '';
    const next = mode === 'canvas' ? buildCanvasAddress(view) : state ? buildAddress(state) + hidden : '';
    if (next && next !== window.location.search) {
      window.history.replaceState(null, '', next + window.location.hash);
    }
  }, [mode, state, view, pinStatus, chromeless]);

  // A `pin=` address opens that pin's configuration. A pin gone from pins.json is reported, not guessed at.
  useEffect(() => {
    if (pinStatus !== 'loading' || !pins || !state) return;
    const proto = prototypes.find((p) => p.id === state.screen);
    const pin = pins[state.screen]?.find((p) => p.id === pinId);
    if (!proto || !pin) {
      setPinWarnings([`pin "${pinId}" is not in pins.json for ${state.screen}`]);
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

  /** Applies a change to pins.json: shown at once, then written to the file. */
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

  const openFrame = useCallback((screen: string, spec: FrameSpec) => {
    setState({ screen, ...spec });
    setMode('focus');
  }, []);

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

  const pinCurrent = () => {
    if (!state) return;
    if (!pinsRef.current) {
      setStatus('Pins are still loading.');
      return;
    }
    const text = label.trim();
    commit((p) =>
      addPin(p, state.screen, {
        id: newPinId(),
        label: text,
        scenario: state.scenario,
        idea: state.idea,
        knobs: { ...state.knobs },
      })
    );
    setLabel('');
  };

  const layout = useMemo(() => (pins ? layoutCanvas(prototypes, pins) : null), [prototypes, pins]);
  const proto = prototypes.find((p) => p.id === state?.screen);
  if (!state || !proto) {
    return (
      <div className="wb-empty" data-workbench={WORKBENCH_MARKER}>
        No prototypes are registered.
      </div>
    );
  }

  return (
    <div
      className={mode === 'focus' && chromeless ? 'wb-root is-chromeless' : 'wb-root'}
      data-workbench={WORKBENCH_MARKER}
      data-pin={pinId ?? undefined}
      data-pin-state={pinStatus ?? undefined}
      data-pin-warnings={pinWarnings.join('; ') || undefined}
    >
      {mode === 'focus' && chromeless ? null : (
      <header className="wb-top">
        <div className="wb-modes" role="group" aria-label="Mode">
          <button
            type="button"
            {...noFocus}
            className={mode === 'canvas' ? 'on' : undefined}
            aria-pressed={mode === 'canvas'}
            onClick={() => setMode('canvas')}
          >
            Canvas
          </button>
          <button
            type="button"
            {...noFocus}
            className={mode === 'focus' ? 'on' : undefined}
            aria-pressed={mode === 'focus'}
            onClick={() => setMode('focus')}
          >
            Focus
          </button>
        </div>
        {mode === 'focus' ? (
          <div className="wb-pin">
            <input
              type="text"
              className="wb-text wb-pin-label"
              aria-label="Pin label"
              placeholder="Label (optional)"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              onKeyDown={(e) => {
                // Typing here is not input for the frame: keep keys away from the InputRouter.
                e.nativeEvent.stopPropagation();
                if (e.key === 'Enter') pinCurrent();
                if (e.key === 'Escape') e.currentTarget.blur();
              }}
            />
            <button type="button" {...noFocus} onClick={pinCurrent}>
              Pin this frame
            </button>
          </div>
        ) : (
          <span className="wb-hint">Wheel zooms · drag or Space-drag pans · 0 fits · 1 shows 100%</span>
        )}
        <span className="wb-status" role="status">
          {status}
        </span>
      </header>
      )}
      <div className="wb-body">
        {mode === 'focus' ? (
          <InputRouter>
            <FocusMode
              chromeless={chromeless}
              prototypes={prototypes}
              proto={proto}
              state={state}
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
            />
          </InputRouter>
        ) : layout ? (
          <Canvas prototypes={prototypes} layout={layout} view={view} onView={setView} ops={canvasOps} />
        ) : null}
      </div>
    </div>
  );
}
