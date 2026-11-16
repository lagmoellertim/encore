import { useMemo } from 'react';
import type { FrameSpec } from './address';
import type { Environment } from './globalOptions';
import { APPROVED_IDEA_ID, type IdeaProps, type PrototypeDef } from './registry';

/**
 * The scenario's props with the environment applied. `overridden` says the environment changed them, which the
 * canvas shows as the env tag. Null when the prototype has no scenario at all.
 */
export function environmentProps(
  proto: PrototypeDef<any>,
  scenarioId: string,
  env: Environment | undefined
): { props: any; overridden: boolean } | null {
  const scenario = proto.scenarios.find((s: { id: string }) => s.id === scenarioId) ?? proto.scenarios[0];
  if (!scenario) return null;
  const props = env && proto.environment ? proto.environment(scenario.props, env) : scenario.props;
  return { props, overridden: props !== scenario.props };
}

/** The screen in one configuration: the Approved View, or an idea with its knob values, under the environment. */
export function FrameContent({ proto, spec, environment }: { proto: PrototypeDef<any>; spec: FrameSpec; environment?: Environment }) {
  const resolved = useMemo(() => environmentProps(proto, spec.scenario, environment), [proto, spec.scenario, environment]);
  if (!resolved) return null;
  // Keyed by the scenario: a pin opened after the first frame changes the scenario in place, and the screens seed
  // their state (shelf, sort, favorites) from the props only on mount, so they must remount to show the new scenario.
  if (spec.idea === APPROVED_IDEA_ID && proto.approved) {
    const Approved = proto.approved;
    return <Approved key={spec.scenario} {...resolved.props} knobs={spec.knobs} />;
  }
  const idea = proto.ideas.find((i: { id: string }) => i.id === spec.idea);
  if (!idea) return null;
  const Component = idea.component;
  return <Component key={`${spec.idea}:${spec.scenario}`} {...({ ...resolved.props, knobs: spec.knobs } as IdeaProps<any>)} />;
}
