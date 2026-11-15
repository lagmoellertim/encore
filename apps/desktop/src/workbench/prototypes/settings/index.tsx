import { registerPrototype } from '../../registry';
import { SETTINGS_SCENARIOS, type SettingsScenarioProps } from './scenarios';
import { SettingsWorkbench } from './SettingsWorkbench';
import { Toast } from '../../../design-system/encore';
import type { Note } from './SettingsWorkbench';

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

/** The Settings View with the app's toasts drawn, as the shell draws them. */
function SettingsApproved(props: SettingsScenarioProps) {
  return <SettingsWorkbench {...props} Notes={EncoreNotes} />;
}
import { micsWith } from '../../environment';
import { levelsFor } from '../../scenarios';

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
