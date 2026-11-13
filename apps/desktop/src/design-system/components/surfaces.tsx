import { createElement, useEffect, useState, useRef, useCallback, type HTMLAttributes, type ReactNode } from 'react';
import { cx, type MicColor, type MicNumber } from '../lib';
import { Icon, type IconProps } from './foundations';
import { ScopeProvider, useAction, useInputDevice } from '../../input';
import { MicTag } from './people';
import { Segmented } from './controls';
import { OnScreenKeyboard, type OnScreenKeyboardHandle, type KeyItem } from './OnScreenKeyboard';
import {
  type OklabColor,
  hexToOklab,
  labDist,
  calcBlendDuration,
  smoothstep,
  mixLab,
  computeGradientStops,
  makeGradient,
} from '../colorBlend';

export interface OverlayProps {
  /** Accessible dialog title */
  title?: string;
  /** Focus/input scope name (defaults to 'overlay') */
  scope?: string;
  /** Callback triggered on B / Esc or clicking backdrop */
  onClose?: () => void;
  /** Close when clicking the scrim backdrop (default true) */
  closeOnBackdrop?: boolean;
  children: ReactNode;
  className?: string;
}

/** Modal container with scrim, its own focus scope, B/Esc close, and restores focus on close. */
export function Overlay({
  title,
  scope = 'overlay',
  onClose,
  closeOnBackdrop = true,
  children,
  className,
}: OverlayProps) {
  return (
    <ScopeProvider name={scope}>
      <OverlayInner
        title={title}
        scope={scope}
        onClose={onClose}
        closeOnBackdrop={closeOnBackdrop}
        className={className}
      >
        {children}
      </OverlayInner>
    </ScopeProvider>
  );
}

function OverlayInner({
  title,
  scope,
  onClose,
  closeOnBackdrop,
  children,
  className,
}: OverlayProps) {
  // B / Esc closes the overlay within this scope
  useAction('back', () => {
    onClose?.();
  }, { scope });

  // Escape key fallback
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onClose?.();
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [onClose]);

  return (
    <div
      className={cx('ah-overlay-scrim', className)}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onClick={(e) => {
        if (closeOnBackdrop && e.target === e.currentTarget) {
          onClose?.();
        }
      }}
    >
      {children}
    </div>
  );
}

export interface PanelProps extends HTMLAttributes<HTMLElement> {
  tone?: 'default' | 'sunken';
  /** Accessible name; sunken panels also show it as an overline. */
  label?: string;
  showLabel?: boolean;
  as?: keyof HTMLElementTagNameMap;
}

/** Surface container. Depth comes from surface steps, never shadows. */
export function Panel({ tone = 'default', label, showLabel, as = 'div', className, children, ...rest }: PanelProps) {
  return createElement(
    as,
    { ...rest, className: cx('ah-panel', tone === 'sunken' && 'is-sunken', className), 'aria-label': label },
    label && showLabel !== false && tone === 'sunken' ? <span className="ah-overline">{label}</span> : null,
    children,
  );
}

export interface MenuItem {
  label: string;
  primary?: boolean;
  href?: string;
  onClick?: () => void;
  /** Right-side control in the row, e.g. a Stepper or Slider. */
  control?: ReactNode;
}

export interface MenuProps {
  title?: string;
  subtitle?: ReactNode;
  items: MenuItem[];
  /** Defaults to the primary item. */
  focusedIndex?: number;
  /** Wrap in the pause scrim (dialog over the game). */
  scrim?: boolean;
  /** Note line displayed under the menu items. */
  note?: ReactNode;
  onClose?: () => void;
  onItemFocus?: (index: number) => void;
  className?: string;
}

/** Dialog menu, e.g. the pause menu. Built on Overlay when scrim is requested. */
export function Menu({ title, subtitle, items, focusedIndex, scrim, note, onClose, onItemFocus, className }: MenuProps) {
  const card = (
    <div className={cx('ah-menu', className)} role="menu" aria-label={title}>
      {title ? <h2 className="ah-menu-title">{title}</h2> : null}
      {subtitle ? <p className="ah-menu-sub">{subtitle}</p> : null}
      {items.map((it, i) => {
        const isFocused = focusedIndex != null ? focusedIndex === i : it.primary;
        const cls = cx(
          'ah-menu-item',
          'ah-int',
          it.primary && 'is-primary',
          isFocused && 'ah-focused',
          it.control ? 'is-control-row' : undefined,
        );
        const content = it.control ? (
          <>
            <span className="ah-menu-item-label">{it.label}</span>
            <div className="ah-menu-item-control" onClick={(e) => e.stopPropagation()}>
              {it.control}
            </div>
          </>
        ) : (
          it.label
        );

        return it.href ? (
          <a key={i} href={it.href} className={cls} onMouseEnter={() => onItemFocus?.(i)}>
            {content}
          </a>
        ) : (
          <button key={i} type="button" className={cls} onClick={it.onClick} onMouseEnter={() => onItemFocus?.(i)}>
            {content}
          </button>
        );
      })}
      {note ? <div className="ah-menu-note">{note}</div> : null}
    </div>
  );
  if (scrim) {
    return (
      <Overlay title={title} scope="menu" onClose={onClose}>
        {card}
      </Overlay>
    );
  }
  return card;
}

