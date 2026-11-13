import { memo, useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { InputRouter } from '../input';
import { type CanvasView, type FrameSpec } from './address';
import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import { inputOverride, type InputOption } from './globalOptions';
import {
  defaultSpec,
  FRAME_GAP,
  LABEL_H,
  resolveFrame,
  specOf,
  type CanvasItem,
  type CanvasLayout,
} from './pins';
import type { PrototypeDef } from './registry';

const MIN_ZOOM = 0.03;
const MAX_ZOOM = 2;
const DRAG_THRESHOLD_PX = 4;
/** Frames this far (canvas units) outside the viewport still count as visible. */
const CULL_MARGIN = 240;

/** What the canvas asks of the workbench. The callbacks stay the same between renders. */
export interface CanvasOps {
  onOpen: (screen: string, spec: FrameSpec) => void;
  onRename: (screen: string, pinId: string, label: string) => void;
  onDuplicate: (screen: string, pinId: string) => void;
  onUnpin: (screen: string, pinId: string) => void;
  onMove: (screen: string, pinId: string, toIndex: number) => void;
}

export interface CanvasProps {
  prototypes: PrototypeDef<any>[];
  layout: CanvasLayout;
  view: CanvasView | null;
  onView: (view: CanvasView) => void;
  ops: CanvasOps;
  /** The input the frames show their glyphs for. */
  input: InputOption;
}

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

/** The view that shows the whole layout, centred in a viewport of vw by vh. */
function fitView(width: number, height: number, vw: number, vh: number): CanvasView {
  const z = clamp(Math.min(vw / width, vh / height) * 0.96, MIN_ZOOM, MAX_ZOOM);
  return { z, x: (vw - width * z) / 2, y: (vh - height * z) / 2 };
}

/** The frame under a point on screen, if any. */
function frameKeyAt(x: number, y: number): string | undefined {
  for (const el of document.elementsFromPoint(x, y)) {
    const key = (el as HTMLElement).dataset?.frameId;
    if (key) return key;
  }
  return undefined;
}

/** The body of a frame. Memoised, so panning and zooming don't redraw the screen inside it. */
const FrameBody = memo(function FrameBody({
  proto,
  spec,
  frame,
  input,
}: {
  proto: PrototypeDef<any>;
  spec: FrameSpec;
  frame: { width: number; height: number };
  input: InputOption;
}) {
  return (
    <InputRouter enabled={false} {...inputOverride(input)}>
      <Frame reduceMotion width={frame.width} height={frame.height}>
        <FrameContent proto={proto} spec={spec} />
      </Frame>
    </InputRouter>
  );
});

interface CanvasFrameProps {
  item: CanvasItem;
  proto: PrototypeDef<any>;
  visible: boolean;
  ops: CanvasOps;
  getZoom: () => number;
  frame: { width: number; height: number };
  input: InputOption;
}

/** A frame with its label line, its menu and its drag handle for reordering within the row. */
const CanvasFrame = memo(function CanvasFrame({ item, proto, visible, ops, getZoom, frame, input }: CanvasFrameProps) {
  const { pin, screen } = item;
  const spec = useMemo(() => (pin ? specOf(pin) : defaultSpec(proto)), [pin, proto]);
  const resolved = useMemo(() => resolveFrame(proto, spec), [proto, spec]);
  const frameSpec = useMemo<FrameSpec>(
    () => ({ scenario: resolved.scenario, idea: resolved.idea, knobs: resolved.knobs }),
    [resolved]
  );

  const [menuOpen, setMenuOpen] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [dx, setDx] = useState(0);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const drag = useRef<{ startX: number; pointerId: number; moved: boolean } | null>(null);

  // A press anywhere outside the menu (its button included) closes it.
  useEffect(() => {
    if (!menuOpen) return;
    const close = (e: PointerEvent) => {
      if (!menuRef.current?.contains(e.target as Node)) setMenuOpen(false);
    };
    window.addEventListener('pointerdown', close);
    return () => window.removeEventListener('pointerdown', close);
  }, [menuOpen]);

  const onHeadDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!pin || e.button !== 0 || (e.target as HTMLElement).closest('button, input')) return;
    drag.current = { startX: e.clientX, pointerId: e.pointerId, moved: false };
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onHeadMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    if (!d) return;
    if (Math.abs(e.clientX - d.startX) > DRAG_THRESHOLD_PX) d.moved = true;
    if (d.moved) setDx((e.clientX - d.startX) / getZoom());
  };

  const onHeadUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = drag.current;
    drag.current = null;
    setDx(0);
    if (!d || !d.moved || !pin) return;
    const shift = (e.clientX - d.startX) / getZoom();
    const target = clamp(item.index + Math.round(shift / (frame.width + FRAME_GAP)), 0, item.count - 1);
    if (target !== item.index) ops.onMove(screen, pin.id, target);
  };

  // Enter and a click away both commit (through blur, once); Escape cancels.
  const renameCancelled = useRef(false);
  const finishRename = (value: string) => {
    setRenaming(false);
    if (pin && !renameCancelled.current && value.trim() !== pin.label) ops.onRename(screen, pin.id, value.trim());
    renameCancelled.current = false;
  };

  const detail = [resolved.ideaLabel, resolved.scenarioLabel, ...resolved.changed].join(' · ');

  return (
    <div
      className={dx ? 'wb-frame is-dragging' : 'wb-frame'}
      data-frame
      data-frame-id={item.key}
      style={{ left: item.x + dx, top: item.y, width: frame.width, height: LABEL_H + frame.height }}
      onDoubleClick={() => ops.onOpen(screen, frameSpec)}
    >
      <div
        className="wb-frame-head"
        style={{ height: LABEL_H }}
        onPointerDown={onHeadDown}
        onPointerMove={onHeadMove}
        onPointerUp={onHeadUp}
        onPointerCancel={onHeadUp}
      >
        {renaming && pin ? (
          <input
            className="wb-rename"
            aria-label="Frame label"
            autoFocus
            defaultValue={pin.label}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === 'Enter') e.currentTarget.blur();
              if (e.key === 'Escape') {
                renameCancelled.current = true;
                e.currentTarget.blur();
              }
            }}
            onBlur={(e) => finishRename(e.currentTarget.value)}
          />
        ) : (
          <span className="wb-frame-label">
            {pin?.label ? <strong>{pin.label}</strong> : null}
            <span>{detail}</span>
            {resolved.warnings.length > 0 ? <span className="wb-frame-warn">Warning: {resolved.warnings.join('; ')}</span> : null}
          </span>
        )}
        {pin ? (
          <div className="wb-frame-menu" ref={menuRef}>
            <button
              type="button"
              className="wb-frame-menu-btn"
              aria-label="Frame menu"
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen((open) => !open)}
            >
              ⋯
            </button>
            {menuOpen ? (
              <div className="wb-frame-menu-list" role="menu">
                <button type="button" role="menuitem" onClick={() => { setMenuOpen(false); ops.onOpen(screen, frameSpec); }}>
                  Open
                </button>
                <button type="button" role="menuitem" onClick={() => { setMenuOpen(false); setRenaming(true); }}>
                  Rename
                </button>
                <button type="button" role="menuitem" onClick={() => { setMenuOpen(false); ops.onDuplicate(screen, pin.id); }}>
                  Duplicate
                </button>
                <button type="button" role="menuitem" onClick={() => { setMenuOpen(false); ops.onUnpin(screen, pin.id); }}>
                  Unpin
                </button>
              </div>
            ) : null}
          </div>
        ) : null}
      </div>
      {/* inert: canvas frames take no input, and nothing inside them can take focus and scroll the canvas. */}
      <div className="wb-frame-body" style={{ top: LABEL_H }} inert>
        {visible && resolved.missing ? (
          <div className="wb-missing">
            The idea for this frame no longer exists. Open another idea, or unpin the frame.
          </div>
        ) : visible ? (
          <FrameBody proto={proto} spec={frameSpec} frame={frame} input={input} />
        ) : null}
      </div>
    </div>
  );
});

