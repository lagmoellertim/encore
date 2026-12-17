export interface FittedVideoGeometry {
  x: number;
  y: number;
  w: number;
  h: number;
  isPillarbox: boolean;
  isLetterbox: boolean;
  maskStyle: {
    WebkitMaskImage: string;
    maskImage: string;
  };
}

/**
 * How far a picture's shape may be from the screen's and still fill it, cut at its edges.
 * 6 % takes a 1.85:1 film (4 % off the sides on a 16:9 screen) and leaves a 2:1 one fitted.
 */
const FILL_TOLERANCE = 0.06;

export function computeFittedVideoGeometry(
  containerW: number,
  containerH: number,
  videoW: number,
  videoH: number
): FittedVideoGeometry {
  if (containerW <= 0 || containerH <= 0 || videoW <= 0 || videoH <= 0) {
    return {
      x: 0,
      y: 0,
      w: containerW,
      h: containerH,
      isPillarbox: false,
      isLetterbox: false,
      maskStyle: {
        WebkitMaskImage: 'none',
        maskImage: 'none',
      },
    };
  }

  // A picture close to the screen's shape fills it, its edges cut a little, instead of leaving
  // thin bands of blur: a 16:9 video with thin bars baked in is near 16:9 once they are cut off.
  const shapeRatio = videoW / videoH / (containerW / containerH);
  const fills = Math.abs(shapeRatio - 1) <= FILL_TOLERANCE;
  const scale = fills
    ? Math.max(containerW / videoW, containerH / videoH)
    : Math.min(containerW / videoW, containerH / videoH);
  const w = Math.round(videoW * scale);
  const h = Math.round(videoH * scale);
  const x = Math.round((containerW - w) / 2);
  const y = Math.round((containerH - h) / 2);

  const isPillarbox = w < containerW - 1;
  const isLetterbox = h < containerH - 1;

  let maskStyle: { WebkitMaskImage: string; maskImage: string };

  if (isPillarbox) {
    // Empty space at left/right: fade edges over 28px horizontally into the soft blur
    const grad = 'linear-gradient(to right, transparent, #000 28px, #000 calc(100% - 28px), transparent)';
    maskStyle = {
      WebkitMaskImage: grad,
      maskImage: grad,
    };
  } else if (isLetterbox) {
    // Empty space at top/bottom: fade edges over 28px vertically into the soft blur
    const grad = 'linear-gradient(to bottom, transparent, #000 28px, #000 calc(100% - 28px), transparent)';
    maskStyle = {
      WebkitMaskImage: grad,
      maskImage: grad,
    };
  } else {
    // Exact match: fills window with no blur visible
    maskStyle = {
      WebkitMaskImage: 'none',
      maskImage: 'none',
    };
  }

  return {
    x,
    y,
    w,
    h,
    isPillarbox,
    isLetterbox,
    maskStyle,
  };
}

// The soft blur lives in the design system, so a screen's ground and the Sing backdrop share it.
export { drawSoftBlurFrame, softBlurPixels, drawSoftBlurStill } from '../../design-system/softBlur.ts';

/**
 * Fades the edges of the fitted video into what is behind it, over 28 px, on the sides that
 * have empty space. Baked into the video canvas: a CSS mask on a screen-sized layer cost the
 * compositor a masked full-screen pass for every video frame.
 */
export function fadeVideoEdges(ctx: CanvasRenderingContext2D, geo: FittedVideoGeometry): void {
  if (!geo.isPillarbox && !geo.isLetterbox) return;
  const fade = 28;
  const horizontal = geo.isPillarbox;
  const len = horizontal ? geo.w : geo.h;
  if (len <= fade * 2) return;
  const g = horizontal ? ctx.createLinearGradient(0, 0, geo.w, 0) : ctx.createLinearGradient(0, 0, 0, geo.h);
  g.addColorStop(0, 'rgba(0,0,0,0)');
  g.addColorStop(fade / len, 'rgba(0,0,0,1)');
  g.addColorStop(1 - fade / len, 'rgba(0,0,0,1)');
  g.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.save();
  ctx.globalCompositeOperation = 'destination-in';
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, geo.w, geo.h);
  ctx.restore();
}

/**
 * Black bars baked into a video's frames, as shares of its height (taken off top and bottom
 * each) and width (left and right each). null on an axis: not known yet.
 */
export interface FrameBars {
  y: number | null;
  x: number | null;
}

