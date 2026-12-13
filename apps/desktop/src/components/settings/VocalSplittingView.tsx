import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import {
  ConfirmDialog,
  FitMeter,
  Icon,
  ModelChip,
  Notice,
  Panel,
  Picker,
  Screen,
  SettingRow,
  SideNav,
  SplitStatus,
  SuggestionDialog,
  adjustHints,
  Toggle,
  cx,
  stemFit,
  useInputDevice,
  useValueEdit,
  type Hint,
  type SuggestionChange,
} from '../../design-system/encore';
import { ScopeProvider, useAction } from '../../input';
import { SECTIONS } from './useSettingsFocus';
import './settings.css';
import './vocal-splitting.css';

/*
 * Settings › Audio › Vocal splitting View: Vocal splitting, Choose a model, Performance and their
 * four dialogs (Suggestion, Split again, Remove guide vocals, Remove model). Drawn strictly from props and
 * reports every user action through callbacks; no IPC, services, shell, audio or timers (check-view-purity).
 */

export type VocalSplittingStage = 'page' | 'models' | 'performance';

/** Split automatically: which songs join the queue on their own. Splitting a song by hand always works. */
export const SPLIT_MODES = ['Off', 'Picked and new songs', 'All songs'] as const;
export type SplitMode = (typeof SPLIT_MODES)[number];

/** Vocal splitting › Performance: the only place that names hardware. */
export type SplitRunOn = 'Best' | 'Processor' | 'Graphics card' | 'AI accelerator';
export const SPLIT_SPEEDS = ['Slow', 'Balanced', 'Fast'] as const;
export type SplitSpeed = (typeof SPLIT_SPEEDS)[number];

export type ModelQuality = 'Good quality' | 'Very good quality' | 'Best quality';
export type ModelNeeds = 'Any computer' | 'Fast computer' | 'Very fast computer';

export interface VocalSplittingModel {
  id: string;
  name: string;
  /** Qualitative separation tier shown on the model row chip (falls back to `sdr` if omitted). */
  quality?: ModelQuality;
  /** Reference vocal SDR (optional fallback when `quality` is omitted; never shown as a number). */
  sdr?: number;
  /** Download size in MB. */
  mb: number;
  /** Keeps the backing singers in the music (lead and backing apart). */
  karaoke?: boolean;
  /** SPDX licence identifier (e.g. "MIT", "Apache-2.0"). */
  licence: string;
  /** Computer tier hint shown before a speed test. */
  needs: ModelNeeds;
  downloaded: boolean;
  /** Measured speed on this computer (× real time) after the speed test. */
  speed?: number;
  /** Download or hash error shown on this model's row, if the last download failed. */
  error?: string | null;
}

export interface VocalSplittingSettings {
  /** The model id currently in use, or null when none is chosen. */
  model: string | null;
  mode: SplitMode;
  live: boolean;
  pauseOnBattery: boolean;
  runOn: SplitRunOn;
  speed: SplitSpeed;
}

export interface VocalSplittingHardware {
  /** Laptops only: a desktop has no Pause on battery row. */
  battery: boolean;
  /** Options this computer has, Best first. */
  options: SplitRunOn[];
  /** Options that don't work with the model in use: not listed, and a saved one falls back to Best. */
  notWithModel: SplitRunOn[];
}

export interface VocalSplittingNow {
  title: string;
  /** Progress fraction 0–1. */
  pct: number;
}

export interface VocalSplittingLibrary {
  ready: number;
  total: number;
}

export interface VocalSplittingGenerated {
  songs: number;
  mb: number;
  /** Display name of the model that split the songs, when known. */
  by?: string;
}

export interface VocalSplittingBusy {
  id: string;
  /** Progress fraction 0–1. */
  pct: number;
  step: 'download' | 'test';
}

export interface VocalSplittingTestResult {
  modelId: string;
  /** Monotonic sequence number so re-testing the same model triggers again. */
  seq: number;
}

export interface VocalSplittingViewProps {
  /** Catalog with per-model downloaded/speed/error state. */
  models: VocalSplittingModel[];
  /** The model in use and the five vocal splitting settings (six total). */
  settings: VocalSplittingSettings;
  /** Hardware capabilities and per-model compatibility for Performance. */
  hardware: VocalSplittingHardware;
  /** Song currently being split, if any. */
  now?: VocalSplittingNow | null;
  /** How many songs wait in the queue after `now`. */
  waiting: number;
  /** Songs with a guide vocal (own or split) out of all songs in the library. */
  library: VocalSplittingLibrary;
  /** Why splitting is paused (e.g. "Waiting until the laptop is plugged in"), if it is. */
  paused?: string | null;
  /** Songs whose guide vocals the app made, their size, and which model made them. */
  generated: VocalSplittingGenerated;
  /** Active model download or speed test, if any. */
  busy?: VocalSplittingBusy | null;
  /** Finished speed test reported by the host; the View decides whether to show the suggestion dialog. */
  testResult?: VocalSplittingTestResult | null;

  /** Choose a model that isn't downloaded yet (starts download, then speed test). */
  onChooseModel: (modelId: string) => void;
  /** Cancel an active download or speed test. */
  onCancelModel: (modelId: string) => void;
  /** Remove a downloaded model after confirmation. */
  onRemoveModel: (modelId: string) => void;
  /** Make a downloaded, tested model the one in use. */
  onUseModel: (modelId: string) => void;
  /** Start a speed test on a downloaded model (Test speed / Test speed again). */
  onTestModel: (modelId: string) => void;
  /** Change Split automatically. */
  onChangeMode: (mode: SplitMode) => void;
  /** Change Split while singing. */
  onChangeLive: (live: boolean) => void;
  /** Change Pause on battery. */
  onChangePauseOnBattery: (pause: boolean) => void;
  /** Change Run on. */
  onChangeRunOn: (runOn: SplitRunOn) => void;
  /** Change Speed. */
  onChangeSpeed: (speed: SplitSpeed) => void;
  /** Split previously generated songs again with the newly chosen model. */
  onSplitAgain: (modelId: string) => void;
  /** Remove all guide vocals generated by the app. */
  onRemoveGuideVocals: () => void;
  /** Return from the Vocal splitting page to Settings › Audio. */
  onBack: () => void;