export interface ToastProps {
  message: string;
  tone?: 'default' | 'info' | 'warn' | 'error' | 'success';
  icon?: IconProps['name'];
  onClick?: () => void;
  className?: string;
}

/** Non-blocking toast notification. Bottom-right inside safe area, 4 s, never takes focus. */
export function Toast({ message, tone = 'default', icon, onClick, className }: ToastProps) {
  const toneClass =
    tone === 'warn'
      ? 'ah-toast-warn'
      : tone === 'error'
      ? 'ah-toast-error'
      : tone === 'success'
      ? 'ah-toast-success'
      : tone === 'info'
      ? 'ah-toast-info'
      : '';

  const defaultIcon: IconProps['name'] | undefined =
    icon ||
    (tone === 'warn'
      ? 'warning'
      : tone === 'error'
      ? 'warning'
      : tone === 'success'
      ? 'star'
      : tone === 'info'
      ? 'info'
      : undefined);

  return (
    <div
      role={tone === 'error' || tone === 'warn' ? 'alert' : 'status'}
      tabIndex={-1}
      className={cx('ah-toast', toneClass, className)}
      onClick={onClick}
    >
      {defaultIcon ? <Icon name={defaultIcon} size={24} /> : null}
      <span>{message}</span>
    </div>
  );
}

export interface EmptyStateProps { icon?: IconProps['name']; title: string; body?: string; children?: ReactNode; className?: string }

/** Say what is missing and what to do; put the action Button in children. */
export function EmptyState({ icon = 'heart', title, body, children, className }: EmptyStateProps) {
  return (
    <div className={cx('ah-empty', className)}>
      <Icon name={icon} size={64} strokeWidth={1.6} style={{ color: 'var(--ink-disabled)' }} />
      <span className="ah-empty-title">{title}</span>
      {body ? <span className="ah-empty-body">{body}</span> : null}
      {children}
    </div>
  );
}

export interface NoticeProps { tone?: 'warn' | 'info'; children: ReactNode; className?: string }

/** Inline warning/info. Says what will happen: "Nobody is on Part B. The guide vocal will sing it." */
export function Notice({ tone = 'warn', children, className }: NoticeProps) {
  return (
    <span className={cx('ah-notice', `ah-notice-${tone}`, className)} role={tone === 'warn' ? 'alert' : 'status'}>
      <Icon name={tone === 'warn' ? 'warning' : 'info'} size={24} />
      <span>{children}</span>
    </span>
  );
}

