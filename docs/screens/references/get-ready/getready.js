// Get Ready screen prototype (bd-p2.8). Mics, levels, voices and audio are simulated.
// The review bar switches the open decisions of doc-29 and three ways to map singers to mics:
//   Slots by part  — a part holds mic slots; X opens a menu, or picks the slot up to drop elsewhere.
//   Singers first  — a part holds singers; each claims a mic by singing into it.
(function () {
  'use strict';
  var $ = function (id) { return document.getElementById(id); };
  function esc(t) { return String(t).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }

  var ICON = {
    back: 'M15 5l-7 7 7 7', left: 'M15 5l-7 7 7 7', right: 'M9 5l7 7-7 7', down: 'M6 9l6 6 6-6', plus: 'M12 5v14 M5 12h14',
close: 'M6 6l12 12M18 6L6 18',     more: 'M5 12h.01 M12 12h.01 M19 12h.01', warning: 'M12 3l10 18H2z M12 10v5 M12 18h.01', play: 'M7 4l13 8-13 8z', pause: 'M7 4h4v16H7z M13 4h4v16h-4z',
    check: 'M5 12l5 5 9-10', keyb: 'M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10', mic: 'M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v4',
    settings: 'M12 9a3 3 0 1 0 0 6a3 3 0 0 0 0-6z M4 12h2 M18 12h2 M12 4v2 M12 18v2', person: 'M12 4a4 4 0 1 0 0 8a4 4 0 0 0 0-8z M4 21a8 8 0 0 1 16 0'
  };
  function icon(n) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + ICON[n] + '"/></svg>'; }

  var COLORS = ['#FF4D5E', '#5B8CFF', '#2FD45F', '#FFF04D', '#FF8A3D', '#9B6BFF', '#FF8FC0', '#35D0F5', '#FFFFFF', '#8E8F99', '#6FEDC4', '#F050E6'];
  var INPUTS = ['USB Audio Device · Input 1', 'USB Audio Device (2) · Input 1', 'Wireless Receiver · Input 1', 'Wireless Receiver · Input 2', 'Scarlett 4i4 · Input 1', 'Scarlett 4i4 · Input 2', 'Scarlett 4i4 · Input 3', 'Scarlett 4i4 · Input 4', 'X-USB Mixer · Input 1', 'X-USB Mixer · Input 2', 'X-USB Mixer · Input 3', 'X-USB Mixer · Input 4'];
  var DIFFS = ['Easy', 'Normal', 'Hard'];
  var SONGS = {
    solo: { title: 'Midnight Drive', artist: 'The Neon Hours', len: '3:42', year: 2019, genre: 'Synth-pop', parts: [''], mid: [60], video: true, vocals: true, sc: '#7A3BD9', sc2: '#3B1A70', fg: '#FF8FC0', bg: [0.44, 0.07, -0.13] },
    duet: { title: 'Two Hearts Apart', artist: 'Mara & Leo', len: '4:05', year: 2021, genre: 'Pop', parts: ['Mara', 'Leo'], mid: [67, 59], video: false, vocals: true, sc: '#D9473B', sc2: '#6E1D18', fg: '#FFD27A', bg: [0.47, 0.135, 0.06] },
    trio: { title: 'Harbour Lights', artist: 'The Bay Choir', len: '5:12', year: 1987, genre: 'Folk', parts: ['Ruth', 'Tomas', 'Ines'], mid: [69, 64, 52], video: true, vocals: false, sc: '#1F8A9E', sc2: '#0C3F4A', fg: '#9BFFE8', bg: [0.48, -0.09, -0.035] }
  };
  var PL = ['A', 'B', 'C'];

  var S = {
    emulate: true, device: 'pad', mouse: false, motion: false, unnamed: false, similar: false,
    v: { diff: 'each', map: 'slots', xmode: 'lift' /* decided: X picks up and places */, layout: 'card', newMics: 'out', startEmpty: 'on' /* decided 2026-11-09: Start is always enabled */ },
    songId: 'duet', mics: [], defaultDiff: 1,
    names: ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus'],
    lastSetup: null, lastKey: {}, slots: [], nextId: 1,
    key: 0, guide: 50, songDiff: 1, preview: null, focus: 'start', listen: null, dlg: null, screen: 'ready', scroll: {},
    justAdded: null, lift: null, heard: null, changeMic: null, lastResult: null
  };
  function song() { return SONGS[S.songId]; }
  function nParts() { return song().parts.length; }
  function setMics(n) { S.mics = []; for (var i = 0; i < n; i++) S.mics.push({ num: i + 1, color: COLORS[i % 12], status: 'ok', input: INPUTS[i % 12] }); }
  function mic(num) { return S.mics.filter(function (m) { return m.num === num; })[0]; }
  function slotById(id) { return S.slots.filter(function (s) { return s.id === id; })[0]; }
  function slotOfMic(num) { return S.slots.filter(function (s) { return s.num === num; })[0]; }
  function freeMics() { return S.mics.filter(function (m) { return !slotOfMic(m.num); }); }
  function connected(num) { var m = mic(num); return !!m && m.status === 'ok'; }
  function fid() { return S.focus.split(':'); }

  // Voice label per part from each part's median note pitch (Rust in the real app).
  function voices() {
    var sg = song(), n = sg.parts.length;
    if (n < 2) return [];
    var mid = sg.mid.map(function (m, i) { return S.similar ? 62 + (i % 2) : m; });
    var order = mid.map(function (m, i) { return i; }).sort(function (a, b) { return mid[b] - mid[a]; });
    for (var k = 1; k < n; k++) if (mid[order[k - 1]] - mid[order[k]] < 3) return [];
    var words = n === 2 ? ['Higher voice', 'Lower voice'] : ['Highest voice', 'Middle voice', 'Lowest voice'];
    var out = []; order.forEach(function (pi, rank) { out[pi] = words[rank]; });
    return out;
  }
  function partName(p) { return S.unnamed ? '' : song().parts[p]; }
  // A part is named after its original singer when the file gives one ("Mara's part"), else by letter ("Part A").
  function partLabel(p) { var n = partName(p); return n ? n + (/s$/i.test(n) ? '’' : '’s') + ' part' : 'Part ' + PL[p]; }
  function partSub(p) { return [voices()[p]].filter(Boolean); }
  function partHead(p) {
    return '<div class="ph"><span class="pl">' + esc(partLabel(p)) + '</span>' + partSub(p).map(function (t) { return '<span class="pn">' + esc(t) + '</span>'; }).join('<span class="pn">·</span>') + '</div>';
  }

  // A returning group: Ana, Ben and an anonymous Mic 3 sang last; Mic 4 sat out.
  setMics(4);
  S.lastSetup = { parts: 2, slots: [{ num: 1, name: 'Ana', diff: 1, part: 0 }, { num: 2, name: 'Ben', diff: 0, part: 1 }, { num: 3, name: null, diff: 2, part: 0 }] };

  // ---------- Defaults on entry (Rust's get_ready_setup in the real app)
  function enter(fromSingAgain) {
    var parts = nParts(), ls = S.lastSetup, conn = S.mics.filter(function (m) { return m.status === 'ok'; }), slots;
    if (!ls) slots = conn.map(function (m) { return { num: m.num, name: null, diff: S.defaultDiff }; });
    else {
      slots = ls.slots.filter(function (s) { return s.num == null ? S.v.map === 'singers' : mic(s.num); }).map(function (s) { return { num: s.num, name: s.name, diff: s.diff, part: s.part }; });
      if (S.v.newMics === 'add' && !fromSingAgain) conn.forEach(function (m) { if (!slots.some(function (s) { return s.num === m.num; })) slots.push({ num: m.num, name: null, diff: S.defaultDiff, added: true }); });
    }
    slots.sort(function (a, b) { return (a.num || 99) - (b.num || 99); });
    var keep = ls && ls.parts === parts;
    slots.forEach(function (s, i) { if (!keep || s.part == null || s.added || s.part >= parts) s.part = i % parts; delete s.added; s.id = 's' + (S.nextId++); });
    S.slots = slots;
    S.key = S.lastKey[S.songId] != null ? S.lastKey[S.songId] : 0;
    S.preview = null; S.dlg = null; S.screen = 'ready'; S.scroll = {}; S.listen = null; S.lift = null; S.changeMic = null; S.heard = null; S.heardSet = {};
    S.focus = S.slots.some(function (s) { return s.num && connected(s.num); }) ? 'start' : firstFocus();
    saveSetup();
  }
  function firstFocus() {
    if (S.v.map === 'singers') return S.slots.length ? 'card:' + S.slots[0].id : 'addp:0';
    return freeMics().length ? 'add:0' : 'start';
  }
  function saveSetup() {
    S.lastSetup = { parts: nParts(), slots: S.slots.map(function (s) { return { num: s.num, name: s.name, diff: s.diff, part: s.part }; }) };
  }

  // ---------- Glyphs and small helpers
  var PADG = { a: 'A', b: 'B', x: 'X', menu: '☰', lr: '◀▶', lt: 'LT', rt: 'RT', lbrb: 'LB RB', y: 'Y' }, KBG = { a: 'Enter', b: 'Esc', x: 'F', menu: 'M', lr: '← →', lt: 'LT', rt: 'RT', lbrb: 'LB RB', y: 'Del' };
  function glyph(a) { return '<span class="gl' + (S.device === 'pad' ? '' : ' kb') + '">' + (S.device === 'pad' ? PADG : KBG)[a] + '</span>'; }
  function canStart() { return S.slots.some(function (s) { return s.num; }) || S.v.startEmpty === 'on'; }
  function keyText(k) { return k === 0 ? 'Original key' : (k > 0 ? '+' + k : '−' + (-k)); }
  function signed(k) { return k === 0 ? '0' : (k > 0 ? '+' + k : '−' + (-k)); }
  function singerName(s) { return s.name || 'Guest'; }
  function lvl(num) { return '<div class="lvl" style="--mc:' + mic(num).color + '"><b data-lvl="' + num + '"></b></div>'; }
  function missNote(num) { return '<div class="snote">' + icon('warning') + '<span>Mic ' + num + ' isn’t connected — it won’t be scored</span></div>'; }
  function diffWord(s) { if (S.v.diff === 'song') return ''; return '<span class="diff"><span class="w" style="min-width:0">' + DIFFS[s.diff] + '</span></span>'; }

  // ---------- Pick up: X lifts a slot (or a singer card); the arrows carry it through the
  // layout live, A places it where it is, B puts it back, X while lifted removes it. No swaps.
  function liftPos(s) { var col = S.slots.filter(function (x) { return x.part === s.part; }); return col.indexOf(s); }
  function placeAt(s, part, idx) {
    S.slots.splice(S.slots.indexOf(s), 1);
    s.part = part;
    var others = S.slots.filter(function (x) { return x.part === part; });
    idx = Math.max(0, Math.min(others.length, idx));
    var anchor = others[idx];
    if (anchor) S.slots.splice(S.slots.indexOf(anchor), 0, s);
    else { var lastOf = others[others.length - 1]; S.slots.splice(lastOf ? S.slots.indexOf(lastOf) + 1 : S.slots.length, 0, s); }
  }
  function liftMove(a) {
    var s = slotById(S.lift.id), n = nParts(), cols = geom().grid, i = liftPos(s), col = S.slots.filter(function (x) { return x.part === s.part; });
    var step = (a === 'up' || a === 'down') ? cols : 1, d = (a === 'up' || a === 'left') ? -1 : 1;
    if (n > 1 && (a === 'left' || a === 'right')) { var np = s.part + d; if (np < 0 || np >= n) return; placeAt(s, np, i); }
    else { var ni = i + d * step; if (ni < 0 || ni >= col.length) return; placeAt(s, s.part, ni); }
    render();
  }
  function liftCls(fidStr) {
    var L = S.lift; if (!L) return '';
    return (L.kind === 'card' ? 'card:' : 'slot:') + L.id === fidStr ? ' lifted' : '';
  }
  function dropBadge(id) {
    return ''; // the lifted slot itself shows where it goes
  }

  // ---------- Rendering
  function header() {
    var sg = song();
    // No mic strip on Get Ready (decided 2026-11-07): the slots already show every mic.
    $('hdr').innerHTML = '<div class="back" data-click="back">' + icon('back') + '</div>' + (S.v.layout !== 'header' ? '<div class="ttl d">Who’s singing?</div>' : (S.v.layout === 'header' ? '<div class="cover" style="width:88px;height:88px;border-radius:16px"></div>' : '') + '<div class="ttl d"' + (S.v.layout === 'header' ? ' style="max-width:' + (S.v.diff === 'song' ? 440 : 860) + 'px"' : '') + '>' + esc(sg.title) + ' <span>— ' + esc(sg.artist) + '</span></div>');
  }
  function geom() {
    var L = S.v.layout, n = nParts(), areaW = L === 'card' ? 1216 : 1728, bottom = L === 'footer' ? 812 : (L === 'header' ? 940 : 958);
    return { band: L !== 'card', areaW: areaW, top: 176, bottom: bottom, colW: n === 1 ? areaW : (areaW - 48 * (n - 1)) / n, grid: n === 1 ? (L === 'card' ? 2 : 3) : 1 };
  }
  function render() {
    var sg = song();
    $('s').style.setProperty('--sc', sg.sc); $('s').style.setProperty('--sc2', sg.sc2); $('s').style.setProperty('--fg', sg.fg); var b = sg.bg; $('s').style.background = 'linear-gradient(180deg,oklab(' + b[0] + ' ' + b[1] + ' ' + b[2] + '),oklab(' + (b[0] - 0.055) + ' ' + (b[1] * 0.96) + ' ' + (b[2] * 0.96) + '))';
    $('s').classList.toggle('ring', !S.mouse);
    header();
    if (S.screen !== 'ready') { renderAlt(); return; }
    $('alt').style.display = 'none'; $('main').style.display = 'block';
    var g = geom(), h = partsHtml(g);
    $('main').innerHTML = h + panelHtml(g);
    if (!S.lift && !$('main').querySelector('[data-f="' + S.focus + '"]')) { var fe = $('main').querySelector('[data-f]'); if (fe) { S.focus = fe.dataset.f; $('main').innerHTML = partsHtml(g) + panelHtml(g); } } // a hidden tile can't hold focus
    scrollFocus(); hints(); renderDlg();
    S.justAdded = null;
  }

  function partsHtml(g) {
    var h = '<div class="parts" style="width:' + g.areaW + 'px">', singers = S.v.map === 'singers';
    for (var p = 0; p < nParts(); p++) {
      var ss = S.slots.filter(function (s) { return s.part === p; });
      var colH = g.bottom - g.top - 56 - (ss.length ? 0 : 30);
      h += '<div class="part" style="width:' + g.colW + 'px">' + partHead(p);
      if (!ss.length && nParts() > 1) h += '<div class="pempty">Nobody on ' + partLabel(p) + ' — the guide vocal sings it</div>';
      h += '<div class="col" data-col="' + p + '" style="height:' + colH + 'px"><div class="cin" style="grid-template-columns:repeat(' + g.grid + ',1fr);transform:translateY(' + (-(S.scroll[p] || 0)) + 'px)">' +
        ss.map(singers ? cardHtml : slotHtml).join('') + (singers ? addSingerHtml(p) : addHtml(p)) + '</div></div></div>';
    }
    return h + '</div>';
  }
  function slotHtml(s) {
    var m = mic(s.num), miss = m.status !== 'ok', id = 'slot:' + s.id;
    var line = '<div class="sline">' + diffWord(s) + (miss ? '' : lvl(m.num)) + '</div>' + (miss ? missNote(m.num) : '');
    return '<div class="slot' + (S.focus === id ? ' foc' : '') + (miss ? ' missing' : '') + liftCls(id) + (S.justAdded === s.id && !S.motion ? ' new' : '') + '" data-f="' + id + '" style="--mc:' + m.color + '">' +
      '<div class="mstrip"></div><div class="tag' + (miss ? ' missing' : '') + '">' + m.num + '</div>' +
      '<div class="sbody" style="gap:' + (miss ? 6 : 12) + 'px"><div class="sname"><span class="nm' + (s.name ? '' : ' anon') + '">' + esc(singerName(s)) + '</span>' + icon('down') + '</div>' + line + '</div>' +
      (S.lift ? '' : '<div class="more rm" data-click="del" title="Remove">' + icon('close') + '</div>') + dropBadge(id) + '</div>';
  }
  function addHtml(p) {
    var id = 'add:' + p, f = S.focus === id, t = 'Add a mic', sub = 'Pick it from the list; singing shows which one';
    if (!freeMics().length) return ''; // every mic is on a slot: no tile at all
    return '<div class="slot add' + (f ? ' foc' : '') + '" data-f="' + id + '"><div class="pl">' + icon('plus') + '</div><div class="at"><b>' + t + '</b><span>' + sub + '</span></div>' + dropBadge(id) + '</div>';
  }

  // Singers first
  function cardListening(s) { return S.focus === 'card:' + s.id && !S.lift && !S.preview && S.listen && S.listen.armed && (!s.num || S.changeMic === s.id); }
  function cardHtml(s) {
    var id = 'card:' + s.id, m = s.num ? mic(s.num) : null, miss = m && m.status !== 'ok', listening = cardListening(s);
    var tag = m ? '<div class="tag big' + (miss ? ' missing' : '') + '" style="--mc:' + m.color + '">' + m.num + '</div>' : '<div class="tag big nomic">?</div>';
    var line;
    if (S.changeMic === s.id) line = '<div class="claim on">' + (listening ? 'Sing into your new mic' : 'Change mic: listening…') + '</div>';
    else if (!m) line = '<div class="claim' + (listening ? ' on' : '') + '">' + (listening ? 'Listening — sing into your mic' : 'No mic yet — A › Claim a mic') + '</div>';
    else if (miss) line = missNote(m.num);
    else line = '<div class="sline">' + diffWord(s) + lvl(m.num) + '</div>';
    return '<div class="card' + (S.focus === id ? ' foc' : '') + (listening ? ' listen' : '') + liftCls(id) + (S.justAdded === s.id && !S.motion ? ' slot new' : '') + '" data-f="' + id + '" style="--mc:' + (m ? m.color : 'transparent') + '">' +
      tag + '<div class="cb"><div class="cn' + (s.name ? '' : ' anon') + '">' + esc(singerName(s)) + '</div>' + line + '</div>' + dropBadge(id) + '</div>';
  }
  function addSingerHtml(p) {
    var id = 'addp:' + p, f = S.focus === id;
    return '<div class="slot add' + (f ? ' foc' : '') + '" data-f="' + id + '"><div class="pl">' + icon('person') + '</div><div class="at"><b>' + 'Add a singer' + '</b><span>' + 'Pick a name, then they sing into their mic' + '</span></div>' + dropBadge(id) + '</div>';
  }

  // Key and preview are one control: Left/Right change the key, A plays or stops the preview in that key.
  function keyCtl(cls) {
    var last = S.lastKey[S.songId], pv = S.preview, f = S.focus === 'key';
    var note = (last != null && last !== S.key ? '<span class="kn last">Last time ' + signed(last) + '</span>' : '<span class="kn">Lower suits deeper voices</span>');
    return '<div class="kctl ' + (cls || '') + (f ? ' foc' : '') + '" data-f="key">' +
      '<div class="kl"><span class="kt">Key</span>' + note + '</div>' +
      '<div class="stepper"><span class="step' + (S.key <= -6 ? ' off' : '') + '" data-click="dec">' + icon('left') + '</span><span class="sv">' + keyText(S.key) + '</span>' +
      '<span class="step' + (S.key >= 6 ? ' off' : '') + '" data-click="inc">' + icon('right') + '</span></div></div>';
  }
  // Filled transport glyphs, optically centred (the play triangle sits 1.5 px right of centre).
  function tglyph(playing) {
    return '<span class="tg2">' + (playing ? '<svg viewBox="0 0 24 24" class="fill"><rect x="6" y="5" width="4.5" height="14" rx="1.4"/><rect x="13.5" y="5" width="4.5" height="14" rx="1.4"/></svg>'
      : '<svg viewBox="0 0 24 24" class="fill"><path d="M8.5 5.6v12.8c0 .9 1 1.4 1.7.9l9.4-6.4c.6-.4.6-1.4 0-1.8l-9.4-6.4c-.7-.5-1.7 0-1.7.9z"/></svg>') + '</span>';
  }
  // Preview is its own focus stop: A plays or stops it, in the key shown.
  function previewBtn(cls) {
    var pv = S.preview, f = S.focus === 'preview';
    return '<div class="pvb ' + (cls || '') + (f ? ' foc' : '') + (pv ? ' playing' : '') + '" data-f="preview">' + tglyph(!!pv) +
      '<span class="pvt"><b>' + (pv ? (cls === 'side' ? 'Stop' : 'Stop preview') : 'Preview') + '</b>' + (cls === 'side' ? '' : pv ? '<span class="pt" id="pvt"></span>' : '<span class="pt">' + (S.key ? 'Key ' + signed(S.key) : 'Original key') + '</span>') + '</span>' +
      (pv && cls !== 'side' ? '<span class="eq"><i></i><i></i><i></i><i></i></span>' : '') + '</div>';
  }
  function diffCtl(cls) {
    if (S.v.diff !== 'song') return '';
    return '<div class="kctl dctl ' + (cls || '') + (S.focus === 'sdiff' ? ' foc' : '') + '" data-f="sdiff"><div class="kl"><span class="kt">Difficulty</span><span class="kn">For everyone</span></div>' +
      '<div class="stepper"><span class="step' + (S.songDiff <= 0 ? ' off' : '') + '" data-click="ddec">' + icon('left') + '</span><span class="sv">' + DIFFS[S.songDiff] + '</span>' +
      '<span class="step' + (S.songDiff >= 2 ? ' off' : '') + '" data-click="dinc">' + icon('right') + '</span></div></div>';
  }
  function startBtn(cls) {
    var ok = canStart();
    return '<button class="start ' + (cls || '') + (S.focus === 'start' ? ' foc' : '') + (ok ? '' : ' dis') + '" data-f="start">' + (ok ? glyph('a') + 'Start' : 'Add a mic first') + '</button>';
  }
  function tagsHtml() {
    var sg = song();
    return (nParts() > 1 ? '<span class="tg">' + (nParts() === 2 ? 'Duet' : nParts() + ' parts') + '</span>' : '') + '<span class="tg">' + sg.year + '</span><span class="tg">' + sg.genre + '</span>';
  }
  function panelHtml(g) {
    var sg = song(), L = S.v.layout, pv = S.preview;
    if (L === 'card') { // the song, then how it will sound (preview, key, guide vocal), then Start
      var last = S.lastKey[S.songId], meta = [esc(sg.artist)].concat(nParts() > 1 ? [nParts() === 2 ? 'Duet' : nParts() + ' parts'] : []).concat([sg.len]).join(' · ');
      var row = function (id, label, sub, ctl, cls) { return '<div class="srow val' + (cls || '') + (S.focus === id ? ' foc' : '') + '" data-f="' + id + '"><div class="sl"><b>' + label + '</b>' + (sub ? '<span>' + sub + '</span>' : '') + '</div>' + ctl + '</div>'; };
      var stepper = function (val, lo, hi, dec, inc, w) { return '<div class="stepper"><span class="step' + (lo ? ' off' : '') + '" data-click="' + dec + '">' + icon('left') + '</span><span class="sv" style="min-width:' + w + 'px">' + val + '</span><span class="step' + (hi ? ' off' : '') + '" data-click="' + inc + '">' + icon('right') + '</span></div>'; };
      var pvRow = '<div class="srow pvrow' + (pv ? ' playing' : '') + (S.focus === 'preview' ? ' foc' : '') + '" data-f="preview">' + tglyph(!!pv) +
        '<div class="sl"><b>' + (pv ? 'Stop preview' : 'Preview') + '</b></div>' +
        (pv ? '<span class="eq"><i></i><i></i><i></i><i></i></span>' : '') + '</div>';
      var keyRow = row('key', 'Key', last != null && last !== S.key ? 'Last time ' + signed(last) : '', stepper(keyText(S.key), S.key <= -6, S.key >= 6, 'dec', 'inc', 150));
      // The design system's Slider, as in Settings: − track +, value at the top right.
      var guideRow = sg.vocals ? row('guide', 'Guide vocal', '<span class="gval">' + (S.guide ? S.guide + '%' : 'Off') + '</span>',
        '<div class="gslider"><span class="step" data-click="gdec">−</span><div class="track" data-click="gtrack"><div class="fill" style="width:' + S.guide + '%"></div><div class="knob" style="left:' + S.guide + '%"></div></div><span class="step" data-click="ginc">+</span></div>') : '';
      return '<div class="rcol"><div class="panel card3">' +
        '<div class="sid"><div class="cover" style="width:112px;height:112px;border-radius:16px"></div><div class="sidt"><div class="d">' + esc(sg.title) + '</div><span>' + meta + '</span></div></div>' +
        '<div class="rows">' + pvRow + keyRow + guideRow + '</div></div>' + startBtn('under') + '</div>';
    }
    if (L === 'header') // key control in the header row; Start sits at the end of the hint bar
      return '<div style="position:absolute;right:96px;top:56px;display:flex;gap:16px">' + diffCtl('top') + keyCtl('top') + previewBtn('top') + '</div>' + startBtn('corner');
    // footer: one bar under the parts
    return '<div class="panel bar" style="left:96px;top:836px;width:1728px;height:122px"><div class="cover" style="width:90px;height:90px;border-radius:16px"></div>' +
      '<div class="bt"><div class="d">' + esc(sg.title) + '</div><div class="tags">' + tagsHtml() + '</div></div>' + diffCtl('mid') + keyCtl('mid') + previewBtn('mid') + startBtn('inbar') + '</div>';
  }
  function scrollFocus() {
    if (S.mouse) return; // hover never scrolls (screen rule)
    var el = document.querySelector('[data-f="' + S.focus + '"]'); if (!el) return;
    var col = el.closest('.col'); if (!col) return;
    var p = +col.dataset.col, y = el.offsetTop, hgt = el.offsetHeight, view = col.clientHeight - 16, sc = S.scroll[p] || 0;
    if (y - sc < 8) sc = Math.max(0, y - 8); else if (y + hgt - sc > view) sc = y + hgt - view;
    if (sc !== (S.scroll[p] || 0)) { S.scroll[p] = sc; col.firstChild.style.transform = 'translateY(' + (-sc) + 'px)'; }
  }

  function hints() {
    var f = fid(), k = f[0], H = [];
    function h(g, t, act) { H.push('<span class="hint" data-hact="' + (act || '') + '">' + g + t + '</span>'); }
    if (S.screen !== 'ready') { $('hb').innerHTML = ''; return; }
    var D = S.dlg;
    if (D) {
      if (D.type === 'picker' && D.typing && S.device === 'pad') { h(glyph('a'), 'Type', 'a'); h(glyph('x'), 'Delete', 'x'); h(glyph('rt'), 'Space', 'rt'); h(glyph('lt'), D.digits ? 'ABC' : '123', 'lt'); h(glyph('lbrb'), 'Cursor'); h(glyph('b'), 'Close', 'b'); }
      else if (D.type === 'picker' && D.typing) { h(glyph('a'), 'Done', 'a'); h(glyph('b'), 'Cancel', 'b'); }
      else if (D.type === 'picker' && D.items[D.i].kind === 'diff') { h(glyph('lr'), 'Difficulty'); h(glyph('b'), 'Close', 'b'); }
      else if (D.type === 'miccheck') h(glyph('b'), 'Close', 'b');
      else { h(glyph('a'), 'Select', 'a'); h(glyph('b'), 'Cancel', 'b'); }
      $('hb').innerHTML = H.join(''); return;
    }
    if (S.lift) { h('<span class="gl' + (S.device === 'pad' ? '' : ' kb') + '">' + (S.device === 'pad' ? '✛' : '↑↓←→') + '</span>', 'Move'); h(glyph('x'), 'Place', 'x'); h(glyph('b'), 'Put back', 'b'); $('hb').innerHTML = H.join(''); return; }
    if (k === 'slot') { h(glyph('a'), S.v.diff === 'song' ? 'Singer' : 'Singer and difficulty', 'a'); h(glyph('x'), S.v.xmode === 'lift' ? 'Pick up' : (nParts() === 1 ? 'Remove mic' : 'Move or remove'), 'x'); h(glyph('y'), 'Remove', 'y'); }
    else if (k === 'add') h(glyph('a'), 'Choose a mic', 'a');
    else if (k === 'card') { h(glyph('a'), 'Singer and difficulty', 'a'); h(glyph('x'), S.v.xmode === 'lift' ? 'Pick up' : 'Mic, part or remove', 'x'); h(glyph('y'), 'Remove', 'y'); }
    else if (k === 'addp') h(glyph('a'), 'Add a singer', 'a');
    else if (k === 'sdiff') h(glyph('lr'), 'Difficulty for everyone');
    else if (k === 'key') h(glyph('lr'), 'Key');
    else if (k === 'guide') h(glyph('lr'), 'Guide vocal');
    else if (k === 'preview') h(glyph('a'), S.preview ? 'Stop preview' : 'Preview in this key', 'a');
    else if (k === 'start') { if (canStart()) h(glyph('a'), 'Start', 'a'); }
    h(glyph('b'), 'Back', 'b'); // no Mic check for now (decision bd-snq)
    $('hb').innerHTML = H.join('');
  }

  // ---------- Dialogs
  function openPicker(slot, newPart) {
    var items = [];
    if (slot && S.v.diff === 'each') items.push({ kind: 'diff' });
    if (slot && S.v.map === 'singers') items.push({ kind: 'claim' });
    items.push({ kind: 'head', text: 'Names' });
    S.names.forEach(function (n) { items.push({ kind: 'name', name: n }); });
    items.push({ kind: 'type' });
    if (slot && slot.num) items.push({ kind: 'none' });
    if (slot && S.v.xmode === 'lift') items.push({ kind: 'remove' });
    var cur = slot ? (slot.name || 'none') : null;
    var i = items.map(function (it) { return it.kind === 'name' ? it.name : it.kind; }).indexOf(cur);
    if (i < 0) i = items.map(function (it) { return it.kind; }).indexOf('name');
    S.dlg = { type: 'picker', id: slot ? slot.id : null, newPart: newPart, items: items, i: i, typing: false, text: '', cur: 0, kx: 0, ky: 0, digits: false };
    stopPreview();
  }
  function openMenu(slot) {
    var items = [];
    if (S.v.map === 'singers') items.push({ label: slot.num ? 'Change mic (sing into it)' : 'Claim a mic (sing into it)', change: true });
    for (var p = 0; p < nParts(); p++) if (p !== slot.part) items.push({ label: 'Move to ' + partLabel(p), part: p });
    items.push({ label: S.v.map === 'singers' ? 'Remove singer' : 'Remove mic', remove: true });
    S.dlg = { type: 'menu', id: slot.id, items: items, i: 0 };
  }
  function openList(part) {
    var items = freeMics().map(function (m) { return { mic: m }; });
    S.dlg = { type: 'list', part: part, items: items, i: 0 };
    stopPreview();
  }

  // On-screen keyboard, as in search: 9 columns, letters and digits layers, X Delete, LT layer, RT Space.
  function grid(digits) {
    function chars(r) { return r.split('').map(function (c) { return { id: c, label: c, ch: c }; }); }
    function wide(id, label, span, extra) { var k = Object.assign({ id: id, label: label, span: span }, extra), o = []; for (var i = 0; i < span; i++) o.push(k); return o; }
    var G = (digits ? ['123456789', "0'&-.,!?:"] : ['ABCDEFGHI', 'JKLMNOPQR', "STUVWXYZ'"]).map(chars);
    G.push(wide('layer', digits ? 'ABC' : '123', 2, { glyph: 'LT' }).concat(wide('space', 'Space', 3, { ch: ' ', glyph: 'RT' }), wide('del', 'Delete', 2, { glyph: 'X' }), wide('done', 'Done', 2)));
    return G;
  }
  function oskHtml(D) {
    var G = grid(D.digits), last = G.length - 1, html = '';
    G.forEach(function (row, y) {
      var seen = {};
      row.forEach(function (k, x) {
        if (seen[k.id]) return; seen[k.id] = 1;
        var foc = y === D.ky && row[D.kx] && row[D.kx].id === k.id;
        html += '<div class="key' + (k.span ? ' wide' : '') + (foc ? ' foc' : '') + '" data-key="' + y + ':' + x + '" style="' + (k.span ? 'grid-column:span ' + k.span + ';' : '') + (D.digits && y === last ? 'grid-row:4;' : '') + '">' +
          (k.glyph ? '<span class="gl">' + k.glyph + '</span>' : '') + esc(k.label) + '</div>';
      });
    });
    return '<div class="kb">' + html + '</div>';
  }
  function fieldHtml(D) {
    var t = D.text, c = D.cur;
    return '<div class="field">' + esc(t.slice(0, c)) + '<span class="cur"></span>' + (t ? esc(t.slice(c)) : '<span class="ph2">Type a name</span>') + '<span class="cnt">' + t.length + ' / 24</span></div>';
  }
  // Names are capitalised as typed: each word starts upper case, the rest is lower case.
  function typeChar(D, ch) {
    if (D.text.length >= 24) return;
    var prev = D.text[D.cur - 1];
    if (/[A-Za-z]/.test(ch)) ch = (!prev || prev === ' ' || prev === '-') ? ch.toUpperCase() : ch.toLowerCase();
    D.text = D.text.slice(0, D.cur) + ch + D.text.slice(D.cur); D.cur++;
  }
  function snapLeft(row, x) { while (row[x - 1] && row[x - 1].id === row[x].id) x--; return x; }
  function oskAct(a) {
    var D = S.dlg, G = grid(D.digits), last = G.length - 1;
    if (a === 'left' || a === 'right') {
      var row = G[D.ky], x = D.kx, d = a === 'left' ? -1 : 1;
      while (row[x + d] && row[x + d].id === row[x].id) x += d;
      if (row[x + d]) D.kx = snapLeft(row, x + d);
    } else if (a === 'up' || a === 'down') {
      var ny = D.ky + (a === 'up' ? -1 : 1);
      if (ny >= 0 && ny <= last) { D.ky = ny; D.kx = snapLeft(G[ny], Math.min(D.kx, G[ny].length - 1)); }
    } else if (a === 'x') { if (D.cur > 0) { D.text = D.text.slice(0, D.cur - 1) + D.text.slice(D.cur); D.cur--; } }
    else if (a === 'rt') typeChar(D, ' ');
    else if (a === 'lt') toggleLayer(D);
    else if (a === 'lb') D.cur = Math.max(0, D.cur - 1);
    else if (a === 'rb') D.cur = Math.min(D.text.length, D.cur + 1);
    else if (a === 'b') D.typing = false;
    else if (a === 'a') {
      var k = G[D.ky][D.kx];
      if (k.id === 'layer') toggleLayer(D);
      else if (k.id === 'del') return oskAct('x');
      else if (k.id === 'done') { confirmTyped(); return; }
      else typeChar(D, k.ch);
    }
    render();
  }
  function toggleLayer(D) {
    var onBottom = D.ky === grid(D.digits).length - 1;
    D.digits = !D.digits;
    var G = grid(D.digits);
    D.ky = onBottom ? G.length - 1 : Math.min(D.ky, G.length - 2);
    D.kx = snapLeft(G[D.ky], Math.min(D.kx, G[D.ky].length - 1));
  }
  function confirmTyped() {
    var D = S.dlg, t = D.text.trim();
    if (!t) return;
    if (S.names.indexOf(t) < 0) S.names.unshift(t);
    pickName(t);
  }

  function renderDlg() {
    var D = S.dlg, h = '';
    $('dlg').classList.toggle('on', !!D);
    $('box').className = 'box';
    if (!D) return;
    if (D.type === 'picker') {
      var s = D.id ? slotById(D.id) : null, m = s && s.num ? mic(s.num) : null;
      var title = D.newPart != null ? 'Who’s joining ' + partLabel(D.newPart) + '?' : (m ? (D.afterAdd ? 'Mic ' + m.num + ' added. Who’s singing?' : 'Who’s singing on Mic ' + m.num + '?') : 'Who’s singing?');
      h = '<h2 class="d">' + (m ? '<span class="tag" style="--mc:' + m.color + '">' + m.num + '</span>' : '') + title + '</h2>';
      if (D.typing) {
        h = '<h2 class="d">' + (m ? '<span class="tag" style="--mc:' + m.color + '">' + m.num + '</span>' : '') + 'Type a name' + '</h2>';
        h += fieldHtml(D);
        if (S.device === 'pad') { $('box').className = 'box osk'; h += oskHtml(D); }
        else h += '<div class="osk">Type on your keyboard. Enter confirms, Esc goes back to the list.</div>';
      } else {
        h += '<div id="ilist">';
        D.items.forEach(function (it, idx) {
          var f = idx === D.i ? ' foc' : '';
          if (it.kind === 'head') { h += '<div class="grh">' + it.text + '</div>'; return; }
          if (it.kind === 'diff') { h += '<div class="li' + f + '" data-li="' + idx + '">Difficulty<span class="seg">' + DIFFS.map(function (d, j) { return '<span class="sopt' + (j === s.diff ? ' on' : '') + '" data-seg="' + j + '">' + d + '</span>'; }).join('') + '</span></div>'; return; }
          if (it.kind === 'name') {
            var other = S.slots.filter(function (x) { return x.name === it.name && x.id !== D.id; })[0];
            var where = other ? (other.num ? 'on <span class="tag sm" style="--mc:' + mic(other.num).color + '">' + other.num + '</span>' : partLabel(other.part)) : '';
            h += '<div class="li' + f + '" data-li="' + idx + '">' + esc(it.name) + '<span class="r">' + where + (s && s.name === it.name ? icon('check') : '') + '</span></div>'; return;
          }
          if (it.kind === 'claim') { h += '<div class="li' + f + '" data-li="' + idx + '">' + icon('mic') + (s.num ? 'Change mic' : 'Claim a mic') + ' <span style="color:var(--ink-muted);font-weight:700">· sing into it</span></div>'; return; }
          if (it.kind === 'type') { h += '<div class="li' + f + '" data-li="' + idx + '">' + icon('keyb') + 'Type a name</div>'; return; }
          if (it.kind === 'remove') { h += '<div class="li' + f + '" data-li="' + idx + '" style="color:var(--danger)">' + (S.v.map === 'singers' ? 'Remove singer from this song' : 'Remove Mic ' + s.num + ' from this song') + '</div>'; return; }
          if (it.kind === 'none') h += '<div class="li' + f + '" data-li="' + idx + '">Guest <span style="color:var(--ink-muted);font-weight:700">· no name</span><span class="r">' + (s.name ? '' : icon('check')) + '</span></div>';
        });
        h += '</div>';
      }
    } else if (D.type === 'menu') {
      var ms = slotById(D.id), mm = ms.num ? mic(ms.num) : null;
      h = '<h2 class="d">' + (mm ? '<span class="tag" style="--mc:' + mm.color + '">' + mm.num + '</span>' : '') + esc(S.v.map === 'singers' ? singerName(ms) : 'Mic ' + ms.num) + '</h2>' +
        D.items.map(function (it, idx) { return '<div class="li' + (idx === D.i ? ' foc' : '') + '" data-li="' + idx + '">' + it.label + '</div>'; }).join('');
    } else if (D.type === 'list') {
      h = '<h2 class="d">Add a mic' + (nParts() > 1 ? ' to ' + partLabel(D.part) : '') + '</h2>' + (D.items.some(function (it) { return it.mic && it.mic.status === 'ok'; }) ? '<div class="hear"><span class="pl">' + icon('mic') + '</span>Sing into your mic: its row lights up. Then pick it.</div>' : '') + '<div id="ilist">' + D.items.map(function (it, idx) {
        var f = idx === D.i ? ' foc' : '';
        var mi = it.mic, miss = mi.status !== 'ok';
        return '<div class="li' + f + (miss ? ' dim' : '') + (S.heardSet[mi.num] ? ' voiced' : '') + '" data-li="' + idx + '"><span class="tag sm' + (miss ? ' missing' : '') + '" style="--mc:' + mi.color + '">' + mi.num + '</span>Mic ' + mi.num +
          '<span class="r" style="flex:1;justify-content:flex-end">' + (S.heardSet[mi.num] ? '<span class="sing">' + icon('mic') + 'Singing</span>' : (miss ? 'Not connected' : esc(mi.input))) + '</span>' + (miss ? '' : '<div class="lvl" style="--mc:' + mi.color + ';max-width:120px"><b data-lvl="' + mi.num + '"></b></div>') + '</div>';
      }).join('') + '</div>';
    } else if (D.type === 'miccheck') {
      h = '<h2 class="d">Mic check</h2><p style="font-size:24px;color:var(--ink-soft);margin:0">Stand-in. The overlay is specced in bd-p4.2. Close returns exactly here.</p>';
    }
    $('box').innerHTML = h;
    var fe = $('box').querySelector('.li.foc'), il = $('ilist');
    if (fe && il) { if (fe.offsetTop - il.scrollTop > il.clientHeight - 90) il.scrollTop = fe.offsetTop - il.clientHeight + 90; else if (fe.offsetTop - il.scrollTop < 0) il.scrollTop = fe.offsetTop - 10; }
  }

  // ---------- Stand-in screens
  function renderAlt() {
    $('main').style.display = 'none'; $('dlg').classList.remove('on'); $('hb').innerHTML = '';
    var a = $('alt'); a.style.display = 'block';
    if (S.screen === 'library') {
      a.innerHTML = '<h2 class="d">Library (stand-in)</h2><div>' + esc(song().title) + ' is focused. Press ' + (S.device === 'pad' ? 'A' : 'Enter') + ' to open Get Ready again: it opens with the last setup you left.</div>' +
        '<div style="margin-top:16px;color:var(--ink-muted)">The key is remembered only when you press Start, so trying keys and backing out doesn’t change it.</div>';
    } else {
      var r = S.lastResult;
      a.innerHTML = '<h2 class="d">Sing (stand-in)</h2><div>Get Ready hands Sing this setup:</div><table>' +
        (r.slots.length ? r.slots.map(function (s) {
          return '<tr><td>' + (s.num ? '<span class="tag sm" style="display:inline-flex;--mc:' + mic(s.num).color + '">' + s.num + '</span>' : '—') + '</td><td>' + esc(singerName(s)) + '</td><td>' + partLabel(s.part) + '</td><td>' + DIFFS[s.diff] + '</td><td>' + (!s.num ? 'No mic: not scored' : connected(s.num) ? '' : 'Not scored') + '</td></tr>';
        }).join('') : '<tr><td>No mics: dim lanes, no score cards, nobody scored.</td></tr>') +
        '</table><div>Key ' + keyText(r.key) + ' (saved for this song) · Video from Settings</div>' +
        '<div style="margin-top:28px" class="row">' + glyph('a') + ' Sing again (Results) &nbsp;&nbsp; ' + glyph('b') + ' Back to library</div>';
    }
  }

  // ---------- Actions
  function toast(t, kind) {
    var el = $('toast'); el.textContent = t; el.className = 'on' + (kind ? ' ' + kind : '');
    clearTimeout(toast.t); toast.t = setTimeout(function () { el.className = ''; }, 3600);
  }
  function setFocus(id) {
    if (id === S.focus) return;
    S.focus = id;
    if (S.changeMic && id !== 'card:' + S.changeMic) S.changeMic = null;
    var k = id.split(':')[0];
    S.listen = null;
  }
  function move(dir) {
    var cur = document.querySelector('#main [data-f="' + S.focus + '"]'); if (!cur) return;
    var a = cur.getBoundingClientRect(), best = null, bs = 1e9;
    // Up/Down stay inside a part's column; Down from its last item goes to Start, Up from its first goes nowhere.
    var ccol = cur.closest('.col'), vert = dir === 'up' || dir === 'down';
    document.querySelectorAll('#main [data-f]').forEach(function (el) {
      if (el === cur) return;
      if (ccol && vert && el.closest('.col') !== ccol) return;
      var b = el.getBoundingClientRect(), d, off;
      if (dir === 'right') { if (b.left < a.right - 4) return; d = b.left - a.right; off = Math.max(0, Math.max(a.top, b.top) - Math.min(a.bottom, b.bottom)); }
      else if (dir === 'left') { if (b.right > a.left + 4) return; d = a.left - b.right; off = Math.max(0, Math.max(a.top, b.top) - Math.min(a.bottom, b.bottom)); }
      else if (dir === 'down') { if (b.top < a.bottom - 4) return; d = b.top - a.bottom; off = Math.max(0, Math.max(a.left, b.left) - Math.min(a.right, b.right)); }
      else { if (b.bottom > a.top + 4) return; d = a.top - b.bottom; off = Math.max(0, Math.max(a.left, b.left) - Math.min(a.right, b.right)); }
      var sc = Math.max(0, d) + off * 3;
      if (sc < bs) { bs = sc; best = el; }
    });
    if (!best && ccol && dir === 'down' && document.querySelector('#main [data-f="start"]')) best = document.querySelector('#main [data-f="start"]');
    if (best) { setFocus(best.dataset.f); render(); }
  }
  function changeGuide(d) { var v = Math.max(0, Math.min(100, S.guide + d)); if (v === S.guide) return; S.guide = v; if (S.preview) S.preview.reguide = Date.now(); render(); }
  function changeKey(d) { var v = Math.max(-6, Math.min(6, S.key + d)); if (v === S.key) return; S.key = v; if (S.preview) S.preview.retuned = Date.now(); render(); }
  function pickUp(kind, id) {
    S.lift = { kind: kind, id: id, orig: S.slots.map(function (x) { var c = {}; for (var k in x) c[k] = x[k]; return c; }) };
    // keep the same objects in the live list; orig holds copies to restore on B
    stopPreview(); render();
  }
  function addSlot(num, part) {
    var s = { id: 's' + (S.nextId++), num: num, name: null, diff: S.defaultDiff, part: part };
    S.slots.push(s);
    saveSetup(); S.justAdded = s.id; setFocus('slot:' + s.id);
  }
  function removeSlot(id) {
    var s = slotById(id), col = S.slots.filter(function (x) { return x.part === s.part; }), i = col.indexOf(s), singers = S.v.map === 'singers';
    S.slots.splice(S.slots.indexOf(s), 1); saveSetup();
    var next = col[i + 1] || col[i - 1] || null;
    setFocus(next ? (singers ? 'card:' : 'slot:') + next.id : (singers ? 'addp:' : 'add:') + s.part);
  }
  function stopPreview() { S.preview = null; }
  function start() {
    if (!canStart()) return;
    stopPreview();
    S.lastKey[S.songId] = S.key;
    if (S.v.diff === 'song') S.slots.forEach(function (x) { x.diff = S.songDiff; });
    S.lastResult = { slots: S.slots.map(function (s) { return { num: s.num, name: s.name, diff: s.diff, part: s.part }; }), key: S.key };
    S.screen = 'sing'; render();
  }
  function goBack() { stopPreview(); S.screen = 'library'; render(); }

  function act(a) {
    if (S.screen === 'library') { if (a === 'a') { enter(); render(); } return; }
    if (S.screen === 'sing') { if (a === 'a') { enter(true); render(); } else if (a === 'b') { S.screen = 'library'; render(); } return; }
    if (S.dlg) return dlgAct(a);
    var f = fid(), k = f[0], id = f[1];
    if (S.lift) {
      var L = S.lift, ls = slotById(L.id);
      if (a === 'b') { S.slots = L.orig; S.lift = null; DR = null; document.body.classList.remove('dragging'); render(); return; }
      if (a === 'x') { S.lift = null; saveSetup(); toast(singerName(ls) + (ls.num ? ' (Mic ' + ls.num + ')' : '') + ' placed in ' + partLabel(ls.part) + '.'); render(); return; }
      if (['up', 'down', 'left', 'right'].indexOf(a) >= 0) liftMove(a);
      return;
    }
    if (a === 'menu') return; // Menu does nothing on Get Ready: Mic check is out for now (bd-snq)
    if (a === 'b') { if (S.changeMic) { S.changeMic = null; render(); return; } goBack(); return; }
    if (a === 'up' || a === 'down') { move(a); return; }
    if (a === 'left' || a === 'right') {
      var dd = a === 'left' ? -1 : 1;
      if (k === 'key') { changeKey(dd); return; }
      if (k === 'guide') { changeGuide(dd * 10); return; }
      if (k === 'sdiff') { S.songDiff = Math.max(0, Math.min(2, S.songDiff + dd)); render(); return; }
      move(a); return;
    }
    if (a === 'a') {
      if (k === 'slot' || k === 'card') { openPicker(slotById(id)); render(); }
      else if (k === 'add') { openList(+id); render(); }
      else if (k === 'addp') { openPicker(null, +id); render(); }
      else if (k === 'preview') { S.preview = S.preview ? null : { start: Date.now() }; render(); }
      else if (k === 'start') start();
      return;
    }
    if (a === 'y' || a === 'del') {
      if (k !== 'slot' && k !== 'card') return;
      var rs = slotById(id); removeSlot(id); render();
      toast((rs.num ? 'Mic ' + rs.num : singerName(rs)) + (rs.num && rs.name ? ' (' + rs.name + ')' : '') + ' removed from this song.'); return;
    }
    if (a === 'x') {
      if (k === 'slot') {
        if (S.v.xmode === 'lift') { pickUp('slot', id); }
        else if (nParts() === 1) { removeSlot(id); render(); }
        else { openMenu(slotById(id)); render(); }
      } else if (k === 'card') {
        if (S.v.xmode === 'lift') { pickUp('card', id); }
        else { openMenu(slotById(id)); render(); }
      }
    }
  }
  function dlgAct(a) {
    var D = S.dlg;
    if (D.type === 'miccheck') { if (a === 'b' || a === 'menu' || a === 'a') { S.dlg = null; render(); } return; }
    if (D.type === 'picker' && D.typing) { if (S.device === 'pad') oskAct(a); return; }
    if (a === 'b') { S.dlg = null; render(); return; }
    if (a === 'up' || a === 'down') {
      var j = D.i, d = a === 'up' ? -1 : 1;
      do { j += d; } while (D.items[j] && D.items[j].kind === 'head');
      if (D.items[j]) D.i = j;
      render(); return;
    }
    var it = D.items[D.i];
    if (D.type === 'picker') {
      var s = D.id ? slotById(D.id) : null;
      if (it.kind === 'diff' && (a === 'left' || a === 'right')) { s.diff = Math.max(0, Math.min(2, s.diff + (a === 'left' ? -1 : 1))); saveSetup(); render(); return; }
      if (a !== 'a') return;
      if (it.kind === 'diff') { s.diff = (s.diff + 1) % 3; saveSetup(); render(); return; }
      if (it.kind === 'name') pickName(it.name);
      else if (it.kind === 'none') { s.name = null; finishPick(); }
      else if (it.kind === 'claim') { S.dlg = null; setFocus('card:' + s.id); S.changeMic = s.id; S.listen = { since: Date.now(), armed: false }; toast('Listening: ' + singerName(s) + ', sing into the mic you want. B cancels.', 'rev'); render(); }
      else if (it.kind === 'remove') { S.dlg = null; removeSlot(s.id); render(); }
      else if (it.kind === 'type') { D.typing = true; D.text = ''; D.cur = 0; D.kx = 0; D.ky = 0; D.digits = false; render(); }
      return;
    }
    if (a !== 'a') return;
    if (D.type === 'menu') {
      var sl = slotById(D.id), pre = S.v.map === 'singers' ? 'card:' : 'slot:'; S.dlg = null;
      if (it.remove) removeSlot(D.id);
      else if (it.change) { setFocus(pre + sl.id); S.changeMic = sl.id; S.listen = { since: Date.now(), armed: false }; toast('Listening: ' + singerName(sl) + ', sing into the mic you want. B cancels.', 'rev'); }
      else { sl.part = it.part; saveSetup(); setFocus(pre + D.id); }
      render(); return;
    }
    if (D.type === 'list') {
      S.dlg = null;
      addSlot(it.mic.num, D.part); openPicker(slotById(S.justAdded)); S.dlg.afterAdd = true; var its = S.dlg.items, fi = -1; its.forEach(function (x, j) { if (fi < 0 && x.kind === 'name' && !S.slots.some(function (o) { return o.name === x.name; })) fi = j; }); S.dlg.i = fi >= 0 ? fi : its.map(function (x) { return x.kind; }).indexOf('type'); render();
    }
  }
  function pickName(name) {
    var D = S.dlg, s = D.id ? slotById(D.id) : null;
    var other = S.slots.filter(function (x) { return x.name === name && x !== s; })[0];
    var i = S.names.indexOf(name); if (i >= 0) S.names.splice(i, 1); S.names.unshift(name);
    if (!s) { // Singers first: a new singer joins a part, without a mic yet
      S.dlg = null;
      if (other) { other.part = D.newPart; setFocus('card:' + other.id); toast(name + ' is already singing; moved to ' + partLabel(D.newPart) + '.'); saveSetup(); render(); return; }
      var ns = { id: 's' + (S.nextId++), num: null, name: name, diff: S.defaultDiff, part: D.newPart };
      S.slots.push(ns); S.justAdded = ns.id; setFocus('card:' + ns.id); saveSetup(); render();
      toast(name + ' joined ' + partLabel(D.newPart) + '. Now ' + name + ' sings into their mic.', 'rev'); return;
    }
    if (other) {
      if (S.v.map === 'singers') { // the person is on another card: they take this card's mic and part
        var on = other.num; other.num = s.num; other.part = s.part; S.slots.splice(S.slots.indexOf(s), 1);
        if (on && !slotOfMic(on)) { /* their old mic is free now */ }
        S.dlg = null; setFocus('card:' + other.id); toast(name + ' now sings on ' + (other.num ? 'Mic ' + other.num : 'this card') + (on ? '; Mic ' + on + ' is free.' : '.')); saveSetup(); render(); return;
      }
      other.name = null; toast(name + ' moved from Mic ' + other.num + ' to Mic ' + s.num + '. Mic ' + other.num + ' is now a guest.');
    }
    s.name = name; finishPick();
  }
  function finishPick() { saveSetup(); S.dlg = null; render(); }

  // ---------- Sing into a mic (simulated voice)
  function singIn(taken) {
    if (S.dlg && S.dlg.type === 'list') {
      var lf = freeMics().filter(function (m) { return m.status === 'ok'; });
      if (taken === true) { toast('Mics already on a slot are ignored here, so nobody is pulled out of another part.', 'rev'); return; }
      if (!lf.length) { toast('No connected mic is free.', 'rev'); return; }
      var hs = taken === 'loud' ? lf : [lf[0]];
      hs.forEach(function (m) { S.heardSet[m.num] = true; }); render();
      setTimeout(function () { hs.forEach(function (m) { delete S.heardSet[m.num]; }); render(); }, 2600);
      toast(hs.length > 1 ? 'Loud room: ' + hs.length + ' mics light up at once. Nothing is added, and focus stays where you put it.' : 'Mic ' + hs[0].num + ' lights up. Nothing is added until you pick it.', 'rev'); return;
    }
    if (S.screen !== 'ready' || S.dlg || S.lift) { toast('Nothing listens here right now.', 'rev'); return; }
    if (S.preview) { toast('Listening pauses while the preview plays.', 'rev'); return; }
    var f = fid(), k = f[0], free = freeMics().filter(function (m) { return m.status === 'ok'; });
    if (S.v.map === 'singers') {
      var s = k === 'card' ? slotById(f[1]) : null;
      if (!s || S.changeMic !== s.id || !(S.listen && S.listen.armed)) { toast('Press A on a singer and choose “Claim a mic” or “Change mic” first, then sing.', 'rev'); return; }
      if (taken) {
        var o = S.slots.filter(function (x) { return x.num && x !== s; })[0]; if (!o) { toast('No other singer has a mic.', 'rev'); return; }
        var n = s.num; s.num = o.num; o.num = n; S.changeMic = null; saveSetup(); render();
        toast(singerName(s) + ' sang into Mic ' + s.num + ' and took it. ' + singerName(o) + ' now has ' + (o.num ? 'Mic ' + o.num : 'no mic') + '.'); return;
      }
      if (!free.length) { toast('No connected mic is free.', 'rev'); return; }
      s.num = free[0].num; S.changeMic = null; saveSetup(); render();
      toast(singerName(s) + ' sang into Mic ' + s.num + ' and claimed it.'); return;
    }
    if (taken) { toast('Mics already on a slot are ignored here, so nobody is pulled out of another part.', 'rev'); return; }
    if (k !== 'add' || !(S.listen && S.listen.armed)) { toast('Nothing listens here. Press A on “+ Add a mic” first: the list that opens listens.', 'rev'); return; }
    if (!free.length) { toast('No connected mic is free.', 'rev'); return; }
    addSlot(free[0].num, +f[1]); render();
    toast('Mic ' + free[0].num + ' heard a voice and joined ' + partLabel(+f[1]) + '. Focus moved to it, so A picks the singer.');
  }

  // ---------- Input
  var PADKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', x: 'x', X: 'x', m: 'menu', M: 'menu', '[': 'lt', ']': 'rt', q: 'lb', Q: 'lb', e: 'rb', E: 'rb', y: 'y', Y: 'y' };
  var KBKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', Backspace: 'b', f: 'x', F: 'x', m: 'menu', M: 'menu', Delete: 'del' };
  document.addEventListener('keydown', function (e) {
    var D = S.dlg;
    if (D && D.type === 'picker' && D.typing && !S.emulate) { // a real keyboard types into the field
      e.preventDefault();
      if (e.key === 'Enter') confirmTyped();
      else if (e.key === 'Escape') { D.typing = false; render(); }
      else if (e.key === 'Backspace') { if (D.cur > 0) { D.text = D.text.slice(0, D.cur - 1) + D.text.slice(D.cur); D.cur--; } render(); }
      else if (e.key === 'ArrowLeft') { D.cur = Math.max(0, D.cur - 1); render(); }
      else if (e.key === 'ArrowRight') { D.cur = Math.min(D.text.length, D.cur + 1); render(); }
      else if (e.key.length === 1) { typeChar(D, e.key); render(); }
      return;
    }
    var a = (S.emulate ? PADKEYS : KBKEYS)[e.key];
    if (!a) return;
    e.preventDefault();
    if (e.repeat) return;
    S.mouse = false;
    act(a);
  });
  // Mouse: drag a slot to move it (live, like the arrows), drop to place; Esc puts it back.
  var DR = null, swallowClick = false;
  $('s').addEventListener('mousedown', function (e) {
    if (e.button !== 0 || S.dlg || S.screen !== 'ready' || S.lift || e.target.closest('[data-click]')) return;
    var el = e.target.closest('#main [data-f]'); if (!el) return;
    var f = el.dataset.f.split(':'); if (f[0] !== 'slot' && f[0] !== 'card') return;
    DR = { kind: f[0], id: f[1], x: e.clientX, y: e.clientY, on: false };
  });
  document.addEventListener('mousemove', function (e) {
    if (!DR) return;
    if (!DR.on) {
      if (Math.abs(e.clientX - DR.x) + Math.abs(e.clientY - DR.y) < 8) return;
      DR.on = true; S.mouse = true; setFocus(DR.kind + ':' + DR.id); pickUp(DR.kind, DR.id); document.body.classList.add('dragging');
    }
    if (!S.lift) { DR = null; document.body.classList.remove('dragging'); return; }
    var s = slotById(DR.id), best = null, bd = 1e9;
    document.querySelectorAll('#main .col[data-col]').forEach(function (c) {
      var r = c.getBoundingClientRect(), d = e.clientX < r.left ? r.left - e.clientX : (e.clientX > r.right ? e.clientX - r.right : 0);
      if (d < bd) { bd = d; best = c; }
    });
    if (!best) return;
    var part = +best.dataset.col, idx = 0;
    best.querySelectorAll('[data-f^="slot:"],[data-f^="card:"]').forEach(function (o) {
      if (o.dataset.f.split(':')[1] === DR.id) return;
      var r = o.getBoundingClientRect(), cy = r.top + r.height / 2;
      if (cy < e.clientY - r.height / 2 || (Math.abs(cy - e.clientY) <= r.height / 2 && (geom().grid > 1 ? r.left + r.width / 2 < e.clientX : cy < e.clientY))) idx++;
    });
    if (s.part !== part || S.slots.filter(function (x) { return x.part === part; }).indexOf(s) !== idx) { placeAt(s, part, idx); render(); }
  });
  document.addEventListener('mouseup', function () {
    if (!DR) return;
    var was = DR; DR = null; document.body.classList.remove('dragging');
    if (!was.on || !S.lift) return;
    swallowClick = true; act('x'); // drop = place
  });
  $('s').addEventListener('mousemove', function (e) {
    if (S.dlg || S.screen !== 'ready' || S.lift) return; // a lifted slot moves only with the arrows
    var el = e.target.closest('#main [data-f]'), changed = !S.mouse;
    S.mouse = true;
    if (el && el.dataset.f !== S.focus) { setFocus(el.dataset.f); changed = true; }
    if (changed) render();
  });
  $('s').addEventListener('click', function (e) {
    if (swallowClick) { swallowClick = false; return; }
    S.mouse = true;
    var t;
    if ((t = e.target.closest('[data-hact]')) && t.dataset.hact) { act(t.dataset.hact); return; }
    if (S.dlg) {
      var D = S.dlg;
      if ((t = e.target.closest('[data-key]'))) { var p = t.dataset.key.split(':'); D.ky = +p[0]; D.kx = +p[1]; oskAct('a'); return; }
      if ((t = e.target.closest('[data-seg]'))) { slotById(D.id).diff = +t.dataset.seg; saveSetup(); render(); return; }
      if ((t = e.target.closest('[data-li]'))) { D.i = +t.dataset.li; dlgAct('a'); return; }
      if (e.target.id === 'dlg') { S.dlg = null; render(); }
      return;
    }
    if (S.screen !== 'ready') { act('a'); return; }
    if ((t = e.target.closest('[data-click]')) && t.dataset.click === 'back') { goBack(); return; }
    var el = e.target.closest('#main [data-f]'); if (!el) return;
    setFocus(el.dataset.f);
    if (S.lift) return; // a slot lifted with X is placed with X; the mouse drags instead
    var c = e.target.closest('[data-click]'), k = el.dataset.f.split(':')[0];
    if (c && c.dataset.click === 'dec') { changeKey(-1); return; }
    if (c && c.dataset.click === 'inc') { changeKey(1); return; }
    if (c && c.dataset.click === 'gdec') { changeGuide(-10); return; }
    if (c && c.dataset.click === 'ginc') { changeGuide(10); return; }
    if (c && c.dataset.click === 'gtrack') { var tr = c.getBoundingClientRect(); changeGuide(Math.round(Math.max(0, Math.min(1, (e.clientX - tr.left) / tr.width)) * 10) * 10 - S.guide); return; }
    if (k === 'guide') { render(); return; }
    if (c && c.dataset.click === 'x') { act('x'); return; }
    if (c && c.dataset.click === 'del') { act('del'); return; }
    if (c && c.dataset.click === 'ddec') { S.songDiff = Math.max(0, S.songDiff - 1); render(); return; }
    if (c && c.dataset.click === 'dinc') { S.songDiff = Math.min(2, S.songDiff + 1); render(); return; }
    if (k === 'sdiff') { render(); return; }
    if (k === 'key') { render(); return; }
    act('a');
  });
  $('s').addEventListener('contextmenu', function (e) { e.preventDefault(); S.mouse = true; act('b'); });

  // ---------- Live levels, listening, preview timer
  setInterval(function () {
    var t = Date.now() / 1000;
    document.querySelectorAll('[data-lvl]').forEach(function (b) {
      var n = +b.dataset.lvl, base = (Math.sin(t * (1.1 + n * 0.41)) + 1) / 2, v = Math.max(0, Math.min(1, base * base * base * 0.7 + Math.random() * 0.07));
      if (S.heard === n || (S.heardSet && S.heardSet[n])) v = 0.6 + Math.random() * 0.35;
      b.style.width = (v * 100) + '%';
    });
    if (S.listen && !S.listen.armed && Date.now() - S.listen.since > 300 && S.screen === 'ready' && !S.dlg) { S.listen.armed = true; render(); }
  }, 80);

  // ---------- Review bar
  var MAPNOTE = {
    slots: 'Slots by part: each part lists its mics. “+ Add a mic” opens the list; singing lights a mic’s row, A adds it and the singer picker follows. X picks a slot up, the arrows carry it, X places it, B puts it back. Remove is in the singer picker.',
    singers: 'Singers first: each part lists people. “Add a singer” picks a name, then that person sings into any free mic to claim it. Change mic (X) and singing into someone else’s mic swaps them.'
  };
  function paintBar() {
    document.querySelectorAll('[data-v]').forEach(function (b) { var kv = b.dataset.v.split(':'); b.classList.toggle('on', S.v[kv[0]] === kv[1]); });
    document.querySelectorAll('[data-song]').forEach(function (b) { b.classList.toggle('on', b.dataset.song === S.songId); });
    document.querySelectorAll('[data-mics]').forEach(function (b) { b.classList.toggle('on', +b.dataset.mics === S.mics.length); });
    $('m-pad').classList.toggle('on', S.emulate); $('m-kbm').classList.toggle('on', !S.emulate);
    $('t-motion').classList.toggle('on', S.motion); $('t-unnamed').classList.toggle('on', S.unnamed); $('t-similar').classList.toggle('on', S.similar);
    var m2 = mic(2); $('t-missing').classList.toggle('on', !!(m2 && m2.status === 'missing'));
    $('keys-help').textContent = S.emulate
      ? 'Keys act as a pad: arrows D-pad · Enter A · Esc B · X · Y remove · [ ] LT/RT · Q/E LB/RB · M Menu (does nothing)'
      : 'Keyboard: arrows · Enter · Esc/Backspace · F (X action) · Delete removes · type names directly';
  }
  $('top').addEventListener('mousedown', function (e) { e.preventDefault(); });
  $('top').addEventListener('click', function (e) {
    var b = e.target.closest('button'); if (!b || b.disabled) return;
    if (b.dataset.v) {
      var kv = b.dataset.v.split(':'); S.v[kv[0]] = kv[1];
      if (kv[0] === 'newMics') { enter(); toast(kv[1] === 'add' ? 'Reopened: connected mics that weren’t in the last setup are added with no name.' : 'Reopened: the last setup is restored exactly.', 'rev'); }
      if (kv[0] === 'map') { enter(); toast(MAPNOTE[kv[1]], 'rev'); }
      if (kv[0] === 'layout') S.scroll = {};
      if (kv[0] === 'xmode') S.lift = null;
    }
    else if (b.id === 'm-pad') { S.emulate = true; S.device = 'pad'; }
    else if (b.id === 'm-kbm') { S.emulate = false; S.device = 'kbm'; }
    else if (b.dataset.song) { S.songId = b.dataset.song; enter(); }
    else if (b.dataset.mics) {
      setMics(+b.dataset.mics);
      if (S.lastSetup) S.lastSetup.slots = S.lastSetup.slots.filter(function (s) { return s.num == null || mic(s.num); });
      if (+b.dataset.mics >= 8) S.lastSetup = { parts: nParts(), slots: S.mics.map(function (m, i) { return { num: m.num, name: S.names[i] || null, diff: i % 3, part: i % nParts() }; }) };
      enter();
    }
    else if (b.id === 't-missing') { var m = mic(2); if (m) { m.status = m.status === 'missing' ? 'ok' : 'missing'; toast(m.status === 'missing' ? 'Mic 2 disconnected (toast from the shell).' : 'Mic 2 reconnected.', 'warn'); } else toast('Needs 2 or more mics.', 'rev'); }
    else if (b.id === 't-newmic') { var n = S.mics.length + 1; S.mics.push({ num: n, color: COLORS[(n - 1) % 12], status: 'ok', input: INPUTS[(n - 1) % 12] }); enter(); toast('Mic ' + n + ' was set up in Settings, then Get Ready reopened. It stays out until you add it.', 'rev'); }
    else if (b.id === 't-first') { S.lastSetup = null; S.lastKey = {}; enter(); toast('No last setup: every connected mic gets a slot with no name, split across parts in mic order.', 'rev'); }
    else if (b.id === 't-key') { S.lastKey[S.songId] = -2; enter(); toast('Reopened after singing this song at −2.', 'rev'); }
    else if (b.id === 't-motion') S.motion = !S.motion;
    else if (b.id === 't-unnamed') S.unnamed = !S.unnamed;
    else if (b.id === 't-similar') S.similar = !S.similar;
    else if (b.id === 't-sing') { singIn(false); paintBar(); return; }
    else if (b.id === 't-taken') { singIn(true); paintBar(); return; }
    else if (b.id === 't-loud') { singIn('loud'); paintBar(); return; }
    paintBar(); render();
  });

  function scale() {
    $('fit').style.top = $('top').offsetHeight + 'px';
    var f = $('fit'), k = Math.min(f.clientWidth / 1920, f.clientHeight / 1080), s = $('s');
    s.style.transform = 'scale(' + k + ')';
    s.style.left = (f.clientWidth - 1920 * k) / 2 + 'px';
    s.style.top = (f.clientHeight - 1080 * k) / 2 + 'px';
  }
  addEventListener('resize', scale);
  enter(); scale(); paintBar(); render();
})();
