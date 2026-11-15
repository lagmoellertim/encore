/** A part's label for messages: "Ana's part" from the song file's name, or "Part A". */
export function getPartLabel(partIndex: number, nameFromFile?: string | null): string {
  if (nameFromFile && nameFromFile.trim()) {
    const name = nameFromFile.trim();
    const suffix = /s$/i.test(name) ? '’ part' : '’s part';
    return `${name}${suffix}`;
  }
  return `Part ${String.fromCharCode(65 + partIndex)}`;
}
