import { APPROVED_IDEA_ID, type Knob, type KnobValue, type PrototypeDef } from './registry';
import type { WorkbenchState } from './address';
import { KnobControl } from './KnobControl';
import { MenuOption, MenuSection, Segmented, TopMenu, noFocus } from './TopMenu';
import type { CanvasCommand } from './Canvas';

/** The overview's menus: Screens (show, hide and jump to a row) and Zoom. */
export interface OverviewMenusProps {
  prototypes: PrototypeDef<any>[];
  /** The ids of the screens whose rows are hidden. */
  hidden: string[];
  onToggleScreen: (screen: string) => void;
  onJump: (screen: string) => void;
  /** The zoom on screen, in percent. */
  zoom: number;
  onZoom: (command: CanvasCommand) => void;
}

export function OverviewMenus({ prototypes, hidden, onToggleScreen, onJump, zoom, onZoom }: OverviewMenusProps) {
  const shown = prototypes.length - hidden.length;
  return (
    <>
      <TopMenu id="screens" label="Screens" value={hidden.length > 0 ? `${shown} of ${prototypes.length}` : undefined} changed={hidden.length > 0}>
        {(close) => (
          <MenuSection title="Rows">
            {prototypes.map((p) => {
              const on = !hidden.includes(p.id);
              return (
                <div key={p.id} className="wb-top-row">
                  <button
                    type="button"
                    {...noFocus}
                    role="menuitemcheckbox"
                    aria-checked={on}
                    className={on ? 'wb-top-opt is-on' : 'wb-top-opt'}
                    onClick={() => onToggleScreen(p.id)}
                  >
                    <span className="wb-top-opt-main">
                      <span>{p.title}</span>
                      {on ? <span className="wb-top-check" aria-hidden="true">✓</span> : <span className="wb-top-desc">Hidden</span>}
                    </span>
                  </button>
                  <button
                    type="button"
                    {...noFocus}
                    className="wb-top-jump"
                    disabled={!on}
                    onClick={() => {
                      close();
                      onJump(p.id);
                    }}
                  >
                    Jump
                  </button>
                </div>
              );
            })}
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu id="zoom" label="Zoom" value={`${zoom}%`}>
        {(close) => (
          <MenuSection title="Zoom">
            <Segmented
              options={[
                { id: 'fit', label: 'Fit' },
                { id: '0.25', label: '25%' },
                { id: '0.5', label: '50%' },
                { id: '1', label: '100%' },
              ]}
              value=""
              onPick={(id) => {
                close();
                onZoom(id === 'fit' ? { kind: 'fit' } : { kind: 'zoom', z: Number(id) });
              }}
            />
          </MenuSection>
        )}
      </TopMenu>
    </>
  );
}

/** One frame's menus: Screen, Scenario, Idea, Knobs, and Copy link. */
export interface FrameMenusProps {
  prototypes: PrototypeDef<any>[];
  proto: PrototypeDef<any>;
  state: WorkbenchState;
  knobs: Knob[];
  onScreen: (screen: string) => void;
  onScenario: (scenario: string) => void;
  onIdea: (idea: string) => void;
  onKnob: (id: string, value: KnobValue) => void;
  onCopy: () => void;
}

export function FrameMenus({ prototypes, proto, state, knobs, onScreen, onScenario, onIdea, onKnob, onCopy }: FrameMenusProps) {
  const ideas = proto.ideas.map((i: { id: string; label: string }) => ({ id: i.id, label: i.label }));
  if (proto.approved) ideas.push({ id: APPROVED_IDEA_ID, label: 'Approved' });
  const scenario = proto.scenarios.find((s: { id: string }) => s.id === state.scenario);
  const idea = ideas.find((i) => i.id === state.idea);
  const knobChanged = knobs.some((k) => state.knobs[k.id] !== k.default);

  return (
    <>
      <TopMenu id="screen" label="Screen" value={proto.title} changed={state.screen !== prototypes[0]?.id}>
        {(close) => (
          <MenuSection title="Screen">
            {prototypes.map((p) => (
              <MenuOption
                key={p.id}
                selected={p.id === state.screen}
                onPick={() => {
                  close();
                  onScreen(p.id);
                }}
              >
                {p.title}
              </MenuOption>
            ))}
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu id="scenario" label="Scenario" value={scenario?.label ?? state.scenario} changed={state.scenario !== proto.scenarios[0]?.id}>
        {(close) => (
          <MenuSection title="Scenario">
            {proto.scenarios.map((s: { id: string; label: string }) => (
              <MenuOption
                key={s.id}
                selected={s.id === state.scenario}
                onPick={() => {
                  close();
                  onScenario(s.id);
                }}
              >
                {s.label}
              </MenuOption>
            ))}
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu id="idea" label="Idea" value={idea?.label ?? state.idea} changed={state.idea !== ideas[0]?.id}>
        {(close) => (
          <MenuSection title="Idea">
            {ideas.map((i) => (
              <MenuOption
                key={i.id}
                selected={i.id === state.idea}
                onPick={() => {
                  close();
                  onIdea(i.id);
                }}
              >
                {i.label}
              </MenuOption>
            ))}
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu id="knobs" label={`Knobs (${knobs.length})`} changed={knobChanged} disabled={knobs.length === 0} wide>
        <MenuSection title="Knobs">
          {knobs.map((knob) => (
            <div key={knob.id} className="wb-knob">
              <label>{knob.label}</label>
              <KnobControl knob={knob} value={state.knobs[knob.id]} onChange={(v) => onKnob(knob.id, v)} />
            </div>
          ))}
        </MenuSection>
      </TopMenu>
      <button type="button" {...noFocus} className="wb-top-btn" onClick={onCopy}>
        Copy link
      </button>
    </>
  );
}
