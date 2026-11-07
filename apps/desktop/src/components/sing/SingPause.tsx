import { useState, useEffect, useCallback, useMemo } from 'react';
import { Menu, Overlay, Stepper, Slider, HintBar, type MenuItem, type Hint } from '../../design-system';
import { useAction } from '../../input';
import { useSettings } from '../../hooks/useSettings';
import { setMediaVocalVolume } from '../../services/api';
import type { SongSummary, Song } from '../../types';
import type { AutoPauseState } from './useSingSession';

export interface SingPauseProps {
  summary: SongSummary;
  song: Song;
  autoPauseState?: AutoPauseState;
  keyShift: number;
  initialVocalVolume: number;
  hasVocals: boolean;
  onResume: (appliedKeyShift?: number) => void;
  onRestart: () => void;
  onEndSong: () => void;
  onQuit: () => void;
}

type DialogMode = 'pause' | 'confirmRestart' | 'confirmQuit' | 'autoMic' | 'autoOut';

export function SingPause({
  summary,
  song: _song,
  autoPauseState,
  keyShift,
  initialVocalVolume,
  hasVocals,
  onResume,
  onRestart,
  onEndSong,
  onQuit,
}: SingPauseProps) {
  const { updateSettings } = useSettings();

  const [dialogMode, setDialogMode] = useState<DialogMode>(() => {
    if (autoPauseState?.type === 'mic') return 'autoMic';
    if (autoPauseState?.type === 'output') return 'autoOut';
    return 'pause';
  });

  // Keep dialogMode in sync with autoPauseState
  useEffect(() => {
    if (autoPauseState?.type === 'mic') {
      setDialogMode('autoMic');
    } else if (autoPauseState?.type === 'output') {
      setDialogMode('autoOut');
    }
  }, [autoPauseState]);

  const [focusedIndex, setFocusedIndex] = useState(0);
  const [pendingKey, setPendingKey] = useState(keyShift);
  const [guideVol, setGuideVol] = useState(initialVocalVolume);

  // Reset focus on dialog mode changes
  useEffect(() => {
    setFocusedIndex(0);
  }, [dialogMode]);

  const handleVolChange = useCallback(
    (volPct: number) => {
      const vol = Math.max(0, Math.min(1, volPct / 100));
      setGuideVol(vol);
      setMediaVocalVolume(vol).catch(() => {});
      updateSettings({ guide_vocal_volume: vol }).catch(() => {});
    },
    [updateSettings]
  );

  const handleResume = useCallback(() => {
    onResume(pendingKey);
  }, [onResume, pendingKey]);

  // B, Esc, Backspace, right-click and a backdrop click all land here, through the Overlay. A
  // confirmation goes back to the pause menu; everything else resumes.
  const handleBack = useCallback(() => {
    if (dialogMode === 'confirmRestart' || dialogMode === 'confirmQuit') {
      setDialogMode('pause');
    } else {
      handleResume();
    }
  }, [dialogMode, handleResume]);

  // Build items and dialog content
  const { title, subtitle, items, note } = useMemo(() => {
    if (dialogMode === 'confirmQuit') {
      const it: MenuItem[] = [
        {
          label: 'Keep singing',
          primary: true,
          onClick: () => setDialogMode('pause'),
        },
        {
          label: 'Quit to library',
          onClick: onQuit,
        },
      ];
      return {
        title: 'Quit without saving scores?',
        subtitle: null,
        items: it,
        note: null,
      };
    }

    if (dialogMode === 'confirmRestart') {
      const it: MenuItem[] = [
        {
          label: 'Keep singing',
          primary: true,
          onClick: () => setDialogMode('pause'),
        },
        {
          label: 'Restart song',
          onClick: onRestart,
        },
      ];
      return {
        title: 'Restart the song?',
        subtitle: 'Scores so far are lost.',
        items: it,
        note: null,
      };
    }

    if (dialogMode === 'autoMic') {
      const isBack = autoPauseState?.type === 'mic' && autoPauseState.isBack;
      const micNum = autoPauseState?.type === 'mic' ? autoPauseState.micNumber : 1;
      const it: MenuItem[] = [
        {
          label: isBack ? 'Continue' : `Continue without Mic ${micNum}`,
          primary: true,
          onClick: handleResume,
        },
        {
          label: 'End song',
          onClick: onEndSong,
        },
      ];
      return {
        title: isBack ? `Mic ${micNum} is back` : `Mic ${micNum} disconnected`,
        subtitle: isBack
          ? `Scoring continues on Mic ${micNum}.`
          : 'Plug it back in or continue without it.',
        items: it,
        note: null,
      };
    }

    if (dialogMode === 'autoOut') {
      const it: MenuItem[] = [
        {
          label: 'Try again',
          primary: true,
          onClick: handleResume,
        },
        {
          label: 'End song',
          onClick: onEndSong,
        },
      ];
      return {
        title: 'No sound output',
        subtitle: 'The speakers or TV stopped responding. Check the connection, then try again.',
        items: it,
        note: null,
      };
    }

    // Default: 'pause'
    const it: MenuItem[] = [
      {
        label: 'Resume',
        primary: true,
        onClick: handleResume,
      },
      {
        label: 'Restart song',
        onClick: () => setDialogMode('confirmRestart'),
      },
      {
        label: 'Key',
        control: (
          <Stepper
            value={pendingKey}
            min={-6}
            max={6}
            onChange={setPendingKey}
            focused={focusedIndex === 2}
          />
        ),
      },
    ];

    if (hasVocals) {
      it.push({
        label: 'Guide vocal',
        control: (
          <Slider
            value={Math.round(guideVol * 100)}
            min={0}
            max={100}
            step={10}
            onChange={handleVolChange}
            format={(v) => `${v}%`}
            focused={focusedIndex === 3}
          />
        ),
      });
    }

    it.push(
      {
        label: 'End song',
        onClick: onEndSong,
      },
      {
        label: 'Quit to library',
        onClick: () => setDialogMode('confirmQuit'),
      }
    );

    const noteText =
      pendingKey !== keyShift
        ? 'The new key applies when you resume, from the start of this line.'
        : '';

    return {
      title: 'Paused',
      subtitle: `${summary.title} — ${summary.artist}`,
      items: it,
      note: noteText,
    };
  }, [
    dialogMode,
    autoPauseState,
    pendingKey,
    keyShift,
    guideVol,
    hasVocals,
    focusedIndex,
    summary.title,
    summary.artist,
    handleResume,
    handleVolChange,
    onRestart,
    onEndSong,
    onQuit,
  ]);

  // Input actions in sing-pause scope
  useAction(
    'move',
    (dir) => {
      if (dir === 'up') {
        setFocusedIndex((prev) => Math.max(0, prev - 1));
      } else if (dir === 'down') {
        setFocusedIndex((prev) => Math.min(items.length - 1, prev + 1));
      } else if (dir === 'left') {
        const item = items[focusedIndex];
        if (item?.label === 'Key') {
          setPendingKey((k) => Math.max(-6, k - 1));
        } else if (item?.label === 'Guide vocal') {
          handleVolChange(Math.max(0, Math.round(guideVol * 100) - 10));
        }
      } else if (dir === 'right') {
        const item = items[focusedIndex];
        if (item?.label === 'Key') {
          setPendingKey((k) => Math.min(6, k + 1));
        } else if (item?.label === 'Guide vocal') {
          handleVolChange(Math.min(100, Math.round(guideVol * 100) + 10));
        }
      }
    },
    { scope: 'sing-pause' }
  );

  useAction(
    'confirm',
    () => {
      const item = items[focusedIndex];
      if (item && !item.control && item.onClick) {
        item.onClick();
      }
    },
    { scope: 'sing-pause' }
  );

  useAction(
    'menu',
    () => {
      if (dialogMode === 'pause') {
        handleResume();
      }
    },
    { scope: 'sing-pause' }
  );

  // Additional keyboard triggers: Space and P resume when in pause menu. The input router maps
  // Space to confirm, so take the key first (capture) and stop it there: otherwise Space on
  // "Restart song" would open the confirmation and resume at the same time.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (dialogMode === 'pause') {
        if (e.key === ' ' || e.key === 'p' || e.key === 'P') {
          e.preventDefault();
          e.stopImmediatePropagation();
          handleResume();
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [dialogMode, handleResume]);

  // Hint bar hints
  const hints: Hint[] = useMemo(() => {
    const curItem = items[focusedIndex];
    if (dialogMode === 'pause') {
      if (curItem?.control) {
        return [
          { label: 'Change', action: 'move' },
          { label: 'Resume', action: 'back' },
        ];
      }
      return [
        { label: 'Select', action: 'confirm' },
        { label: 'Resume', action: 'back' },
      ];
    }
    if (dialogMode === 'confirmRestart' || dialogMode === 'confirmQuit') {
      return [
        { label: 'Select', action: 'confirm' },
        { label: 'Cancel', action: 'back' },
      ];
    }
    // autoMic, autoOut: Enter/A selects the focused item (Continue without Mic / Try again / End song)
    return [
      { label: 'Select', action: 'confirm' },
    ];
  }, [dialogMode, items, focusedIndex]);

  return (
    <Overlay
      title={title}
      scope="sing-pause"
      onClose={handleBack}
      className="bg-black/86"
    >
      <div className="w-[680px]">
        <Menu
          title={title}
          subtitle={subtitle}
          items={items}
          focusedIndex={focusedIndex}
          note={note}
          onItemFocus={setFocusedIndex}
          onClose={handleBack}
        />
      </div>

      {/* Hints bar in safe area */}
      <div className="absolute left-[96px] right-[96px] bottom-[44px] flex items-center z-10 pointer-events-none">
        <HintBar hints={hints} />
      </div>
    </Overlay>
  );
}
