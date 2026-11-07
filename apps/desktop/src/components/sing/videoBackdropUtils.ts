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

  const scale = Math.min(containerW / videoW, containerH / videoH);
  const w = Math.round(videoW * scale);
  const h = Math.round(videoH * scale);
  const x = Math.round((containerW - w) / 2);
  const y = Math.round((containerH - h) / 2);

  const isPillarbox = w < containerW - 1;
  const isLetterbox = h < containerH - 1;

  let maskStyle: { WebkitMaskImage: string; maskImage: string };

  if (isPillarbox) {
    // Empty space at left/right: fade edges over 28px horizontally into the soft blur
    const grad =
      'linear-gradient(to right, transparent, #000 28px, #000 calc(100% - 28px), transparent)';
    maskStyle = {
      WebkitMaskImage: grad,
      maskImage: grad,
    };
  } else if (isLetterbox) {
    // Empty space at top/bottom: fade edges over 28px vertically into the soft blur
    const grad =
      'linear-gradient(to bottom, transparent, #000 28px, #000 calc(100% - 28px), transparent)';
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

export function drawSoftBlurFrame(
  ctx: CanvasRenderingContext2D,
  imageSource: CanvasImageSource,
  videoW: number,
  videoH: number,
  isFirstFrame: boolean,
  reducedMotion: boolean,
  /** How much of the new frame to blend in; 5% suits one frame at 60 Hz. */
  alpha = 0.05,
  /** The part of the frame to use, without baked-in black bars. */
  crop: { x: number; y: number; w: number; h: number } = { x: 0, y: 0, w: videoW, h: videoH }
): boolean {
  if (reducedMotion && !isFirstFrame) {
    return false;
  }

  const targetW = 160;
  const targetH = 90;
  const s = Math.max(targetW / crop.w, targetH / crop.h);
  const dw = crop.w * s;
  const dh = crop.h * s;
  const dx = (targetW - dw) / 2;
  const dy = (targetH - dh) / 2;

  ctx.save();
  if (!isFirstFrame) {
    ctx.globalAlpha = alpha; // blends in, so a hard cut fades at the sides over about a second
  } else {
    ctx.globalAlpha = 1.0;
  }
  ctx.drawImage(imageSource, crop.x, crop.y, crop.w, crop.h, dx, dy, dw, dh);
  ctx.restore();
  return true;
}

/**
 * Gives the small blended frame the soft blur's look, in place: about a 26 px blur on a 1920 px
 * screen, 55% brightness, 120% saturation.
 *
 * Done on the 160x90 pixels in JS, not as a filter: a CSS filter on the screen-sized canvas
 * made the compositor blur the whole screen for every video frame and dropped display frames,
 * and WebKit ignores `ctx.filter` unless a feature flag is on. 14,400 pixels take well under a
 * millisecond.
 */
export function softBlurPixels(data: Uint8ClampedArray, w: number, h: number): void {
  const n = w * h;
  const channels = [new Float32Array(n), new Float32Array(n), new Float32Array(n)];
  for (let i = 0; i < n; i++) {
    channels[0][i] = data[i * 4];
    channels[1][i] = data[i * 4 + 1];
    channels[2][i] = data[i * 4 + 2];
  }
  const tmp = new Float32Array(n);
  // Three box passes each way approximate a Gaussian. Radius 2 here is sigma ~2.4 px, about
  // 29 px once the canvas is scaled to the screen.
  for (const c of channels) {
    for (let pass = 0; pass < 3; pass++) {
      boxBlur(c, tmp, w, h, 2, 1, w); // rows
      boxBlur(tmp, c, h, w, 2, w, 1); // columns
    }
  }
  const sat = 1.2;
  const bright = 0.55;
  for (let i = 0; i < n; i++) {
    const r = channels[0][i];
    const g = channels[1][i];
    const b = channels[2][i];
    data[i * 4] = bright * ((0.213 + 0.787 * sat) * r + (0.715 - 0.715 * sat) * g + (0.072 - 0.072 * sat) * b);
    data[i * 4 + 1] = bright * ((0.213 - 0.213 * sat) * r + (0.715 + 0.285 * sat) * g + (0.072 - 0.072 * sat) * b);
    data[i * 4 + 2] = bright * ((0.213 - 0.213 * sat) * r + (0.715 - 0.715 * sat) * g + (0.072 + 0.928 * sat) * b);
    data[i * 4 + 3] = 255;
  }
}

/**
 * One box-blur pass along `lines` lines of `len` samples. `step` moves along a line and
 * `stride` between lines, so the same code does rows and columns. Edges repeat the end sample.
 */
function boxBlur(
  src: Float32Array,
  dst: Float32Array,
  len: number,
  lines: number,
  r: number,
  step: number,
  stride: number
): void {
  const inv = 1 / (r * 2 + 1);
  const last = len - 1;
  for (let line = 0; line < lines; line++) {
    const base = line * stride;
    let sum = 0;
    for (let k = -r; k <= r; k++) sum += src[base + (k < 0 ? 0 : k > last ? last : k) * step];
    for (let k = 0; k < len; k++) {
      dst[base + k * step] = sum * inv;
      const add = k + r + 1;
      const drop = k - r;
      sum +=
        src[base + (add > last ? last : add) * step] - src[base + (drop < 0 ? 0 : drop) * step];
    }
  }
}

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
  const g = horizontal
    ? ctx.createLinearGradient(0, 0, geo.w, 0)
    : ctx.createLinearGradient(0, 0, 0, geo.h);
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
/** Bars thinner than this are left alone; darker edges than this say nothing about bars. */
const BAR_MIN = 0.02;
const BAR_MAX = 0.3;

/**
 * Measures the dark edges of a frame, from a small RGBA copy of it (about 128 px wide).
 *
 * Many music videos are wide films stored in a 16:9 file with black above and below. Fitted
 * as they are, the soft blur behind them shows those bars as black and the edge fade starts in
 * them, so a dark band ends in a fade well inside the picture.
 *
 * A bar is black in every frame and on both sides, so the thinner dark edge of a frame is the
 * most a bar can be. Returns null for a frame too dark to judge.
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
  const min = (a: number | null, b: number | null) =>
    a === null ? b : b === null ? a : Math.min(a, b);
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
