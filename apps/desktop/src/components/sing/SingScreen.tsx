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
    frames,
    missingMics,
    isPaused,
    keyShift,
    timeline,
    videoStreamUrl,
    pause,
    resume,
    seek,
    finish,
    exit,
  } = session;

  const layoutSingers: LayoutSinger[] = useMemo(() => {
    return setup.singers.map((s, idx) => {
      const micNum =
        s.mic && typeof (s.mic as any).number === 'number'
          ? (s.mic as any).number
          : s.mic?.id?.match(/\d+/)
          ? parseInt(s.mic.id.match(/\d+/)![0], 10)
          : idx + 1;
      return {
        micNumber: micNum,
        partIndex: s.trackNumber > 0 ? s.trackNumber - 1 : idx,
        name: s.player?.name || `Player ${idx + 1}`,
        color: s.player?.color || s.mic?.color || 'cyan',
      };
    });
  }, [setup.singers]);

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

  useAction(
    'confirm',
    () => {
      if (activeGap) {
        handleSkip();
      }
    },
    { scope: 'sing' }
  );

  return (
    <ScopeProvider name={isPaused ? 'sing-pause' : 'sing'}>
      <div
        data-screen="sing"
        className="relative w-full h-full overflow-hidden select-none bg-[#07051A]"
      >
        {/* Video or Blurred Cover Backdrop */}
        <VideoBackdrop
          summary={setup.summary}
          videoStreamUrl={videoStreamUrl}
          isPlaying={!isPaused}
        />

        {/* Highway Canvas: lanes, notes, pointers */}
        <HighwayCanvas
          layout={layout}
          song={setup.song}
          positionMs={positionMs}
          frames={frames}
          keyShift={keyShift}
        />

        {/* Lyrics */}
        <SingLyrics
          layout={layout}
          song={setup.song}
          positionMs={positionMs}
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
          onSkip={activeGap ? handleSkip : undefined}
        />

        {/* Pause Menu */}
        {isPaused ? (
          <SingPause
            summary={setup.summary}
            onResume={resume}
            onExit={exit}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}
