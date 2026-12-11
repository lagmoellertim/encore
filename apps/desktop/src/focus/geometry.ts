import type { Direction } from '../input/types';
import type { FocusItem, FocusRegionConfig } from './types';

export interface RectLike {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
  cx: number;
  cy: number;
}

export function toRectLike(rect: DOMRect): RectLike {
  return {
    left: rect.left,
    top: rect.top,
    right: rect.right,
    bottom: rect.bottom,
    width: rect.width,
    height: rect.height,
    cx: rect.left + rect.width / 2,
    cy: rect.top + rect.height / 2,
  };
}

export function getStageScale(node: HTMLElement | null): number {
  if (!node) return 1;
  const stageEl = node.closest<HTMLElement>('.enc-stage');
  if (!stageEl) return 1;
  const rect = stageEl.getBoundingClientRect();
  if (rect.width > 0) {
    const unscaledWidth = stageEl.offsetWidth || 1920;
    return rect.width / unscaledWidth;
  }
  return 1;
}

export function getItemRect(item: FocusItem): RectLike | null {
  if (item.node) {
    const rect = item.node.getBoundingClientRect();
    if (rect.width > 0 || rect.height > 0) {
      item.lastRect = rect;
      return toRectLike(rect);
    }
  }
  if (item.lastRect) {
    return toRectLike(item.lastRect);
  }
  return null;
}

/**
 * Calculates a directional score between the current item and a candidate.
 * Lower score = better candidate.
 * Returns Infinity if candidate is not in the specified direction.
 */
export function scoreCandidate(current: RectLike, candidate: RectLike, direction: Direction): number {
  let primaryGap = 0;
  let orthoOverlap: number;
  let orthoGap = 0;
  let orthoCenterDiff = 0;

  switch (direction) {
    case 'right': {
      // Must be to the right
      if (candidate.cx <= current.cx + 1) return Infinity;
      if (candidate.left < current.left + 2) return Infinity;

      const dx = candidate.cx - current.cx;
      const dy = Math.abs(candidate.cy - current.cy);
      // Angular cone limit (approx 75 deg cone)
      if (dx > 0 && dy > dx * 4.0) return Infinity;

      primaryGap =
        candidate.left >= current.right ? candidate.left - current.right : Math.max(0, candidate.cx - current.cx) * 0.5;

      orthoOverlap = Math.max(0, Math.min(current.bottom, candidate.bottom) - Math.max(current.top, candidate.top));
      if (orthoOverlap > 0) {
        orthoGap = 0;
        orthoCenterDiff = Math.abs(current.cy - candidate.cy) * 0.2;
      } else {
        orthoGap = Math.min(Math.abs(current.top - candidate.bottom), Math.abs(candidate.top - current.bottom));
        orthoCenterDiff = Math.abs(current.cy - candidate.cy) * 0.5;
      }
      break;
    }
    case 'left': {
      // Must be to the left
      if (candidate.cx >= current.cx - 1) return Infinity;
      if (candidate.right > current.right - 2) return Infinity;

      const dx = current.cx - candidate.cx;
      const dy = Math.abs(current.cy - candidate.cy);
      if (dx > 0 && dy > dx * 4.0) return Infinity;

      primaryGap =
        current.left >= candidate.right ? current.left - candidate.right : Math.max(0, current.cx - candidate.cx) * 0.5;

      orthoOverlap = Math.max(0, Math.min(current.bottom, candidate.bottom) - Math.max(current.top, candidate.top));
      if (orthoOverlap > 0) {
        orthoGap = 0;
        orthoCenterDiff = Math.abs(current.cy - candidate.cy) * 0.2;
      } else {
        orthoGap = Math.min(Math.abs(current.top - candidate.bottom), Math.abs(candidate.top - current.bottom));
        orthoCenterDiff = Math.abs(current.cy - candidate.cy) * 0.5;
      }
      break;
    }
    case 'down': {
      // Must be below
      if (candidate.cy <= current.cy + 1) return Infinity;
      if (candidate.top < current.top + 2) return Infinity;

      const dy = candidate.cy - current.cy;
      const dx = Math.abs(candidate.cx - current.cx);
      if (dy > 0 && dx > dy * 4.0) return Infinity;

      primaryGap =
        candidate.top >= current.bottom ? candidate.top - current.bottom : Math.max(0, candidate.cy - current.cy) * 0.5;

      orthoOverlap = Math.max(0, Math.min(current.right, candidate.right) - Math.max(current.left, candidate.left));
      if (orthoOverlap > 0) {
        orthoGap = 0;
        orthoCenterDiff = Math.abs(current.cx - candidate.cx) * 0.2;
      } else {
        orthoGap = Math.min(Math.abs(current.left - candidate.right), Math.abs(candidate.left - current.right));
        orthoCenterDiff = Math.abs(current.cx - candidate.cx) * 0.5;
      }
      break;
    }
    case 'up': {
      // Must be above
      if (candidate.cy >= current.cy - 1) return Infinity;
      if (candidate.bottom > current.bottom - 2) return Infinity;

      const dy = current.cy - candidate.cy;
      const dx = Math.abs(candidate.cx - current.cx);
      if (dy > 0 && dx > dy * 4.0) return Infinity;

      primaryGap =
        current.top >= candidate.bottom ? current.top - candidate.bottom : Math.max(0, current.cy - candidate.cy) * 0.5;

      orthoOverlap = Math.max(0, Math.min(current.right, candidate.right) - Math.max(current.left, candidate.left));
      if (orthoOverlap > 0) {
        orthoGap = 0;
        orthoCenterDiff = Math.abs(current.cx - candidate.cx) * 0.2;
      } else {
        orthoGap = Math.min(Math.abs(current.left - candidate.right), Math.abs(candidate.left - current.right));
        orthoCenterDiff = Math.abs(current.cx - candidate.cx) * 0.5;
      }
      break;
    }
  }

  return primaryGap + orthoGap * 2.5 + orthoCenterDiff;
}