export function Canvas({ prototypes, layout, view, onView, ops, input }: CanvasProps) {
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  // Read by the event handlers, which must see the latest view and cursor without re-subscribing.
  const live = useRef({ view, size, layout, onView, cursor: null as { x: number; y: number } | null });
  live.current.view = view;
  live.current.size = size;
  live.current.layout = layout;
  live.current.onView = onView;

  const setViewNow = useCallback((next: CanvasView) => {
    live.current.view = next;
    live.current.onView(next);
  }, []);
  const getZoom = useCallback(() => live.current.view?.z ?? 1, []);
  const protoById = useMemo(() => new Map(prototypes.map((p) => [p.id, p])), [prototypes]);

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

  // The first time the canvas has a size and no view yet, show everything.
  useEffect(() => {
    if (view || !size.w || !size.h) return;
    setViewNow(fitView(layout.width, layout.height, size.w, size.h));
  }, [view, size, layout, setViewNow]);

  // Wheel and trackpad pinch zoom around the cursor. Not passive, so the page itself doesn't scroll.
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      const v = live.current.view;
      if (!v) return;
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      const cx = e.clientX - rect.left;
      const cy = e.clientY - rect.top;
      const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
      const z = clamp(v.z * Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), MIN_ZOOM, MAX_ZOOM);
      const k = z / v.z;
      setViewNow({ z, x: cx - (cx - v.x) * k, y: cy - (cy - v.y) * k });
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [setViewNow]);

  // 0 fits everything, 1 shows the frame under the cursor at 100%, Space held pans from anywhere.
  useEffect(() => {
    const el = viewportRef.current;
    const isTyping = (t: EventTarget | null) =>
      t instanceof HTMLElement && (t.isContentEditable || t.tagName === 'INPUT' || t.tagName === 'TEXTAREA');

    const fit = () => {
      const { size: s, layout: l } = live.current;
      if (s.w && s.h) setViewNow(fitView(l.width, l.height, s.w, s.h));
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

  // Dragging the empty canvas, or anything while Space is held, pans. Frames and controls don't.
  const pan = useRef<{ x: number; y: number; baseX: number; baseY: number; pointerId: number } | null>(null);
  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    const v = live.current.view;
    if (!v || e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest('button, input')) return;
    const spaceHeld = e.currentTarget.classList.contains('is-space');
    if (target.closest('[data-frame]') && !spaceHeld) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    e.currentTarget.classList.add('is-panning');
    pan.current = { x: e.clientX, y: e.clientY, baseX: v.x, baseY: v.y, pointerId: e.pointerId };
  };
  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    live.current.cursor = { x: e.clientX, y: e.clientY };
    const p = pan.current;
    const v = live.current.view;
    if (!p || !v) return;
    setViewNow({ z: v.z, x: p.baseX + e.clientX - p.x, y: p.baseY + e.clientY - p.y });
  };
  const endPan = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!pan.current) return;
    pan.current = null;
    e.currentTarget.classList.remove('is-panning');
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
  };

  const cull =
    view && size.w && size.h
      ? {
          x0: -view.x / view.z - CULL_MARGIN,
          y0: -view.y / view.z - CULL_MARGIN,
          x1: (size.w - view.x) / view.z + CULL_MARGIN,
          y1: (size.h - view.y) / view.z + CULL_MARGIN,
        }
      : null;
  const isVisible = (item: CanvasItem) =>
    !!cull &&
    item.x < cull.x1 &&
    item.x + layout.frame.width > cull.x0 &&
    item.y < cull.y1 &&
    item.y + LABEL_H + layout.frame.height > cull.y0;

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
        <div className="wb-world" style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.z})` }}>
          {layout.rows.map((row) => (
            <h2 key={row.screen} className="wb-row-title" style={{ left: row.x, top: row.y }}>
              {row.title}
            </h2>
          ))}
          {layout.items.map((item) => {
            const proto = protoById.get(item.screen);
            if (!proto) return null;
            return (
              <CanvasFrame
                key={item.key}
                item={item}
                proto={proto}
                visible={isVisible(item)}
                ops={ops}
                getZoom={getZoom}
                frame={layout.frame}
                input={input}
              />
            );
          })}
        </div>
      ) : null}
      {view ? <div className="wb-canvas-zoom">{Math.round(view.z * 100)}%</div> : null}
    </div>
  );
}
