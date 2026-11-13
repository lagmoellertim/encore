import { Frame } from './Frame';
import { FrameContent } from './FrameContent';
import { Panel, type PanelProps } from './Panel';

/** One frame as large as fits, with the panel at the right (not part of any frame). Chromeless: the frame alone. */
export function FocusMode({ chromeless, ...props }: Omit<PanelProps, 'knobs'> & { chromeless?: boolean }) {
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
      {chromeless ? null : <Panel {...props} knobs={knobs} />}
    </div>
  );
}
