import { Frame } from './Frame';
import { Panel, type PanelProps } from './Panel';
import { APPROVED_IDEA_ID, type IdeaProps } from './registry';

/** One frame as large as fits, with the panel at the right (not part of any frame). */
export function FocusMode(props: Omit<PanelProps, 'knobs'>) {
  const { proto, state } = props;
  const scenario = proto.scenarios.find((s: { id: string }) => s.id === state.scenario) ?? proto.scenarios[0];
  const idea = proto.ideas.find((i: { id: string }) => i.id === state.idea);
  const Approved = state.idea === APPROVED_IDEA_ID ? proto.approved : undefined;
  const Component = idea?.component;
  const knobs = idea?.knobs ?? [];

  return (
    <div className="wb-focus">
      <div className="wb-stage-area">
        {scenario ? (
          <Frame key={`${state.screen}/${state.idea}`}>
            {Approved ? (
              <Approved {...scenario.props} />
            ) : Component ? (
              <Component {...({ ...scenario.props, knobs: state.knobs } as IdeaProps<any>)} />
            ) : null}
          </Frame>
        ) : null}
      </div>
      <Panel {...props} knobs={knobs} />
    </div>
  );
}
