import type { ReactNode } from 'react';
import type { AnyTransition, OverlayId, ScreenName, ShellState } from '../../shell/types';
import type { World } from './world';

/** A screen of the flow: the route's screen, or the search overlay. */
export type FlowScreenKey = ScreenName | 'search';

/** What a flow screen can do: the app's navigation and changes to the world. */
export interface FlowNav {
  /** Dispatches a transition of the app's shell (shell/stateMachine.ts), so the rules are the app's own. */
  go(transition: AnyTransition): void;
  /** The app's Back. */
  back(): void;
  openOverlay(overlay: OverlayId): void;
  /** Closes the top overlay. */
  closeOverlay(): void;
  /** Changes the world. Use a named action from world.ts. */
  updateWorld(update: (world: World) => World): void;
}

/** One screen of the flow, in its own file under flow/screens/. Each file exports `screen`. */
export interface FlowScreen {
  route: FlowScreenKey;
  render(world: World, nav: FlowNav, shell: ShellState): ReactNode;
}
