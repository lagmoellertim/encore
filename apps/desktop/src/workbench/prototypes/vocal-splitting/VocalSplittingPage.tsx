import { useEffect, useRef, useState } from 'react';
import { Panel, Screen, SettingRow, SideNav, Slider, type Hint } from '../../../design-system/encore';
import { ScopeProvider, useAction } from '../../../input';
import { SECTIONS } from '../../../components/settings/useSettingsFocus';
import {
  VocalSplittingView,
  vocalSplittingSubtitle,
  type SplitMode,
  type SplitRunOn,
  type SplitSpeed,
  type VocalSplittingBusy,
  type VocalSplittingGenerated,
  type VocalSplittingModel,
  type VocalSplittingStage,
  type VocalSplittingTestResult,
} from '../../../components/settings/VocalSplittingView';
import { useFramePaused } from '../../paused';
import type { VsScenarioProps } from './scenarios';

/*
 * Approved workbench wrapper for VocalSplittingView (doc-37).
 * Holds mock scenario state, simulates model downloads and speed tests in single-frame mode,
 * and logs every View callback.
 */

const log = (what: string, ...rest: unknown[]) => console.log(`[vocal-splitting workbench] ${what}`, ...rest);

export function VocalSplittingPage(props: VsScenarioProps) {
  return <VocalSplittingWorkbenchState key={props.scenarioId} {...props} />;
}

function VocalSplittingWorkbenchState(props: VsScenarioProps) {
  const paused = useFramePaused();
  const perf0 = props.performance;

  const [models, setModels] = useState<VocalSplittingModel[]>(props.models);
  const [active, setActive] = useState<string | null>(props.active);
  const [mode, setMode] = useState<SplitMode>(props.mode);
  const [live, setLive] = useState<boolean>(perf0.live);
  const [pauseOnBattery, setPauseOnBattery] = useState<boolean>(perf0.pauseOnBattery);
  const [runOn, setRunOn] = useState<SplitRunOn>(perf0.runOn);
  const [speed, setSpeed] = useState<SplitSpeed>(perf0.speed);
  const [generated, setGenerated] = useState<VocalSplittingGenerated>(props.generated);
  const [busy, setBusy] = useState<VocalSplittingBusy | undefined>(props.stage === 'recommend' ? undefined : props.busy);
  const [testResult, setTestResult] = useState<VocalSplittingTestResult | null>(null);
  const [inAudio, setInAudio] = useState<boolean>(props.stage === 'audio');
  const testSeqRef = useRef(0);

  // Simulated download and speed test (runs only in focus mode; canvas frames are stills).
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

  if (inAudio) {
    return (
      <AudioEntryPreview
        subtitle={vocalSplittingSubtitle(models, active, mode)}
        onOpen={() => {
          log('open vocal splitting');
          setInAudio(false);
        }}
      />
    );
  }

  const initialStage: VocalSplittingStage =
    props.stage === 'audio' ? 'page' : props.stage === 'recommend' ? 'models' : props.stage;

  return (
    <VocalSplittingView
      models={models}
      settings={{ model: active, mode, live, pauseOnBattery, runOn, speed }}
      hardware={{ battery: perf0.battery, options: perf0.options, notWithModel: perf0.notWithModel }}
      now={props.now}
      waiting={props.waiting}
      library={props.library}
      paused={props.paused}
      generated={generated}
      busy={busy}
      testResult={testResult}
      initialStage={initialStage}
      initialSuggestionModelId={props.stage === 'recommend' ? (props.busy?.id ?? null) : null}
      still={paused}
      onChooseModel={(id) => {
        log('choose', id);
        setBusy({ id, pct: 0, step: 'download' });
      }}
      onCancelModel={(id) => {
        log(busy?.step === 'download' ? 'cancel download' : 'cancel test', id);
        if (busy?.step === 'download') {
          setModels((ms) => ms.map((m) => (m.id === id ? { ...m, downloaded: false } : m)));
        }
        setBusy(undefined);
      }}
      onRemoveModel={(id) => {
        log('remove model', id);
        setModels((ms) => ms.map((m) => (m.id === id ? { ...m, downloaded: false, speed: undefined } : m)));
        if (id === active) setActive(null);
      }}
      onUseModel={(id) => {
        log('use model', id);
        setActive(id);
      }}
      onTestModel={(id) => {
        log('test speed', id);
        setBusy({ id, pct: 0, step: 'test' });
      }}
      onChangeMode={(next) => {
        log('mode', next);
        setMode(next);
      }}
      onChangeLive={(next) => {
        log('live', next);
        setLive(next);
      }}
      onChangePauseOnBattery={(next) => {
        log('pauseOnBattery', next);
        setPauseOnBattery(next);
      }}
      onChangeRunOn={(next) => {
        log('runOn', next);
        setRunOn(next);
      }}
      onChangeSpeed={(next) => {
        log('speed', next);
        setSpeed(next);
      }}
      onSplitAgain={(id) => {
        const name = models.find((m) => m.id === id)?.name;
        log('split again', id, generated.songs);
        setGenerated((g) => ({ ...g, by: name ?? g.by }));
      }}
      onRemoveGuideVocals={() => {
        log('remove guide vocals', generated.songs);
        setGenerated({ songs: 0, mb: 0 });
        if (mode === 'All songs') setMode('Picked and new songs');
      }}
      onBack={() => {
        log('back');
        if (props.stage === 'audio') setInAudio(true);
      }}
    />
  );
}

