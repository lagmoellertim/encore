import { useEffect, useState, type ReactNode } from 'react';
import { Button, ConfirmDialog, Icon, Notice, Panel, Picker, Screen, SettingRow, SideNav, Slider, Toggle, cx, type Hint } from '../../../design-system/encore';
import { ScopeProvider, useAction } from '../../../input';
import { SECTIONS } from '../../../components/settings/useSettingsFocus';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';
import { GaugeIcon, SplitIcon } from './icons';
import { MODES, type Mode, type RunOn, type Speed, type Stage, type VsModel, type VsScenarioProps } from './scenarios';
import '../../../components/settings/settings.css';
import './vocal-splitting.css';

/*
 * Settings › Audio › Vocal splitting (exploration, 2026-11-17, after the Impeccable critique). The page answers three
 * questions: which model, which songs are split automatically, and Performance. Under them, in their own group,
 * Remove guide vocals.
 * - Models: the person chooses from the list. There is no recommendation (the computer isn't known before a test);
 *   each model shows its quality and what computer it needs.
 * - The speed test's suggestion only appears when it would change something, and shows the change ("Off → On").
 *   Otherwise the result shows as a note on the page.
 * - A song plays the way it starts. The person decides everything; the app suggests and warns, never locks. Hardware
 *   is named only in Performance. Words: the result is the "guide vocal", the work is "splitting".
 * Exploration code with its own focus model. Timers (download, test) run only in a single frame.
 */

const SONG_MIN = 3.5; // a typical song, for the time estimates
const SPEEDS: Speed[] = ['Slow', 'Balanced', 'Fast'];

type Fit = 'fast' | 'ok' | 'slow' | 'very-slow';
/** How a measured speed feels to people. 1 = split as fast as the song plays. */
const fit = (x: number): Fit => (x >= 1.3 ? 'fast' : x >= 1 ? 'ok' : x >= 0.5 ? 'slow' : 'very-slow');
/** How well a model runs on this computer: a word, a three-bar meter, and what it means. */
const fitWord: Record<Fit, string> = { fast: 'Runs great', ok: 'Runs well', slow: 'Ahead of time only', 'very-slow': 'Struggles here' };
const fitBars: Record<Fit, number> = { fast: 4, ok: 3, slow: 2, 'very-slow': 1 };
const fitMeaning: Record<Fit, string> = {
  fast: 'keeps up while you sing, with room to spare',
  ok: 'usually keeps up while you sing',
  slow: 'too slow to split while you sing, fine ahead of time',
  'very-slow': 'splits ahead of time, but very slowly; a lighter model is much faster here',
};
const sentence = (s: string) => s[0].toUpperCase() + s.slice(1);

function FitMeter({ speed }: { speed: number }) {
  const f = fit(speed);
  return (
    <span className={cx('vsp-fit', `is-${f}`)}>
      <span className="vsp-bars" aria-hidden="true">
        {[0, 1, 2, 3].map((i) => (
          <i key={i} className={i < fitBars[f] ? 'is-on' : undefined} />
        ))}
      </span>
      {fitWord[f]}
    </span>
  );
}

