import assert from 'node:assert';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { ArrivingMark, arrivingLine, DownloadsChip, GhostRow, SourceRow } from './arriving.tsx';

const html = (el: React.ReactElement) => renderToStaticMarkup(el);
const CIRC = 2 * Math.PI * 30;

// ArrivingMark at 0.45 draws an arc about 45 % round
{
  const out = html(React.createElement(ArrivingMark, { state: 'running', fraction: 0.45 }));
  const dash = /stroke-dasharray="([\d.]+) ([\d.]+)"/.exec(out);
  assert.ok(dash, 'Expected a dash array on the ring');
  assert.ok(Math.abs(Number(dash[1]) / CIRC - 0.45) < 0.001, `Expected 45 % arc, got ${dash[1]}`);
  assert.ok(out.includes('width="88"'), 'Expected an 88 px ring');
}

// Waiting turns (is-waiting class carries the animation); still waiting is a pill
{
  const turning = html(React.createElement(ArrivingMark, { state: 'waiting' }));
  assert.ok(turning.includes('enck-ring is-waiting'), 'Expected a turning waiting ring');
  const still = html(React.createElement(ArrivingMark, { state: 'waiting', still: true }));
  assert.ok(
    still.includes('enck-wait-pill') && still.includes('Waiting') && !still.includes('<svg'),
    'Expected a Waiting pill'
  );
  assert.strictEqual(html(React.createElement(ArrivingMark, { state: 'done', fresh: true, still: true })), '');
  assert.strictEqual(html(React.createElement(ArrivingMark, { state: 'done' })), '');
  assert.ok(html(React.createElement(ArrivingMark, { state: 'done', fresh: true })).includes('is-done'));
  assert.ok(html(React.createElement(ArrivingMark, { state: 'failed' })).includes('is-failed'));
  assert.ok(
    html(React.createElement(ArrivingMark, { state: 'running', fraction: 0.3, style: 'pie' })).includes('--enck-p:0.3')
  );
}

// arrivingLine
assert.strictEqual(arrivingLine('waiting', 'Audio', 0, 'Queen'), 'Waiting');
assert.strictEqual(arrivingLine('running', 'Audio', 0.456, 'Queen'), 'Audio 46%');
assert.strictEqual(arrivingLine('failed', 'Audio', 0, 'Queen'), 'Failed');
assert.strictEqual(arrivingLine('done', 'Audio', 1, 'Queen'), 'Queen');

// DownloadsChip: coming 2, failed 1 shows the ring, "2" and a warning with "1"; coming 0 shows the download icon
{
  const both = html(React.createElement(DownloadsChip, { coming: 2, failed: 1, fraction: 0.5 }));
  assert.ok(both.includes('enck-chip-ring'), 'Expected the ring');
  assert.ok(both.includes('enck-chip-count">2<'), 'Expected the count 2');
  assert.ok(/enck-chip-failed">.*<svg.*<\/svg>1</.test(both), 'Expected a warning icon with 1');
  const none = html(React.createElement(DownloadsChip, { coming: 0, failed: 1, fraction: 0 }));
  assert.ok(!none.includes('enck-chip-ring') && !none.includes('enck-chip-count'), 'Expected no ring or count');
  assert.ok(none.includes('M12 4v11'), 'Expected the download icon');
}

// SourceRow and GhostRow
{
  const get = html(React.createElement(SourceRow, { title: 'Song', sub: 'Artist · 1999', state: 'get', on: true }));
  assert.ok(get.includes('enck-get') && get.includes('Get') && get.includes('is-on'));
  const run = html(
    React.createElement(SourceRow, { title: 'Song', state: { kind: 'running', step: 'Audio', fraction: 0.4 } })
  );
  assert.ok(run.includes('enck-row-bar') && run.includes('Audio 40%'), run);
  const failed = html(React.createElement(SourceRow, { title: 'Song', state: 'failed' }));
  assert.ok(failed.includes('Failed'));
  assert.ok(html(React.createElement(GhostRow)).includes('enck-ghost'));
}
