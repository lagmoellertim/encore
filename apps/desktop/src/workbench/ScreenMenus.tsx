import { APPROVED_IDEA_ID, type Knob, type KnobValue, type PrototypeDef } from './registry';
import type { WorkbenchState } from './address';
import { KnobControl } from './KnobControl';
import { MenuOption, MenuSection, Segmented, TopMenu, noFocus } from './TopMenu';
import type { CanvasCommand, NewFrame } from './Canvas';
import { itemFromPin, type PinsFile } from './pins';

/** The overview's menus: Add (a screen or a pin as a new frame on the page), Undo and Zoom. */
export interface OverviewMenusProps {
  prototypes: PrototypeDef<any>[];
  pins: PinsFile;
  onAdd: (frame: NewFrame) => void;
  canUndo: boolean;
  onUndo: () => void;
  /** The zoom on screen, in percent. */
  zoom: number;
  onZoom: (command: CanvasCommand) => void;
}

export function OverviewMenus({ prototypes, pins, onAdd, canUndo, onUndo, zoom, onZoom }: OverviewMenusProps) {
  const pinned = prototypes.filter((p) => (pins[p.id]?.length ?? 0) > 0);
  return (
    <>
      <TopMenu id="add" label="Add frame">
        {(close) => (
          <>
            <MenuSection title="Screen">
              {prototypes.map((p) => (
                <MenuOption
                  key={p.id}
                  selected={false}
                  onPick={() => {
                    close();
                    const item = itemFromPin(p, undefined, 0, 0, '');
                    onAdd({ screen: p.id, spec: item.spec, name: item.name });
                  }}
                >
                  {p.title}
                </MenuOption>
              ))}
            </MenuSection>
            {pinned.map((p) => (
              <MenuSection key={p.id} title={`${p.title} pins`}>
                {pins[p.id].map((pin) => (
                  <MenuOption
                    key={pin.id}
                    selected={false}
                    onPick={() => {
                      close();
                      const item = itemFromPin(p, pin, 0, 0, '');
                      onAdd({ screen: p.id, spec: item.spec, name: item.name, stillId: item.stillId });
                    }}
                  >
                    {pin.label || pin.id}
                  </MenuOption>
                ))}
              </MenuSection>
            ))}
          </>
        )}
      </TopMenu>
      <button type="button" {...noFocus} className="wb-top-btn" disabled={!canUndo} onClick={onUndo} title="Undo (⌘Z)">
        Undo
      </button>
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
