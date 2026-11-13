import { useEffect, useRef, useState, type ReactNode } from 'react';
import { APPROVED_IDEA_ID, type Knob, type KnobValue, type PrototypeDef } from './registry';
import type { WorkbenchState } from './address';
import {
  INPUT_OPTIONS,
  MOTION_OPTIONS,
  WINDOW_OPTIONS,
  type GlobalOptions,
  type InputOption,
  type MotionOption,
  type WindowOption,
} from './globalOptions';

/*
 * The dock is mouse-only. Its controls never take keyboard focus (mousedown is cancelled, tabIndex is -1),
 * so arrow keys, Enter and the pad keep driving the frame after a click here.
 */

const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

/** How long the dock stays up after the pointer leaves it or stops moving. */
const HIDE_AFTER_MS = 2000;
/** A pointer in this many pixels at the bottom of the window brings the dock back. */
const REVEAL_ZONE_PX = 120;

function Choices({
  items,
  value,
  onPick,
}: {
  items: { id: string; label: string }[];
  value: string;
  onPick: (id: string) => void;
}) {
  return (
    <div className="wb-choices">
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          {...noFocus}
          className={item.id === value ? 'on' : undefined}
          aria-pressed={item.id === value}
          onClick={() => onPick(item.id)}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}

function KnobControl({ knob, value, onChange }: { knob: Knob; value: KnobValue; onChange: (v: KnobValue) => void }) {
  const textRef = useRef<HTMLInputElement | null>(null);
  switch (knob.kind) {
    case 'number': {
      const step = knob.step ?? 1;
      const n = Number(value);
      const set = (v: number) => onChange(Math.min(knob.max, Math.max(knob.min, Math.round(v / step) * step)));
      return (
        <div className="wb-number">
          <button type="button" {...noFocus} aria-label={`${knob.label} down`} onClick={() => set(n - step)}>
            −
          </button>
          <input
            type="range"
            tabIndex={-1}
            aria-label={knob.label}
            min={knob.min}
            max={knob.max}
            step={step}
            value={n}
            onChange={(e) => onChange(Number(e.target.value))}
            onPointerUp={(e) => e.currentTarget.blur()}
          />
          <button type="button" {...noFocus} aria-label={`${knob.label} up`} onClick={() => set(n + step)}>
            +
          </button>
          <output>{n}</output>
        </div>
      );
    }
    case 'select':
      return (
        <Choices
          items={knob.options.map((o) => ({ id: o, label: o }))}
          value={String(value)}
          onPick={onChange}
        />
      );
    case 'toggle':
      return (
        <button
          type="button"
          {...noFocus}
          className={value ? 'wb-toggle on' : 'wb-toggle'}
          role="switch"
          aria-checked={!!value}
          aria-label={knob.label}
          onClick={() => onChange(!value)}
        >
          {value ? 'On' : 'Off'}
        </button>
      );
    case 'text':
      return (
        <input
          ref={textRef}
          type="text"
          className="wb-text"
          aria-label={knob.label}
          value={String(value)}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            // Typing here is not input for the frame: keep keys away from the InputRouter.
            e.nativeEvent.stopPropagation();
            if (e.key === 'Enter' || e.key === 'Escape') textRef.current?.blur();
          }}
        />
      );
  }
}

/**
 * Whether the dock is up. It is up while pinned; otherwise it shows when the pointer enters the bottom
 * strip of the window, and hides HIDE_AFTER_MS after the pointer leaves it or stops moving.
 */
export function useDockShown(pinned: boolean, hoverRef: React.MutableRefObject<boolean>) {
  const [shown, setShown] = useState(true);
  const timer = useRef<number | undefined>(undefined);

  // Runs again when the pin changes: unpinning starts the hide timer, pinning keeps the dock up.
  useEffect(() => {
    const schedule = () => {
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => {
        if (!hoverRef.current) setShown(false);
      }, HIDE_AFTER_MS);
    };
    const onMove = (e: PointerEvent) => {
      if (e.clientY >= window.innerHeight - REVEAL_ZONE_PX) setShown(true);
      if (!hoverRef.current) schedule();
    };
    window.addEventListener('pointermove', onMove);
    schedule();
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.clearTimeout(timer.current);
    };
  }, [hoverRef, pinned]);

  useEffect(() => {
    if (pinned) setShown(true);
  }, [pinned]);

  return pinned || shown;
}

