import { useEffect } from 'react';
import { createSource, useSource } from '../lib/source';
import { namesEmojis, namesSetEmoji } from './api';

/*
 * Each name's emoji, for every screen that draws a singer's circle (Get Ready, Sing, Results). Loaded once, then kept
 * here: picking an emoji shows at once and is saved behind it.
 */

const byName = createSource<Record<string, string>>({});
let loading: Promise<void> | null = null;

/** Loads the emojis from the name list (once; later calls wait for the same load). */
export function loadNameEmojis(): Promise<void> {
  loading ??= namesEmojis()
    .then((map) => byName.set({ ...map, ...byName.get() }))
    .catch((err) => {
      loading = null;
      console.warn('[nameEmojis] load failed:', err);
    });
  return loading;
}

/** Gives a name its emoji (null takes it away): shown at once, saved with the name. */
export function setNameEmoji(name: string, emoji: string | null): Promise<void> {
  const next = { ...byName.get() };
  const lower = name.toLowerCase();
  for (const n of Object.keys(next)) if (n.toLowerCase() === lower) delete next[n];
  if (emoji) next[name] = emoji;
  byName.set(next);
  return namesSetEmoji(name, emoji).catch((err) => console.warn('[nameEmojis] save failed:', err));
}

/** Every name's emoji (loads them the first time). */
export function useNameEmojis(): Record<string, string> {
  useEffect(() => {
    void loadNameEmojis();
  }, []);
  return useSource(byName);
}
