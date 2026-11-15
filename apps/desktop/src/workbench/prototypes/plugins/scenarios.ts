import type { Scenario } from '../../registry';

/*
 * Mock data for Settings › Plugins (doc-31, Plugin Host Spec, draft). The types follow the spec's PluginInfo and
 * option specs; they move to ipc/bindings.ts once the host exists. Plugin names here are examples only.
 */

export type PluginState = 'off' | 'ready' | 'running' | 'unavailable' | 'error';

export type OptionType = 'checkbox' | 'text' | 'password' | 'select' | 'multiselect';

export interface OptionChoice {
  value: string;
  label: string;
}

export interface OptionSpec {
  key: string;
  type: OptionType;
  label: string;
  help?: string;
  required?: boolean;
  default?: boolean | string | string[];
  placeholder?: string;
  choices?: OptionChoice[];
}

/** What the frontend gets for an option: passwords only as whether one is saved. */
export type OptionValue = boolean | string | string[] | { set: boolean };

export interface PluginInfo {
  id: string;
  name: string;
  version: string;
  description?: string;
  homepage?: string;
  /** The bundled icon as a URL the webview can load; absent when the plugin has none. */
  icon?: string;
  state: PluginState;
  message?: string;
  options: OptionSpec[];
}

/** A zip the system file dialog returned, with what its plugin.toml says. */
export interface ZipCandidate {
  path: string;
  fileName: string;
  id: string;
  name: string;
  version: string;
  /** The icon read from the zip, if it has one. */
  icon?: string;
}

export type PluginsOverlay =
  | { kind: 'trust'; id: string }
  | { kind: 'update'; zip: string }
  | { kind: 'remove'; id: string }
  | { kind: 'edit'; id: string; key: string };

export interface PluginsStart {
  /** Opens this plugin's page. */
  page?: string;
  /** Focused row on the list or the page. */
  row?: number;
  overlay?: PluginsOverlay;
  /** The message a failed options/apply left on the page. */
  applyError?: string;
}

export interface PluginsScenarioProps {
  scenarioId: string;
  plugins: PluginInfo[];
  values: Record<string, Record<string, OptionValue>>;
  /** What the system file dialog returns, by the File picked knob. */
  zips: ZipCandidate[];
  start?: PluginsStart;
}

