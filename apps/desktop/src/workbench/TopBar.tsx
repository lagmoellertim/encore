import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { getGlyph, type GlyphAction } from '../design-system/lib';
import {
  DEFAULT_GLOBALS,
  INPUT_KIND_OPTIONS,
  MOTION_OPTIONS,
  PAD_FAMILY_OPTIONS,
  WINDOW_OPTIONS,
  inputForKind,
  inputKindOf,
  padFamilyOf,
  type GlobalOptions,
  type InputKind,
  type MotionOption,
  type PadFamilyOption,
  type WindowOption,
} from './globalOptions';
import { MenuSection, Segmented, TopMenu } from './TopMenu';
import { EnvironmentMenus } from './EnvironmentMenus';

export type BarMode = 'overview' | 'frame' | 'flow';

const MODES: { id: BarMode; label: string }[] = [
  { id: 'overview', label: 'Overview' },
  { id: 'frame', label: 'Frame' },
  { id: 'flow', label: 'Flow' },
];

export interface TopBarProps {
  mode: BarMode;
  /** Switches the workbench to another mode from the segmented switch. */
  onMode: (mode: BarMode) => void;
  globals: GlobalOptions;
  onGlobals: (globals: GlobalOptions) => void;
  /** A line of status, e.g. a save error or "Link copied". */
  status?: string;
  /** Receives the middle part, where each mode puts its menus. Called with null when the bar leaves the screen. */
  middleRef: (el: HTMLDivElement | null) => void;
  /** The middle part's menus for this mode. */
  children?: ReactNode;
}

/**
 * The workbench's one top bar, 44 px high, above the frame on every mode (except chrome=0). Left: the mode switch.
 * Middle: the mode's menus. Right: the global options. It is the workbench's own chrome, quiet and neutral.
 */
export function TopBar({ mode, onMode, globals, onGlobals, status, middleRef, children }: TopBarProps) {
  // In a narrow window the bar wraps onto more lines; the body below starts under it (--wb-bar-h in workbench.css).
  const barRef = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const bar = barRef.current;
    if (!bar) return;
    const root = document.documentElement;
    const sync = () => root.style.setProperty('--wb-bar-h', `${bar.offsetHeight}px`);
    sync();
    const ro = new ResizeObserver(sync);
    ro.observe(bar);
    return () => {
      ro.disconnect();
      root.style.removeProperty('--wb-bar-h');
    };
  }, []);
  return (
    <header ref={barRef} className="wb-bar" data-bar data-mode={mode} data-motion={globals.motion}>
      <div className="wb-bar-left">
        <span className="wb-bar-title">Workbench</span>
        <Segmented<BarMode> options={MODES} value={mode} onPick={onMode} />
      </div>
      <div className="wb-bar-middle" ref={middleRef}>
        {children}
      </div>
      <div className="wb-bar-right">
        {status ? (
          <span className="wb-bar-status" role="status">
            {status}
          </span>
        ) : null}
        <GlobalMenus globals={globals} onGlobals={onGlobals} />
      </div>
    </header>
  );
}

/**
 * The keys of the keyboard, and the action each one has on the simulated controller. It mirrors the keyboard map of
 * InputRouter: a key here does what the router does with it, so the legend is the truth.
 */
const KEY_LEGEND: { keys: string; action: GlyphAction }[] = [
  { keys: '↑ ↓ ← →', action: 'move' },
  { keys: 'Enter · Space', action: 'confirm' },
  { keys: 'Esc · Backspace', action: 'back' },
  { keys: 'F', action: 'secondary' },
  { keys: '/ · Y · Delete', action: 'search' },
  { keys: 'Q · [', action: 'prev' },
  { keys: 'E · ]', action: 'next' },
  { keys: '1 · PgUp · -', action: 'jumpPrev' },
  { keys: '2 · PgDn · =', action: 'jumpNext' },
  { keys: 'S · F2 · `', action: 'options' },
  { keys: 'M · F1', action: 'menu' },
  { keys: 'P', action: 'pause' },
  { keys: 'R', action: 'random' },
  { keys: 'Home · End', action: 'scroll' },
];

/** Which key does which button, with the chosen family's glyphs. Shown while a controller is chosen. */
function KeyLegend({ family }: { family: PadFamilyOption }) {
  return (
    <dl className="wb-top-legend" aria-label="Keyboard keys as controller buttons">
      {KEY_LEGEND.map((row) => (
        <div key={row.keys} className="wb-top-legend-row">
          <dt>{row.keys}</dt>
          <dd>
            <span className="wb-top-glyph">{getGlyph(row.action, 'pad', family)}</span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** Input, the environment (Mics, Library, Presets) and Display: the options every mode has. */
function GlobalMenus({ globals, onGlobals }: { globals: GlobalOptions; onGlobals: (globals: GlobalOptions) => void }) {
  const kind = inputKindOf(globals.input);
  const family = padFamilyOf(globals.input);
  const inputLabel =
    kind === 'controller'
      ? PAD_FAMILY_OPTIONS.find((o) => o.id === family)?.label ?? 'Controller'
      : INPUT_KIND_OPTIONS.find((o) => o.id === kind)?.label ?? kind;
  const windowLabel = WINDOW_OPTIONS.find((o) => o.id === globals.window)?.label ?? globals.window;
  return (
    <>
      <TopMenu id="input" label="Input" value={inputLabel} changed={globals.input !== DEFAULT_GLOBALS.input} end>
        {(close) => (
          <>
            <MenuSection title="Input">
              <Segmented<InputKind>
                options={INPUT_KIND_OPTIONS}
                value={kind}
                onPick={(next) => {
                  // A controller keeps the menu open for its family and key legend. The other two choices are final.
                  if (next !== 'controller') close();
                  onGlobals({ ...globals, input: inputForKind(next, globals.input) });
                }}
              />
            </MenuSection>
            {kind === 'controller' && family ? (
              <>
                <MenuSection title="Controller">
                  <Segmented<PadFamilyOption>
                    options={PAD_FAMILY_OPTIONS}
                    value={family}
                    onPick={(id) => onGlobals({ ...globals, input: id })}
                  />
                </MenuSection>
                <MenuSection title="Keys as buttons">
                  <KeyLegend family={family} />
                </MenuSection>
              </>
            ) : null}
          </>
        )}
      </TopMenu>
      <EnvironmentMenus globals={globals} onGlobals={onGlobals} />
      <TopMenu
        id="display"
        label="Display"
        value={windowLabel}
        changed={
          globals.window !== DEFAULT_GLOBALS.window ||
          globals.motion !== DEFAULT_GLOBALS.motion
        }
        end
      >
        {(close) => (
          <>
            <MenuSection title="Window shape">
              <Segmented<WindowOption>
                options={WINDOW_OPTIONS}
                value={globals.window}
                onPick={(id) => {
                  close();
                  onGlobals({ ...globals, window: id });
                }}
              />
            </MenuSection>
            <MenuSection title="Motion">
              <Segmented<MotionOption>
                options={MOTION_OPTIONS}
                value={globals.motion}
                onPick={(id) => {
                  close();
                  onGlobals({ ...globals, motion: id });
                }}
              />
              <span className="wb-top-desc">Reduced stops the motion inside the frames.</span>
            </MenuSection>
          </>
        )}
      </TopMenu>
    </>
  );
}
