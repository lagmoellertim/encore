import { useState } from 'react';
import { useAction } from '../../../input';
import { Notice, Panel, PluginTile, Screen, SettingRow, SideNav, StateChip, Toggle, ValueText, cx, type Hint } from '../../../design-system/encore';
import { SECTIONS, PLUGINS_SECTION } from '../../../components/settings/useSettingsFocus';
import { MOCK_PLUGINS } from '../../mock/plugins';
import type { PluginInfo } from '../../../components/viewTypes';
import type { IdeaProps } from '../../registry';
import type { SettingsScenarioProps } from '../settings/scenarios';
import '../../../components/settings/settings.css';
import './plugins-readiness.css';

/*
 * Settings › Plugins with a plugin's readiness (doc-33 part 1, exploration 2026-11-16): whether a running plugin can
 * serve, in its own words. Only Settings shows it (doc-33 decision 5).
 *
 * - The row: while a plugin is on but not ready, its sub is the message, with the percentage when there's progress.
 *   The state chip stays On: the program runs, it just can't answer yet.
 * - The page: under the head, the message as a notice, info when it sorts itself out and warn when it needs the
 *   person, with a bar for progress. For `retry`, a *Try again* row comes first; for `options`, the option rows below
 *   are the action.
 *
 * Not the real View: the Settings frame is built here from the same Encore parts, and the list and page are forked
 * from PluginsSection and PluginPageView, so the readiness can be tried before the View changes. The knob picks what
 * opens; A opens a row's page, B goes back to the list.
 */

type Readiness = { ready: boolean; message?: string; progress?: number; action?: 'options' | 'retry' };
type Shown = PluginInfo & { readiness?: Readiness };

const byId = (id: string) => MOCK_PLUGINS.find((p) => p.id === id)!;

/** The mock host's plugins, three of them on and not ready, each for another reason. */
const PLUGINS: Shown[] = [
  { ...byId('usdb'), state: 'running', readiness: { ready: false, message: 'Getting the song list', progress: 0.4 } },
  { ...byId('stems'), state: 'running', readiness: { ready: false, message: 'Wrong username or password', action: 'options' } },
  { ...byId('party-lights'), state: 'running', message: null, readiness: { ready: false, message: "The lights didn't answer", action: 'retry' } },
  byId('lyrics'),
  byId('scoreboard'),
];

const PAGE_FOR: Record<string, string | null> = {
  List: null,
  'Page: getting the list': 'usdb',
  'Page: wrong password': 'stems',
  "Page: didn't answer": 'party-lights',
};

function rowSub(p: Shown): string {
  const r = p.readiness;
  if (r && !r.ready && r.message) return r.progress != null ? `${r.message} · ${Math.round(r.progress * 100)}%` : r.message;
  return p.message || `Version ${p.version}`;
}

/** The readiness block on the page: the message, and a bar when the plugin knows how far it is. */
function ReadinessNotice({ r }: { r: Readiness }) {
  if (r.ready || !r.message) return null;
  return (
    <div className="plr-readiness">
      <Notice tone={r.action ? 'warn' : 'info'}>{r.message}</Notice>
      {r.progress != null ? (
        <div className="plr-progress" role="progressbar" aria-valuenow={Math.round(r.progress * 100)} aria-valuemin={0} aria-valuemax={100}>
          <span className="plr-bar">
            <i style={{ width: `${Math.max(2, r.progress * 100)}%` }} />
          </span>
          <b>{Math.round(r.progress * 100)}%</b>
        </div>
      ) : null}
    </div>
  );
}

