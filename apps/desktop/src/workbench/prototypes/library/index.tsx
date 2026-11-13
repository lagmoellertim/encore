import { registerPrototype } from '../../registry';
import type { LibraryViewData } from '../../../components/library/LibraryView';
import { LIBRARY_SCENARIOS } from './scenarios';
import { LibraryApproved } from './LibraryApproved';

/* Library (bd-p2.30.2): the real LibraryView as the Approved entry, with no ideas of its own yet. */

registerPrototype<LibraryViewData>({
  id: 'library',
  title: 'Library',
  flowOrder: 1,
  scenarios: LIBRARY_SCENARIOS,
  ideas: [],
  approved: LibraryApproved,
});
