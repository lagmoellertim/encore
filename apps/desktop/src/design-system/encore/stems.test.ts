import assert from 'node:assert';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { InputRouter } from '../../input/index.ts';
import { Icon } from './icons.tsx';
import { ActionPill, FitMeter, ModelChip, SplitStatus, SuggestionDialog, TimePill, stemFit } from './stems.tsx';

// -----------------------------------------------------------------------------
// FitMeter thresholds (doc-37 decision 6):
// 2.3 -> Runs great (4 steps)
// 1.1 -> Runs well (3 steps)
// 0.7 -> Ahead of time only (2 steps)
// 0.3 -> Struggles here (1 step)
// -----------------------------------------------------------------------------
const fitCases: Array<{ speed: number; word: string; steps: number; level: string }> = [
  { speed: 2.3, word: 'Runs great', steps: 4, level: 'fast' },
  { speed: 1.3, word: 'Runs great', steps: 4, level: 'fast' },
  { speed: 1.1, word: 'Runs well', steps: 3, level: 'ok' },
  { speed: 1.0, word: 'Runs well', steps: 3, level: 'ok' },
  { speed: 0.7, word: 'Ahead of time only', steps: 2, level: 'slow' },
  { speed: 0.5, word: 'Ahead of time only', steps: 2, level: 'slow' },
  { speed: 0.3, word: 'Struggles here', steps: 1, level: 'very-slow' },
];

for (const c of fitCases) {
  const info = stemFit(c.speed);
  assert.strictEqual(info.word, c.word, `stemFit(${c.speed}).word`);
  assert.strictEqual(info.steps, c.steps, `stemFit(${c.speed}).steps`);
  assert.strictEqual(info.level, c.level, `stemFit(${c.speed}).level`);

  const html = renderToStaticMarkup(React.createElement(FitMeter, { speed: c.speed }));
  assert.ok(html.includes(c.word), `FitMeter(${c.speed}) should contain "${c.word}"`);
  assert.ok(html.includes(`is-${c.level}`), `FitMeter(${c.speed}) should have class is-${c.level}`);
  const litCount = (html.match(/class="is-on"/g) || []).length;
  assert.strictEqual(litCount, c.steps, `FitMeter(${c.speed}) should light ${c.steps} steps, got ${litCount}`);
}

// -----------------------------------------------------------------------------
// Icons: split, gauge, hourglass all emit valid SVG paths starting with M/m
// -----------------------------------------------------------------------------
for (const name of ['split', 'gauge', 'hourglass'] as const) {
  const html = renderToStaticMarkup(React.createElement(Icon, { name, size: 20 }));
  const dMatches = [...html.matchAll(/\sd="([^"]+)"/g)].map((m) => m[1]);
  assert.ok(dMatches.length > 0, `Icon(${name}) should render at least one <path>`);
  for (const d of dMatches) {
    assert.match(d, /^\s*[Mm]/, `Icon(${name}) path "${d}" must start with M/m`);
  }
}

// -----------------------------------------------------------------------------
// ModelChip: 16px icon + text
// -----------------------------------------------------------------------------
{
  const html = renderToStaticMarkup(React.createElement(ModelChip, { icon: 'gauge', text: 'Fast computer' }));
  assert.ok(html.includes('enck-model-chip'), 'ModelChip class');
  assert.ok(html.includes('width="16" height="16"'), 'ModelChip 16px icon');
  assert.ok(html.includes('Fast computer'), 'ModelChip text');
  assert.ok(!html.includes('d="gauge"'), 'ModelChip gauge icon must resolve to a path');
}

