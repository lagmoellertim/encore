import { headlineOf, titleOf, type ResultSlot } from './resultsModel.ts';

/** Unit check for what Results says about the singers: titles by rating and the headline. */

function assert(ok: boolean, message: string) {
  if (!ok) throw new Error(message);
}

function slot(
  mic: number,
  part: number,
  o: Partial<ResultSlot['stats']> & { line?: number; scored?: boolean }
): ResultSlot {
  return {
    mic_number: mic,
    part_index: part,
    color: 'blue',
    singer: { type: 'anonymous' },
    difficulty: 'normal',
    received_frames: o.scored ?? true,
    stats: {
      score: 5000,
      combo: 0,
      max_combo: 0,
      regular_hits: 0,
      regular_total: 0,
      golden_hits: 0,
      golden_total: 0,
      notes_hit: 0,
      notes_total: 0,
      accuracy: 0,
      rating: 'Hopeful',
      ...o,
    },
    best_line: o.line !== undefined ? { line_index: 0, text: '', hit_ratio: o.line } : null,
    rank: null,
    highlight: null,
  };
}

assert(titleOf('Superstar') === 'Superstar' && titleOf('LeadSinger') === 'Amazing', 'titles by rating');

// The headline follows the best rating; a duet says so.
assert(headlineOf([slot(1, 0, { rating: 'Superstar' })], false) === 'Superstar performance!', 'solo superstar');
assert(
  headlineOf([slot(1, 0, { rating: 'LeadSinger' }), slot(2, 1, { rating: 'Hopeful' })], true) === 'What a duet!',
  'duet lead singer'
);
assert(headlineOf([slot(1, 0, { scored: false })], false) === 'Results', 'nobody scored');
