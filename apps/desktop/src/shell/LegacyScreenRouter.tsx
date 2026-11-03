import React, { useState, useEffect } from 'react';
import { TopGameBar, PrimarySortMode, SubCategoryFilter, NavZone } from '../components/shell/TopGameBar';
import { ControllerHintBar, ControllerHintItem } from '../components/shell/ControllerHintBar';
import { AmbientBackdrop } from '../components/shell/AmbientBackdrop';
import { SongSelectionStage } from '../components/songs/SongSelectionStage';
import { ReadyLobbyScreen } from '../components/songs/ReadyLobbyScreen';
import { ConsoleSettingsDeck } from '../components/settings/ConsoleSettingsDeck';
import { GameplayView } from '../components/GameplayView';
import { ResultsView } from '../components/ResultsView';
import { useShell } from './ShellContext';
import { useGameInput } from '../hooks/useGameInput';
import { useSettings } from '../hooks/useSettings';
import { gameSound } from '../audio/gameAudio';
import { ScopeProvider } from '../input';
import type { PitchDifficulty, PlayerConfig } from '../types';

export function LegacyScreenRouter() {
  const {
    route,
    overlays,
    pushOverlay,
    popOverlay,
    openTab,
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
    songs,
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

  // Browsing state for legacy library stage
  const [primarySort, setPrimarySort] = useState<PrimarySortMode>('recommended');
  const [subFilter, setSubFilter] = useState<SubCategoryFilter>('for_you');
  const [navZone, setNavZone] = useState<NavZone>('carousel');
  const [focusedPrimaryIdx, setFocusedPrimaryIdx] = useState<number>(0);
  const [focusedSubIdx, setFocusedSubIdx] = useState<number>(0);

  const primarySortList: PrimarySortMode[] = ['recommended', 'title', 'artist', 'year', 'genre'];
  const subFilterList: SubCategoryFilter[] = ['for_you', 'to_begin', 'timeless', 'local_top', 'duets', 'all'];

  useEffect(() => {
    const idx = primarySortList.indexOf(primarySort);
    if (idx >= 0 && navZone !== 'primary_sorts') {
      setFocusedPrimaryIdx(idx);
    }
  }, [primarySort, navZone]);

  useEffect(() => {
    const idx = subFilterList.indexOf(subFilter);
    if (idx >= 0 && navZone !== 'sub_filters') {
      setFocusedSubIdx(idx);
    }
  }, [subFilter, navZone]);

  const isSearchOpen = overlays.includes('search');

  // Input mapping for legacy library browsing
  useGameInput({
    enabled: route.screen === 'library',
    onStart: () => {
      gameSound.playToggle();
      openTab('settings');
    },
    onCancel: () => {
      if (isSearchOpen) {
        gameSound.playCancel();
        popOverlay();
      } else if (navZone !== 'carousel') {
        gameSound.playCancel();
        setNavZone('carousel');
      }
    },
    onNavigate: (dir) => {
      if (route.screen !== 'library' || isSearchOpen || navZone === 'carousel' || navZone === 'group_headers') return;

      if (navZone === 'sub_filters') {
        if (dir === 'left') {
          gameSound.playNavigate();
          setFocusedSubIdx((prev) => (prev - 1 + subFilterList.length) % subFilterList.length);
        } else if (dir === 'right') {
          gameSound.playNavigate();
          setFocusedSubIdx((prev) => (prev + 1) % subFilterList.length);
        } else if (dir === 'up') {
          gameSound.playNavigate();
          setNavZone('primary_sorts');
          setFocusedPrimaryIdx(Math.max(0, primarySortList.indexOf(primarySort)));
        } else if (dir === 'down') {
          gameSound.playNavigate();
          setNavZone('group_headers');
        }
      } else if (navZone === 'primary_sorts') {
        const TOTAL_PRIMARY_ITEMS = 7;
        if (dir === 'left') {
          gameSound.playNavigate();
          setFocusedPrimaryIdx((prev) => (prev - 1 + TOTAL_PRIMARY_ITEMS) % TOTAL_PRIMARY_ITEMS);
        } else if (dir === 'right') {
          gameSound.playNavigate();
          setFocusedPrimaryIdx((prev) => (prev + 1) % TOTAL_PRIMARY_ITEMS);
        } else if (dir === 'down') {
          gameSound.playNavigate();
          setNavZone('sub_filters');
          setFocusedSubIdx(Math.max(0, subFilterList.indexOf(subFilter)));
        }
      }
    },
    onConfirm: () => {
      if (route.screen !== 'library' || isSearchOpen || navZone === 'carousel' || navZone === 'group_headers') return;

      if (navZone === 'sub_filters') {
        gameSound.playConfirm();
        setSubFilter(subFilterList[focusedSubIdx]);
        setNavZone('carousel');
      } else if (navZone === 'primary_sorts') {
        gameSound.playConfirm();
        if (focusedPrimaryIdx >= 0 && focusedPrimaryIdx < primarySortList.length) {
          setPrimarySort(primarySortList[focusedPrimaryIdx]);
          setNavZone('carousel');
        } else if (focusedPrimaryIdx === 5) {
          pushOverlay('search');
        } else if (focusedPrimaryIdx === 6) {
          openTab('settings');
        }
      }
    },
    onPrevTab: () => {
      if (route.screen === 'library') {
        gameSound.playTabSwitch();
        setPrimarySort((curr) => {
          const idx = primarySortList.indexOf(curr);
          const next = primarySortList[(idx - 1 + primarySortList.length) % primarySortList.length];
          setFocusedPrimaryIdx(primarySortList.indexOf(next));
          return next;
        });
      }
    },
    onNextTab: () => {
      if (route.screen === 'library') {
        gameSound.playTabSwitch();
        setPrimarySort((curr) => {
          const idx = primarySortList.indexOf(curr);
          const next = primarySortList[(idx + 1) % primarySortList.length];
          setFocusedPrimaryIdx(primarySortList.indexOf(next));
          return next;
        });
      }
    },
    onPageUp: () => {
      if (route.screen === 'library') {
        gameSound.playTabSwitch();
        setSubFilter((curr) => {
          const idx = subFilterList.indexOf(curr);
          const next = subFilterList[(idx - 1 + subFilterList.length) % subFilterList.length];
          setFocusedSubIdx(subFilterList.indexOf(next));
          return next;
        });
      }
    },
    onPageDown: () => {
      if (route.screen === 'library') {
        gameSound.playTabSwitch();
        setSubFilter((curr) => {
          const idx = subFilterList.indexOf(curr);
          const next = subFilterList[(idx + 1) % subFilterList.length];
          setFocusedSubIdx(subFilterList.indexOf(next));
          return next;
        });
      }
    },
  });

  const getContextualHints = (): ControllerHintItem[] => {
    if (route.screen === 'library') {
      if (navZone === 'group_headers') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: '←/→', label: 'Skip Group' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Enter Group' },
          { gamepadBtn: 'D-Pad', keyboardKey: '↑', label: 'Sub-Filters' },
        ];
      }
      if (navZone === 'primary_sorts') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Navigate' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
          { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        ];
      }
      if (navZone === 'sub_filters') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Navigate' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Apply Filter' },
          { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        ];
      }
      return [
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
        { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Browse' },
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Confirm' },
        { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        { gamepadBtn: 'Y', keyboardKey: '/', label: 'Search' },
      ];
    }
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

      {/* Modern Game Header when browsing library */}
      {route.screen === 'library' && (
        <TopGameBar
          primarySort={primarySort}
          onSelectPrimarySort={(sort) => {
            setPrimarySort(sort);
            setNavZone('carousel');
          }}
          subFilter={subFilter}
          onSelectSubFilter={(filter) => {
            setSubFilter(filter);
            setNavZone('carousel');
          }}
          mics={mics}
          onOpenSettings={() => openTab('settings')}
          onOpenSearch={() => pushOverlay('search')}
          focusedZone={navZone}
          focusedPrimaryIdx={focusedPrimaryIdx}
          focusedSubIdx={focusedSubIdx}
        />
      )}

      {/* Main Screen Content */}
      <main className="flex-1 flex overflow-hidden relative z-10 pb-10">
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
                resultId: `result-${Date.now()}`,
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
        ) : route.screen === 'library' ? (
          <SongSelectionStage
            songs={songs}
            mics={mics}
            players={players}
            pitchDifficulty={pitchDifficulty}
            onChangePitchDifficulty={handlePitchDifficultyChange}
            onRefreshLibrary={loadSongs}
            primarySort={primarySort}
            subFilter={subFilter}
            onSelectSubFilter={(filter) => {
              setSubFilter(filter);
              setNavZone('carousel');
            }}
            onSelectSongForReady={(song) => {
              setNavZone('carousel');
              openGetReady(song.id, song);
            }}
            isSearchOpen={isSearchOpen}
            onOpenSearch={() => pushOverlay('search')}
            onCloseSearch={popOverlay}
            focusedZone={navZone}
            onZoneChange={setNavZone}
            onRequestFocusCarousel={() => {
              if (navZone !== 'carousel') {
                setNavZone('carousel');
              }
            }}
          />
        ) : route.screen === 'get-ready' && route.summary ? (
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
            />
          </ScopeProvider>
        )}
      </main>

      {/* Bottom Contextual Console Hint Bar */}
      {route.screen === 'library' && (
        <ControllerHintBar hints={getContextualHints()} />
      )}
      {route.screen === 'settings' && (
        <ControllerHintBar hints={getContextualHints()} />
      )}
    </>
  );
}
