import { useState } from 'react';
import type { GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { GetReadySlot } from '../../../ipc/bindings';
import { GetReadyView } from '../../../components/get-ready/GetReadyView';
import type { ScreenSlots } from '../../../design-system/encore';
import { withName } from '../../mock/getReady';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';

/*
 * Encore (2026-11-14): the Encore Get Ready View fed by the Get Ready scenarios (song, parts, slots, mics, names),
 * holding the state the app's container would: slots, key, guide vocal, preview and the name list. Calls that leave the screen
 * are logged.
 */

const log = (what: string, detail?: unknown) => console.info('[workbench encore get-ready]', what, detail ?? '');

export function GetReadyEncore({ knobs, ...data }: IdeaProps<GetReadyData>) {
  return <EncoreGetReadyContainer data={data} />;
}

/**
 * The Encore Get Ready with its state. `onBack` replaces the logged Back (the Encore song screen returns to the
 * Library); `frame` draws it into the song screen's frame.
 */
export function EncoreGetReadyContainer({
  data,
  active,
  onBack,
  frame,
  onStart,
}: {
  data: GetReadyData;
  /** Replaces the logged Start (the Encore transition into Sing), with the setup as it is now. */
  onStart?: (setup: { slots: GetReadySlot[]; key: number; vocals: number }) => void;
  active?: boolean;
  onBack?: () => void;
  frame?: ScreenSlots;
}) {
  const paused = useFramePaused();
  const [slots, setSlots] = useState<GetReadySlot[]>(data.slots);
  const [key, setKey] = useState(data.currentKey);
  const [vocals, setVocals] = useState(data.guideVocalPct);
  const [singersPct, setSingersPct] = useState(50);
  const [preview, setPreview] = useState(data.previewPlaying);
  const [names, setNames] = useState(data.names);

  return (
    <GetReadyView
      screenColor={data.screenColor}
      song={data.song}
      lastKey={data.lastKey}
      summary={data.summary}
      coverUrl={data.coverUrl}
      parts={data.parts}
      slots={slots}
      mics={data.mics}
      names={names}
      currentKey={key}
      guideVocalPct={vocals}
      singersPct={singersPct}
      hasVocalTrack={data.hasVocalTrack}
      previewPlaying={preview}
      still={paused || !!data.reduceMotion}
      active={active}
      frame={frame}
      onBack={() => (onBack ? onBack() : log('back'))}
      onStart={() => (onStart ? onStart({ slots, key, vocals }) : log('start', slots))}
      onKeyChange={setKey}
      onGuideVocalChange={setVocals}
      onSingersChange={setSingersPct}
      onTogglePreview={() => setPreview((p) => !p)}
      onSlotsPreview={setSlots}
      onSlotsCommit={(next) => {
        setSlots(next);
        log('save slots', next);
      }}
      onNameUsed={(name) => setNames((n) => withName(n, name))}
    />
  );
}
