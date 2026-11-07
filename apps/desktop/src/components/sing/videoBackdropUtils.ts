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
  reducedMotion: boolean
): boolean {
  if (reducedMotion && !isFirstFrame) {
    return false;
  }

  const targetW = 160;
  const targetH = 90;
  const s = Math.max(targetW / videoW, targetH / videoH);
  const dw = videoW * s;
  const dh = videoH * s;
  const dx = (targetW - dw) / 2;
  const dy = (targetH - dh) / 2;

  ctx.save();
  if (!isFirstFrame) {
    ctx.globalAlpha = 0.05; // 5% alpha blending per frame to smoothly fade cuts over ~1s
  } else {
    ctx.globalAlpha = 1.0;
  }
  ctx.drawImage(imageSource, dx, dy, dw, dh);
  ctx.restore();
  return true;
}
