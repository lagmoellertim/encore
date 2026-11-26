import { MainMenuView } from '../../../components/main-menu/MainMenuView';
import { useFramePaused } from '../../paused';
import type { MainMenuScenarioProps } from './scenarios';

/** The Approved entry: the real MainMenuView, fed from a scenario. Choosing logs where the app would go. */
export function MainMenuApproved({ songCount, covers, appVersion }: MainMenuScenarioProps) {
  const still = useFramePaused();
  const log = (name: string) => console.info(`[workbench main-menu] ${name}`);
  return (
    <MainMenuView
      covers={covers}
      appVersion={appVersion}
      emptyLibrary={songCount === 0}
      still={still}
      onSing={() => log('open library')}
      onSettings={() => log('open settings')}
      onQuit={() => log('quit')}
    />
  );
}
