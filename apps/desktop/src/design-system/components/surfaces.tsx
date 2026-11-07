import { createElement, useEffect, useState, useRef, type HTMLAttributes, type ReactNode } from 'react';
import { cx } from '../lib';
import { Icon, type IconProps } from './foundations';
import { ScopeProvider, useAction } from '../../input';
import { useSettings } from '../../hooks/useSettings';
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
  className?: string;
  style?: React.CSSProperties;
}

/** Full-window screen color background. Uses .ah-screen-color-bg to fill the window. */
export function ScreenColor({ color, reduceMotion, className, style }: ScreenColorProps) {
  const { settings } = useSettings();
  const prefersReduced =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const isCaptureNoMotion =
    typeof document !== 'undefined' && !!document.getElementById('capture-no-motion');
  const isReduced =
    reduceMotion ?? (settings.reduce_motion || prefersReduced || isCaptureNoMotion);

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

