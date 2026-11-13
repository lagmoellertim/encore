import { memo, startTransition, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { InputRouter } from '../input';
import { type CanvasView, type FrameSpec } from './address';
import { Frame } from './Frame';
import { environmentProps, FrameContent } from './FrameContent';
import { inputOverride, type Environment, type InputOption } from './globalOptions';
import { FramePausedContext } from './paused';
import {
  defaultSpec,
  LABEL_H,
  resolveFrame,
  specOf,
  type CanvasItem,
  type CanvasLayout,
  type Pin,
} from './pins';
import type { PrototypeDef } from './registry';

const MIN_ZOOM = 0.03;
const MAX_ZOOM = 2;
const DRAG_THRESHOLD_PX = 4;
/** Frames this far (canvas units) outside the viewport still count as visible. */
const CULL_MARGIN = 240;
/** A frame narrower than this on screen shows its still, not the live screen. */
const LIVE_MIN_PX = 240;
/** Most frames that show their live screen at once. */
const LIVE_LIMIT = 24;
/** Live frames mounted per animation frame, nearest the centre of the view first. */
const MOUNT_PER_FRAME = 2;
/** A gesture that has been still this long hands its view to React state and the address. */
const SETTLE_MS = 200;
/** During a gesture, culling and the level of detail are worked out at most this often. */
const FOCUS_MS = 250;
/** One wheel line, in pixels. */
const LINE_PX = 16;
/** Zoom step for + and -. */
const KEY_ZOOM = 1.25;

/** A request from the top bar's Zoom and Screens menus, applied once per new object. */
export type CanvasCommand = { kind: 'fit' } | { kind: 'zoom'; z: number } | { kind: 'row'; screen: string };

/** Where a jumped-to row's title sits from the top-left of the viewport, in screen pixels. */
const ROW_MARGIN_PX = 48;

export interface CanvasProps {
  prototypes: PrototypeDef<any>[];
  layout: CanvasLayout;
  view: CanvasView | null;
  onView: (view: CanvasView) => void;
  /** A zoom or a jump to a row from the top bar. */
  command?: CanvasCommand | null;
  /** Opens a frame full window, given its canvas key. The callback stays the same between renders. */
  onOpen: (key: string, screen: string, spec: FrameSpec) => void;
  /** The input the frames show their glyphs for. */
  input: InputOption;
  /** The environment (mics, library, names) the frames show. */
  environment: Environment;
  /** The frame just left for the overview, outlined for a moment. A new object each time, so a repeat shows again. */
  flash: { key: string } | null;
}

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

/** The view that shows the whole layout, centred in a viewport of vw by vh. */
function fitView(width: number, height: number, vw: number, vh: number): CanvasView {
  const z = clamp(Math.min(vw / width, vh / height) * 0.96, MIN_ZOOM, MAX_ZOOM);
  return { z, x: (vw - width * z) / 2, y: (vh - height * z) / 2 };
}

/** The spec a frame opens with: its pin's values checked against the prototype, or the screen's default. */
function frameSpecOf(proto: PrototypeDef<any>, pin: Pin | undefined): FrameSpec {
  const resolved = resolveFrame(proto, pin ? specOf(pin) : defaultSpec(proto));
  return { scenario: resolved.scenario, idea: resolved.idea, knobs: resolved.knobs };
}

/** The frame under a point on screen, if any. */
function frameKeyAt(x: number, y: number): string | undefined {
  for (const el of document.elementsFromPoint(x, y)) {
    const key = (el as HTMLElement).dataset?.frameId;
    if (key) return key;
  }
  return undefined;
}

/** The view the frames are laid out for: it is read at most every FOCUS_MS during a gesture, and at once after it. */
interface Focus {
  view: CanvasView;
  w: number;
  h: number;
}

interface Plan {
  /** Frames inside the viewport, with the margin: their bodies are drawn (a still or a live screen). */
  visible: Set<string>;
  /** Live frames wanted now, nearest the view centre first, at most LIVE_LIMIT. */
  order: string[];
  live: Set<string>;
}

/** Which frames are visible, and which of them should be live: big enough on screen, nearest the centre. */
function planFrames(layout: CanvasLayout, { view, w, h }: Focus): Plan {
  const x0 = -view.x / view.z - CULL_MARGIN;
  const y0 = -view.y / view.z - CULL_MARGIN;
  const x1 = (w - view.x) / view.z + CULL_MARGIN;
  const y1 = (h - view.y) / view.z + CULL_MARGIN;
  const cx = (w / 2 - view.x) / view.z;
  const cy = (h / 2 - view.y) / view.z;
  const fw = layout.frame.width;
  const fh = LABEL_H + layout.frame.height;
  const visible = new Set<string>();
  const near: { key: string; d: number }[] = [];
  for (const item of layout.items) {
    if (!(item.x < x1 && item.x + fw > x0 && item.y < y1 && item.y + fh > y0)) continue;
    visible.add(item.key);
    if (fw * view.z >= LIVE_MIN_PX) {
      near.push({ key: item.key, d: Math.hypot(item.x + fw / 2 - cx, item.y + LABEL_H + layout.frame.height / 2 - cy) });
    }
  }
  near.sort((a, b) => a.d - b.d);
  const order = near.slice(0, LIVE_LIMIT).map((n) => n.key);
  return { visible, order, live: new Set(order) };
}

/** The body of a frame. Memoised, so panning and zooming don't redraw the screen inside it. */
const FrameBody = memo(function FrameBody({
  proto,
  spec,
  frame,
  input,
  environment,
}: {
  proto: PrototypeDef<any>;
  spec: FrameSpec;
  frame: { width: number; height: number };
  input: InputOption;
  environment: Environment;
}) {
  return (
    <FramePausedContext.Provider value={true}>
      <InputRouter enabled={false} {...inputOverride(input)}>
        <Frame reduceMotion width={frame.width} height={frame.height}>
          <FrameContent proto={proto} spec={spec} environment={environment} />
        </Frame>
      </InputRouter>
    </FramePausedContext.Provider>
  );
});

/** A frame's still: its captured image from pnpm capture --workbench, or a card when there is none. */
function FrameStill({
  screen,
  pinId,
  title,
  label,
  scenario,
}: {
  screen: string;
  pinId?: string;
  title: string;
  label?: string;
  scenario: string;
}) {
  const [failed, setFailed] = useState(false);
  if (pinId && !failed) {
    return (
      <img
        className="wb-still"
        src={`/__workbench/thumbs/${encodeURIComponent(screen)}/${encodeURIComponent(pinId)}.webp`}
        alt=""
        decoding="async"
        draggable={false}
        onError={() => setFailed(true)}
      />
    );
  }
  return (
    <div className="wb-still-card">
      <strong>{title}</strong>
      {label ? <span>{label}</span> : null}
      <span>{scenario}</span>
    </div>
  );
}

interface CanvasFrameProps {
  item: CanvasItem;
  proto: PrototypeDef<any>;
  visible: boolean;
  live: boolean;
  frame: { width: number; height: number };
  input: InputOption;
  environment: Environment;
  flashing: boolean;
}

/** A frame with its label line. Frames take no input of their own: the canvas opens them on a click. */
const CanvasFrame = memo(function CanvasFrame({ item, proto, visible, live, frame, input, environment, flashing }: CanvasFrameProps) {
  const { pin } = item;
  const spec = useMemo(() => (pin ? specOf(pin) : defaultSpec(proto)), [pin, proto]);
  const resolved = useMemo(() => resolveFrame(proto, spec), [proto, spec]);
  const frameSpec = useMemo<FrameSpec>(
    () => ({ scenario: resolved.scenario, idea: resolved.idea, knobs: resolved.knobs }),
    [resolved]
  );
  // The environment may change the frame's data: the frame then says so with the env tag, and shows no still.
  const overridden = useMemo(
    () => (proto.environment && environment ? (environmentProps(proto, resolved.scenario, environment)?.overridden ?? false) : false),
    [proto, resolved.scenario, environment]
  );

  const detail = [resolved.ideaLabel, resolved.scenarioLabel, ...resolved.changed].join(' · ');

  return (
    <div
      className={flashing ? 'wb-frame is-flash' : 'wb-frame'}
      data-frame
      data-frame-id={item.key}
      style={{ left: item.x, top: item.y, width: frame.width, height: LABEL_H + frame.height }}
    >
      <div className="wb-frame-head" style={{ height: LABEL_H }}>
        <span className="wb-frame-label">
          {pin?.label ? <strong>{pin.label}</strong> : null}
          {overridden ? <span className="wb-env-tag" title="The environment changes this frame's data">env</span> : null}
          <span>{detail}</span>
          {resolved.warnings.length > 0 ? <span className="wb-frame-warn">Warning: {resolved.warnings.join('; ')}</span> : null}
        </span>
        <span className="wb-frame-open" aria-hidden="true">Open</span>
      </div>
      {/* inert: canvas frames take no input, and nothing inside them can take focus and scroll the canvas. */}
      <div className="wb-frame-body" style={{ top: LABEL_H, width: frame.width, height: frame.height }} inert>
        {visible && resolved.missing ? (
          <div className="wb-missing">
            The idea for this frame no longer exists. Open another idea, or fix the pin in its pins JSON file.
          </div>
        ) : visible && live ? (
          <FrameBody proto={proto} spec={frameSpec} frame={frame} input={input} environment={environment} />
        ) : visible ? (
          <FrameStill
            screen={item.screen}
            pinId={overridden ? undefined : pin?.id}
            title={proto.title}
            label={pin?.label}
            scenario={resolved.scenarioLabel}
          />
        ) : null}
      </div>
    </div>
  );
});

/** Dev only: counts the renders of the canvas, so the gesture checks can see whether React is involved. */
function countRender() {
  if (import.meta.env.DEV) {
    const w = window as unknown as { __wbCanvasRenders?: number };
    w.__wbCanvasRenders = (w.__wbCanvasRenders ?? 0) + 1;
  }
}

/** Which frames are drawn and which are live: a focus that leaves both unchanged needs no render. */
function planKey(plan: Plan): string {
  return `${[...plan.visible].join(',')}|${[...plan.live].sort().join(',')}`;
}

interface CanvasItemsProps {
  layout: CanvasLayout;
  protoById: Map<string, PrototypeDef<any>>;
  input: InputOption;
  environment: Environment;
  flash: { key: string } | null;
  /** Filled with this component's state setter, so the canvas can hand it a focus without re-rendering itself. */
  focusRef: { current: ((focus: Focus) => void) | null };
}

/**
 * The frames. It owns the focus (culling and level of detail) and the mount queue, so a gesture that changes them
 * re-renders these frames and nothing above them.
 */
const CanvasItems = memo(function CanvasItems({ layout, protoById, input, environment, flash, focusRef }: CanvasItemsProps) {
  useEffect(() => countRender());
  const [focus, setFocus] = useState<Focus | null>(null);
  const [mounted, setMountedState] = useState<ReadonlySet<string>>(() => new Set());
  const mountedRef = useRef<ReadonlySet<string>>(mounted);
  // Mounting a live screen is a lot of work: as a transition, React can yield to the pan between its slices.
  const setMounted = useCallback((next: ReadonlySet<string>) => {
    mountedRef.current = next;
    startTransition(() => setMountedState(next));
  }, []);
  const layoutRef = useRef(layout);
  layoutRef.current = layout;
  const lastKey = useRef<string | null>(null);
  useLayoutEffect(() => {
    focusRef.current = (next: Focus) => {
      const key = planKey(planFrames(layoutRef.current, next));
      if (key === lastKey.current) return;
      lastKey.current = key;
      startTransition(() => setFocus(next));
    };
    return () => {
      focusRef.current = null;
    };
  }, [focusRef]);

  const plan = useMemo(() => (focus ? planFrames(layout, focus) : null), [layout, focus]);

  // Frames that are no longer wanted unmount at once. Wanted ones mount MOUNT_PER_FRAME per animation frame.
  useEffect(() => {
    if (!plan) return;
    const kept = [...mountedRef.current].filter((k) => plan.live.has(k));
    if (kept.length !== mountedRef.current.size) setMounted(new Set(kept));
    let raf = 0;
    const step = () => {
      const pending = plan.order.filter((k) => !mountedRef.current.has(k));
      if (pending.length === 0) return;
      setMounted(new Set([...mountedRef.current, ...pending.slice(0, MOUNT_PER_FRAME)]));
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [plan, setMounted]);

  return (
    <>
      {layout.items.map((item) => {
        const proto = protoById.get(item.screen);
        if (!proto) return null;
        return (
          <CanvasFrame
            key={item.key}
            item={item}
            proto={proto}
            visible={!!plan?.visible.has(item.key)}
            live={mounted.has(item.key)}
            frame={layout.frame}
            input={input}
            environment={environment}
            flashing={flash?.key === item.key}
          />
        );
      })}
    </>
  );
});

export function Canvas({ prototypes, layout, view, onView, command, onOpen, input, environment, flash }: CanvasProps) {
  useEffect(() => countRender());
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const worldRef = useRef<HTMLDivElement | null>(null);
  const zoomRef = useRef<HTMLDivElement | null>(null);
  const focusRef = useRef<((focus: Focus) => void) | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  // Read by the event handlers, which must see the latest view and cursor without re-subscribing. The view is
  // the one the gesture is at, which can be ahead of the view React has; it is set only by the gesture, by a
  // discrete change, or when the prop changes.
  const live = useRef({ view, size, layout, onView, onOpen, cursor: null as { x: number; y: number } | null });
  live.current.size = size;
  live.current.layout = layout;
  live.current.onView = onView;
  live.current.onOpen = onOpen;
  const focusTimer = useRef(0);
  const settleTimer = useRef(0);
  const paintFrame = useRef(0);

  /** Writes the live view to the world's transform and the zoom readout, now. */
  const paintNow = useCallback(() => {
    const v = live.current.view;
    if (!v) return;
    if (worldRef.current) worldRef.current.style.transform = `translate(${v.x}px, ${v.y}px) scale(${v.z})`;
    if (zoomRef.current) zoomRef.current.textContent = `${Math.round(v.z * 100)}%`;
  }, []);
  /** Writes the live view at most once per animation frame. */
  const paint = useCallback(() => {
    if (paintFrame.current) return;
    paintFrame.current = requestAnimationFrame(() => {
      paintFrame.current = 0;
      paintNow();
    });
  }, [paintNow]);

  const pushFocus = useCallback(() => {
    const { view: v, size: s } = live.current;
    if (v) focusRef.current?.({ view: v, w: s.w, h: s.h });
  }, []);

  /** Ends the gesture now: React state, and so the address, get the live view. */
  const settle = useCallback(() => {
    window.clearTimeout(focusTimer.current);
    focusTimer.current = 0;
    window.clearTimeout(settleTimer.current);
    settleTimer.current = 0;
    const v = live.current.view;
    if (!v) return;
    pushFocus();
    live.current.onView(v);
  }, [pushFocus]);

  /** One step of a gesture: the view moves on screen now, React hears of it once the gesture is still. */
  const gesture = useCallback(
    (next: CanvasView) => {
      live.current.view = next;
      paint();
      if (!focusTimer.current) {
        focusTimer.current = window.setTimeout(() => {
          focusTimer.current = 0;
          pushFocus();
        }, FOCUS_MS);
      }
      window.clearTimeout(settleTimer.current);
      settleTimer.current = window.setTimeout(settle, SETTLE_MS);
    },
    [paint, pushFocus, settle]
  );

  /** A discrete change (fit, 100%, a key, the first view): React and the address get it at once. */
  const setViewNow = useCallback(
    (next: CanvasView) => {
      live.current.view = next;
      paintNow();
      settle();
    },
    [paintNow, settle]
  );

  // The view React has is the view on screen, unless a gesture is under way (it then wins until it settles).
  useLayoutEffect(() => {
    if (!view) return;
    live.current.view = view;
    paintNow();
  }, [view, paintNow]);

  useEffect(() => {
    pushFocus();
  }, [view, size, layout, pushFocus]);

  // Ends a pending gesture when the canvas leaves, so its view is not lost.
  useEffect(
    () => () => {
      if (settleTimer.current) settle();
      cancelAnimationFrame(paintFrame.current);
    },
    [settle]
  );

  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const measure = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    // Pan and zoom live in the view, never in the element's scroll position: undo any native scroll.
    const unscroll = () => {
      if (el.scrollLeft || el.scrollTop) el.scrollTo(0, 0);
    };
    el.addEventListener('scroll', unscroll);
    return () => {
      observer.disconnect();
      el.removeEventListener('scroll', unscroll);
    };
  }, []);

  // The top bar's Zoom and Screens menus: fit, zoom around the centre, or put a row at the top of the viewport.
  useEffect(() => {
    if (!command) return;
    const { view: v, size: s, layout: l } = live.current;
    if (!v || !s.w || !s.h) return;
    if (command.kind === 'fit') {
      setViewNow(fitView(l.width, l.height, s.w, s.h));
    } else if (command.kind === 'zoom') {
      const z = clamp(command.z, MIN_ZOOM, MAX_ZOOM);
      const cx = s.w / 2;
      const cy = s.h / 2;
      const k = z / v.z;
      setViewNow({ z, x: cx - (cx - v.x) * k, y: cy - (cy - v.y) * k });
    } else {
      const row = l.rows.find((r) => r.screen === command.screen);
      if (row) setViewNow({ z: v.z, x: ROW_MARGIN_PX - row.x * v.z, y: ROW_MARGIN_PX - row.y * v.z });
    }
  }, [command, setViewNow]);

  // The first time the canvas has a size and no view yet, show everything.
  useEffect(() => {
    if (view || !size.w || !size.h) return;
    setViewNow(fitView(layout.width, layout.height, size.w, size.h));
  }, [view, size, layout, setViewNow]);

  // Trackpad and wheel. Two fingers pan, Shift pans sideways, ⌘ or Ctrl with the wheel (and a pinch, which browsers
  // send as ctrl) zooms around the cursor. Not passive, so the page itself doesn't scroll.
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      const v = live.current.view;
      if (!v) return;
      e.preventDefault();
      const unitX = e.deltaMode === 1 ? LINE_PX : e.deltaMode === 2 ? live.current.size.w : 1;
      const unitY = e.deltaMode === 1 ? LINE_PX : e.deltaMode === 2 ? live.current.size.h : 1;
      const dx = e.deltaX * unitX;
      const dy = e.deltaY * unitY;
      if (e.ctrlKey || e.metaKey) {
        const rect = el.getBoundingClientRect();
        const cx = e.clientX - rect.left;
        const cy = e.clientY - rect.top;
        const z = clamp(v.z * Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), MIN_ZOOM, MAX_ZOOM);
        const k = z / v.z;
        gesture({ z, x: cx - (cx - v.x) * k, y: cy - (cy - v.y) * k });
      } else if (e.shiftKey) {
        gesture({ z: v.z, x: v.x - (dx || dy), y: v.y });
      } else {
        gesture({ z: v.z, x: v.x - dx, y: v.y - dy });
      }
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [gesture]);

  // 0 fits everything, 1 shows the frame under the cursor at 100%, + and - zoom around the centre,
  // Space held pans from anywhere.
  useEffect(() => {
    const el = viewportRef.current;
    const isTyping = (t: EventTarget | null) =>
      t instanceof HTMLElement && (t.isContentEditable || t.tagName === 'INPUT' || t.tagName === 'TEXTAREA');

    const fit = () => {
      const { size: s, layout: l } = live.current;
      if (s.w && s.h) setViewNow(fitView(l.width, l.height, s.w, s.h));
    };
    const zoomBy = (factor: number) => {
      const { view: v, size: s } = live.current;
      if (!v || !s.w || !s.h) return;
      const z = clamp(v.z * factor, MIN_ZOOM, MAX_ZOOM);
      const k = z / v.z;
      const cx = s.w / 2;
      const cy = s.h / 2;
      setViewNow({ z, x: cx - (cx - v.x) * k, y: cy - (cy - v.y) * k });
    };
    const hundredPercent = () => {
      const { view: v, size: s, layout: l, cursor } = live.current;
      if (!v || !el || !s.w || !s.h) return;
      const rect = el.getBoundingClientRect();
      const at = cursor ?? { x: rect.left + s.w / 2, y: rect.top + s.h / 2 };
      const key = frameKeyAt(at.x, at.y);
      const item = key ? l.items.find((i) => i.key === key) : undefined;
      if (item) {
        const cx = item.x + l.frame.width / 2;
        const cy = item.y + LABEL_H + l.frame.height / 2;
        setViewNow({ z: 1, x: s.w / 2 - cx, y: s.h / 2 - cy });
        return;
      }
      const px = at.x - rect.left;
      const py = at.y - rect.top;
      const wx = (px - v.x) / v.z;
      const wy = (py - v.y) / v.z;
      setViewNow({ z: 1, x: px - wx, y: py - wy });
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (isTyping(e.target) || e.metaKey || e.ctrlKey || e.altKey) return;
      if (e.key === ' ') {
        e.preventDefault();
        el?.classList.add('is-space');
      } else if (e.key === '0') {
        e.preventDefault();
        fit();
      } else if (e.key === '1') {
        e.preventDefault();
        hundredPercent();
      } else if (e.key === '+' || e.key === '=') {
        e.preventDefault();
        zoomBy(KEY_ZOOM);
      } else if (e.key === '-' || e.key === '_') {
        e.preventDefault();
        zoomBy(1 / KEY_ZOOM);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.key === ' ') el?.classList.remove('is-space');
    };
    const onBlur = () => el?.classList.remove('is-space');
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('keyup', onKeyUp);
      window.removeEventListener('blur', onBlur);
    };
  }, [setViewNow]);

  // Dragging the canvas pans it, whether the press is on empty canvas or on a frame. A press that stays within
  // DRAG_THRESHOLD_PX of where it began and is released is a click: it opens the frame it began on, if any.
  // Space held makes a press on a frame pan too, and never opens it.
  const pan = useRef<{
    x: number;
    y: number;
    baseX: number;
    baseY: number;
    pointerId: number;
    frameKey?: string;
    moved: boolean;
  } | null>(null);
  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    const v = live.current.view;
    if (!v || e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest('button, input')) return;
    const spaceHeld = e.currentTarget.classList.contains('is-space');
    const frameKey = target.closest<HTMLElement>('[data-frame-id]')?.dataset.frameId;
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.classList.add('is-panning');
    pan.current = {
      x: e.clientX,
      y: e.clientY,
      baseX: v.x,
      baseY: v.y,
      pointerId: e.pointerId,
      frameKey: frameKey && !spaceHeld ? frameKey : undefined,
      moved: false,
    };
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    live.current.cursor = { x: e.clientX, y: e.clientY };
    const p = pan.current;
    const v = live.current.view;
    if (!p || !v) return;
    if (Math.hypot(e.clientX - p.x, e.clientY - p.y) > DRAG_THRESHOLD_PX) p.moved = true;
    gesture({ z: v.z, x: p.baseX + e.clientX - p.x, y: p.baseY + e.clientY - p.y });
  };
  const endPan = (e: ReactPointerEvent<HTMLDivElement>) => {
    const p = pan.current;
    if (!p) return;
    pan.current = null;
    e.currentTarget.classList.remove('is-panning');
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    if (e.type !== 'pointerup' || p.moved || !p.frameKey) return;
    const { layout: l, onOpen: open } = live.current;
    const item = l.items.find((i) => i.key === p.frameKey);
    const proto = item ? protoById.get(item.screen) : undefined;
    if (item && proto) {
      // The view the overview returns to is the one on screen, so it is handed up before the frame opens.
      settle();
      open(item.key, item.screen, frameSpecOf(proto, item.pin));
    }
  };

  const protoById = useMemo(() => new Map(prototypes.map((p) => [p.id, p])), [prototypes]);

  return (
    <div
      ref={viewportRef}
      className="wb-canvas"
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endPan}
      onPointerCancel={endPan}
      onPointerLeave={() => {
        live.current.cursor = null;
      }}
    >
      {view ? (
        <div ref={worldRef} className="wb-world">
          {layout.rows.map((row) => (
            <h2 key={row.screen} className="wb-row-title" style={{ left: row.x, top: row.y }}>
              {row.title}
            </h2>
          ))}
          <CanvasItems layout={layout} protoById={protoById} input={input} environment={environment} flash={flash} focusRef={focusRef} />
        </div>
      ) : null}
      {view ? <div ref={zoomRef} className="wb-canvas-zoom" /> : null}
    </div>
  );
}