export interface ScreenColorProps {
  color?: string | null;
  reduceMotion?: boolean;
  /** The app's reduce-motion setting. The container passes it; the component reads no settings itself. */
  reduceMotionSetting?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

/** Full-window screen color background. Uses .ah-screen-color-bg to fill the window. */
export function ScreenColor({ color, reduceMotion, reduceMotionSetting, className, style }: ScreenColorProps) {
  const prefersReduced =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const isCaptureNoMotion =
    typeof document !== 'undefined' && !!document.getElementById('capture-no-motion');
  const isReduced =
    reduceMotion ?? (reduceMotionSetting || prefersReduced || isCaptureNoMotion);

  const initialTop = hexToOklab(color || '#1C1924');
  const initialBot = computeGradientStops(initialTop).bot;

  const currentTopRef = useRef<OklabColor>(initialTop);
  const currentBotRef = useRef<OklabColor>(initialBot);
  const bgAnimRef = useRef<{
    t0: number;
    dur: number;
    top0: OklabColor;
    top1: OklabColor;
    bot0: OklabColor;
    bot1: OklabColor;
  } | null>(null);
  const rafRef = useRef<number | null>(null);
  const debounceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const firstRenderRef = useRef<boolean>(true);
  const divRef = useRef<HTMLDivElement | null>(null);

  const [gradient, setGradient] = useState<string>(() =>
    makeGradient(initialTop, initialBot)
  );

  useEffect(() => {
    const targetTop = hexToOklab(color || '#1C1924');
    const targetBot = computeGradientStops(targetTop).bot;

    if (firstRenderRef.current) {
      firstRenderRef.current = false;
      currentTopRef.current = targetTop;
      currentBotRef.current = targetBot;
      const g = makeGradient(targetTop, targetBot);
      setGradient(g);
      if (divRef.current) {
        divRef.current.style.backgroundImage = g;
      }
      return;
    }

    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }

    const applyBg = () => {
      if (isReduced) {
        if (rafRef.current) {
          cancelAnimationFrame(rafRef.current);
          rafRef.current = null;
        }
        bgAnimRef.current = null;
        currentTopRef.current = targetTop;
        currentBotRef.current = targetBot;
        const g = makeGradient(targetTop, targetBot);
        setGradient(g);
        if (divRef.current) {
          divRef.current.style.backgroundImage = g;
        }
        return;
      }

      const d = labDist(currentTopRef.current, targetTop);
      if (d < 0.002) {
        currentTopRef.current = targetTop;
        currentBotRef.current = targetBot;
        const g = makeGradient(targetTop, targetBot);
        setGradient(g);
        if (divRef.current) {
          divRef.current.style.backgroundImage = g;
        }
        return;
      }

      const dur = calcBlendDuration(d);
      bgAnimRef.current = {
        t0: performance.now(),
        dur,
        top0: currentTopRef.current,
        top1: targetTop,
        bot0: currentBotRef.current,
        bot1: targetBot,
      };

      if (!rafRef.current) {
        const step = (now: number) => {
          const anim = bgAnimRef.current;
          if (!anim) {
            rafRef.current = null;
            return;
          }
          const x = Math.min(1, Math.max(0, (now - anim.t0) / anim.dur));
          const t = smoothstep(x);
          const top = mixLab(anim.top0, anim.top1, t);
          const bot = mixLab(anim.bot0, anim.bot1, t);
          currentTopRef.current = top;
          currentBotRef.current = bot;
          const g = makeGradient(top, bot);
          if (divRef.current) {
            divRef.current.style.backgroundImage = g;
          }
          if (x < 1) {
            rafRef.current = requestAnimationFrame(step);
          } else {
            rafRef.current = null;
            bgAnimRef.current = null;
            setGradient(g);
          }
        };
        rafRef.current = requestAnimationFrame(step);
      }
    };

    debounceTimerRef.current = setTimeout(applyBg, 120);

    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
        debounceTimerRef.current = null;
      }
    };
  }, [color, isReduced]);

  useEffect(() => {
    return () => {
      if (rafRef.current) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
        debounceTimerRef.current = null;
      }
    };
  }, []);

  return (
    <div
      ref={divRef}
      className={cx('ah-screen-color-bg', className)}
      style={{
        position: 'fixed',
        inset: 0,
        pointerEvents: 'none',
        zIndex: 0,
        backgroundImage: gradient,
        ...style,
      }}
      aria-hidden="true"
    />
  );
}

export interface ConfirmDialogCardProps {
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  focusedButton?: 'confirm' | 'cancel';
  onConfirm?: () => void;
  onCancel?: () => void;
  className?: string;
}

/** Standalone card for ConfirmDialog, usable inline in the gallery or inside an Overlay. */
export function ConfirmDialogCard({
  message,
  confirmLabel = 'Confirm',
  cancelLabel = 'Cancel',
  focusedButton = 'cancel',
  onConfirm,
  onCancel,
  className,
}: ConfirmDialogCardProps) {
  return (
    <div className={cx('ah-confirm-dialog', className)} role="alertdialog" aria-modal="true">
      <p className="ah-confirm-dialog-msg">{message}</p>
      <div className="ah-confirm-dialog-actions">
        <button
          type="button"
          className={cx(
            'ah-confirm-btn',
            'is-danger',
            focusedButton === 'confirm' && 'ah-focused',
          )}
          onClick={onConfirm}
        >
          {confirmLabel}
        </button>
        <button
          type="button"
          className={cx(
            'ah-confirm-btn',
            focusedButton === 'cancel' && 'ah-focused',
          )}
          onClick={onCancel}
        >
          {cancelLabel}
        </button>
      </div>
    </div>
  );
}

export interface ConfirmDialogProps {
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  onConfirm?: () => void;
  onCancel?: () => void;
  title?: string;
  initialFocus?: 'cancel' | 'confirm';
  className?: string;
}