/**
 * Preview of Settings › Audio with the fourth "Vocal splitting" row for the `not-set-up` scenario
 * (pin `vs-audio`, before SettingsView itself wires the row in bd-p3.15.8).
 */
function AudioEntryPreview({ subtitle, onOpen }: { subtitle: string; onOpen: () => void }) {
  const scope = 'vocal-splitting-audio';
  const [zone, setZone] = useState<'nav' | 'rows'>('rows');
  const [row, setRow] = useState(3);
  const audioIndex = SECTIONS.findIndex((s) => s.id === 'audio');

  useAction(
    'move',
    (dir) => {
      if (zone === 'nav') {
        if (dir === 'right') setZone('rows');
        return;
      }
      if (dir === 'up') setRow((r) => Math.max(0, r - 1));
      else if (dir === 'down') setRow((r) => Math.min(3, r + 1));
      else if (dir === 'left') setZone('nav');
    },
    { scope },
  );
  useAction(
    'confirm',
    () => {
      if (zone === 'nav') return setZone('rows');
      if (row === 3) onOpen();
    },
    { scope },
  );
  useAction(
    'back',
    () => {
      if (zone === 'rows') setZone('nav');
    },
    { scope },
  );

  const on = (i: number) => zone === 'rows' && row === i;
  const focusRow = (i: number) => {
    setZone('rows');
    setRow(i);
  };
  const hints: Hint[] = [
    { action: 'move', label: 'Move' },
    ...(zone === 'rows' && row === 3 ? [{ action: 'confirm' as const, label: 'Select' }] : []),
    { action: 'back', label: 'Back' },
  ];
  const help =
    row === 3
      ? { title: 'Vocal splitting', body: ['Splits each song into the singer and the music, so every song gets a guide vocal you can turn down.'] }
      : { title: 'Audio', body: ['How loud the music, the singers and the menu sounds are, and vocal splitting.'] };

  return (
    <ScopeProvider name={scope}>
      <div className="enc vsp" data-screen="settings">
        <Screen variant="reduced" title="Settings" onBack={() => undefined} hints={hints}>
          <div className="enck-settings">
            <div className="enck-settings-nav">
              <SideNav items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))} value={audioIndex} focusedIndex={zone === 'nav' ? audioIndex : undefined} />
            </div>
            <div className="enck-settings-rows">
              <div className="enck-settings-rows-inner">
                <SettingRow label="Music volume" focused={on(0)} onFocus={() => focusRow(0)}>
                  <Slider label="Music volume" value={80} min={0} max={100} step={10} format={(v) => `${v}%`} />
                </SettingRow>
                <SettingRow label="Singers" focused={on(1)} onFocus={() => focusRow(1)}>
                  <Slider label="Singers" value={50} min={0} max={100} step={10} format={(v) => (v === 0 ? 'Off' : `${v}%`)} />
                </SettingRow>
                <SettingRow label="UI sounds" focused={on(2)} onFocus={() => focusRow(2)}>
                  <Slider label="UI sounds" value={60} min={0} max={100} step={10} format={(v) => (v === 0 ? 'Off' : `${v}%`)} />
                </SettingRow>
                <SettingRow label="Vocal splitting" sub={subtitle} opens focused={on(3)} onFocus={() => focusRow(3)} onClick={onOpen} />
              </div>
            </div>
            <Panel className="enck-settings-help">
              <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
                {help.title}
              </h3>
              {help.body.map((p, i) => (
                <p key={i} style={{ margin: 0, fontSize: 22, lineHeight: 1.45, color: 'var(--enc-text-2)' }}>
                  {p}
                </p>
              ))}
            </Panel>
          </div>
        </Screen>
      </div>
    </ScopeProvider>
  );
}