// -----------------------------------------------------------------------------
// SplitStatus: icon, text, progress bar, percentage, library count
// -----------------------------------------------------------------------------
{
  const html = renderToStaticMarkup(
    React.createElement(SplitStatus, {
      icon: 'split',
      text: 'Splitting Numb',
      progress: 0.4,
      libraryCount: '126 of 312 songs have a guide vocal',
    }),
  );
  assert.ok(html.includes('enck-split-status is-running'), 'SplitStatus running class');
  assert.ok(html.includes('Splitting Numb'), 'SplitStatus text');
  assert.ok(html.includes('width:40%'), 'SplitStatus progress bar width');
  assert.ok(html.includes('40%'), 'SplitStatus percentage');
  assert.ok(html.includes('126 of 312 songs have a guide vocal'), 'SplitStatus library count');
}

// -----------------------------------------------------------------------------
// SuggestionDialog: title, rating, lines, changes with from -> to and why, notice, two buttons with focus
// -----------------------------------------------------------------------------
{
  const html = renderToStaticMarkup(
    React.createElement(
      InputRouter,
      null,
      React.createElement(SuggestionDialog, {
        title: 'Duality runs great on this computer',
        rating: 2.3,
        lines: ['It takes about 2 minutes per song.'],
        changes: [{ label: 'Split while singing', from: 'Off', to: 'On', why: 'Fast enough to stay ahead.' }],
        notice: 'A lighter model may suit this computer better.',
        primaryLabel: 'Turn on Split while singing',
        secondaryLabel: 'Keep it off',
        onPrimary: () => undefined,
        onSecondary: () => undefined,
      }),
    ),
  );
  assert.ok(html.includes('Duality runs great on this computer'), 'SuggestionDialog title');
  assert.ok(html.includes('Runs great'), 'SuggestionDialog rating');
  assert.ok(html.includes('It takes about 2 minutes per song.'), 'SuggestionDialog line');
  assert.ok(html.includes('Suggested change'), 'SuggestionDialog changes heading');
  assert.ok(html.includes('Fast enough to stay ahead.'), 'SuggestionDialog change why');
  assert.ok(html.includes('Off') && html.includes('On'), 'SuggestionDialog from -> to');
  assert.ok(html.includes('A lighter model may suit this computer better.'), 'SuggestionDialog notice');
  assert.ok(html.includes('Turn on Split while singing'), 'SuggestionDialog primary label');
  assert.ok(html.includes('Keep it off'), 'SuggestionDialog secondary label');
  assert.strictEqual((html.match(/data-focus=""/g) || []).length, 1, 'SuggestionDialog has exactly one focused button');

  const resplitHtml = renderToStaticMarkup(
    React.createElement(
      InputRouter,
      null,
      React.createElement(SuggestionDialog, {
        title: 'Split 86 songs again?',
        lines: ['Kept songs work as they are.'],
        primaryLabel: 'Split again',
        secondaryLabel: 'Keep them',
        initialFocus: 'secondary',
        onPrimary: () => undefined,
        onSecondary: () => undefined,
      }),
    ),
  );
  assert.ok(resplitHtml.includes('is-secondary is-l is-focus" data-focus=""'), 'Split again focuses secondary button');
}

// -----------------------------------------------------------------------------
// TimePill and ActionPill
// -----------------------------------------------------------------------------
{
  const timeHtml = renderToStaticMarkup(React.createElement(TimePill, { time: '3 min', ariaLabel: 'Vocals ready in 3 min' }));
  assert.ok(timeHtml.includes('enck-time-pill'), 'TimePill class');
  assert.ok(timeHtml.includes('role="timer"'), 'TimePill timer role');
  assert.ok(timeHtml.includes('Vocals ready in 3 min'), 'TimePill aria-label');
  assert.ok(timeHtml.includes('3 min'), 'TimePill text');

  const actionHtml = renderToStaticMarkup(React.createElement(ActionPill, { icon: 'split', label: 'Split vocals' }));
  assert.ok(actionHtml.includes('enck-action-pill'), 'ActionPill class');
  assert.ok(actionHtml.includes('Split vocals'), 'ActionPill label');
}

console.log('stems components unit tests: all passed!');
