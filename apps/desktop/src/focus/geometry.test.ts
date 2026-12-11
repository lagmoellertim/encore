import { nearestInDirection, type RectLike } from './geometry.ts';

/**
 * Unit check for nearestInDirection on Get Ready's layout at 1920×1080: the song card on the left (Key, Vocals,
 * Singers, Preview stacked at its foot), the parts to its right with their rows and Add buttons, and Start at the
 * bottom right. Arrows go where the eye expects.
 */

function rect(left: number, top: number, width: number, height: number): RectLike {
  return {
    left,
    top,
    right: left + width,
    bottom: top + height,
    width,
    height,
    cx: left + width / 2,
    cy: top + height / 2,
  };
}

const card = {
  key: rect(120, 688, 392, 52),
  vocals: rect(120, 748, 392, 52),
  singers: rect(120, 808, 392, 52),
  preview: rect(120, 870, 392, 56),
};
const duet = {
  ...card,
  'slot-1': rect(584, 270, 610, 80),
  'slot-2': rect(584, 360, 610, 80),
  'add-0': rect(584, 450, 610, 60),
  'slot-3': rect(1214, 270, 610, 80),
  'add-1': rect(1214, 360, 610, 60),
  start: rect(1514, 872, 300, 52),
};
const solo = {
  ...card,
  'slot-1': rect(584, 270, 1240, 80),
  'add-0': rect(584, 360, 1240, 60),
  start: rect(1514, 872, 300, 52),
};

type Layout = Record<string, RectLike>;
type Dir = 'up' | 'down' | 'left' | 'right';
// Get Ready's two areas: the card's controls, and the singers with Start.
const groupOf = (id: string) => (id in card ? 'card' : 'singers');
const move = (layout: Layout, from: string, dir: Dir) =>
  nearestInDirection(
    layout[from],
    Object.entries(layout)
      .filter(([id]) => id !== from)
      .map(([item, r]) => ({ item, rect: r, group: groupOf(item) })),
    dir,
    groupOf(from)
  );

const problems: string[] = [];
const expect = (layout: Layout, name: string, from: string, dir: Dir, to: string | null) => {
  const got = move(layout, from, dir);
  if (got !== to) problems.push(`${name}: ${dir} from ${from} went to ${got}, expected ${to}`);
};

// Within the card: a column.
expect(duet, 'duet', 'key', 'down', 'vocals');
expect(duet, 'duet', 'singers', 'down', 'preview');
expect(duet, 'duet', 'preview', 'up', 'singers');
expect(duet, 'duet', 'key', 'up', null);
expect(duet, 'duet', 'preview', 'down', null);
// Card to singers and back.
expect(duet, 'duet', 'key', 'right', 'add-0');
expect(duet, 'duet', 'slot-1', 'left', 'key');
expect(duet, 'duet', 'preview', 'right', 'start');
expect(duet, 'duet', 'start', 'left', 'preview');
// Within the parts: down a part, across parts.
expect(duet, 'duet', 'slot-1', 'down', 'slot-2');
expect(duet, 'duet', 'slot-1', 'right', 'slot-3');
expect(duet, 'duet', 'slot-3', 'left', 'slot-1');
expect(duet, 'duet', 'slot-3', 'right', null);
// To Start and back up.
expect(duet, 'duet', 'add-0', 'down', 'start');
expect(duet, 'duet', 'add-1', 'down', 'start');
expect(duet, 'duet', 'start', 'up', 'add-1');
// One part as wide as the screen: right goes nowhere (not down to Start).
expect(solo, 'solo', 'slot-1', 'right', null);
expect(solo, 'solo', 'add-0', 'down', 'start');
expect(solo, 'solo', 'start', 'up', 'add-0');

if (problems.length > 0) {
  throw new Error(`nearestInDirection check failed:\n${problems.join('\n')}`);
}
