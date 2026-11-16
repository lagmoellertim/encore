import { registerPrototype } from '../../registry';
import { songsWith } from '../../environment';
import { LIBRARY_SCENARIOS } from './scenarios';
import { LibraryApproved, type LibraryScenarioProps } from './LibraryApproved';
import { LibraryEncoreJourney } from './LibraryEncoreJourney';
import { LibraryGetSongsEntry } from './LibraryGetSongsEntry';

/*
 * Library (bd-p2.30.2): the real LibraryView as the Approved entry. Encore (2026-11-14) is the new UI concept, from the canvas board
 * "G1 · Grain on the stage only".
 */

registerPrototype<LibraryScenarioProps>({
  id: 'library',
  title: 'Library',
  flowOrder: 1,
  scenarios: LIBRARY_SCENARIOS,
  ideas: [
    {
      id: 'encore-journey',
      label: 'Encore, into Get Ready',
      component: LibraryEncoreJourney,
      knobs: [],
    },
    {
      id: 'get-songs-entry',
      label: 'Get songs next to Settings',
      component: ({ knobs: _knobs, ...p }) => <LibraryGetSongsEntry {...p} />,
      knobs: [],
    },
    {
      id: 'preview-playing',
      label: 'Approved, preview playing',
      component: ({ knobs: _knobs, ...p }) => <LibraryApproved {...p} previewPlaying />,
      knobs: [],
    },
  ],
  approved: LibraryApproved,
  environment: (props, env) => {
    const songs = songsWith(props.songs, env);
    return songs === props.songs ? props : { ...props, songs };
  },
});
