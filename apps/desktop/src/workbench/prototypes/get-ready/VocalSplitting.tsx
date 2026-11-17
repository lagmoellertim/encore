import { useEffect, useLayoutEffect, useRef, useState, type ComponentType } from 'react';
import { createPortal } from 'react-dom';
import type { GetReadyData } from '../../../components/get-ready/GetReadyView';
import { HourglassIcon, SplitIcon } from '../vocal-splitting/icons';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';
import './vocal-splitting.css';

/*
 * Vocal splitting on Get Ready (exploration, 2026-11-17; plan after bd-p3.13, doc-36). The card's Vocals row says,
 * before Start, what the song will play with, because a song plays the way it starts (nothing switches mid-song):
 * - Ready: the slider, as today.
 * - Ready soon / Original singer: an hourglass pill with the time left ("6 s", "3 min"). Next to Start a note says "Starts with the original singer" until it's ready. With
 *   Split while singing on, "ready" means the split can stay ahead to the end, not that it's finished.
 * - Split vocals: Split automatically is Off; A on the row starts it.
 * - Off: no model, no row (as today).
 * Drawn by putting a row into the real View's card (a portal), so the View stays untouched while this is explored.
 * The row keeps the card's own label, "Vocals" ("Guide vocal" wraps in the card's narrow label column), and its value
 * stays on one line like Key and Singers.
 */

export type VocalState = 'Ready soon' | 'Original singer' | 'Split vocals' | 'Ready' | 'Off';

export function GetReadyVocalSplitting({ Approved, knobs, ...data }: IdeaProps<GetReadyData> & { Approved: ComponentType<GetReadyData> }) {
  const state = knobs.state as VocalState;
  const paused = useFramePaused();
  const [seconds, setSeconds] = useState(Number(knobs.seconds));
  useEffect(() => setSeconds(Number(knobs.seconds)), [knobs.seconds, state]);
  // In a single frame "Ready in N s" counts down, and the row becomes the slider at 0.
  useEffect(() => {
    if (paused || state !== 'Ready soon') return;
    const t = setInterval(() => setSeconds((s) => Math.max(0, s - 1)), 1000);
    return () => clearInterval(t);
  }, [paused, state]);

  const ready = state === 'Ready' || (state === 'Ready soon' && seconds <= 0);
  const showRow = !ready && state !== 'Off';
  const host = useRef<HTMLDivElement>(null);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  // One slot right after the card's Key row, made when the row is needed and removed when it isn't.
  useLayoutEffect(() => {
    const adjust = host.current?.querySelector<HTMLElement>('.encg-adjust');
    if (!adjust || !showRow) {
      setSlot(null);
      return;
    }
    const el = document.createElement('div');
    el.className = 'vsg-slot';
    adjust.insertBefore(el, adjust.children[1] ?? null);
    setSlot(el);
    return () => el.remove();
  }, [showRow]);

  // While the guide vocal isn't ready, the consequence is said where the decision is made: next to Start.
  const notReady = state === 'Ready soon' || state === 'Original singer';
  const showNote = notReady && !ready;
  const [noteSlot, setNoteSlot] = useState<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const start = host.current?.querySelector<HTMLElement>('.encg-start');
    if (!start || !showNote) {
      setNoteSlot(null);
      return;
    }
    const el = document.createElement('span');
    el.className = 'vsg-start-note';
    start.parentElement!.insertBefore(el, start);
    setNoteSlot(el);
    return () => el.remove();
  }, [showNote]);

  const minutes = Math.max(1, Math.round(Number(knobs.minutes)));
  const label = state === 'Ready soon' ? `${seconds} s` : `${minutes} min`;
  return (
    <div ref={host} style={{ display: 'contents' }}>
      <Approved {...data} hasVocalTrack={ready} guideVocalPct={ready ? data.guideVocalPct : 0} />
      {slot
        ? createPortal(
            <div className="encg-setting vsg-row" aria-live="polite">
              <span className="encg-setting-label">Vocals</span>
              {notReady ? (
                // An hourglass and how long is left, in one pill: the split still takes a while.
                <span className="vsg-pill" role="timer" aria-label={`Vocals ready in ${label}`}>
                  <HourglassIcon size={20} />
                  {label}
                </span>
              ) : (
                <span className="vsg-text vsg-action">
                  <SplitIcon size={20} /> Split vocals
                </span>
              )}
            </div>,
            slot
          )
        : null}
      {noteSlot ? createPortal(<>Starts with the original singer</>, noteSlot) : null}
    </div>
  );
}
