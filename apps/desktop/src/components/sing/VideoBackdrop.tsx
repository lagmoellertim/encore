import { useMemo, useState, useEffect, useRef } from 'react';
import type { SongSummary } from '../../types';
import { useSettings } from '../../hooks/useSettings';
import { getMediaUrlSync } from '../../services/api';

export interface VideoBackdropProps {
  summary: SongSummary;
  videoStreamUrl?: string | null;
  isPlaying?: boolean;
}

export {
  computeFittedVideoGeometry,
  drawSoftBlurFrame,
  type FittedVideoGeometry,
} from './videoBackdropUtils';
import {
  computeFittedVideoGeometry,
  drawSoftBlurFrame,
} from './videoBackdropUtils';

export function VideoBackdrop({ summary, videoStreamUrl, isPlaying = true }: VideoBackdropProps) {
  const { settings } = useSettings();
  const videoEnabled = settings.video_default !== false;

  const coverUrl = useMemo(() => {
    return getMediaUrlSync(summary.cover) || null;
  }, [summary.cover]);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const blurCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const fgCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const videoElRef = useRef<HTMLVideoElement | null>(null);

  const [containerSize, setContainerSize] = useState({ width: 1920, height: 1080 });
  const containerSizeRef = useRef(containerSize);
  containerSizeRef.current = containerSize;

  const [hasActiveVideo, setHasActiveVideo] = useState(false);
  const [fallbackToCover, setFallbackToCover] = useState(false);
  const fallbackTriggeredRef = useRef(false);

  const backdropStartedRef = useRef(false);
  const pendingBitmapRef = useRef<ImageBitmap | null>(null);
  const activeBitmapRef = useRef<ImageBitmap | null>(null);
  const wsRef = useRef<WebSocket | null>(null);

  // Performance tracking for 60fps & frame times profiling
  const lastFrameTimeRef = useRef<number>(0);
  const frameDeltasRef = useRef<number[]>([]);
  const totalFramesRenderedRef = useRef<number>(0);

  // Reduced motion
  const [reducedMotion, setReducedMotion] = useState(() => {
    if (typeof window !== 'undefined' && window.matchMedia) {
      return (
        window.matchMedia('(prefers-reduced-motion: reduce)').matches ||
        !!(settings as any).reduced_motion
      );
    }
    return !!(settings as any).reduced_motion;
  });
  const reducedMotionRef = useRef(reducedMotion);
  reducedMotionRef.current = reducedMotion;

  useEffect(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    const handler = (e: MediaQueryListEvent) => {
      setReducedMotion(e.matches || !!(settings as any).reduced_motion);
    };
    mq.addEventListener('change', handler);
    return () => mq.removeEventListener('change', handler);
  }, [(settings as any).reduced_motion]);

  // Expose performance stats for telemetry / testing
  useEffect(() => {
    (window as any).__videoBackdropPerf = {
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
      const rect = el.getBoundingClientRect();
      const w = Math.round(rect.width);
      const h = Math.round(rect.height);
      if (w > 0 && h > 0) {
        setContainerSize({ width: w, height: h });
      }
    };

    updateDimensions();
    const ro = new ResizeObserver(updateDimensions);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // WebSocket frame receiver for ws:// streams
  useEffect(() => {
    backdropStartedRef.current = false;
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

    try {
      ws = new WebSocket(videoStreamUrl);
      ws.binaryType = 'arraybuffer';
      wsRef.current = ws;

      ws.onmessage = async (event: MessageEvent) => {
        if (!isSubscribed) return;

        try {
          const blob = new Blob([event.data], { type: 'image/jpeg' });
          const bitmap = await createImageBitmap(blob);

          if (!isSubscribed) {
            bitmap.close();
            return;
          }

          if (pendingBitmapRef.current && pendingBitmapRef.current !== activeBitmapRef.current) {
            pendingBitmapRef.current.close();
          }
          pendingBitmapRef.current = bitmap;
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
      if (activeBitmapRef.current) {
        activeBitmapRef.current.close();
        activeBitmapRef.current = null;
      }
    };
  }, [videoStreamUrl, videoEnabled]);

  // Main rendering loop (requestAnimationFrame)
  useEffect(() => {
    let animId: number;
    let isMounted = true;

    const render = () => {
      if (!isMounted) return;

      let source: CanvasImageSource | null = null;
      let frameW = 0;
      let frameH = 0;

      if (pendingBitmapRef.current) {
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

          // Check average FPS after warmup (30 frames)
          if (frameDeltasRef.current.length >= 30) {
            const avgDelta =
              frameDeltasRef.current.reduce((a, b) => a + b, 0) / frameDeltasRef.current.length;
            const avgFps = 1000 / avgDelta;
            if (avgFps < 55 && !fallbackTriggeredRef.current) {
              console.warn(
                `[VideoBackdrop] Average FPS (${avgFps.toFixed(1)}) dropped below 55. Falling back to blurred cover behind video.`
              );
              fallbackTriggeredRef.current = true;
              setFallbackToCover(true);
            }
          }
        }
        lastFrameTimeRef.current = now;
        totalFramesRenderedRef.current++;

        const curW = containerSizeRef.current.width || 1920;
        const curH = containerSizeRef.current.height || 1080;
        const geo = computeFittedVideoGeometry(curW, curH, frameW, frameH);

        // 1. Render Foreground Fitted Video
        const fgCanvas = fgCanvasRef.current;
        if (fgCanvas) {
          if (fgCanvas.width !== geo.w || fgCanvas.height !== geo.h) {
            fgCanvas.width = geo.w;
            fgCanvas.height = geo.h;
          }
          const fgCtx = fgCanvas.getContext('2d');
          if (fgCtx) {
            fgCtx.drawImage(source, 0, 0, geo.w, geo.h);
          }

          fgCanvas.style.left = `${geo.x}px`;
          fgCanvas.style.top = `${geo.y}px`;
          fgCanvas.style.width = `${geo.w}px`;
          fgCanvas.style.height = `${geo.h}px`;
          fgCanvas.style.webkitMaskImage = geo.maskStyle.WebkitMaskImage;
          fgCanvas.style.maskImage = geo.maskStyle.maskImage;
        }

        // 2. Render Soft Blur Canvas (unless fallen back to cover)
        if (!fallbackTriggeredRef.current) {
          const blurCanvas = blurCanvasRef.current;
          if (blurCanvas) {
            const blurCtx = blurCanvas.getContext('2d');
            if (blurCtx && (isPlaying || !backdropStartedRef.current)) {
              const drew = drawSoftBlurFrame(
                blurCtx,
                source,
                frameW,
                frameH,
                !backdropStartedRef.current,
                reducedMotionRef.current
              );
              if (drew) {
                backdropStartedRef.current = true;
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
    videoEnabled &&
    videoStreamUrl &&
    !videoStreamUrl.startsWith('ws://') &&
    !videoStreamUrl.startsWith('wss://');

  const showVideoLayers = videoEnabled && !!videoStreamUrl;

  return (
    <div
      ref={containerRef}
      data-testid="video-backdrop"
      className="absolute inset-0 overflow-hidden pointer-events-none select-none z-0 bg-[#07051A]"
    >
      {/* Fallback Still Blurred Cover: shown when no video, video off in settings, or low-FPS fallback */}
      {(!showVideoLayers || fallbackToCover || !hasActiveVideo) && (
        coverUrl ? (
          <div
            data-testid="cover-backdrop"
            className="absolute inset-[-40px] bg-cover bg-center filter pointer-events-none"
            style={{
              backgroundImage: `url("${coverUrl}")`,
              filter: 'blur(14px) brightness(0.55) saturate(1.2)',
              transform: 'scale(1.08)',
            }}
          />
        ) : (
          <div
            data-testid="gradient-backdrop"
            className="absolute inset-0 bg-gradient-to-b from-[#1C1924] to-[#0A0814]"
          />
        )
      )}

      {/* Live Video Soft Blur Layer (160x90 low-res canvas with 12px blur, satisfying AC 7) */}
      {showVideoLayers && !fallbackToCover && (
        <canvas
          ref={blurCanvasRef}
          data-testid="blur-canvas"
          width={160}
          height={90}
          className="absolute inset-[-40px] w-[calc(100%+80px)] h-[calc(100%+80px)] object-cover pointer-events-none"
          style={{
            filter: 'blur(12px) brightness(0.55) saturate(1.2)',
            transform: 'scale(1.08)',
            display: hasActiveVideo ? 'block' : 'none',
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
            display: hasActiveVideo ? 'block' : 'none',
          }}
        />
      )}

      {/* 8% Scrim */}
      <div
        data-testid="video-scrim"
        className="absolute inset-0 bg-black/8 pointer-events-none"
      />
    </div>
  );
}

