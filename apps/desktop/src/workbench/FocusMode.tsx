import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import type { WorkbenchState } from './address';
import { frameSize, type GlobalOptions } from './globalOptions';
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
  /** The global options: window shape sets the frame's size, motion reduces it. */
  globals: GlobalOptions;
}

/** One frame as large as the window allows. The options live in the dock, which the workbench draws beside it. */
export function FocusMode({ proto, state, chromeless, onOverview, globals }: FocusModeProps) {
  const size = frameSize(globals.window);
  return (
    <div className="wb-focus">
      <div className="wb-stage-area">
        <Frame
          key={`${state.screen}/${state.idea}`}
          width={size.width}
          height={size.height}
          reduceMotion={globals.motion === 'reduced'}
        >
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
