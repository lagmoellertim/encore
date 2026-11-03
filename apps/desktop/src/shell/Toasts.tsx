import React, { useEffect } from 'react';
import type { ToastItem } from './types';

interface ToastsProps {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
}

export function Toasts({ toasts, onDismiss }: ToastsProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="fixed top-8 right-8 z-50 flex flex-col gap-3 pointer-events-none max-w-sm">
      {toasts.map((toast) => (
        <ToastCard key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>
  );
}

function ToastCard({ toast, onDismiss }: { toast: ToastItem; onDismiss: (id: string) => void }) {
  useEffect(() => {
    const timer = setTimeout(() => {
      onDismiss(toast.id);
    }, toast.durationMs ?? 4000);
    return () => clearTimeout(timer);
  }, [toast, onDismiss]);

  const borderClass =
    toast.type === 'error'
      ? 'border-red-500/50 bg-red-950/80 text-red-200'
      : toast.type === 'warning'
      ? 'border-amber-500/50 bg-amber-950/80 text-amber-200'
      : toast.type === 'success'
      ? 'border-emerald-500/50 bg-emerald-950/80 text-emerald-200'
      : 'border-white/20 bg-slate-900/90 text-white';

  return (
    <div
      role="status"
      className={`px-4 py-3 rounded-xl border backdrop-blur-md shadow-2xl transition-all duration-300 pointer-events-auto ${borderClass}`}
    >
      <div className="text-sm font-semibold tracking-wide">{toast.message}</div>
    </div>
  );
}