export function PluginsReadiness({ knobs }: IdeaProps<SettingsScenarioProps>) {
  const [pageId, setPageId] = useState<string | null>(() => PAGE_FOR[String(knobs.show ?? 'List')] ?? null);
  const [row, setRow] = useState(0);
  const page = pageId ? PLUGINS.find((p) => p.id === pageId) ?? null : null;

  // The page's rows: Try again (only for retry), Turned on, the options, Remove plugin.
  const retry = page?.readiness && !page.readiness.ready && page.readiness.action === 'retry';
  const pageRows = page ? [...(retry ? ['retry'] : []), 'enabled', ...page.options.map((o) => `opt:${o.key}`), 'remove'] : [];
  const count = page ? pageRows.length : PLUGINS.length + 3;
  const at = Math.min(row, count - 1);

  useAction('move', (dir) => {
    if (dir === 'up') setRow(Math.max(0, at - 1));
    if (dir === 'down') setRow(Math.min(count - 1, at + 1));
  });
  useAction('confirm', () => {
    if (!page && at < PLUGINS.length) {
      setPageId(PLUGINS[at].id);
      setRow(0);
    }
  });
  useAction('back', () => {
    if (page) {
      setRow(Math.max(0, PLUGINS.findIndex((p) => p.id === page.id)));
      setPageId(null);
    }
  });

  const hints: Hint[] = page
    ? [{ action: 'confirm', label: pageRows[at] === 'retry' ? 'Try again' : 'Select' }, { actions: ['jumpPrev', 'jumpNext'], label: 'Section' }, { action: 'back', label: 'Plugins' }]
    : [{ action: 'confirm', label: 'Open' }, { actions: ['jumpPrev', 'jumpNext'], label: 'Section' }, { action: 'back', label: 'Back' }];

  const helpTitle = page ? page.name : SECTIONS[PLUGINS_SECTION].label;
  const helpText = page
    ? page.readiness && !page.readiness.ready
      ? page.readiness.action === 'options'
        ? 'Fix the setting it names below; it tries again when you save.'
        : page.readiness.action === 'retry'
          ? 'Try again asks it once more.'
          : 'It finishes on its own. You can leave Settings meanwhile.'
      : page.description ?? ''
    : SECTIONS[PLUGINS_SECTION].help;

  return (
    <Screen variant="reduced" title="Settings" onBack={() => undefined} hints={hints}>
      <div className="enck-settings">
        <div className="enck-settings-nav">
          <SideNav items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))} value={PLUGINS_SECTION} />
        </div>
        <div className="enck-settings-rows">
          <div className="enck-settings-rows-inner">
            {page ? (
              <>
                <div className="enck-plugin-head">
                  <PluginTile name={page.name} icon={page.icon} big />
                  <div className="enck-plugin-head-text">
                    <h2>{page.name}</h2>
                    <span>
                      Version {page.version}
                      {page.homepage ? <> · {page.homepage.replace(/^https?:\/\//, '')}</> : null}
                    </span>
                    {page.description ? <p>{page.description}</p> : null}
                  </div>
                </div>
                {page.readiness ? <ReadinessNotice r={page.readiness} /> : null}
                {pageRows.map((r, i) => {
                  const focused = at === i;
                  if (r === 'retry') return <SettingRow key={r} label="Try again" action icon="rotate" focused={focused} onFocus={() => setRow(i)} />;
                  if (r === 'enabled')
                    return (
                      <SettingRow key={r} label="Turned on" focused={focused} onFocus={() => setRow(i)}>
                        <Toggle checked label="Turned on" />
                      </SettingRow>
                    );
                  if (r === 'remove')
                    return <SettingRow key={r} label="Remove plugin" action tone="danger" icon="trash" className="enck-plugin-remove" focused={focused} onFocus={() => setRow(i)} />;
                  const o = page.options.find((x) => `opt:${x.key}` === r)!;
                  const first = page.options[0] === o;
                  const value = o.type === 'password' ? '••••••••' : o.type === 'select' ? o.choices?.[0]?.label ?? '' : o.key === 'username' ? 'ana' : '';
                  return (
                    <div key={r} className={cx(first && 'plr-first-option')}>
                      {first ? <div className="enck-overline enck-plugin-options">Settings</div> : null}
                      <SettingRow label={o.label} sub={o.help ?? undefined} focused={focused} onFocus={() => setRow(i)} opens={o.type === 'text' || o.type === 'password'} detail={<ValueText value={value} empty="Empty" />} />
                    </div>
                  );
                })}
              </>
            ) : (
              <>
                <div className="enck-overline">Installed</div>
                {PLUGINS.map((p, i) => (
                  <SettingRow
                    key={p.id}
                    focused={at === i}
                    onFocus={() => setRow(i)}
                    onClick={() => {
                      setPageId(p.id);
                      setRow(0);
                    }}
                    lead={<PluginTile name={p.name} icon={p.icon} quiet={p.state !== 'ready' && p.state !== 'running'} />}
                    label={p.name}
                    sub={rowSub(p)}
                    detail={<StateChip state={p.state} />}
                    opens
                  />
                ))}
                <div className="enck-plugin-gap" />
                <SettingRow label="Install plugin" sub="Choose a zip with a keyboard and mouse" action icon="plus" focused={at === PLUGINS.length} />
                <SettingRow label="Check again" action icon="rotate" focused={at === PLUGINS.length + 1} />
                <SettingRow label="Open plugins folder" action icon="folder" focused={at === PLUGINS.length + 2} />
              </>
            )}
          </div>
        </div>
        <Panel className="enck-settings-help">
          <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
            {helpTitle}
          </h3>
          <p className="enck-help-body" style={{ margin: 0, fontSize: 22, lineHeight: 1.45, color: 'var(--enc-text-2)' }}>
            {helpText}
          </p>
        </Panel>
      </div>
    </Screen>
  );
}
