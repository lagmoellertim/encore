import { useEffect, useMemo, useReducer, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { INITIAL_SHELL_STATE, shellReducer } from '../../shell/stateMachine';
import type { AnyTransition, ShellAction, ShellState } from '../../shell/types';
import { RouteTransition } from '../../shell/RouteTransition';
import { Frame } from '../Frame';
import { frameSize, type GlobalOptions } from '../globalOptions';
import type { ConfirmButtonSetting } from '../../input/types';
import { FlowMenus, GO_TO } from './FlowMenus';
import { FlowPrefsContext, reducedMotionOf, type FlowPrefs } from './flowPrefs';
import { buildFlowAddress, type FlowAddress } from './flowAddress';
import { FLOW_SCREENS } from './screens';
import type { FlowNav, FlowScreenKey } from './types';
import { createWorld, resultsFor, setSpeed, setupFor, songById, type FlowSpeed, type World } from './world';

/** Keeps focus and pointer on the chrome, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

export interface FlowModeProps {
  /** The world, the screen and the song the flow starts from. */
  address: FlowAddress;
  globals: GlobalOptions;
  /** The top bar's middle part, where the flow's menus go. Null while the bar is not on screen. */
  barMiddle: HTMLElement | null;
  onRestart: () => void;
  /** The confirm button the input router uses, which follows the Settings the flow has. */
  onConfirmButton: (setting: ConfirmButtonSetting) => void;
}

/**
 * The screen the flow is on: the search overlay when it is open, otherwise the route's screen. Search is
 * shown as its own screen in Go to and in the address.
 */
export function currentKey(shell: ShellState): FlowScreenKey {
  return shell.overlays.includes('search') ? 'search' : shell.route.screen;
}

/** The shell an address starts from. Sing and Results need data the address doesn't hold, so they start on Library. */
function initialShell(address: FlowAddress, world: World): ShellState {
  switch (address.screen) {
    case 'search':
      return { ...INITIAL_SHELL_STATE, overlays: ['search'] };
    case 'library':
      return { ...INITIAL_SHELL_STATE, route: { screen: 'library' } };
    case 'settings':
      return { ...INITIAL_SHELL_STATE, route: { screen: 'settings' } };
    case 'get-ready': {
      const summary = address.songId ? songById(world, address.songId) : undefined;
      if (!summary) return INITIAL_SHELL_STATE;
      return { ...INITIAL_SHELL_STATE, route: { screen: 'get-ready', songId: summary.id, summary, from: 'library' } };
    }
    default:
      return INITIAL_SHELL_STATE;
  }
}

/**
 * The shell actions that reach a screen from Library, with the app's own transitions. Each step is valid from
 * the step before it, so the flow stays inside the app's rules. Null when the world has no song to sing.
 */
export function stepsTo(target: FlowScreenKey, world: World): ShellAction[] | null {
  const navigate = (transition: AnyTransition): ShellAction => ({ type: 'NAVIGATE', transition });
  if (target === 'main-menu') return [navigate({ type: 'SWITCH_TAB', tab: 'main-menu' })];
  if (target === 'library') return [];
  if (target === 'settings') return [navigate({ type: 'SWITCH_TAB', tab: 'settings' })];
  if (target === 'search') return [{ type: 'PUSH_OVERLAY', overlay: 'search' }];
  const song = world.songs[0];
  if (!song) return null;
  const ready = navigate({ type: 'OPEN_GET_READY', songId: song.id, summary: song, from: 'library' });
  if (target === 'get-ready') return [ready];
  const setup = setupFor(world, song.id);
  if (!setup) return null;
  const sing = navigate({ type: 'START_SINGING', setup });
  if (target === 'sing') return [ready, sing];
  return [ready, sing, navigate({ type: 'FINISH_SINGING', data: resultsFor(setup, {}) })];
}

const LABEL: Record<FlowScreenKey, string> = Object.fromEntries(GO_TO.map((g) => [g.id, g.label])) as Record<FlowScreenKey, string>;

/** A screen with no file yet: a plain card with Back, so the flow can still be walked to it. */
function Unconnected({ name, onBack }: { name: string; onBack: () => void }) {
  return (
    <div className="wb-flow-card">
      <h2>{name} isn't connected yet</h2>
      <button type="button" {...noFocus} onClick={onBack}>
        Back
      </button>
    </div>
  );
}

