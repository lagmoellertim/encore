import React, { useEffect } from 'react';
import { Toast } from '../design-system';
import type { ToastItem } from './types';

interface ToastsProps {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
  suppressed?: boolean;
  position?: 'bottom-right' | 'bottom-left';
}

export function Toasts({
  toasts,
  onDismiss,
  suppressed = false,
  position = 'bottom-right',
}: ToastsProps) {
  if (suppressed || toasts.length === 0) return null;

  // Show at most 3 toasts, oldest pushed out
  const activeToasts = toasts.slice(-3);

  const posClass =
    position === 'bottom-left'
      ? 'bottom-28 left-24 items-start'
      : 'bottom-28 right-24 items-end';

  return (
    <div className={`fixed ${posClass} z-50 flex flex-col-reverse gap-3 pointer-events-none max-w-md`}>
      {activeToasts.map((toast) => (
        <ToastItemWrapper key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>
  );
}

function ToastItemWrapper({ toast, onDismiss }: { toast: ToastItem; onDismiss: (id: string) => void }) {
  useEffect(() => {
    const timer = setTimeout(() => {
      onDismiss(toast.id);
    }, toast.durationMs ?? 4000);
    return () => clearTimeout(timer);
  }, [toast, onDismiss]);

  return (
    <Toast
      message={toast.message}
      tone={
        toast.type === 'error'
          ? 'error'
          : toast.type === 'warning'
          ? 'warn'
          : toast.type === 'success'
          ? 'success'
          : 'default'
      }
      onClick={() => onDismiss(toast.id)}
    />
  );
}
