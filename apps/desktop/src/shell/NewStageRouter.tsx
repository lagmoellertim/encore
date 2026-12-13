import React from 'react';
import { Stage } from '../design-system/encore';
import { useSettings } from '../hooks/useSettings';
import type { ScreenRoute } from './types';
import { RouteTransition } from './RouteTransition';
import { MainMenuScreen } from '../components/main-menu/MainMenuScreen';
import { SettingsScreen } from '../components/settings/SettingsScreen';
import { SongStageScreen } from '../components/song-stage/SongStageScreen';
import { ResultsScreen } from '../components/results/ResultsScreen';
import { GetSongsScreen } from '../components/get-songs/GetSongsScreen';
import { EventsScreen } from '../components/events/EventsScreen';

interface NewStageRouterProps {
  route: ScreenRoute;
  /** Drawn over the screen inside the Stage, so it scales with it (the shell's toasts). */
  overlay?: React.ReactNode;
}

/** Every screen renders inside the Stage. */
export function NewStageRouter({ route, overlay }: NewStageRouterProps) {
  const { settings } = useSettings();

  const renderRoute = (r: ScreenRoute) =>
    r.screen === 'main-menu' ? (
      <MainMenuScreen />
    ) : r.screen === 'library' || r.screen === 'get-ready' || r.screen === 'sing' ? (
      // Library, Get Ready and Sing share the song stage, so the moves between them play.
      <SongStageScreen route={r} />
    ) : r.screen === 'settings' ? (
      <SettingsScreen
        start={
          r.section != null
            ? typeof r.section === 'number'
              ? { section: r.section }
              : r.section === 'plugins'
                ? { section: 5 }
                : r.section === 'whats-new'
                  ? { section: 6, aboutCard: 'whats-new' }
                  : undefined
            : undefined
        }
      />
    ) : r.screen === 'events' ? (
      <EventsScreen key={r.eventId ?? 'events'} eventId={r.eventId} />
    ) : r.screen === 'get-songs' ? (
      <GetSongsScreen initialTab={r.tab} />
    ) : r.screen === 'results' ? (
      <ResultsScreen key={r.resultId} resultId={r.resultId} data={r.data} />
    ) : null;

  return (
    <Stage reduceMotion={settings.reduce_motion}>
      <div className="w-full h-full relative" data-screen-type="new-stage">
        {/* A screen fades in when the app moves to it; between the main menu and a screen the two overlap (RouteTransition). */}
        <RouteTransition route={route} reduceMotion={settings.reduce_motion} render={renderRoute} />
        {overlay}
      </div>
    </Stage>
  );
}
