import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import type { WorkbenchState } from './address';
import { frameSize, type GlobalOptions } from './globalOptions';
import type { PrototypeDef } from './registry';

export interface FocusModeProps {
  proto: PrototypeDef<any>;
  state: WorkbenchState;
  /** The global options: window shape sets the frame's size, motion reduces it. */
  globals: GlobalOptions;
}

/** One frame as large as the window allows, below the top bar. The options live in the bar's menus. */
export function FocusMode({ proto, state, globals }: FocusModeProps) {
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
          <FrameContent proto={proto} spec={state} environment={globals.environment} />
        </Frame>
      </div>
    </div>
  );
}