/** The global options as three compact selects: input glyphs, motion and window shape. Used in the top bar and the dock. */
export function GlobalSelects({ globals, onChange }: { globals: GlobalOptions; onChange: (g: GlobalOptions) => void }) {
  // Typing in a select is not input for the frame: keep keys away from the InputRouter.
  const keys = (e: React.KeyboardEvent) => e.nativeEvent.stopPropagation();
  return (
    <div className="wb-globals">
      <select
        aria-label="Input glyphs"
        value={globals.input}
        onKeyDown={keys}
        onChange={(e) => onChange({ ...globals, input: e.target.value as InputOption })}
      >
        {INPUT_OPTIONS.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
      <select
        aria-label="Motion"
        value={globals.motion}
        onKeyDown={keys}
        onChange={(e) => onChange({ ...globals, motion: e.target.value as MotionOption })}
      >
        {MOTION_OPTIONS.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
      <select
        aria-label="Window shape"
        value={globals.window}
        onKeyDown={keys}
        onChange={(e) => onChange({ ...globals, window: e.target.value as WindowOption })}
      >
        {WINDOW_OPTIONS.map((o) => (
          <option key={o.id} value={o.id}>{o.label}</option>
        ))}
      </select>
    </div>
  );
}

type OpenMenu = 'screen' | 'scenario' | 'idea' | 'knobs' | 'view' | 'pin' | null;

export interface DockProps {
  prototypes: PrototypeDef<any>[];
  proto: PrototypeDef<any>;
  state: WorkbenchState;
  knobs: Knob[];
  /** Whether the dock stays up (O toggles it). */
  pinned: boolean;
  onScreen: (screen: string) => void;
  onScenario: (scenario: string) => void;
  onIdea: (idea: string) => void;
  onKnob: (id: string, value: KnobValue) => void;
  /** Pins the frame on the canvas with an optional label. */
  onPin: (label: string) => void;
  /** The global options, shown under View. */
  globals: GlobalOptions;
  onGlobals: (globals: GlobalOptions) => void;
  /** Shown above the dock, e.g. a save error. */
  status?: string;
}

/** One line of options under the frame: screen, scenario, idea, knobs and pin. */
export function Dock({
  prototypes,
  proto,
  state,
  knobs,
  pinned,
  onScreen,
  onScenario,
  onIdea,
  onKnob,
  onPin,
  status,
  globals,
  onGlobals,
}: DockProps) {
  const hoverRef = useRef(false);
  const shown = useDockShown(pinned, hoverRef);
  const [open, setOpen] = useState<OpenMenu>(null);
  const [label, setLabel] = useState('');

  const ideas = proto.ideas.map((i: { id: string; label: string }) => ({ id: i.id, label: i.label }));
  if (proto.approved) ideas.push({ id: APPROVED_IDEA_ID, label: 'Approved' });
  const scenario = proto.scenarios.find((s: { id: string }) => s.id === state.scenario);
  const idea = ideas.find((i) => i.id === state.idea);

  const toggle = (menu: Exclude<OpenMenu, null>) => setOpen((current) => (current === menu ? null : menu));
  const pick = (action: () => void) => () => {
    setOpen(null);
    action();
  };

  const pinNow = () => {
    onPin(label.trim());
    setLabel('');
    setOpen(null);
  };

  const menu = (id: Exclude<OpenMenu, null>, items: ReactNode) =>
    open === id ? <div className="wb-dock-pop" role="menu">{items}</div> : null;

  return (
    <div
      className={shown ? 'wb-dock' : 'wb-dock is-hidden'}
      role="toolbar"
      aria-label="Workbench options"
      onPointerEnter={() => (hoverRef.current = true)}
      onPointerLeave={() => (hoverRef.current = false)}
    >
      {status ? <div className="wb-dock-status" role="status">{status}</div> : null}
      <div className="wb-dock-line">
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'screen' ? 'on' : undefined} aria-expanded={open === 'screen'} onClick={() => toggle('screen')}>
            {proto.title} ▾
          </button>
          {menu(
            'screen',
            prototypes.map((p) => (
              <button key={p.id} type="button" {...noFocus} role="menuitem" className={p.id === state.screen ? 'on' : undefined} onClick={pick(() => onScreen(p.id))}>
                {p.title}
              </button>
            ))
          )}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'scenario' ? 'on' : undefined} aria-expanded={open === 'scenario'} onClick={() => toggle('scenario')}>
            {scenario?.label ?? state.scenario} ▾
          </button>
          {menu(
            'scenario',
            proto.scenarios.map((s: { id: string; label: string }) => (
              <button key={s.id} type="button" {...noFocus} role="menuitem" className={s.id === state.scenario ? 'on' : undefined} onClick={pick(() => onScenario(s.id))}>
                {s.label}
              </button>
            ))
          )}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'idea' ? 'on' : undefined} aria-expanded={open === 'idea'} onClick={() => toggle('idea')}>
            {idea?.label ?? state.idea} ▾
          </button>
          {menu(
            'idea',
            ideas.map((i) => (
              <button key={i.id} type="button" {...noFocus} role="menuitem" className={i.id === state.idea ? 'on' : undefined} onClick={pick(() => onIdea(i.id))}>
                {i.label}
              </button>
            ))
          )}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button
            type="button"
            {...noFocus}
            className={open === 'knobs' ? 'on' : undefined}
            aria-expanded={open === 'knobs'}
            disabled={knobs.length === 0}
            onClick={() => toggle('knobs')}
          >
            Knobs ({knobs.length}) {open === 'knobs' ? '▾' : '▴'}
          </button>
          {open === 'knobs' ? (
            <div className="wb-dock-pop wb-dock-knobs" role="group" aria-label="Knobs">
              {knobs.map((knob) => (
                <div key={knob.id} className="wb-knob">
                  <label>{knob.label}</label>
                  <KnobControl knob={knob} value={state.knobs[knob.id]} onChange={(v) => onKnob(knob.id, v)} />
                </div>
              ))}
            </div>
          ) : null}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'view' ? 'on' : undefined} aria-expanded={open === 'view'} onClick={() => toggle('view')}>
            View {open === 'view' ? '▾' : '▴'}
          </button>
          {open === 'view' ? (
            <div className="wb-dock-pop wb-dock-view" role="group" aria-label="View">
              <GlobalSelects globals={globals} onChange={onGlobals} />
            </div>
          ) : null}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'pin' ? 'on' : undefined} aria-expanded={open === 'pin'} onClick={() => toggle('pin')}>
            Pin
          </button>
          {open === 'pin' ? (
            <div className="wb-dock-pop wb-dock-pin">
              <input
                type="text"
                className="wb-text"
                aria-label="Pin label"
                placeholder="Label (optional)"
                autoFocus
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                onKeyDown={(e) => {
                  // Typing here is not input for the frame: keep keys away from the InputRouter.
                  e.nativeEvent.stopPropagation();
                  if (e.key === 'Enter') pinNow();
                  if (e.key === 'Escape') setOpen(null);
                }}
              />
              <button type="button" {...noFocus} onClick={pinNow}>
                Pin this frame
              </button>
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
