import { useRef } from 'react';
import type { Knob, KnobValue } from './registry';
import { noFocus } from './TopMenu';

/*
 * Knob controls for the Knobs ▾ menu. They never take keyboard focus (see noFocus), so the arrow keys, Enter and the
 * pad keep driving the frame after a click here. A text knob is the one exception: typing in it stays in the field.
 */

export function Choices({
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

export function KnobControl({ knob, value, onChange }: { knob: Knob; value: KnobValue; onChange: (v: KnobValue) => void }) {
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
      return <Choices items={knob.options.map((o) => ({ id: o, label: o }))} value={String(value)} onPick={onChange} />;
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
