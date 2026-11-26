/*
 * The song's colour and length as Encore shows them (2026-11-14). The colour comes from the cover (the song's screen
 * colour), lifted to a light, clear card colour so dark ink reads on it: its OKLCH lightness set to 0.78 and its
 * chroma tripled, to at most 0.17, with the hue kept. It only appears where the cover is on screen (the song card),
 * never on Sing. Without a screen colour the card is ivory.
 *
 * Worked out here rather than with CSS relative colours (oklch(from …)), which the app's webview doesn't draw.
 */

const IVORY = '#F4EFE6';
const cache = new Map<string, string>();

/** The card colour for a song's screen colour (or a song that has one), as a hex colour. */
export function cardColor(song: { screen_color?: string | null } | string | null | undefined): string {
  const c = typeof song === 'string' ? song : song?.screen_color;
  if (!c) return IVORY;
  let out = cache.get(c);
  if (!out) {
    out = liftColor(c) ?? IVORY;
    cache.set(c, out);
  }
  return out;
}

/** A duration in ms as m:ss. */
export function minutes(ms: number): string {
  return `${Math.floor(ms / 60000)}:${String(Math.floor((ms % 60000) / 1000)).padStart(2, '0')}`;
}

function liftColor(hex: string): string | null {
  const m = /^#?([0-9a-f]{6}|[0-9a-f]{3})$/i.exec(hex.trim());
  if (!m) return null;
  const h = m[1].length === 3 ? m[1].replace(/./g, (x) => x + x) : m[1];
  const [r, g, b] = [0, 2, 4].map((i) => toLinear(parseInt(h.slice(i, i + 2), 16) / 255));
  // sRGB → OKLab → OKLCH
  const l_ = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m_ = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s_ = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const A = 1.9779984951 * l_ - 2.428592205 * m_ + 0.4505937099 * s_;
  const B = 0.0259040371 * l_ + 0.7827717662 * m_ - 0.808675766 * s_;
  const hue = Math.atan2(B, A);
  const chroma = Math.min(0.17, Math.hypot(A, B) * 3);
  // OKLCH (0.78, chroma, hue) → sRGB, pulling chroma in until it fits the gamut
  for (let c = chroma; c >= 0; c -= 0.005) {
    const rgb = fromOklab(0.78, c * Math.cos(hue), c * Math.sin(hue));
    if (rgb.every((v) => v >= -0.0005 && v <= 1.0005))
      return (
        '#' +
        rgb
          .map((v) =>
            Math.round(toGamma(Math.min(1, Math.max(0, v))) * 255)
              .toString(16)
              .padStart(2, '0')
          )
          .join('')
      );
  }
  return null;
}

function fromOklab(L: number, a: number, b: number): number[] {
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

const toLinear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const toGamma = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
