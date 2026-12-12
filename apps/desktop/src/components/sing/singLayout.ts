import type { MicColor } from '../../design-system/lib.ts';

export type LaneMode = 'part' | 'mic';

export interface LayoutSinger {
  micNumber: number;
  partIndex: number;
  name: string;
  color?: MicColor | (string & {});
  /** The singer's emoji: drawn in their colour circle (pointer, lane badge, score bar) instead of the mic number. */
  emoji?: string;
}

export interface LayoutPart {
  index: number;
  name?: string;
}

export interface LaneLayout {
  partIndex: number;
  partLabel: string;
  kind: 'lane' | 'dim';
  x: number;
  y: number;
  w: number;
  h: number;
  nowX: number;
  pps: number;
  mics: LayoutSinger[];
  firstInPart: boolean;
  isHalfWidth: boolean;
}

export interface LyricBlockLayout {
  partIndex: number;
  kind: 'lane' | 'dim';
  x: number;
  y: number;
  w: number;
  h: number;
  currentFontSize: number;
  nextFontSize: number;
}

export interface ScoreCardLayout {
  singer: LayoutSinger;
  isNarrow: boolean;
  gapBefore: boolean;
}

export interface ScoreBarLayout {
  x: number;
  y: number;
  w: number;
  h: number;
  cards: ScoreCardLayout[];
}