/** Brightest a bar pixel may be (0–255 luma): JPEG noise lifts true black to about 20. */
const BAR_MAX_LUMA = 32;
/** How bright the middle of the frame must be on average to judge it at all. */
const CONTENT_MIN_LUMA = 24;
/**
 * Bars thinner than this are left alone; darker edges than this say nothing about bars. Low
 * enough that the thin black frame some videos have on every side is cut on every side: cut
 * on one axis only, the picture turned wider than the screen and left bands of blur.
 */
const BAR_MIN = 0.01;
const BAR_MAX = 0.3;

/**
 * Measures the dark edges of a frame, from a small RGBA copy of it (about 256 px wide).
 *
 * Many music videos are wide films stored in a 16:9 file with black above and below. Fitted
 * as they are, the soft blur behind them shows those bars as black and the edge fade starts in
 * them, so a dark band ends in a fade well inside the picture.
 *
 * A bar is black in every frame and on both sides, so the thinner dark edge of a frame is the
 * most a bar can be. Returns null for a frame too dark to judge.
 *
 * The app measures a video file's keyframes the same way before it plays (`video_bars.rs` in
 * encore-audio): keep the two in step.
 */
export function detectFrameBars(data: Uint8ClampedArray, w: number, h: number): FrameBars | null {
  const luma = (i: number) => 0.299 * data[i] + 0.587 * data[i + 1] + 0.114 * data[i + 2];

  let middle = 0;
  let count = 0;
  for (let y = Math.floor(h * 0.35); y < Math.ceil(h * 0.65); y++) {
    for (let x = Math.floor(w * 0.35); x < Math.ceil(w * 0.65); x++) {
      middle += luma((y * w + x) * 4);
      count++;
    }
  }
  if (count === 0 || middle / count < CONTENT_MIN_LUMA) return null;

  const rowDark = (y: number) => {
    for (let x = 0; x < w; x++) if (luma((y * w + x) * 4) > BAR_MAX_LUMA) return false;
    return true;
  };
  const colDark = (x: number) => {
    for (let y = 0; y < h; y++) if (luma((y * w + x) * 4) > BAR_MAX_LUMA) return false;
    return true;
  };
  const run = (len: number, dark: (i: number) => boolean, fromEnd: boolean) => {
    let n = 0;
    while (n < len && dark(fromEnd ? len - 1 - n : n)) n++;
    return n;
  };
  const side = (len: number, dark: (i: number) => boolean): number | null => {
    const n = Math.min(run(len, dark, false), run(len, dark, true));
    if (n === 0) return 0;
    // The row where the picture starts is part dark from compression, so take it too.
    const bar = (n + 1) / len;
    return bar > BAR_MAX ? null : bar;
  };

  return { y: side(h, rowDark), x: side(w, colDark) };
}

/**
 * Settles the bars over a song: they only ever get thinner, since a bar is black in every
 * frame while a dark patch of scene that looked like one lights up sooner or later.
 */
export function mergeFrameBars(known: FrameBars, seen: FrameBars | null): FrameBars {
  if (!seen) return known;
  const min = (a: number | null, b: number | null) => (a === null ? b : b === null ? a : Math.min(a, b));
  return { y: min(known.y, seen.y), x: min(known.x, seen.x) };
}

/** The part of a frame to show once its bars are cut off, in frame pixels. */
export function frameCrop(
  bars: FrameBars,
  frameW: number,
  frameH: number
): { x: number; y: number; w: number; h: number } {
  const by = bars.y !== null && bars.y >= BAR_MIN ? Math.round(bars.y * frameH) : 0;
  const bx = bars.x !== null && bars.x >= BAR_MIN ? Math.round(bars.x * frameW) : 0;
  return { x: bx, y: by, w: frameW - 2 * bx, h: frameH - 2 * by };
}

/**
 * The bars message on the app's video stream: `{"bars":{"x":…,"y":…}}`, measured from the
 * video's keyframes, or `{"bars":null}` when they could not be (measure them live). undefined:
 * not a bars message.
 */
export function parseBarsMessage(text: string): FrameBars | null | undefined {
  let msg: unknown;
  try {
    msg = JSON.parse(text);
  } catch {
    return undefined;
  }
  if (!msg || typeof msg !== 'object' || !('bars' in msg)) return undefined;
  const bars = msg.bars;
  if (!bars || typeof bars !== 'object') return null;
  const { x, y } = bars as { x?: unknown; y?: unknown };
  if (typeof x !== 'number' || typeof y !== 'number' || !isFinite(x) || !isFinite(y)) return null;
  return { x, y };
}
