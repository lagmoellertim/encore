/*
 * Player emojis (2026-12-12): a player's emoji sits in their mic's colour circle wherever the circle shows (the pitch
 * pointer while singing, the score bar, Get Ready, Results), so two singers on shades of one colour tell their
 * circles apart. Kept with the name. The picker shows EMOJI_CATEGORIES one tab at a time and searches their words;
 * any other emoji can be typed or pasted into the search. No imports, so its test runs on plain node.
 */

export type EmojiEntry = readonly [emoji: string, words: string];

/**
 * The emojis the picker starts with, in the categories its tabs show, each with the words search finds it by: clear
 * shapes that read well when small.
 */
export const EMOJI_CATEGORIES: ReadonlyArray<{ name: string; emojis: ReadonlyArray<EmojiEntry> }> = [
  {
    name: 'Animals',
    emojis: [
      ['🐶', 'dog puppy animal'],
      ['🐱', 'cat kitten animal'],
      ['🦊', 'fox animal'],
      ['🐻', 'bear animal'],
      ['🐼', 'panda bear animal'],
      ['🐨', 'koala animal'],
      ['🐯', 'tiger animal'],
      ['🦁', 'lion animal'],
      ['🐮', 'cow animal'],
      ['🐷', 'pig animal'],
      ['🐸', 'frog animal'],
      ['🐵', 'monkey animal'],
      ['🐔', 'chicken hen animal bird'],
      ['🐧', 'penguin animal bird'],
      ['🦉', 'owl animal bird'],
      ['🦄', 'unicorn horse animal'],
      ['🐝', 'bee insect animal'],
      ['🦋', 'butterfly insect animal'],
      ['🐞', 'ladybug beetle insect animal'],
      ['🐢', 'turtle animal'],
      ['🐙', 'octopus animal sea'],
      ['🦀', 'crab animal sea'],
      ['🐳', 'whale animal sea'],
      ['🐬', 'dolphin animal sea'],
      ['🦈', 'shark animal sea fish'],
      ['🐠', 'fish tropical animal sea'],
      ['🦖', 'dinosaur t-rex animal'],
      ['🐉', 'dragon animal'],
      ['🦒', 'giraffe animal'],
      ['🐘', 'elephant animal'],
      ['🦔', 'hedgehog animal'],
      ['🐰', 'rabbit bunny animal'],
      ['🐭', 'mouse animal'],
      ['🦩', 'flamingo animal bird pink'],
      ['🦜', 'parrot animal bird'],
      ['🐌', 'snail animal'],
    ],
  },
  {
    name: 'Food',
    emojis: [
      ['🍕', 'pizza food'],
      ['🍔', 'burger hamburger food'],
      ['🌮', 'taco food'],
      ['🍩', 'donut doughnut food sweet'],
      ['🍦', 'ice cream food sweet'],
      ['🧁', 'cupcake cake food sweet'],
      ['🍪', 'cookie biscuit food sweet'],
      ['🍫', 'chocolate food sweet'],
      ['🍿', 'popcorn food'],
      ['🥨', 'pretzel food'],
      ['🍓', 'strawberry fruit food'],
      ['🍒', 'cherry cherries fruit food'],
      ['🍉', 'watermelon melon fruit food'],
      ['🍌', 'banana fruit food'],
      ['🍍', 'pineapple fruit food'],
      ['🥑', 'avocado fruit food'],
      ['🍋', 'lemon fruit food yellow'],
      ['🍎', 'apple fruit food red'],
      ['🥕', 'carrot vegetable food'],
      ['🍆', 'aubergine eggplant vegetable food'],
      ['🌶️', 'chili pepper hot food'],
      ['🍄', 'mushroom food'],
      ['☕', 'coffee drink hot'],
      ['🍹', 'cocktail drink'],
      ['🍺', 'beer drink'],
      ['🥂', 'cheers champagne drink'],
    ],
  },
  {
    name: 'Nature',
    emojis: [
      ['🌵', 'cactus plant nature'],
      ['🌻', 'sunflower flower nature'],
      ['🌹', 'rose flower nature'],
      ['🌸', 'blossom cherry flower nature'],
      ['🍀', 'clover luck nature'],
      ['🌴', 'palm tree nature'],
      ['🍁', 'maple leaf nature autumn'],
      ['🌈', 'rainbow sky'],
      ['☀️', 'sun sky'],
      ['🌙', 'moon night sky'],
      ['⭐', 'star sky'],
      ['⚡', 'lightning bolt zap'],
      ['🔥', 'fire flame hot'],
      ['❄️', 'snowflake snow cold winter'],
      ['💧', 'drop water'],
      ['🌊', 'wave water sea'],
      ['🪐', 'planet saturn space'],
      ['☄️', 'comet space'],
    ],
  },
  {
    name: 'Fun',
    emojis: [
      ['🎤', 'microphone mic sing karaoke music'],
      ['🎸', 'guitar music rock'],
      ['🥁', 'drum music'],
      ['🎹', 'piano keyboard music'],
      ['🎺', 'trumpet music'],
      ['🎷', 'saxophone sax music'],
      ['🎻', 'violin music'],
      ['🎧', 'headphones music'],
      ['🎵', 'note music'],
      ['💃', 'dancer dance woman'],
      ['🕺', 'dancer dance man disco'],
      ['🪩', 'disco ball mirror party'],
      ['🎉', 'party popper celebrate'],
      ['🎈', 'balloon party'],
      ['🎁', 'gift present party'],
      ['🎂', 'birthday cake party'],
      ['🎮', 'game controller video'],
      ['🎲', 'dice game'],
      ['🧩', 'puzzle piece game'],
      ['🎯', 'target dart bullseye'],
      ['🎨', 'art palette paint'],
      ['🎬', 'movie film clapper'],
    ],
  },
  {
    name: 'Sport',
    emojis: [
      ['⚽', 'soccer football ball sport'],
      ['🏀', 'basketball ball sport'],
      ['🎾', 'tennis ball sport'],
      ['🏈', 'american football ball sport'],
      ['🏐', 'volleyball ball sport'],
      ['🏓', 'ping pong table tennis sport'],
      ['⛳', 'golf sport'],
      ['🛹', 'skateboard sport'],
      ['🏆', 'trophy cup winner'],
      ['🥇', 'gold medal winner first'],
    ],
  },
  {
    name: 'Things',
    emojis: [
      ['👑', 'crown king queen royal'],
      ['💎', 'gem diamond jewel'],
      ['🚀', 'rocket space'],
      ['🛸', 'ufo flying saucer alien space'],
      ['✈️', 'airplane plane travel'],
      ['🚗', 'car'],
      ['🏎️', 'race car'],
      ['🚲', 'bicycle bike'],
      ['⚓', 'anchor sea'],
      ['🎩', 'top hat'],
      ['🕶️', 'sunglasses cool'],
      ['🧢', 'cap hat'],
      ['💡', 'light bulb idea'],
      ['🔑', 'key'],
      ['⏰', 'alarm clock time'],
      ['📷', 'camera photo'],
      ['📚', 'books'],
      ['✏️', 'pencil'],
      ['🧲', 'magnet'],
      ['🔮', 'crystal ball magic'],
      ['🪄', 'magic wand'],
      ['🧸', 'teddy bear toy'],
      ['🪁', 'kite'],
      ['☂️', 'umbrella rain'],
    ],
  },
  {
    name: 'People',
    emojis: [
      ['😎', 'cool sunglasses face'],
      ['😄', 'smile happy face'],
      ['😂', 'laugh tears face'],
      ['😍', 'heart eyes love face'],
      ['🤩', 'star struck face'],
      ['🥳', 'party face celebrate'],
      ['😜', 'wink tongue face'],
      ['🤠', 'cowboy face'],
      ['🤓', 'nerd glasses face'],
      ['😇', 'angel halo face'],
      ['😈', 'devil face'],
      ['🤖', 'robot face'],
      ['👽', 'alien face space'],
      ['👻', 'ghost boo'],
      ['💀', 'skull'],
      ['🎃', 'pumpkin halloween'],
      ['🤡', 'clown face'],
      ['🥷', 'ninja'],
      ['🧙', 'wizard mage magic'],
      ['🧛', 'vampire'],
      ['🧜', 'mermaid sea'],
      ['🦸', 'superhero hero'],
      ['👸', 'princess'],
      ['🤴', 'prince'],
      ['👍', 'thumbs up'],
      ['✌️', 'peace victory hand'],
      ['🤘', 'rock horns hand'],
      ['👋', 'wave hello hand'],
    ],
  },
  {
    name: 'Hearts',
    emojis: [
      ['❤️', 'heart red love'],
      ['🧡', 'heart orange love'],
      ['💛', 'heart yellow love'],
      ['💚', 'heart green love'],
      ['💙', 'heart blue love'],
      ['💜', 'heart purple love'],
      ['🖤', 'heart black love'],
      ['💖', 'heart sparkle love'],
      ['✨', 'sparkles stars'],
      ['💥', 'boom collision'],
      ['💫', 'dizzy star'],
      ['🍭', 'lollipop candy sweet'],
    ],
  },
];

