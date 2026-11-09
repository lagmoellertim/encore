import React from 'react';
import { useShell } from './ShellContext';
import { LegacyScreenRouter } from './LegacyScreenRouter';
import { NewStageRouter } from './NewStageRouter';
import { Toasts } from './Toasts';
import { useAction } from '../input';

export function Shell() {
  const {
    route,
    topOverlay,
    toasts,
    removeToast,
    back,
  } = useShell();

  // Root Back action handler
  useAction('back', () => {
    back();
  });

  const isLegacyRoute =
    route.screen === 'results';

  return (
    <div
      id="app-root"
      data-screen={route.screen}
      data-overlay={topOverlay || undefined}
      className="w-screen h-screen flex flex-col bg-[#07051A] text-white overflow-hidden select-none relative"
    >
      {/* Route Router: legacy routes render full-window outside Stage; new routes render inside Stage */}
      {isLegacyRoute ? <LegacyScreenRouter /> : <NewStageRouter route={route} />}

      {/* Global Toasts (suppressed during sing or when confirm dialog is open) */}
      <Toasts
        toasts={toasts}
        onDismiss={removeToast}
        suppressed={route.screen === 'sing' || topOverlay === 'confirm'}
        position={route.screen === 'get-ready' ? 'bottom-left' : 'bottom-right'}
      />
    </div>
  );
}