  /** Starting sub-page (default 'page'; for previews). */
  initialStage?: VocalSplittingStage;
  /** Opens the suggestion dialog right away for this model id (for previews). */
  initialSuggestionModelId?: string | null;
  /** Clicking another Settings section in SideNav (when hosted in SettingsView). */
  onSelectSection?: (sectionIndex: number) => void;
  /** Disable scroll transitions (e.g. for still previews). */
  still?: boolean;
}

const SONG_MIN = 3.5; // a typical song, for the time estimates

const sentence = (s: string) => (s ? s[0].toUpperCase() + s.slice(1) : s);
const minutesPerSong = (x: number) => SONG_MIN / x;

function duration(min: number): string {
  if (min < 1.5) return 'about a minute';
  if (min < 90) return `about ${Math.round(min)} minutes`;
  const h = min / 60;
  if (h < 36) return `about ${Math.round(h)} hours`;
  return `about ${Math.round(h / 24)} days`;
}

const perSong = (x: number) => `${duration(minutesPerSong(x))} per song`;

function qualityLabel(m: VocalSplittingModel): ModelQuality {
  if (m.quality) return m.quality;
  return m.sdr === undefined || m.sdr < 12.5 ? 'Good quality' : m.sdr >= 13.5 ? 'Best quality' : 'Very good quality';
}

// A no-break space keeps the number and its unit on one line.
const size = (mb: number) => (mb >= 1000 ? `${(mb / 1000).toFixed(1)}\u00a0GB` : `${mb}\u00a0MB`);

/** In a sentence: "the graphics card", "the AI accelerator". */
const inSentence = (o: SplitRunOn) => (o === 'AI accelerator' ? o : o.toLowerCase());

/** The smallest model that isn't this one: what "Try a lighter model" offers. */
const lighterThan = (m: VocalSplittingModel, models: VocalSplittingModel[]) =>
  models.filter((o) => o.id !== m.id && o.mb < m.mb).sort((a, b) => a.mb - b.mb)[0];

/** Subtitle for the "Vocal splitting" row in Settings › Audio. */
export function vocalSplittingSubtitle(
  models: VocalSplittingModel[],
  activeModelId: string | null,
  mode: SplitMode
): string {
  const active = activeModelId ? (models.find((m) => m.id === activeModelId) ?? null) : null;
  return active ? `${active.name} · Split automatically: ${mode}` : 'Gives every song a guide vocal you can turn down';
}

interface Advice {
  title: string;
  lines: string[];
  live: boolean;
  /** Only what would change. Empty: the suggestion isn't shown as a dialog. */
  changes: SuggestionChange[];
  lighter?: VocalSplittingModel;
}

/**
 * What the speed test suggests: only settings that depend on this computer's speed (Split automatically is the
 * person's own choice and never suggested), each with its reason, and only where it differs from now.
 */
export function adviseVocalSplitting(
  m: VocalSplittingModel,
  models: VocalSplittingModel[],
  left: number,
  liveNow: boolean,
  mode: SplitMode
): Advice {
  const x = m.speed ?? 0;
  const f = stemFit(x).level;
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
      f === 'fast'
        ? `${m.name} runs great on this computer`
        : f === 'ok'
          ? `${m.name} runs well on this computer`
          : f === 'slow'
            ? `${m.name} only works ahead of time here`
            : `${m.name} struggles on this computer`,
    lines: [
      `It takes ${perSong(x)}.${mode === 'All songs' && left > 0 ? ` The ${left} songs without a guide vocal would take ${duration(left * minutesPerSong(x))}.` : ''}`,
    ],
    live,
    changes: live === liveNow ? [] : [{ label: 'Split while singing', from: onOff(liveNow), to: onOff(live), why }],
    lighter: f === 'very-slow' ? lighterThan(m, models) : undefined,
  };
}

type DialogKind = 'recommend' | 'remove' | 'resplit' | 'clear' | null;
type RowDef = { key: string; act?: () => void; values?: string[] };

