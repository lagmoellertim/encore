import type { FrameSpec } from './address';
import { APPROVED_IDEA_ID, type IdeaProps, type PrototypeDef } from './registry';

/** The screen in one configuration: the Approved View, or an idea with its knob values. */
export function FrameContent({ proto, spec }: { proto: PrototypeDef<any>; spec: FrameSpec }) {
  const scenario = proto.scenarios.find((s: { id: string }) => s.id === spec.scenario) ?? proto.scenarios[0];
  if (!scenario) return null;
  if (spec.idea === APPROVED_IDEA_ID && proto.approved) {
    const Approved = proto.approved;
    return <Approved {...scenario.props} />;
  }
  const idea = proto.ideas.find((i: { id: string }) => i.id === spec.idea);
  if (!idea) return null;
  const Component = idea.component;
  return <Component {...({ ...scenario.props, knobs: spec.knobs } as IdeaProps<any>)} />;
}
