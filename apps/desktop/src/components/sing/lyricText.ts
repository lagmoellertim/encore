/**
 * UltraStar marks a held or sliding syllable with `~`: `~` alone continues the previous vowel,
 * `~ve` ends it with a new sound (`lo` `~ve` reads "love"). The tilde is notation, not lyrics,
 * so it is never shown.
 */

/** The text of one note as shown: its syllable without the tildes. */
export function displaySyllable(lyric: string): string {
  return lyric.replace(/~/g, '');
}

/**
 * The shown text of a line's notes, one entry per note (a held note shows as empty text, so the
 * syllable before it stays lit while it is sung).
 *
 * Song files often forget the space after a held word (`Gier` `~` `~` `Ey`). A capital letter
 * right after a run of held notes, with a letter before it, starts a new word, so it gets one.
 */
export function displayLine(lyrics: string[]): string[] {
  const out: string[] = [];
  let afterHold = false;
  let prevChar = '';
  for (const lyric of lyrics) {
    let text = displaySyllable(lyric);
    const heldOnly = lyric.includes('~') && text.trim() === '';
    if (
      afterHold &&
      !lyric.startsWith('~') &&
      /^\p{Lu}/u.test(text) &&
      /\p{L}/u.test(prevChar)
    ) {
      text = ' ' + text;
    }
    if (heldOnly) {
      afterHold = true;
    } else if (text.trim() !== '') {
      afterHold = false;
    }
    if (text.length > 0) prevChar = text[text.length - 1];
    out.push(text);
  }
  return out;
}
