// Search matching for the prototype: the rules from bd-p2.18 and decision bd-m00.
// In the app this lives in Rust (AGENTS.md 6.1); this file shows the intended behavior.
//
// Tiers, best first: 0 title word-start, 1 artist word-start, 2 word parts, 3 typos.
// Every query word must match. A song takes the tier of its worst-matching word.
// Ties: exact tiers by play count; the typo tier by closeness, then play count.
// Typos allowed per query word: under 4 letters none, 4 to 7 one, 8 or more two.
// A swap of neighbors counts as one typo. Accents, case and apostrophes are ignored.
(function (root) {
  var WORD = /[\p{L}\p{N}'’]+/gu;

  // Folded words of a string, each with a map from folded letters back to original indexes.
  function tokens(str) {
    var out = [], m;
    WORD.lastIndex = 0;
    while ((m = WORD.exec(str))) {
      var norm = '', map = [];
      for (var i = 0; i < m[0].length; i++) {
        var ch = m[0][i];
        if (ch === "'" || ch === '’') continue;
        var fold = ch.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
        for (var j = 0; j < fold.length; j++) { norm += fold[j]; map.push(m.index + i); }
      }
      if (norm) out.push({ norm: norm, map: map });
    }
    return out;
  }

  function typosAllowed(len) { return len < 4 ? 0 : len < 8 ? 1 : 2; }

  // Optimal string alignment distance: insert, delete, replace, swap of neighbors.
  function distance(a, b, max) {
    if (Math.abs(a.length - b.length) > max) return max + 1;
    var prev2 = null, prev = [], cur;
    for (var j = 0; j <= b.length; j++) prev[j] = j;
    for (var i = 1; i <= a.length; i++) {
      cur = [i];
      for (j = 1; j <= b.length; j++) {
        var cost = a[i - 1] === b[j - 1] ? 0 : 1;
        cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + cost);
        if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
          cur[j] = Math.min(cur[j], prev2[j - 2] + 1);
        }
      }
      prev2 = prev; prev = cur;
    }
    return prev[b.length];
  }

  function range(word, start, len) {
    return [word.map[start], word.map[start + len - 1] + 1];
  }

  // Best match of one query word, or null. Hits are ranges to highlight per field.
  function matchWord(qw, title, artist) {
    var hits = { t: [], a: [] }, tier = 9;
    function starts(list, key, t) {
      list.forEach(function (w) {
        if (w.norm.indexOf(qw) === 0) { hits[key].push(range(w, 0, qw.length)); tier = Math.min(tier, t); }
      });
    }
    starts(title, 't', 0);
    starts(artist, 'a', 1);
    if (tier < 9) return { tier: tier, dist: 0, hits: hits };

    function parts(list, key) {
      list.forEach(function (w) {
        var at = w.norm.indexOf(qw);
        if (at > 0) { hits[key].push(range(w, at, qw.length)); tier = 2; }
      });
    }
    parts(title, 't');
    parts(artist, 'a');
    if (tier < 9) return { tier: tier, dist: 0, hits: hits };

    var max = typosAllowed(qw.length), best = max + 1, bestWord = null, bestKey = null;
    function near(list, key) {
      list.forEach(function (w) {
        var d = distance(qw, w.norm, max);
        if (d < best) { best = d; bestWord = w; bestKey = key; }
      });
    }
    near(title, 't');
    near(artist, 'a');
    if (!bestWord) return null;
    hits[bestKey].push(range(bestWord, 0, bestWord.norm.length));
    return { tier: 3, dist: best, hits: hits };
  }

  function queryWords(q) { return tokens(q).map(function (w) { return w.norm; }); }

  // All matches, ranked. Each result: { song, tier, dist, hits: { t: [[s, e]], a: [[s, e]] } }.
  function search(songs, q) {
    var words = queryWords(q);
    if (!words.length) return [];
    var out = [];
    songs.forEach(function (song) {
      var title = tokens(song.t), artist = tokens(song.a);
      var res = { song: song, tier: 0, dist: 0, hits: { t: [], a: [] } };
      for (var i = 0; i < words.length; i++) {
        var m = matchWord(words[i], title, artist);
        if (!m) return;
        res.tier = Math.max(res.tier, m.tier);
        res.dist += m.dist;
        res.hits.t = res.hits.t.concat(m.hits.t);
        res.hits.a = res.hits.a.concat(m.hits.a);
      }
      out.push(res);
    });
    return out.sort(function (a, b) {
      return a.tier - b.tier || a.dist - b.dist || b.song.plays - a.song.plays || a.song.t.localeCompare(b.song.t);
    });
  }

  root.SearchMatch = { search: search, distance: distance, typosAllowed: typosAllowed };
})(typeof window !== 'undefined' ? window : globalThis);
