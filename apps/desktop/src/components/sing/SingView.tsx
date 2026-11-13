import { useEffect, useMemo, useState, useCallback, useContext } from 'react';
import { ScopeProvider, useAction } from '../../input';
import { StageSizeContext } from '../../design-system';
import { useSource } from '../../lib/source';
import { computeSingLayout, type LaneMode, type LayoutPart, type LayoutSinger } from './singLayout';
import { HighwayCanvas } from './HighwayCanvas';
import { SingHud } from './SingHud';
import { SingLyrics } from './SingLyrics';
import { SongOverview } from './SongOverview';
import { VideoBackdrop } from './VideoBackdrop';
import { SingPause } from './SingPause';
import type { SingSong, SingSongSummary, SingTimelineModel } from './singModel';
import type { AutoPauseState, SingSource } from './singSource';

/**
 * The Sing screen as a View (doc-4, bd-p2.30.7). It draws the song from props and a SingSource and
 * reports each player action through a callback. It reaches no IPC, services, shell state or settings,
 * so the workbench can show it with scripted data. The container (SingScreen) runs the session and
 * the settings. Focus and input live here, as they always did.
 */

export interface SingViewProps {
  summary: SingSongSummary;
  song: SingSong;
  timeline: SingTimelineModel | null;
  /** Parts in song order, and the singers in them. */
  parts: LayoutPart[];
  singers: LayoutSinger[];
  laneMode: LaneMode;
  /** Live data: clock, position, pitch frames, scores and ratings. */
  source: SingSource;
  missingMics: Set<number>;
  /** The video's stream or file URL, or null for the background: a song with no video, or video off. */
  videoStreamUrl: string | null;
  /** The Settings "video default". */
  videoEnabled: boolean;
  reduceMotion: boolean;
  /** The Settings "Line rating messages". */
  showRatings: boolean;
  keyShift: number;
  isPaused: boolean;
  autoPauseState: AutoPauseState;
  /** Where the count-in ends, in song time, or null when no count-in runs. */
  countUntilMs: number | null;
  /** The song plays over a separate vocal track, so the Guide vocal row shows. */
  hasVocals: boolean;
  guideVocalVolume: number;
  onPause: () => void;
  /** Resume with the key the pause menu chose. */
  onResume: (appliedKeyShift?: number) => void;
  onSeek: (positionMs: number) => void;
  /** End song: save the score and go to Results. */
  onFinish: () => void;
  /** Sing again: restart from the beginning. */
  onRestart: () => void;
  /** Quit to library without saving. */
  onQuit: () => void;
  onGuideVocalChange: (vol: number) => void;
}

const STAGE_W = 1920;
const STAGE_H = 1080;

/** Measures the stage the way Stage scales it: the box in the workbench, the window in the app. */
function useStageDimensions() {
  const box = useContext(StageSizeContext);
  const measure = () => {
    const w = box ? box.width : window.innerWidth;
    const h = box ? box.height : window.innerHeight;
    const scale = Math.min(w / STAGE_W, h / STAGE_H) || 1;
    return { width: w / scale, height: h / scale };
  };
  const [dimensions, setDimensions] = useState(measure);

  useEffect(() => {
    if (box) return;
    const handleResize = () => {
      const w = window.innerWidth;
      const h = window.innerHeight;
      if (!w || !h) return;
      const scale = Math.min(w / STAGE_W, h / STAGE_H);
      setDimensions({ width: w / scale, height: h / scale });
    };
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [box?.width, box?.height]);

  return dimensions;
}

export function SingView({
  summary,
  song,
  timeline,
  parts,
  singers,
  laneMode,
  source,
  missingMics,
  videoStreamUrl,
  videoEnabled,
  reduceMotion,
  showRatings,
  keyShift,
  isPaused,
  autoPauseState,
  countUntilMs,
  hasVocals,
  guideVocalVolume,
  onPause,
  onResume,
  onSeek,
  onFinish,
  onRestart,
  onQuit,
  onGuideVocalChange,
}: SingViewProps) {
  const dimensions = useStageDimensions();
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);

  const layout = useMemo(
    () =>
      computeSingLayout({
        parts,
        singers,
        laneMode,
        stageWidth: dimensions.width,
        stageHeight: dimensions.height,
      }),
    [parts, singers, laneMode, dimensions]
  );

  // The count-in is 3 s long, so it never shows more than 3: a playhead reported a moment
  // before the seek target (or a tick from before the seek) used to show a 4.
  const countRemaining = countUntilMs
    ? Math.min(3, Math.max(0, Math.ceil((countUntilMs - positionMs) / 1000)))
    : 0;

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
      onFinish();
    } else {
      onSeek(activeGap.landing_ms ?? activeGap.end_ms - 3000);
    }
  }, [activeGap, onFinish, onSeek]);

  // Input actions during singing (when not paused)
  useAction('pause', () => onPause(), { scope: 'sing' });
  useAction('menu', () => onPause(), { scope: 'sing' });
  useAction('back', () => onPause(), { scope: 'sing' });

  const isOverlayOpen = isPaused || autoPauseState != null;

  // Keyboard Space key pauses during song
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === ' ' || e.key === 'Space') {
        if (!isPaused && !autoPauseState) {
          e.preventDefault();
          onPause();
        }
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [isPaused, autoPauseState, onPause]);

  useAction(
    'move',
    (dir) => {
      if (dir === 'left') {
        onSeek(Math.max(0, positionMs - 5000));
      } else if (dir === 'right') {
        onSeek(Math.min(durationMs, positionMs + 5000));
      }
    },
    { scope: 'sing' }
  );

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
          summary={summary}
          videoStreamUrl={videoStreamUrl}
          isPlaying={!isPaused}
          clock={source.clock}
          videoEnabled={videoEnabled}
          reduceMotion={reduceMotion}
        />

        {/* Highway Canvas: lanes, notes, pointers */}
        <HighwayCanvas
          layout={layout}
          song={song}
          source={source}
          missingMics={missingMics}
          keyShift={keyShift}
          reduceMotion={reduceMotion}
        />

        {/* Lyrics */}
        <SingLyrics layout={layout} song={song} source={source} timeline={timeline} />

        {/* Song Overview strip */}
        <SongOverview layout={layout.overview} song={song} source={source} onSeek={onSeek} />

        {/* HUD: Score bar, Time chip, Title, Skip button */}
        <SingHud
          layout={layout}
          summary={summary}
          song={song}
          source={source}
          missingMics={missingMics}
          timeline={timeline}
          isPaused={isOverlayOpen}
          onSkip={isSkipAllowed ? handleSkip : undefined}
          showRatings={showRatings}
          reduceMotion={reduceMotion}
        />

        {/* Count-in over first lane */}
        {countRemaining > 0 && !isOverlayOpen ? (
          <div
            className="absolute left-0 w-full text-center pointer-events-none select-none z-30 font-display font-extrabold text-[220px] text-[#F5F2FA] leading-none drop-shadow-[0_6px_40px_rgba(13,11,20,0.75)]"
            style={{
              top: Math.max(
                160,
                (layout.lanes[0]?.y ?? 160) + ((layout.lanes[0]?.h ?? 300) - 220) / 2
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
            summary={summary}
            autoPauseState={autoPauseState}
            keyShift={keyShift}
            initialVocalVolume={guideVocalVolume}
            hasVocals={hasVocals}
            onResume={onResume}
            onRestart={onRestart}
            onEndSong={onFinish}
            onQuit={onQuit}
            onGuideVocalChange={onGuideVocalChange}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}
