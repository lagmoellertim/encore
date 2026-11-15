import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import {
  ConfirmDialog,
  HintBar,
  Icon,
  Notice,
  OnScreenKeyboard,
  Overlay,
  Panel,
  Picker,
  Screen,
  SettingRow,
  SideNav,
  Toast,
  Toggle,
  cx,
  useInputDevice,
  type Hint,
} from '../../../design-system/encore';
import { ScopeProvider, useAction } from '../../../input';
import { SECTIONS } from '../../../components/settings/useSettingsFocus';
import type { IdeaProps } from '../../registry';
import type { OptionSpec, OptionValue, PluginInfo, PluginsOverlay, PluginsScenarioProps, ZipCandidate } from './scenarios';
import '../../../components/settings/settings.css';
import './plugins.css';

/*
 * Settings › Plugins (idea "Section and pages"): a Plugins section in Settings, between Library and About. The list
 * shows every installed plugin with its state; a plugin opens its own page (Turn on, its options, Remove), the way a
 * mic opens its page. Install plugin opens the system file dialog (mocked by the File picked knob). Exploration code: it keeps its own
 * focus model instead of useSettingsFocus, and everything the app would call is logged.
 */

const log = (name: string, ...args: unknown[]) => console.log(`[plugins workbench] ${name}`, ...args);

const NAV = [...SECTIONS.slice(0, 5), { id: 'plugins', label: 'Plugins', icon: 'plug' as const, help: '' }, SECTIONS[5]];
const PLUGINS_SECTION = 5;

type Values = PluginsScenarioProps['values'];

type ListRow = { kind: 'plugin'; plugin: PluginInfo } | { kind: 'install' } | { kind: 'rescan' } | { kind: 'folder' };
type PageRow = { kind: 'enabled' } | { kind: 'option'; option: OptionSpec } | { kind: 'save' } | { kind: 'remove' };

const STATE_LABEL: Record<PluginInfo['state'], string> = {
  off: 'Off',
  ready: 'On',
  running: 'Running',
  unavailable: 'Unavailable',
  error: 'Error',
};

const isOn = (p: PluginInfo) => p.state === 'ready' || p.state === 'running';
const canTurnOn = (p: PluginInfo) => p.state !== 'unavailable' && p.state !== 'error';

/** The value an option shows: the stored one, else its default, else the type's empty value. */
function valueOf(values: Values, plugin: PluginInfo, option: OptionSpec): OptionValue {
  const stored = values[plugin.id]?.[option.key];
  if (stored !== undefined) return stored;
  if (option.default !== undefined) return option.default;
  switch (option.type) {
    case 'checkbox':
      return false;
    case 'multiselect':
      return [];
    case 'select':
      return option.choices?.[0]?.value ?? '';
    case 'password':
      return { set: false };
    default:
      return '';
  }
}

function initial(name: string) {
  return name.trim().charAt(0).toUpperCase();
}

/** The plugin's bundled icon, or its first letter on a tile when it has none (doc-31, "Icon"). */
function PluginTile({ name, icon, quiet, big }: { name: string; icon?: string; quiet?: boolean; big?: boolean }) {
  const [broken, setBroken] = useState(false);
  if (icon && !broken) {
    return (
      <span className={cx('enck-plugin-tile is-icon', big && 'is-big', quiet && 'is-quiet')}>
        <img src={icon} alt="" draggable={false} onError={() => setBroken(true)} />
      </span>
    );
  }
  return <span className={cx('enck-plugin-tile', big && 'is-big', quiet && 'is-quiet')}>{initial(name)}</span>;
}

