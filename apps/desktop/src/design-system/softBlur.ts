/*
 * The soft blur (Sing spec doc-26): a picture drawn small (160x90), blurred and dimmed in JS, then scaled up to
 * cover the screen. The Sing backdrop draws song video frames with it; a screen's ground can draw a cover with it,
 * so every blurred picture in the game has the same look.
 */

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
 * Draws a still picture (the song's cover when there is no video) with the soft blur's look, the
 * same way a video frame gets it: into the small blend canvas as a first frame, then
 * softBlurPixels, then onto the shown 160x90 canvas. Throws if the picture can't be read back
 * (a cross-origin image taints the canvas); the caller then falls back to a CSS blur.
 */
export function drawSoftBlurStill(
  blendCtx: CanvasRenderingContext2D,
  shownCtx: CanvasRenderingContext2D,
  source: CanvasImageSource,
  w: number,
  h: number
): void {
  drawSoftBlurFrame(blendCtx, source, w, h, true, false);
  const img = blendCtx.getImageData(0, 0, 160, 90);
  softBlurPixels(img.data, 160, 90);
  shownCtx.putImageData(img, 0, 0);
}

