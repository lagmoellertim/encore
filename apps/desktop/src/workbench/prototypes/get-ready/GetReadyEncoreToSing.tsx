import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import type { GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { GetReadySlot } from '../../../ipc/bindings';
import type { LaneMode, LayoutPart, LayoutSinger } from '../../../components/sing/singLayout';
import type { SingSongSummary } from '../../../components/sing/singModel';
import { SingView } from '../../../components/sing/SingView';
import { cardColor } from '../../../design-system/encore';
import { buildSong, createSessionSource, SONG_MS, TIMELINE } from '../../mock/session';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';
import { EncoreGetReadyContainer } from './GetReadyEncore';
import { useReadyToSingFlight, type ReadyToSingPhase } from '../../../components/song-stage/useReadyToSingFlight';

/*
 * Encore, Get Ready into Sing (2026-11-14): Start on Get Ready turns the same stage into the Sing screen. Nothing
 * cuts: the grain and the song's light stay; the song card shrinks into the cover by the title in the lower left;
 * each singer's row slides and shrinks into their score pill at the top, one after the other; the lanes, the
 * overview and the lyrics rise in behind; then the count-in starts the song. Quit to library (in the pause menu)
 * comes back to Get Ready, to play it again. Canvas frames and Reduce motion switch without the flight.
 */

const log = (what: string, detail?: unknown) => console.info('[workbench encore ready→sing]', what, detail ?? '');

type Phase = ReadyToSingPhase;


interface Setup {
  slots: GetReadySlot[];
  key: number;
  vocals: number;
}

export function GetReadyEncoreToSing({ knobs, ...data }: IdeaProps<GetReadyData>) {
  const laneMode = knobs.lanes === 'split' ? 'mic' : 'part';
  const still = useFramePaused() || !!data.reduceMotion;
  const [setup, setSetup] = useState<Setup | null>(null);
  const [phase, setPhase] = useState<Phase>('ready');
  const [run, setRun] = useState(0);
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const flightRef = useRef<HTMLDivElement | null>(null);
  const songColor = data.summary ? cardColor(data.summary) : '#F4EFE6';

  const start = (next: Setup) => {
    log('start', next);
    setSetup(next);
    setRun((r) => r + 1);
    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    setPhase(still || reduce ? 'sing' : 'flying');
  };

  useReadyToSingFlight(phase, wrapRef, flightRef, () => setPhase('sing'));

  return (
    <div ref={wrapRef} className="encrs" data-phase={phase} style={{ '--song': songColor } as CSSProperties}>
      <div className="encrs-gr" aria-hidden={phase === 'sing' || undefined}>
        <EncoreGetReadyContainer data={data} active={phase === 'ready'} onStart={start} />
      </div>
      {setup && phase !== 'ready' ? (
        <div className="encrs-sing">
          <SingFromSetup
            key={run}
            data={data}
            setup={setup}
            playing={phase === 'sing' && !still}
            laneMode={laneMode}
            still={still}
            onQuit={() => {
              log('quit to library: back to Get Ready');
              setPhase('ready');
              setSetup(null);
            }}
          />
        </div>
      ) : null}
      <div ref={flightRef} className="enc encrs-flight" aria-hidden="true" />
    </div>
  );
}

/** The Sing screen for the setup Get Ready started with: its singers, parts, key and guide vocal. */
function SingFromSetup({
  data,
  setup,
  playing,
  laneMode,
  still,
  onQuit,
}: {
  data: GetReadyData;
  setup: Setup;
  playing: boolean;
  laneMode: LaneMode;
  still: boolean;
  onQuit: () => void;
}) {
  const [paused, setPaused] = useState(false);
  const [guideVol, setGuideVol] = useState(setup.vocals / 100);
  const [singersVol, setSingersVol] = useState(0.5);

  const summary: SingSongSummary = {
    title: data.summary?.title ?? 'Unknown song',
    artist: data.summary?.artist ?? '',
    cover: data.coverUrl,
    duration_ms: SONG_MS,
  };
  const parts = useMemo<LayoutPart[]>(
    () => data.parts.map((p, i) => ({ index: i, name: p.name_from_file ?? `Part ${String.fromCharCode(65 + i)}` })),
    [data.parts]
  );
  const song = useMemo(() => buildSong(Math.max(1, Math.min(2, parts.length))), [parts.length]);
  const singers = useMemo<LayoutSinger[]>(
    () =>
      setup.slots.map((s) => ({
        micNumber: s.mic_number,
        partIndex: s.part_index,
        name: s.singer ?? 'Guest',
        color: data.mics.find((m) => m.number === s.mic_number)?.color,
      })),
    [setup.slots, data.mics]
  );
  const source = useMemo(
    () => createSessionSource(song, singers.map((s) => ({ micNumber: s.micNumber, partIndex: s.partIndex, name: s.name }))),
    [song, singers]
  );

  useLayoutEffect(() => {
    source.seek(0);
  }, [source]);
  useLayoutEffect(() => {
    if (playing && !paused) source.play();
    else source.hold();
  }, [source, playing, paused]);

  return (
    <SingView
      summary={summary}
      song={song}
      timeline={TIMELINE}
      parts={parts}
      singers={singers}
      laneMode={laneMode}
      source={source}
      missingMics={new Set()}
      videoStreamUrl="/__workbench/videos/wide.mp4"
      videoEnabled
      reduceMotion={still}
      still={still}
      showRatings
      keyShift={setup.key}
      isPaused={paused}
      autoPauseState={null}
      countUntilMs={playing ? 3000 : null}
      hasVocals={data.hasVocalTrack}
      guideVocalVolume={guideVol}
      singersVolume={singersVol}
      onPause={() => setPaused(true)}
      onResume={() => setPaused(false)}
      onSeek={(ms) => source.seek(ms)}
      onFinish={() => log('end song')}
      onRestart={() => {
        source.seek(0);
        setPaused(false);
      }}
      onQuit={onQuit}
      onGuideVocalChange={setGuideVol}
      onSingersVolumeChange={setSingersVol}
    />
  );
}
