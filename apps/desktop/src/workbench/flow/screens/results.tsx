import { useEffect, useMemo, useRef } from 'react';
import { recordResult, nameResultSlot, resultsViewFor } from '../../mock/results';
import { ResultsScreen, type ResultsLayout } from '../../prototypes/results/ResultsScreen';
import { cardRow, rankedList, winnerAndList } from '../../prototypes/results/layouts';
import { useFlowPrefs } from '../flowPrefs';
import type { FlowNav, FlowScreen } from '../types';
import { setLibrary, setupFor, type SungResults, type World } from '../world';

/*
 * Results in the flow (bd-p2.31.6): the Results prototype over the world. The song just sung is saved to the world when
 * the screen opens (once), so Library's Recently played has it and records count it from then on. Back to library
 * focuses the song just sung; Sing again starts Sing with the same setup and the names given here; a name given to an
 * anonymous row is kept for the next Get Ready. The dock's Results idea picks the layout.
 */

/** The Results ideas the dock offers, in order. The first one is the default. */
export const RESULTS_IDEAS: { id: string; label: string; layout: ResultsLayout }[] = [
  { id: 'list', label: 'Ranked list', layout: rankedList },
  { id: 'cards', label: 'Card row', layout: cardRow },
  { id: 'winner', label: 'Winner and list', layout: winnerAndList },
];

function FlowResults({ world, nav, sung, layout }: { world: World; nav: FlowNav; sung: SungResults; layout: ResultsLayout }) {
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
    <ResultsScreen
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
      knobs={{ reduce: reduceMotion }}
      layout={layout}
    />
  );
}

export const screen: FlowScreen = {
  route: 'results',
  render: (world, nav, shell) => {
    const route = shell.route;
    if (route.screen !== 'results') return null;
    const sung = route.data as SungResults;
    const idea = RESULTS_IDEAS.find((i) => i.id === world.resultsIdea) ?? RESULTS_IDEAS[0];
    // A key per result, so each result starts its own arrival, even for the same song.
    return <FlowResults key={sung.resultId} world={world} nav={nav} sung={sung} layout={idea.layout} />;
  },
};
