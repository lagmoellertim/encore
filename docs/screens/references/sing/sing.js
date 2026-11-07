/* Sing screen prototype: the reference for the Sing spec (doc-26), not production code.
   There is no audio and no real mic: singers are simulated. In the app, Rust does what step() and the
   scoring rules do here, and the frontend only draws. Reusable here: layout(), the drawing, the lyric rules.
   The song, its lyrics and its singers are invented placeholders.
   Deep link: #parts=2&mics=4&t=30&paused=1&vt=70 (any review option works; vt is the video's start time).
   Local videos: "Choose video" in the review bar, or files at sing/local/4x3.mp4, 1x1.mp4 and wide.mp4.
   Never commit one: sing/local is listed in .git/info/exclude on the machine that uses it.
   Without a local file the background falls back to the blurred cover. */
(function () {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const esc = (x) => String(x).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const fmt = (s) => Math.floor(s / 60) + ':' + String(Math.floor(s % 60)).padStart(2, '0');

  const MIC_COLORS = ['#FF4D5E', '#5B8CFF', '#2FD45F', '#FFF04D', '#FF8A3D', '#9B6BFF', '#FF8FC0', '#35D0F5'];
  const NAMES = ['Ana', 'Ben', 'Chris', 'Mic 4', 'Dana', 'Elias', 'Mic 7', 'Farah'];
  const TOLERANCE = [1, 0.5, 2, 1]; /* Normal, Hard, Easy, Normal: only the simulated singers use it. */
  const SKILL = [0.93, 0.84, 0.72, 0.6, 0.97, 0.78, 0.66, 0.88];
  const PART_LETTER = ['A', 'B', 'C'];

  const TITLE = 'Neon Harbor', ARTIST = 'The Late Trains';
  const VERSE = [
    'Har|bor |lights |are |wa|king |up', 'Ev|ery |ship |is |co|ming |home',
    'Count |the |waves |be|fore |the |dawn', 'Hum |the |tune |we |left |be|hind',
    'Pa|per |boats |and |emp|ty |rooms', 'Ra|di|o |still |play|ing |low',
    'All |the |streets |re|mem|ber |us', 'Turn |a|round |and |walk |it |slow',
  ];
  const CHORUS = ['Sing |it |out |a|cross |the |wa|ter', 'Let |the |night |run |gold |and |slow', 'Hold |the |line |and |hold |it |long|er', 'Ev|ery |light |is |ours |to |know'];
  const MELODY = [0, 2, 4, 2, 5, 4, 2, 0, 3, 5, 7, 5];
  /* Some short notes on purpose: syllables inside notes have to survive them. */
  const WEIGHTS = [1, 0.5, 1.2, 0.6, 1, 0.7, 1.6, 1.4];

  const SONG_END = 110, SHOWN_LENGTH = 222;
  const LINE_DUR = 3.1, PERIOD = 3.8, VERSE_AT = 14, CHORUS_AT = 59;

  const cfg = { parts: 2, mics: 4, lanes: 'part', emptyB: 'off', vid: '4x3', device: 'pad', guide: 'yes' };
  /* vol survives restarts on purpose, as the saved level does in the app. */
  const S = { t: 0, mode: 'sing', key: 0, pendKey: 0, vol: 50, scoreFrom: 0, countUntil: 0, focus: 0, autoInfo: null, wasMouse: false, particles: [] };
  let parts = [], mics = [], rows = [], lanes = [], gaps = [];

  /* ---------- Chart ---------- */
  function makeLine(text, start, base, slot, opts) {
    const syl = text.split('|');
    const total = syl.reduce((a, _, i) => a + (WEIGHTS[i % WEIGHTS.length] || 1), 0);
    let at = start;
    const notes = syl.map((s, i) => {
      const dur = (WEIGHTS[i % WEIGHTS.length] / total) * LINE_DUR;
      let type = 'N';
      if (opts.gold && i >= syl.length - 2) type = 'G';
      if (opts.free && i === 3) type = 'F';
      if (opts.rap && i === 2) type = 'R';
      const n = { text: s, start: at, end: at + dur - 0.04, pitch: base + MELODY[(i + slot * 3) % MELODY.length], type, hits: {} };
      at += dur;
      return n;
    });
    return { start, end: at - 0.04, notes, text: syl.join('') };
  }

  function buildChart() {
    parts = Array.from({ length: cfg.parts }, (_, i) => ({ i, lines: [], win: null }));
    VERSE.forEach((text, slot) => {
      const p = parts[slot % cfg.parts];
      p.lines.push(makeLine(text, VERSE_AT + slot * PERIOD, 52 + (p.i % 2) * 3, slot, { gold: slot === 3, free: slot === 5, rap: slot === 2 }));
    });
    for (let slot = 0; slot < 8; slot++) {
      parts.forEach((p) => p.lines.push(makeLine(CHORUS[slot % 4], CHORUS_AT + slot * PERIOD, 62 - p.i * 3, slot, { gold: slot % 2 === 1 })));
    }
    parts.forEach((p) => {
      const scored = p.lines.flatMap((l) => l.notes).filter((n) => n.type !== 'F');
      const reg = scored.filter((n) => n.type !== 'G').reduce((a, n) => a + n.end - n.start, 0);
      const gold = scored.filter((n) => n.type === 'G').reduce((a, n) => a + n.end - n.start, 0);
      p.ptsReg = 9000 / reg; p.ptsGold = 1000 / gold;
    });
    gaps = [
      { start: 0, end: VERSE_AT, label: 'Skip intro', kind: 'intro' },
      { start: VERSE_AT + 7 * PERIOD + LINE_DUR, end: CHORUS_AT, label: 'Skip break', kind: 'break' },
      { start: CHORUS_AT + 7 * PERIOD + LINE_DUR, end: SONG_END, label: 'Skip outro', kind: 'outro' },
    ];
  }

  function buildMics() {
    const sung = parts.map((p) => p.i).filter((i) => !(cfg.emptyB === 'on' && i === 1 && cfg.parts > 1));
    mics = Array.from({ length: cfg.mics }, (_, i) => ({
      n: i + 1, i, color: MIC_COLORS[i], name: NAMES[i], part: sung[i % sung.length], tolerance: TOLERANCE[i % 4], skill: SKILL[i],
      pitch: 60, score: 0, trail: [], lineHit: 0, lineVoiced: 0, voiced: false, hit: false, quiet: false, missing: false, popWord: null, popUntil: 0, popId: 0, xOff: 0,
      silent: i === 2 ? [[VERSE_AT + 2 * PERIOD, VERSE_AT + 5 * PERIOD]] : i === 5 ? [[CHORUS_AT, CHORUS_AT + 3 * PERIOD]] : [],
    }));
    mics.sort((a, b) => a.part - b.part || a.n - b.n);
  }
  const partMics = (i) => mics.filter((m) => m.part === i);

  /* ---------- Layout: every number here is at 1920x1080 ---------- */
  const X0 = 96, W = 1728, GAP = 14, LANE_GAP = 8;
  const BOTTOM = 1036, OV_Y = 152, OV_H = 14, TOP = OV_Y + OV_H + 10;
  /* [current line px, next line px, block height px] */
  const LYRICS_FULL = { 1: [72, 40, 268], 2: [60, 32, 144] };
  const LYRICS_CELL = [46, 26, 112];
  const LYRICS_SECTION = { 1: [60, 32, 144], 2: [50, 28, 124], 3: [40, 24, 104] };
  /* Half-width lanes scroll slower, so they still show over 3 s ahead. That also makes notes narrower. */
  const HALF = (W - GAP) / 2;
  const fullLane = () => ({ x: X0, w: W, now: X0 + 360, pps: 300 });
  const halfLane = (col) => { const x = X0 + col * (HALF + GAP); return { x, w: HALF, now: x + 130, pps: 220 }; };

  function layout() {
    /* A part with no mic keeps a dim lane with notes and no pointer. */
    const kind = (p) => (partMics(p.i).length ? 'lane' : 'dim');
    const byMic = cfg.lanes === 'mic';
    const laneCount = parts.reduce((a, p) => a + (byMic && kind(p) === 'lane' ? partMics(p.i).length : 1), 0);
    rows = []; lanes = [];
    let y = TOP;
    if (laneCount >= 3 && !byMic) {
      /* Per part, three lanes: 2x2 with the fourth cell empty. Each part keeps its lyrics under its own lane. */
      const [cur, nxt, lyrH] = LYRICS_CELL;
      const cellH = (BOTTOM - TOP - GAP) / 2;
      parts.forEach((p, idx) => {
        const top = TOP + Math.floor(idx / 2) * (cellH + GAP), geo = halfLane(idx % 2);
        lanes.push({ ...geo, part: p, kind: kind(p), laneY: top, laneH: cellH - lyrH - GAP, pm: partMics(p.i), first: true });
        rows.push({ part: p, kind: kind(p), lyrX: geo.x, lyrW: geo.w, lyrY: top + cellH - lyrH, lyrH, cur, nxt });
      });
    } else if (laneCount >= 3) {
      /* Per mic, three or more lanes: two columns inside each part, and the part's lyrics run full width below. */
      const [cur, nxt, lyrH] = LYRICS_SECTION[parts.length];
      const laneRows = parts.reduce((a, p) => a + Math.max(1, Math.ceil(partMics(p.i).length / 2)), 0);
      const avail = BOTTOM - TOP - GAP * (parts.length - 1) - parts.length * (lyrH + GAP) - LANE_GAP * (laneRows - parts.length);
      const laneH = avail / laneRows;
      parts.forEach((p) => {
        const pm = partMics(p.i), groups = pm.length ? pm.map((m) => [m]) : [[]];
        const n = Math.ceil(groups.length / 2);
        groups.forEach((g, i) => lanes.push({ ...halfLane(i % 2), part: p, kind: kind(p), laneY: y + Math.floor(i / 2) * (laneH + LANE_GAP), laneH, pm: g, first: i === 0 }));
        y += n * laneH + (n - 1) * LANE_GAP + GAP;
        rows.push({ part: p, kind: kind(p), lyrX: X0, lyrW: W, lyrY: y, lyrH, cur, nxt });
        y += lyrH + GAP;
      });
    } else {
      /* One or two lanes: full width, stacked. */
      const [cur, nxt, lyrH] = LYRICS_FULL[laneCount];
      const avail = BOTTOM - TOP - GAP * (parts.length - 1) - parts.length * (lyrH + GAP) - LANE_GAP * (laneCount - parts.length);
      const laneH = avail / laneCount;
      parts.forEach((p) => {
        const pm = partMics(p.i), groups = byMic && pm.length ? pm.map((m) => [m]) : [pm];
        groups.forEach((g, i) => {
          lanes.push({ ...fullLane(), part: p, kind: kind(p), laneY: y, laneH, pm: g, first: i === 0 });
          y += laneH + (i < groups.length - 1 ? LANE_GAP : GAP);
        });
        rows.push({ part: p, kind: kind(p), lyrX: X0, lyrW: W, lyrY: y, lyrH, cur, nxt });
        y += lyrH + GAP;
      });
    }
    const host = $('rows');
    host.innerHTML = '';
    lanes.forEach((r) => {
      const byMicLane = byMic && r.pm.length === 1;
      if (cfg.parts > 1 || byMicLane) {
        const dots = r.pm.map((m) => '<span class="chip" style="background:' + m.color + '">' + m.n + '</span>').join('');
        const ll = document.createElement('div');
        ll.className = 'll';
        ll.style.cssText = 'left:' + (r.x + 14) + 'px;top:' + (r.laneY + Math.min(10, (r.laneH - 38) / 2)) + 'px';
        const partTag = cfg.parts > 1 && r.first ? 'Part ' + PART_LETTER[r.part.i] : '';
        ll.innerHTML = byMicLane ? partTag + '<span class="dots">' + dots + '</span>' + esc(r.pm[0].name) : partTag + (r.pm.length ? '<span class="dots">' + dots + '</span>' : '');
        host.appendChild(ll);
      }
    });
    rows.forEach((r) => {
      const el = document.createElement('div');
      el.className = 'lyr' + (r.kind !== 'lane' ? ' off' : '');
      el.style.cssText = 'left:' + r.lyrX + 'px;width:' + r.lyrW + 'px;top:' + r.lyrY + 'px;height:' + r.lyrH + 'px;padding:0 ' + (r.lyrW < W ? 24 : 56) + 'px';
      el.innerHTML = '<div class="main" style="font-size:' + r.cur + 'px"></div><p class="nx" style="font-size:' + r.nxt + 'px"></p>';
      host.appendChild(el);
      r.el = el; r.mainEl = el.querySelector('.main'); r.nxEl = el.querySelector('.nx'); r.lkey = null; r.nkey = null;
    });
    const last = rows[rows.length - 1];
    $('skip').style.top = (last.lyrY + last.lyrH - 64 - 16) + 'px';    $('ci').style.top = Math.max(TOP, lanes[0].laneY + (lanes[0].laneH - 220) / 2) + 'px';
  }

  function buildCards() {
    const host = $('cards');
    host.classList.toggle('narrow', mics.length >= 5);
    let lastPart = null;
    host.innerHTML = mics.map((m) => {
      const ng = lastPart !== null && lastPart !== m.part;
      lastPart = m.part;
      return '<div class="card' + (ng ? ' ng' : '') + '" id="c' + m.n + '"><i class="strip" style="background:' + m.color + '"></i>' +
        '<div class="r1"><span class="chip" style="background:' + m.color + '">' + m.n + '</span><span class="nm">' + esc(m.name) + '</span></div>' +
        '<div class="r2"><span class="sc">0</span><span class="rate"></span></div></div>';
    }).join('');
    mics.forEach((m) => {
      const c = $('c' + m.n);
      m.el = { card: c, sc: c.querySelector('.sc'), rate: c.querySelector('.rate') };
    });
  }

  /* ---------- Simulation: what Rust does in the app ---------- */
  function activeLine(p, t) { return p.lines.find((l) => t >= l.start && t <= l.end) || null; }
  function nextLine(p, t) { return p.lines.find((l) => l.start > t) || null; }
  function activeNote(l, t) { return l ? l.notes.find((n) => t >= n.start && t <= n.end) || null : null; }

  function step(dt, fast) {
    const t0 = S.t, t = (S.t = t0 + dt);
    mics.forEach((m) => {
      if (m.missing) { m.voiced = false; m.hit = false; return; }
      const p = parts[m.part];
      const line = activeLine(p, t), note = activeNote(line, t);
      const silent = m.silent.some(([a, b]) => t >= a && t < b);
      m.voiced = !!line && !silent;
      if (m.voiced) {
        const wob = (1 - m.skill) * (3.2 * Math.sin(t * 1.7 + m.i * 2.1) + 1.6 * Math.sin(t * 5.3 + m.i));
        const target = (note ? note.pitch + S.key : m.pitch) + wob;
        m.pitch += (target - m.pitch) * Math.min(1, dt * 14);
      }
      m.hit = false;
      if (m.voiced && note && note.type !== 'F') {
        m.hit = note.type === 'R' || Math.abs(m.pitch - (note.pitch + S.key)) <= m.tolerance;
        if (m.hit) {
          const h = note.hits[m.n] || (note.hits[m.n] = []);
          const last = h[h.length - 1];
          if (last && t - last[1] < 0.06) last[1] = t; else h.push([t - dt, t]);
          /* Scoring waits for the furthest point reached, so seeking back can never raise a score. */
          if (t >= S.scoreFrom) {
            m.score = Math.min(10000, m.score + dt * (note.type === 'G' ? p.ptsGold : p.ptsReg));
            m.lineHit += dt;
          }
          if (!fast && Math.random() < (note.type === 'G' ? 0.5 : 0.1)) spark(m, note);
        }
      }
      if (m.voiced) { m.lineVoiced += dt; m.quiet = false; m.trail.push({ t, p: m.pitch }); }
      while (m.trail.length && t - m.trail[0].t > 0.55) m.trail.shift();
      p.lines.forEach((l) => {
        if (l.end > t0 && l.end <= t && t >= S.scoreFrom) {
          const dur = l.notes.filter((n) => n.type !== 'F').reduce((a, n) => a + n.end - n.start, 0);
          endLine(m, m.lineHit / dur, m.lineVoiced < 0.05, fast);
          m.lineHit = 0; m.lineVoiced = 0;
        }
      });
    });
    if (t >= SONG_END) finish();
  }

  function endLine(m, ratio, wasQuiet, fast) {
    if (wasQuiet) m.quiet = true;
    const word = ratio >= 0.95 ? 'Perfect!' : ratio >= 0.75 ? 'Great!' : ratio >= 0.5 ? 'Good' : null;
    if (word && !fast) { m.popWord = word; m.popUntil = S.t + 1.6; m.popId++; }
  }

  function spark(m, note) {
    const r = lanes.find((x) => x.pm.includes(m));
    if (!r) return;
    S.particles.push({ lane: r, c: note.type === 'G' ? '#FFC94D' : '#FFFFFF', x: r.now + 22, y: yOf(r, m.pitch), vx: 30 + Math.random() * 120, vy: (Math.random() - 0.5) * 180, life: 0.5 });
  }

  /* ---------- Highway ---------- */
  const cv = $('cv'), ctx = cv.getContext('2d');
  let k = 1;
  const WINDOW_SEMITONES = 14;

  /* Line window: about an octave around the current line. It glides only between lines. */
  function windowCenter(p) { return p.win == null ? 58 + S.key : p.win; }
  function yOf(r, pitch) {
    const c = windowCenter(r.part);
    const pad = r.laneH * 0.09 + 8;
    const y = r.laneY + r.laneH - pad - ((pitch - (c - WINDOW_SEMITONES / 2)) / WINDOW_SEMITONES) * (r.laneH - pad * 2);
    return clamp(y, r.laneY + 6, r.laneY + r.laneH - 6);
  }
  function updateWindow(p, dt) {
    const l = activeLine(p, S.t) || nextLine(p, S.t);
    if (!l) return;
    const ps = l.notes.map((n) => n.pitch + S.key);
    const target = (Math.min(...ps) + Math.max(...ps)) / 2;
    if (p.win == null) p.win = target;
    if (!activeLine(p, S.t)) p.win += (target - p.win) * Math.min(1, dt * 4);
  }
  function capsule(x, y, w, h) { ctx.beginPath(); ctx.roundRect(x, y - h / 2, Math.max(h, w), h, h / 2); }

  function drawNote(r, n, pm, dim) {
    const x = r.now + (n.start - S.t) * r.pps, w = (n.end - n.start) * r.pps;
    if (x + w < r.x - 20 || x > r.x + r.w + 20) return;
    const h = clamp(r.laneH * 0.14, 30, 38), y = yOf(r, n.pitch + S.key);
    const past = n.end < S.t, gold = n.type === 'G', free = n.type === 'F';
    const anyHit = pm.some((m) => n.hits[m.n]);
    ctx.save();
    if (dim) ctx.globalAlpha = 0.5;
    capsule(x, y, w, h);
    /* Over a visible video an empty note needs a dark body of its own. */
    ctx.fillStyle = gold ? 'rgba(70,48,0,.62)' : 'rgba(13,11,20,.55)';
    ctx.fill();
    /* Bands: one horizontal band per mic in the lane, filled in that mic's color where it hit. */
    ctx.save();
    capsule(x, y, w, h); ctx.clip();
    const bandH = h / (pm.length || 1);
    pm.forEach((m, row) => {
      (n.hits[m.n] || []).forEach(([a, b]) => {
        const ax = r.now + (a - S.t) * r.pps, bx = r.now + (Math.min(b, S.t) - S.t) * r.pps;
        ctx.fillStyle = m.color;
        ctx.fillRect(ax, y - h / 2 + row * bandH, bx - ax, bandH);
      });
    });
    ctx.restore();
    capsule(x, y, w, h);
    ctx.lineWidth = 3;
    ctx.setLineDash(free ? [8, 8] : []);
    ctx.strokeStyle = gold ? '#FFC94D' : past && !anyHit && !free ? 'rgba(245,242,250,.5)' : free ? 'rgba(245,242,250,.6)' : '#F5F2FA';
    ctx.stroke();
    ctx.setLineDash([]);
    /* 20 px is the app's minimum, so a syllable longer than its note runs past the ends instead of shrinking. */
    const word = n.text.trim();
    ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.font = '800 ' + (h >= 36 ? 24 : h >= 32 ? 22 : 20) + 'px Manrope';
    ctx.lineJoin = 'round'; ctx.lineWidth = 4; ctx.strokeStyle = 'rgba(13,11,20,.95)';
    ctx.strokeText(word, x + w / 2, y + 1);
    ctx.fillStyle = '#F5F2FA';
    ctx.fillText(word, x + w / 2, y + 1);
    if (gold) drawStar(x + w - 2, y - h / 2 - 12, 11);
    ctx.restore();
  }
  function drawStar(x, y, r) {
    ctx.beginPath();
    for (let i = 0; i < 10; i++) {
      const a = -Math.PI / 2 + (i * Math.PI) / 5, rr = i % 2 ? r * 0.45 : r;
      ctx[i ? 'lineTo' : 'moveTo'](x + Math.cos(a) * rr, y + Math.sin(a) * rr);
    }
    ctx.closePath(); ctx.fillStyle = '#FFC94D'; ctx.fill();
  }

  function drawLane(r, dt) {
    const pm = r.pm.filter((m) => !m.missing);
    ctx.save();
    ctx.beginPath(); ctx.roundRect(r.x, r.laneY, r.w, r.laneH, r.laneH < 120 ? 20 : 32);
    ctx.fillStyle = 'rgba(13,11,20,.14)'; ctx.fill();
    ctx.strokeStyle = 'rgba(245,242,250,.2)'; ctx.lineWidth = 1; ctx.stroke();
    ctx.clip();
    /* The now line is ink: guidelines keep lime away from decoration. */
    ctx.fillStyle = 'rgba(245,242,250,.6)'; ctx.fillRect(r.now - 1.5, r.laneY, 3, r.laneH);
    r.part.lines.forEach((l) => { if (l.end > S.t - 2 && l.start < S.t + 6) l.notes.forEach((n) => drawNote(r, n, r.pm, r.kind === 'dim')); });

    /* The pointer's disc is centered on the now line, with its tip ahead of it. */
    const R = r.laneH < 200 ? 13 : r.laneH < 320 ? 15 : 18;
    pm.forEach((m) => {
      if (m.trail.length < 2) return;
      ctx.lineWidth = r.laneH < 200 ? 5 : 7; ctx.lineCap = 'round'; ctx.strokeStyle = m.color;
      for (let i = 1; i < m.trail.length; i++) {
        const a = m.trail[i - 1], b = m.trail[i];
        if (b.t - a.t > 0.1) continue;
        ctx.globalAlpha = 0.75 * (1 - (S.t - b.t) / 0.55);
        ctx.beginPath();
        ctx.moveTo(r.now + (a.t - S.t) * r.pps + m.xOff, yOf(r, a.p));
        ctx.lineTo(r.now + (b.t - S.t) * r.pps + m.xOff, yOf(r, b.p));
        ctx.stroke();
      }
      ctx.globalAlpha = 1;
    });

    S.particles.forEach((q) => { if (q.lane === r) { ctx.globalAlpha = q.life / 0.5; ctx.fillStyle = q.c; ctx.beginPath(); ctx.arc(q.x, q.y, 3.5, 0, 7); ctx.fill(); } });
    ctx.globalAlpha = 1;

    /* Pointers at the same height fan out to the left, so each color stays visible. */
    const sorted = [...pm].sort((a, b) => yOf(r, a.pitch) - yOf(r, b.pitch));
    let cluster = 0, lastY = -999;
    sorted.forEach((m) => {
      const y = yOf(r, m.pitch);
      cluster = y - lastY < R * 1.5 ? cluster + 1 : 0;
      lastY = y;
      /* A crowded half-width lane overlaps pointers rather than losing them past the lane's edge. */
      const want = Math.max(-cluster * R * 1.7, -(r.now - r.x - R * 2));
      m.xOff += (want - m.xOff) * Math.min(1, dt * 10);
    });
    pm.forEach((m) => {
      /* Kept whole inside the lane, even when the singer's pitch is out of its range. */
      drawPointer(r.now + m.xOff, clamp(yOf(r, m.pitch), r.laneY + R + 5, r.laneY + r.laneH - R - 5), R, m.color, m.hit, !m.voiced);
    });
    ctx.restore();
  }
  /* Color only, no number: a disc with a white rim that points at the incoming notes. */
  function drawPointer(cx, y, R, color, lit, idle) {
    const tipX = cx + R * 1.55, a = Math.acos(1 / 1.55);
    const path = () => { ctx.beginPath(); ctx.arc(cx, y, R, a, -a); ctx.lineTo(tipX, y); ctx.closePath(); };
    ctx.save();
    ctx.lineJoin = 'round';
    path(); ctx.lineWidth = 7; ctx.strokeStyle = 'rgba(13,11,20,.55)'; ctx.stroke();
    if (lit) { ctx.shadowColor = '#FFFFFF'; ctx.shadowBlur = 16; }
    /* Idle is darker and greyer but fully opaque, so nothing behind it shows through. */
    path(); ctx.lineWidth = 3.5; ctx.strokeStyle = idle ? '#8A8694' : '#FFFFFF'; ctx.stroke();
    ctx.shadowBlur = 0;
    path(); ctx.fillStyle = color; ctx.fill();
    if (idle) { path(); ctx.fillStyle = 'rgba(30,27,38,.62)'; ctx.fill(); }
    ctx.restore();
  }

  function draw(dt) {
    ctx.setTransform(k, 0, 0, k, 0, 0);
    ctx.clearRect(0, 0, 1920, 1080);
    S.particles.forEach((q) => { q.x += q.vx * dt; q.y += q.vy * dt; q.life -= dt; });
    S.particles = S.particles.filter((q) => q.life > 0);
    parts.forEach((p) => updateWindow(p, dt));
    lanes.forEach((r) => drawLane(r, dt));
    drawOverview();
  }

  /* Whole-song overview: rounded blocks for each sung stretch, all parts merged. What has passed is solid,
     what is coming is faint, gold marks gold notes, and the marker is where the song is now. */
  const xOfSong = (t) => X0 + (t / SONG_END) * W;
  function phrases() {
    const all = parts.flatMap((p) => p.lines).map((l) => [l.start, l.end]).sort((a, b) => a[0] - b[0]);
    const out = [];
    all.forEach(([a, b]) => { const last = out[out.length - 1]; if (last && a - last[1] < 0.25) last[1] = Math.max(last[1], b); else out.push([a, b]); });
    return out;
  }
  function drawOverview() {
    const now = xOfSong(S.t), inset = 3, h = OV_H - inset * 2;
    const blocks = () => { ctx.beginPath(); phrases().forEach(([a, b]) => ctx.roundRect(xOfSong(a), OV_Y + inset, Math.max(4, xOfSong(b) - xOfSong(a)), h, h / 2)); };
    ctx.save();
    ctx.beginPath(); ctx.roundRect(X0, OV_Y, W, OV_H, OV_H / 2);
    ctx.fillStyle = 'rgba(13,11,20,.68)'; ctx.fill();
    ctx.clip();
    blocks(); ctx.fillStyle = 'rgba(245,242,250,.38)'; ctx.fill();
    ctx.save(); ctx.beginPath(); ctx.rect(X0, OV_Y, now - X0, OV_H); ctx.clip(); blocks(); ctx.fillStyle = '#F5F2FA'; ctx.fill(); ctx.restore();
    parts.flatMap((p) => p.lines.flatMap((l) => l.notes)).filter((n) => n.type === 'G').forEach((n) => {
      ctx.fillStyle = n.start < S.t ? '#FFC94D' : 'rgba(255,201,77,.62)';
      ctx.fillRect(xOfSong(n.start), OV_Y + inset, Math.max(3, xOfSong(n.end) - xOfSong(n.start)), h);
    });
    ctx.restore();
    ctx.fillStyle = 'rgba(13,11,20,.85)'; ctx.fillRect(now - 3.5, OV_Y - 4, 7, OV_H + 8);
    ctx.fillStyle = '#FFFFFF'; ctx.fillRect(now - 2, OV_Y - 3, 4, OV_H + 6);
  }

  /* ---------- Lyrics ---------- */
  function sylHtml(l) { return l.notes.map((n) => '<span class="syl">' + esc(n.text) + '<span style="width:0%" aria-hidden="true">' + esc(n.text) + '</span></span>').join(''); }
  const currentGap = () => gaps.find((g) => S.t >= g.start && S.t < g.end) || null;

  function lyrics() {
    const gap = currentGap();
    /* The title belongs to the song, not to a part. It shows for the first 4 s only, and earlier if the first line needs the space. */
    const titleUp = gap && gap.kind === 'intro' && S.t < 4 && gap.end - S.t > 1 && S.mode === 'sing';
    $('title').classList.toggle('on', !!titleUp);
    rows.forEach((r) => {
      const p = r.part, act = activeLine(p, S.t), nx = nextLine(p, S.t);
      let mode, key, html;
      const prev = [...p.lines].reverse().find((l) => l.end <= S.t);
      if (act) { mode = 'line'; key = 'l' + act.start; html = sylHtml(act); }
      else if (gap && gap.kind === 'outro') { mode = 'blank'; key = 'o'; html = ''; }
      /* No countdown text: the upcoming line appears, and the lead-in dots count its last three seconds. */
      else if (gap && nx && nx.start === gap.end && gap.end - S.t <= 5) { mode = 'up'; key = 'u' + nx.start; html = sylHtml(nx); }
      else if (gap) { mode = 'blank'; key = 'g'; html = ''; }
      else if (nx) { mode = 'up'; key = 'u' + nx.start; html = sylHtml(nx); }
      else { mode = 'blank'; key = 'e'; html = ''; }
      if (r.lkey !== key) {
        r.lkey = key;
        r.mainEl.innerHTML = '<div class="leads"><i></i><i></i><i></i></div><p class="ln ' + (mode === 'line' ? '' : mode) + '">' + html + '</p>';
        r.dots = r.mainEl.querySelectorAll('.leads i');
        r.syls = mode === 'line' ? (act.notes.map((n, i) => ({ n, el: r.mainEl.querySelectorAll('.syl>span')[i] }))) : null;
      }
      if (r.syls) r.syls.forEach(({ n, el }) => { el.style.width = Math.round(clamp((S.t - n.start) / (n.end - n.start), 0, 1) * 100) + '%'; });
      /* Lead-in dots count the last three seconds before a line that follows a rest. */
      const rest = nx && !act ? nx.start - (prev ? prev.end : 0) : 0;
      const left = nx && !act ? nx.start - S.t : 99;
      const lead = rest >= 3 && left <= 3 && mode === 'up' ? Math.ceil(left) : 0;
      r.dots.forEach((d, i) => d.classList.toggle('on', 3 - i <= lead));
      let text = '';
      if (act) text = nx ? nx.text : '';
      else if (mode === 'up') { const after = p.lines[p.lines.indexOf(nx) + 1]; text = after ? after.text : ''; }
      else if (nx && gap && gap.kind !== 'outro' && !titleUp) text = nx.text;
      if (r.nkey !== text) { r.nkey = text; r.nxEl.textContent = text; }
    });
    const offered = gap && S.mode === 'sing' && (gap.kind === 'outro' || gap.end - S.t > 4);
    const sk = $('skip');
    sk.classList.toggle('on', !!offered);
    if (offered) {
      const glyph = cfg.device === 'pad' ? 'A' : 'Enter';
      const k2 = glyph + gap.label;
      if (sk.dataset.k !== k2) { sk.dataset.k = k2; sk.innerHTML = '<span class="gl pri">' + glyph + '</span>' + gap.label; }
    }
  }

  /* ---------- Score bar ---------- */
  function scoreBar() {
    mics.forEach((m) => {
      const e = m.el;
      if (m.missing) { e.sc.textContent = 'Not scored'; e.sc.classList.add('ns'); }
      else { e.sc.classList.remove('ns'); e.sc.classList.toggle('max', m.score >= 9995); e.sc.textContent = (Math.round(m.score / 10) * 10).toLocaleString('en-US'); }
      e.card.classList.toggle('dim', m.quiet || m.missing);
      const live = m.popWord && S.t < m.popUntil;
      if (!live) m.popWord = null;
      /* The word sits beside the score, so it never covers the name. */
      const key = live ? m.popId : '';
      if (e.rate.dataset.k !== String(key)) {
        e.rate.dataset.k = key;
        e.rate.innerHTML = live ? '<span class="word' + (m.popWord === 'Perfect!' ? ' perfect' : '') + '">' + m.popWord + '</span>' : '';
      }
    });
    $('time').textContent = fmt(S.t * (SHOWN_LENGTH / SONG_END)) + ' / ' + fmt(SHOWN_LENGTH);
    const left = S.countUntil - S.t, ci = $('ci');
    ci.classList.toggle('on', left > 0 && S.mode === 'sing');
    if (left > 0) ci.textContent = Math.ceil(left);
  }

  /* ---------- Pause, dialogs and stand-ins ---------- */
  const signed = (v) => (v > 0 ? '+' + v : v === 0 ? '0' : '−' + Math.abs(v));
  function pauseItems() {
    const it = [{ id: 'resume', label: 'Resume', pri: true }, { id: 'restart', label: 'Restart song' }, { id: 'key', label: 'Key', type: 'step' }];
    /* Only when the song has a separate vocal track. One saved level for all songs. */
    if (cfg.guide === 'yes') it.push({ id: 'vol', label: 'Guide vocal', type: 'vol' });
    it.push({ id: 'end', label: 'End song' }, { id: 'quit', label: 'Quit to library' });
    return it;
  }  function dialog() {
    if (S.mode === 'pause') return { title: 'Paused', sub: TITLE + ' · ' + ARTIST, items: pauseItems(), note: true };
    if (S.mode === 'confirmQuit') return { title: 'Quit without saving scores?', items: [{ id: 'cancel', label: 'Keep singing', pri: true }, { id: 'doQuit', label: 'Quit to library' }] };
    if (S.mode === 'confirmRestart') return { title: 'Restart the song?', sub: 'Scores so far are lost.', items: [{ id: 'cancel', label: 'Keep singing', pri: true }, { id: 'doRestart', label: 'Restart song' }] };
    if (S.mode === 'autoMic') {
      const a = S.autoInfo, back2 = !mics.find((m) => m.n === a.n).missing;
      return back2
        ? { title: 'Mic ' + a.n + ' is back', sub: 'Scoring continues on Mic ' + a.n + '.', long: true, items: [{ id: 'resume', label: 'Continue', pri: true }, { id: 'end', label: 'End song' }] }
        : { title: 'Mic ' + a.n + ' disconnected', sub: 'Plug it back in or continue without it.', long: true, items: [{ id: 'resume', label: 'Continue without Mic ' + a.n, pri: true }, { id: 'end', label: 'End song' }] };
    }
    if (S.mode === 'autoOut') return { title: 'No sound output', sub: 'The speakers or TV stopped responding. Check the connection, then try again.', long: true, items: [{ id: 'resume', label: 'Try again', pri: true }, { id: 'end', label: 'End song' }] };
    return null;
  }
  function renderOverlay() {
    const d = dialog(), ov = $('ov'), hb = $('hb2');
    ov.classList.toggle('on', !!d);
    hb.classList.toggle('on', !!d);
    if (!d) return;
    S.focus = clamp(S.focus, 0, d.items.length - 1);
    const left = '<svg viewBox="0 0 24 24"><path d="M15 6l-6 6 6 6"/></svg>', right = '<svg viewBox="0 0 24 24"><path d="M9 6l6 6-6 6"/></svg>';
    const row = (it, i) => {
      const cls = 'it' + (it.pri ? ' pri' : '') + (i === S.focus && !S.wasMouse ? ' foc' : '') + (it.type ? ' row' : '');
      let body = esc(it.label);
      if (it.type === 'step') body = '<span>' + it.label + '</span><span class="step">' + left + '<b>' + signed(S.pendKey) + '</b>' + right + '</span>';
      if (it.type === 'vol') body = '<span>' + it.label + '</span><span class="step">' + left + '<span class="vol"><i style="width:' + S.vol + '%"></i></span>' + right + '</span>';
      return '<div class="' + cls + '" data-i="' + i + '" role="button">' + body + '</div>';
    };
    const note = d.note ? '<div class="mnote">' + (S.pendKey !== S.key ? 'The new key applies when you resume, from the start of this line.' : '') + '</div>' : '';
    ov.innerHTML = '<div class="menu"><h2>' + esc(d.title) + '</h2>' + (d.sub ? '<p class="sub' + (d.long ? ' long' : '') + '">' + esc(d.sub) + '</p>' : '') + d.items.map(row).join('') + note + '</div>';
    ov.querySelectorAll('.it').forEach((el) => {
      el.onmousemove = () => { const i = +el.dataset.i; if (S.focus !== i || !S.wasMouse) { S.focus = i; S.wasMouse = true; renderOverlay(); } };
      el.onclick = (e) => {
        const it = dialog().items[+el.dataset.i];
        if (it.type) { const b = el.getBoundingClientRect(); change(it, e.clientX > b.left + b.width * 0.75 ? 1 : -1); } else act(it.id);
      };
    });
    ov.oncontextmenu = (e) => { e.preventDefault(); back(); };
    const pad = cfg.device === 'pad', cur = d.items[S.focus];
    const hints = [[pad ? 'A' : 'Enter', 'Select', true]];
    if (cur && cur.type) hints[0] = [pad ? '◂ ▸' : '← →', 'Change', false];
    hints.push([pad ? 'B' : 'Esc', S.mode === 'pause' ? 'Resume' : S.mode.startsWith('confirm') ? 'Cancel' : 'Continue', false]);
    hb.innerHTML = hints.map(([g, t, p]) => '<span class="hint"><span class="gl' + (p ? ' pri' : '') + '">' + g + '</span>' + t + '</span>').join('');
  }
  function change(it, dir) {
    if (it.type === 'step') S.pendKey = clamp(S.pendKey + dir, -6, 6);
    if (it.type === 'vol') S.vol = clamp(S.vol + dir * 10, 0, 100);
    renderOverlay();
  }
  /* Focus starts on the primary item. */
  function setMode(m) {
    S.mode = m;
    const d = dialog();
    S.focus = d ? Math.max(0, d.items.findIndex((it) => it.pri)) : 0;
    renderOverlay();
  }
  function pause() { if (S.mode !== 'sing') return; S.pendKey = S.key; setMode('pause'); }
  function trimFillsAfter(to) {
    parts.forEach((p) => p.lines.forEach((l) => l.notes.forEach((n) => {
      Object.keys(n.hits).forEach((id) => { n.hits[id] = n.hits[id].map(([a, b]) => [a, Math.min(b, to)]).filter(([a, b]) => b > a); if (!n.hits[id].length) delete n.hits[id]; });
    })));
  }
  /* Resume: the song goes back to just before the current line and plays a 3 s count-in over it.
     Scoring stays off until the song reaches the furthest point it had reached. */
  function resume() {
    const at = S.t;
    const act2 = parts.map((p) => activeLine(p, at)).filter(Boolean);
    const from = act2.length ? Math.min(...act2.map((l) => l.start)) : at;
    /* Pausing during a count-in restarts that same count-in instead of creeping further back. */
    const to = S.t < S.countUntil ? S.countUntil - 3 : Math.max(0, from - 3);
    if (S.key !== S.pendKey) { S.key = S.pendKey; parts.forEach((p) => { p.win = null; }); }
    trimFillsAfter(to);
    mics.forEach((m) => { m.trail = []; });
    S.scoreFrom = Math.max(S.scoreFrom, at); S.t = to; S.countUntil = to + 3;
    setMode('sing');
  }
  function stand(title, body, label) {
    S.mode = 'stand'; renderOverlay();
    const el = $('stand');
    el.classList.add('on');
    el.innerHTML = '<h2>' + esc(title) + '</h2><p>' + body + '</p><div class="it pri foc" id="again">' + esc(label) + '</div>';
    $('again').onclick = restart;
  }
  function finish() {
    const list = [...mics].sort((a, b) => b.score - a.score).map((m) => esc(m.name) + ' · ' + (m.missing ? 'not scored' : (Math.round(m.score / 10) * 10).toLocaleString('en-US'))).join('<br>');
    stand('Results', list + '<br><br>Stand-in. The Results spec (bd-p2.10) decides this screen.', 'Sing again');
  }
  function act(id) {
    if (id === 'resume') resume();
    if (id === 'restart') setMode('confirmRestart');
    if (id === 'end') finish();
    if (id === 'quit') setMode('confirmQuit');
    if (id === 'cancel') setMode('pause');
    if (id === 'doQuit') stand('Library', 'Stand-in. Nothing was saved.', 'Sing again');
    if (id === 'doRestart') restart();
  }
  function back() {
    if (S.mode === 'pause' || S.mode === 'autoMic' || S.mode === 'autoOut') resume();
    else if (S.mode.startsWith('confirm')) setMode('pause');
  }
  function skip() {
    const g = currentGap();
    if (!g || S.mode !== 'sing') return;
    if (g.kind === 'outro') return finish();
    if (g.end - S.t > 4) seekTo(g.end - 3);
  }
  /* Left/Right and clicks on the overview. Going forward gives up the notes skipped. Going back draws pointers
     but earns nothing new until the song passes the furthest point reached, so seeking can never raise a score. */
  function seekTo(target) {
    if (S.mode !== 'sing') return;
    const to = clamp(target, 0, SONG_END - 0.01), from = S.t;
    if (to < from) trimFillsAfter(to);
    mics.forEach((m) => { m.trail = []; m.lineHit = 0; m.lineVoiced = 0; });
    parts.forEach((p) => { p.win = null; });
    S.scoreFrom = Math.max(S.scoreFrom, from);
    S.t = to; S.countUntil = 0;
    if (vid.duration) vid.currentTime = clamp(vid.currentTime + (to - from), 0, vid.duration);
  }
  function moveFocus(dy, dx) {
    const d = dialog(); if (!d) return;
    S.wasMouse = false;
    const it = d.items[S.focus];
    if (dx) { if (it.type) change(it, dx); else renderOverlay(); return; }
    S.focus = clamp(S.focus + dy, 0, d.items.length - 1);
    renderOverlay();
  }
  function confirmNow() {
    if (S.mode === 'sing') return skip();
    if (S.mode === 'stand') return restart();
    const d = dialog(); if (!d) return;
    const it = d.items[S.focus];
    if (!it.type) act(it.id);
  }

  /* ---------- Input ---------- */
  function device(d) { if (cfg.device !== d) { cfg.device = d; renderTop(); renderOverlay(); } }
  addEventListener('keydown', (e) => {
    if (e.target.tagName === 'BUTTON' && (e.key === 'Enter' || e.key === ' ')) e.target.blur();
    const key = e.key, dialogOpen = S.mode !== 'sing' && S.mode !== 'stand';
    if (key === 'h' || key === 'H') return toggleBar();
    if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', ' ', 'Enter', 'Escape', 'Backspace', 'p', 'P'].indexOf(key) < 0) return;
    e.preventDefault();
    device('kb');
    if (S.mode === 'sing') {
      if (key === 'Escape' || key === 'Backspace' || key === ' ' || key === 'p' || key === 'P') pause();
      if (key === 'Enter') skip();
      if (key === 'ArrowLeft') seekTo(S.t - 5);
      if (key === 'ArrowRight') seekTo(S.t + 5);
      return;
    }
    if (dialogOpen) {
      if (key === 'ArrowUp') moveFocus(-1, 0);
      if (key === 'ArrowDown') moveFocus(1, 0);
      if (key === 'ArrowLeft') moveFocus(0, -1);
      if (key === 'ArrowRight') moveFocus(0, 1);
      if (key === 'Escape' || key === 'Backspace') back();
      if (S.mode === 'pause' && (key === ' ' || key === 'p' || key === 'P')) resume();
    }
    if (key === 'Enter') confirmNow();
  });
  const padPrev = {};
  function pollPad() {
    const pad = (navigator.getGamepads ? [...navigator.getGamepads()] : []).find(Boolean);
    if (!pad) return;
    const press = (i) => { const on = pad.buttons[i] && pad.buttons[i].pressed, was = padPrev[i]; padPrev[i] = on; return on && !was; };
    const a = press(0), b = press(1), menu = press(9), up = press(12), down = press(13), left = press(14), right = press(15);
    if (a || b || menu || up || down || left || right) device('pad');
    if (S.mode === 'sing') {
      if (b || menu) pause();
      if (a) skip();
      if (left) seekTo(S.t - 5);
      if (right) seekTo(S.t + 5);
      return;
    }
    if (a) confirmNow();
    if (b || menu) back();
    if (up) moveFocus(-1, 0);
    if (down) moveFocus(1, 0);
    if (left) moveFocus(0, -1);
    if (right) moveFocus(0, 1);
  }
  $('skip').onclick = skip;
  $('ovhit').onclick = (e) => { const b = e.currentTarget.getBoundingClientRect(); seekTo(((e.clientX - b.left) / b.width) * SONG_END); };

  /* ---------- Review bar ---------- */
  const GROUPS = [
    ['Parts', 'parts', [[1, '1'], [2, '2'], [3, '3']]],
    ['Mics', 'mics', [[1, '1'], [2, '2'], [4, '4'], [8, '8']]],
    ['Lanes (setting)', 'lanes', [['part', 'Per part'], ['mic', 'Per mic']]],
    ['Part B has no mic', 'emptyB', [['off', 'No'], ['on', 'Yes']]],
    ['Test video', 'vid', [['4x3', '4:3'], ['1x1', 'Square'], ['wide', 'Wide'], ['none', 'None']]],
    ['Song has guide vocal', 'guide', [['yes', 'Yes'], ['no', 'No']]],
    ['Glyphs', 'device', [['pad', 'Pad'], ['kb', 'Keyboard']]],
  ];
  const REBUILD = new Set(['parts', 'mics', 'emptyB', 'lanes']);
  const JUMPS = [['Intro', 2], ['Verse', 22], ['Break', 46], ['Chorus', 70], ['Outro', 92]];
  function renderTop() {
    const top = $('top');
    top.innerHTML = GROUPS.map(([label, key, opts]) => {
      const disabled = (key === 'emptyB' && cfg.parts < 2);
      return '<div class="grp"><b>' + label + '</b>' + opts.map(([v, t]) => '<button data-k="' + key + '" data-v="' + v + '"' + (disabled ? ' disabled' : '') + ' class="' + (String(cfg[key]) === String(v) ? 'on' : '') + '">' + t + '</button>').join('') + '</div>';
    }).join('') +
      '<div class="grp"><b>Jump</b>' + JUMPS.map(([t, at]) => '<button data-j="' + at + '">' + t + '</button>').join('') + '</div>' +
      '<div class="grp"><b>Try</b><button data-e="unplug">Unplug Mic 2</button><button data-e="plug">Plug it back</button><button data-e="out">Output fails</button></div>' +
      '<div class="grp"><b>Video</b><button data-v2="-30">−30 s</button><button data-v2="30">+30 s</button><button data-v2="pick">Choose video</button></div>' +
      '<div class="grp"><button data-v2="hide">Hide this bar (H)</button><button data-v2="full">Full screen</button></div>' +
      '<span id="status"></span>';
    top.querySelectorAll('button').forEach((b) => {
      b.onclick = () => {
        b.blur();
        if (b.dataset.k) { const k2 = b.dataset.k, raw = b.dataset.v; cfg[k2] = isNaN(+raw) ? raw : +raw; if (REBUILD.has(k2)) rebuildKeep(); applyVisual(); renderTop(); renderOverlay(); }
        if (b.dataset.j) jump(+b.dataset.j);
        if (b.dataset.e) event(b.dataset.e);
        if (b.dataset.v2) videoCommand(b.dataset.v2);
      };
    });
    fitAll();
  }
  const vid = $('vid');
  let barHidden = false;
  function toggleBar() { barHidden = !barHidden; $('top').style.display = barHidden ? 'none' : ''; fitAll(); }
  function useVideoFile(file) { if (file) { hasVideo = true; loadedVid = cfg.vid; vid.src = URL.createObjectURL(file); applyVisual(); renderTop(); } }
  function videoCommand(c) {
    if (c === 'hide') toggleBar();
    if (c === 'full') { if (document.fullscreenElement) document.exitFullscreen(); else document.documentElement.requestFullscreen(); }
    if (c === 'pick') { const inp = document.createElement('input'); inp.type = 'file'; inp.accept = 'video/*'; inp.onchange = () => useVideoFile(inp.files[0]); inp.click(); }
    if (+c) vid.currentTime = clamp(vid.currentTime + +c, 0, vid.duration || 0);
  }
  addEventListener('dragover', (e) => e.preventDefault());
  addEventListener('drop', (e) => { e.preventDefault(); useVideoFile(e.dataTransfer.files[0]); });

  /* Loaded whole because the preview server can't serve part of a file, and a video needs that to seek. */
  let loadedVid = null, hasVideo = false;
  function loadVideo() {
    loadedVid = cfg.vid;
    hasVideo = false;
    if (cfg.vid === 'none') { applyBackground(); return; }
    fetch('local/' + cfg.vid + '.mp4').then((r) => { if (!r.ok) throw new Error('none'); return r.blob(); })
      .then((b) => { hasVideo = true; vid.src = URL.createObjectURL(b); applyBackground(); })
      .catch(() => applyBackground());
  }
  /* The whole picture always shows: the video is fitted, never zoomed. The soft blur fills what it leaves empty. */
  const geo = { w: 1920, h: 1080, pillar: false };
  vid.onloadedmetadata = () => {
    const at = new URLSearchParams(location.hash.slice(1)).get('vt');
    if (at) vid.currentTime = +at;
    const sc = Math.min(1920 / vid.videoWidth, 1080 / vid.videoHeight);
    geo.w = vid.videoWidth * sc; geo.h = vid.videoHeight * sc; geo.pillar = geo.w < 1919;
    vid.style.cssText = 'left:' + (1920 - geo.w) / 2 + 'px;top:' + (1080 - geo.h) / 2 + 'px;width:' + geo.w + 'px;height:' + geo.h + 'px';
    vid.className = geo.pillar ? 'soft-x' : 'soft-y';
    backdropStarted = false;
  };
  const fillc = $('fillc'), fctx = fillc.getContext('2d');
  let backdropStarted = false;
  /* Soft blur: a small copy of the frame, blended into the last one, so a hard cut fades at the sides instead of flashing. */
  function drawBackdrop() {
    if (!hasVideo || vid.readyState < 2 || (vid.paused && backdropStarted)) return;
    const W2 = fillc.width, H2 = fillc.height, vw = vid.videoWidth, vh = vid.videoHeight, s = Math.max(W2 / vw, H2 / vh);
    fctx.save();
    if (backdropStarted) fctx.globalAlpha = 0.05;
    fctx.drawImage(vid, (W2 - vw * s) / 2, (H2 - vh * s) / 2, vw * s, vh * s);
    fctx.restore();
    backdropStarted = true;
  }
  function event(kind) {
    const m = mics.find((x) => x.n === 2);
    if (kind === 'unplug' && m && !m.missing) { m.missing = true; m.trail = []; if (S.mode === 'sing') { S.autoInfo = { n: 2 }; S.pendKey = S.key; setMode('autoMic'); } else renderOverlay(); }
    if (kind === 'plug' && m && m.missing) { m.missing = false; renderOverlay(); }
    if (kind === 'out' && S.mode === 'sing') { S.pendKey = S.key; setMode('autoOut'); }
  }
  /* A song with no video gets its cover, blurred and still. */
  function applyBackground() {
    $('bgf').classList.toggle('on', hasVideo);
    $('bgc').classList.toggle('on', !hasVideo);
  }
  function applyVisual() {
    if (loadedVid !== cfg.vid) loadVideo();
    applyBackground();
  }

  /* ---------- Song control ---------- */
  function fresh() {
    buildChart(); buildMics(); layout(); buildCards();
    S.t = 0; S.key = 0; S.pendKey = 0; S.scoreFrom = 0; S.countUntil = 0; S.particles = [];
  }
  function ff(to) { const dt = 1 / 60; while (S.t < to) step(dt, true); mics.forEach((m) => { m.popWord = null; }); }
  function closeStand() { $('stand').classList.remove('on'); }
  function restart() { closeStand(); fresh(); setMode('sing'); }
  function jump(at) { closeStand(); fresh(); S.mode = 'sing'; ff(at); renderOverlay(); }
  function rebuildKeep() { const at = S.t, mode = S.mode; fresh(); ff(at); S.mode = mode === 'stand' ? 'sing' : mode; closeStand(); }

  function fitAll() {
    const topH = $('top').offsetHeight;
    const fit = $('fit');
    fit.style.top = topH + 'px';
    const w = fit.clientWidth, h = fit.clientHeight;
    const sc = Math.min(w / 1920, h / 1080);
    const s = $('s');
    s.style.transform = 'translate(' + (w - 1920 * sc) / 2 + 'px,' + (h - 1080 * sc) / 2 + 'px) scale(' + sc + ')';
    /* HiDPI canvas: backing store at physical pixels, drawing in stage pixels. */
    k = Math.min(2, sc * (window.devicePixelRatio || 1));
    cv.width = Math.round(1920 * k); cv.height = Math.round(1080 * k);
  }
  addEventListener('resize', fitAll);

  /* ---------- Loop ---------- */
  let last = performance.now();
  function frame(now) {
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    pollPad();
    if (S.mode === 'sing') step(dt, false);
    /* The video stops with the song, as it does in the app. */
    const wantPlay = S.mode === 'sing' && hasVideo;
    if (wantPlay && vid.paused && vid.readyState >= 2) vid.play().catch(() => {});
    if (!wantPlay && !vid.paused) vid.pause();
    drawBackdrop();
    draw(S.mode === 'sing' ? dt : 0);
    lyrics();
    scoreBar();
    const st = $('status');
    if (st) st.textContent = S.t < S.scoreFrom ? 'Re-singing: scoring resumes at ' + fmt(S.scoreFrom * (SHOWN_LENGTH / SONG_END)) : '';
    requestAnimationFrame(frame);
  }

  /* ---------- Start ---------- */
  const hash = new URLSearchParams(location.hash.slice(1));
  Object.keys(cfg).forEach((k2) => { if (hash.has(k2)) { const v = hash.get(k2); cfg[k2] = isNaN(+v) ? v : +v; } });
  applyVisual();
  renderTop();
  fresh();
  if (hash.has('t')) ff(+hash.get('t'));
  if (hash.get('paused')) pause();
  document.fonts && document.fonts.ready.then(fitAll);
  window.__sing = { cfg, S, get mics() { return mics; }, get rows() { return rows; }, get lanes() { return lanes; }, jump, pause, resume, event };
  requestAnimationFrame(frame);
})();
