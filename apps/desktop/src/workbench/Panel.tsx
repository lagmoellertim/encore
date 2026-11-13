import { useRef, type ReactNode } from 'react';
import { APPROVED_IDEA_ID, type Knob, type KnobValue, type PrototypeDef } from './registry';
import type { WorkbenchState } from './address';

/*
 * The panel is mouse-only. Its controls never take keyboard focus (mousedown is cancelled, tabIndex is -1),
 * so arrow keys, Enter and the pad keep driving the frame after a click here.
 */

const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="wb-section">
      <h2>{title}</h2>
      {children}
    </section>
  );
}

function Choices({
  items,
  value,
  onPick,
}: {
  items: { id: string; label: string }[];
  value: string;
  onPick: (id: string) => void;
}) {
  return (
    <div className="wb-choices">
      {items.map((item) => (
        <button
          key={item.id}
          type="button"
          {...noFocus}
          className={item.id === value ? 'on' : undefined}
          aria-pressed={item.id === value}
          onClick={() => onPick(item.id)}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}

function KnobControl({ knob, value, onChange }: { knob: Knob; value: KnobValue; onChange: (v: KnobValue) => void }) {
  const textRef = useRef<HTMLInputElement | null>(null);
  switch (knob.kind) {
    case 'number': {
      const step = knob.step ?? 1;
      const n = Number(value);
      const set = (v: number) => onChange(Math.min(knob.max, Math.max(knob.min, Math.round(v / step) * step)));
      return (
        <div className="wb-number">
          <button type="button" {...noFocus} aria-label={`${knob.label} down`} onClick={() => set(n - step)}>
            −
          </button>
          <input
            type="range"
            tabIndex={-1}
            aria-label={knob.label}
            min={knob.min}
            max={knob.max}
            step={step}
            value={n}
            onChange={(e) => onChange(Number(e.target.value))}
            onPointerUp={(e) => e.currentTarget.blur()}
          />
          <button type="button" {...noFocus} aria-label={`${knob.label} up`} onClick={() => set(n + step)}>
            +
          </button>
          <output>{n}</output>
        </div>
      );
    }
    case 'select':
      return (
        <Choices
          items={knob.options.map((o) => ({ id: o, label: o }))}
          value={String(value)}
          onPick={onChange}
        />
      );
    case 'toggle':
      return (
        <button
          type="button"
          {...noFocus}
          className={value ? 'wb-toggle on' : 'wb-toggle'}
          role="switch"
          aria-checked={!!value}
          aria-label={knob.label}
          onClick={() => onChange(!value)}
        >
          {value ? 'On' : 'Off'}
        </button>
      );
    case 'text':
      return (
        <input
          ref={textRef}
          type="text"
          className="wb-text"
          aria-label={knob.label}
          value={String(value)}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={(e) => {
            // Typing here is not input for the frame: keep keys away from the InputRouter.
            e.nativeEvent.stopPropagation();
            if (e.key === 'Enter' || e.key === 'Escape') textRef.current?.blur();
          }}
        />
      );
  }
}

export interface PanelProps {
  prototypes: PrototypeDef<any>[];
  proto: PrototypeDef<any>;
  state: WorkbenchState;
  knobs: Knob[];
  onScreen: (screen: string) => void;
  onScenario: (scenario: string) => void;
  onIdea: (idea: string) => void;
  onKnob: (id: string, value: KnobValue) => void;
}

export function Panel({ prototypes, proto, state, knobs, onScreen, onScenario, onIdea, onKnob }: PanelProps) {
  const ideas = proto.ideas.map((i: { id: string; label: string }) => ({ id: i.id, label: i.label }));
  if (proto.approved) ideas.push({ id: APPROVED_IDEA_ID, label: 'Approved' });
  return (
    <aside className="wb-panel" aria-label="Workbench panel">
      <Section title="Screen">
        <Choices
          items={prototypes.map((p) => ({ id: p.id, label: p.title }))}
          value={state.screen}
          onPick={onScreen}
        />
      </Section>
      <Section title="Scenario">
        <Choices items={proto.scenarios} value={state.scenario} onPick={onScenario} />
      </Section>
      <Section title="Idea">
        <Choices items={ideas} value={state.idea} onPick={onIdea} />
      </Section>
      {knobs.length > 0 ? (
        <Section title="Knobs">
          {knobs.map((knob) => (
            <div key={knob.id} className="wb-knob">
              <label>{knob.label}</label>
              <KnobControl knob={knob} value={state.knobs[knob.id]} onChange={(v) => onKnob(knob.id, v)} />
            </div>
          ))}
        </Section>
      ) : null}
    </aside>
  );
}
