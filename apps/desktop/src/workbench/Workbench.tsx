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
import { Canvas, type CanvasCommand } from './Canvas';
import { FocusMode } from './FocusMode';
import { FlowMode } from './flow/FlowMode';
import { buildFlowAddress, isFlowAddress, parseFlowAddress, type FlowAddress } from './flow/flowAddress';
import { useGamepadBridge } from './gamepadBridge';
import { frameSize, inputOverride, readGlobals, rememberedGlobals, rememberGlobals, type GlobalOptions } from './globalOptions';
import { fetchBoardPages, rememberedActive, useBoard, withLegacyPages, type BoardPage } from './board';
import { PageTabs } from './PageTabs';
import { layoutOf, loadPins, resolveFrame, seedItems, specOf, type PinsFile } from './pins';
import { getPrototypes, WORKBENCH_MARKER } from './registry';
import { FrameMenus, OverviewMenus } from './ScreenMenus';
import { TopBar, type BarMode } from './TopBar';
import { MenuProvider } from './TopMenu';
import './prototypes';
import './workbench.css';

type Mode = 'canvas' | 'focus' | 'flow';

/** How long the frame just left stays outlined on the overview. */
const FLASH_MS = 1500;

/** Where a `pin=` address stands: waiting for the pins, opened, or naming a pin that is not there. */
type PinStatus = 'loading' | 'found' | 'missing';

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
  // The overview's pages and frames, from src/workbench/board.json. With no file yet, the first page is seeded from the pins.
  const board = useBoard(() => ({ pages: [{ id: 'overview', name: 'Overview', items: [] }], active: 'overview' }));
  // undefined while board.json loads, null when there is none, 'error' when the dev server could not give it.
  const [filePages, setFilePages] = useState<BoardPage[] | null | 'error' | undefined>(undefined);
  const seeded = useRef(false);
  // Each page keeps its own pan and zoom while the player is on another one.
  const pageViews = useRef(new Map<string, CanvasView>());
  const viewRef = useRef<CanvasView | null>(view);
  viewRef.current = view;
  const lastActive = useRef(board.board.active);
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
  // The canvas key of the frame open full window, so the overview can outline the frame it came from.
  const frameKeyRef = useRef<string | null>(null);
  const [flash, setFlash] = useState<{ key: string } | null>(null);
  // O hides the bar on a single frame and the flow. The overview always shows it.
  const [barShown, setBarShown] = useState(true);
  const [barMiddle, setBarMiddle] = useState<HTMLDivElement | null>(null);
  // A zoom or a new frame from the top bar, for the overview to apply.
  const [command, setCommand] = useState<CanvasCommand | null>(null);
  useGamepadBridge();

  const showBar = !chromeless && (mode === 'canvas' || barShown);

  useEffect(() => {
    let alive = true;
    fetchBoardPages()
      .then((pages) => alive && setFilePages(pages))
      .catch(() => alive && setFilePages('error'));
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (seeded.current || filePages === undefined) return;
    const failed = filePages === 'error';
    if (failed) setStatus('Could not load board.json: changes to pages are not saved.');
    let pages = withLegacyPages(failed || !filePages ? [] : filePages, !failed);
    if (pages.length === 0) {
      if (!pins) return;
      pages = [{ id: 'overview', name: 'Overview', items: seedItems(prototypes, pins, frameSize(globals.window)) }];
    }
    seeded.current = true;
    board.reset({ pages, active: rememberedActive(pages) });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filePages, pins]);

  // Switching page puts the pan and zoom that page had back, or fits it.
  useEffect(() => {
    const active = board.board.active;
    if (active === lastActive.current) return;
    if (viewRef.current) pageViews.current.set(lastActive.current, viewRef.current);
    lastActive.current = active;
    setView(pageViews.current.get(active) ?? null);
  }, [board.board.active]);

  // ⌘Z undoes the last change to the board.
  useEffect(() => {
    if (mode !== 'canvas') return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== 'z' || !(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      const t = e.target;
      if (t instanceof HTMLElement && (t.isContentEditable || t.tagName === 'INPUT' || t.tagName === 'TEXTAREA')) return;
      e.preventDefault();
      board.undo();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [mode, board]);

  // The address always holds the whole configuration, so a reload or a copied link opens the same state.
  // It keeps its pin until that pin has opened, so the pin is not lost before the pins have loaded.
  useEffect(() => {
    if (pinStatus === 'loading' || mode === 'flow') return;
    const chromeParam = mode === 'focus' && chromeless ? '&chrome=0' : '';
    const next = mode === 'canvas' ? buildCanvasAddress(view, globals) : state ? buildAddress(state, globals) + chromeParam : '';
    if (next && next !== window.location.search) {
      // Keeps the entry's state, which holds the frame's canvas key.
      window.history.replaceState(window.history.state, '', next + window.location.hash);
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
        // The address rounds the view. When it is the view already on screen, keep the exact one.
        setView((current) => {
          const parsed = parseCanvasView(search);
          if (!parsed) return current;
          const same =
            current && Math.abs(current.x - parsed.x) < 0.1 && Math.abs(current.y - parsed.y) < 0.1 && Math.abs(current.z - parsed.z) < 1e-4;
          return same ? current : parsed;
        });
        setMode('canvas');
        if (frameKeyRef.current) setFlash({ key: frameKeyRef.current });
        frameKeyRef.current = null;
        return;
      }
      const next = parseAddress(search);
      if (next) {
        frameKeyRef.current = (window.history.state?.frame as string | undefined) ?? null;
        setState(next);
        setMode('focus');
      } else {
        frameKeyRef.current = null;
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
        setPins(loaded);
      })
      .catch(() => alive && setStatus('Could not load pins: is the dev server running?'));
    return () => {
      alive = false;
    };
  }, []);

  /** Opens a frame full window with one click. It is a history entry, so Back returns to the overview. */
  const openFrame = useCallback(
    (key: string, screen: string, spec: FrameSpec) => {
      frameKeyRef.current = key;
      setFlash(null);
      setState({ screen, ...spec });
      setMode('focus');
      window.history.pushState({ frame: key }, '', buildAddress({ screen, ...spec }, globals));
    },
    [globals]
  );

  /** Play flow: the flow from Library on the Default world, as a history entry so Back returns to the overview. */
  const openFlow = useCallback(() => {
    const address: FlowAddress = { screen: 'library' };
    frameKeyRef.current = null;
    setFlow((f) => ({ address, nonce: f.nonce + 1 }));
    setMode('flow');
    window.history.pushState(null, '', buildFlowAddress(address, globals));
  }, [globals]);

  /** The Frame segment: the last frame, as a history entry. */
  const openLastFrame = useCallback(() => {
    if (!state) return;
    frameKeyRef.current = null;
    setMode('focus');
    window.history.pushState(null, '', buildAddress(state, globals));
  }, [state, globals]);

  const restartFlow = useCallback(() => setFlow((f) => ({ address: { screen: 'library' }, nonce: f.nonce + 1 })), []);

  /**
   * Changing the environment: in the flow it restarts the flow from Library, in the new world (as a change of the
   * world did before). Elsewhere it only changes the frames.
   */
  const changeGlobals = useCallback(
    (next: GlobalOptions) => {
      if (mode === 'flow' && JSON.stringify(next.environment) !== JSON.stringify(globals.environment)) {
        setFlow((f) => ({ address: { screen: 'library' }, nonce: f.nonce + 1 }));
      }
      setGlobals(next);
    },
    [mode, globals.environment, setGlobals]
  );

  /** Returns to the overview at the pan and zoom it had. It is a history entry too, so Back leaves it again. */
  const openOverview = useCallback(() => {
    const left = frameKeyRef.current;
    frameKeyRef.current = null;
    if (left) setFlash({ key: left });
    setMode('canvas');
    window.history.pushState(null, '', buildCanvasAddress(view, globals) + window.location.hash);
  }, [view, globals]);

  // The frame just left stays outlined on the overview for FLASH_MS.
  useEffect(() => {
    if (!flash) return;
    const timer = window.setTimeout(() => setFlash(null), FLASH_MS);
    return () => window.clearTimeout(timer);
  }, [flash]);

  // Shift+Escape returns to the overview. Like O, it is caught before the InputRouter, so the frame never sees it;
  // plain Escape still goes to the frame.
  useEffect(() => {
    if (mode === 'canvas' || chromeless) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      openOverview();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [mode, chromeless, openOverview]);

  // The `O` key hides or shows the whole top bar on a single frame and the flow. It is caught before the InputRouter,
  // which never sees it, so the frame doesn't react to it.
  useEffect(() => {
    if (mode === 'canvas' || chromeless) return;
    const onKey = (e: KeyboardEvent) => {
      if ((e.key !== 'o' && e.key !== 'O') || e.metaKey || e.ctrlKey || e.altKey) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      setBarShown((shown) => !shown);
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [mode, chromeless]);

  const frame = useMemo(() => frameSize(globals.window), [globals.window]);
  const layout = useMemo(() => (pins ? layoutOf(board.page.items, frame) : null), [pins, board.page.items, frame]);
  const proto = prototypes.find((p) => p.id === state?.screen);
  if (!state || !proto) {
    return (
      <div className="wb-empty" data-workbench={WORKBENCH_MARKER}>
        No prototypes are registered.
      </div>
    );
  }

  /** The mode the top bar's segmented switch shows. */
  const barMode: BarMode = mode === 'canvas' ? 'overview' : mode === 'focus' ? 'frame' : 'flow';
  /** The bar's segmented switch: each mode opens from the one before. The mode it is already in does nothing. */
  const switchMode = (next: BarMode) => {
    if (next === barMode) return;
    if (next === 'overview') openOverview();
    else if (next === 'frame') openLastFrame();
    else openFlow();
  };

  /** Copy link: the address already holds the state, so the link reopens it. */
  const copyLink = () => {
    const write = navigator.clipboard?.writeText(window.location.href);
    if (!write) {
      setStatus('Could not copy the link');
      return;
    }
    write.then(
      () => setStatus('Link copied'),
      () => setStatus('Could not copy the link')
    );
  };

  const menus =
    mode === 'canvas' ? (
      <OverviewMenus
        prototypes={prototypes}
        pins={pins ?? {}}
        onAdd={(f) => setCommand({ kind: 'add', frame: f })}
        canUndo={board.canUndo}
        onUndo={board.undo}
        zoom={view ? Math.round(view.z * 100) : 100}
        onZoom={setCommand}
      />
    ) : mode === 'focus' ? (
      <FrameMenus
        prototypes={prototypes}
        proto={proto}
        state={state}
        knobs={ideaKnobs(proto, state.idea)}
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
        onCopy={copyLink}
      />
    ) : null;

  const rootClass = ['wb-root', mode !== 'canvas' ? 'is-focus' : '', chromeless ? 'is-chromeless' : '', showBar ? '' : 'is-bar-hidden']
    .filter(Boolean)
    .join(' ');

  return (
    <MenuProvider reduceMotion={globals.motion === 'reduced'} resetKey={mode}>
      <div
        className={rootClass}
        data-workbench={WORKBENCH_MARKER}
        data-pin={pinId ?? undefined}
        data-pin-state={pinStatus ?? undefined}
        data-pin-warnings={pinWarnings.join('; ') || undefined}
      >
        {showBar ? (
          <TopBar
            mode={barMode}
            onMode={switchMode}
            globals={globals}
            onGlobals={changeGlobals}
            status={status || undefined}
            middleRef={setBarMiddle}
          >
            {menus}
          </TopBar>
        ) : null}
        <div className="wb-body">
          {mode === 'focus' ? (
            <InputRouter {...inputOverride(globals.input)}>
              <FocusMode proto={proto} state={state} globals={globals} />
            </InputRouter>
          ) : mode === 'flow' ? (
            <InputRouter {...inputOverride(globals.input)} confirmButtonSetting={flowConfirm}>
              <FlowMode
                key={flow.nonce}
                address={flow.address}
                globals={globals}
                barMiddle={barMiddle}
                onRestart={restartFlow}
                onConfirmButton={setFlowConfirm}
              />
            </InputRouter>
          ) : layout ? (
            <>
              <Canvas
                prototypes={prototypes}
                layout={layout}
                view={view}
                onView={setView}
                command={command}
                onOpen={openFrame}
                input={globals.input}
                environment={globals.environment}
                flash={flash}
                onAdd={board.addItem}
                onMove={board.moveItem}
                onRename={board.renameItem}
                onRemove={board.removeItem}
              />
              <PageTabs
                pages={board.board.pages}
                active={board.board.active}
                onSelect={board.selectPage}
                onAdd={board.addPage}
                onRename={board.renamePage}
                onRemove={board.removePage}
              />
              <div className="wb-canvas-hint">
                Drag the label to move a frame · double-click it to rename · Delete removes · ⌘Z undoes · scroll pans · ⌘/Ctrl +
                wheel zooms · 0 fits · click a frame to open it, Shift+Esc or Back to return
              </div>
            </>
          ) : null}
        </div>
      </div>
    </MenuProvider>
  );
}
