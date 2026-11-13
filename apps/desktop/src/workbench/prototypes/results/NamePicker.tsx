import { useEffect, useState } from 'react';
import { MicTag, Overlay, Button } from '../../../design-system';
import { FocusRegion, useFocusable } from '../../../focus';
import { useAction } from '../../../input';
import type { MicColor } from '../../../ipc/bindings';

/*
 * "Who sang on Mic N?": the player list, leaving out names already on this result, then Type a name.
 * Typing takes the physical keyboard. A pad has no on-screen keyboard here yet (open in the summary).
 */

const MAX_NAME = 24;

export interface NamePickerProps {
  mic: number;
  color: MicColor;
  /** Names of this machine's players, from aura_players. */
  players: string[];
  /** Names already on another row of this result. */
  taken: string[];
  onPick(name: string): void;
  onClose(): void;
}

function PickItem({ id, label, autoFocus, onConfirm }: { id: string; label: string; autoFocus?: boolean; onConfirm(): void }) {
  const { ref, focused, focusProps } = useFocusable<HTMLDivElement>({ id, autoFocus, onConfirm });
  return (
    <div ref={ref} {...focusProps} className={`rs-opt${focused ? ' is-focused' : ''}`}>
      {label}
    </div>
  );
}

export function NamePicker({ mic, color, players, taken, onPick, onClose }: NamePickerProps) {
  const [typing, setTyping] = useState(false);
  const [text, setText] = useState('');
  const options = players.filter((n) => !taken.includes(n)).slice(0, 6);

  const save = (raw: string) => {
    const name = raw.trim().slice(0, MAX_NAME);
    if (name) onPick(name);
  };

  // Typing with the physical keyboard: letters, space and backspace. Enter and Esc go through the router.
  useEffect(() => {
    if (!typing) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Backspace') {
        setText((t) => t.slice(0, -1));
        e.preventDefault();
      } else if (e.key.length === 1 && text.length < MAX_NAME) {
        setText((t) => (t.length < MAX_NAME ? t + e.key : t));
        e.preventDefault();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [typing, text]);

  useAction('confirm', () => {
    if (typing) save(text);
  }, { enabled: typing });

  const title = (
    <h2 className="rs-picker-title rs-d">
      <MicTag mic={mic} color={color} variant="number" size={52} />
      Who sang on Mic {mic}?
    </h2>
  );

  return (
    <Overlay title={`Who sang on Mic ${mic}?`} onClose={onClose}>
      <div className="rs-picker">
        {title}
        {!typing ? (
          <FocusRegion type="picker" className="rs-picker-list">
            {options.map((name, i) => (
              <PickItem key={name} id={`pick-${i}`} label={name} autoFocus={i === 0} onConfirm={() => save(name)} />
            ))}
            <PickItem
              id="pick-type"
              label="Type a name"
              autoFocus={options.length === 0}
              onConfirm={() => setTyping(true)}
            />
          </FocusRegion>
        ) : (
          <div className="rs-typing">
            <div className="rs-field">
              {text}
              <span className="rs-caret" />
              {text ? null : <span className="rs-ph">Name</span>}
            </div>
            <div className="rs-small">Up to 24 characters. Enter saves, Esc cancels.</div>
            <div className="rs-picker-actions">
              <Button variant="primary" size="m" disabled={!text.trim()} onClick={() => save(text)}>
                Done
              </Button>
            </div>
          </div>
        )}
      </div>
    </Overlay>
  );
}
