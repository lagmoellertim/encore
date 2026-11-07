import React from 'react';
import { ControllerHintBar, ControllerHintItem } from '../components/shell/ControllerHintBar';
import { AmbientBackdrop } from '../components/shell/AmbientBackdrop';
import { ReadyLobbyScreen } from '../components/songs/ReadyLobbyScreen';
import { ConsoleSettingsDeck } from '../components/settings/ConsoleSettingsDeck';
import { GameplayView } from '../components/GameplayView';
import { ResultsView } from '../components/ResultsView';
import { useShell } from './ShellContext';
import { useSettings } from '../hooks/useSettings';
import { ScopeProvider } from '../input';
import type { PitchDifficulty, PlayerConfig } from '../types';

export function LegacyScreenRouter() {
  const {
    route,
    openGetReady,
    startSinging,
    finishSinging,
    exitSinging,
    singAgain,
    back,
    mics,
    setMics,
    players,
    setPlayers,
    loadSongs,
    micPitchRefs,
    pitchP1Ref,
    pitchP2Ref,
  } = useShell();

  const { settings, updateSettings } = useSettings();
  const pitchDifficulty = (settings.default_difficulty as PitchDifficulty) || 'normal';

  const handlePitchDifficultyChange = (diff: PitchDifficulty) => {
    updateSettings({ default_difficulty: diff as any }).catch(() => {});
  };

  const handleLatencyChange = (lat: number) => {
    updateSettings({ default_latency_ms: lat }).catch(() => {});
  };

  const getContextualHints = (): ControllerHintItem[] => {
    if (route.screen === 'settings') {
      return [
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
        { gamepadBtn: 'LB', keyboardKey: 'Q', label: 'Category' },
      ];
    }
    return [
      { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
      { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
    ];
  };

  const defaultP1Config: PlayerConfig = players[0] || { id: 1, name: 'Player 1' };
  const defaultP2Config: PlayerConfig = players[1] || { id: 2, name: 'Player 2' };

  return (
    <>
      {/* Dynamic Ambient Backdrop */}
      <AmbientBackdrop
        coverPath={
          route.screen === 'sing'
            ? route.setup.summary.cover
            : route.screen === 'get-ready'
            ? route.summary?.cover
            : route.screen === 'results'
            ? route.data.summary.cover
            : undefined
        }
      />

      {/* Main Screen Content */}
      <main className="flex-1 flex overflow-hidden relative z-10">
        {route.screen === 'sing' ? (
          <GameplayView
            song={route.setup.song}
            summary={route.setup.summary}
            singers={route.setup.singers}
            micPitchRefs={micPitchRefs}
            pitchP1Ref={pitchP1Ref}
            pitchP2Ref={pitchP2Ref}
            isMultiplayer={route.setup.isMultiplayer ?? (route.setup.singers.length > 1)}
            p1Config={route.setup.singers[0]?.player || defaultP1Config}
            p2Config={route.setup.singers[1]?.player || defaultP2Config}
            onFinishMatch={(results) => {
              finishSinging({
                resultId: results.resultId,
                songId: route.setup.songId,
                results,
                summary: route.setup.summary,
                song: route.setup.song,
                singers: route.setup.singers,
                transposition: route.setup.transposition,
              });
            }}
            onExit={exitSinging}
            transposition={route.setup.transposition ?? 0}
            octaveTolerance={true}
            pitchDifficulty={pitchDifficulty}
            onUpdatePitchDifficulty={handlePitchDifficultyChange}
          />
        ) : route.screen === 'results' ? (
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
        ) : route.screen === 'get-ready' && route.summary ? (
          <ScopeProvider name="get-ready">
            <ReadyLobbyScreen
              song={route.summary}
              mics={mics}
              players={players}
              pitchDifficulty={pitchDifficulty}
              onChangePitchDifficulty={handlePitchDifficultyChange}
              onStartSong={(song, summary, singers, transpose) => {
                startSinging({
                  songId: summary.id,
                  song,
                  summary,
                  singers,
                  transposition: transpose,
                  isMultiplayer: singers.length > 1,
                });
              }}
              onClose={back}
            />
          </ScopeProvider>
        ) : (
          <ScopeProvider name="settings">
            <ConsoleSettingsDeck
              onBackToLibrary={back}
              mics={mics}
              onChangeMics={setMics}
              players={players}
              onChangePlayers={setPlayers}
              latencyOffset={settings.default_latency_ms}
              onChangeLatency={handleLatencyChange}
              pitchDifficulty={pitchDifficulty}
              onChangePitchDifficulty={handlePitchDifficultyChange}
              onLibraryUpdated={loadSongs}
              laneMode={settings.lane_mode}
              onChangeLaneMode={(mode) => updateSettings({ lane_mode: mode }).catch(() => {})}
            />
          </ScopeProvider>
        )}
      </main>

      {/* Bottom Contextual Console Hint Bar */}
      {route.screen === 'settings' && (
        <ControllerHintBar hints={getContextualHints()} />
      )}
    </>
  );
}
