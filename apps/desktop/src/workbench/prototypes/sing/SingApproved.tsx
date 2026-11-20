import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import { SingView } from '../../../components/sing/SingView';
import type { ScriptedSingSource } from '../../../components/sing/singSource';
import { createSessionSource } from '../../mock/session';
import type { SingWorkbenchProps } from './scenarios';

/*
 * The Approved entry (bd-p2.30.7): the real SingView, playing createScriptedSingSource. This holder stands in
 * for the container: pause, resume, seek and restart drive the scripted song, and the other calls log what the
 * container would do. On the canvas, and with Reduce motion, the song holds still at its position, so the
 * frames stay the same on every shot. In focus mode the song plays.
 */

const log = (what: string, detail?: unknown) => console.info('[workbench sing]', what, detail ?? '');
const NO_MISSING_MICS = new Set<number>();

export function SingApproved(props: SingWorkbenchProps) {
  const { summary, song, timeline, parts, singers, laneMode, positionMs, hasVocals, showRatings } = props;
  const probeRef = useRef<HTMLSpanElement | null>(null);
  const [paused, setPaused] = useState(props.isPaused);
  const [guideVol, setGuideVol] = useState(props.guideVocalVolume);
  // The pause menu's Singers row (doc-34), held here as the container would; the setting's default is 50 %.
  const [singersVol, setSingersVol] = useState(0.5);
  const [still, setStill] = useState(false);

  const source = useMemo<ScriptedSingSource>(
    () =>
      createSessionSource(
        song,
        singers.map((s) => ({ micNumber: s.micNumber, partIndex: s.partIndex, name: s.name }))
      ),
    [song, singers]
  );

  // The canvas draws every frame with Reduce motion on, and so does the setting; either holds the song still.
  useLayoutEffect(() => {
    const inReduceMotion = probeRef.current?.closest('.enc-reduce-motion') != null;
    const osReduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    setStill(inReduceMotion || osReduce);
  }, []);

  useLayoutEffect(() => {
    source.seek(positionMs);
  }, [source, positionMs]);

  useLayoutEffect(() => {
    if (paused || still) source.hold();
    else source.play();
  }, [source, paused, still]);

  return (
    <>
      <span ref={probeRef} hidden />
      <SingView
        summary={summary}
        song={song}
        timeline={timeline}
        parts={parts}
        singers={singers}
        laneMode={laneMode}
        source={source}
        missingMics={NO_MISSING_MICS}
        videoStreamUrl={props.videoUrl}
        videoEnabled
        reduceMotion={still}
        showRatings={showRatings}
        keyShift={0}
        isPaused={paused}
        waitingForSplit={props.waitingForSplit}
        autoPauseState={null}
        countUntilMs={null}
        hasVocals={hasVocals}
        guideVocalVolume={guideVol}
        onPause={() => setPaused(true)}
        onResume={(key) => {
          log('resume', { key });
          setPaused(false);
        }}
        onSeek={(ms) => {
          log('seek', ms);
          source.seek(ms);
        }}
        onFinish={() => log('end song')}
        onRestart={() => {
          log('sing again');
          source.seek(0);
          setPaused(false);
        }}
        onQuit={() => log('quit to library')}
        onGuideVocalChange={(vol) => {
          log('guide vocal', vol);
          setGuideVol(vol);
        }}
        singersVolume={singersVol}
        onSingersVolumeChange={(vol) => {
          log('singers', vol);
          setSingersVol(vol);
        }}
      />
    </>
  );
}
