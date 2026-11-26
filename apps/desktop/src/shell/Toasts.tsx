import { useEffect } from 'react';
import { Toast, cx } from '../design-system/encore';
import type { ToastItem } from './types';

/*
 * The shell's toasts (Encore, 2026-11-15): at most three, newest at the bottom, in the lower right inside the safe area
 * (lower left on Get Ready, whose right side holds Start). They never take focus; a click or 4 s dismisses one.
 * Drawn inside the Stage, so they scale with the screen.
 */

interface ToastsProps {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
  suppressed?: boolean;
  position?: 'bottom-right' | 'bottom-left';
}

export function Toasts({ toasts, onDismiss, suppressed = false, position = 'bottom-right' }: ToastsProps) {
  if (suppressed || toasts.length === 0) return null;
  return (
    <div className={cx('enc enck-toasts', position === 'bottom-left' && 'is-left')} aria-live="polite">
      {toasts.slice(-3).map((toast) => (
        <ToastItemWrapper key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>
  );
}

function ToastItemWrapper({ toast, onDismiss }: { toast: ToastItem; onDismiss: (id: string) => void }) {
  useEffect(() => {
    const timer = setTimeout(() => onDismiss(toast.id), toast.durationMs ?? 4000);
    return () => clearTimeout(timer);
  }, [toast, onDismiss]);
  const tone =
    toast.type === 'error'
      ? 'error'
      : toast.type === 'warning'
        ? 'warn'
        : toast.type === 'success'
          ? 'success'
          : 'default';
  return (
    <div style={{ pointerEvents: 'auto' }}>
      <Toast
        message={toast.message}
        tone={tone}
        onClick={() => {
          toast.onClick?.();
          onDismiss(toast.id);
        }}
      />
    </div>
  );
}
