import { useLayoutEffect, useState } from 'react';
import { GetReadyView, type GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { GetReadyPart, GetReadySlot } from '../../../ipc/bindings';
import { createSource } from '../../../lib/source';
import { useMockLevel } from '../../scenarios';
import { addSlot } from '../../mock/getReady';
import type { FlowNav, FlowScreen } from '../types';
import { useFlowPrefs } from '../flowPrefs';
import { addName, setGuideVocal, setKey, setSlots, setVoiceVolume, setupFor, slotsOf, songById, type World } from '../world';

/*
 * Get Ready in the flow (bd-p2.31.5): the real GetReadyView over the world. Slots and the key are kept per song in the
 * world, so going back and in again keeps the setup. Start builds the Sing setup from the saved slots, in slot order.
 * Back follows the shell (to Library, or to search when Get Ready was opened from it).
 */

function partsFor(isDuet: boolean, p1: string | null, p2: string | null): GetReadyPart[] {
  if (!isDuet) return [{ part_index: 0, name_from_file: null, voice_label: null }];
  return [
    { part_index: 0, name_from_file: p1, voice_label: null },
    { part_index: 1, name_from_file: p2, voice_label: null },
  ];
}

function FlowGetReady({ world, nav, songId }: { world: World; nav: FlowNav; songId: string }) {
  // The View's in-flight slot moves are shown, not saved, until the move is committed.
  const [preview, setPreview] = useState<GetReadySlot[] | null>(null);
  const [previewPlaying, setPreviewPlaying] = useState(false);

  // Meters: scripted and still, so the frames stay the same on every shot.
  const levelsNow = useMockLevel(world.mics, true);
  const [levels] = useState(() => createSource<Record<number, number>>(levelsNow));
  const [voiced] = useState(() => createSource<number[]>([]));
  useLayoutEffect(() => {
    levels.set(levelsNow);
  }, [levelsNow, levels]);

  const { reduceMotion } = useFlowPrefs();
  const summary = songById(world, songId);
  if (!summary) return null;

  const saved = slotsOf(world, songId, summary.is_duet);
  const data: GetReadyData = {
    screenColor: summary.screen_color ?? '#7A3BD9',
    song: null,
    summary,
    coverUrl: summary.cover ?? null,
    parts: partsFor(summary.is_duet, summary.p1_name, summary.p2_name),
    slots: preview ?? saved,
    mics: world.mics,
    names: world.names,
    currentKey: world.getReady[songId]?.currentKey ?? 0,
    lastKey: null,
    guideVocalPct: world.guideVocalPct,
    hasVocalTrack: false,
    previewPlaying,
  };

  const commit = (next: GetReadySlot[]) => {
    setPreview(null);
    nav.updateWorld((w) => setSlots(w, songId, next));
  };

  return (
    <GetReadyView
      {...data}
      reduceMotion={reduceMotion}
      levels={levels}
      voiced={voiced}
      onBack={() => nav.back()}
      onStart={() => {
        const setup = setupFor(world, songId);
        if (setup) nav.go({ type: 'START_SINGING', setup });
      }}
      onKeyChange={(key) => nav.updateWorld((w) => setKey(w, songId, key))}
      onGuideVocalChange={(pct) => nav.updateWorld((w) => setGuideVocal(w, pct))}
      singersPct={Math.round(world.settings.settings.voice_volume * 100)}
      onSingersChange={(pct) => nav.updateWorld((w) => setVoiceVolume(w, pct / 100))}
      onTogglePreview={() => setPreviewPlaying((on) => !on)}
      onStopPreview={() => setPreviewPlaying(false)}
      onSlotsPreview={setPreview}
      onSlotsCommit={commit}
      onAddMic={(micNumber, partIndex) =>
        nav.updateWorld((w) => setSlots(w, songId, addSlot(slotsOf(w, songId, summary.is_duet), micNumber, partIndex)))
      }
      onNameUsed={(name) => nav.updateWorld((w) => addName(w, name))}
      // The flow has no toast surface yet, so a notice is logged as the workbench logs other calls.
      onNotify={(message) => console.info('[flow get-ready]', message)}
    />
  );
}

export const screen: FlowScreen = {
  route: 'get-ready',
  render: (world, nav, shell) => {
    const route = shell.route;
    if (route.screen !== 'get-ready') return null;
    return <FlowGetReady key={route.songId} world={world} nav={nav} songId={route.songId} />;
  },
};