/**
 * Finds the best spatial navigation candidate in a given direction.
 */
export function findCandidateInDirection(
  current: FocusItem,
  allCandidates: FocusItem[],
  direction: Direction,
  currentRegion?: FocusRegionConfig,
  regionsMap?: Map<string, FocusRegionConfig>
): FocusItem | null {
  const currentRect = getItemRect(current);
  if (!currentRect) return null;

  const validCandidates = allCandidates.filter((c) => c.id !== current.id && !c.disabled && (c.node || c.lastRect));

  // If inside a region, first evaluate candidates inside that same region
  if (current.regionId) {
    const regionCandidates = validCandidates.filter((c) => c.regionId === current.regionId);

    let bestRegionCandidate: FocusItem | null = null;
    let lowestRegionScore = Infinity;

    for (const cand of regionCandidates) {
      const rect = getItemRect(cand);
      if (!rect) continue;
      const score = scoreCandidate(currentRect, rect, direction);
      if (score < lowestRegionScore) {
        lowestRegionScore = score;
        bestRegionCandidate = cand;
      }
    }

    if (bestRegionCandidate && lowestRegionScore < Infinity) {
      return bestRegionCandidate;
    }

    // If region has wrap enabled (e.g. pickers), wrap to the opposite extreme
    if (currentRegion?.wrap && regionCandidates.length > 0) {
      return wrapWithinRegion(currentRect, regionCandidates, direction);
    }
  }

  // Cross-region or uncontained search across all candidates in scope
  let bestCandidate: FocusItem | null = null;
  let lowestScore = Infinity;

  for (const cand of validCandidates) {
    // If the candidate belongs to a different region that has memory,
    // we can check if it's the remembered item of that region
    const candRegion = cand.regionId && regionsMap ? regionsMap.get(cand.regionId) : undefined;
    if (candRegion?.memory && candRegion.lastFocusedId && cand.id !== candRegion.lastFocusedId) {
      // If region has memory, skip non-remembered items in that region if the remembered one is available
      const rememberedItem = validCandidates.find((c) => c.id === candRegion.lastFocusedId);
      if (rememberedItem) continue;
    }

    const rect = getItemRect(cand);
    if (!rect) continue;

    const score = scoreCandidate(currentRect, rect, direction);
    if (score < lowestScore) {
      lowestScore = score;
      bestCandidate = cand;
    }
  }

  return bestCandidate;
}

/**
 * Wraps within a region when reaching boundary (pickers only).
 */
