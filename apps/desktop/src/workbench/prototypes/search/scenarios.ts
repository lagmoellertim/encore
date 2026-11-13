import { SONGS, manySongs } from '../../scenarios';
import type { Scenario } from '../../registry';
import type { SearchScenarioProps } from './index';

/*
 * The search screen's states (doc-25 "States"), built from the shared mock songs. The workbench
 * filters `songs` by the query the player types, so each scenario is a library and where the query starts.
 */
const RECENT = SONGS.slice(0, 5);

export const SEARCH_SCENARIOS: Scenario<SearchScenarioProps>[] = [
  { id: 'no-query', label: 'No query yet', props: { songs: SONGS, recent: RECENT, initialQuery: '' } },
  { id: 'query-results', label: 'Query with results ("queen")', props: { songs: SONGS, recent: RECENT, initialQuery: 'queen' } },
  // The typo scenario uses "quen" (one letter missing from "queen"), a single typo for a 5-letter word, as the
  // old "midnigt" was for "midnight". Raise with the planner.
  { id: 'typo', label: 'Typo that still matches ("quen")', props: { songs: SONGS, recent: RECENT, initialQuery: 'quen' } },
  { id: 'no-results', label: 'No results ("zzqx")', props: { songs: SONGS, recent: RECENT, initialQuery: 'zzqx' } },
  { id: 'ten-thousand', label: '10,000 songs ("love")', props: { songs: manySongs(10000), recent: RECENT, initialQuery: 'love' } },
];