export interface OverviewLayout {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface SafeAreaLayout {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
}

export interface SingLayout {
  safeArea: SafeAreaLayout;
  scoreBar: ScoreBarLayout;
  overview: OverviewLayout;
  lanes: LaneLayout[];
  lyrics: LyricBlockLayout[];
  laneMode: LaneMode;
  stageWidth: number;
  stageHeight: number;
}

// Layout constants at 1920x1080 reference
const SAFE_X = 96;
const SAFE_TOP = 56;
const SAFE_BOTTOM_MARGIN = 44;
const SCORE_BAR_H = 88;
const GAP_SCORE_OVERVIEW = 8;
const OV_H = 14;
const GAP_OVERVIEW_LANES = 10;
const GAP = 14;
const LANE_GAP = 8;

const LYRICS_FULL: Record<number, [number, number, number]> = {
  1: [72, 40, 268],
  2: [60, 32, 144],
};
const LYRICS_CELL: [number, number, number] = [46, 26, 112];
const LYRICS_SECTION: Record<number, [number, number, number]> = {
  1: [60, 32, 144],
  2: [50, 28, 124],
  3: [40, 24, 104],
};

const PART_LETTERS = ['A', 'B', 'C'];

export interface ComputeSingLayoutParams {
  parts: LayoutPart[] | number;
  singers: LayoutSinger[];
  laneMode?: LaneMode;
  stageWidth?: number;
  stageHeight?: number;
}

export function computeSingLayout({
  parts: inputParts,
  singers,
  laneMode = 'part',
  stageWidth = 1920,
  stageHeight = 1080,
}: ComputeSingLayoutParams): SingLayout {
  const numParts = typeof inputParts === 'number' ? inputParts : Math.max(1, inputParts.length);
  const normalizedParts: LayoutPart[] =
    typeof inputParts === 'number'
      ? Array.from({ length: numParts }, (_, i) => ({ index: i, name: `Part ${PART_LETTERS[i] || i + 1}` }))
      : inputParts;

  const X0 = SAFE_X;
  const W = stageWidth - 2 * SAFE_X;
  const safeTop = SAFE_TOP;
  const BOTTOM = stageHeight - SAFE_BOTTOM_MARGIN;

  const OV_Y = safeTop + SCORE_BAR_H + GAP_SCORE_OVERVIEW;
  const TOP = OV_Y + OV_H + GAP_OVERVIEW_LANES;

  const HALF = (W - GAP) / 2;

  const partMics = (partIdx: number) =>
    singers.filter((s) => Math.min(Math.max(0, s.partIndex), normalizedParts.length - 1) === partIdx);
  const kind = (partIdx: number): 'lane' | 'dim' => (partMics(partIdx).length > 0 ? 'lane' : 'dim');

  const byMic = laneMode === 'mic';
  const laneCount = normalizedParts.reduce(
    (acc, p) => acc + (byMic && kind(p.index) === 'lane' ? partMics(p.index).length : 1),
    0
  );

  const lanes: LaneLayout[] = [];
  const lyrics: LyricBlockLayout[] = [];

  if (laneCount >= 3 && !byMic) {
    // Case 1: Per part with 3 lanes: 2x2 with one empty cell.
    // Each part keeps its lyrics under its own lane.
    const [cur, nxt, lyrH] = LYRICS_CELL;
    const cellH = (BOTTOM - TOP - GAP) / 2;
    const laneH = cellH - lyrH - GAP;

    normalizedParts.forEach((p, idx) => {
      const col = idx % 2;
      const row = Math.floor(idx / 2);
      const cellTop = TOP + row * (cellH + GAP);
      const geoX = X0 + col * (HALF + GAP);
      const geoW = HALF;
      const geoNow = geoX + 130;
      const geoPps = 220;
      const pm = partMics(p.index);

      lanes.push({
        partIndex: p.index,
        partLabel: `Part ${PART_LETTERS[p.index] || p.index + 1}`,
        kind: kind(p.index),
        x: geoX,
        y: cellTop,
        w: geoW,
        h: laneH,
        nowX: geoNow,
        pps: geoPps,
        mics: pm,
        firstInPart: true,
        isHalfWidth: true,
      });

      lyrics.push({
        partIndex: p.index,
        kind: kind(p.index),
        x: geoX,
        y: cellTop + cellH - lyrH,
        w: geoW,
        h: lyrH,
        currentFontSize: cur,
        nextFontSize: nxt,
      });
    });
  } else if (laneCount >= 3) {
    // Case 2: Per mic with 3 or more lanes.
    // Two columns inside each part, with that part's lyrics full width below.
    const lyricsConfig = LYRICS_SECTION[normalizedParts.length] || LYRICS_SECTION[1];
    const [cur, nxt, lyrH] = lyricsConfig;

    const laneRows = normalizedParts.reduce((acc, p) => acc + Math.max(1, Math.ceil(partMics(p.index).length / 2)), 0);
    const avail =
      BOTTOM -
      TOP -
      GAP * (normalizedParts.length - 1) -
      normalizedParts.length * (lyrH + GAP) -
      LANE_GAP * (laneRows - normalizedParts.length);
    const laneH = avail / laneRows;

    let y = TOP;
    normalizedParts.forEach((p) => {
      const pm = partMics(p.index);
      const groups = pm.length > 0 ? pm.map((m) => [m]) : [[]];
      const n = Math.ceil(groups.length / 2);

      groups.forEach((g, i) => {
        const col = i % 2;
        const row = Math.floor(i / 2);
        const geoX = X0 + col * (HALF + GAP);
        const geoW = HALF;
        const geoNow = geoX + 130;
        const geoPps = 220;
        const laneY = y + row * (laneH + LANE_GAP);

        lanes.push({
          partIndex: p.index,
          partLabel: `Part ${PART_LETTERS[p.index] || p.index + 1}`,
          kind: g.length > 0 ? 'lane' : 'dim',
          x: geoX,
          y: laneY,
          w: geoW,
          h: laneH,
          nowX: geoNow,
          pps: geoPps,
          mics: g,
          firstInPart: i === 0,
          isHalfWidth: true,
        });
      });

      y += n * laneH + (n - 1) * LANE_GAP + GAP;

      lyrics.push({
        partIndex: p.index,
        kind: kind(p.index),
        x: X0,
        y,
        w: W,
        h: lyrH,
        currentFontSize: cur,
        nextFontSize: nxt,
      });

      y += lyrH + GAP;
    });
  } else {
    // Case 3: 1 or 2 lanes, stacked full width.
    const countKey = Math.max(1, Math.min(2, laneCount));
    const [cur, nxt, lyrH] = LYRICS_FULL[countKey];
    const avail =
      BOTTOM -
      TOP -
      GAP * (normalizedParts.length - 1) -
      normalizedParts.length * (lyrH + GAP) -
      LANE_GAP * (laneCount - normalizedParts.length);
    const laneH = avail / laneCount;

    let y = TOP;
    normalizedParts.forEach((p) => {
      const pm = partMics(p.index);
      const groups = byMic && pm.length > 0 ? pm.map((m) => [m]) : [pm];

      groups.forEach((g, i) => {
        lanes.push({
          partIndex: p.index,
          partLabel: `Part ${PART_LETTERS[p.index] || p.index + 1}`,
          kind: g.length > 0 ? 'lane' : 'dim',
          x: X0,
          y,
          w: W,
          h: laneH,
          nowX: X0 + 360,
          pps: 300,
          mics: g,
          firstInPart: i === 0,
          isHalfWidth: false,
        });
        y += laneH + (i < groups.length - 1 ? LANE_GAP : GAP);
      });

      lyrics.push({
        partIndex: p.index,
        kind: kind(p.index),
        x: X0,
        y,
        w: W,
        h: lyrH,
        currentFontSize: cur,
        nextFontSize: nxt,
      });

      y += lyrH + GAP;
    });
  }

  // Score cards layout
  const sortedSingers = [...singers].sort((a, b) => a.partIndex - b.partIndex || a.micNumber - b.micNumber);
  let lastPart: number | null = null;
  const cards: ScoreCardLayout[] = sortedSingers.map((s) => {
    const gapBefore = lastPart !== null && lastPart !== s.partIndex;
    lastPart = s.partIndex;
    return {
      singer: s,
      isNarrow: sortedSingers.length >= 5,
      gapBefore,
    };
  });

  return {
    safeArea: {
      left: X0,
      top: safeTop,
      right: stageWidth - SAFE_X,
      bottom: BOTTOM,
      width: W,
      height: BOTTOM - safeTop,
    },
    scoreBar: {
      x: X0,
      y: safeTop,
      w: W,
      h: SCORE_BAR_H,
      cards,
    },
    overview: {
      x: X0,
      y: OV_Y,
      w: W,
      h: OV_H,
    },
    lanes,
    lyrics,
    laneMode,
    stageWidth,
    stageHeight,
  };
}
