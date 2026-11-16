import type { Scenario } from '../../registry';
import { SETTINGS_SCENARIOS, type SettingsScenarioProps } from '../settings/scenarios';
import { PLUGIN_MOCK, type MockPick, type PluginMockData } from '../../mock/plugins';

/*
 * Settings › Plugins (doc-32): the Settings View on the Plugins section over the mock plugin host (mock/plugins.ts).
 * Install plugin's file dialog returns what each scenario's `pick` says.
 */

const template = SETTINGS_SCENARIOS.find((s) => s.id === 'sec-plugins')!.props;

function scenario(id: string, label: string, pluginId: string | null, data: Partial<PluginMockData> = {}): Scenario<SettingsScenarioProps> {
  return {
    id,
    label,
    props: { ...template, scenarioId: id, start: { section: 5, pluginId }, pluginData: { ...PLUGIN_MOCK, ...data } },
  };
}

const pick = (p: MockPick) => ({ pick: p });

export const READINESS_PLUGINS = PLUGIN_MOCK.plugins.map((p) => {
  if (p.id === 'usdb') {
    return { ...p, state: 'running' as const, readiness: { ready: false, message: 'Getting the song list', progress: 0.4 } };
  }
  if (p.id === 'stems') {
    return { ...p, state: 'running' as const, readiness: { ready: false, message: 'Wrong username or password', action: 'options' as const } };
  }
  if (p.id === 'party-lights') {
    return { ...p, state: 'running' as const, message: null, readiness: { ready: false, message: "The lights didn't answer", action: 'retry' as const } };
  }
  return p;
});

export const PLUGINS_SCENARIOS: Scenario<SettingsScenarioProps>[] = [
  scenario('list', 'Five plugins (install: new plugin)', null),
  scenario('list-update', 'Five plugins (install: update)', null, pick('Update')),
  scenario('list-not-plugin', 'Five plugins (install: not a plugin)', null, pick('Not a plugin')),
  scenario('empty', 'No plugins yet', null, { plugins: [], values: {} }),
  scenario('page', 'USDB page', 'usdb'),
  scenario('page-off', 'Stem Splitter page, off', 'stems'),
  scenario('page-changed', 'Changed since turned on', 'party-lights'),
  scenario('page-unavailable', 'Not available here', 'lyrics'),
  scenario('list-ready', 'Plugins list with readiness', null, { plugins: READINESS_PLUGINS }),
  scenario('page-ready-progress', 'Readiness: getting the list', 'usdb', { plugins: READINESS_PLUGINS }),
  scenario('page-ready-options', 'Readiness: wrong password', 'stems', { plugins: READINESS_PLUGINS }),
  scenario('page-ready-retry', "Readiness: didn't answer", 'party-lights', { plugins: READINESS_PLUGINS }),
];
