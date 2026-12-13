import { ChipGroup, Notice, Picker, PluginTile, SettingRow, Toggle, ValueText } from '../../design-system/encore';
import type { OptionSpec, PluginInfo, PluginReadiness, PluginValue } from '../viewTypes';
import { canTurnOn, isOn, optionValue, passwordIsSet, type PageRow } from './usePluginsSection';

/* Settings › Plugins, one plugin's page: its head, its message, Turned on, its options and Remove plugin.
 * Drawn from props; usePluginsSection keeps the state and the keys. */

export interface PluginPageViewProps {
  plugin: PluginInfo;
  rows: PageRow[];
  values: Record<string, PluginValue>;
  applyError: string | null;
  focusedRow: number;
  /** The row whose select is being adjusted, or -1. */
  adjustingRow: number;
  chip: number;
  onPad: boolean;
  onFocusRow: (index: number) => void;
  /** A click on a select row: focus it and start adjusting. */
  onEditRow: (index: number) => void;
  onToggleEnabled: () => void;
  onRetry?: () => void;
  onRemove: () => void;
  onSetOption: (option: OptionSpec, value: PluginValue) => void;
  onToggleChip: (option: OptionSpec, at: number) => void;
  onEditText: (option: OptionSpec) => void;
}

function ReadinessNotice({ r }: { r: PluginReadiness }) {
  if (r.ready || !r.message) return null;
  return (
    <div className="enck-plugin-readiness">
      <Notice tone={r.action ? 'warn' : 'info'}>{r.message}</Notice>
      {r.progress != null ? (
        <div
          className="enck-plugin-progress"
          role="progressbar"
          aria-valuenow={Math.round(r.progress * 100)}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <span className="enck-plugin-bar">
            <i style={{ width: `${Math.max(2, r.progress * 100)}%` }} />
          </span>
          <b>{Math.round(r.progress * 100)}%</b>
        </div>
      ) : null}
    </div>
  );
}

