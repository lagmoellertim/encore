/**
 * Color blending and OKLab color space utilities.
 * Derived from prototype applyBg in docs/screens/references/library/index.html
 * and doc-24 Library Screen Spec 'Screen color'.
 */

export type OklabColor = [number, number, number];

export function srgbToLinear(c: number): number {
  return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

export function linearToSrgb(c: number): number {
  const clamped = Math.max(0, c);
  return clamped <= 0.0031308
    ? 12.92 * clamped
    : 1.055 * Math.pow(clamped, 1.0 / 2.4) - 0.055;
}

export function rgbToOklab(r: number, g: number, b: number): OklabColor {
  const lr = srgbToLinear(r);
  const lg = srgbToLinear(g);
  const lb = srgbToLinear(b);

  const l = 0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb;
  const m = 0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb;
  const s = 0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb;

  const l_ = Math.cbrt(l);
  const m_ = Math.cbrt(m);
  const s_ = Math.cbrt(s);

  return [
    0.2104542553 * l_ + 0.793617785 * m_ - 0.0040720468 * s_,
    1.9779984951 * l_ - 2.428592205 * m_ + 0.4505937099 * s_,
    0.0259040371 * l_ + 0.7827717662 * m_ - 0.808675766 * s_,
  ];
}

export function oklabToRgb(l: number, a: number, b: number): [number, number, number] {
  const l_ = l + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b;
  const s_ = l - 0.0894841775 * a - 1.291485548 * b;

  const l_cubed = l_ * l_ * l_;
  const m_cubed = m_ * m_ * m_;
  const s_cubed = s_ * s_ * s_;

  const lr = 4.0767416621 * l_cubed - 3.3077115913 * m_cubed + 0.2309699292 * s_cubed;
  const lg = -1.2684380046 * l_cubed + 2.6097574011 * m_cubed - 0.3413193965 * s_cubed;
  const lb = -0.0041960863 * l_cubed - 0.7034186147 * m_cubed + 1.707614701 * s_cubed;

  const r = Math.min(1, Math.max(0, linearToSrgb(lr)));
  const g = Math.min(1, Math.max(0, linearToSrgb(lg)));
  const b_out = Math.min(1, Math.max(0, linearToSrgb(lb)));

  return [r, g, b_out];
}

/** Parses hex color (#rrggbb or #rgb) to OKLab. Returns fallback if invalid. */
export function hexToOklab(hex: string, fallback: string = '#1C1924'): OklabColor {
  let clean = (hex || '').replace('#', '').trim();
  if (clean.length === 3) {
    clean = clean.split('').map((c) => c + c).join('');
  }
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) {
    if (fallback !== hex) {
      return hexToOklab(fallback, '#1C1924');
    }
    return rgbToOklab(0x1c / 255, 0x19 / 255, 0x24 / 255);
  }
  const num = parseInt(clean, 16);
  const r = ((num >> 16) & 255) / 255;
  const g = ((num >> 8) & 255) / 255;
  const b = (num & 255) / 255;
  return rgbToOklab(r, g, b);
}

/** Formats OKLab coordinates as CSS oklab(L a b) string. */
export function labCss(c: OklabColor): string {
  return `oklab(${c[0].toFixed(4)} ${c[1].toFixed(4)} ${c[2].toFixed(4)})`;
}

/** Euclidean distance between two points in OKLab color space. */
export function labDist(p: OklabColor, q: OklabColor): number {
  return Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
}

/**
 * Linearly interpolates between two OKLab colors in a straight 3D line.
 * Never traverses around the hue wheel.
 */
export function mixLab(p: OklabColor, q: OklabColor, t: number): OklabColor {
  return [
    p[0] + (q[0] - p[0]) * t,
    p[1] + (q[1] - p[1]) * t,
    p[2] + (q[2] - p[2]) * t,
  ];
}

/**
 * Transition duration from doc-24:
 * 280 ms + 1400 ms * color distance, at most 700 ms.
 */
export function calcBlendDuration(distance: number): number {
  return Math.min(700, Math.max(280, 280 + distance * 1400));
}

/** Smoothstep easing: 3t^2 - 2t^3 */
export function smoothstep(x: number): number {
  const c = Math.min(1, Math.max(0, x));
  return c * c * (3 - 2 * c);
}

/**
 * Calculates top and bottom gradient stops.
 * Per spec: "The bottom of the gradient is the same color with lightness -0.055."
 * Prototype reference applies 0.96 chroma scaling: [top[0] - 0.055, top[1] * 0.96, top[2] * 0.96].
 */
export function computeGradientStops(top: OklabColor): { top: OklabColor; bot: OklabColor } {
  const bot: OklabColor = [
    Math.max(0, top[0] - 0.055),
    top[1] * 0.96,
    top[2] * 0.96,
  ];
  return { top, bot };
}

/** Generates CSS linear-gradient string for given top and bottom OKLab colors. */
export function makeGradient(top: OklabColor, bot: OklabColor): string {
  return `linear-gradient(180deg, ${labCss(top)}, ${labCss(bot)})`;
}
