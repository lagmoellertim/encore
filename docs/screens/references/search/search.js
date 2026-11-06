// Interactive prototype of the Library search overlay (bd-p2.18).
// The Library and Get Ready here are stand-ins so opening, closing and Back can be tried.
// Sound isn't played: the preview shows as bars on the row and in the review bar.
(function () {
  var $ = function (id) { return document.getElementById(id); };
  function esc(t) { var d = document.createElement('div'); d.textContent = t; return d.innerHTML; }

  // ---------- Data: the Library reference's songs, plus accents and broken songs to try
  var SONGS = window.SONGS.map(function (s) { return Object.assign({}, s, { c: '../library/' + s.c }); });
  function extra(t, a, y, d, base) { return Object.assign({}, SONGS[base], { t: t, a: a, y: y, d: d, fav: false, plays: 3, duet: false }); }
  SONGS.push(extra('Déjà Vu', 'Beyoncé', 2006, '4:00', 12), extra('Über den Wolken', 'Reinhard Mey', 1974, '3:50', 20));
  var BROKEN = { 'Take On Me': "The song's audio file is missing", Toxic: "The song's text file can't be read" };
  SONGS.forEach(function (s) { s.broken = BROKEN[s.t] || null; });

  var SHELVES = [
    ['All songs', function () { return true; }],
    ['Favorites', function (s) { return s.fav; }],
    ['Recently played', function (s) { return s.rec; }],
    ['New', function (s) { return s.new; }],
    ['Duets', function (s) { return s.duet; }],
    ['Never sung', function (s) { return !s.plays; }]
  ];
  var ICON = {
    search: '<svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="M21 21l-4.5-4.5"/></svg>',
    gear: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1"/></svg>',
    sort: '<svg viewBox="0 0 24 24"><path d="M7 4v16M3 16l4 4 4-4M17 20V4M13 8l4-4 4 4"/></svg>',
    heart: '<svg viewBox="0 0 24 24"><path d="M12 20s-7.5-4.6-9.3-9.2C1.6 7.6 3.6 4.5 6.9 4.5c2.1 0 3.9 1.1 5.1 3 1.2-1.9 3-3 5.1-3 3.3 0 5.3 3.1 4.2 6.3C19.5 15.4 12 20 12 20z"/></svg>'
  };
  var BARS = '<span class="bars LIVE"><span style="height:12px"></span><span style="height:24px"></span><span style="height:16px"></span><span style="height:20px"></span></span>';
  function bars(live) { return BARS.replace('LIVE', live ? 'live' : ''); }

  // ---------- State
  var S = {
    screen: 'library',
    device: 'pad',       // last input: 'pad' or 'kbm'
    mouse: false,        // last input was the mouse: hints drop their glyphs
    emulate: true,       // keys stand in for a pad
    colorMode: 'keep',
    readyFrom: 'library',
    readySong: null
  };
  var lib = { shelf: 0, i: 0, col: 0, off: 0, zone: 'grid', b: SHELVES.length + 1, list: [] };
  var srch = { q: '', zone: 'keys', kx: 0, ky: 0, ri: 0, off: 0, ring: true, results: [], rows: [], keepSong: null, lastBgSong: null };

  // ---------- On-screen keyboard: 9 columns, alphabetical, with Space, Delete and Done on the grid.
  // 4 rows, digits behind a 123 key. Pad shortcuts: X Delete, LT 123/ABC, RT Space.
  var GRID = [], kbDigits = false;
  function chars(r) { return r.split('').map(function (c) { return { id: c, label: c, ch: c.toLowerCase() }; }); }
  function wide(id, label, span, extra) {
    var k = Object.assign({ id: id, label: label, span: span }, extra), out = [];
    for (var i = 0; i < span; i++) out.push(k);
    return out;
  }
  function buildGrid() {
    GRID = (kbDigits ? ['123456789', "0'&-.,!?:"] : ['ABCDEFGHI', 'JKLMNOPQR', "STUVWXYZ'"]).map(chars);
    GRID.push(wide('layer', layerLabel(), 2, { glyph: 'LT' }).concat(wide('space', 'Space', 3, { ch: ' ', glyph: 'RT' }), wide('del', 'Delete', 2, { glyph: 'X' }), wide('done', 'Done', 2)));
  }
  function layerLabel() { return kbDigits ? 'ABC' : '123'; }
  // Switching keeps focus in place: the bottom row stays the bottom row, other rows clamp to the layer.
  function toggleLayer() {
    var onBottom = srch.ky === GRID.length - 1;
    kbDigits = !kbDigits; buildGrid(); buildKeys();
    srch.ky = onBottom ? GRID.length - 1 : Math.min(srch.ky, GRID.length - 2);
    if (!onBottom) srch.kx = Math.min(srch.kx, 8);
    paintSearch();
  }
  function buildKeys() {
    var html = '', last = GRID.length - 1;
    GRID.forEach(function (row, y) {
      var seen = {};
      row.forEach(function (k) {
        if (seen[k.id]) return;
        seen[k.id] = 1;
        // The digit layer has a row fewer: its bottom row stays in place, so the focused key doesn't jump.
        var pos = (k.span ? 'grid-column:span ' + k.span + ';' : '') + (kbDigits && y === last ? 'grid-row:4;' : '');
        html += '<div class="key' + (k.span ? ' wide' : '') + '" data-key="' + esc(k.id) + '" data-y="' + y + '" style="' + pos + '">' +
          (k.glyph ? '<span class="gl">' + k.glyph + '</span>' : '') + esc(k.label) + '</div>';
      });
    });
    $('kb').innerHTML = html;
  }
  function resetKeys() { kbDigits = false; buildGrid(); buildKeys(); srch.kx = 0; srch.ky = 0; }
  function curKey() { return GRID[srch.ky][srch.kx]; }
  function keyStart(row, x) { var id = GRID[row][x].id; while (x > 0 && GRID[row][x - 1].id === id) x--; return x; }

  // ---------- Screen color: the Library's OKLab blend (applyBg in references/library)
  var bc = null, bgAnim = null, bgRaf = 0, bgT = 0;
  function labCss(c) { return 'oklab(' + c[0].toFixed(4) + ' ' + c[1].toFixed(4) + ' ' + c[2].toFixed(4) + ')'; }
  function mixLab(p, q, t) { return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t]; }
  function paintBg() { $('bg0').style.backgroundImage = 'linear-gradient(180deg,' + labCss(bc.top) + ',' + labCss(bc.bot) + ')'; }
  function bgStep(now) {
    var a = bgAnim, x = Math.min(1, (now - a.t0) / a.dur), t = x * x * (3 - 2 * x);
    bc.top = mixLab(a.top0, a.top1, t); bc.bot = mixLab(a.bot0, a.bot1, t); paintBg();
    if (x < 1) bgRaf = requestAnimationFrame(bgStep); else { bgRaf = 0; bgAnim = null; }
  }
  function applyBg(s) {
    var top = s.bgc || [0.34, 0, 0], bot = [top[0] - 0.055, top[1] * 0.96, top[2] * 0.96];
    if (!bc) { bc = { top: top, bot: bot }; paintBg(); return; }
    var d = Math.hypot(bc.top[0] - top[0], bc.top[1] - top[1], bc.top[2] - top[2]);
    if (d < 0.002) return;
    bgAnim = { t0: performance.now(), dur: Math.min(700, Math.max(280, 280 + d * 1400)), top0: bc.top, top1: top, bot0: bc.bot, bot1: bot };
    if (!bgRaf) bgRaf = requestAnimationFrame(bgStep);
  }
  function setBg(s) { if (!s) return; clearTimeout(bgT); if (!bc) return applyBg(s); bgT = setTimeout(function () { applyBg(s); }, 120); }

  // ---------- Preview: starts after 600 ms rest, crossfades, stops on leaving
  var preview = { song: null, timer: 0 };
  function previewRest(song) {
    clearTimeout(preview.timer);
    if (!song || song.broken) return previewStop();
    if (preview.song === song) return;
    preview.timer = setTimeout(function () { preview.song = song; paintPreview(); }, 600);
  }
  function previewStop() { clearTimeout(preview.timer); if (preview.song) { preview.song = null; paintPreview(); } else paintStatus(); }
  function paintPreview() {
    paintStatus();
    if (S.screen === 'search') { paintRowsMeta(); }
    if (S.screen === 'library') { var b = $('card').querySelector('.bars'); if (b) b.classList.toggle('live', preview.song === lib.list[lib.i]); }
  }
  function paintStatus() { $('status').textContent = preview.song ? 'Preview: ' + preview.song.t : 'Preview: off'; }

  // ---------- Toast
  var toastT = 0;
  function toast(text) { var t = $('toast'); t.textContent = text; t.classList.add('on'); clearTimeout(toastT); toastT = setTimeout(function () { t.classList.remove('on'); }, 2600); }

  // ---------- Hints
  function hints(el, list) {
    el.innerHTML = list.filter(function (h) { return !(S.mouse && h.nav); }).map(function (h) {
      var g = S.mouse ? '' : (h.g || []).map(function (x) { return '<span class="gl' + (h.pri ? ' pri' : '') + '">' + x + '</span>'; }).join('');
      return '<span class="hint">' + g + h.t + '</span>';
    }).join('');
  }

  // ---------- Library stand-in
  function libBuild() {
    lib.list = SONGS.filter(SHELVES[lib.shelf][1]).sort(function (a, b) { return b.plays - a.plays || a.t.localeCompare(b.t); });
    lib.i = 0; lib.col = 0; lib.off = 0;
    $('lgrid').innerHTML = lib.list.map(function (s, i) {
      var c = i % 6, r = Math.floor(i / 6);
      return '<div class="tile" data-t="' + i + '" style="left:' + c * 208 + 'px;top:' + r * 294 + 'px"><span class="cv" style="background-image:url(&quot;' + s.c + '&quot;)"></span><span class="tt nw">' + esc(s.t) + '</span><span class="ta nw">' + esc(s.a) + '</span></div>';
    }).join('');
    $('lgrid').style.height = Math.ceil(lib.list.length / 6) * 294 + 'px';
  }
  function libDraw() {
    var n = SHELVES.length, f = function (k) { return lib.zone === 'bar' && lib.b === k ? ' foc' : ''; };
    // Rebuilt only on change, so a press that switches the device doesn't replace the item being clicked.
    var navHtml = '<div style="display:flex;align-items:center;gap:2px"><span class="gl" style="margin-right:8px">LB</span>' +
      SHELVES.map(function (x, i) { return '<span class="q' + (lib.shelf === i ? ' sel' : '') + f(i) + '" data-b="' + i + '">' + x[0] + '</span>'; }).join('') +
      '<span class="gl" style="margin-left:8px">RB</span></div><div style="display:flex;align-items:center;gap:6px"><span class="q' + f(n) + '" data-b="' + n + '">' + ICON.sort + 'Relevance</span><span class="q' + f(n + 1) + '" data-b="' + (n + 1) + '" style="padding:0 11px" aria-label="Search">' + ICON.search + '</span><span class="q' + f(n + 2) + '" data-b="' + (n + 2) + '" style="padding:0 11px" aria-label="Settings">' + ICON.gear + '</span></div>';
    if (navHtml !== lib.navHtml) { lib.navHtml = navHtml; $('nav').innerHTML = navHtml; }
    var r = Math.floor(lib.i / 6);
    if (r === 0) lib.off = 0;
    else { var y = r * 294; if (y - 28 < lib.off) lib.off = y - 28; if (y + 254 + 6 > lib.off + 768) lib.off = y + 260 - 768; }
    $('lgrid').style.transform = 'translateY(-' + lib.off + 'px)';
    document.querySelectorAll('#lgrid .tile').forEach(function (d, i) { d.classList.toggle('tf', lib.zone === 'grid' && i === lib.i); });
    var s = lib.list[lib.i];
    if (s) {
      $('card').innerHTML = '<div style="display:flex;gap:20px"><div class="th" style="background-image:url(&quot;' + s.c + '&quot;)"></div><div style="flex:1;min-width:0;display:flex;flex-direction:column;justify-content:space-between"><div style="display:flex;gap:10px;align-items:center;font-size:21px;font-weight:800">' + bars(preview.song === s) + 'Preview</div><div><div class="pv"><b></b></div><div style="font-size:20px;color:rgba(255,255,255,.82);margin-top:10px;text-align:right">' + s.d + '</div></div></div></div><div class="d" style="font-size:44px;line-height:1.06;margin-top:24px;max-height:94px;overflow:hidden">' + esc(s.t) + '</div><div class="nw" style="font-size:28px;color:rgba(255,255,255,.82);margin-top:8px">' + esc(s.a) + '</div><div style="margin-top:20px;display:flex;gap:8px;flex-wrap:wrap"><span class="tag">' + s.y + '</span><span class="tag nw" style="max-width:190px">' + esc(s.g) + '</span>' + (s.duet ? '<span class="tag">Duet</span>' : '') + '</div><div style="margin-top:24px;display:flex;gap:12px"><div class="st"><u>BEST SCORE</u><b class="d" style="color:' + (s.best ? '#FFC94D' : 'rgba(255,255,255,.62)') + '">' + (s.best ? s.best.toLocaleString('en-US') : 'None yet') + '</b><i>' + (s.best ? esc(s.who) : '&nbsp;') + '</i></div><div class="st"><u>SUNG</u><b class="d" style="color:' + (s.plays ? '#F5F2FA' : 'rgba(255,255,255,.62)') + '">' + (s.plays ? s.plays + '×' : 'Never') + '</b><i>&nbsp;</i></div></div>';
      setBg(s);
    }
    var pad = S.device === 'pad';
    hints($('lhb'), lib.zone === 'bar'
      ? [{ g: [pad ? 'A' : 'Enter'], t: 'Select', pri: 1 }, { g: [pad ? 'Y' : '/'], t: 'Search' }]
      : [{ g: [pad ? 'A' : 'Enter'], t: 'Sing', pri: 1 }, { g: [pad ? 'X' : 'F'], t: 'Favorite' }, { g: [pad ? 'Y' : '/'], t: 'Search' }]);
  }
  function libAct(a) {
    var n = SHELVES.length, L = lib.list;
    if (lib.zone === 'grid') {
      var r = Math.floor(lib.i / 6), c = lib.i % 6;
      if (a === 'left' && c > 0) lib.col = --lib.i % 6;
      else if (a === 'right' && c < 5 && lib.i < L.length - 1) lib.col = ++lib.i % 6;
      else if (a === 'down' && (r + 1) * 6 < L.length) lib.i = Math.min(L.length - 1, (r + 1) * 6 + lib.col);
      else if (a === 'up') { if (r === 0) { lib.zone = 'bar'; lib.b = n + 1; } else lib.i = (r - 1) * 6 + lib.col; }
      else if (a === 'a' && L[lib.i]) return sing(L[lib.i], 'library');
      else if (a === 'x' && L[lib.i]) L[lib.i].fav = !L[lib.i].fav;
    } else {
      if (a === 'left') lib.b = Math.max(0, lib.b - 1);
      else if (a === 'right') lib.b = Math.min(n + 2, lib.b + 1);
      else if (a === 'down') lib.zone = 'grid';
      else if (a === 'a') return libPick(lib.b);
    }
    if (a === 'lb' || a === 'rb') { var ns = lib.shelf + (a === 'lb' ? -1 : 1); if (ns >= 0 && ns < n) { lib.shelf = ns; libBuild(); lib.zone = 'grid'; } }
    if (a === 'y') return openSearch();
    libDraw(); previewRest(lib.list[lib.i]);
  }
  function libPick(b) {
    var n = SHELVES.length;
    if (b < n) { lib.shelf = b; libBuild(); lib.zone = 'grid'; libDraw(); previewRest(lib.list[lib.i]); }
    else if (b === n + 1) openSearch();
    else toast(b === n ? 'Sort is in the Library prototype' : 'Settings is not part of this prototype');
  }

  // ---------- Search
  function isPadLayout() { return S.device === 'pad'; }
  function openSearch() {
    srch.keepSong = lib.list[lib.i] || srch.keepSong;
    srch.lastBgSong = srch.keepSong;
    srch.q = ''; srch.ri = 0; srch.off = 0;
    resetKeys();
    srch.zone = isPadLayout() ? 'keys' : 'field';
    srch.ring = true;
    show('search');
    previewStop();
    setQuery('', 0);
  }
  function closeSearch() {
    previewStop();
    show('library');
    libDraw();
    previewRest(lib.list[lib.i]);
  }
  function setQuery(q, cur) {
    srch.q = q;
    var input = $('q');
    input.value = q;
    if (cur != null) input.setSelectionRange(cur, cur);
    srch.results = window.SearchMatch.search(SONGS, q);
    srch.ri = 0; srch.off = 0;
    previewStop();
    renderList();
    paintSearch();
  }
  // What the results column shows: matches, or Recently played for an empty query.
  function rowsNow() {
    if (srch.q.trim()) return srch.results;
    return SONGS.filter(function (s) { return s.rec; }).slice(0, 5).map(function (s) { return { song: s, hits: { t: [], a: [] } }; });
  }
  function hl(text, ranges) {
    if (!ranges.length) return esc(text);
    var sorted = ranges.slice().sort(function (a, b) { return a[0] - b[0]; }), out = '', at = 0;
    sorted.forEach(function (r) {
      if (r[1] <= at) return;
      var s = Math.max(r[0], at);
      out += esc(text.slice(at, s)) + '<span class="hit">' + esc(text.slice(s, r[1])) + '</span>';
      at = r[1];
    });
    return out + esc(text.slice(at));
  }
  function renderList() {
    srch.rows = rowsNow();
    var empty = !srch.q.trim();
    var html = empty ? '<div id="rlabel">Recently played</div>' : '';
    html += srch.rows.map(function (r, i) {
      var s = r.song;
      return '<div class="row' + (s.broken ? ' broken' : '') + '" data-r="' + i + '"><div class="art" style="background-image:url(&quot;' + s.c + '&quot;)"></div><div class="txt"><span class="ti nw">' + hl(s.t, r.hits.t) + '</span><span class="su nw">' + hl(s.a, r.hits.a) + ' · ' + s.y + '</span></div><span class="he' + (s.fav ? ' on' : '') + '" data-h="' + i + '" role="button" aria-label="Favorite">' + ICON.heart + '</span><span class="du"></span></div>';
    }).join('');
    $('rlist').innerHTML = html;
    $('rlist').style.transform = 'translateY(0)';
    var none = !empty && !srch.rows.length;
    $('none').style.display = none ? 'flex' : 'none';
    if (none) $('none').textContent = 'No songs match ‘' + srch.q.trim() + '’';
    $('count').textContent = empty || none ? '' : srch.results.length + (srch.results.length === 1 ? ' match' : ' matches');
    if (srch.zone === 'results' && !srch.rows.length) srch.zone = isPadLayout() ? 'keys' : 'field';
    paintRowsMeta();
  }
  function paintRowsMeta() {
    document.querySelectorAll('#rlist .row').forEach(function (d, i) {
      var r = srch.rows[i]; if (!r) return;
      var active = srch.zone === 'results' && i === srch.ri;
      d.classList.toggle('foc', active && srch.ring);
      d.classList.toggle('cur', active);
      d.querySelector('.he').classList.toggle('on', !!r.song.fav);
      d.querySelector('.du').innerHTML = preview.song === r.song ? bars(true) : esc(r.song.d);
    });
  }
  function fitResults() {
    var labelH = srch.q.trim() ? 0 : 46, y = labelH + srch.ri * 136, vh = 760;
    if (srch.ri === 0) srch.off = 0;
    else { if (y - 16 < srch.off) srch.off = y - 16; if (y + 124 + 16 > srch.off + vh) srch.off = y + 140 - vh; }
    $('rlist').style.transform = 'translateY(-' + srch.off + 'px)';
  }
  function paintSearch() {
    var host = $('search');
    host.classList.toggle('kbm', !isPadLayout());
    $('field').classList.toggle('foc', srch.zone === 'field');
    var input = $('q');
    if (srch.zone === 'field' || srch.zone === 'keys') { if (document.activeElement !== input) input.focus(); }
    else if (document.activeElement === input) input.blur();
    var k = curKey();
    document.querySelectorAll('#kb .key').forEach(function (d) { d.classList.toggle('foc', srch.zone === 'keys' && d.dataset.key === k.id && +d.dataset.y === srch.ky); });
    paintRowsMeta();
    if (srch.zone === 'results') fitResults();
    var bgSong = S.colorMode === 'follow' ? (srch.zone === 'results' && srch.rows[srch.ri] ? srch.rows[srch.ri].song : srch.lastBgSong) : srch.keepSong;
    if (bgSong) { srch.lastBgSong = bgSong; setBg(bgSong); }
    var h;
    if (srch.zone === 'results') h = isPadLayout()
      ? [{ g: ['A'], t: 'Sing', pri: 1 }, { g: ['X'], t: 'Favorite' }, { g: ['LT', 'RT'], t: 'Page' }, { g: ['Y', 'B'], t: 'Keyboard' }]
      : [{ g: ['Enter'], t: 'Sing', pri: 1 }, { g: ['F'], t: 'Favorite' }, { g: ['↑'], t: 'Field', nav: 1 }, { g: ['Esc'], t: 'Field', nav: 1 }];
    else if (srch.zone === 'keys') h = [{ g: ['A'], t: 'Type', pri: 1 }, { g: ['X'], t: 'Delete' }, { g: ['RT'], t: 'Space' }, { g: ['LT'], t: layerLabel() }, { g: ['LB', 'RB'], t: 'Cursor' }, { g: ['B'], t: 'Close' }];
    else h = (srch.rows.length ? [{ g: ['↓'], t: 'Results', nav: 1 }] : []).concat([{ g: ['Esc'], t: 'Close' }]);
    hints($('shb'), h);
  }
  function enterResults(i) {
    if (!srch.rows.length) return;
    srch.zone = 'results'; srch.ri = i || 0; srch.ring = true;
    paintSearch(); previewRest(srch.rows[srch.ri].song);
  }
  function leaveResults() {
    srch.zone = isPadLayout() ? 'keys' : 'field';
    previewStop(); paintSearch();
  }
  function caret() { return $('q').selectionStart == null ? srch.q.length : $('q').selectionStart; }
  function typeChar(ch) {
    var c = caret();
    setQuery(srch.q.slice(0, c) + ch + srch.q.slice(c), c + ch.length);
  }
  function deleteChar() {
    var c = caret();
    if (c > 0) setQuery(srch.q.slice(0, c - 1) + srch.q.slice(c), c - 1);
  }
  function pressKey(k) {
    if (k.id === 'del') deleteChar();
    else if (k.id === 'done') enterResults(0);
    else if (k.id === 'layer') toggleLayer();
    else typeChar(k.ch);
  }
  function searchPadAct(a) {
    var z = srch.zone, row, x;
    if (z === 'results') {
      var n = srch.rows.length;
      if (a === 'down' && srch.ri < n - 1) srch.ri++;
      else if (a === 'up' && srch.ri > 0) srch.ri--;
      else if (a === 'rt') srch.ri = Math.min(n - 1, srch.ri + 5);
      else if (a === 'lt') srch.ri = Math.max(0, srch.ri - 5);
      else if (a === 'left' || a === 'b' || a === 'y') return leaveResults();
      else if (a === 'a') return sing(srch.rows[srch.ri].song, 'search');
      else if (a === 'x') favorite(srch.ri);
      srch.ring = true; paintSearch(); previewRest(srch.rows[srch.ri].song);
      return;
    }
    if (a === 'b') return closeSearch();
    if (a === 'x') return deleteChar();
    if (a === 'lt') return toggleLayer();
    if (a === 'rt') return typeChar(' ');
    if (a === 'lb' || a === 'rb') { var c = caret() + (a === 'lb' ? -1 : 1); c = Math.max(0, Math.min(srch.q.length, c)); $('q').setSelectionRange(c, c); return; }
    // On-screen keyboard. Y and Menu do nothing here.
    row = GRID[srch.ky];
    if (a === 'left') { x = keyStart(srch.ky, srch.kx); if (x > 0) srch.kx = keyStart(srch.ky, x - 1); }
    else if (a === 'right') {
      x = srch.kx; while (x < 8 && row[x + 1].id === row[srch.kx].id) x++;
      if (x < 8) srch.kx = x + 1; else return enterResults(0);
    }
    else if (a === 'down' && srch.ky < GRID.length - 1) srch.ky++;
    else if (a === 'up' && srch.ky > 0) srch.ky--;
    else if (a === 'a') return pressKey(curKey());
    paintSearch();
  }
  function favorite(i) { var s = srch.rows[i] && srch.rows[i].song; if (s) { s.fav = !s.fav; paintRowsMeta(); } }

  // ---------- Get Ready stand-in
  function sing(song, from) {
    if (song.broken) { toast(song.broken); return; }
    S.readySong = song; S.readyFrom = from;
    previewStop();
    $('ready').innerHTML = '<div class="big" style="background-image:url(&quot;' + song.c + '&quot;)"></div><div class="ti d">' + esc(song.t) + '</div><div class="ar">' + esc(song.a) + '</div><div class="note">Get Ready stand-in: its own spec is bd-p2.8. Back returns to where you came from.</div>';
    show('ready');
    setBg(song);
    hints($('rhb'), [{ g: [S.device === 'pad' ? 'B' : 'Esc'], t: 'Back' }]);
  }
  function backFromReady() {
    if (S.readyFrom === 'search') {
      show('search');
      var at = srch.rows.findIndex(function (r) { return r.song === S.readySong; });
      srch.zone = 'results'; srch.ri = Math.max(0, at); srch.ring = S.device === 'pad' || !S.mouse;
      paintSearch(); previewRest(srch.rows[srch.ri] && srch.rows[srch.ri].song);
    } else { show('library'); libDraw(); previewRest(lib.list[lib.i]); }
  }

  // ---------- Screens and devices
  function show(name) {
    S.screen = name;
    ['library', 'search', 'ready'].forEach(function (n) { $(n).classList.toggle('on', n === name); });
    $('rhb').style.display = name === 'ready' ? 'flex' : 'none';
  }
  function setDevice(d, mouse) {
    var was = S.device;
    S.device = d; S.mouse = !!mouse;
    if (S.screen === 'search') {
      if (d !== was) {
        if (srch.zone === 'keys' || srch.zone === 'field') srch.zone = d === 'pad' ? 'keys' : 'field';
      }
      if (mouse && srch.zone === 'results') srch.ring = false;
      paintSearch();
    } else if (S.screen === 'library') libDraw();
    else if (S.readySong) hints($('rhb'), [{ g: [d === 'pad' ? 'B' : 'Esc'], t: 'Back' }]);
    paintBar();
  }
  function padAct(a) {
    if (S.screen === 'library') return libAct(a);
    if (S.screen === 'ready') { if (a === 'b') backFromReady(); return; }
    searchPadAct(a); // Menu and View reach no handler in search
  }

  // ---------- Keyboard
  var EMU = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', Backspace: 'b', x: 'x', y: 'y', q: 'lb', e: 'rb', '[': 'lt', ']': 'rt', m: 'menu', v: 'view' };
  function isOpenCombo(e) { return e.key === '/' || ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'f'); }
  document.addEventListener('keydown', function (e) {
    if (S.emulate) {
      if (isOpenCombo(e) && S.screen === 'library') { // a real keyboard key: pad layout gives way
        e.preventDefault(); S.emulate = false; setDevice('kbm'); openSearch(); return;
      }
      var act = EMU[e.key] || EMU[e.key.toLowerCase()];
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      e.preventDefault();
      if (act) { setDevice('pad'); padAct(act); }
      return;
    }
    if (S.device !== 'kbm' || S.mouse) setDevice('kbm');
    if (S.screen === 'library') {
      if (isOpenCombo(e)) { e.preventDefault(); return openSearch(); }
      var LIB = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', f: 'x', F: 'x', q: 'lb', e: 'rb' };
      if (LIB[e.key]) { e.preventDefault(); libAct(LIB[e.key]); }
      return;
    }
    if (S.screen === 'ready') { if (e.key === 'Escape') backFromReady(); return; }
    // Search, keyboard layout: the field takes every letter. Library shortcuts are off.
    if (srch.zone === 'results') {
      e.preventDefault();
      var n = srch.rows.length;
      if (e.key === 'ArrowDown' && srch.ri < n - 1) srch.ri++;
      else if (e.key === 'ArrowUp') { if (srch.ri === 0) return leaveResults(); srch.ri--; }
      else if (e.key === 'PageDown') srch.ri = Math.min(n - 1, srch.ri + 5);
      else if (e.key === 'PageUp') srch.ri = Math.max(0, srch.ri - 5);
      else if (e.key === 'Enter') return sing(srch.rows[srch.ri].song, 'search');
      else if (e.key === 'f' || e.key === 'F') return favorite(srch.ri);
      else if (e.key === 'Escape' || e.key === 'Backspace') return leaveResults();
      else return;
      srch.ring = true; paintSearch(); previewRest(srch.rows[srch.ri].song);
      return;
    }
    if (e.key === 'ArrowDown' || e.key === 'Enter') { e.preventDefault(); return enterResults(0); }
    if (e.key === 'Escape') { e.preventDefault(); return closeSearch(); }
  });
  $('q').addEventListener('input', function () { if (S.screen === 'search') setQuery($('q').value); });

  // ---------- Mouse
  var stage = $('s');
  stage.addEventListener('mousedown', function (e) {
    S.emulate = false;
    if (S.device !== 'kbm' || !S.mouse) setDevice('kbm', true);
    if (e.target.id !== 'q' && S.screen === 'search') e.preventDefault(); // keep the caret in the field
  });
  stage.addEventListener('click', function (e) {
    var hit = function (a) { return e.target.closest('[' + a + ']'); };
    if (S.screen === 'library') {
      var b = hit('data-b'), t = hit('data-t');
      if (b) libPick(+b.dataset.b);
      else if (t) { lib.i = +t.dataset.t; lib.col = lib.i % 6; lib.zone = 'grid'; libDraw(); sing(lib.list[lib.i], 'library'); }
      return;
    }
    if (S.screen !== 'search') return;
    var he = hit('data-h'), r = hit('data-r');
    if (he) return favorite(+he.dataset.h);
    if (r) return sing(srch.rows[+r.dataset.r].song, 'search');
    if (e.target.closest('#close')) return closeSearch();
    if (e.target.closest('#field')) { srch.zone = 'field'; return paintSearch(); }
    closeSearch(); // click outside
  });
  stage.addEventListener('contextmenu', function (e) {
    e.preventDefault();
    if (S.screen === 'ready') backFromReady();
    else if (S.screen === 'search') { if (srch.zone === 'results') leaveResults(); else closeSearch(); }
  });
  stage.addEventListener('mousemove', function (e) {
    if (!e.movementX && !e.movementY) return; // rows re-rendering under a still pointer don't count
    if (S.screen !== 'search' || S.device !== 'kbm') return;
    var r = e.target.closest('[data-r]');
    if (!r) return;
    var i = +r.dataset.r;
    if (srch.zone === 'results') { // hover moves logical focus, without the ring
      if (srch.ri === i && !srch.ring) return;
      srch.ri = i; srch.ring = false; S.mouse = true;
      paintRowsMeta();
    }
    // With the field focused, hover only previews: the field keeps taking every letter.
    previewRest(srch.rows[i].song);
  });
  $('rview').addEventListener('mouseleave', function () { if (srch.zone === 'field') previewStop(); });
  $('rview').addEventListener('wheel', function (e) {
    e.preventDefault();
    S.emulate = false;
    if (S.device !== 'kbm' || !S.mouse) setDevice('kbm', true);
    var max = Math.max(0, $('rlist').offsetHeight - 760);
    srch.off = Math.max(0, Math.min(max, srch.off + e.deltaY));
    $('rlist').style.transform = 'translateY(-' + srch.off + 'px)';
    previewStop();
  }, { passive: false });

  // ---------- A real controller, through the Gamepad API
  var BTN = { 0: 'a', 1: 'b', 2: 'x', 3: 'y', 4: 'lb', 5: 'rb', 6: 'lt', 7: 'rt', 8: 'view', 9: 'menu', 12: 'up', 13: 'down', 14: 'left', 15: 'right' };
  var held = {}, DIRS = { up: 1, down: 1, left: 1, right: 1 };
  function padFire(a) { S.emulate = false; if (S.device !== 'pad') setDevice('pad'); padAct(a); }
  function padPoll(now) {
    var pads = navigator.getGamepads ? navigator.getGamepads() : [], p = null;
    for (var i = 0; i < pads.length; i++) if (pads[i]) { p = pads[i]; break; }
    if (p) {
      var down = {};
      Object.keys(BTN).forEach(function (b) { if (p.buttons[b] && p.buttons[b].pressed) down[BTN[b]] = 1; });
      if (p.axes[0] < -0.5) down.left = 1; if (p.axes[0] > 0.5) down.right = 1;
      if (p.axes[1] < -0.5) down.up = 1; if (p.axes[1] > 0.5) down.down = 1;
      Object.keys(down).forEach(function (a) {
        if (!held[a]) { held[a] = now + 350; padFire(a); }
        else if (DIRS[a] && now >= held[a]) { held[a] = now + 110; padFire(a); }
      });
      Object.keys(held).forEach(function (a) { if (!down[a]) delete held[a]; });
    }
    requestAnimationFrame(padPoll);
  }
  window.addEventListener('gamepadconnected', function () { requestAnimationFrame(padPoll); }, { once: true });

  // ---------- Review bar
  var TRIES = ['queen', 'abbba', 'bohemain', 'beyonce', 'ohem', 'take', 'zzzz'];
  $('tries').insertAdjacentHTML('beforeend', TRIES.map(function (t) { return '<button data-try="' + t + '">' + t + '</button>'; }).join(''));
  function paintBar() {
    $('m-pad').classList.toggle('on', S.device === 'pad');
    $('m-kbm').classList.toggle('on', S.device === 'kbm');
    $('c-keep').classList.toggle('on', S.colorMode === 'keep');
    $('c-follow').classList.toggle('on', S.colorMode === 'follow');
    $('keys-help').textContent = S.emulate
      ? 'Keys act as a pad: arrows D-pad · Enter A · Esc B · X · Y · Q/E LB/RB · [ ] LT/RT · M Menu'
      : S.device === 'pad' ? 'Controller active. Any key or click switches to keyboard & mouse.'
      : 'Real keyboard & mouse: / or Cmd/Ctrl+F opens · type · ↓ results · Enter sing · F favorite · Esc back';
  }
  $('top').addEventListener('mousedown', function (e) { e.preventDefault(); });
  $('top').addEventListener('click', function (e) {
    var b = e.target.closest('button');
    if (!b) return;
    if (b.id === 'm-pad') { S.emulate = true; setDevice('pad'); }
    else if (b.id === 'm-kbm') { S.emulate = false; setDevice('kbm'); }
    else if (b.id === 'c-keep' || b.id === 'c-follow') {
      S.colorMode = b.id === 'c-keep' ? 'keep' : 'follow';
      if (S.screen === 'search') paintSearch();
      paintBar();
    } else if (b.dataset.try) {
      if (S.screen === 'ready') show('library');
      if (S.screen !== 'search') openSearch();
      if (srch.zone === 'results') srch.zone = isPadLayout() ? 'keys' : 'field';
      setQuery(b.dataset.try, b.dataset.try.length);
    }
  });

  function scale() {
    var f = $('fit'), k = Math.min(f.clientWidth / 1920, f.clientHeight / 1080), s = $('s');
    s.style.transform = 'scale(' + k + ')';
    s.style.left = (f.clientWidth - 1920 * k) / 2 + 'px';
    s.style.top = (f.clientHeight - 1080 * k) / 2 + 'px';
  }
  addEventListener('resize', scale);

  // ---------- Start
  scale();
  resetKeys();
  libBuild();
  show('library');
  libDraw();
  paintBar();
  paintStatus();
  previewRest(lib.list[0]);
})();
