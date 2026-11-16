import { useCallback, useState } from 'react';
import type { PluginsSectionProps, PickedZip } from '../../components/settings/usePluginsSection';
import type { PluginInfo, PluginValue } from '../../components/viewTypes';

/*
 * A mock plugin host for the workbench (doc-31, doc-32): example plugins, the zips the file dialog "returns", and
 * usePluginMock, which gives SettingsView the plugin props and keeps their state like the host does. Shared by the
 * Settings and Settings › Plugins prototypes and the flow. Plugin names are examples only.
 */

/** A zip the system file dialog returns, with what its plugin.toml says. */
export interface MockZip {
  path: string;
  fileName: string;
  id: string;
  name: string;
  version: string;
  icon?: string;
}

/** What Install plugin's file dialog returns in the mock. */
export type MockPick = 'New plugin' | 'Update' | 'Same version' | 'Not a plugin' | 'Cancelled';

export interface PluginMockData {
  plugins: PluginInfo[];
  values: Record<string, Record<string, PluginValue>>;
  zips: MockZip[];
  pick?: MockPick;
}

/* Example icons as the plugins would bundle them: their own art, drawn on their own background (or none). */
const svg = (body: string) => `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${body}</svg>`)}`;
const ICON_USDB = svg('<rect width="64" height="64" rx="14" fill="#2f6bff"/><path d="M20 18v18a12 12 0 0 0 24 0V18" fill="none" stroke="#fff" stroke-width="7" stroke-linecap="round"/><circle cx="32" cy="50" r="0"/>');
const ICON_STEMS = svg('<rect width="64" height="64" rx="14" fill="#1d1b19"/><g stroke-linecap="round" stroke-width="6"><path d="M14 26v12" stroke="#ff7a59"/><path d="M24 18v28" stroke="#ffc23d"/><path d="M34 22v20" stroke="#7ee08a"/><path d="M44 14v36" stroke="#6cc6ff"/><path d="M54 28v8" stroke="#c39bff"/></g>');
const ICON_LIGHTS = svg('<circle cx="32" cy="28" r="16" fill="#ffc23d"/><path d="M24 46h16M26 54h12" stroke="#ffc23d" stroke-width="5" stroke-linecap="round"/>');
export const ICON_WORDS = svg('<rect width="64" height="64" rx="14" fill="#e8436b"/><text x="32" y="44" font-family="Georgia, serif" font-size="34" font-weight="700" text-anchor="middle" fill="#fff">Aa</text>');

export const USDB: PluginInfo = {
  id: 'usdb',
  name: 'USDB',
  version: '1.0.0',
  description: 'The UltraStar community song database',
  homepage: 'https://usdb.animux.de',
  icon: ICON_USDB,
  state: 'ready',
  can_turn_on: true,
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
  can_turn_on: true,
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
  can_turn_on: false,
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
  can_turn_on: true,
  message: 'Party Lights changed. Turn it on again to use it.',
  options: [{ key: 'bridge', type: 'text', label: 'Bridge address', placeholder: '192.168.1.20' }],
};

const BROKEN: PluginInfo = {
  id: 'scoreboard',
  name: 'Scoreboard',
  version: '0.9.0',
  state: 'error',
  can_turn_on: true,
  message: 'Stopped working',
  options: [],
};

export const MOCK_PLUGINS: PluginInfo[] = [USDB, STEMS, LYRICS, LIGHTS, BROKEN];

export const MOCK_PLUGIN_VALUES: Record<string, Record<string, PluginValue>> = {
  usdb: { username: 'ana', password: { set: true }, videoQuality: '1080', languages: ['en', 'de'], duetsOnly: false },
  stems: { model: 'fast', gpu: true },
  'party-lights': { bridge: '' },
};

export const MOCK_ZIPS: MockZip[] = [
  { path: '~/Downloads/usdb-1.1.0.zip', fileName: 'usdb-1.1.0.zip', id: 'usdb', name: 'USDB', version: '1.1.0', icon: ICON_USDB },
  { path: '~/Downloads/word-games-0.1.0.zip', fileName: 'word-games-0.1.0.zip', id: 'word-games', name: 'Word Games', version: '0.1.0', icon: ICON_WORDS },
  { path: '~/Downloads/stems-0.3.1.zip', fileName: 'stems-0.3.1.zip', id: 'stems', name: 'Stem Splitter', version: '0.3.1', icon: ICON_STEMS },
];


export const PLUGIN_MOCK: PluginMockData = { plugins: MOCK_PLUGINS, values: MOCK_PLUGIN_VALUES, zips: MOCK_ZIPS };

const log = (name: string, ...args: unknown[]) => console.log(`[plugins mock] ${name}`, ...args);

/** The plugin props of SettingsView over a mock host. A password "wrong" is refused, as the echo plugin does. */
export function usePluginMock(data: PluginMockData = PLUGIN_MOCK): PluginsSectionProps {
  const [plugins, setPlugins] = useState(data.plugins);
  const [values, setValues] = useState(data.values);
  const pick = data.pick ?? 'New plugin';
  const patch = (id: string, change: Partial<PluginInfo>) => setPlugins((ps) => ps.map((p) => (p.id === id ? { ...p, ...change } : p)));

  const onPickPluginZip = useCallback(async (): Promise<PickedZip> => {
    log('plugins_pick_zip', pick);
    if (pick === 'Cancelled') return null;
    if (pick === 'Not a plugin') return { error: "This zip isn't a plugin" };
    const zip =
      pick === 'Update'
        ? data.zips.find((z) => z.id === 'usdb')
        : pick === 'Same version'
          ? data.zips.find((z) => z.id === 'stems')
          : data.zips.find((z) => !plugins.some((p) => p.id === z.id));
    if (!zip) return null;
    return { path: zip.path, zip: { id: zip.id, name: zip.name, version: zip.version, description: null, homepage: null, icon: zip.icon ?? null, options: [] } };
  }, [pick, data.zips, plugins]);

  return {
    plugins,
    onPickPluginZip,
    onInstallPlugin: async (path) => {
      log('plugins_install', path);
      const zip = data.zips.find((z) => z.path === path)!;
      const existing = plugins.find((p) => p.id === zip.id);
      const info: PluginInfo = existing
        ? { ...existing, version: zip.version, state: 'off', message: null }
        : { id: zip.id, name: zip.name, version: zip.version, icon: zip.icon, state: 'off', can_turn_on: true, options: [] };
      setPlugins((ps) => (existing ? ps.map((p) => (p.id === zip.id ? info : p)) : [...ps, info]));
      return info;
    },
    onSetPluginEnabled: async (id, on) => {
      log('plugins_set_enabled', id, on);
      patch(id, { state: on ? 'ready' : 'off', message: null });
    },
    onLoadPluginOptions: async (id) => {
      const plugin = plugins.find((p) => p.id === id);
      const stored = values[id] ?? {};
      const out: Record<string, PluginValue> = { ...stored };
      for (const o of plugin?.options ?? []) {
        if (o.type === 'password') {
          const v = stored[o.key];
          out[o.key] = { set: typeof v === 'string' ? v.length > 0 : !!(v && typeof v === 'object' && !Array.isArray(v) && v.set) };
        }
      }
      return out;
    },
    onSetPluginOptions: async (id, change) => {
      log('plugins_options_set', id, change);
      setValues((vs) => ({ ...vs, [id]: { ...(vs[id] ?? {}), ...change } }));
      if (change.password === 'wrong') {
        return { key: 'password', message: 'Wrong username or password' };
      }
      setPlugins((ps) =>
        ps.map((p) => {
          if (p.id !== id) return p;
          if (p.readiness && !p.readiness.ready) {
            return { ...p, readiness: { ready: true } };
          }
          return p;
        })
      );
      return null;
    },
    onRemovePlugin: async (id) => {
      log('plugins_remove', id);
      setPlugins((ps) => ps.filter((p) => p.id !== id));
    },
    onRescanPlugins: () => log('plugins_rescan'),
    onOpenPluginsFolder: () => log('plugins_open_folder'),
  };
}
