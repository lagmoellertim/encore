import tokens from '../../../design-system/tokens.json';

const HEX = new Map<string, string>(tokens.color.tokens.map((t) => [t.name, t.value]));

/** Hex value of a color token from tokens.json. Canvas drawing takes its colors from here, never from literals. */
export function tokenHex(name: string): string {
  const value = HEX.get(name);
  if (!value) throw new Error(`Unknown color token "${name}"`);
  return value;
}
