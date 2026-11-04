import React from 'react';
import { Stage, Screen, TabBar, MicStrip, type Hint } from '../design-system';
import { useSettings } from '../hooks/useSettings';
import { useShell } from './ShellContext';
import type { ScreenRoute, TabRoute } from './types';

interface NewStageRouterProps {
  route: ScreenRoute;
}

export function NewStageRouter({ route }: NewStageRouterProps) {
  const { settings } = useSettings();
  const { configuredMics, micLevels, openTab, back, pushOverlay } = useShell();

  // Route-specific hints per shell.md
  const getHints = (): Hint[] => {
    switch (route.screen) {
      case 'get-songs':
        return [
          { action: 'confirm', label: 'Details' },
          { action: 'search', label: 'Search' },
          { action: 'menu', label: 'Mic check' },
          { action: 'back', label: 'Back' },
        ];
      case 'library':
        return [
          { action: 'confirm', label: 'Sing' },
          { action: 'secondary', label: 'Favorite' },
          { action: 'search', label: 'Search' },
          { action: 'jumpNext', label: 'A–Z' },
          { action: 'options', label: 'Sort' },
          { action: 'menu', label: 'Mic check' },
        ];
      case 'settings':
        return [
          { action: 'confirm', label: 'Change' },
          { action: 'menu', label: 'Mic check' },
          { action: 'back', label: 'Back' },
        ];
      case 'get-ready':
        return [
          { action: 'confirm', label: 'Change' },
          { action: 'secondary', label: 'Remove mic' },
          { action: 'menu', label: 'Mic check' },
          { action: 'back', label: 'Back' },
        ];
      case 'results':
        return [
          { action: 'confirm', label: 'Sing again' },
          { action: 'menu', label: 'Mic check' },
          { action: 'back', label: 'Back to library' },
        ];
      case 'sing':
        return [];
      default:
        return [
          { action: 'confirm', label: 'Select' },
          { action: 'back', label: 'Back' },
        ];
    }
  };

  // Determine header variant
  const isTabRoute =
    route.screen === 'library' ||
    route.screen === 'get-songs' ||
    route.screen === 'settings';

  const isReducedHeader =
    route.screen === 'get-ready' || route.screen === 'results';

  const isNoHeader = route.screen === 'sing';

  const headerVariant = isNoHeader ? 'none' : isReducedHeader ? 'reduced' : 'full';

  // Tabs for full header variant
  const tabKeys: TabRoute[] =
    route.screen === 'get-songs'
      ? ['library', 'get-songs', 'settings']
      : ['library', 'settings'];

  const tabLabels =
    route.screen === 'get-songs'
      ? ['Library', 'Get songs', 'Settings']
      : ['Library', 'Settings'];

  const activeTabIndex = Math.max(0, tabKeys.indexOf(route.screen as TabRoute));

  // Title and artist for reduced header
  let songTitle: string | undefined;
  let songArtist: string | undefined;
  if (route.screen === 'get-ready') {
    songTitle = route.summary?.title || 'Get ready';
    songArtist = route.summary?.artist;
  } else if (route.screen === 'results') {
    songTitle = route.data?.summary?.title || 'Results';
    songArtist = route.data?.summary?.artist;
  }

  return (
    <Stage reduceMotion={settings.reduce_motion}>
      <div className="w-full h-full relative" data-screen-type="new-stage">
        <Screen
          variant={headerVariant}
          tabs={
            isTabRoute ? (
              <TabBar
                tabs={tabLabels}
                value={activeTabIndex}
                onChange={(idx) => openTab(tabKeys[idx])}
              />
            ) : undefined
          }
          title={songTitle}
          artist={songArtist}
          onBack={isReducedHeader ? back : undefined}
          status={
            !isNoHeader ? (
              <MicStrip
                mics={configuredMics}
                levels={micLevels}
                onOpenMicCheck={() => pushOverlay('mic-check')}
              />
            ) : undefined
          }
          hints={getHints()}
        >
          {route.screen === 'get-songs' && (
            <div className="w-full h-full flex flex-col items-center justify-center text-center">
              <h2 className="text-3xl font-black uppercase tracking-wider text-white mb-4">
                Get Songs
              </h2>
              <p className="text-white/60 max-w-md">
                Song downloads via unified sources will become available in Phase 3.
              </p>
            </div>
          )}
        </Screen>
      </div>
    </Stage>
  );
}