export function PluginPageView({
  plugin,
  rows,
  values,
  applyError,
  focusedRow,
  adjustingRow,
  chip,
  onPad,
  onFocusRow,
  onEditRow,
  onToggleEnabled,
  onRetry,
  onRemove,
  onSetOption,
  onToggleChip,
  onEditText,
}: PluginPageViewProps) {
  const on = isOn(plugin);
  return (
    <>
      <div className="enck-plugin-head">
        <PluginTile name={plugin.name} icon={plugin.icon} quiet={!on} big />
        <div className="enck-plugin-head-text">
          <h2>{plugin.name}</h2>
          <span>
            Version {plugin.version}
            {plugin.homepage ? <> · {plugin.homepage.replace(/^https?:\/\//, '')}</> : null}
          </span>
          {plugin.description ? <p>{plugin.description}</p> : null}
        </div>
      </div>
      {plugin.readiness ? <ReadinessNotice r={plugin.readiness} /> : null}
      {(!plugin.readiness || plugin.readiness.ready) && plugin.message ? (
        <Notice tone={plugin.state === 'off' ? 'info' : 'warn'}>{plugin.message}</Notice>
      ) : null}
      {applyError ? <Notice tone="warn">{applyError}</Notice> : null}

      {rows.map((r, i) => {
        const focused = focusedRow === i;
        if (r.kind === 'retry') {
          return (
            <SettingRow
              key="retry"
              label="Try again"
              action
              icon="rotate"
              focused={focused}
              onFocus={() => onFocusRow(i)}
              onClick={onRetry}
            />
          );
        }
        if (r.kind === 'enabled') {
          return (
            <SettingRow
              key="enabled"
              label="Turned on"
              dimmed={!canTurnOn(plugin)}
              focused={focused}
              onFocus={() => onFocusRow(i)}
              onClick={onToggleEnabled}
            >
              <Toggle label="Turned on" checked={on} onChange={onToggleEnabled} />
            </SettingRow>
          );
        }
        if (r.kind === 'remove') {
          return (
            <div key="remove" className="enck-plugin-remove">
              <SettingRow
                label="Remove plugin"
                action
                icon="trash"
                tone="danger"
                focused={focused}
                onFocus={() => onFocusRow(i)}
                onClick={onRemove}
              />
            </div>
          );
        }
        const o = r.option;
        const isFirstOption = plugin.options[0] === o;
        return (
          <div key={o.key}>
            {isFirstOption ? <div className="enck-overline enck-plugin-options">Settings</div> : null}
            <OptionRow
              option={o}
              value={optionValue(values, o)}
              focused={focused}
              adjusting={adjustingRow === i}
              chip={focused ? chip : -1}
              onPad={onPad}
              onFocus={() => onFocusRow(i)}
              onEdit={() => onEditRow(i)}
              onChange={(v) => onSetOption(o, v)}
              onChip={(at) => onToggleChip(o, at)}
              onEditText={() => onEditText(o)}
            />
          </div>
        );
      })}
    </>
  );
}

function OptionRow({
  option,
  value,
  focused,
  adjusting,
  chip,
  onPad,
  onFocus,
  onEdit,
  onChange,
  onChip,
  onEditText,
}: {
  option: OptionSpec;
  value: PluginValue;
  focused: boolean;
  adjusting: boolean;
  chip: number;
  onPad: boolean;
  onFocus: () => void;
  /** Starts adjusting a select (a click on its row). */
  onEdit: () => void;
  onChange: (v: PluginValue) => void;
  onChip: (at: number) => void;
  onEditText: () => void;
}) {
  const label = option.required ? (
    <>
      {option.label}
      <span className="enck-plugin-required"> · Needed</span>
    </>
  ) : (
    option.label
  );
  const help = option.help ?? undefined;
  switch (option.type) {
    case 'checkbox':
      return (
        <SettingRow
          label={label}
          sub={help}
          focused={focused}
          onFocus={onFocus}
          onClick={() => onChange(value !== true)}
        >
          <Toggle label={option.label} checked={value === true} onChange={(c) => onChange(c)} />
        </SettingRow>
      );
    case 'select': {
      const choices = option.choices ?? [];
      const at = Math.max(
        0,
        choices.findIndex((c) => c.value === value)
      );
      return (
        <SettingRow
          label={label}
          sub={help}
          focused={focused}
          adjusting={adjusting}
          onFocus={onFocus}
          onClick={onEdit}
        >
          <Picker
            label={option.label}
            adjusting={adjusting}
            options={choices.map((c) => c.label)}
            value={at}
            onChange={(i) => onChange(choices[i].value)}
          />
        </SettingRow>
      );
    }
    case 'multiselect': {
      const picked = Array.isArray(value) ? (value as string[]) : [];
      return (
        <SettingRow
          label={label}
          sub={help ?? (picked.length ? `${picked.length} picked` : 'None picked')}
          focused={focused}
          onFocus={onFocus}
        >
          <ChipGroup
            label={option.label}
            choices={option.choices ?? []}
            value={picked}
            focusedIndex={chip}
            onToggle={(_, i) => {
              onFocus();
              onChip(i);
            }}
          />
        </SettingRow>
      );
    }
    case 'password':
      return (
        <SettingRow
          label={label}
          sub={onPad ? 'Type it with a keyboard' : help}
          focused={focused}
          onFocus={onFocus}
          onClick={onEditText}
          detail={passwordIsSet(value) ? <ValueText value="••••••••" empty="" /> : <ValueText empty="Not set" />}
          opens
        />
      );
    default: {
      const text = typeof value === 'string' ? value : '';
      return (
        <SettingRow
          label={label}
          sub={onPad ? 'Type it with a keyboard' : help}
          focused={focused}
          onFocus={onFocus}
          onClick={onEditText}
          detail={<ValueText value={text} empty={option.placeholder || 'Empty'} />}
          opens
        />
      );
    }
  }
}
