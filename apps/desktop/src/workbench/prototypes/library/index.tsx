import { registerPrototype } from '../../registry';
import { songsWith } from '../../environment';
import { LIBRARY_SCENARIOS } from './scenarios';
import { LibraryApproved, type LibraryScenarioProps } from './LibraryApproved';

/* Library (bd-p2.30.2): the real LibraryView as the Approved entry, with no ideas of its own yet. */

registerPrototype<LibraryScenarioProps>({
  id: 'library',
  title: 'Library',
  flowOrder: 1,
  scenarios: LIBRARY_SCENARIOS,
  ideas: [],
  approved: LibraryApproved,
  environment: (props, env) => {
    const songs = songsWith(props.songs, env);
    return songs === props.songs ? props : { ...props, songs };
  },
});