/** Every emoji the picker starts with, in the categories' order. */
export const EMOJIS: ReadonlyArray<EmojiEntry> = EMOJI_CATEGORIES.flatMap((c) => c.emojis);

/** The category an emoji is in, or -1 when it isn't on the list (one typed into the search). */
export function categoryOf(emoji: string | null | undefined): number {
  if (!emoji) return -1;
  return EMOJI_CATEGORIES.findIndex((c) => c.emojis.some(([e]) => e === emoji));
}

// Intl.Segmenter (in every engine the app runs on) is past the TypeScript lib this project targets.
const Segmenter = (
  Intl as unknown as {
    Segmenter: new (
      locale: undefined,
      options: { granularity: 'grapheme' }
    ) => { segment(text: string): Iterable<{ segment: string }> };
  }
).Segmenter;

/** Every emoji in a text, in order, each once (a flag or a family counts as one). Other characters are ignored. */
export function emojisIn(text: string): string[] {
  const found: string[] = [];
  for (const { segment } of new Segmenter(undefined, { granularity: 'grapheme' }).segment(text)) {
    if (/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(segment) && !found.includes(segment)) {
      found.push(segment);
    }
  }
  return found;
}

/**
 * What the picker shows for a search: emojis typed into it first (any emoji at all), then the list's emojis with a word
 * that starts with each word searched for. An empty search shows the whole list.
 */
