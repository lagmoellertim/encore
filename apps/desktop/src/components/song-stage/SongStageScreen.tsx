import { useEffect, useRef, useState } from 'react';
import type { ScreenRoute } from '../../shell/types';
import { useSettings } from '../../hooks/useSettings';
import { LibraryScreen } from '../library/LibraryScreen';
import { GetReadyScreen } from '../get-ready/GetReadyScreen';
import { SingScreen } from '../sing/SingScreen';
import { SongStage } from './SongStage';
import { useReadyToSingFlight, type ReadyToSingPhase } from './useReadyToSingFlight';

/*
 * The song stage (Encore, 2026-11-15): Library, Get Ready and Sing on one stage, so the moves between them play
 * instead of cutting. The shell's routes and Back rules are unchanged; this only reads the route.
 *
 * - Library and Get Ready share one frame (SongStage): Sing on Library glides the card to the left and the singers in;
 *   Back on Get Ready glides it back. Library stays mounted under Get Ready, and Get Ready stays mounted until it has
 *   glided out.
 * - Start on Get Ready flies the card and the singers into Sing (useReadyToSingFlight): Get Ready stays drawn under
 *   Sing until everything has landed.
 *
 * With Reduce motion the screens switch without moving.
 */

type SongRoute = Extract<ScreenRoute, { screen: 'library' | 'get-ready' | 'sing' }>;
type GetReadyRoute = Extract<ScreenRoute, { screen: 'get-ready' }>;

/** How long the glide takes (song-stage.css --encf-move), plus a little: Get Ready unmounts once it has glided out. */
const GLIDE_MS = 680;

export function SongStageScreen({ route }: { route: SongRoute }) {
  const { settings } = useSettings();
  const reduce = settings.reduce_motion || (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false);

  // Get Ready's route, kept while it glides out (Back) or while the flight into Sing runs.
  const [getReady, setGetReady] = useState<GetReadyRoute | null>(route.screen === 'get-ready' ? route : null);
  const [phase, setPhase] = useState<ReadyToSingPhase>(route.screen === 'sing' ? 'sing' : 'ready');
  // The route changed: work out the phase while rendering (React's pattern for state that follows a prop), so the first
  // frame on Sing is already the flight and Get Ready is still there to fly from.
  const [shownRoute, setShownRoute] = useState(route);
  if (shownRoute !== route) {
    setShownRoute(route);
    if (route.screen === 'get-ready') {
      setGetReady(route);
      setPhase('ready');
    } else if (route.screen === 'sing') {
      // From Get Ready the flight runs; from anywhere else Sing simply shows.
      setPhase(shownRoute.screen === 'get-ready' && getReady && !reduce && !document.hidden ? 'flying' : 'sing');
    } else {
      setPhase('ready');
    }
  }

  // Back to the Library: Get Ready stays until it has glided out.
  useEffect(() => {
    if (route.screen !== 'library' || !getReady) return;
    const t = setTimeout(() => setGetReady(null), reduce ? 0 : GLIDE_MS);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [route]);

  const wrapRef = useRef<HTMLDivElement | null>(null);
  const flightRef = useRef<HTMLDivElement | null>(null);
  useReadyToSingFlight(phase, wrapRef, flightRef, () => {
    setPhase('sing');
    setGetReady(null);
  });

  const singing = route.screen === 'sing';
  const showStage = !singing || phase === 'flying';

  return (
    <div ref={wrapRef} className="encrs" data-phase={singing ? phase : 'ready'}>
      {showStage ? (
        <div className="encrs-gr">
          <SongStage stage={route.screen === 'library' ? 'library' : 'get-ready'} still={reduce}>
            {(frame) => (
              <>
                <LibraryScreen frame={frame.library} active={route.screen === 'library'} />
                {getReady ? (
                  <GetReadyScreen
                    key={getReady.songId}
                    songId={getReady.songId}
                    summary={getReady.summary}
                    song={getReady.song}
                    from={getReady.from}
                    frame={frame.getReady}
                    active={route.screen === 'get-ready'}
                  />
                ) : null}
              </>
            )}
          </SongStage>
        </div>
      ) : null}
      {singing ? (
        <div className="encrs-sing">
          <SingScreen setup={route.setup} />
        </div>
      ) : null}
      <div ref={flightRef} className="enc encrs-flight" aria-hidden="true" />
    </div>
  );
}
