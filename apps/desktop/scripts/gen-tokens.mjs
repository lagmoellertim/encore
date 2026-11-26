import fs from 'node:fs';
// Generates src/design-system/tokens.css from tokens.json. Run: npm run tokens
const root = new URL('../src/design-system/', import.meta.url);
const src = new URL('tokens.json', root);
const out = new URL('tokens.css', root);
const t = JSON.parse(fs.readFileSync(src, 'utf8'));
const L = [];
L.push(
  '/* After Hours design tokens. GENERATED from tokens.json — edit tokens.json, then regenerate (npm run tokens). */'
);
L.push(':root {');
const sec = (title, toks) => {
  L.push(`  /* ${title} */`);
  for (const k of toks) L.push(`  --${k.name}: ${k.value};`);
};
sec('Color', t.color.tokens);
sec('Spacing & safe area', t.spacing.tokens);
sec('Radius', t.radius.tokens);
sec('Focus', t.focus.tokens);
sec('Control sizes', t.size.tokens);
L.push('  /* Type */');
for (const [k, v] of Object.entries(t.type.families)) L.push(`  --font-${k}: ${v};`);
L.push('  /* Motion */');
L.push('  --ease: cubic-bezier(.2,.8,.2,1);');
L.push('  --dur: 180ms;');
L.push('  --dur-pop: 600ms;');
L.push('}');
L.push('');
L.push('/* Type styles: one class per token in the Typography scale. */');
for (const g of t.type.groups)
  for (const s of g.styles) {
    const parts = [
      `font-family: var(--font-${g.family})`,
      `font-size: ${s.fontSize}`,
      `line-height: ${s.lineHeight}`,
      `font-weight: ${s.fontWeight}`,
    ];
    if (s.letterSpacing) parts.push(`letter-spacing: ${s.letterSpacing}`);
    if (s.name === 'overline') parts.push('text-transform: uppercase');
    if (s.name === 'score') parts.push('font-variant-numeric: tabular-nums');
    L.push(`.ah-text-${s.name} { ${parts.join('; ')}; }`);
  }
fs.writeFileSync(out, L.join('\n') + '\n');
