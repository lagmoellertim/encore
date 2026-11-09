import { useMemo, useState, useEffect, useCallback } from 'react';
import type { SingSetup } from '../../shell/types';
import { useSettings } from '../../hooks/useSettings';
import { ScopeProvider, useAction } from '../../input';
import { useSingSession } from './useSingSession';
import {
  computeSingLayout,
  type LayoutPart,
  type LayoutSinger,
} from './singLayout';
import { HighwayCanvas } from './HighwayCanvas';
import { SingHud } from './SingHud';
import { SingLyrics } from './SingLyrics';
import { SongOverview } from './SongOverview';
import { VideoBackdrop } from './VideoBackdrop';
import { SingPause } from './SingPause';

export interface SingScreenProps {
  setup: SingSetup;
}

const STAGE_W = 1920;
const STAGE_H = 1080;

function useStageDimensions() {
  const [dimensions, setDimensions] = useState(() => {
    if (typeof window === 'undefined') {
      return { width: STAGE_W, height: STAGE_H };
    }
    const scale = Math.min(window.innerWidth / STAGE_W, window.innerHeight / STAGE_H) || 1;
    return {
      width: window.innerWidth / scale,
      height: window.innerHeight / scale,
    };
  });

  useEffect(() => {
    const handleResize = () => {
      const w = window.innerWidth;
      const h = window.innerHeight;
      if (!w || !h) return;
      const scale = Math.min(w / STAGE_W, h / STAGE_H);
      setDimensions({
        width: w / scale,
        height: h / scale,
      });
    };
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  }, []);

  return dimensions;
}

