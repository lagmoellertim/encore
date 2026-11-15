import { useCallback, useState, type ReactNode } from 'react';
import { cx, type ScreenSlots } from '../../design-system/encore';
import './song-stage.css';

/*
 * The song stage (Encore, 2026-11-14): Library and Get Ready as one screen. The frame stays put: one grain
 * background, the top band, the hint bar band. What changes is drawn into it by the two screens (see slots.tsx):
 *
 * - The card is one container that glides from the right (Library) to the left (Get Ready). Inside it both real
 *   cards sit stacked, live; the leaving one fades out as the arriving one fades in. Cover and title are the same in
 *   both, so it reads as one card whose lower half changes.
 * - The content drifts and fades: the covers out to the left, the singers in from the right, a short way only.
 * - The top line and the hints crossfade in place.
 *
 * Reduce motion and canvas frames (`still`) switch without moving.
 */

export type SongScreenStage = 'library' | 'get-ready';

type SpotName = 'top' | 'body' | 'card' | 'hints';
type Spots = Partial<Record<`${'lib' | 'gr'}-${SpotName}`, HTMLElement>>;

export function SongStage({
  stage,
  still,
  children,
}: {
  stage: SongScreenStage;
  still?: boolean;
  /** The two screens, drawn into the frame's spots for each. */
  children: (frame: { library: ScreenSlots; getReady: ScreenSlots }) => ReactNode;
}) {
  const [spots, setSpots] = useState<Spots>({});
  const spot = useCallback(
    (name: keyof Spots) => (el: HTMLElement | null) => {
      if (el) setSpots((s) => (s[name] === el ? s : { ...s, [name]: el }));
    },
    []
  );
  const all = (side: 'lib' | 'gr'): ScreenSlots | null => {
    const top = spots[`${side}-top`];
    const body = spots[`${side}-body`];
    const card = spots[`${side}-card`];
    const hints = spots[`${side}-hints`];
    return top && body && card && hints ? { top, body, card, hints } : null;
  };
  const library = all('lib');
  const getReady = all('gr');

  return (
    <div
      className={cx('enc encf', still && 'is-still')}
      data-stage={stage}
    >
      <div className="encf-top">
        <div ref={spot('lib-top')} className="encf-layer is-lib" />
        <div ref={spot('gr-top')} className="encf-layer is-gr" />
      </div>
      <div className="encf-main">
        <div ref={spot('lib-body')} className="encf-body is-lib" />
        <div ref={spot('gr-body')} className="encf-body is-gr" />
        <div className="encf-card">
          <div ref={spot('lib-card')} className="encf-face is-lib" />
          <div ref={spot('gr-card')} className="encf-face is-gr" />
        </div>
      </div>
      <div className="encf-hints">
        <div ref={spot('lib-hints')} className="encf-layer is-lib" />
        <div ref={spot('gr-hints')} className="encf-layer is-gr" />
      </div>
      {library && getReady ? children({ library, getReady }) : null}
    </div>
  );
}