/** ConfirmDialog: an Overlay with one sentence, a danger Button and Cancel, focus on Cancel. */
export function ConfirmDialog({
  message,
  confirmLabel = 'Confirm',
  cancelLabel = 'Cancel',
  onConfirm,
  onCancel,
  title = 'Confirm',
  initialFocus = 'cancel',
  className,
}: ConfirmDialogProps) {
  return (
    <Overlay title={title} scope="confirm-dialog" onClose={onCancel}>
      <ConfirmDialogInner
        message={message}
        confirmLabel={confirmLabel}
        cancelLabel={cancelLabel}
        onConfirm={onConfirm}
        onCancel={onCancel}
        initialFocus={initialFocus}
        className={className}
      />
    </Overlay>
  );
}

function ConfirmDialogInner({
  message,
  confirmLabel,
  cancelLabel,
  onConfirm,
  onCancel,
  initialFocus = 'cancel',
  className,
}: Omit<ConfirmDialogProps, 'title'>) {
  const [focusedBtn, setFocusedBtn] = useState<'confirm' | 'cancel'>(initialFocus);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (focusedBtn === 'cancel') {
      cancelRef.current?.focus();
    } else {
      confirmRef.current?.focus();
    }
  }, []);

  useAction('move', (dir) => {
    if (dir === 'left' || dir === 'up') {
      setFocusedBtn('confirm');
    } else if (dir === 'right' || dir === 'down') {
      setFocusedBtn('cancel');
    }
  }, { scope: 'confirm-dialog' });

  useAction('confirm', () => {
    if (focusedBtn === 'confirm') {
      onConfirm?.();
    } else {
      onCancel?.();
    }
  }, { scope: 'confirm-dialog' });

  return (
    <div className={cx('ah-confirm-dialog', className)} role="alertdialog" aria-modal="true">
      <p className="ah-confirm-dialog-msg">{message}</p>
      <div className="ah-confirm-dialog-actions">
        <button
          ref={confirmRef}
          type="button"
          className={cx(
            'ah-confirm-btn',
            'is-danger',
            focusedBtn === 'confirm' && 'ah-focused',
          )}
          onClick={onConfirm}
          onMouseEnter={() => setFocusedBtn('confirm')}
        >
          {confirmLabel}
        </button>
        <button
          ref={cancelRef}
          type="button"
          className={cx(
            'ah-confirm-btn',
            focusedBtn === 'cancel' && 'ah-focused',
          )}
          onClick={onCancel}
          onMouseEnter={() => setFocusedBtn('cancel')}
        >
          {cancelLabel}
        </button>
      </div>
    </div>
  );
}

/**
 * Capitalizes names as typed: each word starts upper case, the rest is lower case.
 * Stops at 24 characters.
 */
export function capitalizeAsTyped(
  currentText: string,
  cursorPos: number,
  char: string,
): { newText: string; newCursor: number } {
  if (currentText.length >= 24) return { newText: currentText, newCursor: cursorPos };
  let ch = char;
  const prev = currentText[cursorPos - 1];
  if (/[A-Za-z]/.test(ch)) {
    ch = (!prev || prev === ' ' || prev === '-') ? ch.toUpperCase() : ch.toLowerCase();
  }
  const newText = currentText.slice(0, cursorPos) + ch + currentText.slice(cursorPos);
  return { newText, newCursor: cursorPos + 1 };
}

export const DIFF_OPTIONS = ['Easy', 'Normal', 'Hard'] as const;
export type SingerPickerDifficulty = (typeof DIFF_OPTIONS)[number];

export interface SingerPickerProps {
  mic?: MicNumber;
  color?: MicColor;
  title?: string;
  difficulty?: SingerPickerDifficulty;
  onDifficultyChange?: (diff: SingerPickerDifficulty) => void;
  names?: string[];
  currentSinger?: string | null;
  otherSlotNames?: Record<string, { mic: MicNumber; color?: MicColor }>;
  onSelectName?: (name: string) => void;
  onSelectGuest?: () => void;
  onRemove?: () => void;
  removeLabel?: string;
  onClose?: () => void;
  focusedIndex?: number;
  onFocusChange?: (index: number) => void;
  overlay?: boolean;
  mode?: 'list' | 'typing';
  onModeChange?: (mode: 'list' | 'typing') => void;
  className?: string;
}

/**
 * SingerPicker: an Overlay list for picking a singer for a mic slot.
 * Includes Difficulty row with Segmented Easy · Normal · Hard (Left/Right change it),
 * Names list, Type a name (which turns the picker into a pad name sheet with OnScreenKeyboard),
 * Guest row, and optional danger Remove row.
 */
