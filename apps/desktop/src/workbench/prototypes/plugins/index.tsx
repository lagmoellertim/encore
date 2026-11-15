import { registerPrototype } from '../../registry';
import { PLUGINS_SCENARIOS, type PluginsScenarioProps } from './scenarios';
import { PluginsSettings } from './PluginsSettings';

/* Settings › Plugins (doc-31, Plugin Host Spec, draft): the plugin list, a plugin's page, install, trust, options. */

registerPrototype<PluginsScenarioProps>({
  id: 'plugins',
  title: 'Settings › Plugins',
  flowOrder: 6,
  scenarios: PLUGINS_SCENARIOS,
  ideas: [
    {
      id: 'section-pages',
      label: 'Section and pages',
      component: PluginsSettings,
      knobs: [
        { id: 'saving', label: 'Options save', kind: 'select', options: ['Each change', 'Save button'], default: 'Each change' },
        { id: 'state', label: 'State in the list', kind: 'select', options: ['Chip', 'Text'], default: 'Chip' },
        { id: 'picked', label: 'File picked', kind: 'select', options: ['New plugin', 'Update', 'Same version', 'Not a plugin', 'Cancelled'], default: 'New plugin' },
      ],
    },
  ],
});
