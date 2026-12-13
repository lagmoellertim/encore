import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import {
  adjustHints,
  ChoiceDialog,
  ConfirmDialog,
  TextEntryCard,
  useInputDevice,
  useValueEdit,
  type Hint,
} from '../../design-system/encore';
import type { InspectZipResult, OptionSpec, OptionsError, PluginInfo, PluginValue } from '../viewTypes';
import type { RowInfo } from './useSettingsFocus';

/*
 * Settings › Plugins: the section's own state and keys. useSettingsFocus hands the Plugins section to the
 * controller this returns (rows, moving, confirming, Back, hints), the way it keeps the mic page; SettingsView
 * draws the list or a plugin's page from the rest, and the questions and the typing card from `overlays`.
 */

export type PickedZip = { path: string; zip: InspectZipResult } | { error: string } | null;

export interface PluginsSectionProps {
  plugins: PluginInfo[];
  /** Opens the file picker for a .zip and inspects it. null when cancelled; { error } when it isn't a plugin. */
  onPickPluginZip: () => Promise<PickedZip>;
  onInstallPlugin: (path: string) => Promise<PluginInfo>;
  onSetPluginEnabled: (id: string, on: boolean) => Promise<void>;
  onLoadPluginOptions: (id: string) => Promise<Record<string, PluginValue>>;
  /** Saves at once; resolves to the refusal (a value check, or the plugin's options/apply) or null. */
  onSetPluginOptions: (id: string, values: Record<string, PluginValue>) => Promise<OptionsError | null>;
  onRemovePlugin: (id: string) => Promise<void>;
  onRescanPlugins: () => void;
  onOpenPluginsFolder: () => void;
}

/** What useSettingsFocus asks of the Plugins section. */
export interface SectionController {
  rows: RowInfo[];
  row: number;
  setRow: (row: number) => void;
  /** Left or Right on a row. 'nav' asks to go to the section list. */
  move: (dir: 'left' | 'right') => 'nav' | void;
  confirm: () => void;
  /** Back on a row. false when the section has nothing to close (focus then goes to the sections). */
  back: () => boolean;
  /** A value control is being adjusted (doc-5 §5 rule 3): Up and Down do nothing, focus stays on its row. */
  adjusting: boolean;
  /** Ends adjusting and keeps the value (focus left the section). */
  endAdjust: () => void;
  /** The row's own hints, before "Section" and Back. */
  hints: Hint[];
  backLabel: string;
  helpTitle?: string;
  helpText?: string;
}

type Overlay =
  | { kind: 'trust'; id: string; name: string }
  | { kind: 'update'; path: string; zip: InspectZipResult; from: string }
  | { kind: 'remove'; id: string; name: string }
  | { kind: 'edit'; option: OptionSpec };

export type PageRow =
  { kind: 'retry' } | { kind: 'enabled' } | { kind: 'option'; option: OptionSpec } | { kind: 'remove' };

export const isOn = (p: PluginInfo) => p.state === 'ready' || p.state === 'running';
/** The host decides availability; the UI doesn't match on message text. */
export const canTurnOn = (p: PluginInfo) => p.can_turn_on;

