import assert from 'node:assert';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { StoreCard, StoreTile, StoreShelf, JobRow, Stars } from './store.tsx';

// -----------------------------------------------------------------------------
// Criterion 2:
// StoreCard with only title and artist shows:
// - the letter cover
// - the title
// - the artist
// - the line about length and duet parts
// - Get
// With every field it shows:
// - the meta line
// - chips
// - three facts
// -----------------------------------------------------------------------------

// Case A: StoreCard with only title and artist
{
  const html = renderToStaticMarkup(
    React.createElement(StoreCard, {
      title: 'Bohemian Rhapsody',
      artist: 'Queen',
    })
  );

  // Letter cover showing initial 'B'
  assert.ok(html.includes('enck-nocover') && html.includes('>B<'), 'Expected letter cover with initial B');
  // Title and artist
  assert.ok(html.includes('Bohemian Rhapsody'), 'Expected title in StoreCard');
  assert.ok(html.includes('Queen'), 'Expected artist in StoreCard');
  // The line about length and duet parts
  assert.ok(
    html.includes('Length and duet parts show once the song is in your library.'),
    'Expected length and duet parts note'
  );
  // Primary button shows Get
  assert.ok(html.includes('is-get') && html.includes('Get'), 'Expected primary button to show Get');
  // No meta line, no chips, no facts
  assert.ok(!html.includes('encl-meta-line'), 'Expected no meta line with only title and artist');
  assert.ok(!html.includes('enck-card-chips'), 'Expected no chips with only title and artist');
  assert.ok(!html.includes('encl-facts'), 'Expected no facts with only title and artist');
}

// Case B: StoreCard with every field
{
  const html = renderToStaticMarkup(
    React.createElement(StoreCard, {
      title: 'Bohemian Rhapsody',
      artist: 'Queen',
      cover: 'https://example.com/cover.jpg',
      color: '#4C7DFF',
      sourceName: 'USDB',
      genre: 'Rock',
      year: 1975,
      durationMs: 355000,
      languages: ['English', 'German'],
      edition: 'SingStar Queen',
      goldenNotes: true,
      duet: true,
      hasVideo: true,
      rating: 0.9,
      views: 48210,
      creator: 'SsX',
      versions: 3,
      previewing: true,
    })
  );

  // Cover image
  assert.ok(html.includes('src="https://example.com/cover.jpg"'), 'Expected cover image');
  // Meta line: genre, year, duration
  assert.ok(html.includes('encl-meta-line'), 'Expected meta line');
  assert.ok(
    html.includes('Rock') && html.includes('1975') && html.includes('5:55'),
    'Expected genre, year, length in meta'
  );
  // Chips
  assert.ok(html.includes('enck-card-chips'), 'Expected chips container');
  assert.ok(html.includes('English') && html.includes('German'), 'Expected languages in chips');
  assert.ok(html.includes('SingStar Queen'), 'Expected edition in chips');
  assert.ok(html.includes('Golden notes'), 'Expected Golden notes in chips');
  assert.ok(html.includes('Duet'), 'Expected Duet in chips');
  assert.ok(html.includes('Video'), 'Expected Video in chips');
  // Three facts (factsOf returns at most 3: Rating, Views, Charted by)
  assert.ok(html.includes('encl-facts'), 'Expected facts container');
  assert.ok(html.includes('Rating') && html.includes('Views') && html.includes('Charted by'), 'Expected 3 facts');
  assert.ok(
    !html.includes('Length and duet parts show once'),
    'Later line should not be present with duration and duet'
  );
  // Source tag & Previewing
  assert.ok(html.includes('USDB'), 'Expected source tag');
  assert.ok(html.includes('Previewing'), 'Expected Previewing chip');
  // Versions button
  assert.ok(html.includes('Versions'), 'Expected Versions button when versions > 1');
}

// -----------------------------------------------------------------------------
// Criterion 3:
// StoreTile shows the In library, Waiting and Failed pills and the progress foot from props
// -----------------------------------------------------------------------------

// Case A: In library pill
{
  const html = renderToStaticMarkup(
    React.createElement(StoreTile, {
      title: 'Song A',
      artist: 'Artist A',
      state: 'in_library',
    })
  );
  assert.ok(html.includes('In library'), 'Expected In library pill');
  assert.ok(html.includes('is-in'), 'Expected is-in class');
}

// Case B: Waiting pill
{
  const html = renderToStaticMarkup(
    React.createElement(StoreTile, {
      title: 'Song B',
      artist: 'Artist B',
      state: 'waiting',
    })
  );
  assert.ok(html.includes('Waiting'), 'Expected Waiting pill');
}

// Case C: Failed pill
{
  const html = renderToStaticMarkup(
    React.createElement(StoreTile, {
      title: 'Song C',
      artist: 'Artist C',
      state: 'failed',
    })
  );
  assert.ok(html.includes('Failed'), 'Expected Failed pill');
  assert.ok(html.includes('is-failed'), 'Expected is-failed class');
}

// Case D: Progress foot (getting / running)
{
  const html = renderToStaticMarkup(
    React.createElement(StoreTile, {
      title: 'Song D',
      artist: 'Artist D',
      state: 'getting',
      progress: 0.65,
      step: 'Audio',
    })
  );
  assert.ok(html.includes('enck-tile-progress'), 'Expected progress foot container');
  assert.ok(html.includes('style="width:65%"'), 'Expected 65% width on progress bar');
  assert.ok(html.includes('Audio 65%'), 'Expected step and percentage in aria-label');
}

// Case E: Placeholder while loading
{
  const html = renderToStaticMarkup(
    React.createElement(StoreTile, {
      loading: true,
    })
  );
  assert.ok(html.includes('is-loading'), 'Expected is-loading class');
  assert.ok(html.includes('enck-skel'), 'Expected skeleton element');
}

// -----------------------------------------------------------------------------
// Stars component
// -----------------------------------------------------------------------------
{
  const html = renderToStaticMarkup(React.createElement(Stars, { rating: 0.8 }));
  assert.ok(html.includes('Rated 4 of 5'), 'Expected Rated 4 of 5 for 0.8 rating');
}

// -----------------------------------------------------------------------------
// JobRow component
// -----------------------------------------------------------------------------
{
  // Running state
  const htmlRunning = renderToStaticMarkup(
    React.createElement(JobRow, {
      title: 'Song E',
      artist: 'Artist E',
      source: 'USDB',
      state: 'running',
      step: 'Audio',
      fraction: 0.45,
    })
  );
  assert.ok(htmlRunning.includes('Audio'), 'Expected step name in running job');
  assert.ok(htmlRunning.includes('45%'), 'Expected percentage in running job');
  assert.ok(htmlRunning.includes('style="width:45%"'), 'Expected progress bar width');

  // Done state with warnings
  const htmlDone = renderToStaticMarkup(
    React.createElement(JobRow, {
      title: 'Song F',
      artist: 'Artist F',
      state: 'done',
      warnings: ['Added without video'],
    })
  );
  assert.ok(htmlDone.includes('In library'), 'Expected In library in done job');
  assert.ok(htmlDone.includes('Added without video'), 'Expected warning in done job');
}

console.log('store components unit tests: all passed!');
