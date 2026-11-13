import type { ReactNode } from 'react';
import {
  DEFAULT_GLOBALS,
  INPUT_OPTIONS,
  MOTION_OPTIONS,
  WINDOW_OPTIONS,
  type GlobalOptions,
  type InputOption,
  type MotionOption,
  type WindowOption,
} from './globalOptions';
import { MenuSection, Segmented, TopMenu } from './TopMenu';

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
  return (
    <header className="wb-bar" data-bar data-mode={mode} data-motion={globals.motion}>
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

/** Input and Display: the options every mode has. bd-p2.32.5 adds Mics, Library and Presets between them. */
function GlobalMenus({ globals, onGlobals }: { globals: GlobalOptions; onGlobals: (globals: GlobalOptions) => void }) {
  const input = INPUT_OPTIONS.find((o) => o.id === globals.input)?.label ?? globals.input;
  const windowLabel = WINDOW_OPTIONS.find((o) => o.id === globals.window)?.label ?? globals.window;
  return (
    <>
      <TopMenu
        id="input"
        label="Input"
        value={input}
        changed={globals.input !== DEFAULT_GLOBALS.input}
        end
      >
        {(close) => (
          <MenuSection title="Input glyphs">
            <Segmented<InputOption>
              options={INPUT_OPTIONS}
              value={globals.input}
              onPick={(id) => {
                close();
                onGlobals({ ...globals, input: id });
              }}
            />
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu
        id="display"
        label="Display"
        value={windowLabel}
        changed={globals.window !== DEFAULT_GLOBALS.window || globals.motion !== DEFAULT_GLOBALS.motion}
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
