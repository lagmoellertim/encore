import { useEffect, useMemo, useState } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { useSettings } from '../../hooks/useSettings';
import { getMediaUrlSync, isTauri, quitApp } from '../../services/api';
import { useRoutePhase } from '../../shell/RouteTransition';
import { useShell } from '../../shell/ShellContext';
import { MAIN_MENU_WALL_SLOTS, MainMenuView, type MainMenuEntry } from './MainMenuView';

/** Kept for the session across Library and Settings, like the other screens. Resets on launch. */
let lastFocus: MainMenuEntry | undefined;

/**
 * The main menu's container: the library's covers for the background, the app version, and the three destinations.
 * The shell opens here on launch.
 */
export function MainMenuScreen() {
  const { songs, songsLoaded, openTab, addToast } = useShell();
  const { settings } = useSettings();
  const phase = useRoutePhase();
  const [appVersion, setAppVersion] = useState('');

  useEffect(() => {
    if (!isTauri()) return;
    getVersion()
      .then(setAppVersion)
      .catch(() => {});
  }, []);

  // Distinct covers, enough to fill the wall with no repeat in view, in a stable shuffled order (so the wall is the same on
  // every launch until the library changes, and neighbouring tiles are not neighbours in the library).
  const covers = useMemo(() => {
    const urls = [...new Set(songs.map((song) => getMediaUrlSync(song.cover)).filter((url): url is string => !!url))];
    return urls.sort((a, b) => hash(a) - hash(b)).slice(0, MAIN_MENU_WALL_SLOTS);
  }, [songs]);

  return (
    <MainMenuView
      covers={covers}
      appVersion={appVersion}
      emptyLibrary={songsLoaded && songs.length === 0}
      initialFocus={lastFocus}
      still={settings.reduce_motion}
      phase={phase}
      onFocusChange={(entry) => {
        lastFocus = entry;
      }}
      onSing={() => openTab('library')}
      onEvents={() => openTab('events')}
      onSettings={() => openTab('settings')}
      onQuit={() => {
        quitApp().catch((e) => {
          console.error('Quit failed:', e);
          addToast('Could not close Encore. Use the window’s close button.', { type: 'error' });
        });
      }}
    />
  );
}

/** A small stable hash of a string, to order covers the same way every time. */
function hash(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return h >>> 0;
}
