import { useEffect, useMemo, useRef, useState } from 'react';
import { SingView } from '../../../components/sing/SingView';
import type { SingSong } from '../../../components/sing/singModel';
import type { LayoutPart, LayoutSinger } from '../../../components/sing/singLayout';
import type { SingSetup } from '../../../shell/types';
import { createSessionSource, scoresOf, SONG_MS, TIMELINE } from '../../mock/session';
import type { FlowNav, FlowScreen } from '../types';
import { resultsFor, setGuideVocal, setLibrary, setVoiceVolume, type World } from '../world';
import type { ScriptedSingSource } from '../../../components/sing/singSource';
import { useFlowPrefs } from '../flowPrefs';

/*
 * Sing in the flow (bd-p2.31.5): the real SingView on the scripted source, built from the setup's singers. Pause,
 * resume, seek, restart and quit work. Reaching the end, or End song in the pause menu, dispatches FINISH_SINGING with
 * each mic's score. The flow's Speed runs the song faster (1x, 4x or 16x) so one can be finished quickly.
 */

/** How often the speed runner moves the song on, in real milliseconds. */
const SPEED_TICK_MS = 50;
const END_CHECK_MS = 100;

function layoutOf(setup: SingSetup): { singers: LayoutSinger[]; parts: LayoutPart[] } {
  const singers = setup.singers.map((s) => ({
    micNumber: Number(s.mic.id.replace(/\D/g, '')),
    partIndex: Math.max(0, s.trackNumber - 1),
    name: s.player.name,
    color: s.player.color ?? 'cyan',
  }));
  const song = setup.song as unknown as SingSong;
  const parts = song.parts.map((p, index) => ({ index, name: p.name }));
  return { singers, parts };
}

function FlowSing({ world, nav, setup }: { world: World; nav: FlowNav; setup: SingSetup }) {
  const { reduceMotion } = useFlowPrefs();
  const song = setup.song as unknown as SingSong;
  const { singers, parts } = useMemo(() => layoutOf(setup), [setup]);
  const source = useMemo<ScriptedSingSource>(
    () => createSessionSource(song, singers.map((s) => ({ micNumber: s.micNumber, partIndex: s.partIndex, name: s.name }))),
    [song, singers]
  );

  const [paused, setPaused] = useState(false);
  const finished = useRef(false);

  // Plays while the screen is up and not paused; holds the song on pause and on leaving.
  useEffect(() => {
    if (paused) source.hold();
    else source.play();
    return () => source.hold();
  }, [source, paused]);

  const finish = () => {
    if (finished.current) return;
    finished.current = true;
    const scores = scoresOf(source);
    nav.go({ type: 'FINISH_SINGING', data: resultsFor(setup, scores) });
  };

  // The speed runner: at 4x or 16x the song moves on by the extra amount each tick.
  useEffect(() => {
    if (paused || world.speed === 1) return;
    const id = setInterval(() => {
      const at = source.clock.now();
      if (at < SONG_MS) source.seek(at + SPEED_TICK_MS * (world.speed - 1));
    }, SPEED_TICK_MS);
    return () => clearInterval(id);
  }, [source, paused, world.speed]);

  // The end of the song finishes it.
  useEffect(() => {
    const id = setInterval(() => {
      if (source.clock.now() >= SONG_MS - 50) finish();
    }, END_CHECK_MS);
    return () => clearInterval(id);
  }, [source, setup, nav]);

  return (
    <SingView
      summary={setup.summary}
      song={song}
      timeline={TIMELINE}
      parts={parts}
      singers={singers}
      laneMode={world.settings.settings.lane_mode}
      source={source}
      missingMics={new Set<number>()}
      videoStreamUrl={null}
      videoEnabled={false}
      reduceMotion={reduceMotion}
      showRatings
      keyShift={0}
      isPaused={paused}
      autoPauseState={null}
      countUntilMs={null}
      hasVocals={false}
      guideVocalVolume={world.guideVocalPct / 100}
      singersVolume={world.settings.settings.voice_volume}
      onPause={() => setPaused(true)}
      onResume={() => setPaused(false)}
      onSeek={(ms) => source.seek(ms)}
      onFinish={finish}
      onRestart={() => {
        source.seek(0);
        setPaused(false);
      }}
      onQuit={() => {
        finished.current = true;
        nav.updateWorld((w) => setLibrary(w, { focusSongId: setup.songId }));
        nav.go({ type: 'EXIT_SINGING' });
      }}
      onGuideVocalChange={(vol) => nav.updateWorld((w) => setGuideVocal(w, vol * 100))}
      onSingersVolumeChange={(vol) => nav.updateWorld((w) => setVoiceVolume(w, vol))}
    />
  );
}

/** A key per setup object, so each sing starts a fresh session, even for the same song. */
const setupKeys = new WeakMap<object, number>();
let nextSetupKey = 0;
function keyOf(setup: SingSetup): number {
  let key = setupKeys.get(setup);
  if (key === undefined) {
    key = ++nextSetupKey;
    setupKeys.set(setup, key);
  }
  return key;
}

export const screen: FlowScreen = {
  route: 'sing',
  render: (world, nav, shell) => {
    const route = shell.route;
    if (route.screen !== 'sing') return null;
    return <FlowSing key={keyOf(route.setup)} world={world} nav={nav} setup={route.setup} />;
  },
};
