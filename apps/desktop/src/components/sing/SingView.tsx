import { useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { ScopeProvider, useAction, useIdleCursor } from '../../input';
import { StageSizeContext } from '../../design-system/encore';
import { useSource } from '../../lib/source';
import { computeSingLayout } from './singLayout';
import { VideoBackdrop } from './VideoBackdrop';
import type { LaneMode, LayoutPart, LayoutSinger } from './singLayout';
import type { SingSong, SingSongSummary, SingTimelineModel } from './singModel';
import type { AutoPauseState, SingSource } from './singSource';
import { cx } from '../../design-system/encore';
import { HighwayCanvas } from './HighwayCanvas';
import { SingLyrics } from './SingLyrics';
import { ScoreBar, SkipOffer, SongOverview, SongTitle } from './SingHud';
import { SingPause } from './SingPause';
import { withSongEnd } from './songEnd';
import { FinaleSparkles } from './FinaleSparkles';
import { crossedFinale, lastNoteEnd } from './finale';
import { micHex } from '../../design-system/lib';
import './sing.css';

/*
 * The Sing screen as a View, in Encore's language. It draws from props and a SingSource and
 * reports each player action through a callback; it reaches no IPC, services, shell state or settings. It keeps
 * singLayout, the timing and the input: pause on
 * Menu, B or Space, ◀ ▶ seek 5 s, A skips an intro, a break or the song's end. What changes is the drawing: Encore's
 * highway, score pills, overview, lyrics and pause menu.
 *
 * The singing screen has no grain and no song colour (2026-11-14): with the cover art gone there is nothing for
 * the colour to refer to, so the stage is plain warm black (or the video) and everything sung is ivory. Lanes are
 * combined (one per part, its singers sharing it) or split (one per singer), the game's laneMode.
 */

/** 'video' shows the song's video, or its blurred cover when the song has none. */
export type EncoreSingBackdrop = 'video' | 'cover' | 'stage';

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
  /** The song has a video whose stream is still opening: the backdrop waits for it, not showing the cover. */
  videoPending?: boolean;
  /** The Settings "video default". */
  videoEnabled: boolean;
  reduceMotion: boolean;
  /** The Settings "Line rating messages". */
  showRatings: boolean;
  keyShift: number;
  isPaused: boolean;
  /** A seek is waiting for the live split: the song and the video hold at the seek point, a spinner shows. */
  waitingForSplit?: boolean;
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
  /** How loud the mics play through the speakers, 0 to 1; 0 is off. */
  singersVolume: number;
  /** Changes how loud the mics play through the speakers. */
  onSingersVolumeChange: (vol: number) => void;
  /** What is behind the lanes: the song's video (its blurred cover when there is none) or Encore's plain stage. */
  backdrop?: EncoreSingBackdrop;
  /** Hold every motion (a canvas frame). */
  still?: boolean;
}

const STAGE_W = 1920;
const STAGE_H = 1080;

