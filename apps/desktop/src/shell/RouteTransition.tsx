import { createContext, useContext, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { InputRouterContext, type InputRouterContextValue } from '../input/context';
import type { ScreenRoute } from './types';

/*
 * The move between the main menu and the screens it opens. Going in, the menu plays out on top (the cover wall zooms
 * in, the logo and buttons lift away and fade) while the screen arrives underneath, so the two overlap and nothing cuts to
 * black. Coming back, the screen being left fades and shrinks away on top while the menu zooms back out underneath.
 * The screen being left is drawn once more for the length of the move, inert: it takes no input and registers nothing.
 * Moves among the other screens keep the plain fade-in. Reduce motion skips all of it.
 */

export const ROUTE_TRANSITION_MS = 440;

export type RoutePhase = 'in' | 'out';

const RoutePhaseContext = createContext<RoutePhase | undefined>(undefined);

/** Which part of a move this subtree plays: `out` for the main menu being left, `in` for the main menu arriving. */
export function useRoutePhase(): RoutePhase | undefined {
  return useContext(RoutePhaseContext);
}

/** The screen group a route belongs to. Library, Get Ready and Sing are one group: the song stage moves among them itself. */
export function routeGroup(route: ScreenRoute): string {
  return route.screen === 'library' || route.screen === 'get-ready' || route.screen === 'sing' ? 'song' : route.screen;
}

/** Makes everything below inert: nothing registers an action or a scope, and nothing reacts to input. */
function Inert({ children }: { children: ReactNode }) {
  const ctx = useContext(InputRouterContext);
  const inert = useMemo<InputRouterContextValue | null>(
    () =>
      ctx && {
        ...ctx,
        enabled: false,
        pushScope: () => {},
        popScope: () => {},
        registerAction: () => () => {},
        triggerAction: () => false,
      },
    [ctx]
  );
  if (!inert) return <>{children}</>;
  return <InputRouterContext.Provider value={inert}>{children}</InputRouterContext.Provider>;
}

interface Move {
  id: number;
  from: ScreenRoute;
  /** Back: the main menu is arriving. Forward: it is being left. */
  back: boolean;
}

export interface RouteTransitionProps {
  route: ScreenRoute;
  reduceMotion: boolean;
  /** Draws a route. The transition calls it for the current route and, during a move, for the one being left. */
  render: (route: ScreenRoute) => ReactNode;
}

export function RouteTransition({ route, reduceMotion, render }: RouteTransitionProps) {
  const previous = useRef(route);
  const counter = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [move, setMove] = useState<Move | null>(null);

  // Runs before the new route is painted, so it never shows a frame without the move.
  useLayoutEffect(() => {
    const from = previous.current;
    previous.current = route;
    if (from === route) return;
    const leavingMenu = from.screen === 'main-menu';
    const arrivingMenu = route.screen === 'main-menu';
    if (leavingMenu === arrivingMenu || reduceMotion) return;
    counter.current += 1;
    setMove({ id: counter.current, from, back: arrivingMenu });
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setMove(null), ROUTE_TRANSITION_MS + 40);
  }, [route, reduceMotion]);
  useLayoutEffect(() => () => clearTimeout(timer.current), []);

  const group = routeGroup(route);
  // The main menu animates its own parts while it arrives, so its wrapper doesn't fade it too.
  const arrivalClass = move ? (move.back ? 'is-quiet' : 'is-forward') : '';

  return (
    <>
      <div key={group} className={`enc-screen-in ${arrivalClass}`}>
        <RoutePhaseContext.Provider value={move?.back ? 'in' : undefined}>{render(route)}</RoutePhaseContext.Provider>
      </div>
      {move ? (
        <div key={move.id} className={`enc-leaving ${move.back ? 'is-back' : 'is-forward'}`} aria-hidden="true">
          <Inert>
            <RoutePhaseContext.Provider value={move.back ? undefined : 'out'}>
              {render(move.from)}
            </RoutePhaseContext.Provider>
          </Inert>
        </div>
      ) : null}
    </>
  );
}