/* Example icons as the plugins would bundle them: their own art, drawn on their own background (or none). */
const svg = (body: string) => `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${body}</svg>`)}`;
const ICON_USDB = svg('<rect width="64" height="64" rx="14" fill="#2f6bff"/><path d="M20 18v18a12 12 0 0 0 24 0V18" fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round"/><circle cx="32" cy="50" r="0"/>');
const ICON_STEMS = svg('<rect width="64" height="64" rx="14" fill="#1d1b19"/><g stroke-linecap="round" stroke-width="6"><path d="M14 26v12" stroke="#ff7a59"/><path d="M24 18v28" stroke="#ffc23d"/><path d="M34 22v20" stroke="#7ee08a"/><path d="M44 14v36" stroke="#6cc6ff"/><path d="M54 28v8" stroke="#c39bff"/></g>');
const ICON_LIGHTS = svg('<circle cx="32" cy="28" r="16" fill="#ffc23d"/><path d="M24 46h16M26 54h12" stroke="#ffc23d" stroke-width="5" stroke-linecap="round"/>');
const ICON_WORDS = svg('<rect width="64" height="64" rx="14" fill="#e8436b"/><text x="32" y="44" font-family="Georgia, serif" font-size="34" font-weight="700" text-anchor="middle" fill="#fff">Aa</text>');

const USDB: PluginInfo = {
  id: 'usdb',
  name: 'USDB',
  version: '1.0.0',
  description: 'The UltraStar community song database',
  homepage: 'https://usdb.animux.de',
  icon: ICON_USDB,
  state: 'ready',
  options: [
    { key: 'username', type: 'text', label: 'Username', required: true, placeholder: 'Your USDB name' },
    { key: 'password', type: 'password', label: 'Password', required: true },
    {
      key: 'videoQuality',
      type: 'select',
      label: 'Video quality',
      default: '1080',
      choices: [
        { value: '1080', label: '1080p' },
        { value: '720', label: '720p' },
        { value: 'none', label: 'No video' },
      ],
    },
    {
      key: 'languages',
      type: 'multiselect',
      label: 'Languages',
      help: 'Only show songs in these languages',
      default: ['en', 'de'],
      choices: [
        { value: 'en', label: 'English' },
        { value: 'de', label: 'German' },
        { value: 'fr', label: 'French' },
        { value: 'es', label: 'Spanish' },
      ],
    },
    { key: 'duetsOnly', type: 'checkbox', label: 'Duets only', default: false },
  ],
};

const STEMS: PluginInfo = {
  id: 'stems',
  name: 'Stem Splitter',
  version: '0.3.1',
  description: 'Splits a song into voice and music',
  icon: ICON_STEMS,
  state: 'off',
  options: [
    {
      key: 'model',
      type: 'select',
      label: 'Quality',
      default: 'fast',
      choices: [
        { value: 'fast', label: 'Fast' },
        { value: 'best', label: 'Best' },
      ],
    },
    { key: 'gpu', type: 'checkbox', label: 'Use the graphics card', help: 'Faster on computers that have one', default: true },
  ],
};

const LYRICS: PluginInfo = {
  id: 'lyrics',
  name: 'Lyrics Finder',
  version: '2.0.0',
  description: 'Fills in missing lyrics',
  state: 'unavailable',
  message: 'Needs python3',
  options: [],
};

const LIGHTS: PluginInfo = {
  id: 'party-lights',
  name: 'Party Lights',
  version: '1.2.0',
  description: 'Lights that follow the song',
  icon: ICON_LIGHTS,
  state: 'off',
  message: 'Party Lights changed. Turn it on again to use it.',
  options: [{ key: 'bridge', type: 'text', label: 'Bridge address', placeholder: '192.168.1.20' }],
};

const BROKEN: PluginInfo = {
  id: 'scoreboard',
  name: 'Scoreboard',
  version: '0.9.0',
  state: 'error',
  message: 'Stopped working',
  options: [],
};

const ALL = [USDB, STEMS, LYRICS, LIGHTS, BROKEN];

const VALUES: PluginsScenarioProps['values'] = {
  usdb: { username: 'ana', password: { set: true }, videoQuality: '1080', languages: ['en', 'de'], duetsOnly: false },
  stems: { model: 'fast', gpu: true },
  'party-lights': { bridge: '' },
};

const ZIPS: ZipCandidate[] = [
  { path: '~/Downloads/usdb-1.1.0.zip', fileName: 'usdb-1.1.0.zip', id: 'usdb', name: 'USDB', version: '1.1.0', icon: ICON_USDB },
  { path: '~/Downloads/word-games-0.1.0.zip', fileName: 'word-games-0.1.0.zip', id: 'word-games', name: 'Word Games', version: '0.1.0', icon: ICON_WORDS },
  { path: '~/Downloads/stems-0.3.1.zip', fileName: 'stems-0.3.1.zip', id: 'stems', name: 'Stem Splitter', version: '0.3.1', icon: ICON_STEMS },
];

const base = { plugins: ALL, values: VALUES, zips: ZIPS };

export const PLUGINS_SCENARIOS: Scenario<PluginsScenarioProps>[] = [
  { id: 'list', label: 'Five plugins', props: { scenarioId: 'list', ...base } },
  { id: 'empty', label: 'No plugins yet', props: { scenarioId: 'empty', plugins: [], values: {}, zips: ZIPS } },
  { id: 'page', label: 'USDB page', props: { scenarioId: 'page', ...base, start: { page: 'usdb', row: 0 } } },
  {
    id: 'page-error',
    label: 'USDB, wrong password',
    props: { scenarioId: 'page-error', ...base, start: { page: 'usdb', row: 2, applyError: 'Wrong username or password' } },
  },
  { id: 'page-changed', label: 'Changed since turned on', props: { scenarioId: 'page-changed', ...base, start: { page: 'party-lights', row: 0 } } },
  { id: 'page-unavailable', label: 'Not available here', props: { scenarioId: 'page-unavailable', ...base, start: { page: 'lyrics', row: 0 } } },
  { id: 'edit', label: 'Typing a username', props: { scenarioId: 'edit', ...base, start: { page: 'usdb', row: 1, overlay: { kind: 'edit', id: 'usdb', key: 'username' } } } },
  {
    id: 'trust',
    label: 'Turn on after install',
    props: {
      scenarioId: 'trust',
      ...base,
      plugins: [...ALL, { id: 'word-games', name: 'Word Games', version: '0.1.0', description: 'Guess the next line', icon: ICON_WORDS, state: 'off', options: [] }],
      start: { overlay: { kind: 'trust', id: 'word-games' } },
    },
  },
  { id: 'update', label: 'Update prompt', props: { scenarioId: 'update', ...base, start: { overlay: { kind: 'update', zip: '~/Downloads/usdb-1.1.0.zip' } } } },
  { id: 'remove', label: 'Remove prompt', props: { scenarioId: 'remove', ...base, start: { page: 'stems', row: 3, overlay: { kind: 'remove', id: 'stems' } } } },
];