export function FlowMode({ address, globals, barMiddle, onRestart, onConfirmButton }: FlowModeProps) {
  // The world and the shell live for one run of the flow: a new environment, or Restart, remounts this component.
  const [world, setWorld] = useState<World>(() => createWorld(globals.environment));
  const [shell, dispatch] = useReducer(shellReducer, undefined, () => initialShell(address, world));

  // Settings reach the frame and the screens: Reduce motion (with the global Motion option) and the confirm button.
  const confirmButton = world.settings.settings.confirm_button;
  useEffect(() => onConfirmButton(confirmButton), [confirmButton, onConfirmButton]);
  const reduceMotion = reducedMotionOf(globals.motion, world.settings.settings.reduce_motion);
  const prefs = useMemo<FlowPrefs>(() => ({ reduceMotion }), [reduceMotion]);

  const nav = useMemo<FlowNav>(
    () => ({
      go: (transition) => dispatch({ type: 'NAVIGATE', transition }),
      back: () => dispatch({ type: 'BACK' }),
      openOverlay: (overlay) => dispatch({ type: 'PUSH_OVERLAY', overlay }),
      closeOverlay: () => dispatch({ type: 'POP_OVERLAY' }),
      updateWorld: (update) => setWorld(update),
    }),
    []
  );

  // Go to: back to Library, then the steps to the screen. Going to the screen the flow is on does nothing.
  const goTo = (target: FlowScreenKey) => {
    if (currentKey(shell) === target) return;
    const steps = stepsTo(target, world);
    if (!steps) {
      dispatch({ type: 'ADD_TOAST', toast: { id: `no-songs-${Date.now()}`, message: 'This world has no songs to sing.', type: 'warning' } });
      return;
    }
    dispatch({ type: 'NAVIGATE', transition: { type: 'BACK_TO_LIBRARY' } });
    for (const step of steps) dispatch(step);
  };

  // The address holds the world and the screen, so a reload comes back to the same screen.
  useEffect(() => {
    const screen = currentKey(shell);
    const songId = shell.route.screen === 'get-ready' ? shell.route.songId : undefined;
    const url = buildFlowAddress({ screen, songId }, globals);
    if (url !== window.location.search) window.history.replaceState(null, '', url + window.location.hash);
  }, [shell, globals]);

  const size = frameSize(globals.window);
  const overlay = shell.overlays[shell.overlays.length - 1];
  // Only Search is a flow overlay so far; other overlays of the app come with their screens.

  // The route's screen and the overlay are separate children, so the route stays mounted while an overlay is open. The move
  // between the main menu and a screen is the app's own (RouteTransition).
  const routeNode: ReactNode = (
    <RouteTransition
      route={shell.route}
      reduceMotion={reduceMotion}
      render={(r) => {
        const screen = FLOW_SCREENS[r.screen];
        return screen ? screen.render(world, nav, { ...shell, route: r }) : <Unconnected name={LABEL[r.screen]} onBack={() => nav.back()} />;
      }}
    />
  );
  let overlayNode: ReactNode = null;
  if (overlay) {
    // Only Search is a flow overlay so far; other overlays of the app come with their screens.
    overlayNode = overlay === 'search' && FLOW_SCREENS.search ? (
      FLOW_SCREENS.search.render(world, nav, shell)
    ) : (
      <div className="wb-flow-layer">
        <Unconnected name={overlay === 'search' ? LABEL.search : String(overlay)} onBack={() => nav.back()} />
      </div>
    );
  }

  return (
    <div className="wb-focus">
      <div className="wb-stage-area">
        <Frame width={size.width} height={size.height} reduceMotion={reduceMotion}>
          <FlowPrefsContext.Provider value={prefs}>
            <div className="wb-flow-screen">
              {routeNode}
              {overlayNode}
            </div>
          </FlowPrefsContext.Provider>
        </Frame>
      </div>
      {barMiddle
        ? createPortal(
            <FlowMenus
              onRestart={onRestart}
              current={currentKey(shell)}
              onGoTo={goTo}
              speed={world.speed}
              onSpeed={(speed: FlowSpeed) => setWorld((w) => setSpeed(w, speed))}
            />,
            barMiddle
          )
        : null}
    </div>
  );
}
