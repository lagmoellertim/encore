import { useEffect, useState, type ComponentType } from 'react';
import type { GetReadyData, VocalSplitState } from '../../../components/get-ready/GetReadyView';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';

/*
 * Vocal splitting on Get Ready (doc-37 decision 14): drives the real GetReadyView through its `vocalSplit` prop.
 * - Ready: the slider, as today.
 * - Ready soon / Original singer: hourglass pill with the time left ("13 s", "3 min") and the Start note.
 * - Almost ready: the estimate ran out before the song is ready; the pill turns into a spinner.
 *   In a live frame "Ready soon" counts down and turns into the Vocals slider at 0, keeping focus on the row.
 * - Split vocals: Split automatically is Off; A / Enter / click reports Split vocals.
 * - Off: no model, no row (as today).
 */

export type VocalState = 'Ready soon' | 'Almost ready' | 'Original singer' | 'Split vocals' | 'Ready' | 'Off';

export function GetReadyVocalSplitting({ Approved, knobs, ...data }: IdeaProps<GetReadyData> & { Approved: ComponentType<GetReadyData> }) {
  const state = knobs.state as VocalState;
  const paused = useFramePaused();
  const [seconds, setSeconds] = useState(Number(knobs.seconds));
  useEffect(() => setSeconds(Number(knobs.seconds)), [knobs.seconds, state]);
  // In a live frame "Ready in N s" counts down, and the row becomes the slider at 0.
  useEffect(() => {
    if (paused || state !== 'Ready soon') return;
    const t = setInterval(() => setSeconds((s) => Math.max(0, s - 1)), 1000);
    return () => clearInterval(t);
  }, [paused, state]);

  const ready = state === 'Ready' || (state === 'Ready soon' && seconds <= 0);
  const minutes = Math.max(1, Math.round(Number(knobs.minutes)));
  const vocalSplit: VocalSplitState | undefined = ready
    ? undefined
    : state === 'Ready soon'
      ? { state: 'waiting', readyInS: seconds }
      : state === 'Almost ready'
        ? { state: 'waiting', readyInS: 0 }
      : state === 'Original singer'
        ? { state: 'waiting', readyInS: minutes * 60 }
        : state === 'Split vocals'
          ? { state: 'not-queued' }
          : undefined;

  return <Approved {...data} hasVocalTrack={ready} vocalSplit={vocalSplit} />;
}
