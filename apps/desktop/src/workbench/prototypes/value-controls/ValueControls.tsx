import { useEffect, useState } from 'react';
import {
  Panel,
  Picker,
  Screen,
  SettingRow,
  SideNav,
  Slider,
  Stepper,
  Toast,
  Toggle,
  cx,
  Hint,
  useValueEdit,
  adjustHints,
} from '../../../design-system/encore';
import { ScopeProvider, useAction } from '../../../input';
import type { IdeaProps } from '../../registry';
import type { ValueControlsScenarioProps, ValueRow } from './scenarios';
import '../../../components/settings/settings.css';
import './value-controls.css';

/*
 * How Left/Right meet value controls (sliders, steppers, option pickers), tried two ways on the same rows:
 *
 * - Direct: Left/Right on a value row always change the value, on every screen. Leaving the rows for the section list
 *   is Back (or LB/RB), unless the "Left on other rows" knob brings back today's behaviour. The focused row lights
 *   its − + / ‹ › so it shows that Left/Right will change it.
 * - Edit mode: the arrows always move focus. A on a value row starts adjusting; Left/Right then change it, A finishes,
 *   B cancels (or keeps the change, by knob). Toggles and actions still act on A at once.
 *
 * Exploration code: it keeps its own focus model, and what the app would call is logged.
 */

export type Mode = 'direct' | 'edit';

const log = (name: string, ...args: unknown[]) => console.log(`[value-controls workbench] ${name}`, ...args);

type Values = Record<string, number | boolean>;

const isValue = (r: ValueRow | undefined) => !!r && (r.kind === 'slider' || r.kind === 'stepper' || r.kind === 'picker');

function initialValues(props: ValueControlsScenarioProps): Values {
  const out: Values = {};
  for (const s of props.sections) for (const r of s.rows) if (r.initial !== undefined) out[r.id] = r.initial;
  return out;
}

/** One step of a value row; returns the value unchanged at an end it doesn't wrap past. */
function stepped(r: ValueRow, v: number, by: number): number {
  if (r.kind === 'picker') {
    const n = r.options?.length ?? 1;
    return r.wrap ? (v + by + n) % n : Math.max(0, Math.min(n - 1, v + by));
  }
  const step = r.step ?? 1;
  return Math.max(r.min ?? 0, Math.min(r.max ?? 100, v + by * step));
}

const formatter = (r: ValueRow) => (v: number) => (r.unit === '%' ? `${v}%` : r.unit === 'ms' ? `${v} ms` : r.unit === 'key' ? (v === 0 ? 'Original' : v > 0 ? `+${v}` : `−${-v}`) : `${v}`);

export function ValueControls(props: IdeaProps<ValueControlsScenarioProps> & { mode: Mode }) {
  // Remount per scenario so each starts from its own values.
  return <ValueControlsState key={`${props.scenarioId}-${props.mode}`} {...props} />;
}

