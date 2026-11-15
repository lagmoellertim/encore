import { useEffect, useMemo, useRef } from 'react';
import { recordResult, nameResultSlot, resultsViewFor } from '../../mock/results';
import { ResultsView } from '../../../components/results/ResultsView';
import { useFlowPrefs } from '../flowPrefs';
import type { FlowNav, FlowScreen } from '../types';
import { setLibrary, setupFor, type SungResults, type World } from '../world';

/*
 * Results in the flow (bd-p2.31.6): the Results prototype over the world. The song just sung is saved to the world when
 * the screen opens (once), so Library's Recently played has it and records count it from then on. Back to library
 * focuses the song just sung; Sing again starts Sing with the same setup and the names given here; a name given to an
 * anonymous row is kept for the next Get Ready. 
 */

function FlowResults({ world, nav, sung }: { world: World; nav: FlowNav; sung: SungResults }) {
  // Read by the actions, so Sing again sees the names given a moment ago, not the ones from this render.
  const worldRef = useRef(world);
  worldRef.current = world;

  // Saves the result once it is on screen; the save is idempotent, so a remount does nothing twice.
  useEffect(() => {
    nav.updateWorld((w) => recordResult(w, sung));
  }, [nav, sung]);

  const props = useMemo(() => resultsViewFor(world, sung), [world, sung]);
  // Reduced motion from the global Motion option or the Reduce motion setting: everything shows at once.
  const { reduceMotion } = useFlowPrefs();

  return (
    <ResultsView
      props={{
        ...props,
        onBackToLibrary: () => {
          nav.updateWorld((w) => setLibrary(w, { focusSongId: sung.songId }));
          nav.go({ type: 'BACK_TO_LIBRARY' });
        },
        onSingAgain: () => {
          const setup = setupFor(worldRef.current, sung.songId);
          if (setup) nav.go({ type: 'SING_AGAIN', setup });
        },
        onNamed: (mic, name) => nav.updateWorld((w) => nameResultSlot(w, sung, mic, name)),
      }}
      still={reduceMotion}
    />
  );
}

export const screen: FlowScreen = {
  route: 'results',
  render: (world, nav, shell) => {
    const route = shell.route;
    if (route.screen !== 'results') return null;
    const sung = route.data as SungResults;
    // A key per result, so each result starts its own arrival, even for the same song.
    return <FlowResults key={sung.resultId} world={world} nav={nav} sung={sung} />;
  },
};
