import React, { useCallback } from 'react';
import { useShell } from './ShellContext';
import { LegacyScreenRouter } from './LegacyScreenRouter';
import { NewStageRouter } from './NewStageRouter';
import { Toasts } from './Toasts';
import { MicCheckOverlay } from './MicCheckOverlay';
import { useAction } from '../input';
import type { TabRoute } from './types';

export function Shell() {
  const {
    route,
    topOverlay,
    toasts,
    removeToast,
    back,
    openTab,
    pushOverlay,
    popOverlay,
    closeAllOverlays,
  } = useShell();

  // Root Back action handler
  useAction('back', () => {
    back();
  });

  // Menu action: Menu / M opens or toggles mic-check overlay
  const handleMenuAction = useCallback(() => {
    if (route.screen === 'sing') return;
    if (topOverlay === 'mic-check') {
      popOverlay();
    } else if (topOverlay !== null) {
      closeAllOverlays();
      pushOverlay('mic-check');
    } else {
      pushOverlay('mic-check');
    }
  }, [route.screen, topOverlay, popOverlay, closeAllOverlays, pushOverlay]);

  useAction('menu', handleMenuAction, { scope: 'screen' });
  useAction('menu', handleMenuAction, { scope: 'settings' });

  // Tab switching via LB/RB (Q/E) without wrap
  const isTabRoute =
    route.screen === 'library' ||
    route.screen === 'get-songs' ||
    route.screen === 'settings';

  const tabList: TabRoute[] =
    route.screen === 'get-songs'
      ? ['library', 'get-songs', 'settings']
      : ['library', 'settings'];

  const currentTabIndex = tabList.indexOf(route.screen as TabRoute);

  const handlePrevTab = useCallback(() => {
    if (!isTabRoute || topOverlay !== null) return;
    if (currentTabIndex > 0) {
      openTab(tabList[currentTabIndex - 1]);
    }
  }, [isTabRoute, topOverlay, currentTabIndex, tabList, openTab]);

  const handleNextTab = useCallback(() => {
    if (!isTabRoute || topOverlay !== null) return;
    if (currentTabIndex >= 0 && currentTabIndex < tabList.length - 1) {
      openTab(tabList[currentTabIndex + 1]);
    }
  }, [isTabRoute, topOverlay, currentTabIndex, tabList, openTab]);

  useAction('prev', handlePrevTab, { scope: 'screen' });
  useAction('prev', handlePrevTab, { scope: 'settings' });
  useAction('next', handleNextTab, { scope: 'screen' });
  useAction('next', handleNextTab, { scope: 'settings' });

  const isLegacyRoute =
    route.screen === 'library' ||
    route.screen === 'get-ready' ||
    route.screen === 'sing' ||
    route.screen === 'results' ||
    route.screen === 'settings';

  return (
    <div
      id="app-root"
      data-screen={route.screen}
      data-overlay={topOverlay || undefined}
      className="w-screen h-screen flex flex-col bg-[#07051A] text-white overflow-hidden select-none relative"
    >
      {/* Route Router: legacy routes render full-window outside Stage; new routes render inside Stage */}
      {isLegacyRoute ? <LegacyScreenRouter /> : <NewStageRouter route={route} />}

      {/* Mic check overlay placeholder */}
      {topOverlay === 'mic-check' && <MicCheckOverlay onClose={popOverlay} />}

      {/* Global Toasts (suppressed during sing or when confirm dialog is open) */}
      <Toasts
        toasts={toasts}
        onDismiss={removeToast}
        suppressed={route.screen === 'sing' || topOverlay === 'confirm'}
      />
    </div>
  );
}
