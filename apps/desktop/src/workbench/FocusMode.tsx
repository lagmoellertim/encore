import type { ReactNode } from 'react';
import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import { Panel, type PanelProps } from './Panel';

/** Keeps focus and pointer on the chrome, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

export interface FocusModeProps extends Omit<PanelProps, 'knobs'> {
  /** Chromeless (capture): the frame alone, no toggle and no overlay. */
  chromeless?: boolean;
  /** Whether the options overlay is shown over the frame. */
  overlayOpen: boolean;
  onToggleOverlay: () => void;
  /** Mode switch, pinning and status, shown at the top of the overlay. */
  toolbar?: ReactNode;
}

/**
 * One frame as large as the window allows. The options float over it in an overlay that the
 * O key or the toggle button shows and hides; neither is part of the frame.
 */
export function FocusMode({ chromeless, overlayOpen, onToggleOverlay, toolbar, ...props }: FocusModeProps) {
  const { proto, state } = props;
  const idea = proto.ideas.find((i: { id: string }) => i.id === state.idea);
  const knobs = idea?.knobs ?? [];

  return (
    <div className="wb-focus">
      <div className="wb-stage-area">
        <Frame key={`${state.screen}/${state.idea}`}>
          <FrameContent proto={proto} spec={state} />
        </Frame>
      </div>
      {chromeless ? null : (
        <>
          <button
            type="button"
            {...noFocus}
            className={overlayOpen ? 'wb-overlay-toggle on' : 'wb-overlay-toggle'}
            aria-pressed={overlayOpen}
            aria-label={overlayOpen ? 'Hide options' : 'Show options'}
            title="Show or hide options (O)"
            onClick={onToggleOverlay}
          >
            {overlayOpen ? 'Hide' : 'Options'} <kbd>O</kbd>
          </button>
          {overlayOpen ? (
            <div className="wb-overlay">
              {toolbar ? <div className="wb-overlay-bar">{toolbar}</div> : null}
              <Panel {...props} knobs={knobs} />
            </div>
          ) : null}
        </>
      )}
    </div>
  );
}