export function VocalSplittingView({
  models,
  settings,
  hardware,
  now,
  waiting,
  library,
  paused,
  generated,
  busy,
  testResult,
  onChooseModel,
  onCancelModel,
  onRemoveModel,
  onUseModel,
  onTestModel,
  onChangeMode,
  onChangeLive,
  onChangePauseOnBattery,
  onChangeRunOn,
  onChangeSpeed,
  onSplitAgain,
  onRemoveGuideVocals,
  onBack,
  initialStage = 'page',
  initialSuggestionModelId = null,
  onSelectSection,
  still,
}: VocalSplittingViewProps) {
  const scope = 'vocal-splitting';
  const { device } = useInputDevice();
  const isMouseMode = device === 'mouse';

  const available = hardware.options.filter((o) => !hardware.notWithModel.includes(o));
  /** The saved Run on choice doesn't work with this model: Best is used, and Performance says so. */
  const fellBack = !available.includes(settings.runOn) ? settings.runOn : null;
  const displayedRunOn: SplitRunOn = fellBack ? 'Best' : settings.runOn;

  const [stage, setStage] = useState<VocalSplittingStage>(initialStage);
  const [overlay, setOverlay] = useState<DialogKind>(initialSuggestionModelId ? 'recommend' : null);
  const [testedId, setTestedId] = useState<string | null>(initialSuggestionModelId);
  /** A speed test whose result changed nothing: shown as a note on the page instead of a dialog. */
  const [justTested, setJustTested] = useState<VocalSplittingModel | null>(null);
  const [removing, setRemoving] = useState<VocalSplittingModel | null>(null);
  const [resplitTo, setResplitTo] = useState<VocalSplittingModel | null>(null);

  const [focusedKeyState, setFocusedKeyState] = useState<string>(() => {
    if (initialStage === 'models') {
      const target = initialSuggestionModelId ?? busy?.id ?? settings.model;
      if (target && models.some((m) => m.id === target)) return target;
      return models[0]?.id ?? '';
    }
    if (initialStage === 'performance') return 'live';
    return paused && settings.model ? 'status' : 'model';
  });

  const { adjusting, begin: beginEdit, finish: finishEdit, cancel: cancelEdit } = useValueEdit<string>();

  const activeModel = models.find((m) => m.id === settings.model) ?? null;
  const testedModel = models.find((m) => m.id === testedId) ?? null;
  const nothingDownloaded = !models.some((m) => m.downloaded);
  const x = activeModel?.speed;
  const f = x !== undefined ? stemFit(x).level : null;
  const left = Math.max(0, library.total - library.ready);
  const lighter = activeModel && f === 'very-slow' ? lighterThan(activeModel, models) : undefined;

  const rowsContainerRef = useRef<HTMLDivElement>(null);
  const rowsInnerRef = useRef<HTMLDivElement>(null);
  const [scrollOffset, setScrollOffset] = useState(0);

  // Track previous row keys per stage so if the focused row disappears, focus moves to the row above.
  const prevRowKeysRef = useRef<{ stage: VocalSplittingStage; keys: string[] }>({ stage, keys: [] });

  // Track cancelled downloads/tests and handled test results so we never mis-fire post-test suggestions.
  const cancelledBusyIdRef = useRef<string | null>(null);
  const prevBusyRef = useRef<VocalSplittingBusy | null | undefined>(busy);
  const seenTestSeqRef = useRef<number>(testResult?.seq ?? 0);

  // ------------------------------------------------------------------ navigation helpers
  const goTo = useCallback(
    (nextStage: VocalSplittingStage, nextKey: string) => {
      setStage(nextStage);
      setFocusedKeyState(nextKey);
      finishEdit();
    },
    [finishEdit]
  );

  const openModels = useCallback(() => {
    const target =
      settings.model && models.some((m) => m.id === settings.model) ? settings.model : (models[0]?.id ?? '');
    goTo('models', target);
  }, [goTo, models, settings.model]);

  const switchTo = useCallback(
    (m: VocalSplittingModel) => {
      if (m.id === settings.model) return;
      onUseModel(m.id);
      if (generated.songs > 0 && generated.by && generated.by !== m.name) {
        setResplitTo(m);
        setOverlay('resplit');
      }
    },
    [generated.by, generated.songs, onUseModel, settings.model]
  );

  const handleTestFinished = useCallback(
    (modelId: string) => {
      const m = models.find((o) => o.id === modelId);
      if (!m || m.speed === undefined) return;
      // A finished test only takes over when no model was in use, or when it was already in use.
      if (settings.model !== null && m.id !== settings.model) return;
      const a = adviseVocalSplitting(m, models, left, settings.live, settings.mode);
      if (a.changes.length > 0) {
        setTestedId(m.id);
        setOverlay('recommend');
      } else {
        setTestedId(null);
        setJustTested(m);
        goTo('page', paused ? 'status' : 'model');
        if (m.id !== settings.model) switchTo(m);
      }
    },
    [goTo, left, models, paused, settings.live, settings.mode, settings.model, switchTo]
  );

  // Explicit testResult from host (container or Approved wrapper).
  useEffect(() => {
    if (!testResult || testResult.seq === seenTestSeqRef.current) return;
    seenTestSeqRef.current = testResult.seq;
    if (overlay) return;
    handleTestFinished(testResult.modelId);
  }, [handleTestFinished, overlay, testResult]);

  // Fallback: detect busy transitioning from 'test' -> idle when host doesn't pass testResult.
  useEffect(() => {
    const prev = prevBusyRef.current;
    prevBusyRef.current = busy;
    if (prev && prev.step === 'test' && !busy) {
      const wasCancelled = cancelledBusyIdRef.current === prev.id;
      cancelledBusyIdRef.current = null;
      if (!wasCancelled && !testResult && !overlay) {
        handleTestFinished(prev.id);
      }
    }
  }, [busy, handleTestFinished, overlay, testResult]);

  // ------------------------------------------------------------------ model & dialog actions
  const startTest = useCallback(
    (id: string) => {
      cancelledBusyIdRef.current = null;
      setTestedId(null);
      onTestModel(id);
      goTo('models', id);
    },
    [goTo, onTestModel]
  );

  const pickModel = useCallback(
    (m: VocalSplittingModel) => {
      if (busy?.id === m.id) {
        cancelledBusyIdRef.current = m.id;
        onCancelModel(m.id);
        return;
      }
      if (busy) return; // one download/test at a time
      if (!m.downloaded) {
        cancelledBusyIdRef.current = null;
        onChooseModel(m.id);
        goTo('models', m.id);
        return;
      }
      if (m.speed === undefined) {
        startTest(m.id);
        return;
      }
      if (m.id === settings.model) return;
      // Choosing an already-tested model: show the suggestion now if it would change something.
      const a = adviseVocalSplitting(m, models, left, settings.live, settings.mode);
      if (a.changes.length > 0) {
        setTestedId(m.id);
        setOverlay('recommend');
      } else {
        setTestedId(null);
        setJustTested(m);
        goTo('page', paused ? 'status' : 'model');
        switchTo(m);
      }
    },
    [
      busy,
      goTo,
      left,
      models,
      onCancelModel,
      onChooseModel,
      paused,
      settings.live,
      settings.mode,
      settings.model,
      startTest,
      switchTo,
    ]
  );

  const askRemove = useCallback(
    (m: VocalSplittingModel) => {
      if (!m.downloaded || busy?.id === m.id) return;
      setRemoving(m);
      setOverlay('remove');
    },
    [busy?.id]
  );

  const finishRemoveModel = useCallback(
    (confirm: boolean) => {
      if (confirm && removing) onRemoveModel(removing.id);
      setRemoving(null);
      setOverlay(null);
    },
    [onRemoveModel, removing]
  );

  const finishTest = useCallback(
    (take: boolean) => {
      setOverlay(null);
      const m = testedModel;
      setTestedId(null);
      if (m) {
        const a = adviseVocalSplitting(m, models, left, settings.live, settings.mode);
        if (take) onChangeLive(a.live);
        if (a.changes.length === 0) setJustTested(m);
        goTo('page', paused ? 'status' : 'model');
        if (m.id !== settings.model) switchTo(m);
        return;
      }
      goTo('page', paused && activeModel ? 'status' : 'model');
    },
    [
      activeModel,
      goTo,
      left,
      models,
      onChangeLive,
      paused,
      settings.live,
      settings.mode,
      settings.model,
      switchTo,
      testedModel,
    ]
  );

  const closeResplit = useCallback(
    (again: boolean) => {
      if (again && resplitTo) onSplitAgain(resplitTo.id);
      setResplitTo(null);
      setOverlay(null);
    },
    [onSplitAgain, resplitTo]
  );

  const closeClearStems = useCallback(
    (yes: boolean) => {
      if (yes) onRemoveGuideVocals();
      setOverlay(null);
    },
    [onRemoveGuideVocals]
  );

  // ------------------------------------------------------------------ rows per stage
  const perfRows: RowDef[] = [
    { key: 'live', act: () => onChangeLive(!settings.live) },
    ...(hardware.battery ? [{ key: 'battery', act: () => onChangePauseOnBattery(!settings.pauseOnBattery) }] : []),
    { key: 'run', values: available },
    { key: 'speed', values: [...SPLIT_SPEEDS] },
    ...(activeModel ? [{ key: 'retest', act: () => startTest(activeModel.id) }] : []),
  ];
  const pageRows: RowDef[] = [
    ...(paused && activeModel
      ? [{ key: 'status', act: () => goTo('performance', hardware.battery ? 'battery' : 'live') }]
      : []),
    { key: 'model', act: openModels },
    ...(lighter ? [{ key: 'lighter', act: () => pickModel(lighter) }] : []),
    // Without a model there's nothing to split automatically: the row stays visible but focus skips it.
    ...(activeModel ? [{ key: 'mode', values: [...SPLIT_MODES] }] : []),
    { key: 'performance', act: () => goTo('performance', 'live') },
    ...(generated.songs > 0 ? [{ key: 'stems', act: () => setOverlay('clear') }] : []),
  ];
  const modelRows: RowDef[] = models.map((m) => ({ key: m.id, act: () => pickModel(m) }));
  const rows = stage === 'page' ? pageRows : stage === 'performance' ? perfRows : modelRows;

  // Reconcile focus: if the focused row disappeared on this stage, move focus to the row above.
  let row = rows.findIndex((r) => r.key === focusedKeyState);
  if (row === -1 && rows.length > 0) {
    const prev = prevRowKeysRef.current;
    if (prev.stage === stage) {
      const prevIdx = prev.keys.indexOf(focusedKeyState);
      row = prevIdx > 0 ? Math.min(prevIdx - 1, rows.length - 1) : 0;
    } else {
      row = 0;
    }
  }
  const focusedKey = rows[row]?.key;

  // Persist reconciled focus key and current row list for the next render.
  useEffect(() => {
    prevRowKeysRef.current = { stage, keys: rows.map((r) => r.key) };
    if (focusedKey && focusedKey !== focusedKeyState) {
      setFocusedKeyState(focusedKey);
    }
    if (adjusting && !rows.some((r) => r.key === adjusting.id)) {
      finishEdit();
    }
  });

  // ------------------------------------------------------------------ value rows (edit mode)
  const displayedValueOf = (key: string): string =>
    key === 'mode' ? settings.mode : key === 'run' ? displayedRunOn : settings.speed;
  const savedValueOf = (key: string): string =>
    key === 'mode' ? settings.mode : key === 'run' ? settings.runOn : settings.speed;
  const applyValue = useCallback(
    (key: string, v: string) => {
      if (key === 'mode') onChangeMode(v as SplitMode);
      else if (key === 'run') onChangeRunOn(v as SplitRunOn);
      else if (key === 'speed') onChangeSpeed(v as SplitSpeed);
    },
    [onChangeMode, onChangeRunOn, onChangeSpeed]
  );
  // Every value row stops at its ends.
  const stepValue = (r: RowDef, d: number) => {
    const vs = r.values!;
    const idx = Math.max(0, vs.indexOf(displayedValueOf(r.key)));
    const next = vs[Math.min(vs.length - 1, Math.max(0, idx + d))];
    if (next !== undefined) applyValue(r.key, next);
  };

  // ------------------------------------------------------------------ back action (B, Esc, Backspace, header ‹, right-click)
  const handleBack = useCallback(() => {
    if (overlay === 'recommend') return finishTest(false);
    if (overlay === 'resplit') return closeResplit(false);
    if (overlay === 'remove') return finishRemoveModel(false);
    if (overlay === 'clear') return closeClearStems(false);
    if (adjusting) {
      const key = adjusting.id;
      const was = cancelEdit();
      if (was !== undefined) applyValue(key, was);
      return;
    }
    if (stage === 'models') return goTo('page', 'model');
    if (stage === 'performance') return goTo('page', 'performance');
    onBack();
  }, [
    adjusting,
    applyValue,
    cancelEdit,
    closeClearStems,
    closeResplit,
    finishRemoveModel,
    finishTest,
    goTo,
    onBack,
    overlay,
    stage,
  ]);

  // ------------------------------------------------------------------ input actions (pad + keyboard)
  useAction(
    'move',
    (dir) => {
      if (overlay) return;
      if (adjusting) {
        const r = rows[row];
        if (r?.values && (dir === 'left' || dir === 'right')) stepValue(r, dir === 'left' ? -1 : 1);
        return;
      }
      if (dir === 'up' && row > 0) setFocusedKeyState(rows[row - 1].key);
      else if (dir === 'down' && row < rows.length - 1) setFocusedKeyState(rows[row + 1].key);
    },
    { scope }
  );

  useAction(
    'confirm',
    () => {
      if (overlay) return;
      const r = rows[row];
      if (!r) return;
      if (r.values) {
        if (adjusting) finishEdit();
        else beginEdit(r.key, savedValueOf(r.key));
        return;
      }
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
      if (overlay) return; // Overlay's own scope handles Back while a dialog is open.
      handleBack();
    },
    { scope }
  );

  // ------------------------------------------------------------------ scroll (GPU translate3d; hover never scrolls)
  useLayoutEffect(() => {
    if (isMouseMode || overlay) return;
    const container = rowsContainerRef.current;
    const inner = rowsInnerRef.current;
    if (!container || !inner) return;
    const focusedEl = inner.querySelector<HTMLElement>('.enck-row.is-focus, .enck-row.is-adjusting');
    if (!focusedEl) return;
    const top = focusedEl.offsetTop;
    const bot = top + focusedEl.offsetHeight;
    const containerH = container.clientHeight;
    setScrollOffset((currentY) => {
      let y = currentY;
      if (top - 24 < y) y = Math.max(0, top - 24);
      if (bot + 24 > y + containerH) y = bot + 24 - containerH;
      const maxY = Math.max(0, inner.scrollHeight - containerH);
      return Math.max(0, Math.min(y, maxY));
    });
  }, [focusedKey, stage, isMouseMode, overlay]);

  useEffect(() => {
    setScrollOffset(0);
  }, [stage]);

  const focusKey = (key: string) => {
    if (adjusting && adjusting.id !== key) finishEdit();
    setFocusedKeyState(key);
  };
  /** A click on a value row: focus it and start adjusting (doc-5 §5 rule 3); a second click keeps the start value. */
  const adjustKey = (key: string) => {
    focusKey(key);
    if (adjusting?.id !== key) beginEdit(key, savedValueOf(key));
  };
  const on = (key: string) => !overlay && focusedKey === key;
  const isAdj = (key: string) => on(key) && adjusting?.id === key;

  // ------------------------------------------------------------------ hints and help
  const twoWay = overlay === 'recommend' || overlay === 'resplit';
  const suggestion =
    overlay === 'recommend' && testedModel
      ? adviseVocalSplitting(testedModel, models, left, settings.live, settings.mode)
      : null;
  const yesLabel =
    suggestion && suggestion.changes.length === 1
      ? `${suggestion.changes[0].to === 'On' ? 'Turn on' : 'Turn off'} ${suggestion.changes[0].label}`
      : 'Use these settings';
  const noLabel =
    suggestion && suggestion.changes.length === 1
      ? `Keep it ${suggestion.changes[0].from.toLowerCase()}`
      : 'Keep my settings';

  const onBusy = stage === 'models' && busy && focusedKey === busy.id;
  const focusedModel = stage === 'models' ? models[row] : undefined;
  const backTo = stage === 'models' || stage === 'performance' ? 'Vocal splitting' : 'Audio';
  const hints: Hint[] = twoWay
    ? [
        { action: 'move', label: 'Move' },
        { action: 'confirm', label: 'Select' },
        { action: 'back', label: overlay === 'resplit' ? 'Keep them' : noLabel },
      ]
    : overlay
      ? [
          { action: 'move', label: 'Move' },
          { action: 'confirm', label: 'Select' },
          { action: 'back', label: 'Cancel' },
        ]
      : adjusting
        ? adjustHints()
        : [
            { action: 'move', label: 'Move' },
            ...(onBusy
              ? [{ action: 'confirm' as const, label: busy.step === 'download' ? 'Cancel download' : 'Cancel test' }]
              : focusedModel && busy && busy.id !== focusedModel.id
                ? [
                    {
                      action: 'confirm' as const,
                      label: `${busy.step === 'download' ? 'Downloading' : 'Testing'} ${models.find((o) => o.id === busy.id)?.name ?? ''}…`,
                    },
                  ]
                : focusedModel
                  ? [
                      ...(focusedModel.id === settings.model && focusedModel.speed !== undefined
                        ? []
                        : [
                            {
                              action: 'confirm' as const,
                              label: !focusedModel.downloaded
                                ? 'Download'
                                : focusedModel.speed === undefined
                                  ? 'Test speed'
                                  : 'Use this model',
                            },
                          ]),
                      ...(focusedModel.downloaded ? [{ action: 'secondary' as const, label: 'Remove' }] : []),
                    ]
                  : rows[row]?.values
                    ? [{ action: 'confirm' as const, label: 'Adjust' }]
                    : rows[row]?.act
                      ? [{ action: 'confirm' as const, label: 'Select' }]
                      : []),
            { action: 'back', label: backTo },
          ];

  const help = helpFor(stage, focusedKey, {
    active: activeModel,
    focusedModel: focusedModel ?? null,
    busyStep: onBusy ? busy.step : null,
    lighter,
  });

  // ------------------------------------------------------------------ draw
  const audioIndex = SECTIONS.findIndex((s) => s.id === 'audio');
  const pageRow = (key: string, el: ReactNode) => <div key={key}>{el}</div>;

  return (
    <ScopeProvider name={scope}>
      <div
        className={cx('enc vsp', still && 'is-still')}
        data-screen="settings"
        onContextMenu={(e) => {
          e.preventDefault();
          handleBack();
        }}
      >
        <Screen variant="reduced" title="Settings" onBack={handleBack} hints={hints}>
          <div className="enck-settings">
            <div className="enck-settings-nav">
              <SideNav
                items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))}
                value={audioIndex}
                onChange={onSelectSection}
              />
            </div>
            <div ref={rowsContainerRef} className="enck-settings-rows">
              <div
                ref={rowsInnerRef}
                className="enck-settings-rows-inner"
                style={scrollOffset > 0 ? { transform: `translate3d(0, -${scrollOffset}px, 0)` } : undefined}
              >
                {stage === 'page' ? (
                  <>
                    <div className="enck-overline">Vocal splitting</div>
                    {paused && activeModel ? (
                      <SettingRow
                        label={paused}
                        sub={`${now ? `${now.title} and ` : ''}${waiting} songs waiting${x !== undefined ? `, ${duration((waiting + (now ? 1 : 0)) * minutesPerSong(x))}` : ''} · change this in Performance`}
                        lead={
                          <span className="enck-row-icon">
                            <Icon name="pause" size={22} />
                          </span>
                        }
                        detail={`${library.ready} of ${library.total} songs have a guide vocal`}
                        opens
                        focused={on('status')}
                        onFocus={() => focusKey('status')}
                        onClick={() => goTo('performance', hardware.battery ? 'battery' : 'live')}
                      />
                    ) : (
                      <StatusLine
                        now={now ?? undefined}
                        waiting={waiting}
                        timeLeft={x !== undefined && waiting > 0 ? duration(waiting * minutesPerSong(x)) : undefined}
                        library={library}
                        active={!!activeModel}
                        busy={
                          busy
                            ? { name: models.find((m) => m.id === busy.id)?.name ?? '', pct: busy.pct, step: busy.step }
                            : undefined
                        }
                      />
                    )}

                    <SettingRow
                      label="Model"
                      sub={
                        activeModel
                          ? activeModel.name
                          : nothingDownloaded
                            ? 'Choose one to give your songs a guide vocal'
                            : 'Choose the model that splits your songs'
                      }
                      opens
                      focused={on('model')}
                      onFocus={() => focusKey('model')}
                      onClick={openModels}
                    >
                      {x !== undefined ? (
                        <FitMeter speed={x} />
                      ) : activeModel ? (
                        <span className="vsp-state">Not tested yet</span>
                      ) : null}
                    </SettingRow>
                    {justTested && justTested.speed !== undefined ? (
                      <div className="vsp-ready" role="status">
                        <span className="vsp-ready-icon" aria-hidden="true">
                          <Icon name="check" size={26} strokeWidth={2.6} />
                        </span>
                        <span className="vsp-ready-text">
                          <b>{justTested.name} is ready</b>
                          <span>{sentence(stemFit(justTested.speed).meaning)}. Your settings already fit.</span>
                        </span>
                      </div>
                    ) : null}
                    {lighter
                      ? pageRow(
                          'lighter',
                          <SettingRow
                            label={`Try ${lighter.name}`}
                            sub={`${size(lighter.mb)} · much faster here${settings.mode === 'All songs' && x !== undefined ? `; with ${activeModel?.name} your library takes ${duration(left * minutesPerSong(x))}` : ''}`}
                            action
                            icon="download"
                            focused={on('lighter')}
                            onFocus={() => focusKey('lighter')}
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
                      onFocus={() => {
                        if (activeModel) focusKey('mode');
                      }}
                      onClick={() => {
                        if (activeModel) adjustKey('mode');
                      }}
                    >
                      {activeModel ? (
                        <Picker
                          options={[...SPLIT_MODES]}
                          value={SPLIT_MODES.indexOf(settings.mode)}
                          label="Split automatically"
                          adjusting={isAdj('mode')}
                          onChange={(i) => onChangeMode(SPLIT_MODES[i])}
                        />
                      ) : (
                        <span className="vsp-state">{settings.mode}</span>
                      )}
                    </SettingRow>
                    {settings.mode === 'All songs' && f === 'very-slow' && x !== undefined && !lighter ? (
                      <Notice tone="warn" className="vsp-warn">
                        {activeModel?.name} struggles on this computer: your library would take{' '}
                        {duration(left * minutesPerSong(x))}, and other things may feel slower meanwhile.
                      </Notice>
                    ) : null}
                    <SettingRow
                      label="Performance"
                      sub="Speed, battery and what splitting runs on"
                      opens
                      focused={on('performance')}
                      onFocus={() => focusKey('performance')}
                      onClick={() => goTo('performance', 'live')}
                    />

                    {generated.songs > 0 ? (
                      <div className="vsp-group-end">
                        <SettingRow
                          label="Remove guide vocals"
                          sub={`${generated.songs} songs · ${size(generated.mb)} · only what the app made`}
                          action
                          icon="trash"
                          tone="danger"
                          focused={on('stems')}
                          onFocus={() => focusKey('stems')}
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
                      onFocus={() => focusKey('live')}
                      onClick={() => onChangeLive(!settings.live)}
                    >
                      <Toggle label="Split while singing" checked={settings.live} onChange={onChangeLive} />
                    </SettingRow>
                    {settings.live && (f === 'slow' || f === 'very-slow') ? (
                      <Notice tone="warn" className="vsp-warn">
                        This computer is slow for this. A song needs a longer head start on Get Ready before it can
                        start with the guide vocal.
                      </Notice>
                    ) : null}
                    {hardware.battery ? (
                      <SettingRow
                        label="Pause on battery"
                        sub="Split songs only while the laptop is plugged in"
                        focused={on('battery')}
                        onFocus={() => focusKey('battery')}
                        onClick={() => onChangePauseOnBattery(!settings.pauseOnBattery)}
                      >
                        <Toggle
                          label="Pause on battery"
                          checked={settings.pauseOnBattery}
                          onChange={onChangePauseOnBattery}
                        />
                      </SettingRow>
                    ) : null}
                    <SettingRow
                      label="Run on"
                      sub="What vocal splitting runs on"
                      focused={on('run') && !isAdj('run')}
                      adjusting={isAdj('run')}
                      onFocus={() => focusKey('run')}
                      onClick={() => adjustKey('run')}
                    >
                      <Picker
                        options={available}
                        value={Math.max(0, available.indexOf(displayedRunOn))}
                        label="Run on"
                        adjusting={isAdj('run')}
                        onChange={(n) => onChangeRunOn(available[n])}
                      />
                    </SettingRow>
                    {fellBack && displayedRunOn === 'Best' ? (
                      <Notice tone="info" className="vsp-warn">
                        The {inSentence(fellBack)} doesn't work with {activeModel?.name ?? 'this model'}, so Best is
                        used.
                      </Notice>
                    ) : null}
                    <SettingRow
                      label="Speed"
                      sub="How much of the computer vocal splitting may use"
                      focused={on('speed') && !isAdj('speed')}
                      adjusting={isAdj('speed')}
                      onFocus={() => focusKey('speed')}
                      onClick={() => adjustKey('speed')}
                    >
                      <Picker
                        options={[...SPLIT_SPEEDS]}
                        value={SPLIT_SPEEDS.indexOf(settings.speed)}
                        label="Speed"
                        adjusting={isAdj('speed')}
                        onChange={(n) => onChangeSpeed(SPLIT_SPEEDS[n])}
                      />
                    </SettingRow>
                    {activeModel ? (
                      <div className="vsp-group-end">
                        <SettingRow
                          label="Test speed again"
                          sub="After new hardware or a driver update"
                          action
                          icon="rotate"
                          focused={on('retest')}
                          onFocus={() => focusKey('retest')}
                          onClick={() => startTest(activeModel.id)}
                        />
                      </div>
                    ) : null}
                  </>
                ) : (
                  <>
                    <div className="enck-overline">Choose a model</div>
                    {models.map((m) => (
                      <ModelRow
                        key={m.id}
                        m={m}
                        active={m.id === settings.model}
                        busy={busy?.id === m.id ? busy : null}
                        waiting={!!busy && busy.id !== m.id}
                        focused={on(m.id)}
                        onFocus={() => focusKey(m.id)}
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

        {overlay === 'recommend' && testedModel && suggestion ? (
          <SuggestionDialog
            title={suggestion.title}
            rating={testedModel.speed}
            lines={suggestion.lines}
            changes={suggestion.changes}
            notice={
              suggestion.lighter
                ? `A lighter model may suit this computer better, for example ${suggestion.lighter.name} (${size(suggestion.lighter.mb)}).`
                : undefined
            }
            primaryLabel={yesLabel}
            secondaryLabel={noLabel}
            initialFocus="primary"
            onPrimary={() => finishTest(true)}
            onSecondary={() => finishTest(false)}
          />
        ) : null}

        {overlay === 'resplit' && resplitTo ? (
          <SuggestionDialog
            title={`Split ${generated.songs} songs again?`}
            lines={[
              `Splitting them again with ${resplitTo.name} takes ${resplitTo.speed ? duration(generated.songs * minutesPerSong(resplitTo.speed)) : 'a while'}, in the background.`,
              'Kept songs work as they are. New songs are split with the new model either way.',
            ]}
            primaryLabel="Split again"
            secondaryLabel="Keep them"
            initialFocus="secondary"
            onPrimary={() => closeResplit(true)}
            onSecondary={() => closeResplit(false)}
          />
        ) : null}

        {overlay === 'clear' ? (
          <ConfirmDialog
            title="Remove guide vocals"
            message={`Remove the guide vocals the app made for ${generated.songs} songs? It frees ${size(generated.mb)}. Vocal tracks that came with a song stay.${settings.mode === 'All songs' ? ' Split automatically is set to Picked and new songs, so they aren’t split again.' : ''}`}
            confirmLabel="Remove"
            cancelLabel="Cancel"
            initialFocus="cancel"
            onConfirm={() => closeClearStems(true)}
            onCancel={() => closeClearStems(false)}
          />
        ) : null}

        {overlay === 'remove' && removing ? (
          <ConfirmDialog
            title="Remove model"
            message={`Remove ${removing.name}? It frees ${size(removing.mb)}.${removing.id === settings.model ? ' Songs aren’t split until you choose another model.' : ''} Songs already split keep their guide vocal.`}
            confirmLabel="Remove"
            cancelLabel="Cancel"
            initialFocus="cancel"
            onConfirm={() => finishRemoveModel(true)}
            onCancel={() => finishRemoveModel(false)}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}

// ---------------------------------------------------------------------- parts

/** What splitting is doing now, and how much of the library has a guide vocal. */
function StatusLine({
  now,
  waiting,
  timeLeft,
  library,
  active,
  busy,
}: {
  now?: VocalSplittingNow;
  waiting: number;
  timeLeft?: string;
  library: VocalSplittingLibrary;
  active: boolean;
  busy?: { name: string; pct: number; step: 'download' | 'test' };
}) {
  if (busy) {
    return (
      <SplitStatus
        icon="download"
        text={
          <>
            {busy.step === 'download' ? 'Downloading' : 'Checking'} <b>{busy.name}</b>
          </>
        }
        progress={busy.pct}
      />
    );
  }
  if (!active) return null;
  return (
    <SplitStatus
      icon="split"
      text={
        now ? (
          <>
            Splitting <b>{now.title}</b>
            {waiting ? ` · ${waiting} waiting${timeLeft ? `, ${timeLeft}` : ''}` : ''}
          </>
        ) : (
          'Nothing to split right now'
        )
      }
      progress={now?.pct}
      libraryCount={`${library.ready} of ${library.total} songs have a guide vocal`}
    />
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
  m: VocalSplittingModel;
  active: boolean;
  busy: { pct: number; step: 'download' | 'test' } | null;
  /** Another model is downloading or being tested: this row waits (one at a time). */
  waiting: boolean;
  focused: boolean;
  onFocus: () => void;
  onClick: () => void;
}) {
  const meter =
    m.speed !== undefined ? (
      <FitMeter speed={m.speed} />
    ) : m.downloaded ? (
      <span className="vsp-state">Not tested yet</span>
    ) : null;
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
  const tags = (
    <span className="vsp-tags">
      <ModelChip icon="speaker" text={qualityLabel(m)} />
      <ModelChip icon="gauge" text={m.needs} />
    </span>
  );
  return (
    <div className={cx('vsp-model', busy && 'is-busy')}>
      <SettingRow
        label={m.name}
        sub={busy ? undefined : tags}
        dimmed={waiting}
        focused={focused}
        onFocus={onFocus}
        onClick={onClick}
      >
        {right}
        {busy ? (
          <div className="vsp-progress">
            <span className="vsp-progress-text">
              {busy.step === 'download'
                ? `Downloading · ${Math.round(busy.pct * m.mb)} of ${size(m.mb)}`
                : 'Checking how fast it runs here'}
            </span>
            <span className="enck-plugin-bar">
              <i style={{ width: `${Math.max(2, busy.pct * 100)}%` }} />
            </span>
          </div>
        ) : null}
      </SettingRow>
      {m.error && !busy ? (
        <Notice tone="warn" className="vsp-warn">
          {m.error}
        </Notice>
      ) : null}
    </div>
  );
}

function helpFor(
  stage: VocalSplittingStage,
  key: string | undefined,
  c: {
    active: VocalSplittingModel | null;
    focusedModel: VocalSplittingModel | null;
    busyStep: 'download' | 'test' | null;
    lighter?: VocalSplittingModel;
  }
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
        m.karaoke
          ? `${qualityLabel(m)}. Splits the lead singer from the backing singers, so the music can keep the backing vocals.`
          : `${qualityLabel(m)}. Splits each song into the singer and the music.`,
        m.downloaded
          ? m.speed !== undefined
            ? `${stemFit(m.speed).word}: ${stemFit(m.speed).meaning}. You can remove it here to free ${size(m.mb)}.`
            : 'Not tested yet. Select it to check how fast it runs here.'
          : `Selecting it downloads ${size(m.mb)}, then checks how fast it runs here. You can cancel at any time.`,
        `Needs: ${m.needs === 'Any computer' ? 'runs on almost any computer' : m.needs === 'Fast computer' ? 'a reasonably fast computer' : 'a very fast computer'}.`,
        `Licence: ${m.licence}.`,
      ],
    };
  }
  switch (key) {
    case 'status':
      return {
        title: 'Paused',
        body: [
          'Splitting waits while the laptop runs on battery. Plug it in, or change Pause on battery in Performance.',
        ],
      };
    case 'model':
      return {
        title: 'Model',
        body: [
          'What splits your songs. Bigger models sound cleaner and need a faster computer.',
          c.active && c.active.speed !== undefined
            ? `${c.active.name}: ${stemFit(c.active.speed).word.toLowerCase()}, ${stemFit(c.active.speed).meaning}.`
            : 'Nothing is downloaded until you choose a model. Each one shows how good it sounds and what computer it needs.',
        ],
      };
    case 'lighter':
      return c.lighter
        ? {
            title: `Try ${c.lighter.name}`,
            body: [
              `Downloads ${c.lighter.name} (${size(c.lighter.mb)}), a lighter model that splits much faster on slow computers. It sounds a little less clean.`,
            ],
          }
        : { title: '', body: [] };
    case 'mode':
      return {
        title: 'Split automatically',
        body: [
          'Off: only songs you split yourself on Get Ready.',
          'Picked and new songs: the song you open on Get Ready, and downloads.',
          'All songs: your whole library, bit by bit.',
        ],
      };
    case 'performance':
      return {
        title: 'Performance',
        body: [
          'Whether songs are split while you sing, what splitting runs on, and how much of the computer it may use.',
        ],
      };
    case 'live':
      return {
        title: 'Split while singing',
        body: [
          'A song you pick can start right away: it’s split while it plays. It starts with the guide vocal only if the split can keep up to the end.',
          'Otherwise it plays with the original singer, all the way through.',
        ],
      };
    case 'battery':
      return {
        title: 'Pause on battery',
        body: ['While the laptop runs on battery, nothing is split. Plug it in and splitting carries on.'],
      };
    case 'run':
      return {
        title: 'Run on',
        body: [
          'Best uses whatever split songs fastest in the speed test. Only what works with the model in use is listed.',
          'Pick something else to keep, for example, the graphics card free for a game.',
        ],
      };
    case 'speed':
      return {
        title: 'Speed',
        body: [
          'Slow uses little of the computer and takes longer. Balanced uses about half. Fast uses everything it can, so other apps may slow down.',
        ],
      };
    case 'retest':
      return {
        title: 'Test speed again',
        body: ['Checks again how fast the model runs here. If a setting should change, the app suggests it.'],
      };
    case 'stems':
      return {
        title: 'Remove guide vocals',
        body: ['Deletes the guide vocals the app made. Vocal tracks that came with a song stay.'],
      };
    default:
      return {
        title: 'Vocal splitting',
        body: ['Splits each song into the singer and the music, so every song gets a guide vocal you can turn down.'],
      };
  }
}
