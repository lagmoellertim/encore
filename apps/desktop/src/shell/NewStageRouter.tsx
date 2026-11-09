import React from 'react';
import { Stage } from '../design-system';
import { useSettings } from '../hooks/useSettings';
import type { ScreenRoute } from './types';
import { LibraryScreen } from '../components/library/LibraryScreen';
import { SingScreen } from '../components/sing/SingScreen';
import { SettingsScreen } from '../components/settings/SettingsScreen';
import { GetReadyScreen } from '../components/get-ready/GetReadyScreen';

interface NewStageRouterProps {
  route: ScreenRoute;
}

/** Screens that render inside the Stage. Results still uses the legacy router. */
export function NewStageRouter({ route }: NewStageRouterProps) {
  const { settings } = useSettings();

  return (
    <Stage reduceMotion={settings.reduce_motion}>
      <div className="w-full h-full relative" data-screen-type="new-stage">
        {route.screen === 'library' ? (
          <LibraryScreen />
        ) : route.screen === 'sing' ? (
          <SingScreen setup={route.setup} />
        ) : route.screen === 'settings' ? (
          <SettingsScreen />
        ) : route.screen === 'get-ready' ? (
          <GetReadyScreen
            songId={route.songId}
            summary={route.summary}
            song={route.song}
            from={route.from}
          />
        ) : null}
      </div>
    </Stage>
  );
}