export function PluginsSettings({ plugins: initialPlugins, values: initialValues, zips, start, knobs }: IdeaProps<PluginsScenarioProps>) {
  const saveEach = knobs.saving !== 'Save button';
  const stateLook = String(knobs.state ?? 'Chip');
  const picked = String(knobs.picked ?? 'New plugin');
  const { glyphDevice } = useInputDevice();
  const keyboard = glyphDevice === 'key';

  const [plugins, setPlugins] = useState(initialPlugins);
  const [values, setValues] = useState<Values>(initialValues);
  const [dirty, setDirty] = useState(false);
  const [section, setSection] = useState(PLUGINS_SECTION);
  const [zone, setZone] = useState<'nav' | 'rows'>('rows');
  const [page, setPage] = useState<string | null>(start?.page ?? null);
  const [row, setRow] = useState(start?.row ?? 0);
  const [chip, setChip] = useState(0);
  const [overlay, setOverlay] = useState<PluginsOverlay | null>(null);
  // A scenario's overlay opens after mount, so its input scope lands above the screen's, as when the app opens one.
  useEffect(() => {
    if (start?.overlay) setOverlay(start.overlay);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const [applyError, setApplyError] = useState<string | undefined>(start?.applyError);
  const [toasts, setToasts] = useState<{ id: number; message: string; tone?: 'warn' | 'success' }[]>([]);

  const toast = (message: string, tone?: 'warn' | 'success') => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, message, tone }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 4000);
  };

  const plugin = page ? plugins.find((p) => p.id === page) ?? null : null;

  const listRows: ListRow[] = [...plugins.map((p) => ({ kind: 'plugin' as const, plugin: p })), { kind: 'install' }, { kind: 'rescan' }, { kind: 'folder' }];
  const pageRows: PageRow[] = plugin
    ? [
        { kind: 'enabled' },
        ...plugin.options.map((option) => ({ kind: 'option' as const, option })),
        ...(!saveEach && plugin.options.length ? [{ kind: 'save' as const }] : []),
        { kind: 'remove' },
      ]
    : [];
  const rows: (ListRow | PageRow)[] = plugin ? pageRows : listRows;
  const current = rows[Math.min(row, rows.length - 1)];
  const inPlugins = section === PLUGINS_SECTION;

  // ------------------------------------------------------------------ what the app would do

  const setPluginState = (id: string, patch: Partial<PluginInfo>) => setPlugins((ps) => ps.map((p) => (p.id === id ? { ...p, ...patch } : p)));

  const turnOn = (id: string) => {
    log('plugins_set_enabled', id, true);
    setPluginState(id, { state: 'ready', message: undefined });
  };
  const turnOff = (id: string) => {
    log('plugins_set_enabled', id, false);
    setPluginState(id, { state: 'off', message: undefined });
  };

  const apply = (id: string, next: Values) => {
    const v = next[id] ?? {};
    log('plugins_options_set', id, v);
    const pw = v.password;
    if (typeof pw === 'string' && pw === 'wrong') {
      setApplyError('Wrong username or password');
    } else {
      setApplyError(undefined);
      if (!saveEach) toast('Saved', 'success');
    }
    setDirty(false);
  };

  const setOption = (p: PluginInfo, option: OptionSpec, value: OptionValue) => {
    setValues((vs) => {
      const next = { ...vs, [p.id]: { ...(vs[p.id] ?? {}), [option.key]: value } };
      if (saveEach) apply(p.id, next);
      else setDirty(true);
      return next;
    });
  };

  const openPage = (id: string) => {
    log('open plugin page', id);
    setPage(id);
    setRow(0);
    setApplyError(undefined);
    setDirty(false);
  };
  const closePage = () => {
    const at = plugins.findIndex((p) => p.id === page);
    setPage(null);
    setRow(Math.max(0, at));
    setApplyError(undefined);
  };

  const installZip = (zip: ZipCandidate) => {
    const existing = plugins.find((p) => p.id === zip.id);
    if (existing) {
      setOverlay({ kind: 'update', zip: zip.path });
      return;
    }
    log('plugins_install', zip.path);
    setPlugins((ps) => [...ps, { id: zip.id, name: zip.name, version: zip.version, icon: zip.icon, state: 'off', options: [] }]);
    setOverlay({ kind: 'trust', id: zip.id });
  };

  /** Install plugin: the system file dialog, filtered to .zip. The knob says what it returns. */
  const pickFile = () => {
    log('pick a zip (system file dialog)', picked);
    if (picked === 'Cancelled') return;
    if (picked === 'Not a plugin') return toast('This zip isn’t a plugin', 'warn');
    const zip =
      picked === 'Update' ? zips.find((z) => z.id === 'usdb') : picked === 'Same version' ? zips.find((z) => z.id === 'stems') : zips.find((z) => !plugins.some((p) => p.id === z.id));
    if (zip) installZip(zip);
  };

  const confirmUpdate = (zip: ZipCandidate) => {
    log('plugins_install (update)', zip.path);
    setPluginState(zip.id, { version: zip.version, state: 'off', message: undefined });
    setOverlay({ kind: 'trust', id: zip.id });
  };

  const remove = (id: string) => {
    log('plugins_remove', id);
    const name = plugins.find((p) => p.id === id)?.name ?? id;
    const at = plugins.findIndex((p) => p.id === id);
    setPlugins((ps) => ps.filter((p) => p.id !== id));
    setOverlay(null);
    setPage(null);
    setRow(Math.max(0, Math.min(at, plugins.length - 2)));
    toast(`${name} removed`);
  };

  // ------------------------------------------------------------------ input

  const activate = () => {
    if (!current) return;
    switch (current.kind) {
      case 'plugin':
        openPage(current.plugin.id);
        break;
      case 'install':
        pickFile();
        break;
      case 'rescan':
        log('plugins_rescan');
        toast('Plugins checked');
        break;
      case 'folder':
        log('plugins_open_folder');
        break;
      case 'enabled':
        if (!plugin || !canTurnOn(plugin)) return;
        if (isOn(plugin)) turnOff(plugin.id);
        else setOverlay({ kind: 'trust', id: plugin.id });
        break;
      case 'option': {
        if (!plugin) return;
        const o = current.option;
        const v = valueOf(values, plugin, o);
        if (o.type === 'checkbox') setOption(plugin, o, !v);
        else if (o.type === 'text' || o.type === 'password') setOverlay({ kind: 'edit', id: plugin.id, key: o.key });
        else if (o.type === 'select') stepSelect(plugin, o, 1);
        else if (o.type === 'multiselect') toggleChip(plugin, o, chip);
        break;
      }
      case 'save':
        if (plugin) apply(plugin.id, values);
        break;
      case 'remove':
        if (plugin) setOverlay({ kind: 'remove', id: plugin.id });
        break;
    }
  };

  const stepSelect = (p: PluginInfo, o: OptionSpec, by: number) => {
    const choices = o.choices ?? [];
    if (!choices.length) return;
    const i = Math.max(0, choices.findIndex((c) => c.value === valueOf(values, p, o)));
    setOption(p, o, choices[(i + by + choices.length) % choices.length].value);
  };

  const toggleChip = (p: PluginInfo, o: OptionSpec, at: number) => {
    const choice = o.choices?.[at];
    if (!choice) return;
    const v = valueOf(values, p, o);
    const list = Array.isArray(v) ? v : [];
    setOption(p, o, list.includes(choice.value) ? list.filter((x) => x !== choice.value) : [...list, choice.value]);
  };

  useAction(
    'move',
    (dir) => {
      if (zone === 'nav') {
        if (dir === 'up') setSection((s) => Math.max(0, s - 1));
        else if (dir === 'down') setSection((s) => Math.min(NAV.length - 1, s + 1));
        else if (dir === 'right' && inPlugins) setZone('rows');
        return;
      }
      if (dir === 'up' || dir === 'down') {
        setRow((r) => Math.max(0, Math.min(rows.length - 1, r + (dir === 'up' ? -1 : 1))));
        setChip(0);
        return;
      }
      if (plugin && current?.kind === 'option') {
        const o = current.option;
        if (o.type === 'select') return stepSelect(plugin, o, dir === 'left' ? -1 : 1);
        if (o.type === 'multiselect') {
          const n = o.choices?.length ?? 0;
          if (dir === 'left' && chip === 0) return setZone('nav');
          return setChip((c) => Math.max(0, Math.min(n - 1, c + (dir === 'left' ? -1 : 1))));
        }
      }
      if (dir === 'left') setZone('nav');
    },
    { scope: 'plugins-settings' }
  );
  useAction('confirm', () => (zone === 'nav' ? inPlugins && setZone('rows') : activate()), { scope: 'plugins-settings' });
  useAction(
    'back',
    () => {
      if (zone === 'rows' && plugin) closePage();
      else if (zone === 'rows') setZone('nav');
      else log('back to Library');
    },
    { scope: 'plugins-settings' }
  );

  // ------------------------------------------------------------------ scrolling (as Settings: hover never scrolls)

  const outer = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const [offset, setOffset] = useState(0);
  useLayoutEffect(() => {
    const box = outer.current;
    const el = inner.current?.querySelector('.enck-row.is-focus') as HTMLElement | null;
    if (!box || !el || zone !== 'rows') return;
    const top = el.offsetTop;
    const bot = top + el.offsetHeight;
    setOffset((y) => {
      let next = y;
      if (top - 24 < next) next = Math.max(0, top - 24);
      if (bot + 24 > next + box.clientHeight) next = bot + 24 - box.clientHeight;
      return Math.max(0, Math.min(next, Math.max(0, (inner.current?.scrollHeight ?? 0) - box.clientHeight)));
    });
  }, [row, page, zone, plugins.length]);
  useEffect(() => setOffset(0), [page, section]);

  // ------------------------------------------------------------------ hints and help

  const hints: Hint[] = (() => {
    const back: Hint = { action: 'back', label: plugin ? 'All plugins' : 'Back' };
    if (zone === 'nav' || !current) return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Open' }, back];
    switch (current.kind) {
      case 'plugin':
        return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Open' }, back];
      case 'enabled':
        return [{ action: 'confirm', label: plugin && isOn(plugin) ? 'Turn off' : 'Turn on' }, back];
      case 'option':
        if (current.option.type === 'select') return [{ action: 'move', label: 'Change' }, back];
        if (current.option.type === 'multiselect') return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Pick' }, back];
        if (current.option.type === 'checkbox') return [{ action: 'confirm', label: 'Switch' }, back];
        return [{ action: 'confirm', label: 'Edit' }, back];
      default:
        return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Choose' }, back];
    }
  })();

  const help = (() => {
    if (!inPlugins) return { title: NAV[section].label, text: NAV[section].help };
    if (zone === 'nav') return { title: 'Plugins', text: 'Programs that add to the app. Install them from a zip, then turn them on.' };
    if (!current) return { title: 'Plugins', text: '' };
    switch (current.kind) {
      case 'plugin':
        return { title: current.plugin.name, text: current.plugin.description ?? 'A plugin.' };
      case 'install':
        return { title: 'Install plugin', text: 'Plugins come as zips. This opens a file dialog, so it needs a keyboard and mouse. Turning plugins on and their settings work with the pad.' };
      case 'rescan':
        return { title: 'Check again', text: 'Looks for plugins you unzipped into the plugins folder by hand.' };
      case 'folder':
        return { title: 'Open plugins folder', text: 'Shows the folder plugins are installed in.' };
      case 'enabled':
        return {
          title: 'Turned on',
          text: plugin && canTurnOn(plugin) ? 'A plugin runs as a program on this computer. Only turn on plugins you trust.' : 'This plugin can’t run on this computer.',
        };
      case 'option':
        return { title: current.option.label, text: current.option.help ?? (current.option.required ? 'Needed for this plugin to work.' : 'A setting of this plugin.') };
      case 'save':
        return { title: 'Save', text: 'Sends the settings to the plugin. Sign-ins are checked now.' };
      case 'remove':
        return { title: 'Remove plugin', text: 'Deletes the plugin and its settings. Songs it added stay in your library.' };
    }
  })();

  const focusRow = (i: number) => {
    setZone('rows');
    setRow(i);
  };
  const f = (i: number) => zone === 'rows' && row === i;

  // ------------------------------------------------------------------ drawing

  const stateBadge = (p: PluginInfo) =>
    stateLook === 'Chip' ? <span className={cx('enck-plugin-state', `is-${p.state}`)}>{STATE_LABEL[p.state]}</span> : null;

  const list = (
    <>
      {plugins.length === 0 ? (
        <Notice tone="info">No plugins yet. Plugins add things to the app, like places to get songs.</Notice>
      ) : (
        <div className="enck-overline">Installed</div>
      )}
      {plugins.map((p, i) => (
        <SettingRow
          key={p.id}
          focused={f(i)}
          onFocus={() => focusRow(i)}
          onClick={() => openPage(p.id)}
          lead={<PluginTile name={p.name} icon={p.icon} quiet={!isOn(p)} />}
          label={p.name}
          sub={
            stateLook === 'Chip'
              ? p.message ?? `Version ${p.version}`
              : [`Version ${p.version}`, p.message ?? STATE_LABEL[p.state]].join(' · ')
          }
          detail={stateBadge(p)}
          opens
        />
      ))}
      {plugins.length ? <div className="enck-plugin-gap" /> : null}
      <SettingRow label="Install plugin" sub="Choose a zip with a keyboard and mouse" action icon="plus" focused={f(plugins.length)} onFocus={() => focusRow(plugins.length)} onClick={pickFile} />
      <SettingRow label="Check again" action icon="rotate" focused={f(plugins.length + 1)} onFocus={() => focusRow(plugins.length + 1)} onClick={() => toast('Plugins checked')} />
      <SettingRow label="Open plugins folder" action icon="folder" focused={f(plugins.length + 2)} onFocus={() => focusRow(plugins.length + 2)} onClick={() => log('plugins_open_folder')} />
    </>
  );

  const pageView = plugin ? (
    <>
      <div className="enck-plugin-head">
        <PluginTile name={plugin.name} icon={plugin.icon} quiet={!isOn(plugin)} big />
        <div className="enck-plugin-head-text">
          <h2>{plugin.name}</h2>
          <span>
            Version {plugin.version}
            {plugin.homepage ? <> · {plugin.homepage.replace(/^https?:\/\//, '')}</> : null}
          </span>
          {plugin.description ? <p>{plugin.description}</p> : null}
        </div>
      </div>
      {plugin.message ? <Notice tone={plugin.state === 'off' ? 'info' : 'warn'}>{plugin.message}</Notice> : null}
      {applyError ? <Notice tone="warn">{applyError}</Notice> : null}

      {pageRows.map((r, i) => {
        if (r.kind === 'enabled') {
          const on = isOn(plugin);
          return (
            <SettingRow
              key="enabled"
              label="Turned on"
              dimmed={!canTurnOn(plugin)}
              focused={f(i)}
              onFocus={() => focusRow(i)}
              onClick={() => {
                if (!canTurnOn(plugin)) return;
                if (on) turnOff(plugin.id);
                else setOverlay({ kind: 'trust', id: plugin.id });
              }}
            >
              <Toggle label="Turned on" checked={on} onChange={(c) => (c ? setOverlay({ kind: 'trust', id: plugin.id }) : turnOff(plugin.id))} />
            </SettingRow>
          );
        }
        if (r.kind === 'save') {
          return (
            <SettingRow
              key="save"
              label="Save"
              action
              icon="check"
              detail={dirty ? 'Not saved yet' : undefined}
              focused={f(i)}
              onFocus={() => focusRow(i)}
              onClick={() => apply(plugin.id, values)}
            />
          );
        }
        if (r.kind === 'remove') {
          return (
            <div key="remove" className="enck-plugin-remove">
              <SettingRow label="Remove plugin" action icon="trash" tone="danger" focused={f(i)} onFocus={() => focusRow(i)} onClick={() => setOverlay({ kind: 'remove', id: plugin.id })} />
            </div>
          );
        }
        const o = r.option;
        const v = valueOf(values, plugin, o);
        const first = i === 1;
        return (
          <div key={o.key}>
            {first ? <div className="enck-overline enck-plugin-options">Settings</div> : null}
            <OptionRow
              option={o}
              value={v}
              focused={f(i)}
              chip={f(i) ? chip : -1}
              onFocus={() => focusRow(i)}
              onEdit={() => setOverlay({ kind: 'edit', id: plugin.id, key: o.key })}
              onChange={(next) => setOption(plugin, o, next)}
              onChip={(at) => {
                setChip(at);
                toggleChip(plugin, o, at);
              }}
            />
          </div>
        );
      })}
    </>
  ) : null;

  const editing = overlay?.kind === 'edit' ? plugins.find((p) => p.id === overlay.id) : undefined;
  const editOption = overlay?.kind === 'edit' ? editing?.options.find((o) => o.key === overlay.key) : undefined;
  const trusting = overlay?.kind === 'trust' ? plugins.find((p) => p.id === overlay.id) : undefined;
  const updating = overlay?.kind === 'update' ? zips.find((z) => z.path === overlay.zip) : undefined;
  const removing = overlay?.kind === 'remove' ? plugins.find((p) => p.id === overlay.id) : undefined;

  return (
    <ScopeProvider name="plugins-settings">
      <div className="enc" data-screen="settings">
        <Screen variant="reduced" title="Settings" onBack={() => log('back to Library')} hints={overlay ? [] : hints}>
          <div className="enck-settings">
            <div className="enck-settings-nav">
              <SideNav
                items={NAV.map((s) => ({ label: s.label, icon: s.icon }))}
                value={section}
                focusedIndex={zone === 'nav' ? section : undefined}
                onChange={(i) => {
                  setSection(i);
                  setZone('nav');
                }}
              />
            </div>
            <div ref={outer} className="enck-settings-rows">
              <div ref={inner} className="enck-settings-rows-inner" style={{ transform: `translateY(-${offset}px)` }}>
                {inPlugins ? (plugin ? pageView : list) : <Notice tone="info">This section is in the Settings prototype.</Notice>}
              </div>
            </div>
            <Panel className="enck-settings-help">
              <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
                {help.title}
              </h3>
              <p className="enck-help-body" style={{ margin: 0, fontSize: 22, lineHeight: 1.45, color: 'var(--enc-text-2)' }}>
                {help.text}
              </p>
            </Panel>
          </div>
        </Screen>


        {editing && editOption ? (
          <TextEntry
            option={editOption}
            pluginName={editing.name}
            initial={(() => {
              const v = valueOf(values, editing, editOption);
              return typeof v === 'string' ? v : '';
            })()}
            keyboard={keyboard}
            onDone={(text) => {
              setOverlay(null);
              if (editOption.type === 'password' && text === '') return;
              setOption(editing, editOption, editOption.type === 'password' ? text : text.trim());
            }}
            onClose={() => setOverlay(null)}
          />
        ) : null}

        {trusting ? (
          <ChoiceDialog
            title={`Turn on ${trusting.name}?`}
            message={`Turn on ${trusting.name}? It runs as a program on this computer and can read your files. Only turn on plugins you trust.`}
            confirmLabel="Turn on"
            cancelLabel="Not now"
            onConfirm={() => {
              turnOn(trusting.id);
              setOverlay(null);
              toast(`${trusting.name} is on`, 'success');
            }}
            onCancel={() => setOverlay(null)}
          />
        ) : null}

        {updating ? (
          <ChoiceDialog
            title="Update plugin"
            message={(() => {
              const now = plugins.find((p) => p.id === updating.id);
              return now && now.version === updating.version
                ? `Replace ${updating.name} with the same version?`
                : `Update ${updating.name} from ${now?.version ?? '?'} to ${updating.version}?`;
            })()}
            note="Its settings stay. You turn it on again after updating."
            confirmLabel="Update"
            cancelLabel="Cancel"
            onConfirm={() => confirmUpdate(updating)}
            onCancel={() => setOverlay(null)}
          />
        ) : null}

        {removing ? (
          <ConfirmDialog
            title="Remove plugin"
            message={`Remove ${removing.name}? Its settings are deleted. Songs it added stay in your library.`}
            confirmLabel="Remove"
            cancelLabel="Cancel"
            initialFocus="cancel"
            onConfirm={() => remove(removing.id)}
            onCancel={() => setOverlay(null)}
          />
        ) : null}

        <div className="enc enck-toasts" aria-live="polite">
          {toasts.map((t) => (
            <Toast key={t.id} message={t.message} tone={t.tone ?? 'info'} />
          ))}
        </div>
      </div>
    </ScopeProvider>
  );
}

// ---------------------------------------------------------------------------------------------- one option

function OptionRow({
  option,
  value,
  focused,
  chip,
  onFocus,
  onEdit,
  onChange,
  onChip,
}: {
  option: OptionSpec;
  value: OptionValue;
  focused: boolean;
  chip: number;
  onFocus: () => void;
  onEdit: () => void;
  onChange: (v: OptionValue) => void;
  onChip: (at: number) => void;
}) {
  const label = option.required ? (
    <>
      {option.label}
      <span className="enck-plugin-required"> · Needed</span>
    </>
  ) : (
    option.label
  );
  switch (option.type) {
    case 'checkbox':
      return (
        <SettingRow label={label} sub={option.help} focused={focused} onFocus={onFocus} onClick={() => onChange(!value)}>
          <Toggle label={option.label} checked={value === true} onChange={(c) => onChange(c)} />
        </SettingRow>
      );
    case 'select': {
      const choices = option.choices ?? [];
      const at = Math.max(0, choices.findIndex((c) => c.value === value));
      return (
        <SettingRow label={label} sub={option.help} focused={focused} onFocus={onFocus}>
          <Picker label={option.label} options={choices.map((c) => c.label)} value={at} onChange={(i) => onChange(choices[i].value)} />
        </SettingRow>
      );
    }
    case 'multiselect': {
      const picked = Array.isArray(value) ? value : [];
      return (
        <SettingRow
          label={label}
          sub={option.help ?? (picked.length ? `${picked.length} picked` : 'None picked')}
          focused={focused}
          onFocus={onFocus}
          className="enck-plugin-multi"
        >
          <div className="enck-plugin-chips" role="group" aria-label={option.label}>
            {(option.choices ?? []).map((c, i) => {
              const on = picked.includes(c.value);
              return (
                <button
                  key={c.value}
                  type="button"
                  role="checkbox"
                  aria-checked={on}
                  className={cx('enc-btn enck-plugin-chip', on && 'is-on', chip === i && 'is-at')}
                  onClick={(e) => {
                    e.stopPropagation();
                    onFocus();
                    onChip(i);
                  }}
                >
                  {on ? <Icon name="check" size={18} strokeWidth={3} /> : null}
                  {c.label}
                </button>
              );
            })}
          </div>
        </SettingRow>
      );
    }
    case 'password': {
      const set = typeof value === 'string' ? value.length > 0 : (value as { set: boolean }).set;
      return (
        <SettingRow
          label={label}
          sub={option.help}
          focused={focused}
          onFocus={onFocus}
          onClick={onEdit}
          detail={<span className={cx('enck-plugin-value', !set && 'is-empty')}>{set ? '••••••••' : 'Not set'}</span>}
          opens
        />
      );
    }
    default: {
      const text = typeof value === 'string' ? value : '';
      return (
        <SettingRow
          label={label}
          sub={option.help}
          focused={focused}
          onFocus={onFocus}
          onClick={onEdit}
          detail={<span className={cx('enck-plugin-value', !text && 'is-empty')}>{text || option.placeholder || 'Empty'}</span>}
          opens
        />
      );
    }
  }
}

// ---------------------------------------------------------------------------------------------- overlays

/** Typing a text or password option: the field takes the keys on a keyboard, the letter grid on a pad. */
function TextEntry({
  option,
  pluginName,
  initial,
  keyboard,
  onDone,
  onClose,
}: {
  option: OptionSpec;
  pluginName: string;
  initial: string;
  keyboard: boolean;
  onDone: (text: string) => void;
  onClose: () => void;
}) {
  const secret = option.type === 'password';
  const [text, setText] = useState(secret ? '' : initial);
  const field = useRef<HTMLInputElement | null>(null);
  useEffect(() => {
    if (keyboard) field.current?.focus();
  }, [keyboard]);
  const shown = secret ? '•'.repeat(text.length) : text;
  return (
    <Overlay title={option.label} scope="plugin-text" onClose={onClose}>
      <div className="enck-names">
        <span className="enck-overline" style={{ marginBottom: -12 }}>
          {pluginName}
        </span>
        <h2>{option.label}</h2>
        <div className="enck-names-field">
          {keyboard ? (
            <input
              ref={field}
              type={secret ? 'password' : 'text'}
              value={text}
              spellCheck={false}
              autoComplete="off"
              placeholder={secret ? 'New password' : option.placeholder ?? option.label}
              aria-label={option.label}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  e.stopPropagation();
                  onDone(text);
                }
              }}
            />
          ) : (
            <span aria-live="polite">
              {shown}
              <span className="enck-caret" aria-hidden="true" />
              {text ? null : <span className="enck-names-placeholder">{secret ? 'New password' : option.placeholder ?? option.label}</span>}
            </span>
          )}
        </div>
        {secret ? <Notice tone="info">The saved password stays until you type a new one.</Notice> : null}
        {keyboard ? null : (
          <OnScreenKeyboard scope="plugin-text" onChar={(ch) => setText((t) => t + ch.toLowerCase())} onDelete={() => setText((t) => t.slice(0, -1))} onDone={() => onDone(text)} />
        )}
        <HintBar
          hints={
            keyboard
              ? [{ label: 'Enter  Done' }, { action: 'back', label: 'Cancel' }]
              : [{ action: 'confirm', label: 'Type' }, { action: 'menu', label: 'Done' }, { action: 'back', label: 'Cancel' }]
          }
        />
      </div>
    </Overlay>
  );
}

