import { useMemo } from 'react';
import { useRoutePhase } from '../../../shell/RouteTransition';
import { MainMenuView } from '../../../components/main-menu/MainMenuView';
import { useFlowPrefs } from '../flowPrefs';
import type { FlowNav, FlowScreen } from '../types';
import type { World } from '../world';

/*
 * The main menu in the flow: the real MainMenuView, where the app starts. Its covers are the world's songs'. Sing and
 * Settings go through the shell's transitions; Quit is logged, as the workbench has no window to close.
 */

function FlowMainMenu({ world, nav }: { world: World; nav: FlowNav }) {
  const { reduceMotion } = useFlowPrefs();
  const phase = useRoutePhase();
  const covers = useMemo(() => [...new Set(world.songs.map((s) => s.cover).filter((c): c is string => !!c))], [world.songs]);
  return (
    <MainMenuView
      covers={covers}
      appVersion="0.4.0"
      emptyLibrary={world.songs.length === 0}
      still={reduceMotion}
      phase={phase}
      onSing={() => nav.go({ type: 'SWITCH_TAB', tab: 'library' })}
      onSettings={() => nav.go({ type: 'SWITCH_TAB', tab: 'settings' })}
      onQuit={() => console.info('[flow main menu] quit')}
    />
  );
}

export const screen: FlowScreen = {
  route: 'main-menu',
  render: (world, nav, shell) => {
    if (shell.route.screen !== 'main-menu') return null;
    return <FlowMainMenu world={world} nav={nav} />;
  },
};