const minutesPerSong = (x: number) => SONG_MIN / x;
function duration(min: number): string {
  if (min < 1.5) return 'about a minute';
  if (min < 90) return `about ${Math.round(min)} minutes`;
  const h = min / 60;
  if (h < 36) return `about ${Math.round(h)} hours`;
  return `about ${Math.round(h / 24)} days`;
}
const perSong = (x: number) => `${duration(minutesPerSong(x))} per song`;
const quality = (m: VsModel) => (m.sdr === undefined || m.sdr < 12.5 ? 'Good quality' : m.sdr >= 13.5 ? 'Best quality' : 'Very good quality');
// A no-break space keeps the number and its unit on one line.
const size = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)}\u00a0GB` : `${mb}\u00a0MB`);
/** In a sentence: "the graphics card", "the AI accelerator". */
const inSentence = (o: RunOn) => (o === 'AI accelerator' ? o : o.toLowerCase());
/** The smallest model that isn't this one: what "Try a lighter model" offers. */
const lighterThan = (m: VsModel, models: VsModel[]) => models.filter((o) => o.id !== m.id && o.mb < m.mb).sort((a, b) => a.mb - b.mb)[0];

interface Suggestion {
  label: string;
  from: string;
  to: string;
  /** Why this value, in a sentence. */
  why: string;
}
interface Advice {
  title: string;
  lines: string[];
  live: boolean;
  /** Only what would change. Empty: the suggestion isn't shown as a dialog. */
  changes: Suggestion[];
  lighter?: VsModel;
}

/**
 * What the speed test suggests: only settings that depend on this computer's speed (Split automatically is the
 * person's own choice and never suggested), each with its reason, and only where it differs from now.
 */
function advise(m: VsModel, models: VsModel[], left: number, liveNow: boolean, mode: Mode): Advice {
  const x = m.speed ?? 0;
  const f = fit(x);
  const live = f === 'fast' || f === 'ok';
  const why =
    f === 'fast'
      ? 'Fast enough to stay ahead of a song from its first second.'
      : f === 'ok'
        ? 'Just fast enough to stay ahead of most songs.'
        : f === 'slow'
          ? 'Too slow to keep up: a song would need a long head start on Get Ready before it could start with the guide vocal.'
          : 'Far too slow to keep up while you sing.';
  const onOff = (v: boolean) => (v ? 'On' : 'Off');
  return {
    title:
      f === 'fast' ? `${m.name} runs great on this computer` : f === 'ok' ? `${m.name} runs well on this computer` : f === 'slow' ? `${m.name} only works ahead of time here` : `${m.name} struggles on this computer`,
    lines: [`It takes ${perSong(x)}.${mode === 'All songs' && left > 0 ? ` The ${left} songs without a guide vocal would take ${duration(left * minutesPerSong(x))}.` : ''}`],
    live,
    changes: live === liveNow ? [] : [{ label: 'Split while singing', from: onOff(liveNow), to: onOff(live), why }],
    lighter: f === 'very-slow' ? lighterThan(m, models) : undefined,
  };
}

export function VocalSplittingPage(props: IdeaProps<VsScenarioProps>) {
  return <PageState key={props.scenarioId} {...props} />;
}

type Overlay = 'recommend' | 'remove' | 'resplit' | 'clear' | null;
type Row = { key: string; act?: () => void; values?: string[] };

function PageState(props: IdeaProps<VsScenarioProps>) {
  const scope = 'vocal-splitting';
  const paused = useFramePaused();
  const perf0 = props.performance;
  const available = perf0.options.filter((o) => !perf0.notWithModel.includes(o));
  /** The saved Run on choice doesn't work with this model: Best is used, and Performance says so. */
  const fellBack = !available.includes(perf0.runOn) ? perf0.runOn : null;

  const [models, setModels] = useState(props.models);
  const [active, setActive] = useState(props.active);
  const [mode, setMode] = useState<Mode>(props.mode);
  const [live, setLive] = useState(perf0.live);
  const [pause, setPause] = useState(perf0.pauseOnBattery);
  const [runOn, setRunOn] = useState<RunOn>(fellBack ? 'Best' : perf0.runOn);
  const [speed, setSpeed] = useState<Speed>(perf0.speed);
  const [generated, setGenerated] = useState(props.generated);

  const [stage, setStage] = useState<Stage>(props.stage === 'recommend' ? 'models' : props.stage);
  const [busy, setBusy] = useState(props.stage === 'recommend' ? undefined : props.busy);
  const [overlay, setOverlay] = useState<Overlay>(props.stage === 'recommend' ? 'recommend' : null);
  const [tested, setTested] = useState<string | null>(props.stage === 'recommend' ? (props.busy?.id ?? null) : null);
  /** A speed test whose result changed nothing: shown as a note on the page instead of a dialog. */
  const [justTested, setJustTested] = useState<VsModel | null>(null);
  const [removing, setRemoving] = useState<VsModel | null>(null);
  const [resplitTo, setResplitTo] = useState<VsModel | null>(null);
  const [zone, setZone] = useState<'nav' | 'rows'>('rows');
  const [row, setRow] = useState(() => (props.stage === 'audio' ? 3 : props.stage === 'models' ? Math.max(0, props.models.findIndex((m) => m.id === (props.busy?.id ?? props.active))) : 0));
  const [adjusting, setAdjusting] = useState<{ key: string; was: string } | null>(null);
  const [choice, setChoice] = useState<0 | 1>(0);

  const activeModel = models.find((m) => m.id === active) ?? null;
  const testedModel = models.find((m) => m.id === tested) ?? null;
  const nothingDownloaded = !models.some((m) => m.downloaded);
  const x = activeModel?.speed;
  const f = x !== undefined ? fit(x) : null;
  const left = props.library.total - props.library.ready;
  const lighter = activeModel && f === 'very-slow' ? lighterThan(activeModel, models) : undefined;
  const log = (what: string, ...rest: unknown[]) => console.log(`[vocal-splitting workbench] ${what}`, ...rest);

  // The simulated download and speed test: only in a single frame (canvas frames are stills).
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
        setTested(b.id);
        return undefined;
      });
    }, 120);
    return () => clearInterval(t);
  }, [busy?.id, busy?.step, paused]);

  // After a test. A model other than the one in use doesn't take over: its rating just appears in the list, focus
  // stays where it is, and the person picks it with "Use this model". It only goes on when nothing was in use, or
  // when it was the model in use (Test speed again). The suggestion appears only if it would change something.
  useEffect(() => {
    if (!testedModel || testedModel.speed === undefined || overlay || props.stage === 'recommend') return;
    if (active !== null && testedModel.id !== active) {
      setTested(null);
      return;
    }
    if (advise(testedModel, models, left, live, mode).changes.length > 0) {
      setChoice(0);
      setOverlay('recommend');
    } else {
      finishTest(false);
    }
  }, [tested, testedModel?.speed]);

  // ------------------------------------------------------------------ actions
  function goTo(s: Stage, r: number) {
    setStage(s);
    setRow(r);
    setZone('rows');
    setAdjusting(null);
  }
  const openModels = () => goTo('models', Math.max(0, models.findIndex((m) => m.id === active)));
  /** Switch to another model; songs split by the old one keep their vocals unless the person says otherwise. */
  function switchTo(m: VsModel) {
    if (m.id === active) return;
    log('use model', m.id);
    setActive(m.id);
    if (generated.songs > 0 && generated.by && generated.by !== m.name) {
      setResplitTo(m);
      setChoice(1);
      setOverlay('resplit');
    }
  }
  function download(m: VsModel, stayOnPage = false) {
    log('download', m.id);
    setBusy({ id: m.id, pct: 0, step: 'download' });
    if (!stayOnPage) goTo('models', models.indexOf(m));
  }
  function pickModel(m: VsModel) {
    if (busy?.id === m.id) {
      log(busy.step === 'download' ? 'cancel download' : 'cancel test', m.id);
      if (busy.step === 'download') setModels((ms) => ms.map((o) => (o.id === m.id ? { ...o, downloaded: false } : o)));
      setBusy(undefined);
      return;
    }
    if (busy) return; // one download at a time
    if (!m.downloaded) return download(m);
    if (m.speed === undefined) return startTest(m.id);
    if (m.id === active) return;
    // Choosing a tested model: the suggestion appears now, when the person picks it, not while they browse.
    setTested(m.id);
    if (advise(m, models, left, live, mode).changes.length > 0) {
      setChoice(0);
      setOverlay('recommend');
    } else {
      setTested(null);
      setJustTested(m);
      goTo('page', 0);
      switchTo(m);
    }
  }
  function startTest(id: string) {
    log('test speed', id);
    setTested(null);
    setBusy({ id, pct: 0, step: 'test' });
    goTo('models', Math.max(0, models.findIndex((m) => m.id === id)));
  }
  function askRemove(m: VsModel) {
    if (!m.downloaded || busy?.id === m.id) return;
    setRemoving(m);
    setOverlay('remove');
  }
  function removeModel(m: VsModel | null) {
    if (m) {
      log('remove model', m.id);
      setModels((ms) => ms.map((o) => (o.id === m.id ? { ...o, downloaded: false, speed: undefined } : o)));
      if (m.id === active) setActive(null);
    }
    setRemoving(null);
    setOverlay(null);
  }
  /** Ends a speed test: takes or leaves the suggestion, makes the model the one in use, back to the page. */
  function finishTest(take: boolean) {
    setOverlay(null);
    const m = testedModel;
    setTested(null);
    if (m) {
      const a = advise(m, models, left, live, mode);
      if (take) {
        setLive(a.live);
        log('use suggested settings', a);
      }
      if (a.changes.length === 0) setJustTested(m);
      goTo('page', 0);
      if (m.id !== active) switchTo(m);
      return;
    }
    goTo('page', 0);
  }
  function closeResplit(again: boolean) {
    if (again && resplitTo) {
      log('split again with', resplitTo.id, generated.songs);
      setGenerated({ ...generated, by: resplitTo.name });
    }
    setResplitTo(null);
    setOverlay(null);
  }
  function clearStems(yes: boolean) {
    if (yes) {
      log('remove split vocals', generated.songs);
      setGenerated({ songs: 0, mb: 0 });
      setRow(0);
    }
    setOverlay(null);
  }

  // ------------------------------------------------------------------ rows per stage
  const perfRows: Row[] = [
    { key: 'live', act: () => setLive((v) => !v) },
    ...(perf0.battery ? [{ key: 'battery', act: () => setPause((v) => !v) }] : []),
    { key: 'run', values: available },
    { key: 'speed', values: SPEEDS },
    ...(activeModel ? [{ key: 'retest', act: () => startTest(activeModel.id) }] : []),
  ];
  const pageRows: Row[] = [
    ...(props.paused && activeModel ? [{ key: 'status', act: () => goTo('performance', perf0.battery ? 1 : 0) }] : []),
    { key: 'model', act: openModels },
    ...(lighter ? [{ key: 'lighter', act: () => pickModel(lighter) }] : []),
    // Without a model there's nothing to split automatically: the row stays visible but focus skips it.
    ...(activeModel ? [{ key: 'mode', values: [...MODES] }] : []),
    { key: 'performance', act: () => goTo('performance', 0) },
    ...(generated.songs > 0 ? [{ key: 'stems', act: () => setOverlay('clear') }] : []),
  ];
  const audioRows: Row[] = [{ key: 'music' }, { key: 'singers' }, { key: 'ui' }, { key: 'splitting', act: () => goTo('page', 0) }];
  const modelRows: Row[] = models.map((m) => ({ key: m.id, act: () => pickModel(m) }));
  const rows = stage === 'audio' ? audioRows : stage === 'page' ? pageRows : stage === 'performance' ? perfRows : modelRows;
  const focusedKey = rows[row]?.key;
  const at = (key: string) => rows.findIndex((r) => r.key === key);

  const valueOf = (key: string): string => (key === 'mode' ? mode : key === 'run' ? runOn : speed);
  const setValue = (key: string, v: string) => {
    if (key === 'mode') setMode(v as Mode);
    if (key === 'run') setRunOn(v as RunOn);
    if (key === 'speed') setSpeed(v as Speed);
  };
  // Every value row stops at its ends.
  const step = (r: Row, d: number) => {
    const vs = r.values!;
    setValue(r.key, vs[Math.min(vs.length - 1, Math.max(0, vs.indexOf(valueOf(r.key)) + d))]);
  };

  // ------------------------------------------------------------------ input
  const twoWay = overlay === 'recommend' || overlay === 'resplit';
  /** The suggestion dialog's buttons: named after the one change when there is one. */
  const suggestion = overlay === 'recommend' && testedModel ? advise(testedModel, models, left, live, mode) : null;
  const yesLabel = suggestion && suggestion.changes.length === 1 ? `Turn on ${suggestion.changes[0].label}`.replace('Turn on', suggestion.changes[0].to === 'On' ? 'Turn on' : 'Turn off') : 'Use these settings';
  const noLabel = suggestion && suggestion.changes.length === 1 ? `Keep it ${suggestion.changes[0].from.toLowerCase()}` : 'Keep my settings';
  useAction(
    'move',
    (dir) => {
      if (overlay) {
        if (twoWay && (dir === 'left' || dir === 'right')) setChoice((c) => (c === 0 ? 1 : 0));
        return;
      }
      if (adjusting) {
        const r = rows[row];
        if (r?.values && (dir === 'left' || dir === 'right')) step(r, dir === 'left' ? -1 : 1);
        return;
      }
      if (zone === 'nav') {
        if (dir === 'right') setZone('rows');
        return;
      }
      if (dir === 'up') setRow((r) => Math.max(0, r - 1));
      else if (dir === 'down') setRow((r) => Math.min(rows.length - 1, r + 1));
      else if (dir === 'left' && stage === 'audio') setZone('nav');
    },
    { scope }
  );
  useAction(
    'confirm',
    () => {
      if (overlay === 'recommend') return finishTest(choice === 0);
      if (overlay === 'resplit') return closeResplit(choice === 0);
      if (overlay) return;
      if (zone === 'nav') return setZone('rows');
      const r = rows[row];
      if (!r) return;
      if (r.values) return setAdjusting(adjusting ? null : { key: r.key, was: valueOf(r.key) });
      setJustTested(null);
      r.act?.();
    },
    { scope }
  );
  useAction(
    'secondary',
    () => {
      if (overlay || stage !== 'models') return;
      const m = models[row];
      if (m) askRemove(m);
    },
    { scope }
  );
  useAction(
    'back',
    () => {
      if (overlay === 'recommend') return finishTest(false);
      if (overlay === 'resplit') return closeResplit(false);
      if (overlay === 'clear') return clearStems(false);
      if (overlay) return removeModel(null);
      if (adjusting) {
        setValue(adjusting.key, adjusting.was);
        return setAdjusting(null);
      }
      if (stage === 'models') return goTo('page', Math.max(0, pageRows.findIndex((r) => r.key === 'model')));
      if (stage === 'performance') return goTo('page', pageRows.findIndex((r) => r.key === 'performance'));
      if (stage === 'page') return goTo('audio', 3);
      if (zone === 'rows') setZone('nav');
    },
    { scope }
  );

  const focusRow = (i: number) => {
    if (i < 0) return;
    setZone('rows');
    setRow(i);
  };
  const on = (key: string) => !overlay && zone === 'rows' && focusedKey === key;
  const isAdj = (key: string) => on(key) && adjusting?.key === key;

  // ------------------------------------------------------------------ hints and help
  const onBusy = stage === 'models' && busy && focusedKey === busy.id;
  const focusedModel = stage === 'models' ? models[row] : undefined;
  const backTo = stage === 'models' || stage === 'performance' ? 'Vocal splitting' : stage === 'page' ? 'Audio' : 'Back';
  const hints: Hint[] = twoWay
    ? [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Select' }, { action: 'back', label: overlay === 'resplit' ? 'Keep them' : noLabel }]
    : overlay
      ? [{ action: 'move', label: 'Move' }, { action: 'confirm', label: 'Select' }, { action: 'back', label: 'Cancel' }]
      : adjusting
        ? [{ action: 'move', label: 'Change' }, { action: 'confirm', label: 'Done' }, { action: 'back', label: 'Cancel' }]
        : [
            { action: 'move', label: 'Move' },
            ...(onBusy
              ? [{ action: 'confirm' as const, label: busy!.step === 'download' ? 'Cancel download' : 'Cancel test' }]
              : focusedModel && busy && busy.id !== focusedModel.id
                ? [{ action: 'confirm' as const, label: `${busy.step === 'download' ? 'Downloading' : 'Testing'} ${models.find((o) => o.id === busy.id)?.name ?? ''}…` }]
              : focusedModel
                ? [
                    ...(focusedModel.id === active && focusedModel.speed !== undefined
                      ? []
                      : [{ action: 'confirm' as const, label: !focusedModel.downloaded ? 'Download' : focusedModel.speed === undefined ? 'Test speed' : 'Use this model' }]),
                    ...(focusedModel.downloaded ? [{ action: 'secondary' as const, label: 'Remove' }] : []),
                  ]
                : rows[row]?.values
                  ? [{ action: 'confirm' as const, label: 'Change' }]
                  : rows[row]?.act
                    ? [{ action: 'confirm' as const, label: 'Select' }]
                    : []),
            { action: 'back', label: backTo },
          ];
  const help = helpFor(stage, focusedKey, { active: activeModel, focusedModel: focusedModel ?? null, busyStep: onBusy ? busy.step : null, lighter });

  // ------------------------------------------------------------------ draw
  const audioIndex = SECTIONS.findIndex((s) => s.id === 'audio');
  const pageRow = (key: string, el: ReactNode) => <div key={key}>{el}</div>;
  return (
    <ScopeProvider name={scope}>
      <div className="enc vsp" data-screen="settings">
        <Screen variant="reduced" title="Settings" onBack={() => undefined} hints={hints}>
          <div className="enck-settings">
            <div className="enck-settings-nav">
              <SideNav items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))} value={audioIndex} focusedIndex={zone === 'nav' && !overlay ? audioIndex : undefined} />
            </div>
            <div className="enck-settings-rows">
              <div className="enck-settings-rows-inner">
                {stage === 'audio' ? (
                  <AudioRows on={(i) => on(audioRows[i].key)} focusRow={focusRow} active={activeModel} mode={mode} onOpen={() => goTo('page', 0)} />
                ) : stage === 'page' ? (
                  <>
                    <div className="enck-overline">Vocal splitting</div>
                    {props.paused && activeModel ? (
                      <SettingRow
                        label={props.paused}
                        sub={`${props.now ? `${props.now.title} and ` : ''}${props.waiting} songs waiting${x !== undefined ? `, ${duration((props.waiting + (props.now ? 1 : 0)) * minutesPerSong(x))}` : ''} · change this in Performance`}
                        lead={
                          <span className="enck-row-icon">
                            <Icon name="pause" size={22} />
                          </span>
                        }
                        detail={`${props.library.ready} of ${props.library.total} songs have a guide vocal`}
                        opens
                        focused={on('status')}
                        onFocus={() => focusRow(at('status'))}
                        onClick={() => goTo('performance', perf0.battery ? 1 : 0)}
                      />
                    ) : (
                      <StatusLine
                        now={props.now}
                        waiting={props.waiting}
                        timeLeft={x !== undefined && props.waiting > 0 ? duration(props.waiting * minutesPerSong(x)) : undefined}
                        library={props.library}
                        active={!!activeModel}
                        busy={busy ? { name: models.find((m) => m.id === busy.id)?.name ?? '', pct: busy.pct, step: busy.step } : undefined}
                      />
                    )}

                    <SettingRow
                      label="Model"
                      sub={activeModel ? activeModel.name : nothingDownloaded ? 'Choose one to give your songs a guide vocal' : 'Choose the model that splits your songs'}
                      opens
                      focused={on('model')}
                      onFocus={() => focusRow(at('model'))}
                      onClick={openModels}
                    >
                      {x !== undefined ? <FitMeter speed={x} /> : activeModel ? <span className="vsp-state">Not tested yet</span> : null}
                    </SettingRow>
                    {justTested && justTested.speed !== undefined ? (
                      <div className="vsp-ready" role="status">
                        <span className="vsp-ready-icon" aria-hidden="true">
                          <Icon name="check" size={26} strokeWidth={2.6} />
                        </span>
                        <span className="vsp-ready-text">
                          <b>{justTested.name} is ready</b>
                          <span>
                            {sentence(fitMeaning[fit(justTested.speed)])}. Your settings already fit.
                          </span>
                        </span>
                      </div>
                    ) : null}
                    {lighter
                      ? pageRow(
                          'lighter',
                          <SettingRow
                            label={`Try ${lighter.name}`}
                            sub={`${size(lighter.mb)} · much faster here${mode === 'All songs' && x !== undefined ? `; with ${activeModel?.name} your library takes ${duration(left * minutesPerSong(x))}` : ''}`}
                            action
                            icon="download"
                            focused={on('lighter')}
                            onFocus={() => focusRow(at('lighter'))}
                            onClick={() => pickModel(lighter)}
                          />
                        )
                      : null}
                    <SettingRow
                      label="Split automatically"
                      sub={activeModel ? 'You can always split a song yourself on Get Ready' : 'Choose a model first'}
                      dimmed={!activeModel}
                      focused={on('mode') && !isAdj('mode')}
                      adjusting={isAdj('mode')}
                      onFocus={() => focusRow(at('mode'))}
                    >
                      {activeModel ? (
                        <Picker options={[...MODES]} value={MODES.indexOf(mode)} label="Split automatically" adjusting={isAdj('mode')} onChange={(i) => setMode(MODES[i])} />
                      ) : (
                        <span className="vsp-state">{mode}</span>
                      )}
                    </SettingRow>
                    {mode === 'All songs' && f === 'very-slow' && x !== undefined && !lighter ? (
                      <Notice tone="warn" className="vsp-warn">
                        {activeModel?.name} struggles on this computer: your library would take {duration(left * minutesPerSong(x))}, and other things may feel slower meanwhile.
                      </Notice>
                    ) : null}
                    <SettingRow label="Performance" sub="Speed, battery and what splitting runs on" opens focused={on('performance')} onFocus={() => focusRow(at('performance'))} onClick={() => goTo('performance', 0)} />

                    {generated.songs > 0 ? (
                      <div className="vsp-group-end">
                        <SettingRow
                          label="Remove guide vocals"
                          sub={`${generated.songs} songs · ${size(generated.mb)} · only what the app made`}
                          action
                          icon="trash"
                          tone="danger"
                          focused={on('stems')}
                          onFocus={() => focusRow(at('stems'))}
                          onClick={() => setOverlay('clear')}
                        />
                      </div>
                    ) : null}
                  </>
                ) : stage === 'performance' ? (
                  <>
                    <div className="enck-overline">Performance</div>
                    <SettingRow
                      label="Split while singing"
                      sub="A song you pick can start before it's fully split"
                      focused={on('live')}
                      onFocus={() => focusRow(at('live'))}
                      onClick={() => setLive((v) => !v)}
                    >
                      <Toggle label="Split while singing" checked={live} onChange={setLive} />
                    </SettingRow>
                    {live && (f === 'slow' || f === 'very-slow') ? (
                      <Notice tone="warn" className="vsp-warn">
                        This computer is slow for this. A song needs a longer head start on Get Ready before it can start with the guide vocal.
                      </Notice>
                    ) : null}
                    {perf0.battery ? (
                      <SettingRow label="Pause on battery" sub="Split songs only while the laptop is plugged in" focused={on('battery')} onFocus={() => focusRow(at('battery'))} onClick={() => setPause((v) => !v)}>
                        <Toggle label="Pause on battery" checked={pause} onChange={setPause} />
                      </SettingRow>
                    ) : null}
                    <SettingRow label="Run on" sub="What vocal splitting runs on" focused={on('run') && !isAdj('run')} adjusting={isAdj('run')} onFocus={() => focusRow(at('run'))}>
                      <Picker options={available} value={available.indexOf(runOn)} label="Run on" adjusting={isAdj('run')} onChange={(n) => setRunOn(available[n])} />
                    </SettingRow>
                    {fellBack && runOn === 'Best' ? (
                      <Notice tone="info" className="vsp-warn">
                        The {inSentence(fellBack)} doesn't work with {activeModel?.name ?? 'this model'}, so Best is used.
                      </Notice>
                    ) : null}
                    <SettingRow label="Speed" sub="How much of the computer vocal splitting may use" focused={on('speed') && !isAdj('speed')} adjusting={isAdj('speed')} onFocus={() => focusRow(at('speed'))}>
                      <Picker options={SPEEDS} value={SPEEDS.indexOf(speed)} label="Speed" adjusting={isAdj('speed')} onChange={(n) => setSpeed(SPEEDS[n])} />
                    </SettingRow>
                    {activeModel ? (
                      <div className="vsp-group-end">
                        <SettingRow
                          label="Test speed again"
                          sub="After new hardware or a driver update"
                          action
                          icon="rotate"
                          focused={on('retest')}
                          onFocus={() => focusRow(at('retest'))}
                          onClick={() => startTest(activeModel.id)}
                        />
                      </div>
                    ) : null}
                  </>
                ) : (
                  <>
                    <div className="enck-overline">Choose a model</div>
                    {models.map((m, i) => (
                      <ModelRow
                        key={m.id}
                        m={m}
                        active={m.id === active}
                        busy={busy?.id === m.id ? busy : null}
                        waiting={!!busy && busy.id !== m.id}
                        focused={on(m.id)}
                        onFocus={() => focusRow(i)}
                        onClick={() => pickModel(m)}
                      />
                    ))}
                  </>
                )}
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
        {overlay === 'recommend' && testedModel
          ? (() => {
              const a = advise(testedModel, models, left, live, mode);
              return (
                <Choice
                  title={a.title}
                  speed={testedModel.speed}
                  lines={a.lines}
                  changes={a.changes}
                  note={a.lighter ? `A lighter model may suit this computer better, for example ${a.lighter.name} (${size(a.lighter.mb)}).` : undefined}
                  yes={yesLabel}
                  no={noLabel}
                  choice={choice}
                  onPick={(c) => finishTest(c === 0)}
                  onHover={setChoice}
                />
              );
            })()
          : null}
        {overlay === 'resplit' && resplitTo ? (
          <Choice
            title={`Split ${generated.songs} songs again?`}
            lines={[
              `They were split with ${generated.by}. Splitting them again with ${resplitTo.name} takes ${resplitTo.speed ? duration(generated.songs * minutesPerSong(resplitTo.speed)) : 'a while'}, in the background.`,
              'Kept songs work as they are. New songs are split with the new model either way.',
            ]}
            yes="Split again"
            no="Keep them"
            choice={choice}
            onPick={(c) => closeResplit(c === 0)}
            onHover={setChoice}
          />
        ) : null}
        {overlay === 'clear' ? (
          <ConfirmDialog
            title="Remove guide vocals"
            message={`Remove the guide vocals the app made for ${generated.songs} songs? It frees ${size(generated.mb)}. Vocal tracks that came with a song stay.`}
            confirmLabel="Remove"
            onConfirm={() => clearStems(true)}
            onCancel={() => clearStems(false)}
          />
        ) : null}
        {overlay === 'remove' && removing ? (
          <ConfirmDialog
            title="Remove model"
            message={`Remove ${removing.name}? It frees ${size(removing.mb)}.${removing.id === active ? ' Songs aren’t split until you choose another model.' : ''} Songs already split keep their guide vocal.`}
            confirmLabel="Remove"
            onConfirm={() => removeModel(removing)}
            onCancel={() => removeModel(null)}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}

// ---------------------------------------------------------------------- parts

function AudioRows({ on, focusRow, active, mode, onOpen }: { on: (i: number) => boolean; focusRow: (i: number) => void; active: VsModel | null; mode: Mode; onOpen: () => void }) {
  return (
    <>
      <SettingRow label="Music volume" focused={on(0)} onFocus={() => focusRow(0)}>
        <Slider label="Music volume" value={80} min={0} max={100} step={10} format={(v) => `${v}%`} />
      </SettingRow>
      <SettingRow label="Singers" focused={on(1)} onFocus={() => focusRow(1)}>
        <Slider label="Singers" value={50} min={0} max={100} step={10} format={(v) => (v === 0 ? 'Off' : `${v}%`)} />
      </SettingRow>
      <SettingRow label="UI sounds" focused={on(2)} onFocus={() => focusRow(2)}>
        <Slider label="UI sounds" value={60} min={0} max={100} step={10} format={(v) => (v === 0 ? 'Off' : `${v}%`)} />
      </SettingRow>
      <SettingRow
        label="Vocal splitting"
        sub={active ? `${active.name} · Split automatically: ${mode}` : 'Gives every song a guide vocal you can turn down'}
        opens
        focused={on(3)}
        onFocus={() => focusRow(3)}
        onClick={onOpen}
      />
    </>
  );
}

/** What splitting is doing now, and how much of the library has a guide vocal. */
function StatusLine({
  now,
  waiting,
  timeLeft,
  library,
  active,
  busy,
}: {
  now?: { title: string; pct: number };
  waiting: number;
  /** How long the songs waiting take, on this computer. */
  timeLeft?: string;
  library: { ready: number; total: number };
  active: boolean;
  /** A model download or speed test, shown here when it isn't shown by the Set up row. */
  busy?: { name: string; pct: number; step: 'download' | 'test' };
}) {
  if (busy) {
    return (
      <div className="vsp-queue is-running">
        <span className="vsp-queue-icon" aria-hidden="true">
          <Icon name="download" size={22} />
        </span>
        <span className="vsp-queue-main">
          {busy.step === 'download' ? 'Downloading' : 'Checking'} <b>{busy.name}</b>
        </span>
        <span className="enck-plugin-bar">
          <i style={{ width: `${Math.max(2, busy.pct * 100)}%` }} />
        </span>
        <b className="vsp-pct">{Math.round(busy.pct * 100)}%</b>
      </div>
    );
  }
  if (!active) return null;
  return (
    <div className={cx('vsp-queue', now && 'is-running')}>
      <span className="vsp-queue-icon" aria-hidden="true">
        <SplitIcon size={22} />
      </span>
      <span className="vsp-queue-main">
        {now ? (
          <>
            Splitting <b>{now.title}</b>
            {waiting ? ` · ${waiting} waiting${timeLeft ? `, ${timeLeft}` : ''}` : ''}
          </>
        ) : (
          'Nothing to split right now'
        )}
      </span>
      {now ? (
        <>
          <span className="enck-plugin-bar">
            <i style={{ width: `${Math.max(2, now.pct * 100)}%` }} />
          </span>
          <b className="vsp-pct">{Math.round(now.pct * 100)}%</b>
        </>
      ) : null}
      <span className="vsp-queue-library">
        {library.ready} of {library.total} songs have a guide vocal
      </span>
    </div>
  );
}

function ModelRow({
  m,
  active,
  busy,
  waiting,
  focused,
  onFocus,
  onClick,
}: {
  m: VsModel;
  active: boolean;
  busy: { pct: number; step: 'download' | 'test' } | null;
  /** Another model is downloading or being tested: this row waits (one at a time). */
  waiting: boolean;
  focused: boolean;
  onFocus: () => void;
  onClick: () => void;
}) {
  // Quality and the computer it needs are keywords next to the name, so people can choose before anything is tested. The size
  // shows on the right only while it's a download; once it's here, the help panel names it.
  const meter = m.speed !== undefined ? <FitMeter speed={m.speed} /> : m.downloaded ? <span className="vsp-state">Not tested yet</span> : null;
  const right = busy ? null : m.downloaded ? (
    <span className="vsp-right">
      {meter}
      {active ? (
        <span className="vsp-state is-active">
          <Icon name="check" size={22} strokeWidth={2.6} /> In use
        </span>
      ) : null}
    </span>
  ) : (
    <span className="vsp-state">
      <Icon name="download" size={22} /> {size(m.mb)}
    </span>
  );
  // The keywords sit on their own line under the name, at the size of the other rows' subtitles.
  const tags = (
    <span className="vsp-tags">
      <span className="vsp-chip">
        <Icon name="speaker" size={16} strokeWidth={2.6} />
        {quality(m)}
      </span>
      <span className="vsp-chip">
        <GaugeIcon size={16} />
        {m.needs}
      </span>
    </span>
  );
  return (
    <div className={cx('vsp-model', busy && 'is-busy')}>
      <SettingRow label={m.name} sub={busy ? undefined : tags} dimmed={waiting} focused={focused} onFocus={onFocus} onClick={onClick}>
        {right}
        {busy ? (
          <div className="vsp-progress">
            <span className="vsp-progress-text">{busy.step === 'download' ? `Downloading · ${Math.round(busy.pct * m.mb)} of ${size(m.mb)}` : 'Checking how fast it runs here'}</span>
            <span className="enck-plugin-bar">
              <i style={{ width: `${Math.max(2, busy.pct * 100)}%` }} />
            </span>
          </div>
        ) : null}
      </SettingRow>
    </div>
  );
}

/** A two-way question: the suggestion after the speed test, or splitting songs again after a model change. */
function Choice({
  title,
  speed,
  lines,
  changes,
  note,
  yes,
  no,
  choice,
  onPick,
  onHover,
}: {
  title: string;
  /** Measured speed: shows the model's rating under the title. */
  speed?: number;
  lines: string[];
  changes?: Suggestion[];
  note?: string;
  yes: string;
  no: string;
  choice: 0 | 1;
  onPick: (c: 0 | 1) => void;
  onHover: (c: 0 | 1) => void;
}) {
  return (
    <div className="enck-overlay vsp-overlay" role="dialog" aria-modal="true" aria-label={title}>
      <div className="enck-dialog vsp-dialog">
        <h2 className="vsp-dialog-title">{title}</h2>
        {speed !== undefined ? (
          <div className="vsp-dialog-rating">
            <FitMeter speed={speed} />
            <span>{sentence(fitMeaning[fit(speed)])}</span>
          </div>
        ) : null}
        {lines.map((l, i) => (
          <p key={i} className="vsp-dialog-line">
            {l}
          </p>
        ))}
        {changes && changes.length ? (
          <>
            <div className="enck-overline">Suggested change</div>
            <dl className="vsp-settings">
              {changes.map((g) => (
                <div key={g.label}>
                  <dt>
                    {g.label}
                    <span className="vsp-why">{g.why}</span>
                  </dt>
                  <dd>
                    <span className="vsp-from">{g.from}</span> <Icon name="forward" size={18} /> {g.to}
                  </dd>
                </div>
              ))}
            </dl>
          </>
        ) : null}
        {note ? (
          <Notice tone="info" className="vsp-warn">
            {note}
          </Notice>
        ) : null}
        <div className="enck-dialog-actions">
          <Button variant="primary" focused={choice === 0} onClick={() => onPick(0)} onMouseEnter={() => onHover(0)}>
            {yes}
          </Button>
          <Button variant="secondary" focused={choice === 1} onClick={() => onPick(1)} onMouseEnter={() => onHover(1)}>
            {no}
          </Button>
        </div>
      </div>
    </div>
  );
}

function helpFor(
  stage: Stage,
  key: string | undefined,
  c: { active: VsModel | null; focusedModel: VsModel | null; busyStep: 'download' | 'test' | null; lighter?: VsModel }
): { title: string; body: string[] } {
  const m = c.focusedModel;
  if (stage === 'models' && m && c.busyStep) {
    return {
      title: m.name,
      body: [
        c.busyStep === 'download'
          ? 'Downloading. Then the app checks how fast it runs on this computer and suggests settings.'
          : 'Checking how fast it runs on this computer: about 10 seconds.',
        'Select it again to cancel. The model you use now stays as it is.',
      ],
    };
  }
  if (stage === 'models' && m) {
    return {
      title: m.name,
      body: [
        m.karaoke ? `${quality(m)}. Splits the lead singer from the backing singers, so the music can keep the backing vocals.` : `${quality(m)}. Splits each song into the singer and the music.`,
        m.downloaded
          ? m.speed !== undefined
            ? `${fitWord[fit(m.speed)]}: ${fitMeaning[fit(m.speed)]}. You can remove it here to free ${size(m.mb)}.`
            : 'Not tested yet. Select it to check how fast it runs here.'
          : `Selecting it downloads ${size(m.mb)}, then checks how fast it runs here. You can cancel at any time.`,
        `Needs: ${m.needs === 'Any computer' ? 'runs on almost any computer' : m.needs === 'Fast computer' ? 'a reasonably fast computer' : 'a very fast computer'}.`,
        `Licence: ${m.licence}.`,
      ],
    };
  }
  switch (key) {
    case 'splitting':
      return { title: 'Vocal splitting', body: ['Splits each song into the singer and the music, so every song gets a guide vocal you can turn down.'] };
    case 'status':
      return { title: 'Paused', body: ['Splitting waits while the laptop runs on battery. Plug it in, or change Pause on battery in Performance.'] };
    case 'model':
      return {
        title: 'Model',
        body: [
          'What splits your songs. Bigger models sound cleaner and need a faster computer.',
          c.active && c.active.speed !== undefined
            ? `${c.active.name}: ${fitWord[fit(c.active.speed)].toLowerCase()}, ${fitMeaning[fit(c.active.speed)]}.`
            : 'Nothing is downloaded until you choose a model. Each one shows how good it sounds and what computer it needs.',
        ],
      };
    case 'lighter':
      return c.lighter
        ? { title: `Try ${c.lighter.name}`, body: [`Downloads ${c.lighter.name} (${size(c.lighter.mb)}), a lighter model that splits much faster on slow computers. It sounds a little less clean.`] }
        : { title: '', body: [] };
    case 'mode':
      return {
        title: 'Split automatically',
        body: ['Off: only songs you split yourself on Get Ready.', 'Picked and new songs: the song you open on Get Ready, and downloads.', 'All songs: your whole library, bit by bit.'],
      };
    case 'performance':
      return { title: 'Performance', body: ['Whether songs are split while you sing, what splitting runs on, and how much of the computer it may use.'] };
    case 'live':
      return {
        title: 'Split while singing',
        body: [
          'A song you pick can start right away: it’s split while it plays. It starts with the guide vocal only if the split can keep up to the end.',
          'Otherwise it plays with the original singer, all the way through.',
        ],
      };
    case 'battery':
      return { title: 'Pause on battery', body: ['While the laptop runs on battery, nothing is split. Plug it in and splitting carries on.'] };
    case 'run':
      return {
        title: 'Run on',
        body: ['Best uses whatever split songs fastest in the speed test. Only what works with the model in use is listed.', 'Pick something else to keep, for example, the graphics card free for a game.'],
      };
    case 'speed':
      return { title: 'Speed', body: ['Slow uses little of the computer and takes longer. Balanced uses about half. Fast uses everything it can, so other apps may slow down.'] };
    case 'retest':
      return { title: 'Test speed again', body: ['Checks again how fast the model runs here. If a setting should change, the app suggests it.'] };
    case 'stems':
      return { title: 'Remove guide vocals', body: ['Deletes the guide vocals the app made. Vocal tracks that came with a song stay.'] };
    default:
      return { title: 'Audio', body: ['How loud the music, the singers and the menu sounds are, and vocal splitting.'] };
  }
}
