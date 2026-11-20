import { useLayoutEffect, useState } from 'react';
import { registerPrototype } from '../../registry';
import { GetReadyView, type GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { GetReadySlot } from '../../../ipc/bindings';
import { createSource } from '../../../lib/source';
import { useMockLevel } from '../../scenarios';
import { addSlot } from '../../mock/getReady';
import { LONG_NAME, micsWith } from '../../environment';
import { GET_READY_SCENARIOS } from './scenarios';
import { GetReadyEncoreToSing } from './GetReadyEncoreToSing';
import { GetReadyVocalSplitting } from './VocalSplitting';
import type { IdeaProps } from '../../registry';

/*
 * Get Ready (bd-p2.30.4): the View is the screen's Approved entry. Encore (2026-11-14) is the new UI concept's Get
 * Ready (GetReadyEncore.tsx). For Approved, this holder stands in for the container:
 * moving a slot, removing one and picking a singer update the scenario's state, so the result shows. The
 * other callbacks log the call, or update the state where the screen would stay on this screen.
 */

interface Live {
  base: GetReadyData;
  slots: GetReadySlot[];
  currentKey: number;
  guideVocalPct: number;
  previewPlaying: boolean;
}

const log = (what: string, detail?: unknown) => console.info('[workbench get-ready]', what, detail ?? '');

function fresh(data: GetReadyData): Live {
  return {
    base: data,
    slots: data.slots,
    currentKey: data.currentKey,
    guideVocalPct: data.guideVocalPct,
    previewPlaying: data.previewPlaying,
  };
}

function sameScenario(a: GetReadyData, b: GetReadyData): boolean {
  return a.summary === b.summary && a.slots === b.slots && a.mics === b.mics;
}

function GetReadyApproved(data: GetReadyData & { onSplitVocals?: () => void }) {
  const [live, setLive] = useState<Live | null>(null);
  // The card's Singers row (doc-34), held here as the container would; the setting's default is 50 %.
  const [singersPct, setSingersPct] = useState(50);
  // A new scenario starts from its own data, so the state of the last one does not carry over.
  const state = live && sameScenario(live.base, data) ? live : fresh(data);
  const current = (prev: Live | null) => (prev && sameScenario(prev.base, data) ? prev : fresh(data));

  // Meters: scripted, held still so the frames stay the same on every shot.
  const levelsNow = useMockLevel(data.mics, true);
  const [levels] = useState(() => createSource<Record<number, number>>(levelsNow));
  const [voiced] = useState(() => createSource<number[]>([]));
  useLayoutEffect(() => {
    levels.set(levelsNow);
  }, [levelsNow, levels]);

  const setSlots = (next: GetReadySlot[]) => setLive((p) => ({ ...current(p), slots: next }));

  return (
    <GetReadyView
      {...data}
      slots={state.slots}
      currentKey={state.currentKey}
      guideVocalPct={state.guideVocalPct}
      previewPlaying={state.previewPlaying}
      levels={levels}
      voiced={voiced}
      onBack={() => log('back')}
      onStart={() => log('start', state.slots)}
      onKeyChange={(key) => setLive((p) => ({ ...current(p), currentKey: key }))}
      onGuideVocalChange={(pct) => setLive((p) => ({ ...current(p), guideVocalPct: pct }))}
      onTogglePreview={() => setLive((p) => ({ ...current(p), previewPlaying: !current(p).previewPlaying }))}
      onStopPreview={() => setLive((p) => (current(p).previewPlaying ? { ...current(p), previewPlaying: false } : current(p)))}
      onSlotsPreview={setSlots}
      onSlotsCommit={(next) => {
        setSlots(next);
        log('save slots', next);
      }}
      onAddMic={(micNumber, partIndex) => setLive((p) => ({ ...current(p), slots: addSlot(current(p).slots, micNumber, partIndex) }))}
      onNameUsed={(name) => log('name used', name)}
      onNotify={(message) => log('toast', message)}
      singersPct={singersPct}
      onSingersChange={(pct) => {
        log('singers', pct);
        setSingersPct(pct);
      }}
      onSplitVocals={() => {
        log('split vocals');
        data.onSplitVocals?.();
      }}
    />
  );
}

/** Vocal splitting (exploration, 2026-11-17): the Vocals row while the song is being split. */
const VocalSplittingIdea = (p: IdeaProps<GetReadyData>) => <GetReadyVocalSplitting {...p} Approved={GetReadyApproved} />;

registerPrototype<GetReadyData>({
  id: 'get-ready',
  title: 'Get Ready',
  flowOrder: 2,
  scenarios: GET_READY_SCENARIOS,
  ideas: [
    {
      id: 'encore-to-sing',
      label: 'Encore, into Sing',
      component: GetReadyEncoreToSing,
      knobs: [{ id: 'lanes', label: 'Sing lanes', kind: 'select', options: ['combined', 'split'], default: 'combined' }],
    },
    {
      id: 'vocal-splitting',
      label: 'Vocal splitting',
      component: VocalSplittingIdea,
      knobs: [
        { id: 'state', label: 'Vocals', kind: 'select', options: ['Ready soon', 'Almost ready', 'Original singer', 'Split vocals', 'Ready', 'Off'], default: 'Ready soon' },
        { id: 'seconds', label: 'Ready in (s)', kind: 'number', min: 1, max: 30, step: 1, default: 15 },
        { id: 'minutes', label: 'Split in (min)', kind: 'number', min: 1, max: 30, step: 1, default: 3 },
      ],
    },
  ],
  approved: GetReadyApproved,
  environment: (props, env) => {
    const mics = micsWith(props.mics, env);
    if (mics === props.mics && !env.long) return props;
    // A mic keeps its slot; a new mic gets one in part order, named from the picker's list.
    const slots = mics.map((m, i) =>
      props.slots.find((s) => s.mic_number === m.number) ?? {
        mic_number: m.number,
        part_index: i % Math.max(1, props.parts.length),
        singer: props.names[i % Math.max(1, props.names.length)] ?? null,
        difficulty: 'normal' as const,
      }
    );
    if (env.long && slots[0]) slots[0] = { ...slots[0], singer: LONG_NAME };
    return { ...props, mics, slots };
  },
});
