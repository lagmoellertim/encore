import { useEffect, useRef, useState } from 'react';
import { useAction } from '../../input';
import { cx } from './components';
import { HintBar, Notice, Overlay } from './kit';
import { Icon } from './icons';
import './plugins.css';

/*
 * Encore's parts for Settings › Plugins: a plugin's tile, its state
 * chip, multiselect chips, a row's text value, the keyboard-only typing card and a question with an ivory answer.
 */

const focusAttrs = (focused: boolean | undefined) => (focused ? { 'data-focus': '' } : {});

/** A plugin's bundled icon in a rounded tile, or its first letter when it has none (or the image fails). */
export function PluginTile({
  name,
  icon,
  quiet,
  big,
  className,
}: {
  name: string;
  icon?: string | null;
  quiet?: boolean;
  big?: boolean;
  className?: string;
}) {
  const [broken, setBroken] = useState(false);
  useEffect(() => setBroken(false), [icon]);
  if (icon && !broken) {
    return (
      <span className={cx('enck-plugin-tile is-icon', big && 'is-big', quiet && 'is-quiet', className)}>
        <img src={icon} alt="" draggable={false} onError={() => setBroken(true)} />
      </span>
    );
  }
  return (
    <span className={cx('enck-plugin-tile', big && 'is-big', quiet && 'is-quiet', className)}>
      {name.trim().charAt(0).toUpperCase()}
    </span>
  );
}

export type PluginStateName = 'off' | 'ready' | 'running' | 'unavailable' | 'error';

const STATE_LABEL: Record<PluginStateName, string> = {
  off: 'Off',
  ready: 'On',
  running: 'On',
  unavailable: 'Unavailable',
  error: 'Error',
};

/** A plugin's state as a pill: On (ivory) for ready and running, Off, Unavailable, Error. */
export function StateChip({ state, className }: { state: PluginStateName; className?: string }) {
  return <span className={cx('enck-state-chip', `is-${state}`, className)}>{STATE_LABEL[state]}</span>;
}

/** Multiselect: one chip per choice, picked ones ivory with a check. The chip at `focusedIndex` is ringed while
 * its row has the focus (never with the mouse); a click toggles. */
export function ChipGroup({
  choices,
  value,
  focusedIndex = -1,
  label,
  onToggle,
  className,
}: {
  choices: { value: string; label: string }[];
  value: string[];
  focusedIndex?: number;
  label: string;
  onToggle?: (value: string, index: number) => void;
  className?: string;
}) {
  return (
    <div className={cx('enck-chips', className)} role="group" aria-label={label} onClick={(e) => e.stopPropagation()}>
      {choices.map((c, i) => {
        const on = value.includes(c.value);
        return (
          <button
            key={c.value}
            type="button"
            role="checkbox"
            aria-checked={on}
            className={cx('enc-btn enck-chip', on && 'is-on', i === focusedIndex && 'is-at')}
            onClick={() => onToggle?.(c.value, i)}
          >
            {on ? <Icon name="check" size={18} strokeWidth={3} /> : null}
            {c.label}
          </button>
        );
      })}
    </div>
  );
}

/** A row's text value on the right, or its empty text when there's none. */
export function ValueText({ value, empty, className }: { value?: string | null; empty: string; className?: string }) {
  return <span className={cx('enck-value-text', !value && 'is-empty', className)}>{value || empty}</span>;
}

/** One text or password field on a card. Keyboard only: the field takes the keys, Enter finishes, Esc cancels. */
export function TextEntryCard({
  overline,
  title,
  secret,
  initial = '',
  placeholder,
  note,
  scope = 'text-entry',
  onDone,
  onClose,
}: {
  overline?: string;
  title: string;
  secret?: boolean;
  initial?: string;
  placeholder?: string;
  note?: string;
  scope?: string;
  onDone: (text: string) => void;
  onClose: () => void;
}) {
  const [text, setText] = useState(initial);
  const field = useRef<HTMLInputElement | null>(null);
  useEffect(() => {
    field.current?.focus();
  }, []);
  return (
    <Overlay title={title} scope={scope} onClose={onClose}>
      <div className="enck-names enck-text-entry">
        {overline ? <span className="enck-overline enck-text-entry-overline">{overline}</span> : null}
        <h2>{title}</h2>
        <div className="enck-names-field">
          <input
            ref={field}
            type={secret ? 'password' : 'text'}
            value={text}
            spellCheck={false}
            autoComplete="off"
            placeholder={placeholder}
            aria-label={title}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                e.stopPropagation();
                onDone(text);
              }
            }}
          />
        </div>
        {note ? <Notice tone="info">{note}</Notice> : null}
        <HintBar hints={[{ label: 'Enter  Done' }, { action: 'back', label: 'Cancel' }]} />
      </div>
    </Overlay>
  );
}

/** A question with an ivory main answer and a quiet other one (not a danger): turning on, updating. Focus starts on
 * the second answer; Left/Up and Right/Down move between them. */
export function ChoiceDialog({
  title,
  message,
  note,
  confirmLabel,
  cancelLabel,
  scope = 'choice-dialog',
  onConfirm,
  onCancel,
}: {
  title: string;
  message: string;
  note?: string;
  confirmLabel: string;
  cancelLabel: string;
  scope?: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <Overlay title={title} scope={scope} onClose={onCancel}>
      <ChoiceDialogInner
        scope={scope}
        message={message}
        note={note}
        confirmLabel={confirmLabel}
        cancelLabel={cancelLabel}
        onConfirm={onConfirm}
        onCancel={onCancel}
      />
    </Overlay>
  );
}

function ChoiceDialogInner({
  scope,
  message,
  note,
  confirmLabel,
  cancelLabel,
  onConfirm,
  onCancel,
}: {
  scope: string;
  message: string;
  note?: string;
  confirmLabel: string;
  cancelLabel: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const [on, setOn] = useState<'confirm' | 'cancel'>('cancel');
  useAction('move', (dir) => setOn(dir === 'left' || dir === 'up' ? 'confirm' : 'cancel'), { scope });
  useAction('confirm', () => (on === 'confirm' ? onConfirm() : onCancel()), { scope });
  return (
    <div className="enck-dialog" role="alertdialog" aria-modal="true">
      <p>{message}</p>
      {note ? <span className="enck-dialog-note">{note}</span> : null}
      <div className="enck-dialog-actions">
        <button
          type="button"
          className={cx('enc-btn enck-button is-primary is-l', on === 'confirm' && 'is-focus')}
          {...focusAttrs(on === 'confirm')}
          onClick={onConfirm}
          onMouseEnter={() => setOn('confirm')}
        >
          <span>{confirmLabel}</span>
        </button>
        <button
          type="button"
          className={cx('enc-btn enck-button is-secondary is-l', on === 'cancel' && 'is-focus')}
          {...focusAttrs(on === 'cancel')}
          onClick={onCancel}
          onMouseEnter={() => setOn('cancel')}
        >
          <span>{cancelLabel}</span>
        </button>
      </div>
    </div>
  );
}