/** A question with an ivory main answer and a quiet other one (not a danger): turning on, updating. */
function ChoiceDialog({
  title,
  message,
  note,
  confirmLabel,
  cancelLabel,
  onConfirm,
  onCancel,
}: {
  title: string;
  message: string;
  note?: string;
  confirmLabel: string;
  cancelLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const [on, setOn] = useState<'confirm' | 'cancel'>('cancel');
  useAction('move', (dir) => setOn(dir === 'left' || dir === 'up' ? 'confirm' : 'cancel'), { scope: 'plugin-dialog' });
  useAction('confirm', () => (on === 'confirm' ? onConfirm() : onCancel()), { scope: 'plugin-dialog' });
  return (
    <Overlay title={title} scope="plugin-dialog" onClose={onCancel}>
      <div className="enck-dialog" role="alertdialog" aria-modal="true">
        <p>{message}</p>
        {note ? <span className="enck-plugin-note">{note}</span> : null}
        <div className="enck-dialog-actions">
          <button
            type="button"
            className={cx('enc-btn enck-button is-primary is-l', on === 'confirm' && 'is-focus')}
            {...(on === 'confirm' ? { 'data-focus': '' } : {})}
            onClick={onConfirm}
            onMouseEnter={() => setOn('confirm')}
          >
            <span>{confirmLabel}</span>
          </button>
          <button
            type="button"
            className={cx('enc-btn enck-button is-secondary is-l', on === 'cancel' && 'is-focus')}
            {...(on === 'cancel' ? { 'data-focus': '' } : {})}
            onClick={onCancel}
            onMouseEnter={() => setOn('cancel')}
          >
            <span>{cancelLabel}</span>
          </button>
        </div>
      </div>
    </Overlay>
  );
}
