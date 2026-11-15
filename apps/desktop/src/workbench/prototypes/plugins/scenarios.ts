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

export const PLUGINS_SCENARIOS: Scenario<SettingsScenarioProps>[] = [
  scenario('list', 'Five plugins (install: new plugin)', null),
  scenario('list-update', 'Five plugins (install: update)', null, pick('Update')),
  scenario('list-not-plugin', 'Five plugins (install: not a plugin)', null, pick('Not a plugin')),
  scenario('empty', 'No plugins yet', null, { plugins: [], values: {} }),
  scenario('page', 'USDB page', 'usdb'),
  scenario('page-off', 'Stem Splitter page, off', 'stems'),
  scenario('page-changed', 'Changed since turned on', 'party-lights'),
  scenario('page-unavailable', 'Not available here', 'lyrics'),
];