export function SingScreen({ setup }: SingScreenProps) {
  const { settings } = useSettings();
  const dimensions = useStageDimensions();

  const session = useSingSession(setup);

  const {
    positionMs,
    durationMs,
    scores,
    ratings,
    clock,
    framesRef,
    frameLogRef,
    missingMics,
    isPaused,
    autoPauseState,
    countUntilMs,
    keyShift,
    timeline,
    videoStreamUrl,
    pause,
    resume,
    restart,
    seek,
    finish,
    exit,
  } = session;

  const hasVocals = session.guideVocal;

  // The count-in is 3 s long, so it never shows more than 3: a playhead reported a moment
  // before the seek target (or a tick from before the seek) used to show a 4.
  const countRemaining = countUntilMs
    ? Math.min(3, Math.max(0, Math.ceil((countUntilMs - positionMs) / 1000)))
    : 0;

  const layoutSingers: LayoutSinger[] = useMemo(() => {
    const numSongParts = setup.song.parts?.length || 1;
    if (setup.slots) {
      return setup.slots.map((s) => {
        const matchingSinger = setup.singers?.find((si) => {
          const micNum =
            si.mic && typeof (si.mic as any).number === 'number'
              ? (si.mic as any).number
              : si.mic?.id?.match(/\d+/)
              ? parseInt(si.mic.id.match(/\d+/)![0], 10)
              : undefined;
          return micNum === s.mic_number;
        });
        const partIndex = Math.min(Math.max(0, s.part_index), numSongParts - 1);
        const name = s.singer.type === 'named' ? s.singer.name : 'Guest';
        const color = matchingSinger?.player?.color || matchingSinger?.mic?.color || 'cyan';
        return {
          micNumber: s.mic_number,
          partIndex,
          name,
          color,
        };
      });
    }
    return setup.singers.map((s, idx) => {
      const micNum =
        s.mic && typeof (s.mic as any).number === 'number'
          ? (s.mic as any).number
          : s.mic?.id?.match(/\d+/)
          ? parseInt(s.mic.id.match(/\d+/)![0], 10)
          : idx + 1;
      const rawPart = s.trackNumber > 0 ? s.trackNumber - 1 : 0;
      const partIndex = Math.min(Math.max(0, rawPart), numSongParts - 1);
      return {
        micNumber: micNum,
        partIndex,
        name: s.player?.name || `Player ${idx + 1}`,
        color: s.player?.color || s.mic?.color || 'cyan',
      };
    });
  }, [setup.slots, setup.singers, setup.song.parts]);

  const layoutParts: LayoutPart[] = useMemo(() => {
    if (setup.song.parts && setup.song.parts.length > 0) {
      return setup.song.parts.map((p, idx) => ({
        index: idx,
        name: p.name || `Part ${String.fromCharCode(65 + idx)}`,
      }));
    }
    return [{ index: 0, name: 'Part A' }];
  }, [setup.song.parts]);

  const layout = useMemo(() => {
    return computeSingLayout({
      parts: layoutParts,
      singers: layoutSingers,
      laneMode: (settings.lane_mode as any) || 'part',
      stageWidth: dimensions.width,
      stageHeight: dimensions.height,
    });
  }, [layoutParts, layoutSingers, settings.lane_mode, dimensions]);

  // Skip handling
  const activeGap = useMemo(() => {
    if (!timeline?.gaps) return null;
    return (
      timeline.gaps.find(
        (g) =>
          positionMs >= g.start_ms &&
          positionMs < g.end_ms &&
          (g.kind === 'outro' || g.end_ms - positionMs > 4000)
      ) || null
    );
  }, [timeline, positionMs]);

  const handleSkip = useCallback(() => {
    if (!activeGap) return;
    if (activeGap.kind === 'outro') {
      finish();
    } else {
      seek(activeGap.landing_ms ?? (activeGap.end_ms - 3000));
    }
  }, [activeGap, finish, seek]);

  // Input actions during singing (when not paused)
  useAction('pause', () => pause(), { scope: 'sing' });
  useAction('menu', () => pause(), { scope: 'sing' });
  useAction('back', () => pause(), { scope: 'sing' });

  // Keyboard Space key pauses during song
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === ' ' || e.key === 'Space') {
        if (!isPaused && !autoPauseState) {
          e.preventDefault();
          pause();
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isPaused, autoPauseState, pause]);

  useAction(
    'move',
    (dir) => {
      if (dir === 'left') {
        seek(Math.max(0, positionMs - 5000));
      } else if (dir === 'right') {
        seek(Math.min(durationMs, positionMs + 5000));
      }
    },
    { scope: 'sing' }
  );

  const isOverlayOpen = isPaused || autoPauseState != null;
  const isSkipAllowed = !isOverlayOpen && Boolean(activeGap);

  useAction(
    'confirm',
    () => {
      if (isSkipAllowed) {
        handleSkip();
      }
    },
    { scope: 'sing' }
  );

  return (
    <ScopeProvider name={isOverlayOpen ? 'sing-pause' : 'sing'}>
      <div
        data-screen="sing"
        className="relative w-full h-full overflow-hidden select-none bg-[#07051A]"
      >
        {/* Video or Blurred Cover Backdrop */}
        <VideoBackdrop
          summary={setup.summary}
          videoStreamUrl={videoStreamUrl}
          isPlaying={!isPaused}
          clock={clock}
        />

        {/* Highway Canvas: lanes, notes, pointers */}
        <HighwayCanvas
          layout={layout}
          song={setup.song}
          clock={clock}
          framesRef={framesRef}
          frameLogRef={frameLogRef}
          missingMics={missingMics}
          keyShift={keyShift}
          reduceMotion={Boolean(settings.reduce_motion)}
        />

        {/* Lyrics */}
        <SingLyrics
          layout={layout}
          song={setup.song}
          clock={clock}
          timeline={timeline}
        />

        {/* Song Overview strip */}
        <SongOverview
          layout={layout.overview}
          song={setup.song}
          positionMs={positionMs}
          durationMs={durationMs}
          onSeek={seek}
        />

        {/* HUD: Score bar, Time chip, Title, Skip button */}
        <SingHud
          layout={layout}
          summary={setup.summary}
          song={setup.song}
          positionMs={positionMs}
          durationMs={durationMs}
          scores={scores}
          ratings={ratings}
          missingMics={missingMics}
          timeline={timeline}
          isPaused={isOverlayOpen}
          onSkip={isSkipAllowed ? handleSkip : undefined}
        />

        {/* Count-in over first lane */}
        {countRemaining > 0 && !isOverlayOpen ? (
          <div
            className="absolute left-0 w-full text-center pointer-events-none select-none z-30 font-display font-extrabold text-[220px] text-[#F5F2FA] leading-none drop-shadow-[0_6px_40px_rgba(13,11,20,0.75)]"
            style={{
              top: Math.max(
                160,
                (layout.lanes[0]?.y ?? 160) +
                  ((layout.lanes[0]?.h ?? 300) - 220) / 2
              ),
            }}
            aria-live="polite"
          >
            {countRemaining}
          </div>
        ) : null}

        {/* Pause Menu & Auto-pause Dialog */}
        {isOverlayOpen ? (
          <SingPause
            summary={setup.summary}
            song={setup.song}
            autoPauseState={autoPauseState}
            keyShift={keyShift}
            initialVocalVolume={session.vocalVolume}
            hasVocals={hasVocals}
            onResume={resume}
            onRestart={restart}
            onEndSong={finish}
            onQuit={exit}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}