function wrapWithinRegion(
  currentRect: RectLike,
  regionCandidates: FocusItem[],
  direction: Direction
): FocusItem | null {
  let chosen: FocusItem | null = null;

  switch (direction) {
    case 'right': {
      // Find candidate furthest to the left (smallest cx / left)
      let minX = Infinity;
      for (const cand of regionCandidates) {
        const rect = getItemRect(cand);
        if (rect && rect.cx < minX) {
          minX = rect.cx;
          chosen = cand;
        }
      }
      break;
    }
    case 'left': {
      // Find candidate furthest to the right (largest cx / right)
      let maxX = -Infinity;
      for (const cand of regionCandidates) {
        const rect = getItemRect(cand);
        if (rect && rect.cx > maxX) {
          maxX = rect.cx;
          chosen = cand;
        }
      }
      break;
    }
    case 'down': {
      // Find candidate furthest to the top (smallest cy / top)
      let minY = Infinity;
      for (const cand of regionCandidates) {
        const rect = getItemRect(cand);
        if (rect && rect.cy < minY) {
          minY = rect.cy;
          chosen = cand;
        }
      }
      break;
    }
    case 'up': {
      // Find candidate furthest to the bottom (largest cy / bottom)
      let maxY = -Infinity;
      for (const cand of regionCandidates) {
        const rect = getItemRect(cand);
        if (rect && rect.cy > maxY) {
          maxY = rect.cy;
          chosen = cand;
        }
      }
      break;
    }
  }

  return chosen;
}

/**
 * Finds the nearest candidate to a given rectangle (used when current focused item is removed).
 */
export function findNearestCandidate(lastRect: DOMRect | RectLike, candidates: FocusItem[]): FocusItem | null {
  const target: RectLike = 'cx' in lastRect ? lastRect : toRectLike(lastRect);

  let best: FocusItem | null = null;
  let minDist = Infinity;

  for (const cand of candidates) {
    if (cand.disabled) continue;
    const rect = getItemRect(cand);
    if (!rect) continue;

    const dx = rect.cx - target.cx;
    const dy = rect.cy - target.cy;
    const dist = Math.hypot(dx, dy);

    if (dist < minDist) {
      minDist = dist;
      best = cand;
    }
  }

  return best;
}

/**
 * Finds a primary action or the first available candidate in scope.
 */
export function findPrimaryOrFirst(candidates: FocusItem[]): FocusItem | null {
  const valid = candidates.filter((c) => !c.disabled && (c.node || c.lastRect));
  if (valid.length === 0) return null;

  const auto = valid.find((c) => c.autoFocus);
  if (auto) return auto;

  const primary = valid.find((c) => c.isPrimary);
  if (primary) return primary;

  return valid[0] || null;
}

/**
 * The nearest of `candidates` from `from` in `direction`, for arrows on a screen of hand-placed controls (Get Ready).
 * Only controls wholly on that side count, and with groups, up and down stay in `fromGroup`. The best `scoreCandidate` first; when nothing lies in the direction's cone,
 * the nearest control on that side at all, so a move toward a control off to the side (Start, at the right below the
 * parts) still gets there.
 */
export function nearestInDirection<T>(
  from: RectLike,
  candidates: { item: T; rect: RectLike; group?: string }[],
  direction: Direction,
  fromGroup?: string
): T | null {
  // Only what lies wholly on that side: right from a row as wide as the screen goes nowhere, not down to a corner.
  const beyond = (r: RectLike) =>
    direction === 'right'
      ? r.left >= from.right - 1
      : direction === 'left'
        ? r.right <= from.left + 1
        : direction === 'down'
          ? r.top >= from.bottom - 1
          : r.bottom <= from.top + 1;
  // Up and down stay in the area they start in (a column of controls); left and right go across areas.
  const vertical = direction === 'up' || direction === 'down';
  candidates = candidates.filter(
    (c) => beyond(c.rect) && !(vertical && fromGroup !== undefined && c.group !== fromGroup)
  );
  let best: { item: T } | null = null;
  let bestScore = Infinity;
  for (const c of candidates) {
    const score = scoreCandidate(from, c.rect, direction);
    if (score < bestScore) {
      bestScore = score;
      best = c;
    }
  }
  if (best) return best.item;
  const horizontal = direction === 'left' || direction === 'right';
  for (const c of candidates) {
    const r = c.rect;
    const along =
      direction === 'right'
        ? r.cx - from.cx
        : direction === 'left'
          ? from.cx - r.cx
          : direction === 'down'
            ? r.cy - from.cy
            : from.cy - r.cy;
    if (along <= 1) continue;
    const across = horizontal ? Math.abs(r.cy - from.cy) : Math.abs(r.cx - from.cx);
    const score = along + across * 2;
    if (score < bestScore) {
      bestScore = score;
      best = c;
    }
  }
  return best ? best.item : null;
}
