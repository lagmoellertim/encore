import { useMemo, useState, useEffect, useRef } from 'react';
import type { SingSongSummary } from './singModel';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import type { SingClock } from './singSource';

export interface VideoBackdropProps {
  summary: SingSongSummary;
  videoStreamUrl?: string | null;
  isPlaying?: boolean;
  /** The heard song position; each video frame shows when its time comes up on it. */
  clock?: SingClock;
  /** The Settings "video default": false shows the cover or the background only. */
  videoEnabled?: boolean;
  /** The Settings "Reduce motion", on top of the system preference. */
  reduceMotion?: boolean;
  /** The song has a video but its stream is not open yet: wait for it on the dark ground, not the cover. */
  videoPending?: boolean;
}

/** A decoded frame waiting for its song time. */
interface QueuedFrame {
  songMs: number;
  bitmap: ImageBitmap;
}

export { computeFittedVideoGeometry, drawSoftBlurFrame, type FittedVideoGeometry } from './videoBackdropUtils';
import {
  computeFittedVideoGeometry,
  detectFrameBars,
  drawSoftBlurFrame,
  drawSoftBlurStill,
  fadeVideoEdges,
  frameCrop,
  mergeFrameBars,
  parseBarsMessage,
  softBlurPixels,
  type FrameBars,
} from './videoBackdropUtils';

const UNKNOWN_BARS: FrameBars = { y: null, x: null };
/** How often a frame is checked for baked-in black bars. */
const BAR_CHECK_MS = 400;
/**
 * How long the first frames wait for the bars measured from the video's keyframes (sent by the
 * app on the video stream) before the bars are measured from the frames as they play instead.
 */
const BAR_SCAN_WAIT_MS = 3000;
/** The cross-fade between the cover (or the dark ground) and the first video frame. */
const FADE_MS = 300;

