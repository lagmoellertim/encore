import React from 'react';
import { Stage } from '../design-system/encore';
import { useSettings } from '../hooks/useSettings';
import type { ScreenRoute } from './types';
import { SettingsScreen } from '../components/settings/SettingsScreen';
import { SongStageScreen } from '../components/song-stage/SongStageScreen';
import { ResultsScreen } from '../components/results/ResultsScreen';
import { GetSongsScreen } from '../components/get-songs/GetSongsScreen';

interface NewStageRouterProps {
  route: ScreenRoute;
  /** Drawn over the screen inside the Stage, so it scales with it (the shell's toasts). */
  overlay?: React.ReactNode;
}

/** Every screen renders inside the Stage. */
export function NewStageRouter({ route, overlay }: NewStageRouterProps) {
  const { settings } = useSettings();

  return (
    <Stage reduceMotion={settings.reduce_motion}>
      <div className="w-full h-full relative" data-screen-type="new-stage">
        {route.screen === 'library' || route.screen === 'get-ready' || route.screen === 'sing' ? (
          // Library, Get Ready and Sing share the song stage, so the moves between them play.
          <SongStageScreen route={route} />
        ) : route.screen === 'settings' ? (
          <SettingsScreen
            start={
              route.section != null
                ? typeof route.section === 'number'
                  ? { section: route.section }
                  : route.section === 'plugins'
                  ? { section: 5 }
                  : undefined
                : undefined
            }
          />
        ) : route.screen === 'get-songs' ? (
          <GetSongsScreen initialTab={route.tab} />
        ) : route.screen === 'results' ? (
          <ResultsScreen key={route.resultId} resultId={route.resultId} data={route.data} />
        ) : null}
        {overlay}
      </div>
    </Stage>
  );
}
