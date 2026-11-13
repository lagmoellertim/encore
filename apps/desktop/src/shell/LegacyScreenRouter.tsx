import React from 'react';
import { ControllerHintBar, ControllerHintItem } from '../components/shell/ControllerHintBar';
import { AmbientBackdrop } from '../components/shell/AmbientBackdrop';
import { ResultsView } from '../components/ResultsView';
import { useShell } from './ShellContext';

export function LegacyScreenRouter() {
  const {
    route,
    openGetReady,
    singAgain,
    back,
  } = useShell();

  const getContextualHints = (): ControllerHintItem[] => {
    return [
      { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
      { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
    ];
  };

  return (
    <>
      {/* Dynamic Ambient Backdrop */}
      <AmbientBackdrop
        coverPath={
          route.screen === 'results'
            ? route.data.summary.cover
            : undefined
        }
      />

      {/* Main Screen Content */}
      <main className="flex-1 flex overflow-hidden relative z-10">
        {route.screen === 'results' ? (
          <ResultsView
            results={route.data.results}
            summary={route.data.summary}
            onPlayAgain={() => {
              if (route.data.song && route.data.summary && route.data.singers) {
                singAgain({
                  songId: route.data.songId,
                  song: route.data.song,
                  summary: route.data.summary,
                  singers: route.data.singers,
                  transposition: route.data.transposition,
                  isMultiplayer: (route.data.singers?.length ?? 1) > 1,
                });
              } else {
                openGetReady(route.data.songId, route.data.summary, route.data.song);
              }
            }}
            onBackToLibrary={back}
          />
        ) : null}
      </main>

      {/* Bottom Contextual Console Hint Bar */}
      <ControllerHintBar hints={getContextualHints()} />
    </>
  );
}
