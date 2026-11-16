import { GetSongs } from '../../prototypes/get-songs/GetSongs';
import { GET_SONGS_SCENARIOS } from '../../prototypes/get-songs/scenarios';
import type { FlowNav, FlowScreen } from '../types';
import type { World } from '../world';

const DEFAULT_STORE = GET_SONGS_SCENARIOS[0].props;

function FlowGetSongs({ nav }: { nav: FlowNav }) {
  return (
    <GetSongs
      {...DEFAULT_STORE}
      knobs={{}}
      onBackToLibrary={() => nav.go({ type: 'SWITCH_TAB', tab: 'library' })}
      onOpenSettings={() => nav.go({ type: 'SWITCH_TAB', tab: 'settings' })}
    />
  );
}

export const screen: FlowScreen = {
  route: 'get-songs',
  render(_world: World, nav: FlowNav) {
    return <FlowGetSongs nav={nav} />;
  },
};