/** The value an option shows: the stored one, else its default, else the type's empty value. */
export function optionValue(values: Record<string, PluginValue>, option: OptionSpec): PluginValue {
  const stored = values[option.key];
  if (stored !== undefined && stored !== null) return stored;
  if (option.default !== undefined && option.default !== null) return option.default;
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

export function passwordIsSet(value: PluginValue): boolean {
  if (typeof value === 'string') return value.length > 0;
  if (value && typeof value === 'object' && !Array.isArray(value)) return value.set === true;
  return false;
}

const LIST_ACTIONS = 3; // Install plugin, Check again, Open plugins folder

export function usePluginsSection(
  {
    plugins,
    onPickPluginZip,
    onInstallPlugin,
    onSetPluginEnabled,
    onLoadPluginOptions,
    onSetPluginOptions,
    onRemovePlugin,
    onRescanPlugins,
    onOpenPluginsFolder,
  }: PluginsSectionProps,
  onNotify: (message: string, type?: 'warning') => void,
  /** A plugin's page to start on (for previews). */
  startPluginId?: string | null
) {
  const { device } = useInputDevice();
  const onPad = device === 'pad';

  const [pageId, setPageId] = useState<string | null>(startPluginId ?? null);
  const [listRow, setListRow] = useState(0);
  const [pageRow, setPageRow] = useState(0);
  const [chip, setChip] = useState(0);
  const [overlay, setOverlay] = useState<Overlay | null>(null);
  const [values, setValues] = useState<Record<string, PluginValue>>({});
  const [applyError, setApplyError] = useState<string | null>(null);
  const focusAfterInstall = useRef<string | null>(null);

  const plugin = pageId ? (plugins.find((p) => p.id === pageId) ?? null) : null;

  // Starting on a page loads its options, as opening it does.
  useEffect(() => {
    if (startPluginId)
      onLoadPluginOptions(startPluginId)
        .then(setValues)
        .catch(() => setValues({}));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // A page whose plugin was removed elsewhere returns to the list.
  useEffect(() => {
    if (pageId && !plugin) setPageId(null);
  }, [pageId, plugin]);

  // After installing, focus the new plugin's row once the list has it.
  useEffect(() => {
    const id = focusAfterInstall.current;
    if (!id) return;
    const at = plugins.findIndex((p) => p.id === id);
    if (at >= 0) {
      focusAfterInstall.current = null;
      setPageId(null);
      setListRow(at);
    }
  }, [plugins]);

  const hasRetry = Boolean(plugin?.readiness && !plugin.readiness.ready && plugin.readiness.action === 'retry');
  const pageRows: PageRow[] = useMemo(
    () =>
      plugin
        ? [
            ...(hasRetry ? [{ kind: 'retry' as const }] : []),
            { kind: 'enabled' as const },
            ...plugin.options.map((option) => ({ kind: 'option' as const, option })),
            { kind: 'remove' as const },
          ]
        : [],
    [plugin, hasRetry]
  );

  const listCount = plugins.length + LIST_ACTIONS;
  const row = plugin ? Math.min(pageRow, pageRows.length - 1) : Math.min(listRow, listCount - 1);

  // Selects change in the edit mode, like every value control (doc-5 §5 rule 3): A starts adjusting, Left and Right
  // change and save at once, A finishes, B puts the old value back. Focus leaving the row ends it, keeping the value.
  const { adjusting, begin, finish, cancel } = useValueEdit<PluginValue>();
  const at = `${pageId ?? ''}:${row}`;
  const adjustAtRef = useRef<string | null>(null);
  useEffect(() => {
    if (adjustAtRef.current !== null && adjustAtRef.current !== at) {
      adjustAtRef.current = null;
      finish();
    }
  }, [at, finish]);
  useEffect(() => {
    if (overlay && adjustAtRef.current !== null) {
      adjustAtRef.current = null;
      finish();
    }
  }, [overlay, finish]);

  // ------------------------------------------------------------------ actions

  const openPage = useCallback(
    (id: string) => {
      setPageId(id);
      setPageRow(0);
      setChip(0);
      setApplyError(null);
      setValues({});
      onLoadPluginOptions(id)
        .then((v) => setValues(v))
        .catch(() => setValues({}));
    },
    [onLoadPluginOptions]
  );

  const closePage = useCallback(() => {
    const at = plugins.findIndex((p) => p.id === pageId);
    setPageId(null);
    setListRow(Math.max(0, at));
    setApplyError(null);
  }, [plugins, pageId]);

  const setOption = useCallback(
    async (option: OptionSpec, value: PluginValue) => {
      if (!plugin) return;
      const id = plugin.id;
      setValues((v) => ({ ...v, [option.key]: option.type === 'password' ? { set: passwordIsSet(value) } : value }));
      try {
        const refused = await onSetPluginOptions(id, { [option.key]: value });
        setApplyError(refused ? refused.message : null);
      } catch (e: unknown) {
        setApplyError(e instanceof Error ? e.message : String(e));
      }
    },
    [plugin, onSetPluginOptions]
  );

  const stepSelect = (option: OptionSpec, by: number) => {
    const choices = option.choices ?? [];
    if (!choices.length) return;
    const at = Math.max(
      0,
      choices.findIndex((c) => c.value === optionValue(values, option))
    );
    void setOption(option, choices[(at + by + choices.length) % choices.length].value);
  };

  const toggleChip = (option: OptionSpec, at: number) => {
    const choice = option.choices?.[at];
    if (!choice) return;
    const v = optionValue(values, option);
    const list = Array.isArray(v) ? (v as string[]) : [];
    void setOption(
      option,
      list.includes(choice.value) ? list.filter((x) => x !== choice.value) : [...list, choice.value]
    );
  };

  const beginAdjust = (option: OptionSpec, rowIndex: number) => {
    adjustAtRef.current = `${pageId ?? ''}:${rowIndex}`;
    begin(option.key, optionValue(values, option));
  };

  const finishAdjust = () => {
    adjustAtRef.current = null;
    finish();
  };

  const editText = (option: OptionSpec) => {
    if (onPad) onNotify('Use a keyboard to type this', 'warning');
    else setOverlay({ kind: 'edit', option });
  };

  const install = useCallback(
    async (path: string) => {
      try {
        const info = await onInstallPlugin(path);
        focusAfterInstall.current = info.id;
        setOverlay({ kind: 'trust', id: info.id, name: info.name });
      } catch (e: unknown) {
        onNotify(e instanceof Error ? e.message : "Couldn't install that plugin.", 'warning');
      }
    },
    [onInstallPlugin, onNotify]
  );

  const pickZip = useCallback(async () => {
    const picked = await onPickPluginZip();
    if (!picked) return;
    if ('error' in picked) {
      onNotify(picked.error, 'warning');
      return;
    }
    const existing = plugins.find((p) => p.id === picked.zip.id);
    if (existing) setOverlay({ kind: 'update', path: picked.path, zip: picked.zip, from: existing.version });
    else void install(picked.path);
  }, [onPickPluginZip, plugins, install, onNotify]);

  const toggleEnabled = (p: PluginInfo) => {
    if (!canTurnOn(p)) return;
    if (isOn(p)) onSetPluginEnabled(p.id, false).catch(() => onNotify("Couldn't turn that plugin off.", 'warning'));
    else setOverlay({ kind: 'trust', id: p.id, name: p.name });
  };

  const retryPlugin = useCallback(
    async (p: PluginInfo) => {
      try {
        const refused = await onSetPluginOptions(p.id, {});
        setApplyError(refused ? refused.message : null);
      } catch (e: unknown) {
        setApplyError(e instanceof Error ? e.message : String(e));
      }
    },
    [onSetPluginOptions]
  );

  // ------------------------------------------------------------------ the controller

  const confirm = () => {
    if (!plugin) {
      if (row < plugins.length) openPage(plugins[row].id);
      else if (row === plugins.length) void pickZip();
      else if (row === plugins.length + 1) {
        onRescanPlugins();
        onNotify('Plugins checked');
      } else onOpenPluginsFolder();
      return;
    }
    const r = pageRows[row];
    if (!r) return;
    if (r.kind === 'retry') void retryPlugin(plugin);
    else if (r.kind === 'enabled') toggleEnabled(plugin);
    else if (r.kind === 'remove') setOverlay({ kind: 'remove', id: plugin.id, name: plugin.name });
    else {
      const o = r.option;
      if (o.type === 'checkbox') void setOption(o, !optionValue(values, o));
      else if (o.type === 'select') {
        if (adjusting) finishAdjust();
        else beginAdjust(o, row);
      }
      else if (o.type === 'multiselect') toggleChip(o, chip);
      else editText(o);
    }
  };

  const move = (dir: 'left' | 'right'): 'nav' | void => {
    const r = plugin ? pageRows[row] : undefined;
    if (r?.kind === 'option' && r.option.type === 'select' && adjusting) {
      stepSelect(r.option, dir === 'left' ? -1 : 1);
      return;
    }
    if (r?.kind === 'option' && r.option.type === 'multiselect') {
      const n = r.option.choices?.length ?? 0;
      if (dir === 'left' && chip === 0) return 'nav';
      setChip((c) => Math.max(0, Math.min(n - 1, c + (dir === 'left' ? -1 : 1))));
      return;
    }
    if (dir === 'left') return 'nav';
  };

  const setRow = (r: number) => {
    setChip(0);
    if (plugin) setPageRow(r);
    else setListRow(r);
  };

  const rows: RowInfo[] = plugin
    ? pageRows.map((r) => {
        if (r.kind === 'retry')
          return {
            label: 'Try again',
            help: 'Try again asks it once more.',
            kind: 'action',
          };
        if (r.kind === 'enabled')
          return {
            label: 'Turned on',
            help: canTurnOn(plugin)
              ? 'A plugin runs as a program on this computer. Only turn on plugins you trust.'
              : 'This plugin can’t run on this computer.',
            kind: 'toggle',
          };
        if (r.kind === 'remove')
          return {
            label: 'Remove plugin',
            help: 'Deletes the plugin and its settings. Songs it added stay in your library.',
            kind: 'action',
          };
        const o = r.option;
        const help = o.help ?? (o.required ? 'Needed for this plugin to work.' : 'A setting of this plugin.');
        const kind: RowInfo['kind'] =
          o.type === 'checkbox'
            ? 'toggle'
            : o.type === 'select'
              ? 'picker'
              : o.type === 'multiselect'
                ? 'chips'
                : 'open';
        return { label: o.label, help, kind };
      })
    : [
        ...plugins.map((p) => ({ label: p.name, help: p.description ?? 'A plugin.', kind: 'open' as const })),
        {
          label: 'Install plugin',
          help: 'Choose a zip',
          kind: 'action',
        },
        {
          label: 'Check again',
          help: 'Looks for plugins you unzipped into the plugins folder by hand.',
          kind: 'action',
        },
        { label: 'Open plugins folder', help: 'Shows the folder plugins are installed in.', kind: 'action' },
      ];

  const hints: Hint[] = (() => {
    if (!plugin) {
      if (row < plugins.length) return [{ action: 'confirm', label: 'Open' }];
      return onPad && row === plugins.length ? [] : [{ action: 'confirm', label: 'Choose' }];
    }
    const r = pageRows[row];
    if (!r) return [];
    if (r.kind === 'retry') return [{ action: 'confirm', label: 'Try again' }];
    if (r.kind === 'enabled')
      return canTurnOn(plugin) ? [{ action: 'confirm', label: isOn(plugin) ? 'Turn off' : 'Turn on' }] : [];
    if (r.kind === 'remove') return [{ action: 'confirm', label: 'Remove plugin' }];
    switch (r.option.type) {
      case 'select':
        return adjusting ? adjustHints() : [{ action: 'confirm', label: 'Adjust' }];
      case 'multiselect':
        return [
          { action: 'move', label: 'Move' },
          { action: 'confirm', label: 'Pick' },
        ];
      case 'checkbox':
        return [{ action: 'confirm', label: 'Switch' }];
      default:
        return onPad ? [] : [{ action: 'confirm', label: 'Edit' }];
    }
  })();

  const helpTitle = plugin && plugin.readiness && !plugin.readiness.ready ? plugin.name : undefined;
  const helpText =
    plugin && plugin.readiness && !plugin.readiness.ready
      ? plugin.readiness.action === 'options'
        ? 'Fix the setting it names below; it tries again when you save.'
        : plugin.readiness.action === 'retry'
          ? 'Try again asks it once more.'
          : 'It finishes on its own. You can leave Settings meanwhile.'
      : undefined;

  const controller: SectionController = {
    rows,
    row,
    setRow,
    move,
    confirm,
    back: () => {
      if (adjusting) {
        const r = pageRows[row];
        adjustAtRef.current = null;
        const was = cancel();
        if (r?.kind === 'option' && was !== undefined) void setOption(r.option, was);
        return true;
      }
      if (!plugin) return false;
      closePage();
      return true;
    },
    adjusting: adjusting !== null,
    endAdjust: finishAdjust,
    hints,
    backLabel: plugin ? 'All plugins' : 'Back',
    helpTitle,
    helpText,
  };

  // ------------------------------------------------------------------ overlays

  const editing = overlay?.kind === 'edit' ? overlay.option : null;
  const overlays: ReactNode = (
    <>
      {editing && plugin ? (
        <TextEntryCard
          key={editing.key}
          scope="plugin-text"
          overline={plugin.name}
          title={editing.label}
          secret={editing.type === 'password'}
          initial={
            editing.type === 'password'
              ? ''
              : (() => {
                  const v = optionValue(values, editing);
                  return typeof v === 'string' || typeof v === 'number' || typeof v === 'boolean' ? String(v) : '';
                })()
          }
          placeholder={editing.type === 'password' ? 'New password' : (editing.placeholder ?? editing.label)}
          note={editing.type === 'password' ? 'The saved password stays until you type a new one.' : undefined}
          onDone={(text) => {
            setOverlay(null);
            if (editing.type === 'password' && text === '') return;
            void setOption(editing, editing.type === 'password' ? text : text.trim());
          }}
          onClose={() => setOverlay(null)}
        />
      ) : null}
      {overlay?.kind === 'trust' ? (
        <ChoiceDialog
          scope="plugin-trust"
          title={`Turn on ${overlay.name}?`}
          message={`Turn on ${overlay.name}? It runs as a program on this computer and can read your files. Only turn on plugins you trust.`}
          confirmLabel="Turn on"
          cancelLabel="Not now"
          onConfirm={() => {
            const { id, name } = overlay;
            setOverlay(null);
            onSetPluginEnabled(id, true)
              .then(() => onNotify(`${name} is on`))
              .catch(() => onNotify(`Couldn't turn on ${name}.`, 'warning'));
          }}
          onCancel={() => setOverlay(null)}
        />
      ) : null}
      {overlay?.kind === 'update' ? (
        <ChoiceDialog
          scope="plugin-update"
          title="Update plugin"
          message={
            overlay.from === overlay.zip.version
              ? `Replace ${overlay.zip.name} with the same version?`
              : `Update ${overlay.zip.name} from ${overlay.from} to ${overlay.zip.version}?`
          }
          note="Its settings stay. You turn it on again after updating."
          confirmLabel="Update"
          cancelLabel="Cancel"
          onConfirm={() => {
            const path = overlay.path;
            setOverlay(null);
            void install(path);
          }}
          onCancel={() => setOverlay(null)}
        />
      ) : null}
      {overlay?.kind === 'remove' ? (
        <ConfirmDialog
          title="Remove plugin"
          message={`Remove ${overlay.name}? Its settings are deleted. Songs it added stay in your library.`}
          confirmLabel="Remove"
          cancelLabel="Cancel"
          initialFocus="cancel"
          onConfirm={() => {
            const { id, name } = overlay;
            const at = plugins.findIndex((p) => p.id === id);
            setOverlay(null);
            setPageId(null);
            // The next plugin, or the previous when it was last, or Install plugin.
            setListRow(Math.max(0, Math.min(at, plugins.length - 2)));
            onRemovePlugin(id)
              .then(() => onNotify(`${name} removed`))
              .catch(() => onNotify(`Couldn't remove ${name}.`, 'warning'));
          }}
          onCancel={() => setOverlay(null)}
        />
      ) : null}
    </>
  );

  return {
    controller,
    plugin,
    pageRows,
    values,
    applyError,
    chip,
    onPad,
    /** The page row being adjusted, or -1. */
    adjustingRow: adjusting ? row : -1,
    /** A click on a select row: focus it and start adjusting (doc-5 §5 rule 3). */
    beginAdjustRow: (rowIndex: number) => {
      const r = pageRows[rowIndex];
      if (r?.kind !== 'option' || r.option.type !== 'select') return;
      setChip(0);
      setPageRow(rowIndex);
      if (adjusting && adjustAtRef.current === `${pageId ?? ''}:${rowIndex}`) return;
      beginAdjust(r.option, rowIndex);
    },
    overlayOpen: overlay !== null,
    overlays,
    // Mouse paths, so a click does what A does on that row
    openPage,
    pickZip,
    toggleEnabled,
    retry: () => {
      if (plugin) void retryPlugin(plugin);
    },
    askRemove: (p: PluginInfo) => setOverlay({ kind: 'remove', id: p.id, name: p.name }),
    setOption,
    toggleChip: (option: OptionSpec, at: number) => {
      setChip(at);
      toggleChip(option, at);
    },
    editText,
    rescan: () => {
      onRescanPlugins();
      onNotify('Plugins checked');
    },
    openFolder: onOpenPluginsFolder,
  };
}

export type PluginsSectionState = ReturnType<typeof usePluginsSection>;
