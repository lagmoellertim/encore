import { registerPrototype } from '../../registry';
import { Toast } from '../../../design-system/encore';
import { SettingsWorkbench, type Note } from '../settings/SettingsWorkbench';
import type { SettingsScenarioProps } from '../settings/scenarios';
import { PLUGINS_SCENARIOS } from './scenarios';
import { PluginsReadiness } from './PluginsReadiness';

/* Settings › Plugins (doc-32, approved): the real Settings View on its Plugins section, over the mock plugin host. */

function Notes({ notes }: { notes: Note[] }) {
  return (
    <div className="enc enck-toasts" aria-live="polite">
      {notes.map((n) => (
        <Toast key={n.id} message={n.message} tone={n.type === 'warning' ? 'warn' : 'info'} />
      ))}
    </div>
  );
}

function PluginsApproved(props: SettingsScenarioProps) {
  return <SettingsWorkbench {...props} Notes={Notes} />;
}

registerPrototype<SettingsScenarioProps>({
  id: 'plugins',
  title: 'Settings › Plugins',
  flowOrder: 6,
  scenarios: PLUGINS_SCENARIOS,
  ideas: [
    {
      id: 'readiness',
      label: 'Readiness (doc-33)',
      component: PluginsReadiness,
      knobs: [{ id: 'show', label: 'Opens on', kind: 'select', options: ['List', 'Page: getting the list', 'Page: wrong password', "Page: didn't answer"], default: 'List' }],
    },
  ],
  approved: PluginsApproved,
});
