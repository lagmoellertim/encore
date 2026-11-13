import { registerPrototype } from '../../registry';
import { SETTINGS_SCENARIOS, type SettingsScenarioProps } from './scenarios';
import { SettingsWorkbench } from './SettingsWorkbench';
import { micsWith } from '../../environment';
import { levelsFor } from '../../scenarios';

/* Settings (bd-p2.30.5): the View and its container-side state, shown as the Approved entry with mock data. */

registerPrototype<SettingsScenarioProps>({
  id: 'settings',
  title: 'Settings',
  flowOrder: 5,
  scenarios: SETTINGS_SCENARIOS,
  ideas: [],
  approved: SettingsWorkbench,
  environment: (props, env) => {
    const mics = micsWith(props.mics, env);
    return mics === props.mics ? props : { ...props, mics, levels: levelsFor(mics) };
  },
});
