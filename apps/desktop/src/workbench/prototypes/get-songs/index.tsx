import { registerPrototype } from '../../registry';
import { GET_SONGS_SCENARIOS } from './scenarios';
import { GetSongs } from './GetSongs';
import type { GetSongsScenarioProps } from './types';

/*
 * Get Songs (bd-p3.2, exploration 2026-11-15): finding songs on the song sources and getting them into the library.
 * No View yet, so no Approved entry. The data follows the source protocol sketched in doc-30 on the plugin host
 * (doc-31) until the Song Source spec exists.
 */

registerPrototype<GetSongsScenarioProps>({
  id: 'get-songs',
  title: 'Get Songs',
  flowOrder: 1.5,
  scenarios: GET_SONGS_SCENARIOS,
  ideas: [],
  approved: GetSongs,
});