export function VideoBackdrop({
  summary,
  videoStreamUrl,
  isPlaying = true,
  clock,
  videoEnabled = true,
  reduceMotion: reduceMotionSetting = false,
  videoPending = false,
}: VideoBackdropProps) {
  const clockRef = useRef(clock);
  clockRef.current = clock;
  // Frames arrive about 200 ms early with their song time, and wait here, oldest first.
  const queueRef = useRef<QueuedFrame[]>([]);

  const coverUrl = useMemo(() => {
    return getMediaUrlSync(summary.cover) || null;
  }, [summary.cover]);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const coverCanvasRef = useRef<HTMLCanvasElement | null>(null);
  // How the cover is blurred: through the soft blur like a video frame ('canvas'), or with the CSS
  // filter when the picture can't be read into a canvas ('css'). 'loading' until the picture is in.
  const [coverBlur, setCoverBlur] = useState<'loading' | 'canvas' | 'css'>('loading');
  const blurCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const fgCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const videoElRef = useRef<HTMLVideoElement | null>(null);

  const [containerSize, setContainerSize] = useState({ width: 1920, height: 1080 });
  const containerSizeRef = useRef(containerSize);
  containerSizeRef.current = containerSize;

  const [hasActiveVideo, setHasActiveVideo] = useState(false);
  const fallbackToCover = false;
  // The first video frame is slow to arrive: wait for it on the plain dark ground instead of flashing the
  // cover, and only show the cover when no frame has come after this long (the video is not coming).
  const [gaveUpWaiting, setGaveUpWaiting] = useState(false);
  const fallbackTriggeredRef = useRef(false);

  const backdropStartedRef = useRef(false);
  const pendingBitmapRef = useRef<ImageBitmap | null>(null);
  const activeBitmapRef = useRef<ImageBitmap | null>(null);
  const wsRef = useRef<WebSocket | null>(null);

  // Performance tracking for 60fps & frame times profiling
  const lastFrameTimeRef = useRef<number>(0);
  const lastVideoTimeRef = useRef<number>(-1);
  const lastGeoKeyRef = useRef<string>('');
  const lastBlurAtRef = useRef<number>(0);
  const blendCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const frameDeltasRef = useRef<number[]>([]);
  // Black bars baked into this video's frames, cut off before it is fitted and blurred.
  const barsRef = useRef<FrameBars>(UNKNOWN_BARS);
  // Where the bars come from: the app's keyframe measurement ('scan'), or the frames as they play
  // ('live'). 'waiting' for the measurement: the frames show uncut meanwhile, since a fade-in or a
  // dark first scene measured live reads as thick bars and the picture jumped as they thinned.
  const barSourceRef = useRef<'waiting' | 'scan' | 'live'>('live');
  const barWaitSinceRef = useRef<number>(0);
  const barCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const lastBarCheckRef = useRef<number>(0);
  const totalFramesRenderedRef = useRef<number>(0);

  // Reduced motion
  const [reducedMotion, setReducedMotion] = useState(() => {
    if (typeof window !== 'undefined' && window.matchMedia) {
      return window.matchMedia('(prefers-reduced-motion: reduce)').matches || !!reduceMotionSetting;
    }
    return !!reduceMotionSetting;
  });
  const reducedMotionRef = useRef(reducedMotion);
  reducedMotionRef.current = reducedMotion;

  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    setReducedMotion(mq.matches || !!reduceMotionSetting);
    const handler = (e: MediaQueryListEvent) => {
      setReducedMotion(e.matches || !!reduceMotionSetting);
    };
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }, [reduceMotionSetting]);

  // Expose performance stats for telemetry / testing
  useEffect(() => {
    window.__videoBackdropPerf = {
      getStats: () => {
        const deltas = frameDeltasRef.current;
        const avgMs = deltas.length ? deltas.reduce((a, b) => a + b, 0) / deltas.length : 16.6;
        return {
          avgFrameTimeMs: avgMs,
          fps: 1000 / avgMs,
          fallbackTriggered: fallbackTriggeredRef.current,
          totalFrames: totalFramesRenderedRef.current,
        };
      },
    };
  }, []);

  // ResizeObserver for dynamic container dimension sync
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const updateDimensions = () => {
      // Layout size, not getBoundingClientRect: the stage scales the screen to the window, and
      // a scaled size used as the canvas's own size got scaled a second time, so the video
      // stopped short of the right and bottom edges.
      const w = el.offsetWidth;
      const h = el.offsetHeight;
      if (w > 0 && h > 0) {
        setContainerSize({ width: w, height: h });
      }
    };

    updateDimensions();
    const ro = new ResizeObserver(updateDimensions);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // The cover gets the soft blur once, the same way a video frame does (blurred and still).
  useEffect(() => {
    setCoverBlur('loading');
    if (!coverUrl || typeof Image === 'undefined') return;
    let cancelled = false;
    const img = new Image();
    // Asked for with CORS, so a cover from another origin either loads readable or fails into the CSS blur.
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (cancelled) return;
      const shown = coverCanvasRef.current?.getContext('2d');
      const blend = document.createElement('canvas');
      blend.width = 160;
      blend.height = 90;
      const blendCtx = blend.getContext('2d', { willReadFrequently: true });
      try {
        if (!shown || !blendCtx || !img.naturalWidth) throw new Error('no canvas');
        drawSoftBlurStill(blendCtx, shown, img, img.naturalWidth, img.naturalHeight);
        setCoverBlur('canvas');
      } catch {
        setCoverBlur('css');
      }
    };
    img.onerror = () => {
      if (!cancelled) setCoverBlur('css');
    };
    img.src = coverUrl;
    return () => {
      cancelled = true;
    };
  }, [coverUrl]);

  // WebSocket frame receiver for ws:// streams
  useEffect(() => {
    backdropStartedRef.current = false;
    barsRef.current = UNKNOWN_BARS;
    barSourceRef.current = 'live';
    barWaitSinceRef.current = 0;
    setHasActiveVideo(false);

    if (!videoStreamUrl || !videoEnabled) {
      return;
    }

    const isWs = videoStreamUrl.startsWith('ws://') || videoStreamUrl.startsWith('wss://');
    if (!isWs) {
      // Direct media URL handled by HTML5 video element
      return;
    }

    let ws: WebSocket | null = null;
    let isSubscribed = true;
    barSourceRef.current = 'waiting';

    try {
      ws = new WebSocket(videoStreamUrl);
      ws.binaryType = 'arraybuffer';
      wsRef.current = ws;

      ws.onmessage = async (event: MessageEvent) => {
        if (!isSubscribed) return;

        if (typeof event.data === 'string') {
          const bars = parseBarsMessage(event.data);
          if (bars === undefined) return;
          if (bars) {
            barsRef.current = bars;
            barSourceRef.current = 'scan';
          } else {
            barSourceRef.current = 'live';
          }
          return;
        }

        try {
          const buf = event.data as ArrayBuffer;
          if (buf.byteLength <= 8) return;
          const songMs = new DataView(buf).getFloat64(0, true);
          const blob = new Blob([buf.slice(8)], { type: 'image/jpeg' });
          const bitmap = await createImageBitmap(blob);

          if (!isSubscribed) {
            bitmap.close();
            return;
          }

          const queue = queueRef.current;
          // A frame from before the queued ones means a seek back: the queue is from elsewhere.
          const last = queue[queue.length - 1];
          if (last && songMs < last.songMs - 100) {
            for (const f of queue) f.bitmap.close();
            queue.length = 0;
          }
          queue.push({ songMs, bitmap });
          // Never hold more than about a second of frames.
          while (queue.length > 60) queue.shift()!.bitmap.close();
        } catch (err) {
          console.warn('[VideoBackdrop] Failed to decode video frame:', err);
        }
      };

      ws.onerror = (err) => {
        console.warn('[VideoBackdrop] WebSocket stream error:', err);
      };
    } catch (e) {
      console.warn('[VideoBackdrop] Failed to connect to WebSocket video stream:', e);
    }

    return () => {
      isSubscribed = false;
      if (ws) {
        ws.close();
        wsRef.current = null;
      }
      if (pendingBitmapRef.current) {
        pendingBitmapRef.current.close();
        pendingBitmapRef.current = null;
      }
      for (const f of queueRef.current) f.bitmap.close();
      queueRef.current = [];
      if (activeBitmapRef.current) {
        activeBitmapRef.current.close();
        activeBitmapRef.current = null;
      }
    };
  }, [videoStreamUrl, videoEnabled]);

  /** Draws the frame small and measures its dark edges. */
  const checkBars = (source: CanvasImageSource, frameW: number, frameH: number) => {
    if (typeof document === 'undefined') return null;
    const w = 256;
    const h = Math.max(16, Math.round((w * frameH) / frameW));
    let c = barCanvasRef.current;
    if (!c) {
      c = document.createElement('canvas');
      barCanvasRef.current = c;
    }
    if (c.width !== w || c.height !== h) {
      c.width = w;
      c.height = h;
    }
    const ctx = c.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(source, 0, 0, w, h);
    return detectFrameBars(ctx.getImageData(0, 0, w, h).data, w, h);
  };

  // Main rendering loop (requestAnimationFrame)
  useEffect(() => {
    let animId: number;
    let isMounted = true;

    const render = () => {
      if (!isMounted) return;

      let source: CanvasImageSource | null = null;
      let frameW = 0;
      let frameH = 0;
      // Only a new video frame (30 a second) is drawn. Redrawing the same full-size frame and
      // re-blending the blur on every display frame cost time each frame for nothing.
      let isNewFrame = false;

      // The newest queued frame whose song time has come up on the heard clock.
      const queue = queueRef.current;
      if (queue.length > 0) {
        const now = clockRef.current ? clockRef.current.now() : Infinity;
        let pick = -1;
        while (pick + 1 < queue.length && queue[pick + 1].songMs <= now) pick++;
        // After a seek forward the clock is past everything queued; a seek back is handled when
        // the frames arrive. Frames far ahead of the clock wait.
        if (pick >= 0) {
          for (let i = 0; i < pick; i++) queue[i].bitmap.close();
          const chosen = queue[pick];
          queue.splice(0, pick + 1);
          if (now - chosen.songMs > 500) {
            // From before a seek forward: showing it would flash the old scene.
            chosen.bitmap.close();
          } else {
            if (pendingBitmapRef.current && pendingBitmapRef.current !== activeBitmapRef.current) {
              pendingBitmapRef.current.close();
            }
            pendingBitmapRef.current = chosen.bitmap;
            // Telemetry for tests: when each frame showed, and how late against its song time.
            const shown = (window.__videoFramesShown ??= []);
            shown.push([performance.now(), now - chosen.songMs]);
            if (shown.length > 600) shown.shift();
          }
        }
      }

      if (pendingBitmapRef.current) {
        isNewFrame = true;
        source = pendingBitmapRef.current;
        frameW = pendingBitmapRef.current.width;
        frameH = pendingBitmapRef.current.height;
        if (activeBitmapRef.current && activeBitmapRef.current !== pendingBitmapRef.current) {
          activeBitmapRef.current.close();
        }
        activeBitmapRef.current = pendingBitmapRef.current;
        pendingBitmapRef.current = null;
      } else if (videoElRef.current && videoElRef.current.readyState >= 2) {
        source = videoElRef.current;
        frameW = videoElRef.current.videoWidth;
        frameH = videoElRef.current.videoHeight;
        isNewFrame = videoElRef.current.currentTime !== lastVideoTimeRef.current;
        lastVideoTimeRef.current = videoElRef.current.currentTime;
      } else if (activeBitmapRef.current) {
        source = activeBitmapRef.current;
        frameW = activeBitmapRef.current.width;
        frameH = activeBitmapRef.current.height;
      }

      if (source && frameW > 0 && frameH > 0 && videoEnabled) {
        // Frame time profiling & 60fps tracking
        const now = performance.now();
        if (lastFrameTimeRef.current > 0) {
          const delta = now - lastFrameTimeRef.current;
          frameDeltasRef.current.push(delta);
          if (frameDeltasRef.current.length > 60) {
            frameDeltasRef.current.shift();
          }

          // No fallback to the still cover when frames run slow: the blur is the video
          // itself. A page that dipped under 55 fps once (any debug build does) used to show a
          // still cover, matching nothing behind the video, for the rest of the song.
        }
        lastFrameTimeRef.current = now;
        totalFramesRenderedRef.current++;

        if (barSourceRef.current === 'waiting') {
          if (!barWaitSinceRef.current) barWaitSinceRef.current = now;
          else if (now - barWaitSinceRef.current > BAR_SCAN_WAIT_MS) barSourceRef.current = 'live';
        }
        // On top of the measured bars too: a frame can only make them thinner, never thicker.
        if (barSourceRef.current !== 'waiting' && isNewFrame && now - lastBarCheckRef.current >= BAR_CHECK_MS) {
          lastBarCheckRef.current = now;
          barsRef.current = mergeFrameBars(barsRef.current, checkBars(source, frameW, frameH));
        }
        const crop = frameCrop(barsRef.current, frameW, frameH);

        const curW = containerSizeRef.current.width || 1920;
        const curH = containerSizeRef.current.height || 1080;
        const geo = computeFittedVideoGeometry(curW, curH, crop.w, crop.h);
        const geoKey = `${geo.x},${geo.y},${geo.w},${geo.h}`;
        const geoChanged = geoKey !== lastGeoKeyRef.current;
        lastGeoKeyRef.current = geoKey;

        // 1. Render Foreground Fitted Video
        const fgCanvas = fgCanvasRef.current;
        if (fgCanvas && (isNewFrame || geoChanged)) {
          if (fgCanvas.width !== geo.w || fgCanvas.height !== geo.h) {
            fgCanvas.width = geo.w;
            fgCanvas.height = geo.h;
          }
          const fgCtx = fgCanvas.getContext('2d');
          if (fgCtx) {
            fgCtx.drawImage(source, crop.x, crop.y, crop.w, crop.h, 0, 0, geo.w, geo.h);
            fadeVideoEdges(fgCtx, geo);
          }

          fgCanvas.style.left = `${geo.x}px`;
          fgCanvas.style.top = `${geo.y}px`;
          fgCanvas.style.width = `${geo.w}px`;
          fgCanvas.style.height = `${geo.h}px`;
        }

        // 2. Render Soft Blur Canvas (unless fallen back to cover)
        if (!fallbackTriggeredRef.current) {
          const blurCanvas = blurCanvasRef.current;
          // Frames blend into a hidden 160x90 canvas; the visible one shows that blend with the
          // blur's look applied (softBlurPixels).
          if (!blendCanvasRef.current && typeof document !== 'undefined') {
            const c = document.createElement('canvas');
            c.width = 160;
            c.height = 90;
            blendCanvasRef.current = c;
          }
          const blendCanvas = blendCanvasRef.current;
          if (blurCanvas && blendCanvas) {
            const blurCtx = blendCanvas.getContext('2d', { willReadFrequently: true });
            const shownCtx = blurCanvas.getContext('2d');
            if (blurCtx && shownCtx && isNewFrame && (isPlaying || !backdropStartedRef.current)) {
              // 5% per 60 Hz frame, by elapsed time: a cut fades over about a second however
              // often frames arrive.
              const since = now - lastBlurAtRef.current;
              lastBlurAtRef.current = now;
              const alpha = 1 - Math.pow(0.95, Math.min(since, 250) / (1000 / 60));
              const drew = drawSoftBlurFrame(
                blurCtx,
                source,
                frameW,
                frameH,
                !backdropStartedRef.current,
                reducedMotionRef.current,
                alpha,
                crop
              );
              if (drew) {
                backdropStartedRef.current = true;
                const img = blurCtx.getImageData(0, 0, 160, 90);
                softBlurPixels(img.data, 160, 90);
                shownCtx.putImageData(img, 0, 0);
              }
            }
          }
        }

        if (!hasActiveVideo) {
          setHasActiveVideo(true);
        }
      }

      animId = requestAnimationFrame(render);
    };

    animId = requestAnimationFrame(render);
    return () => {
      isMounted = false;
      cancelAnimationFrame(animId);
    };
  }, [isPlaying, videoEnabled, hasActiveVideo]);

  const isDirectVideo =
    videoEnabled && videoStreamUrl && !videoStreamUrl.startsWith('ws://') && !videoStreamUrl.startsWith('wss://');

  const showVideoLayers = videoEnabled && !!videoStreamUrl;
  // The video is expected: its stream is up, or the song has one and the session is still opening it.
  const expectsVideo = videoEnabled && (!!videoStreamUrl || videoPending);
  const showCover = !expectsVideo || fallbackToCover || (!hasActiveVideo && gaveUpWaiting);

  // The cover stays mounted for the length of its fade-out once the video is there.
  const [coverMounted, setCoverMounted] = useState(showCover);
  useEffect(() => {
    if (showCover) {
      setCoverMounted(true);
      return;
    }
    const t = window.setTimeout(() => setCoverMounted(false), FADE_MS);
    return () => window.clearTimeout(t);
  }, [showCover]);

  useEffect(() => {
    setGaveUpWaiting(false);
    if (!expectsVideo || hasActiveVideo) return;
    const t = window.setTimeout(() => setGaveUpWaiting(true), 3000);
    return () => window.clearTimeout(t);
  }, [expectsVideo, hasActiveVideo, videoStreamUrl]);

  return (
    <div
      ref={containerRef}
      data-testid="video-backdrop"
      className="absolute inset-0 overflow-hidden pointer-events-none select-none z-0 bg-[#07051A]"
    >
      {/* Still blurred cover: shown when no video, video off in settings, or low-FPS fallback. It goes through
          the soft blur like a video frame (the canvas below); the CSS filter is only for a cover a canvas can't read. */}
      <div
        className="absolute inset-0 pointer-events-none"
        style={{ opacity: showCover ? 1 : 0, transition: `opacity ${FADE_MS}ms ease-out` }}
      >
        {coverMounted &&
          (coverUrl ? (
            coverBlur === 'canvas' ? null : coverBlur === 'css' ? (
              <div
                data-testid="cover-backdrop"
                className="absolute inset-[-40px] bg-cover bg-center filter pointer-events-none"
                style={{
                  backgroundImage: `url("${coverUrl}")`,
                  filter: 'blur(14px) brightness(0.55) saturate(1.2)',
                  transform: 'scale(1.08)',
                }}
              />
            ) : null
          ) : (
            <div
              data-testid="gradient-backdrop"
              className="absolute inset-0 bg-gradient-to-b from-[#1C1924] to-[#0A0814]"
            />
          ))}

        {/* The cover's soft blur: always mounted, so it can be drawn as soon as the cover loads */}
        <canvas
          ref={coverCanvasRef}
          data-testid="cover-blur-canvas"
          width={160}
          height={90}
          className="absolute inset-[-40px] w-[calc(100%+80px)] h-[calc(100%+80px)] pointer-events-none"
          style={{
            transform: 'scale(1.08)',
            display: coverMounted && coverUrl && coverBlur === 'canvas' ? 'block' : 'none',
          }}
        />
      </div>

      {/* Live video soft blur: a 160x90 canvas, blurred as it is drawn, scaled up to cover the screen */}
      {showVideoLayers && !fallbackToCover && (
        <canvas
          ref={blurCanvasRef}
          data-testid="blur-canvas"
          width={160}
          height={90}
          className="absolute inset-[-40px] w-[calc(100%+80px)] h-[calc(100%+80px)] object-cover pointer-events-none"
          style={{
            transform: 'scale(1.08)',
            opacity: hasActiveVideo ? 1 : 0,
            transition: `opacity ${FADE_MS}ms ease-out`,
          }}
        />
      )}

      {/* HTML5 video element for direct media files */}
      {isDirectVideo && (
        <video
          ref={videoElRef}
          src={videoStreamUrl}
          muted
          playsInline
          autoPlay={isPlaying}
          loop
          className="hidden"
          onPlay={() => {
            if (!isPlaying && videoElRef.current) videoElRef.current.pause();
          }}
        />
      )}

      {/* Foreground Fitted Video Canvas */}
      {showVideoLayers && (
        <canvas
          ref={fgCanvasRef}
          data-testid="fg-video-canvas"
          className="absolute pointer-events-none"
          style={{
            opacity: hasActiveVideo ? 1 : 0,
            transition: `opacity ${FADE_MS}ms ease-out`,
          }}
        />
      )}

      {/* 8% Scrim */}
      <div data-testid="video-scrim" className="absolute inset-0 bg-black/8 pointer-events-none" />
    </div>
  );
}
