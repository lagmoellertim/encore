import { useLayoutEffect, useState } from 'react';
import { registerPrototype } from '../../registry';
import { GetReadyView, type GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { Difficulty, GetReadySlot } from '../../../ipc/bindings';
import { createSource } from '../../../lib/source';
import { useMockLevel } from '../../scenarios';
import { GET_READY_SCENARIOS } from './scenarios';

/*
 * Get Ready (bd-p2.30.4): the View is the screen's Approved entry. This holder stands in for the container:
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

function GetReadyApproved(data: GetReadyData) {
  const [live, setLive] = useState<Live | null>(null);
  // A new scenario starts from its own data, so the state of the last one does not carry over.
  const state = live && live.base === data ? live : fresh(data);
  const current = (prev: Live | null) => (prev && prev.base === data ? prev : fresh(data));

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
      onAddMic={(micNumber, partIndex) =>
        setLive((p) => {
          const c = current(p);
          const added: GetReadySlot = { mic_number: micNumber, part_index: partIndex, singer: null, difficulty: 'normal' as Difficulty };
          return { ...c, slots: [...c.slots, added].sort((a, b) => a.mic_number - b.mic_number) };
        })
      }
      onNameUsed={(name) => log('name used', name)}
      onNotify={(message) => log('toast', message)}
    />
  );
}

registerPrototype<GetReadyData>({
  id: 'get-ready',
  title: 'Get Ready',
  flowOrder: 2,
  scenarios: GET_READY_SCENARIOS,
  ideas: [],
  approved: GetReadyApproved,
});