function ValueControlsState({ mode, layout, sections, knobs }: IdeaProps<ValueControlsScenarioProps> & { mode: Mode }) {
  const settings = layout === 'settings';
  const leftLeaves = knobs.leftToSections === 'From button and toggle rows';
  const backKeeps = knobs.backWhileAdjusting === 'Keeps the change';
  const scope = 'value-controls';

  const [values, setValues] = useState<Values>(() => initialValues({ scenarioId: '', layout, sections }));
  const [section, setSection] = useState(0);
  const [zone, setZone] = useState<'nav' | 'rows'>('rows');
  const [rowMemory, setRowMemory] = useState<Record<number, number>>({});
  const { adjusting, begin, finish, cancel } = useValueEdit<number>();
  const [toasts, setToasts] = useState<{ id: number; message: string }[]>([]);
  const [presses, setPresses] = useState(0);

  const rows = sections[section]?.rows ?? [];
  const row = rowMemory[section] ?? 0;
  const current = rows[row];

  useEffect(() => finish(), [section, row, zone, finish]);

  const toast = (message: string) => {
    const id = Date.now() + Math.random();
    setToasts((t) => [...t, { id, message }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 2200);
  };

  const setRow = (i: number) => setRowMemory((m) => ({ ...m, [section]: Math.max(0, Math.min(rows.length - 1, i)) }));
  const setValue = (id: string, v: number | boolean) => {
    log('save', id, v);
    setValues((vs) => ({ ...vs, [id]: v }));
  };
  const step = (r: ValueRow, by: number) => {
    const v = values[r.id] as number;
    const next = stepped(r, v, by);
    if (next !== v) setValue(r.id, next);
  };
  const act = (r: ValueRow) => {
    if (r.kind === 'toggle') setValue(r.id, !values[r.id]);
    else if (r.kind === 'action') toast(`${r.label}: the app would do this now`);
  };
  const count = () => setPresses((n) => n + 1);

  useAction(
    'move',
    (dir) => {
      count();
      if (zone === 'nav') {
        if (dir === 'up') setSection((s) => Math.max(0, s - 1));
        else if (dir === 'down') setSection((s) => Math.min(sections.length - 1, s + 1));
        else if (dir === 'right') setZone('rows');
        return;
      }
      const horizontal = dir === 'left' || dir === 'right';
      const by = dir === 'left' ? -1 : 1;
      if (mode === 'edit' && adjusting && current) {
        // Adjusting: Left/Right change it; Up/Down do nothing until A or B ends it.
        if (horizontal) step(current, by);
        return;
      }
      if (!horizontal) {
        setRow(row + (dir === 'up' ? -1 : 1));
        return;
      }
      if (mode === 'direct' && isValue(current)) {
        step(current!, by);
        return;
      }
      // Edit mode, or a row without a value: Left goes to the section list where there is one.
      if (dir === 'left' && settings && (mode === 'edit' || leftLeaves)) setZone('nav');
    },
    { scope }
  );

  useAction(
    'confirm',
    () => {
      count();
      if (zone === 'nav') return setZone('rows');
      if (!current) return;
      if (mode === 'edit' && isValue(current)) {
        if (adjusting) finish();
        else begin(current.id, values[current.id] as number);
        return;
      }
      if (isValue(current)) step(current, 1);
      else act(current);
    },
    { scope }
  );

  useAction(
    'back',
    () => {
      count();
      if (adjusting) {
        if (backKeeps) {
          finish();
        } else {
          const id = adjusting.id;
          const was = cancel();
          if (was !== undefined) setValue(id, was);
        }
        return;
      }
      if (settings && zone === 'rows') setZone('nav');
      else toast(settings ? 'Back to Library' : 'Resume');
    },
    { scope }
  );

  useAction('jumpPrev', () => (count(), settings && (setSection((s) => Math.max(0, s - 1)), setZone('rows'))), { scope });
  useAction('jumpNext', () => (count(), settings && (setSection((s) => Math.min(sections.length - 1, s + 1)), setZone('rows'))), { scope });

  // ------------------------------------------------------------------ hints

  const hints: Hint[] = (() => {
    const back: Hint = { action: 'back', label: settings ? (zone === 'rows' ? 'Sections' : 'Back') : 'Resume' };
    if (zone === 'nav') return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Open' }, back];
    if (adjusting) {
      return backKeeps
        ? [{ action: 'move', label: 'Adjust' }, { action: 'confirm', label: 'Done' }, { action: 'back', label: 'Done' }]
        : adjustHints();
    }
    if (isValue(current)) {
      return mode === 'direct'
        ? [{ action: 'move', label: 'Change' }, back]
        : [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Adjust' }, back];
    }
    if (current?.kind === 'toggle') return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Switch' }, back];
    return [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Select' }, back];
  })();

  // ------------------------------------------------------------------ drawing

  const control = (r: ValueRow, isAdjusting: boolean) => {
    const v = values[r.id];
    switch (r.kind) {
      case 'slider':
        return <Slider label={r.label} value={v as number} min={r.min} max={r.max} step={r.step} format={formatter(r)} adjusting={isAdjusting} onChange={(n) => setValue(r.id, n)} />;
      case 'stepper':
        return <Stepper label={r.label} value={v as number} min={r.min} max={r.max} step={r.step} format={formatter(r)} adjusting={isAdjusting} onChange={(n) => setValue(r.id, n)} />;
      case 'picker':
        return <Picker label={r.label} options={r.options ?? []} value={v as number} adjusting={isAdjusting} onChange={(n) => setValue(r.id, n)} />;
      case 'toggle':
        return <Toggle label={r.label} checked={v === true} onChange={(c) => setValue(r.id, c)} />;
      default:
        return null;
    }
  };

  const rowList = rows.map((r, i) => {
    const focused = zone === 'rows' && row === i;
    const isAdjusting = adjusting?.id === r.id;
    return (
      <SettingRow
        key={r.id}
        label={r.label}
        action={r.kind === 'action'}
        tone={r.id === 'remove' ? 'danger' : 'default'}
        focused={focused}
        adjusting={isAdjusting}
        className={cx(
          'ivc-row',
          focused && isValue(r) && mode === 'direct' && 'is-live',
          focused && isValue(r) && mode === 'edit' && !isAdjusting && 'is-armed',
        )}
        onFocus={() => {
          setZone('rows');
          setRow(i);
        }}
        onClick={() => act(r)}
      >
        {control(r, isAdjusting)}
      </SettingRow>
    );
  });

  const meter = (
    <div className="ivc-meter">
      <b>{presses}</b> presses <button type="button" className="enc-btn" onClick={() => setPresses(0)}>Reset</button>
    </div>
  );

  const help = zone === 'nav' || !current ? sections[section]?.help : current.help || sections[section]?.help;
  const modeText =
    mode === 'direct'
      ? 'Direct: Left/Right on a value row always change it.' + (!settings ? '' : leftLeaves ? ' On other rows Left goes to the sections.' : ' Back goes to the sections.')
      : 'Edit mode: the arrows always move. A starts adjusting, A finishes, ' + (backKeeps ? 'B finishes too.' : 'B puts the old value back.');

  return (
    <ScopeProvider name={scope}>
      <div className={cx('enc', 'ivc', `is-${mode}`)} data-screen="value-controls">
        {settings ? (
          <Screen variant="reduced" title="Settings" onBack={() => toast('Back to Library')} hints={hints} hintEnd={meter}>
            <div className="enck-settings">
              <div className="enck-settings-nav">
                <SideNav
                  items={sections.map((s) => ({ label: s.label, icon: s.icon }))}
                  value={section}
                  focusedIndex={zone === 'nav' ? section : undefined}
                  onChange={(i) => {
                    setSection(i);
                    setZone('nav');
                  }}
                />
              </div>
              <div className="enck-settings-rows">
                <div className="enck-settings-rows-inner">{rowList}</div>
              </div>
              <Panel className="enck-settings-help">
                <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
                  {zone === 'nav' || !current ? sections[section]?.label : current.label}
                </h3>
                <p style={{ margin: 0, fontSize: 22, lineHeight: 1.45, color: 'var(--enc-text-2)' }}>{help}</p>
                <p className="ivc-mode">{modeText}</p>
              </Panel>
            </div>
          </Screen>
        ) : (
          <Screen variant="none" hints={[]}>
            <div className="ivc-pause">
              <header>
                <h2>Paused</h2>
                <p>Golden Hour · Example Artist</p>
              </header>
              <div className="ivc-pause-rows">{rowList}</div>
              <p className="ivc-mode">{modeText}</p>
              <footer className="ivc-pause-hints">
                {/* The pause menu draws its hints itself, as SingPause does. */}
                {hints.map((h) => (
                  <Hint key={h.label + h.action} action={h.action ?? 'confirm'} label={h.label} />
                ))}
                {meter}
              </footer>
            </div>
          </Screen>
        )}
        <div className="enc enck-toasts" aria-live="polite">
          {toasts.map((t) => (
            <Toast key={t.id} message={t.message} tone="info" />
          ))}
        </div>
      </div>
    </ScopeProvider>
  );
}