/** The stage the way Stage scales it: a preview's box, or the window in the app (as SingView measures it). */
function useStageDimensions() {
  const box = useContext(StageSizeContext);
  const measure = () => {
    const w = box ? box.width : window.innerWidth;
    const h = box ? box.height : window.innerHeight;
    const scale = Math.min(w / STAGE_W, h / STAGE_H) || 1;
    return { width: w / scale, height: h / scale };
  };
  const [dims, setDims] = useState(measure);
  useEffect(() => {
    setDims(measure());
    if (box) return;
    const onResize = () => setDims(measure());
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [box?.width, box?.height]);
  return dims;
}

export function SingView(props: SingViewProps) {
  const {
    summary,
    song,
    timeline,
    parts,
    singers,
    laneMode,
    source,
    missingMics,
    videoStreamUrl,
    videoPending,
    videoEnabled,
    reduceMotion,
    showRatings,
    keyShift,
    isPaused,
    waitingForSplit = false,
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
    singersVolume,
    onSingersVolumeChange,
    backdrop = 'video',
    still,
  } = props;
  const dims = useStageDimensions();
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);

  const layout = useMemo(
    () => computeSingLayout({ parts, singers, laneMode, stageWidth: dims.width, stageHeight: dims.height }),
    [parts, singers, laneMode, dims]
  );

  const countRemaining = countUntilMs ? Math.min(3, Math.max(0, Math.ceil((countUntilMs - positionMs) / 1000))) : 0;

  // The song's end (music after the last note) counts as an outro, so it can be skipped like a break.
  const fullTimeline = useMemo(() => withSongEnd(timeline, song, durationMs), [timeline, song, durationMs]);

  const activeGap = useMemo(
    () =>
      fullTimeline?.gaps.find(
        (g) => positionMs >= g.start_ms && positionMs < g.end_ms && (g.kind === 'outro' || g.end_ms - positionMs > 4000)
      ) ?? null,
    [fullTimeline, positionMs]
  );
  const skip = useCallback(() => {
    if (!activeGap) return;
    if (activeGap.kind === 'outro') onFinish();
    else onSeek(activeGap.landing_ms ?? activeGap.end_ms - 3000);
  }, [activeGap, onFinish, onSeek]);

  // The finale: sparkles once playback passes the song's last note (a seek past it doesn't count).
  const finaleMs = useMemo(() => lastNoteEnd(song), [song]);
  const lastPosition = useRef(positionMs);
  const [finale, setFinale] = useState(0);
  useEffect(() => {
    const prev = lastPosition.current;
    lastPosition.current = positionMs;
    if (crossedFinale(prev, positionMs, finaleMs)) setFinale((n) => n + 1);
  }, [positionMs, finaleMs]);
  const finaleLanes = useMemo(() => layout.lanes.filter((l) => l.kind !== 'dim'), [layout]);
  const finaleColors = useMemo(() => singers.map((s) => micHex(s.color ?? 'grey')), [singers]);

  const firstLineMs = useMemo(() => {
    let min: number | null = null;
    for (const p of song.parts)
      for (const l of p.lines) if (l.notes.length > 0 && (min === null || l.start_ms < min)) min = l.start_ms;
    return min;
  }, [song]);
  const showTitle = positionMs < 4000 && (firstLineMs === null || firstLineMs - positionMs > 1000);

  const overlayOpen = isPaused || autoPauseState != null;
  const canSkip = !overlayOpen && !waitingForSplit && Boolean(activeGap);
  // While singing a still mouse fades from view after 3 s; the pause menu keeps it.
  useIdleCursor(3000, !overlayOpen);

  useAction('pause', () => onPause(), { scope: 'sing' });
  useAction('menu', () => onPause(), { scope: 'sing' });
  useAction('back', () => onPause(), { scope: 'sing' });
  useAction(
    'move',
    (dir) => {
      if (dir === 'left') onSeek(Math.max(0, positionMs - 5000));
      else if (dir === 'right') onSeek(Math.min(durationMs, positionMs + 5000));
    },
    { scope: 'sing' }
  );
  useAction('confirm', () => canSkip && skip(), { scope: 'sing' });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.key === ' ' || e.key === 'Space') && !overlayOpen) {
        e.preventDefault();
        onPause();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [overlayOpen, onPause]);

  const motionless = still || reduceMotion;

  return (
    <ScopeProvider name={overlayOpen ? 'sing-pause' : 'sing'}>
      <div
        data-screen="sing"
        className={cx('enc encs', motionless && 'is-still', `is-${backdrop}`, overlayOpen && 'is-paused')}
        data-bg="plain"
      >
        {backdrop !== 'stage' ? (
          <div className="encs-backdrop">
            <VideoBackdrop
              summary={summary}
              videoStreamUrl={backdrop === 'video' ? videoStreamUrl : null}
              isPlaying={!isPaused && !waitingForSplit}
              clock={source.clock}
              videoEnabled={videoEnabled && backdrop === 'video'}
              videoPending={backdrop === 'video' && !!videoPending}
              reduceMotion={motionless}
            />
            <div className="encs-veil" />
          </div>
        ) : null}

        <HighwayCanvas
          layout={layout}
          song={song}
          source={source}
          missingMics={missingMics}
          keyShift={keyShift}
          reduceMotion={motionless}
        />
        <SingLyrics layout={layout} song={song} source={source} timeline={fullTimeline} />
        <SongOverview layout={layout} song={song} source={source} onSeek={onSeek} />
        <ScoreBar layout={layout} source={source} missingMics={missingMics} showRatings={showRatings} />
        <SongTitle summary={summary} shown={showTitle} />
        {motionless ? null : (
          <FinaleSparkles
            burst={finale}
            lanes={finaleLanes}
            stage={{ width: layout.stageWidth, height: layout.stageHeight }}
            colors={finaleColors}
          />
        )}
        {canSkip && activeGap ? <SkipOffer gap={activeGap} onSkip={skip} /> : null}

        {countRemaining > 0 && !overlayOpen ? (
          <div
            className="encs-count"
            style={{ top: Math.max(160, (layout.lanes[0]?.y ?? 160) + ((layout.lanes[0]?.h ?? 300) - 220) / 2) }}
            aria-live="polite"
          >
            {countRemaining}
          </div>
        ) : null}

        {waitingForSplit && !overlayOpen ? (
          <div className="encs-wait" role="status" aria-label="Waiting for the vocal split">
            <div className="encs-wait-box">
              <div className="encs-wait-spin" />
              <div className="encs-wait-label">Separating vocals…</div>
            </div>
          </div>
        ) : null}

        {overlayOpen ? (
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
            initialSingersVolume={singersVolume}
            onSingersVolumeChange={onSingersVolumeChange}
          />
        ) : null}
      </div>
    </ScopeProvider>
  );
}
