import { cx } from './components';

/*
 * Player emojis drawn the same on every system (2026-12-13): the emojis the picker offers are bundled as Google's
 * Noto 3D images (assets/emoji/, 128 px WebP, SIL OFL 1.1, see THIRD_PARTY_NOTICES.md), named by their code points
 * without U+FE0F as Noto names them. An emoji that isn't bundled (one typed or pasted into the search) is drawn by
 * the system's emoji font, as before.
 */

const ART = import.meta.glob<string>('./assets/emoji/*.webp', { eager: true, query: '?url', import: 'default' });

/** An emoji's file name in assets/emoji, without the extension: `1f41d` for 🐝, `2764` for ❤️. */
export function emojiArtName(emoji: string): string {
  return [...emoji]
    .map((c) => c.codePointAt(0)!)
    .filter((c) => c !== 0xfe0f)
    .map((c) => c.toString(16).padStart(4, '0'))
    .join('_');
}

/** The bundled image of an emoji, or undefined when the system's font has to draw it. */
export function emojiArt(emoji: string): string | undefined {
  return ART[`./assets/emoji/${emojiArtName(emoji)}.webp`];
}

/**
 * An emoji, about 1.2em square so it sits where the font's glyph sat. Decorative: the element around it names it
 * for screen readers, as the emoji text did.
 */
export function Emoji({ emoji, className }: { emoji: string; className?: string }) {
  const src = emojiArt(emoji);
  if (!src) return <>{emoji}</>;
  return <img className={cx('enc-emoji-art', className)} src={src} alt="" draggable={false} />;
}