export function searchEmojis(query: string): string[] {
  const typed = emojisIn(query);
  const words = query
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, ' ')
    .split(/\s+/)
    .filter(Boolean);
  if (words.length === 0) return typed.length > 0 ? typed : EMOJIS.map(([e]) => e);
  const matching = EMOJIS.filter(([, w]) => {
    const own = w.split(' ');
    return words.every((q) => own.some((o) => o.startsWith(q)));
  }).map(([e]) => e);
  return [...typed, ...matching.filter((e) => !typed.includes(e))];
}

/** A name's emoji: names are matched without regard to case, as the name list matches them. */
export function emojiOf(byName: Record<string, string>, name: string | null | undefined): string | undefined {
  if (!name) return undefined;
  if (byName[name]) return byName[name];
  const lower = name.toLowerCase();
  for (const [n, e] of Object.entries(byName)) if (n.toLowerCase() === lower) return e;
  return undefined;
}

/**
 * Each mic's emoji in this round. An emoji belongs to one singer per round: when two singers have saved the same one,
 * the first in `singers`' order keeps it and the other's circle shows the mic. Guests (no name) have none.
 */
export function roundEmojis(
  singers: ReadonlyArray<{ mic: number; name: string | null | undefined }>,
  byName: Record<string, string>
): Record<number, string> {
  const out: Record<number, string> = {};
  const used = new Set<string>();
  for (const { mic, name } of singers) {
    const emoji = emojiOf(byName, name);
    if (emoji && !used.has(emoji)) {
      used.add(emoji);
      out[mic] = emoji;
    }
  }
  return out;
}

/** The emojis other singers in the round have, with who has each (they can't be picked for this one). */
export function takenEmojis(
  singers: ReadonlyArray<{ mic: number; name: string | null | undefined }>,
  byName: Record<string, string>,
  forName: string
): Record<string, string> {
  const out: Record<string, string> = {};
  const lower = forName.toLowerCase();
  for (const { name } of singers) {
    if (!name || name.toLowerCase() === lower) continue;
    const emoji = emojiOf(byName, name);
    if (emoji && !out[emoji]) out[emoji] = name;
  }
  return out;
}
