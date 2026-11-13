import { useRef, useState } from 'react';
import { GlobalSelects, useDockShown } from '../Dock';
import type { GlobalOptions } from '../globalOptions';
import { WORLDS, type FlowSpeed, type WorldId } from './world';
import type { FlowScreenKey } from './types';
import { RESULTS_IDEAS } from './screens/results';

/** The screens Go to can reach, in the order of the flow. */
export const GO_TO: { id: FlowScreenKey; label: string }[] = [
  { id: 'library', label: 'Library' },
  { id: 'search', label: 'Search' },
  { id: 'get-ready', label: 'Get Ready' },
  { id: 'sing', label: 'Sing' },
  { id: 'results', label: 'Results' },
  { id: 'settings', label: 'Settings' },
];

/** Keeps focus and pointer on the dock, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

type OpenMenu = 'world' | 'goto' | 'idea' | 'speed' | 'view' | null;

const SPEEDS: FlowSpeed[] = [1, 4, 16];

export interface FlowDockProps {
  worldId: WorldId;
  pinned: boolean;
  globals: GlobalOptions;
  onWorld: (id: WorldId) => void;
  onRestart: () => void;
  onGoTo: (screen: FlowScreenKey) => void;
  onGlobals: (globals: GlobalOptions) => void;
  /** The screen the flow is on, to mark in Go to. */
  current: FlowScreenKey;
  speed: FlowSpeed;
  onSpeed: (speed: FlowSpeed) => void;
  /** The Results idea, shown while on Results. */
  resultsIdea: string;
  onResultsIdea: (id: string) => void;
}

/** The flow's dock: World, Restart, Go to, Results idea (on Results), Speed and View, in one line. Same hiding rules as the frame dock. */
export function FlowDock({ worldId, pinned, globals, onWorld, onRestart, onGoTo, onGlobals, current, speed, onSpeed, resultsIdea, onResultsIdea }: FlowDockProps) {
  const hoverRef = useRef(false);
  const shown = useDockShown(pinned, hoverRef);
  const [open, setOpen] = useState<OpenMenu>(null);
  const toggle = (menu: Exclude<OpenMenu, null>) => setOpen((c) => (c === menu ? null : menu));
  const pick = (action: () => void) => () => {
    setOpen(null);
    action();
  };

  return (
    <div
      className={shown ? 'wb-dock' : 'wb-dock is-hidden'}
      role="toolbar"
      aria-label="Flow options"
      onPointerEnter={() => (hoverRef.current = true)}
      onPointerLeave={() => (hoverRef.current = false)}
    >
      <div className="wb-dock-line">
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'world' ? 'on' : undefined} aria-expanded={open === 'world'} onClick={() => toggle('world')}>
            World ▾
          </button>
          {open === 'world' ? (
            <div className="wb-dock-pop" role="menu">
              {WORLDS.map((w) => (
                <button key={w.id} type="button" {...noFocus} role="menuitem" className={w.id === worldId ? 'on' : undefined} onClick={pick(() => onWorld(w.id))}>
                  {w.label}
                </button>
              ))}
            </div>
          ) : null}
        </div>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <button type="button" {...noFocus} onClick={onRestart}>
          Restart
        </button>
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'goto' ? 'on' : undefined} aria-expanded={open === 'goto'} onClick={() => toggle('goto')}>
            Go to ▾
          </button>
          {open === 'goto' ? (
            <div className="wb-dock-pop" role="menu">
              {GO_TO.map((g) => (
                <button key={g.id} type="button" {...noFocus} role="menuitem" className={g.id === current ? 'on' : undefined} onClick={pick(() => onGoTo(g.id))}>
                  {g.label}
                </button>
              ))}
            </div>
          ) : null}
        </div>
        {current === 'results' ? (
          <>
            <span className="wb-dock-sep" aria-hidden="true">·</span>
            <div className="wb-dock-item">
              <button type="button" {...noFocus} className={open === 'idea' ? 'on' : undefined} aria-expanded={open === 'idea'} onClick={() => toggle('idea')}>
                Results idea ▾
              </button>
              {open === 'idea' ? (
                <div className="wb-dock-pop" role="menu">
                  {RESULTS_IDEAS.map((i) => (
                    <button key={i.id} type="button" {...noFocus} role="menuitem" className={i.id === resultsIdea ? 'on' : undefined} onClick={pick(() => onResultsIdea(i.id))}>
                      {i.label}
                    </button>
                  ))}
                </div>
              ) : null}
            </div>
          </>
        ) : null}
        <span className="wb-dock-sep" aria-hidden="true">·</span>
        <div className="wb-dock-item">
          <button type="button" {...noFocus} className={open === 'speed' ? 'on' : undefined} aria-expanded={open === 'speed'} onClick={() => toggle('speed')}>
            Speed {speed}× ▾
          </button>
          {open === 'speed' ? (
            <div className="wb-dock-pop" role="menu">
              {SPEEDS.map((s) => (
                <button key={s} type="button" {...noFocus} role="menuitem" className={s === speed ? 'on' : undefined} onClick={pick(() => onSpeed(s))}>
                  {s}×
                </button>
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
      </div>
    </div>
  );
}
