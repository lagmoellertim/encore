import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import type { WorkbenchState } from './address';
import type { PrototypeDef } from './registry';

/** Keeps focus and pointer on the chrome, so the arrow keys and the pad keep driving the frame. */
const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

export interface FocusModeProps {
  proto: PrototypeDef<any>;
  state: WorkbenchState;
  /** Chromeless (capture): the frame alone, no Overview button. */
  chromeless?: boolean;
  /** Leaves the frame for the overview. */
  onOverview: () => void;
}

/** One frame as large as the window allows. The options live in the dock, which the workbench draws beside it. */
export function FocusMode({ proto, state, chromeless, onOverview }: FocusModeProps) {
  return (
    <div className="wb-focus">
      <div className="wb-stage-area">
        <Frame key={`${state.screen}/${state.idea}`}>
          <FrameContent proto={proto} spec={state} />
        </Frame>
      </div>
      {chromeless ? null : (
        <button type="button" {...noFocus} className="wb-overview" title="Back to the overview" onClick={onOverview}>
          ← Overview
        </button>
      )}
    </div>
  );
}