export function SingerPicker({
  mic = 1,
  color,
  title,
  difficulty = 'Normal',
  onDifficultyChange,
  names = ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus'],
  currentSinger,
  otherSlotNames = {},
  onSelectName,
  onSelectGuest,
  onRemove,
  removeLabel,
  onClose,
  focusedIndex: controlledFocusedIndex,
  onFocusChange,
  overlay = true,
  mode,
  onModeChange,
  className,
}: SingerPickerProps) {
  const card = (
    <SingerPickerInner
      mic={mic}
      color={color}
      title={title}
      difficulty={difficulty}
      onDifficultyChange={onDifficultyChange}
      names={names}
      currentSinger={currentSinger}
      otherSlotNames={otherSlotNames}
      onSelectName={onSelectName}
      onSelectGuest={onSelectGuest}
      onRemove={onRemove}
      removeLabel={removeLabel}
      onClose={onClose}
      focusedIndex={controlledFocusedIndex}
      onFocusChange={onFocusChange}
      mode={mode}
      onModeChange={onModeChange}
      className={className}
    />
  );

  if (overlay) {
    return (
      <Overlay
        title={title || (mic ? `Who’s singing on Mic ${mic}?` : 'Who’s singing?')}
        scope="singer-picker"
        onClose={onClose}
      >
        {card}
      </Overlay>
    );
  }

  return card;
}

