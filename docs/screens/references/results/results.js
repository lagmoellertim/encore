// Results screen prototype (bd-p2.10). Scores, names and records are invented.
// Add ?t=<ms> to the URL to freeze the arrival at that moment, for screenshots.
(function () {
  'use strict';
  var $ = function (id) { return document.getElementById(id); };
  function esc(t) { return String(t).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }
  var ICON = {
    back: 'M15 5l-7 7 7 7', warning: 'M12 3l10 18H2z M12 10v5 M12 18h.01',
    keyboard: 'M3 6h18v12H3z M7 10h.01 M11 10h.01 M15 10h.01 M7 14h10',
    star: 'm12 2.5 2.9 6 6.6.9-4.8 4.6 1.2 6.5L12 17.4l-5.9 3.1 1.2-6.5L2.5 9.4l6.6-.9z',
    crown: 'M3 18 5 6.5l4.5 4.5L12 4l2.5 7L19 6.5 21 18z',
    target: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 8a4 4 0 1 0 0 8a4 4 0 0 0 0-8z',
    note: 'M9 18V5l11-2v13 M9 18a3 3 0 1 1-6 0a3 3 0 0 1 6 0z M20 16a3 3 0 1 1-6 0a3 3 0 0 1 6 0z',
    trophy: 'M8 4h8v5a4 4 0 0 1-8 0z M8 6H4v1a4 4 0 0 0 4 4 M16 6h4v1a4 4 0 0 1-4 4 M12 13v4 M8 20h8',
    up: 'M12 19V5 M5 12l7-7 7 7'
  };
  function icon(n) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + ICON[n] + '"/></svg>'; }

  var MIC_COLORS = ['#FF4D5E', '#5B8CFF', '#2FD45F', '#FFF04D', '#FF8A3D', '#9B6BFF', '#FF8FC0', '#35D0F5'];
  var NAMES = ['Ana', 'Ben', 'Chris', 'Dee', 'Eli', 'Fay', 'Gus', 'Hana'];
  var PLAYERS = ['Ana', 'Ben', 'Chris', 'Dee', 'Eli', 'Fay', 'Gus', 'Hana', 'Maximilian', 'Jo'];
  var SCORES = [9412, 8101, 5230, 7344, 6120, 3980, 8790, 2210];
  var DIFFS = ['Normal', 'Easy', 'Hard', 'Normal', 'Easy', 'Normal', 'Hard', 'Easy'];
  var PARTNAMES = ['Freddie', 'Choir', ''];
  var GRADES = [[9200, 'Superstar', 5], [8500, 'Lead Singer', 4.5], [7500, 'Rising Star', 3.5], [6000, 'Hopeful', 3], [4000, 'Wannabe', 2], [2000, 'Amateur', 1.5], [0, 'Tone Deaf', 0.5]];
  function gradeOf(s) { for (var i = 0; i < GRADES.length; i++) if (s >= GRADES[i][0]) return GRADES[i]; }
  function fmt(n) { return n.toLocaleString('en'); }

  // Arrival timing (ms)
  var STEP = 160, APPEAR = 260, COUNT = 1000, POP = 320;

  var q = /[?&]t=(\d+)/.exec(location.search);
  var S = {
    emulate: true, device: 'pad', mouse: false, mics: 4, parts: 1, lay: 'list',
    t: { anon: true, silent: false, record: true, pb: true, tie: false, key: true, nobody: false, motion: false },
    named: {}, slots: [], focus: { zone: 'acts', i: 0 }, dialog: null, away: null, anim: null, freeze: q ? +q[1] : null
  };

  // ---------- Result, as Rust would hand it over
  function build() {
    var slots = [];
    for (var i = 0; i < S.mics; i++) {
      var mic = i + 1, part = S.parts === 1 ? 0 : i % S.parts;
      var anon = S.t.anon && mic === 3 && !S.named[mic];
      var scored = !S.t.nobody && !(S.t.silent && mic === S.mics && S.mics > 1);
      var score = SCORES[i];
      if (S.t.tie && i === 6) score = SCORES[0];
      if (S.t.tie && S.mics < 7 && i === 1) score = SCORES[0];
      slots.push({ mic: mic, color: MIC_COLORS[i], part: part, name: anon ? 'Mic ' + mic : (S.named[mic] || NAMES[i]), anon: anon,
        diff: DIFFS[i], scored: scored, score: scored ? score : 0, notes: Math.round(score / 108), golden: Math.round(14 * Math.min(1, score / 9800)),
        best: Math.min(100, Math.round(score / 92 + 4)), hasGolden: part !== 1 });
    }
    for (var p = 0; p < S.parts; p++) {
      var inPart = slots.filter(function (s) { return s.part === p && s.scored; }).sort(function (a, b) { return b.score - a.score; });
      inPart.forEach(function (s, k) { s.rank = k > 0 && inPart[k - 1].score === s.score ? inPart[k - 1].rank : k + 1; });
    }
    var top = slots.filter(function (s) { return s.scored && !s.anon; }).sort(function (a, b) { return b.score - a.score; });
    slots.forEach(function (s) { s.hl = null; });
    if (S.t.record && top[0]) top[0].hl = 'record';
    if (S.t.pb) { var c = top.filter(function (s) { return !s.hl; })[0]; if (c) c.hl = 'pb'; }
    S.slots = slots;
  }
  function ordered(list) {
    return list.slice().sort(function (a, b) { if (a.scored !== b.scored) return a.scored ? -1 : 1; return b.score - a.score || a.mic - b.mic; });
  }
  function duetScore() {
    if (S.parts === 1) return null;
    var best = [];
    for (var p = 0; p < S.parts; p++) {
      var m = S.slots.filter(function (s) { return s.part === p && s.scored; }).map(function (s) { return s.score; });
      if (m.length) best.push(Math.max.apply(null, m));
    }
    return best.length ? Math.round(best.reduce(function (a, b) { return a + b; }, 0) / best.length) : null;
  }
  function addables() { return ordered(S.slots).filter(function (s) { return s.anon && s.scored; }); }

  // ---------- Arrival: every value is a function of elapsed time, so re-rendering never restarts it
  function elapsed() { return S.freeze != null ? S.freeze : performance.now() - S.anim.t0; }
  function clamp(x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
  function arrival(idx, total) {
    if (!S.anim) return { appear: 1, k: 1, pop: 1, done: true, tp: 9999 };
    var tA = elapsed() - (total - 1 - idx) * STEP, tC = tA - 160, tP = tC - COUNT;
    var k = clamp(tC / COUNT), pk = clamp(tP / POP);
    var pop = tP < 0 ? 0 : pk < 0.6 ? 1.18 * (pk / 0.6) : 1.18 - 0.18 * ((pk - 0.6) / 0.4);
    return { appear: 1 - Math.pow(1 - clamp(tA / APPEAR), 3), k: 1 - Math.pow(1 - k, 3), pop: pop, done: k >= 1, tp: tP };
  }
  function totalTime(total) { return (total - 1) * STEP + 160 + COUNT + POP + (S.parts > 1 ? 800 : 0) + 100; }
  function startArrival() {
    if (S.t.motion || (document.hidden && S.freeze == null)) { S.anim = null; render(); return; }
    S.anim = { t0: performance.now(), fired: {} };
    if (S.freeze != null) { render(); return; }
    (function tick() {
      if (!S.anim) return;
      if (elapsed() > totalTime(S.slots.length || S.mics)) S.anim = null;
      render();
      if (S.anim) requestAnimationFrame(tick);
    })();
  }
  function endArrival() { S.anim = null; S.freeze = null; render(); }

  // ---------- Sparks (off under reduce motion)
  var P = [], fxOn = false;
  function burst(el, colors, n) {
    if (S.t.motion || !el) return;
    var sr = $('s').getBoundingClientRect(), k = sr.width / 1920, r = el.getBoundingClientRect();
    var x = (r.left + r.width / 2 - sr.left) / k, y = (r.top + r.height / 2 - sr.top) / k;
    for (var i = 0; i < n; i++) {
      var a = Math.random() * Math.PI * 2, v = 4 + Math.random() * 9;
      P.push({ x: x, y: y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 4, life: 1, c: colors[i % colors.length], s: 4 + Math.random() * 6, rot: Math.random() * 6 });
    }
    if (!fxOn) { fxOn = true; requestAnimationFrame(fx); }
  }
  function fx() {
    var c = $('fx').getContext('2d');
    c.clearRect(0, 0, 1920, 1080);
    P = P.filter(function (p) { return p.life > 0; });
    P.forEach(function (p) {
      p.x += p.vx; p.y += p.vy; p.vy += 0.32; p.vx *= 0.98; p.life -= 0.016; p.rot += 0.2;
      c.save(); c.globalAlpha = Math.max(0, p.life); c.fillStyle = p.c; c.translate(p.x, p.y); c.rotate(p.rot);
      c.fillRect(-p.s / 2, -p.s / 4, p.s, p.s / 2); c.restore();
    });
    if (P.length) requestAnimationFrame(fx); else fxOn = false;
  }

  // ---------- Rendering
  function gl(pad, kb) { return '<span class="gl' + (S.device === 'pad' ? '' : ' kb') + '">' + (S.device === 'pad' ? pad : kb) + '</span>'; }
  function isFoc(zone, i) { return !S.dialog && S.focus.zone === zone && S.focus.i === i; }
  function starsHtml(v) {
    var h = '';
    for (var i = 0; i < 5; i++) h += '<i>' + icon('star') + '<b style="width:' + (clamp(v - i) * 100) + '%">' + icon('star') + '</b></i>';
    return '<span class="stars">' + h + '</span>';
  }
  function chipsHtml(s, few) {
    var h = '<span class="chip">' + icon('target') + s.notes + '% <span>notes</span></span>';
    if (few === true) return h;
    if (s.hasGolden) h += '<span class="chip g">' + icon('star').replace('<path', '<path fill="#FFC94D" stroke="none"') + s.golden + '/14 <span>golden</span></span>';
    if (few !== 'two') h += '<span class="chip">' + icon('note') + s.best + '% <span>best line</span></span>';
    return h;
  }
  function hlHtml(s, a) {
    if (!s.hl) return '';
    var t = s.hl === 'record' ? icon('trophy') + 'New song record' : icon('up') + 'New personal best';
    return '<span class="hl" data-hl="' + s.mic + '" style="transform:scale(' + a.pop + ');visibility:' + (a.pop ? 'visible' : 'hidden') + '">' + t + '</span>';
  }
  function addBtn(s) {
    var k = addables().indexOf(s);
    return '<button class="addb' + (isFoc('add', k) ? ' foc' : '') + '" data-add="' + k + '">Add a name to keep this score</button>';
  }
  function badgeHtml(s, lit) {
    if (!s.scored) return '<div></div>';
    return '<div class="badge d' + (lit ? ' first' : '') + '" data-badge="' + s.mic + '">' + (lit && s.rank === 1 ? '<span class="crown">' + icon('crown') + '</span>' : '') + s.rank + '</div>';
  }
  function scoreHtml(s, a, lit) {
    if (!s.scored) return '<div class="sc"><span class="num d">—</span><div class="under"><span class="rw" style="color:var(--ink-soft)">Not scored</span></div></div>';
    var g = gradeOf(s.score);
    return '<div class="sc"><span class="num d">' + fmt(Math.round(s.score * a.k)) + '</span><div class="under">' + starsHtml(g[2] * a.k) +
      '<span class="rw" style="' + (lit ? 'color:var(--gold);' : '') + 'visibility:' + (a.done ? 'visible' : 'hidden') + '">' + g[1] + '</span></div></div>';
  }
  function wrapStyle(s, a) { return '--mc:' + s.color + ';opacity:' + (a.appear * (s.scored ? 1 : 0.5)) + ';transform:translateY(' + ((1 - a.appear) * 40) + 'px)'; }
  function rowHtml(s, idx, total, size) {
    var a = arrival(idx, total), lit = s.scored && s.rank === 1 && a.done, canAdd = s.anon && s.scored;
    var big = size === 'lead' || size === 'plead' || size === 'full', narrow = S.parts > 1;
    var line1 = '<div class="line1"><span class="mt">' + s.mic + '</span><span class="nm' + (s.anon ? ' anon' : '') + '">' + esc(s.name) + '</span><span class="tag">' + s.diff + '</span>' +
      (big && !narrow ? hlHtml(s, a) : '') + (canAdd && size === 'compact' ? addBtn(s) : '') + '</div>';
    var line2 = '';
    if (!s.scored) line2 = '<div class="dimtxt">' + (S.t.nobody ? 'No singing heard' : 'Mic lost for the whole song') + '</div>';
    else if (canAdd) line2 = size === 'compact' ? '' : '<div class="line1">' + addBtn(s) + '</div>';
    else if (size === 'compact') line2 = '';
    else if (big && !narrow) line2 = '<div class="chips">' + chipsHtml(s) + '</div>';
    else line2 = '<div class="line1">' + (s.hl ? hlHtml(s, a) : '<div class="chips">' + chipsHtml(s, S.parts === 3 || !big ? true : 'two') + '</div>') + '</div>';
    return '<div class="row ' + size + (lit && (size === 'lead' || size === 'plead') ? ' lit' : '') + '" style="' + wrapStyle(s, a) + '" title="' + (s.scored ? 'Best line: “Is this the real life, is this just fantasy”' : '') + '">' +
      '<div class="clip"><div class="track"><div class="bar" style="width:' + (s.score / 100 * a.k) + '%"></div></div><div class="edge"></div></div>' +
      badgeHtml(s, lit) + '<div class="who">' + line1 + line2 + '</div>' + scoreHtml(s, a, lit) + '</div>';
  }
  function cardHtml(s, idx, total, compact) {
    var a = arrival(idx, total), lit = s.scored && s.rank === 1 && a.done;
    return '<div class="card' + (s.rank === 1 ? ' lead' : '') + (lit ? ' lit' : '') + (compact ? ' compact' : '') + '" style="' + wrapStyle(s, a) + '">' +
      '<div class="clip"><div class="bar" style="height:' + (s.score / 100 * a.k) + '%"></div></div>' + badgeHtml(s, lit) +
      '<span class="mt">' + s.mic + '</span><span class="nm' + (s.anon ? ' anon' : '') + '">' + esc(s.name) + '</span><span class="tag">' + s.diff + '</span>' + hlHtml(s, a) +
      (s.anon && s.scored ? addBtn(s) : s.scored ? '<div class="chips">' + chipsHtml(s, compact) + '</div>' : '<div class="dimtxt">Mic lost for the whole song</div>') + scoreHtml(s, a, lit) + '</div>';
  }
  function heroHtml(s, idx, total) {
    var a = arrival(idx, total), lit = s.scored && s.rank === 1 && a.done;
    return '<div class="hero' + (lit ? ' lit' : '') + '" style="' + wrapStyle(s, a) + '"><div class="clip"><div class="bar" style="height:' + (s.score / 100 * a.k) + '%"></div></div>' +
      badgeHtml(s, lit) + '<div class="line1"><span class="mt">' + s.mic + '</span><span class="nm' + (s.anon ? ' anon' : '') + '">' + esc(s.name) + '</span><span class="tag">' + s.diff + '</span></div>' +
      '<div class="line1">' + hlHtml(s, a) + (s.anon && s.scored ? addBtn(s) : '') + '</div><div class="chips">' + chipsHtml(s) + '</div>' + scoreHtml(s, a, lit) + '</div>';
  }

  function renderRows() {
    var all = ordered(S.slots), total = all.length, el = $('rows'), lay = S.lay;
    var I = function (s) { return all.indexOf(s); };
    if (S.parts > 1 && lay !== 'list') lay = 'list';
    if (lay === 'cards') { el.innerHTML = '<div class="cards">' + all.map(function (s) { return cardHtml(s, I(s), total, total > 4); }).join('') + '</div>'; return; }
    if (lay === 'winner') {
      var rest = all.slice(1);
      el.innerHTML = '<div class="winner">' + heroHtml(all[0], 0, total) + '<div class="col' + (rest.length > 4 ? ' compact' : '') + '">' +
        rest.map(function (s) { return rowHtml(s, I(s), total, rest.length > 4 ? 'compact' : 'sm'); }).join('') + '</div></div>';
      return;
    }
    if (S.parts === 1 && total === 1) { el.innerHTML = '<div class="winner" style="justify-content:center">' + heroHtml(all[0], 0, 1) + '</div>'; return; }
    if (S.parts === 1) {
      var lead = all[0] && all[0].scored ? all[0] : null, others = lead ? all.slice(1) : all;
      var h = lead ? rowHtml(lead, 0, total, 'lead') : '';
      if (others.length <= 3 || (!lead && others.length <= 4)) h += others.map(function (s) { return rowHtml(s, I(s), total, 'full'); }).join('');
      else {
        var half = Math.ceil(others.length / 2);
        h += '<div class="grid">' + [others.slice(0, half), others.slice(half)].map(function (c) {
          return '<div class="col">' + c.map(function (s) { return rowHtml(s, I(s), total, 'sm'); }).join('') + '</div>';
        }).join('') + '</div>';
      }
      el.innerHTML = h;
      return;
    }
    var cols = [];
    for (var p = 0; p < S.parts; p++) cols.push({ label: 'Part ' + 'ABC'[p] + (PARTNAMES[p] ? ' · ' + PARTNAMES[p] : ''), list: ordered(S.slots.filter(function (s) { return s.part === p; })) });
    el.innerHTML = '<div class="grid' + (S.parts === 3 ? ' narrow' : '') + '">' + cols.map(function (c) {
      var many = c.list.length > 4;
      var body = c.list.length ? c.list.map(function (s, j) {
        return rowHtml(s, I(s), total, j === 0 && s.scored ? 'plead' : S.parts === 3 ? 'sm' : many ? 'compact' : 'full');
      }).join('') : '<div class="nobody">Nobody sang this part</div>';
      return '<div class="col' + (many ? ' compact' : '') + '"><div class="plabel">' + c.label + '</div>' + body + '</div>';
    }).join('') + '</div>';
  }
  function fireSparks() {
    if (!S.anim || S.freeze != null) return;
    var all = ordered(S.slots), total = all.length;
    all.forEach(function (s, idx) {
      var a = arrival(idx, total);
      if (a.tp < 0) return;
      if (s.hl && !S.anim.fired['h' + s.mic]) { S.anim.fired['h' + s.mic] = 1; burst(document.querySelector('[data-hl="' + s.mic + '"]'), s.hl === 'record' ? ['#FFC94D', '#FFE7A8', '#F5F2FA', s.color] : ['#FFC94D', s.color], s.hl === 'record' ? 90 : 40); }
      if (s.rank === 1 && s.scored && !S.anim.fired['b' + s.mic]) { S.anim.fired['b' + s.mic] = 1; burst(document.querySelector('[data-badge="' + s.mic + '"]'), ['#FFC94D', '#FFE7A8'], 36); }
    });
  }
  function render() {
    build();
    var add = addables();
    if (S.focus.zone === 'add' && S.focus.i >= add.length) S.focus = add.length ? { zone: 'add', i: add.length - 1 } : { zone: 'acts', i: 0 };
    $('s').classList.toggle('ring', !S.mouse);
    $('s').classList.toggle('rm', S.t.motion);
    $('hdr').innerHTML = '<span class="bk" data-h="b" aria-label="Back to library">' + icon('back') + '</span><span class="ttl d">Bohemian Rhapsody <span>— Queen</span></span>' +
      '<span id="strip">' + S.slots.map(function (s) { return '<span class="dot" style="background:' + s.color + '">' + s.mic + '</span>'; }).join('') + '</span>';
    $('main').style.display = S.away ? 'none' : '';
    $('away').style.display = S.away ? 'block' : 'none';
    $('away').innerHTML = S.away ? esc(S.away) + '<br><br>Press any key or click to return to Results.' : '';
    var sum = '';
    if (S.t.key) sum += '<span class="tag">Key −2</span>';
    var ds = duetScore();
    if (ds != null) {
      var dk = S.anim ? 1 - Math.pow(1 - clamp((elapsed() - ((S.slots.length - 1) * STEP + 160 + COUNT)) / 800), 3) : 1, g = gradeOf(ds);
      sum += '<span class="duet"><span class="lbl">Duet score</span><b class="d">' + fmt(Math.round(ds * dk)) + '</b>' + starsHtml(g[2] * dk) + '<span class="rw" style="visibility:' + (dk >= 1 ? 'visible' : 'hidden') + '">' + g[1] + '</span></span>';
    }
    $('sum').innerHTML = sum;
    renderRows();
    fireSparks();
    $('note').innerHTML = S.t.nobody ? '<div class="notice">' + icon('warning') + 'No mic heard any singing, so nothing was saved.</div>' : '';
    $('acts').innerHTML = '<button class="btn pri' + (isFoc('acts', 0) ? ' foc' : '') + '" data-act="0">Back to library</button><button class="btn' + (isFoc('acts', 1) ? ' foc' : '') + '" data-act="1">Sing again</button>';
    var H = S.dialog ? (S.dialog.typing && S.device === 'pad' ? [['A', 'Enter', 'Type', 'a'], ['X', 'Bksp', 'Delete', 'x'], ['B', 'Esc', 'Cancel', 'b']] : [['A', 'Enter', S.dialog.typing ? 'Save' : 'Select', 'a'], ['B', 'Esc', 'Cancel', 'b']])
      : S.away ? [] : [['A', 'Enter', 'Select', 'a'], ['☰', 'M', 'Mic check', 'menu'], ['B', 'Esc', 'Back to library', 'b']];
    $('hb').innerHTML = H.map(function (h) { return '<span class="hint" data-h="' + h[3] + '">' + gl(h[0], h[1]) + h[2] + '</span>'; }).join('');
    renderDialog();
  }

  // ---------- Name picker
  var OSK = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').concat(['Space', 'Del', 'Done']);
  function pickerNames() {
    var used = S.slots.filter(function (s) { return !s.anon; }).map(function (s) { return s.name; });
    return PLAYERS.filter(function (n) { return used.indexOf(n) < 0; });
  }
  function openPicker(slot) { S.dialog = { slot: slot, focus: 0, typing: false, text: '', k: 0 }; render(); }
  function renderDialog() {
    var D = S.dialog, box = $('box');
    $('dlg').classList.toggle('on', !!D);
    if (!D) return;
    var title = '<h2 class="d"><span class="mt" style="background:' + D.slot.color + '">' + D.slot.mic + '</span>Who sang on Mic ' + D.slot.mic + '?</h2>';
    if (!D.typing) {
      box.className = 'box';
      var names = pickerNames();
      box.innerHTML = title + names.slice(0, 6).map(function (n, i) { return '<div class="opt' + (D.focus === i ? ' foc' : '') + '" data-pick="' + i + '">' + esc(n) + '</div>'; }).join('') +
        '<div class="opt type' + (D.focus === Math.min(6, names.length) ? ' foc' : '') + '" data-pick="type">' + icon('keyboard') + 'Type a name</div>' +
        (names.length > 6 ? '<div class="small">The real list scrolls; the prototype shows six.</div>' : '');
    } else {
      var field = '<div class="field">' + (D.text ? esc(D.text) : '') + '<span class="caret"></span>' + (D.text ? '' : '<span class="ph">&nbsp;Name</span>') + '</div>';
      if (S.device === 'pad') {
        box.className = 'box wide';
        box.innerHTML = title + '<div class="typing"><div class="fieldcol">' + field + '<div class="small">Up to 24 characters. X deletes, Done saves.</div></div><div class="osk">' +
          OSK.map(function (k, i) { return '<div class="k' + (k === 'Space' || k === 'Done' ? ' wide' : '') + (k === 'Done' ? ' done' : '') + (D.k === i ? ' foc' : '') + '" data-k="' + i + '">' + k + '</div>'; }).join('') + '</div></div>';
      } else {
        box.className = 'box';
        box.innerHTML = title + field + '<div class="small">Type the name, then press Enter. Esc cancels.</div>';
      }
    }
  }
  function saveName(name) {
    name = name.trim().slice(0, 24);
    if (!name) return;
    S.named[S.dialog.slot.mic] = name;
    if (PLAYERS.indexOf(name) < 0) PLAYERS.push(name);
    S.dialog = null;
    build();
    var add = addables();
    S.focus = add.length ? { zone: 'add', i: 0 } : { zone: 'acts', i: 0 };
    render();
  }
  function dialogAct(a) {
    var D = S.dialog;
    if (!D.typing) {
      var names = pickerNames(), n = Math.min(6, names.length);
      if (a === 'up') D.focus = Math.max(0, D.focus - 1);
      else if (a === 'down') D.focus = Math.min(n, D.focus + 1);
      else if (a === 'b') S.dialog = null;
      else if (a === 'a') { if (D.focus === n) D.typing = true; else { saveName(names[D.focus]); return; } }
      render(); return;
    }
    if (a === 'b') { S.dialog = null; render(); return; }
    if (S.device !== 'pad') { if (a === 'a') saveName(D.text); return; }
    var cols = 7;
    if (a === 'left') D.k = Math.max(0, D.k - 1);
    else if (a === 'right') D.k = Math.min(OSK.length - 1, D.k + 1);
    else if (a === 'up') D.k = D.k >= 26 ? 21 + (D.k - 26) * 2 : Math.max(0, D.k - cols);
    else if (a === 'down') D.k = D.k + cols < 26 ? D.k + cols : D.k >= 21 && D.k < 26 ? 26 + Math.min(2, Math.floor((D.k % cols) / 2)) : D.k;
    else if (a === 'x') D.text = D.text.slice(0, -1);
    else if (a === 'a') {
      var key = OSK[D.k];
      if (key === 'Done') { saveName(D.text); return; }
      if (key === 'Del') D.text = D.text.slice(0, -1);
      else if (D.text.length < 24) D.text += key === 'Space' ? ' ' : (D.text && D.text.slice(-1) !== ' ' ? key.toLowerCase() : key);
    }
    render();
  }

  // ---------- Actions
  var LIB = 'Library stand-in: focus is on "Bohemian Rhapsody", with the shelf and sort it had.';
  function act(a) {
    if (S.anim) { endArrival(); return; } // the first press only ends the count
    if (S.away) { S.away = null; startArrival(); return; }
    if (S.dialog) { dialogAct(a); return; }
    var add = addables(), F = S.focus;
    if (a === 'b') { S.away = LIB; render(); return; }
    if (a === 'menu') { S.away = 'Mic check overlay stand-in. Closing it returns focus to where it was.'; render(); return; }
    if (a === 'a') {
      if (F.zone === 'add') { openPicker(add[F.i]); return; }
      S.away = F.i === 0 ? LIB : 'Get Ready stand-in: same mics, parts, difficulties, key −2' + (Object.keys(S.named).length ? ', and the names given on Results.' : '.');
      render(); return;
    }
    if (F.zone === 'acts') {
      if (a === 'left') F.i = 0; else if (a === 'right') F.i = 1;
      else if (a === 'up' && add.length) S.focus = { zone: 'add', i: add.length - 1 };
    } else {
      if (a === 'up') F.i = Math.max(0, F.i - 1);
      else if (a === 'down') { if (F.i < add.length - 1) F.i++; else S.focus = { zone: 'acts', i: 0 }; }
    }
    render();
  }

  var PADKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', x: 'x', X: 'x', m: 'menu', M: 'menu' };
  var KBKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', Backspace: 'b', m: 'menu', M: 'menu' };
  document.addEventListener('keydown', function (e) {
    var D = S.dialog;
    if (D && D.typing && !S.emulate) {
      e.preventDefault(); S.mouse = false;
      if (e.key === 'Enter') saveName(D.text);
      else if (e.key === 'Escape') { S.dialog = null; render(); }
      else if (e.key === 'Backspace') { D.text = D.text.slice(0, -1); render(); }
      else if (e.key.length === 1 && D.text.length < 24) { D.text += e.key; render(); }
      return;
    }
    var a = (S.emulate ? PADKEYS : KBKEYS)[e.key];
    if (!a) { if (S.anim) endArrival(); return; }
    e.preventDefault(); S.mouse = false;
    act(a);
  });
  $('s').addEventListener('mousemove', function (e) {
    var changed = !S.mouse; S.mouse = true;
    var t = e.target.closest('[data-act],[data-add]');
    if (t && !S.dialog) {
      var f = t.dataset.act != null ? { zone: 'acts', i: +t.dataset.act } : { zone: 'add', i: +t.dataset.add };
      if (f.zone !== S.focus.zone || f.i !== S.focus.i) { S.focus = f; changed = true; }
    }
    if (changed && !S.anim) render();
  });
  $('s').addEventListener('click', function (e) {
    S.mouse = true;
    if (S.anim) { endArrival(); return; }
    if (S.away) { S.away = null; startArrival(); return; }
    var t;
    if ((t = e.target.closest('[data-h]'))) { act(t.dataset.h); return; }
    if (e.target.closest('#strip')) { act('menu'); return; }
    if (S.dialog) {
      var D = S.dialog;
      if ((t = e.target.closest('[data-pick]'))) { D.focus = t.dataset.pick === 'type' ? Math.min(6, pickerNames().length) : +t.dataset.pick; dialogAct('a'); }
      else if ((t = e.target.closest('[data-k]'))) { D.k = +t.dataset.k; dialogAct('a'); }
      else if (e.target.id === 'dlg') { S.dialog = null; render(); }
      return;
    }
    if ((t = e.target.closest('[data-act]'))) { S.focus = { zone: 'acts', i: +t.dataset.act }; act('a'); }
    else if ((t = e.target.closest('[data-add]'))) { S.focus = { zone: 'add', i: +t.dataset.add }; act('a'); }
  });
  $('s').addEventListener('contextmenu', function (e) { e.preventDefault(); S.mouse = true; act('b'); });

  // ---------- Review bar
  function paintBar() {
    $('m-pad').classList.toggle('on', S.emulate);
    $('m-kbm').classList.toggle('on', !S.emulate);
    document.querySelectorAll('[data-mics]').forEach(function (b) { b.classList.toggle('on', +b.dataset.mics === S.mics); });
    document.querySelectorAll('[data-parts]').forEach(function (b) { b.classList.toggle('on', +b.dataset.parts === S.parts); });
    document.querySelectorAll('[data-lay]').forEach(function (b) { b.classList.toggle('on', b.dataset.lay === S.lay); });
    document.querySelectorAll('[data-t]').forEach(function (b) { b.classList.toggle('on', !!S.t[b.dataset.t]); });
  }
  $('top').addEventListener('mousedown', function (e) { e.preventDefault(); });
  $('top').addEventListener('click', function (e) {
    var b = e.target.closest('button'); if (!b) return;
    if (b.id === 'm-pad') { S.emulate = true; S.device = 'pad'; }
    else if (b.id === 'm-kbm') { S.emulate = false; S.device = 'kbm'; }
    else if (b.dataset.mics) S.mics = +b.dataset.mics;
    else if (b.dataset.parts) S.parts = +b.dataset.parts;
    else if (b.dataset.lay) S.lay = b.dataset.lay;
    else if (b.dataset.t) { S.t[b.dataset.t] = !S.t[b.dataset.t]; if (b.dataset.t === 'anon') S.named = {}; }
    if (S.t.motion) S.anim = null;
    S.dialog = null; S.away = null; S.focus = { zone: 'acts', i: 0 };
    paintBar();
    if (b.id === 'replay' || b.dataset.mics || b.dataset.parts || b.dataset.lay || b.dataset.t === 'record' || b.dataset.t === 'pb') startArrival(); else render();
  });

  function scale() {
    var f = $('fit'), k = Math.min(f.clientWidth / 1920, f.clientHeight / 1080), s = $('s');
    s.style.transform = 'scale(' + k + ')';
    s.style.left = (f.clientWidth - 1920 * k) / 2 + 'px';
    s.style.top = (f.clientHeight - 1080 * k) / 2 + 'px';
  }
  addEventListener('resize', scale);
  window.resultsProto = { S: S, render: render, start: startArrival };
  scale(); paintBar(); startArrival();
})();
