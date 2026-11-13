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
  { id: 'query-results', label: 'Query with results ("mid")', props: { songs: SONGS, recent: RECENT, initialQuery: 'mid' } },
  // "midnite" is three edits from "Midnight", beyond bd-m00's one typo for a 7-letter word, so the typo
  // scenario uses "midnigt" (one letter missing). Raise with the planner.
  { id: 'typo', label: 'Typo that still matches ("midnigt")', props: { songs: SONGS, recent: RECENT, initialQuery: 'midnigt' } },
  { id: 'no-results', label: 'No results ("zzqx")', props: { songs: SONGS, recent: RECENT, initialQuery: 'zzqx' } },
  { id: 'ten-thousand', label: '10,000 songs ("night")', props: { songs: manySongs(10000), recent: RECENT, initialQuery: 'night' } },
];
