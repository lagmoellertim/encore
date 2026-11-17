import { useEffect, useRef, useState } from 'react';
import { registerPrototype } from '../../registry';
import {
  SettingsView,
  type SettingsViewProps,
  type SettingsVocalSplittingProps,
} from '../../../components/settings/SettingsView';
import type {
  SplitMode,
  SplitRunOn,
  SplitSpeed,
  VocalSplittingBusy,
  VocalSplittingGenerated,
  VocalSplittingModel,
  VocalSplittingTestResult,
} from '../../../components/settings/VocalSplittingView';
import { SETTINGS_SCENARIOS, type SettingsScenarioProps } from './scenarios';
import { SettingsWorkbench } from './SettingsWorkbench';
import { Toast } from '../../../design-system/encore';
import type { Note } from './SettingsWorkbench';
import { micsWith } from '../../environment';
import { levelsFor } from '../../scenarios';
import { useFramePaused } from '../../paused';
import { VS_SCENARIOS } from '../vocal-splitting/scenarios';

const log = (name: string, ...args: unknown[]) => console.log(`[settings workbench] ${name}`, ...args);

const VS_INITIAL = VS_SCENARIOS.find((s) => s.id === 'fast')!.props;

/** Interactive mock for Settings › Audio › Vocal splitting (doc-37), remounted per scenario. */
function useVocalSplittingMock(): SettingsVocalSplittingProps {
  const paused = useFramePaused();
  const perf0 = VS_INITIAL.performance;

  const [models, setModels] = useState<VocalSplittingModel[]>(VS_INITIAL.models);
  const [active, setActive] = useState<string | null>(VS_INITIAL.active);
  const [mode, setMode] = useState<SplitMode>(VS_INITIAL.mode);
  const [live, setLive] = useState<boolean>(perf0.live);
  const [pauseOnBattery, setPauseOnBattery] = useState<boolean>(perf0.pauseOnBattery);
  const [runOn, setRunOn] = useState<SplitRunOn>(perf0.runOn);
  const [speed, setSpeed] = useState<SplitSpeed>(perf0.speed);
  const [generated, setGenerated] = useState<VocalSplittingGenerated>(VS_INITIAL.generated);
  const [busy, setBusy] = useState<VocalSplittingBusy | undefined>(undefined);
  const [testResult, setTestResult] = useState<VocalSplittingTestResult | null>(null);
  const testSeqRef = useRef(0);

  useEffect(() => {
    if (!busy || paused) return;
    const t = setInterval(() => {
      setBusy((b) => {
        if (!b) return b;
        const pct = Math.min(1, b.pct + (b.step === 'download' ? 0.025 : 0.06));
        if (pct < 1) return { ...b, pct };
        if (b.step === 'download') {
          setModels((ms) => ms.map((m) => (m.id === b.id ? { ...m, downloaded: true } : m)));
          return { id: b.id, pct: 0, step: 'test' };
        }
        const measured = b.id === 'duality' ? 2.3 : b.id === 'scnet-base' ? 1.6 : 1.7;
        setModels((ms) => ms.map((m) => (m.id === b.id ? { ...m, speed: measured } : m)));
        testSeqRef.current += 1;
        setTestResult({ modelId: b.id, seq: testSeqRef.current });
        return undefined;
      });
    }, 120);
    return () => clearInterval(t);
  }, [busy?.id, busy?.step, paused]);

  return {
    models,
    settings: { model: active, mode, live, pauseOnBattery, runOn, speed },
    hardware: { battery: perf0.battery, options: perf0.options, notWithModel: perf0.notWithModel },
    now: active ? VS_INITIAL.now : null,
    waiting: active ? VS_INITIAL.waiting : 0,
    library: VS_INITIAL.library,
    generated,
    busy,
    testResult,
    still: paused,
    onChooseModel: (id) => {
      log('vocal splitting choose', id);
      setBusy({ id, pct: 0, step: 'download' });
    },
    onCancelModel: (id) => {
      log('vocal splitting cancel', id);
      if (busy?.step === 'download') {
        setModels((ms) => ms.map((m) => (m.id === id ? { ...m, downloaded: false } : m)));
      }
      setBusy(undefined);
    },
    onRemoveModel: (id) => {
      log('vocal splitting remove model', id);
      setModels((ms) => ms.map((m) => (m.id === id ? { ...m, downloaded: false, speed: undefined } : m)));
      if (id === active) setActive(null);
    },
    onUseModel: (id) => {
      log('vocal splitting use model', id);
      setActive(id);
    },
    onTestModel: (id) => {
      log('vocal splitting test speed', id);
      setBusy({ id, pct: 0, step: 'test' });
    },
    onChangeMode: (next) => {
      log('vocal splitting mode', next);
      setMode(next);
    },
    onChangeLive: (next) => {
      log('vocal splitting live', next);
      setLive(next);
    },
    onChangePauseOnBattery: (next) => {
      log('vocal splitting pauseOnBattery', next);
      setPauseOnBattery(next);
    },
    onChangeRunOn: (next) => {
      log('vocal splitting runOn', next);
      setRunOn(next);
    },
    onChangeSpeed: (next) => {
      log('vocal splitting speed', next);
      setSpeed(next);
    },
    onSplitAgain: (id) => {
      const name = models.find((m) => m.id === id)?.name;
      log('vocal splitting split again', id, generated.songs);
      setGenerated((g) => ({ ...g, by: name ?? g.by }));
    },
    onRemoveGuideVocals: () => {
      log('vocal splitting remove guide vocals', generated.songs);
      setGenerated({ songs: 0, mb: 0 });
      if (mode === 'All songs') setMode('Picked and new songs');
    },
  };
}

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

/** The Settings View with Audio's Singers (doc-34) and Vocal splitting (doc-37) rows, their state held here as the
 * container would. */
function SettingsWithAudioControls(props: SettingsViewProps) {
  const [volume, setVolume] = useState(0.5);
  const vocalSplitting = useVocalSplittingMock();
  return (
    <SettingsView
      {...props}
      singers={{
        volume,
        onChange: (v) => {
          log('singers', v);
          setVolume(v);
        },
      }}
      vocalSplitting={props.vocalSplitting ?? vocalSplitting}
    />
  );
}

/** The Settings View with the app's toasts drawn, as the shell draws them. */
function SettingsApproved(props: SettingsScenarioProps) {
  return <SettingsWorkbench {...props} View={SettingsWithAudioControls} Notes={EncoreNotes} />;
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
