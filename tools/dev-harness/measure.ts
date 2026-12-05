import * as tools from './tools.ts';

/** Runs in the page. Returns one line per problem it can measure. */
const MEASURE = `
  const fill = FILL_SELECTORS;
  const problems = [];
  const W = window.innerWidth, H = window.innerHeight;
  const shown = (el) => {
    const s = getComputedStyle(el), r = el.getBoundingClientRect();
    return s.display !== 'none' && s.visibility !== 'hidden' && Number(s.opacity) > 0 && r.width > 1 && r.height > 1;
  };
  const describe = (el) => {
    const name = el.getAttribute('aria-label') || (el.textContent || '').trim().slice(0, 30);
    const cls = typeof el.className === 'string' ? el.className.split(' ')[0] : el.tagName.toLowerCase();
    return name ? cls + ' "' + name + '"' : cls;
  };
  const isOuter = (el) => el === document.body || el === document.documentElement || el.classList.contains('enc-stage') || el.classList.contains('enc-stage-frame');
  const clipper = (el) => {
    for (let p = el.parentElement; p && !isOuter(p); p = p.parentElement) {
      const s = getComputedStyle(p);
      if (s.overflowX !== 'visible' || s.overflowY !== 'visible') return p;
    }
    return null;
  };
  const root = document.querySelector('.enc-stage') || document.body;
  const stage = root.getBoundingClientRect();
  const left = Math.max(0, stage.left), top = Math.max(0, stage.top), right = Math.min(W, stage.right), bottom = Math.min(H, stage.bottom);

  // Only the outermost element past the edge, and not things a scrolling area clips on purpose.
  for (const el of root.querySelectorAll('*')) {
    if (!shown(el) || clipper(el) || el.closest('svg')) continue;
    const r = el.getBoundingClientRect();
    const out = Math.round(Math.max(left - r.left, r.right - right, top - r.top, r.bottom - bottom));
    if (out <= 1) continue;
    const parent = el.parentElement.getBoundingClientRect();
    if (!isOuter(el.parentElement) && Math.max(left - parent.left, parent.right - right, top - parent.top, parent.bottom - bottom) > 1) continue;
    problems.push('Past the window edge by ' + out + ' px: ' + describe(el));
  }

  // The TV-safe margins, for anything that doesn't deliberately span the whole screen.
  const css = getComputedStyle(root);
  const scale = stage.width / (root.offsetWidth || stage.width);
  const margin = (name) => (parseFloat(css.getPropertyValue(name)) || 0) * scale;
  const sx = margin('--safe-x'), st = margin('--safe-top'), sb = margin('--safe-bottom');
  if (sx || st || sb) {
    const beyond = (r) => Math.round(Math.max(stage.left + sx - r.left, r.right - (stage.right - sx), stage.top + st - r.top, r.bottom - (stage.bottom - sb)) / scale);
    for (const el of root.querySelectorAll('*')) {
      // data-ring-bleed: room for the focus ring around content that itself stays inside the margins.
      if (!shown(el) || clipper(el) || el.closest('svg') || el.hasAttribute('data-ring-bleed')) continue;
      const r = el.getBoundingClientRect();
      if (r.width >= stage.width * 0.95 || fill.some((sel) => el.matches(sel))) continue;
      const out = beyond(r);
      if (out <= 1 || beyond(el.parentElement.getBoundingClientRect()) > 1 && el.parentElement.getBoundingClientRect().width < stage.width * 0.95) continue;
      problems.push('Outside the TV-safe area by ' + out + ' px at 1080p: ' + describe(el));
    }
  }

  for (const svg of root.querySelectorAll('svg')) {
    if (!shown(svg)) continue;
    const paths = [...svg.querySelectorAll('path')];
    if (paths.length && paths.every((p) => !/^\\s*[Mm]/.test(p.getAttribute('d') || ''))) {
      problems.push('Empty icon, invalid path "' + (paths[0].getAttribute('d') || '') + '": ' + describe(svg.parentElement).split(' ')[0]);
    }
  }

  for (const sel of fill) {
    const el = document.querySelector(sel);
    if (!el) { problems.push('Should cover the whole window, but is missing: ' + sel); continue; }
    const r = el.getBoundingClientRect();
    if (r.left > 1 || r.top > 1 || r.right < W - 1 || r.bottom < H - 1) {
      problems.push('Should cover the whole window ' + W + 'x' + H + ', but covers ' + Math.round(r.width) + 'x' + Math.round(r.height) + ': ' + sel);
    }
  }

  // Encore marks the one element with pad focus with data-focus.
  // Behind an open sheet or dialog the screen keeps its ring, under the veil: only the overlay's own counts.
  const overlays = root.querySelectorAll('.enck-overlay');
  const topOverlay = overlays.length ? overlays[overlays.length - 1] : null;
  const focused = [...root.querySelectorAll('[data-focus]')].filter((e) => shown(e) && (!topOverlay || topOverlay.contains(e)));
  if (focused.length > 1) problems.push('More than one focus ring: ' + focused.map(describe).join(', '));
  for (const el of focused) {
    // The ring is an outline, often on a child, and bounding boxes leave outlines out.
    for (const ringEl of [el, ...el.querySelectorAll('*')]) {
      const s = getComputedStyle(ringEl);
      const width = s.outlineStyle === 'none' ? 0 : parseFloat(s.outlineWidth) || 0;
      if (!width || s.outlineColor === 'rgba(0, 0, 0, 0)') continue;
      const scale = root.getBoundingClientRect().width / (root.offsetWidth || 1);
      const out = (width + (parseFloat(s.outlineOffset) || 0)) * scale;
      const c = clipper(ringEl);
      const r = ringEl.getBoundingClientRect(), b = c ? c.getBoundingClientRect() : { left, top, right, bottom };
      if (c && (r.bottom <= b.top || r.top >= b.bottom || r.right <= b.left || r.left >= b.right)) {
        continue;
      }
      if (r.left - out < b.left - 1 || r.right + out > b.right + 1 || r.top - out < b.top - 1 || r.bottom + out > b.bottom + 1) {
        problems.push('Focus ring is cut off: ' + describe(el));
      }
    }
  }

  const clicks = [...root.querySelectorAll('.enc-glyph')].filter((g) => shown(g) && (g.textContent || '').trim() === 'Click');
  if (clicks.length) problems.push('Mouse hints show a "Click" badge instead of plain labels: ' + clicks.length + ' badges');
  return problems;
`;

/** The measurement as a function body, for any page: `return`s one line per problem. */
export const measureScript = (mustFillWindow: string[] = []): string =>
  MEASURE.replace('FILL_SELECTORS', JSON.stringify(mustFillWindow));

/** What a script can judge exactly on the current screen, one line per problem. */
export const measureProblems = async (mustFillWindow: string[] = []): Promise<string[]> =>
  (await tools.evalJs(measureScript(mustFillWindow))) as string[];
