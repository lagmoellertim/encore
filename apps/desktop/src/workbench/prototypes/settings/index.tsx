import { useState } from 'react';
import { registerPrototype } from '../../registry';
import { SettingsView, type SettingsViewProps } from '../../../components/settings/SettingsView';
import { SETTINGS_SCENARIOS, type SettingsScenarioProps } from './scenarios';
import { SettingsWorkbench } from './SettingsWorkbench';
import { Toast } from '../../../design-system/encore';
import type { Note } from './SettingsWorkbench';
import { micsWith } from '../../environment';
import { levelsFor } from '../../scenarios';

/** Encore toasts: lower right inside the safe area, newest last, never taking focus. */
function EncoreNotes({ notes }: { notes: Note[] }) {
  return (
    <div className="enc enck-toasts" aria-live="polite">
      {notes.map((n) => (
        <Toast key={n.id} message={n.message} tone={n.type === 'warning' ? 'warn' : 'info'} />
      ))}
    </div>
  );
}

/** The Settings View with Audio's Singers row (doc-34), its value held here as the container would. Starts at the
 * setting's default, 50 %. */
function SettingsWithSingers(props: SettingsViewProps) {
  const [volume, setVolume] = useState(0.5);
  return (
    <SettingsView
      {...props}
      singers={{
        volume,
        onChange: (v) => {
          console.log('[settings workbench] singers', v);
          setVolume(v);
        },
      }}
    />
  );
}

/** The Settings View with the app's toasts drawn, as the shell draws them. */
function SettingsApproved(props: SettingsScenarioProps) {
  return <SettingsWorkbench {...props} View={SettingsWithSingers} Notes={EncoreNotes} />;
}

/* Settings (bd-p2.30.5): the View and its container-side state, shown as the Approved entry with mock data. */

registerPrototype<SettingsScenarioProps>({
  id: 'settings',
  title: 'Settings',
  flowOrder: 5,
  scenarios: SETTINGS_SCENARIOS,
  ideas: [],
  approved: SettingsApproved,
  environment: (props, env) => {
    const mics = micsWith(props.mics, env);
    return mics === props.mics ? props : { ...props, mics, levels: levelsFor(mics) };
  },
});