function SingerPickerInner({
  mic,
  color,
  title,
  difficulty = 'Normal',
  onDifficultyChange,
  names = [],
  currentSinger,
  otherSlotNames = {},
  onSelectName,
  onSelectGuest,
  onRemove,
  removeLabel,
  onClose,
  focusedIndex: controlledFocusedIndex,
  onFocusChange,
  mode: propMode,
  onModeChange,
  className,
}: Omit<SingerPickerProps, 'overlay'>) {
  const [internalMode, setInternalMode] = useState<'list' | 'typing'>(propMode ?? 'list');
  const effectiveMode = propMode ?? internalMode;

  const setMode = useCallback((m: 'list' | 'typing') => {
    setInternalMode(m);
    onModeChange?.(m);
  }, [onModeChange]);

  const [internalDiff, setInternalDiff] = useState<SingerPickerDifficulty>(difficulty);
  useEffect(() => {
    setInternalDiff(difficulty);
  }, [difficulty]);
  const effectiveDiff = onDifficultyChange ? (difficulty ?? internalDiff) : internalDiff;
  const diffIndex = Math.max(0, DIFF_OPTIONS.indexOf(effectiveDiff as SingerPickerDifficulty));

  const handleDiffChange = useCallback((newIdx: number) => {
    const clamped = Math.max(0, Math.min(DIFF_OPTIONS.length - 1, newIdx));
    const nextDiff = DIFF_OPTIONS[clamped];
    setInternalDiff(nextDiff);
    onDifficultyChange?.(nextDiff);
  }, [onDifficultyChange]);

  // Items definition for list mode
  // Index 0: Difficulty
  // Index 1..N: Names
  // Index N+1: Type a name
  // Index N+2: Guest
  // Index N+3 (optional): Remove
  const hasRemove = Boolean(onRemove);
  const totalItems = 1 + names.length + 1 + 1 + (hasRemove ? 1 : 0);

  // Initial focus: current singer or row 1 (first name), or row 0
  const initialIndex = (() => {
    if (currentSinger) {
      const idx = names.indexOf(currentSinger);
      if (idx >= 0) return 1 + idx;
      return 1 + names.length + 1; // Guest
    }
    return 1; // First name
  })();

  const [internalFocusIndex, setInternalFocusIndex] = useState(initialIndex);
  const effectiveFocusIndex = controlledFocusedIndex ?? internalFocusIndex;

  const setFocusIndex = useCallback((idx: number) => {
    const clamped = Math.max(0, Math.min(totalItems - 1, idx));
    setInternalFocusIndex(clamped);
    onFocusChange?.(clamped);
  }, [totalItems, onFocusChange]);

  // Keep focused row in view
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (effectiveMode !== 'list') return;
    const scrollFocused = () => {
      const listEl = listRef.current;
      if (!listEl) return;
      if (effectiveFocusIndex === 0) {
        listEl.scrollTop = 0;
        return;
      }
      const focusedEl = listEl.querySelector<HTMLElement>('.ah-singer-picker-row.ah-focused, .ah-singer-picker-row.is-focused');
      if (!focusedEl) return;

      const listRect = listEl.getBoundingClientRect();
      const itemRect = focusedEl.getBoundingClientRect();
      if (itemRect.bottom > listRect.bottom) {
        listEl.scrollTop += itemRect.bottom - listRect.bottom + 12;
      } else if (itemRect.top < listRect.top) {
        listEl.scrollTop -= listRect.top - itemRect.top + 12;
      }
    };
    scrollFocused();
    const id = setTimeout(scrollFocused, 20);
    return () => clearTimeout(id);
  }, [effectiveFocusIndex, effectiveMode, names]);

  // Typing state for sheet mode
  const [typedText, setTypedText] = useState('');
  const [cursor, setCursor] = useState(0);
  const oskRef = useRef<OnScreenKeyboardHandle>(null);

  // Pad & keyboard actions in list mode
  useAction('move', (dir) => {
    if (effectiveMode !== 'list') return;
    if (dir === 'up') {
      setFocusIndex(effectiveFocusIndex - 1);
    } else if (dir === 'down') {
      setFocusIndex(effectiveFocusIndex + 1);
    } else if (dir === 'left') {
      if (effectiveFocusIndex === 0) {
        handleDiffChange(diffIndex - 1);
      }
    } else if (dir === 'right') {
      if (effectiveFocusIndex === 0) {
        handleDiffChange(diffIndex + 1);
      }
    }
  }, { scope: 'singer-picker' });

  const confirmFocusedRow = useCallback(() => {
    if (effectiveFocusIndex === 0) {
      // Difficulty row: Left/Right change it
      return;
    }
    const nameIdx = effectiveFocusIndex - 1;
    if (nameIdx >= 0 && nameIdx < names.length) {
      onSelectName?.(names[nameIdx]);
      return;
    }
    const typeIdx = 1 + names.length;
    if (effectiveFocusIndex === typeIdx) {
      setTypedText('');
      setCursor(0);
      setMode('typing');
      return;
    }
    const guestIdx = typeIdx + 1;
    if (effectiveFocusIndex === guestIdx) {
      onSelectGuest?.();
      return;
    }
    if (hasRemove && effectiveFocusIndex === guestIdx + 1) {
      onRemove?.();
    }
  }, [effectiveFocusIndex, names, hasRemove, onSelectName, onSelectGuest, onRemove, setMode]);

  useAction('confirm', () => {
    if (effectiveMode === 'list') {
      confirmFocusedRow();
    } else {
      oskRef.current?.pressCurrentKey();
    }
  }, { scope: 'singer-picker' });

  // Typing mode shortcuts
  useAction('secondary', () => {
    if (effectiveMode === 'typing') {
      if (cursor > 0) {
        setTypedText((prev) => prev.slice(0, cursor - 1) + prev.slice(cursor));
        setCursor((prev) => Math.max(0, prev - 1));
      }
    }
  }, { scope: 'singer-picker' });

  useAction('jumpNext', () => {
    if (effectiveMode === 'typing') {
      if (typedText.length < 24) {
        setTypedText((prev) => prev.slice(0, cursor) + ' ' + prev.slice(cursor));
        setCursor((prev) => prev + 1);
      }
    }
  }, { scope: 'singer-picker' });

  useAction('jumpPrev', () => {
    if (effectiveMode === 'typing') {
      oskRef.current?.toggleLayer();
    }
  }, { scope: 'singer-picker' });

  useAction('prev', () => {
    if (effectiveMode === 'typing') {
      setCursor((prev) => Math.max(0, prev - 1));
    }
  }, { scope: 'singer-picker' });

  useAction('next', () => {
    if (effectiveMode === 'typing') {
      setCursor((prev) => Math.min(typedText.length, prev + 1));
    }
  }, { scope: 'singer-picker' });

  useAction('back', () => {
    if (effectiveMode === 'typing') {
      setMode('list');
    } else {
      onClose?.();
    }
  }, { scope: 'singer-picker' });

  // Key navigation in typing mode
  useAction('move', (dir) => {
    if (effectiveMode !== 'typing') return;
    if (dir === 'left') oskRef.current?.moveLeft();
    else if (dir === 'right') oskRef.current?.moveRight();
    else if (dir === 'up') oskRef.current?.moveUp();
    else if (dir === 'down') oskRef.current?.moveDown();
  }, { scope: 'singer-picker' });

  // Physical keyboard typing listener in typing mode
  useEffect(() => {
    if (effectiveMode !== 'typing') return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        setMode('list');
        return;
      }
      if (e.key === 'Enter') {
        e.stopPropagation();
        const trimmed = typedText.trim();
        if (trimmed) {
          onSelectName?.(trimmed);
        }
        return;
      }
      if (e.key === 'Backspace') {
        e.stopPropagation();
        if (cursor > 0) {
          setTypedText((prev) => prev.slice(0, cursor - 1) + prev.slice(cursor));
          setCursor((prev) => Math.max(0, prev - 1));
        }
        return;
      }
      if (e.key === 'ArrowLeft') {
        e.stopPropagation();
        setCursor((prev) => Math.max(0, prev - 1));
        return;
      }
      if (e.key === 'ArrowRight') {
        e.stopPropagation();
        setCursor((prev) => Math.min(typedText.length, prev + 1));
        return;
      }
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.stopPropagation();
        const res = capitalizeAsTyped(typedText, cursor, e.key);
        setTypedText(res.newText);
        setCursor(res.newCursor);
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [effectiveMode, typedText, cursor, onSelectName, setMode]);

  const { glyphDevice } = useInputDevice();
  const isPad = glyphDevice === 'pad' || propMode === 'typing';

  // Fallback keyboard listener for list mode
  useEffect(() => {
    if (effectiveMode !== 'list') return;
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'ArrowUp') {
        e.stopPropagation();
        setFocusIndex(effectiveFocusIndex - 1);
      } else if (e.key === 'ArrowDown') {
        e.stopPropagation();
        setFocusIndex(effectiveFocusIndex + 1);
      } else if (e.key === 'ArrowLeft') {
        if (effectiveFocusIndex === 0) {
          e.stopPropagation();
          handleDiffChange(diffIndex - 1);
        }
      } else if (e.key === 'ArrowRight') {
        if (effectiveFocusIndex === 0) {
          e.stopPropagation();
          handleDiffChange(diffIndex + 1);
        }
      } else if (e.key === 'Enter') {
        e.stopPropagation();
        confirmFocusedRow();
      } else if (e.key === 'Escape') {
        e.stopPropagation();
        onClose?.();
      } else if (effectiveFocusIndex === 1 + names.length) {
        if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && e.key !== ' ') {
          e.stopPropagation();
          setMode('typing');
          const res = capitalizeAsTyped('', 0, e.key);
          setTypedText(res.newText);
          setCursor(res.newCursor);
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [effectiveMode, effectiveFocusIndex, diffIndex, handleDiffChange, setFocusIndex, confirmFocusedRow, onClose, names.length, setMode]);

  const handleOskKeyPress = (k: KeyItem) => {
    if (k.id === 'done') {
      const trimmed = typedText.trim();
      if (trimmed) onSelectName?.(trimmed);
      return;
    }
    if (k.id === 'del') {
      if (cursor > 0) {
        setTypedText((prev) => prev.slice(0, cursor - 1) + prev.slice(cursor));
        setCursor((prev) => Math.max(0, prev - 1));
      }
      return;
    }
    if (k.id === 'space') {
      if (typedText.length < 24) {
        setTypedText((prev) => prev.slice(0, cursor) + ' ' + prev.slice(cursor));
        setCursor((prev) => prev + 1);
      }
      return;
    }
    if (k.id === 'layer') {
      return; // Handled by OSK toggleLayer
    }
    if (k.ch) {
      const res = capitalizeAsTyped(typedText, cursor, k.ch);
      setTypedText(res.newText);
      setCursor(res.newCursor);
    }
  };

  if (effectiveMode === 'typing') {
    return (
      <div
        className={cx('ah-singer-picker', isPad && 'is-sheet', className)}
        role="dialog"
        aria-label="Type a name"
      >
        <h2 className="ah-singer-picker-title">
          {mic != null ? <MicTag mic={mic} color={color} variant="number" size={48} /> : null}
          <span>Type a name</span>
        </h2>
        <div className="ah-singer-picker-field">
          <span>{typedText.slice(0, cursor)}</span>
          <span className="ah-singer-picker-cursor" />
          <span>{typedText ? typedText.slice(cursor) : <span className="ah-singer-picker-placeholder">Type a name</span>}</span>
          <span className="ah-singer-picker-count">{typedText.length} / 24</span>
        </div>
        {isPad ? (
          <OnScreenKeyboard
            ref={oskRef}
            onKeyPress={handleOskKeyPress}
            focused={true}
            className="ah-singer-picker-kb"
          />
        ) : (
          <div className="text-[22px] text-white/70 py-6">
            Type on your keyboard. Enter confirms, Esc goes back to the list.
          </div>
        )}
      </div>
    );
  }

  const effectiveTitle = title || (mic ? `Who’s singing on Mic ${mic}?` : 'Who’s singing?');

  return (
    <div className={cx('ah-singer-picker', className)} role="dialog" aria-label={effectiveTitle}>
      <h2 className="ah-singer-picker-title">
        {mic != null ? <MicTag mic={mic} color={color} variant="number" size={48} /> : null}
        <span>{effectiveTitle}</span>
      </h2>
      {/* Row 0: Difficulty (pinned at top so it is always visible regardless of names list scroll position) */}
      <div
        className={cx(
          'ah-singer-picker-row',
          'ah-singer-picker-diff-pinned',
          effectiveFocusIndex === 0 && 'ah-focused is-focused',
        )}
        role="option"
        aria-selected={effectiveFocusIndex === 0}
        tabIndex={-1}
        onClick={() => setFocusIndex(0)}
        onMouseEnter={() => setFocusIndex(0)}
        onKeyDown={(e) => {
          if (e.key === 'ArrowLeft') {
            e.preventDefault();
            e.stopPropagation();
            handleDiffChange(diffIndex - 1);
          } else if (e.key === 'ArrowRight') {
            e.preventDefault();
            e.stopPropagation();
            handleDiffChange(diffIndex + 1);
          }
        }}
      >
        <span>Difficulty</span>
        <div className="ah-singer-picker-row-right" onClick={(e) => e.stopPropagation()}>
          <Segmented
            options={['Easy', 'Normal', 'Hard']}
            value={diffIndex}
            onChange={handleDiffChange}
            tone="accent"
          />
        </div>
      </div>
      <div ref={listRef} className="ah-singer-picker-list" role="listbox">
        {/* Section Heading: Names */}
        <div className="ah-singer-picker-head">Names</div>

        {/* Name Rows: 1..N */}
        {names.map((name, i) => {
          const rowIdx = 1 + i;
          const isFoc = effectiveFocusIndex === rowIdx;
          const other = otherSlotNames[name];
          const isCurrent = currentSinger === name;

          return (
            <button
              key={name}
              type="button"
              className={cx('ah-singer-picker-row', isFoc && 'ah-focused is-focused')}
              role="option"
              aria-selected={isFoc}
              tabIndex={-1}
              onClick={() => {
                setFocusIndex(rowIdx);
                onSelectName?.(name);
              }}
              onMouseEnter={() => setFocusIndex(rowIdx)}
            >
              <span>{name}</span>
              <span className="ah-singer-picker-row-right">
                {other ? (
                  <span>
                    on <MicTag mic={other.mic} color={other.color} variant="number" size={32} />
                  </span>
                ) : null}
                {isCurrent ? (
                  <Icon name="check" size={26} className="ah-singer-picker-row-check" />
                ) : null}
              </span>
            </button>
          );
        })}

        {/* Row: Type a name */}
        {(() => {
          const typeIdx = 1 + names.length;
          const isFoc = effectiveFocusIndex === typeIdx;
          return (
            <button
              type="button"
              className={cx('ah-singer-picker-row', isFoc && 'ah-focused is-focused')}
              role="option"
              aria-selected={isFoc}
              tabIndex={-1}
              onClick={() => {
                setFocusIndex(typeIdx);
                setTypedText('');
                setCursor(0);
                setMode('typing');
              }}
              onMouseEnter={() => setFocusIndex(typeIdx)}
            >
              <Icon name="keyb" size={28} />
              <span>Type a name</span>
            </button>
          );
        })()}

        {/* Row: Guest */}
        {(() => {
          const guestIdx = 1 + names.length + 1;
          const isFoc = effectiveFocusIndex === guestIdx;
          const isCurrentGuest = !currentSinger;
          return (
            <button
              type="button"
              className={cx('ah-singer-picker-row', isFoc && 'ah-focused is-focused')}
              role="option"
              aria-selected={isFoc}
              tabIndex={-1}
              onClick={() => {
                setFocusIndex(guestIdx);
                onSelectGuest?.();
              }}
              onMouseEnter={() => setFocusIndex(guestIdx)}
            >
              <span>
                Guest <span style={{ color: 'var(--ink-muted)', fontWeight: 700 }}>· no name</span>
              </span>
              <span className="ah-singer-picker-row-right">
                {isCurrentGuest ? (
                  <Icon name="check" size={26} className="ah-singer-picker-row-check" />
                ) : null}
              </span>
            </button>
          );
        })()}

        {/* Optional Row: Remove */}
        {hasRemove && (() => {
          const removeIdx = 1 + names.length + 2;
          const isFoc = effectiveFocusIndex === removeIdx;
          return (
            <button
              type="button"
              className={cx('ah-singer-picker-row', 'is-danger', isFoc && 'ah-focused is-focused')}
              role="option"
              aria-selected={isFoc}
              tabIndex={-1}
              onClick={() => {
                setFocusIndex(removeIdx);
                onRemove?.();
              }}
              onMouseEnter={() => setFocusIndex(removeIdx)}
            >
              <span>{removeLabel || `Remove Mic ${mic} from this song`}</span>
            </button>
          );
        })()}
      </div>
    </div>
  );
}

