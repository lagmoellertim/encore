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
  ideas: [
    {
      id: 'store',
      label: 'Store',
      component: GetSongs,
      knobs: [
        { id: 'cols', label: 'Covers per row', kind: 'number', min: 5, max: 8, step: 1, default: 7 },
        { id: 'sourceOnTiles', label: 'Source under covers', kind: 'select', options: ['With several sources', 'Always', 'Never'], default: 'With several sources' },
        { id: 'atOnce', label: 'Downloads at once', kind: 'number', min: 1, max: 6, step: 1, default: 3 },
        { id: 'hideOwned', label: 'Hide songs you have', kind: 'toggle', default: false },
        { id: 'samplePlaying', label: 'Sample playing (for a frame)', kind: 'toggle', default: false },
        { id: 'speed', label: 'Download speed', kind: 'select', options: ['Normal', 'Slow', 'Fast', 'Paused'], default: 'Normal' },
      ],
    },
  ],
});
