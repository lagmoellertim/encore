// Settings screen prototype (bd-p2.24). Mics, levels and folders are simulated.
(function () {
  'use strict';
  var $ = function (id) { return document.getElementById(id); };
  function esc(t) { return String(t).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }

  var ICON = {
    mic: 'M12 2a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V5a3 3 0 0 1 3-3z M5 11a7 7 0 0 0 14 0 M12 18v4',
    speaker: 'M4 9h4l5-4v14l-5-4H4z M16 9a4 4 0 0 1 0 6 M19 6a8 8 0 0 1 0 12',
    star: 'm12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z',
    display: 'M3 5h18v12H3z M8 21h8 M12 17v4',
    folder: 'M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z',
    gamepad: 'M6 8h12a4 4 0 0 1 4 4v1a4 4 0 0 1-7 2.6L14 14h-4l-1 1.6A4 4 0 0 1 2 13v-1a4 4 0 0 1 4-4z M7 11v3 M5.5 12.5h3 M16 12h.01 M18 13.5h.01',
    info: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 11v6 M12 7.5h.01',
    back: 'M15 5l-7 7 7 7', forward: 'M9 5l7 7-7 7', plus: 'M12 5v14 M5 12h14', close: 'M6 6l12 12 M18 6L6 18',
    warning: 'M12 3l10 18H2z M12 10v5 M12 18h.01', clock: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z M12 7v5l3 2', check: 'M5 12l5 5 9-10', power: 'M12 3v8 M6.3 7.3a8 8 0 1 0 11.4 0', trash: 'M4 7h16 M9 7V4h6v3 M6 7l1 13h10l1-13', rotate: 'M4 12a8 8 0 1 0 2.3-5.7 M4 4v4h4'
  };
  function icon(n) { return '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="' + ICON[n] + '"/></svg>'; }

  var COLORS = [['red', 'Red', '#FF4D5E'], ['blue', 'Blue', '#5B8CFF'], ['green', 'Green', '#2FD45F'], ['yellow', 'Yellow', '#FFF04D'], ['orange', 'Orange', '#FF8A3D'], ['purple', 'Purple', '#9B6BFF'], ['pink', 'Pink', '#FF8FC0'], ['cyan', 'Cyan', '#35D0F5'], ['white', 'White', '#FFFFFF'], ['grey', 'Grey', '#8E8F99'], ['mint', 'Mint', '#6FEDC4'], ['magenta', 'Magenta', '#F050E6']];
  function hex(c) { return COLORS[c][2]; }

  // Inputs on this machine, grouped by device. Identical devices get "(2)".
  var DEVICES = [
    { id: 'usb-a', name: 'USB Audio Device', inputs: 1 },
    { id: 'usb-b', name: 'USB Audio Device (2)', inputs: 1 },
    { id: 'scarlett', name: 'Scarlett 4i4', inputs: 4 },
    { id: 'wireless', name: 'Wireless Receiver', inputs: 2 },
    { id: 'xusb', name: 'X-USB Mixer', inputs: 32 },
    { id: 'builtin', name: 'MacBook Pro Microphone', inputs: 1 }
  ];
  var SLOTS = [];
  DEVICES.forEach(function (d) { for (var i = 1; i <= d.inputs; i++) SLOTS.push({ dev: d.id, ch: i }); });
  function devOf(id) { return DEVICES.filter(function (d) { return d.id === id; })[0]; }
  function inputName(m) { return devOf(m.dev).name + ' · Input ' + m.ch; }

  var S = {
    device: 'pad', emulate: true, mouse: false,
    sec: 0, zone: 'nav', mem: {}, page: null, pageRow: 0,
    dialog: null, onLib: false,
    set: { music: 100, guide: 50, ui: 80, diff: 1, lanes: 0, ratings: true, video: true, motion: false, confirm: 0, win: 0 },
    mics: [], latency: { 'usb-a': 45, 'usb-b': 45, scarlett: 10, wireless: 30, xusb: 20, builtin: 60 },
    folders: ['~/Music/AuraKaraoke', '~/Music/Karaoke', '/Volumes/Party Drive/Karaoke Backup/UltraStar Songs', '~/Downloads/New songs'],
    folderSongs: [86, 312, 1840, 14], defaultFolder: '~/Music/AuraKaraoke', calibrated: {}, addCount: 0, calWeak: false, base: { 'usb-a': 48, 'usb-b': 52, scarlett: 21, wireless: 37, xusb: 26, builtin: 70 }, scanning: false, scanCount: 0, failNext: false, noFree: false, lit: null
  };
  function setMics(n) {
    S.mics = [];
    for (var i = 0; i < n; i++) S.mics.push({ num: i + 1, dev: SLOTS[i].dev, ch: SLOTS[i].ch, color: i, gain: 100, status: 'ok' });
    S.page = null; S.mem[0] = 0;
  }
  setMics(2);
  function micBy(num) { return S.mics.filter(function (m) { return m.num === num; })[0]; }
  function freeSlots() {
    if (S.noFree) return [];
    return SLOTS.filter(function (s) { return !S.mics.some(function (m) { return m.dev === s.dev && m.ch === s.ch; }); });
  }

  var SECTIONS = [
    { id: 'mics', label: 'Mics', icon: 'mic', help: 'Your mics: add them, set their color and level, and calibrate their latency.' },
    { id: 'audio', label: 'Audio', icon: 'speaker', help: 'How loud the music, the guide vocal and the menu sounds are.' },
    { id: 'gameplay', label: 'Gameplay', icon: 'star', help: 'Difficulty, lanes and the messages you see while singing.' },
    { id: 'display', label: 'Display', icon: 'display', help: 'Music videos, the window and motion.' },
    { id: 'library', label: 'Library', icon: 'folder', help: 'The folders your songs come from. The app’s default folder is ~/Music/AuraKaraoke.' },
    { id: 'about', label: 'About', icon: 'info', help: 'The app’s version.' }
  ];

  // ---------- Rows per section. Kinds: slider, picker, seg, toggle, stepper, color, open, button, folder, text; plus heading and notice (not focusable).
  function save(fn) {
    if (S.failNext) { S.failNext = false; toast("Couldn't save that setting."); render(); return; }
    fn(); render();
  }
  function vol(label, key, help, onChange) {
    return { kind: 'slider', label: label, help: help, get: function () { return S.set[key]; }, min: 0, max: 100, step: 10,
      fmt: function (v) { return key === 'ui' && v === 0 ? 'Off' : v + '%'; },
      put: function (v) { save(function () { S.set[key] = v; if (onChange) onChange(v); }); } };
  }
  function rowsFor(sec) {
    var id = SECTIONS[sec].id, r = [];
    if (id === 'mics' && S.page != null) return micPageRows();
    if (id === 'mics') {
      if (!S.mics.length) r.push({ kind: 'notice', text: 'No mics yet. Add one to sing with it.' });
      S.mics.forEach(function (m) {
        var d = devOf(m.dev);
        r.push({ kind: 'open', mic: m, label: 'Mic ' + m.num, verb: 'Open',
          help: d.name + ', input ' + m.ch + '. Open it to change its color, level or latency.' + (m.status === 'ident' ? ' It needs identifying: open Mic check and sing into it.' : ''),
          act: function () { S.page = m.num; S.pageRow = 0; render(); } });
      });
      var conn = S.mics.filter(function (m) { return m.status !== 'missing'; }).length;
      r.push({ kind: 'open', label: 'Add a mic', plus: true, verb: 'Open', help: 'Choose a free input, or sing into the mic to find it.', act: function () { openChooser(null); } });
      r.push({ kind: 'action', label: 'Calibrate latency', icon: 'clock', dim: !conn, help: 'Measure how late every mic hears the music, so your singing lines up. Takes about 10 seconds.',
        act: function () { if (!conn) { toast('Add a mic first.'); return; } openCalib(); } });
    } else if (id === 'audio') {
      r.push(vol('Music volume', 'music', 'How loud the song plays. The guide vocal is set in the pause menu.'));
      r.push(vol('UI sounds', 'ui', 'Sounds when you move around and choose.'));
    } else if (id === 'gameplay') {
      r.push({ kind: 'seg', label: 'Difficulty', opts: ['Easy', 'Normal', 'Hard'], help: 'For every singer, until Get Ready lets each singer choose.',
        get: function () { return S.set.diff; }, put: function (v) { save(function () { S.set.diff = v; }); } });
      r.push({ kind: 'picker', label: 'Lanes', opts: ['Per part', 'Per mic'], help: 'One lane per part of the song, or one per mic.',
        get: function () { return S.set.lanes; }, put: function (v) { save(function () { S.set.lanes = v; }); } });
      r.push(tog('Line rating messages', 'ratings', 'Good, Great! and Perfect! after each line.'));
    } else if (id === 'display') {
      r.push(tog('Music videos', 'video', "Play a song's video behind the lyrics when it has one."));
      r.push({ kind: 'picker', label: 'Window mode', opts: ['Windowed', 'Fullscreen'], help: 'Fullscreen covers the whole display, without borders.',
        get: function () { return S.set.win; }, put: function (v) { save(function () { S.set.win = v; toast(v ? 'The window would go fullscreen now.' : 'The window would return to its size.', true); }); } });
      r.push(tog('Reduce motion', 'motion', 'Fewer animations and no zooming focus.'));
    } else if (id === 'library') {
      r.push({ kind: 'heading', text: 'Song folders' });
      if (!S.folders.length) r.push({ kind: 'notice', text: 'No song folders yet. Add the folder your songs are in.' });
      S.folders.forEach(function (f, i) {
        r.push({ kind: 'folder', label: f, path: f, sub: S.folderSongs[i].toLocaleString('en') + ' songs' + (f === S.defaultFolder ? ' · Default' : ''),
          help: S.folderSongs[i].toLocaleString('en') + ' songs. ' + (S.device === 'pad' ? 'Press X to remove the folder.' : 'Press F to remove the folder.'), act: function () { confirmRemoveFolder(i); } });
      });
      r.push({ kind: 'action', label: 'Add folder', icon: 'plus', help: 'Pick a folder with UltraStar songs. Its subfolders are included.',
        act: function () {
          var f = '~/Music/Duets';
          if (S.folders.indexOf(f) >= 0) { toast('That folder is already in your library.'); return; }
          S.folders.push(f); S.folderSongs.push(48); S.mem[S.sec] = (S.mem[S.sec] || 0) + 1;
          toast('System folder dialog (stand-in): added ~/Music/Duets. Adding it again shows the duplicate toast.', true); render();
        } });
      r.push({ kind: 'action', label: 'Rescan library', icon: 'rotate', inert: S.scanning,
        detail: S.scanning ? 'Scanning… ' + S.scanCount.toLocaleString('en') + ' songs' : '',
        help: 'Look for songs added, changed or removed in your folders.', act: rescan });
    } else if (id === 'about') {
      r.push({ kind: 'text', label: 'Version', detail: 'AuraKaraoke 0.4.0' });
    }
    return r;
  }
  function tog(label, key, help) {
    return { kind: 'toggle', label: label, help: help, get: function () { return S.set[key]; },
      put: function (v) { save(function () { S.set[key] = v; if (key === 'motion') $('s').classList.toggle('rm-motion', v); }); } };
  }
  function micPageRows() {
    var m = micBy(S.page), d = devOf(m.dev);
    return [
      { kind: 'mictitle', mic: m },
      { kind: 'open', label: 'Input', detailText: inputName(m), help: 'The interface and input this mic is plugged into.', act: function () { openChooser(m); } },
      { kind: 'color', label: 'Color', help: 'Pick the color of the ring on this mic.', get: function () { return m.color; },
        put: function (v) { save(function () { m.color = v; }); } },
      { kind: 'slider', label: 'Input level', help: 'Raise it if this mic barely moves the meter when you sing.', min: 10, max: 200, step: 10,
        fmt: function (v) { return v + '%'; }, get: function () { return m.gain; }, put: function (v) { save(function () { m.gain = v; }); } },
      { kind: 'stepper', label: 'Latency', note: S.calibrated[m.dev] ? 'Calibrated' : 'Not calibrated',
        help: 'Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on ' + d.name + '.', min: 0, max: 300, step: 5,
        get: function () { return S.latency[m.dev]; }, put: function (v) { save(function () { S.latency[m.dev] = v; }); } },
      { kind: 'action', label: 'Remove mic', icon: 'trash', danger: true, help: 'The input becomes free again.', act: function () { confirmRemoveMic(m); } }
    ];
  }
  function freeChans(m, dev) {
    var out = [], d = devOf(dev);
    for (var c = 1; c <= d.inputs; c++) if (!S.mics.some(function (o) { return o !== m && o.dev === dev && o.ch === c; })) out.push(c);
    return out;
  }
  function ifaceOpts(m) { return DEVICES.filter(function (d) { return d.id === m.dev || freeChans(m, d.id).length; }); }
  function focusable(r) { return r.kind !== 'heading' && r.kind !== 'notice' && r.kind !== 'text' && r.kind !== 'mictitle'; }
  function rowIdx() { return S.page != null ? S.pageRow : (S.mem[S.sec] || 0); }
  function setRowIdx(i) { if (S.page != null) S.pageRow = i; else S.mem[S.sec] = i; }
  function curRows() { return rowsFor(S.sec); }
  function fixIdx() {
    var rows = curRows(), i = rowIdx();
    if (!rows.length) return;
    if (i >= rows.length) i = rows.length - 1;
    if (!focusable(rows[i])) {
      var j = i; while (j < rows.length && !focusable(rows[j])) j++;
      if (j >= rows.length) { j = i; while (j >= 0 && !focusable(rows[j])) j--; }
      i = Math.max(0, j);
    }
    setRowIdx(i);
  }

  // ---------- Actions
  // ---------- Calibrate latency: every interface in one go, mics held near a speaker.
  function calDevs() {
    var ids = [];
    S.mics.forEach(function (m) { if (m.status !== 'missing' && ids.indexOf(m.dev) < 0) ids.push(m.dev); });
    return ids;
  }
  var calT;
  function openCalib() { S.dialog = { type: 'calib', step: 'prep', btn: 0 }; render(); }
  function calStart() {
    var D = S.dialog, devs = calDevs();
    D.step = 'run'; D.click = 0; D.heard = {}; D.weak = devs.length > 1 && S.calWeak ? devs[devs.length - 1] : null;
    devs.forEach(function (d) { D.heard[d] = []; });
    render();
    clearInterval(calT);
    calT = setInterval(function () {
      if (S.dialog !== D) { clearInterval(calT); return; }
      devs.forEach(function (d) { D.heard[d].push(d === D.weak ? Math.random() < 0.3 : Math.random() < 0.95); });
      D.click++; D.pulse = true; render();
      setTimeout(function () { D.pulse = false; if (S.dialog === D) render(); }, 150);
      if (D.click >= 8) {
        clearInterval(calT);
        D.res = {};
        devs.forEach(function (d) {
          var n = D.heard[d].filter(Boolean).length;
          D.res[d] = n >= 6 ? { ok: true, ms: Math.round((S.base[d] || 40) + (Math.random() * 8 - 4)) } : { ok: false };
        });
        setTimeout(function () { if (S.dialog === D) { D.step = 'done'; D.btn = devs.some(function (d) { return D.res[d].ok; }) ? 0 : 1; render(); } }, 500);
      }
    }, 600);
  }
  function calAct(a) {
    var D = S.dialog;
    if (a === 'b') { clearInterval(calT); S.dialog = null; render(); return; }
    if (D.step === 'prep') { if (a === 'a') calStart(); return; }
    if (D.step === 'done') {
      var any = Object.keys(D.res).some(function (d) { return D.res[d].ok; });
      if (a === 'left' && any) D.btn = 0; else if (a === 'right') D.btn = 1;
      else if (a === 'a') {
        if (D.btn === 1) { calStart(); return; }
        Object.keys(D.res).forEach(function (d) { if (D.res[d].ok) { S.latency[d] = D.res[d].ms; S.calibrated[d] = true; } });
        S.dialog = null; toast('Latency saved.', true);
      }
      render();
    }
  }
  function calHtml(D) {
    var devs = calDevs(), h = '<h2 class="d">Calibrate latency</h2>';
    if (D.step === 'prep') h += '<p class="sub">Hold every mic close to a speaker. The app plays 8 clicks, which takes about 10 seconds.</p>';
    else if (D.step === 'run') h += '<p class="sub">Listening… keep the mics close to the speaker.</p>';
    else h += '<p class="sub">Each interface’s delay, measured from the speaker to the mic.</p>';
    if (D.step !== 'prep') {
      h += '<div class="beats">' + [0, 1, 2, 3, 4, 5, 6, 7].map(function (i) { return '<span class="' + (i < D.click ? 'on' : '') + (D.pulse && i === D.click - 1 ? ' pulse' : '') + '"></span>'; }).join('') + '</div>';
    }
    h += '<div class="cal">';
    devs.forEach(function (d) {
      var tags = S.mics.filter(function (m) { return m.dev === d && m.status !== 'missing'; }).map(function (m) { return '<span class="tag sm" style="background:' + hex(m.color) + '">' + m.num + '</span>'; }).join('');
      var right;
      if (D.step === 'prep') right = '<span class="lvl"><b data-dlvl="' + d + '" style="background:var(--ink)"></b></span>';
      else if (D.step === 'run') right = '<span class="hdots">' + D.heard[d].map(function (x) { return '<i class="' + (x ? 'on' : 'miss') + '"></i>'; }).join('') + '</span>';
      else right = D.res[d].ok ? '<span class="ok">' + icon('check') + D.res[d].ms + ' ms · Looks good</span>' : '<span class="bad">Didn’t hear the clicks clearly. Move the mic closer to the speaker.</span>';
      h += '<div class="crow2"><span class="cname">' + esc(devOf(d).name) + '</span><span class="tags">' + tags + '</span>' + right + '</div>';
    });
    h += '</div>';
    if (D.step === 'prep') h += '<div class="cbtns"><button class="cbtn pri foc" data-k="start">Start</button></div>';
    else if (D.step === 'done') {
      var any = devs.some(function (d) { return D.res[d].ok; });
      h += '<div class="cbtns">' + (any ? '<button class="cbtn pri' + (D.btn === 0 ? ' foc' : '') + '" data-k="save">Save</button>' : '') + '<button class="cbtn' + (D.btn === 1 ? ' foc' : '') + '" data-k="again">Try again</button></div>';
    }
    return h;
  }

  // ---------- Input chooser: one interface at a time, inputs as a grid of cells.
  function takenBy(dev, ch, except) { return S.mics.filter(function (o) { return o !== except && o.dev === dev && o.ch === ch; })[0]; }
  function freeIn(D, dev) {
    var out = [], n = devOf(dev).inputs;
    if (S.noFree && !(D.mic && D.mic.dev === dev)) return out;
    for (var c = 1; c <= n; c++) if (!takenBy(dev, c, D.mic) && (!S.noFree || (D.mic && D.mic.ch === c))) out.push(c);
    return out;
  }
  function ifaces(D) { return DEVICES.filter(function (d) { return freeIn(D, d.id).length; }); }
  function openChooser(m) {
    var D = { type: 'chooser', mic: m, zone: 'grid', btn: 1, listening: false, found: null, lit: null };
    if (m) { D.dev = m.dev; D.ch = m.ch; }
    else { var f = ifaces(D)[0]; if (f) { D.dev = f.id; D.ch = freeIn(D, f.id)[0]; } }
    S.dialog = D; render();
  }
  var listenT;
  function setListening(on) {
    var D = S.dialog; D.listening = on; clearTimeout(listenT);
    if (on) { D.found = null; listenT = setTimeout(function () { if (S.dialog === D && D.listening) singFound(); }, 2600); }
    render();
  }
  function singFound() {
    var D = S.dialog, all = [];
    ifaces(D).forEach(function (d) { freeIn(D, d.id).forEach(function (c) { all.push({ dev: d.id, ch: c }); }); });
    if (!all.length) return;
    var pick = all[Math.floor(Math.random() * all.length)];
    D.dev = pick.dev; D.ch = pick.ch; D.lit = pick; D.listening = false; clearTimeout(listenT);
    D.found = devOf(pick.dev).name + ' · Input ' + pick.ch; D.zone = 'btns'; D.btn = 1;
    render();
  }
  function chooserDone() {
    var D = S.dialog;
    clearTimeout(listenT);
    if (D.mic) { var m = D.mic; S.dialog = null; save(function () { m.dev = D.dev; m.ch = D.ch; }); }
    else addSlot({ dev: D.dev, ch: D.ch });
  }
  function chooserAct(a) {
    var D = S.dialog, list = ifaces(D);
    if (a === 'b' || !list.length) { if (a === 'b' || a === 'a') { clearTimeout(listenT); S.dialog = null; render(); } return; }
    var free = freeIn(D, D.dev), n = devOf(D.dev).inputs;
    if (D.zone === 'iface') {
      if (a === 'left' || a === 'right' || a === 'a') {
        var ids = list.map(function (d) { return d.id; }), k = ids.indexOf(D.dev), d = a === 'left' ? -1 : 1;
        D.dev = ids[(k + d + ids.length) % ids.length];
        D.ch = D.mic && D.mic.dev === D.dev ? D.mic.ch : freeIn(D, D.dev)[0]; D.found = null;
      } else if (a === 'down') D.zone = 'grid';
    } else if (D.zone === 'grid') {
      if (a === 'left' || a === 'right') {
        var later = free.filter(function (c) { return a === 'right' ? c > D.ch : c < D.ch; });
        if (later.length) D.ch = a === 'right' ? later[0] : later[later.length - 1];
      } else if (a === 'up' || a === 'down') {
        var t = D.ch + (a === 'up' ? -16 : 16);
        if (t < 1) D.zone = 'iface';
        else if (t > n) D.zone = 'btns';
        else { var near = free.slice().sort(function (x, y) { return Math.abs(x - t) - Math.abs(y - t); })[0]; if (Math.abs(near - t) < 16) D.ch = near; else D.zone = a === 'up' ? 'iface' : 'btns'; }
      } else if (a === 'a') return chooserDone();
    } else {
      if (a === 'left') D.btn = 0; else if (a === 'right') D.btn = 1;
      else if (a === 'up') D.zone = 'grid';
      else if (a === 'a') { if (D.btn === 0) return setListening(!D.listening); return chooserDone(); }
    }
    render();
  }
  function addSlot(slot) {
    var used = S.mics.map(function (m) { return m.color; }), c = 0;
    while (used.indexOf(c) >= 0 && c < 11) c++;
    var num = 1; while (micBy(num)) num++;
    S.mics.push({ num: num, dev: slot.dev, ch: slot.ch, color: c, gain: 100, status: 'ok' });
    S.mics.sort(function (a, b) { return a.num - b.num; });
    S.dialog = null; S.zone = 'rows'; S.page = null;
    S.mem[0] = S.mics.map(function (m) { return m.num; }).indexOf(num) + (S.mics.length ? 0 : 1);
    render();
  }
  function confirmRemoveMic(m) {
    S.dialog = { type: 'confirm', focus: 1, text: 'Remove Mic ' + m.num + '? Its color and settings are lost; the input can be added again.', ok: 'Remove mic',
      onOk: function () {
        var i = S.mics.indexOf(m); S.mics.splice(i, 1); S.page = null;
        S.mem[0] = Math.min(i, S.mics.length) + (S.mics.length ? 0 : 1);
      } };
    render();
  }
  function confirmRemoveFolder(i) {
    S.dialog = { type: 'confirm', focus: 1, text: 'Remove ' + S.folders[i] + '? Its ' + S.folderSongs[i] + ' songs leave the library. The files stay on disk.', ok: 'Remove folder',
      onOk: function () { S.folders.splice(i, 1); S.folderSongs.splice(i, 1); } };
    render();
  }
  function rescan() {
    if (S.scanning) return;
    S.scanning = true; S.scanCount = 0; render();
    var t = setInterval(function () {
      S.scanCount += 137;
      if (S.scanCount >= 2166) { S.scanCount = 2166; S.scanning = false; clearInterval(t); }
      if (SECTIONS[S.sec].id === 'library') render();
    }, 250);
  }
  var toastT;
  function toast(t, info) {
    var el = $('toast'); el.textContent = t; el.style.borderLeftColor = info ? 'var(--ink-soft)' : 'var(--danger)';
    el.classList.add('on'); clearTimeout(toastT); toastT = setTimeout(function () { el.classList.remove('on'); }, 4000);
  }

  // ---------- Rendering
  function confirmGlyphs() {
    // Prototype assumes an Xbox-style pad: Automatic = bottom.
    var right = S.set.confirm === 2;
    return { a: right ? 'B' : 'A', b: right ? 'A' : 'B' };
  }
  function gl(pad, kb) {
    var k = S.device === 'pad' ? pad : kb;
    return '<span class="gl' + (S.device === 'pad' ? '' : ' kb') + '">' + k + '</span>';
  }
  function renderHeader() {
    var h = '<div class="tabs">' + (S.device === 'pad' ? gl('LB', 'Q') : gl('LB', 'Q')) +
      '<div class="tab' + (S.onLib ? ' sel' : '') + '" data-tab="lib">Library</div><div class="tab' + (S.onLib ? '' : ' sel') + '" data-tab="set">Settings</div>' + gl('RB', 'E') + '</div>';
    h += '<div id="strip" aria-label="Mic check">' + S.mics.map(function (m) {
      var cls = m.status === 'missing' ? ' missing' : m.status === 'ident' ? ' ident' : '';
      return '<div class="dot' + cls + '" style="background:' + hex(m.color) + '">' + m.num + (m.status === 'ok' && listening() ? '<i><b data-lvl="' + m.num + '"></b></i>' : '') + '</div>';
    }).join('') + '</div>';
    $('hdr').innerHTML = h;
  }
  function listening() { return SECTIONS[S.sec].id === 'mics' && !S.onLib; }
  function sliderHtml(r) {
    var v = r.get(), p = (v - r.min) / (r.max - r.min) * 100;
    return '<div class="slider"><button class="step" data-act="dec" aria-label="Decrease ' + esc(r.label) + '">−</button>' +
      '<div class="track"><div class="fill" style="width:' + p + '%"></div><div class="knob" style="left:' + p + '%"></div></div>' +
      '<button class="step" data-act="inc" aria-label="Increase ' + esc(r.label) + '">+</button><span class="val">' + r.fmt(v) + '</span></div>';
  }
  function pickerHtml(label, valHtml, n, i) {
    return '<div class="picker"><button class="step" data-act="dec" aria-label="Previous ' + esc(label) + '">' + icon('back') + '</button>' +
      '<div class="pmid"><span class="pval">' + valHtml + '</span>' + (n ? '<span class="dots">' + Array.apply(null, Array(n)).map(function (_, j) { return '<span class="' + (j === i ? 'on' : '') + '"></span>'; }).join('') + '</span>' : '') + '</div>' +
      '<button class="step" data-act="inc" aria-label="Next ' + esc(label) + '">' + icon('forward') + '</button></div>';
  }
  function tagHtml(m) {
    var cls = m.status === 'missing' ? ' missing' : m.status === 'ident' ? ' ident' : '';
    return '<span class="tag' + cls + '" style="background:' + hex(m.color) + '">' + m.num + '</span>';
  }
  function pathHtml(f) {
    var k = f.lastIndexOf('/'), parent = f.slice(0, k + 1), name = f.slice(k + 1);
    if (parent.length > 28) parent = parent.slice(0, 18) + '…/';
    return '<span class="fp"><span class="dim">' + esc(parent) + '</span>' + esc(name) + '</span>';
  }
  function rowHtml(r, i, foc) {
    if (r.kind === 'heading') return '<div class="heading">' + esc(r.text) + '</div>';
    if (r.kind === 'notice') return '<div class="notice">' + icon('warning') + '<span>' + esc(r.text) + '</span></div>';
    if (r.kind === 'mictitle') {
      var m = r.mic;
      return '<div class="mtitle">' + tagHtml(m) + '<div><h2 class="d">Mic ' + m.num + '</h2><p>' + esc(inputName(m)) +
        (m.status === 'missing' ? ' · Not connected' : m.status === 'ident' ? ' · Needs identifying' : '') + '</p></div></div>' +
        '<div class="mlvl"><b data-lvl="' + m.num + '" style="background:' + hex(m.color) + '"></b></div>';
    }
    var c = '', cls = 'row' + (foc ? ' foc' : '') + (r.kind === 'text' ? ' text' : '') + (r.mic ? ' mrow' : '');
    if (r.kind === 'action') cls += ' act' + (r.danger ? ' danger' : '') + (r.dim || r.inert ? ' dim' : '');
    if (r.kind === 'folder') cls += ' fold';
    var lead = r.kind === 'folder' ? '<span class="ftile">' + icon('folder') + '</span>' : r.kind === 'action' ? '<span class="tag aic">' + icon(r.icon) + '</span>' : r.mic ? tagHtml(r.mic) : r.plus ? '<span class="tag" style="background:var(--line-strong);color:var(--ink)">' + icon('plus').replace('<svg', '<svg style="width:28px;height:28px"') + '</span>' : '';
    if (r.kind === 'slider') c = sliderHtml(r);
    else if (r.kind === 'picker') c = pickerHtml(r.label, esc(r.opts[r.get()]), r.opts.length, r.get());
    else if (r.kind === 'color') c = pickerHtml(r.label, '<span class="sw" style="background:' + hex(r.get()) + '"></span>' + COLORS[r.get()][1], 0, 0);
    else if (r.kind === 'seg') c = '<div class="seg" role="radiogroup">' + r.opts.map(function (o, j) { return '<span class="sopt' + (j === r.get() ? ' on' : '') + '" data-act="seg" data-v="' + j + '">' + o + '</span>'; }).join('') + '</div>';
    else if (r.kind === 'toggle') c = '<span class="toggle' + (r.get() ? ' on' : '') + '" data-act="a" role="switch" aria-checked="' + r.get() + '"><i></i></span>';
    else if (r.kind === 'stepper') c = (r.note ? '<span class="dt muted">' + r.note + '</span>' : '') + '<div class="stepper"><button class="step" data-act="dec">−</button><span class="sv">' + r.get() + ' ms</span><button class="step" data-act="inc">+</button></div>';
    else if (r.kind === 'action') c = r.detail ? '<span class="dt">' + esc(r.detail) + '</span>' : '';
    else if (r.kind === 'folder') c = '<span class="rm" data-act="x" aria-label="Remove folder ' + esc(r.label) + '">' + icon('close') + '</span>';
    else if (r.kind === 'text') c = '<span class="dt">' + esc(r.detail) + '</span>';
    else if (r.kind === 'open') {
      if (r.mic) {
        var m2 = r.mic;
        c = '<span class="dt">' + esc(inputName(m2)) + (m2.status === 'missing' ? '<span class="muted" style="color:var(--ink-muted)">Not connected</span>' :
          m2.status === 'ident' ? '<span style="color:var(--warn)">Needs identifying</span>' : '<span class="lvl"><b data-lvl="' + m2.num + '" style="background:' + hex(m2.color) + '"></b></span>') + '</span>';
      }
      if (r.detailText) c += '<span class="dt">' + esc(r.detailText) + '</span>';
      c += '<span class="chev">' + icon('forward') + '</span>';
    }
    var lbl = r.kind === 'folder' ? '<span class="lb">' + pathHtml(r.path) + '<span class="fsub">' + esc(r.sub) + '</span></span>' : '<span class="lb">' + esc(r.label) + '</span>';
    return '<div class="' + cls + '" data-i="' + i + '">' + lead + lbl + c + '</div>';
  }
  function render() {
    fixIdx();
    $('s').classList.toggle('ring', !S.mouse);
    $('main').style.display = S.onLib ? 'none' : '';
    $('lib').style.display = S.onLib ? 'block' : 'none';
    renderHeader();
    $('nav').innerHTML = SECTIONS.map(function (s, i) {
      return '<div class="ni' + (i === S.sec ? ' cur' : '') + (S.zone === 'nav' && i === S.sec && !S.dialog ? ' foc' : '') + '" data-sec="' + i + '"><span class="ic">' + icon(s.icon) + '</span>' + s.label + '</div>';
    }).join('');
    var rows = curRows(), ri = rowIdx();
    $('rin').innerHTML = rows.map(function (r, i) { return rowHtml(r, i, S.zone === 'rows' && i === ri && !S.dialog); }).join('');
    scrollRows();
    // Help panel
    var r = rows[ri], h;
    if (S.zone === 'nav' || !r) h = '<h3>' + SECTIONS[S.sec].label + '</h3><p>' + esc(SECTIONS[S.sec].help) + '</p>';
    else {
      h = '<h3>' + esc(r.label) + '</h3><p>' + esc(r.help || '') + '</p>';
      if (r.glyphs) { var g = confirmGlyphs(); h += '<div class="gls"><span><span class="gl">' + g.a + '</span>Confirm</span><span><span class="gl">' + g.b + '</span>Back</span></div>'; }
    }
    $('help').innerHTML = h;
    renderHints(r);
    renderDialog();
  }
  function scrollRows() {
    var foc = $('rin').querySelector('.row.foc'), box = $('rows'), rin = $('rin');
    var view = S.sec + '/' + S.page, y = rin.dataset.view === view ? parseFloat(rin.dataset.y || '0') : 0;
    rin.dataset.view = view;
    if (foc && !S.mouse) {
      var top = foc.offsetTop, bot = top + foc.offsetHeight, H = box.clientHeight;
      if (top - 24 < y) y = Math.max(0, top - 24);
      if (bot + 24 > y + H) y = bot + 24 - H;
    }
    y = Math.max(0, Math.min(y, Math.max(0, rin.scrollHeight - box.clientHeight)));
    rin.dataset.y = y; rin.style.transform = 'translateY(' + (-y) + 'px)';
  }
  function hint(gpad, gkb, t, act) { return { p: gpad, k: gkb, t: t, act: act }; }
  function renderHints(r) {
    var g = confirmGlyphs(), H = [];
    if (S.dialog) {
      var Dg = S.dialog, verb = Dg.mic ? 'Use this input' : 'Add mic';
      if (Dg.type === 'calib') {
        H = Dg.step === 'prep' ? [hint(g.a, 'Enter', 'Start', 'a'), hint(g.b, 'Esc', 'Close', 'b')]
          : Dg.step === 'run' ? [hint(g.b, 'Esc', 'Cancel', 'b')]
          : [hint(g.a, 'Enter', Dg.btn === 0 ? 'Save' : 'Try again', 'a'), hint(g.b, 'Esc', 'Close', 'b')];
      } else if (Dg.type === 'chooser') {
        if (!ifaces(Dg).length) H = [hint(g.a, 'Enter', 'Close', 'a'), hint(g.b, 'Esc', 'Close', 'b')];
        else if (Dg.zone === 'iface') H = [hint('◀▶', '◀▶', 'Interface'), hint(g.b, 'Esc', 'Cancel', 'b')];
        else if (Dg.zone === 'grid') H = [hint('◀▶', '◀▶', 'Input'), hint(g.a, 'Enter', verb, 'a'), hint(g.b, 'Esc', 'Cancel', 'b')];
        else H = [hint(g.a, 'Enter', Dg.btn === 0 ? (Dg.listening ? 'Stop listening' : 'Find by singing') : verb, 'a'), hint(g.b, 'Esc', 'Cancel', 'b')];
      }
      else H = [hint(g.a, 'Enter', S.dialog.focus === 0 ? S.dialog.ok : 'Cancel', 'a'), hint(g.b, 'Esc', 'Cancel', 'b')];
    } else if (S.onLib) H = [hint('RB', 'E', 'Settings', 'rb')];
    else {
      var back = S.zone === 'nav' ? 'Library' : S.page != null ? 'Mics' : 'Back';
      if (S.zone === 'nav') H.push(hint(g.a, 'Enter', 'Open', 'a'));
      else if (r) {
        if (['slider', 'stepper', 'picker', 'seg', 'color'].indexOf(r.kind) >= 0) H.push(hint('◀▶', '◀▶', 'Change'));
        else if (r.kind === 'toggle') H.push(hint(g.a, 'Enter', r.get() ? 'Turn off' : 'Turn on', 'a'));
        else if (r.kind === 'open') H.push(hint(g.a, 'Enter', 'Open', 'a'));
        else if (r.kind === 'action' && !r.inert) H.push(hint(g.a, 'Enter', r.label, 'a'));
        else if (r.kind === 'folder') H.push(hint('X', 'F', 'Remove', 'x'));
      }
      H.push(hint('LT/RT', 'PgUp/PgDn', 'Section'));
      H.push(hint('☰', 'M', 'Mic check', 'menu'));
      H.push(hint(g.b, 'Esc', back, 'b'));
    }
    $('hb').className = 'hb' + (S.mouse ? ' nogl' : '');
    $('hb').innerHTML = H.map(function (h) { return '<span class="hint"' + (h.act ? ' data-hact="' + h.act + '"' : '') + '>' + gl(h.p, h.k) + esc(h.t) + '</span>'; }).join('');
  }
  function renderDialog() {
    var D = S.dialog, el = $('dlg');
    el.classList.toggle('on', !!D);
    if (!D) return;
    var h;
    if (D.type === 'calib') {
      h = calHtml(D);
    } else if (D.type === 'confirm') {
      h = '<p class="q">' + esc(D.text) + '</p><div class="cbtns"><button class="cbtn danger' + (D.focus === 0 ? ' foc' : '') + '" data-c="0">' + esc(D.ok) + '</button><button class="cbtn' + (D.focus === 1 ? ' foc' : '') + '" data-c="1">Cancel</button></div>';
    } else {
      var list = ifaces(D), title = D.mic ? 'Change input' : 'Add a mic';
      h = '<h2 class="d">' + title + '</h2>';
      if (!list.length) {
        h += '<p class="sub">No free inputs. Plug in a mic, then try again.</p><div class="cbtns"><button class="cbtn foc" data-c="1">Close</button></div>';
      } else {
        var dv = devOf(D.dev), free = freeIn(D, D.dev), ids = list.map(function (d) { return d.id; });
        h += '<p class="sub">Choose the interface and input your mic is plugged into.</p>';
        h += '<div class="row crow' + (D.zone === 'iface' ? ' foc' : '') + '" data-z="iface"><span class="lb">Interface</span>' +
          pickerHtml('Interface', esc(dv.name), list.length <= 5 ? list.length : 0, ids.indexOf(D.dev)) +
          '<span class="dt">' + free.length + ' of ' + dv.inputs + ' free</span></div>';
        h += '<div class="igrid' + (D.zone === 'grid' ? ' foc' : '') + '" data-z="grid">';
        for (var c = 1; c <= dv.inputs; c++) {
          var by = takenBy(D.dev, c, D.mic), lit = D.lit && D.lit.dev === D.dev && D.lit.ch === c;
          h += '<div class="cell' + (by ? ' used' : '') + (c === D.ch ? ' sel' : '') + (lit ? ' lit' : '') + '" data-cell="' + c + '">' +
            (by ? '<i class="cdot" style="background:' + hex(by.color) + '"></i>' : '') + c +
            '<span class="clvl"><b data-clvl="' + D.dev + ':' + c + '"></b></span></div>';
        }
        h += '</div><div class="selrow"><span>Input ' + D.ch + '</span><span class="mlvl"><b data-clvl="' + D.dev + ':' + D.ch + '" style="background:var(--ink)"></b></span></div>';
        h += '<p class="found">' + (D.found ? 'Found ' + esc(D.found) : D.listening ? 'Sing into the mic you want to add.' : '&nbsp;') + '</p>';
        h += '<div class="cbtns"><button class="cbtn sec' + (D.zone === 'btns' && D.btn === 0 ? ' foc' : '') + (D.listening ? ' listening' : '') + '" data-cb="0">' + icon('mic') + (D.listening ? 'Listening… sing into the mic' : 'Find by singing') + '</button>' +
          '<button class="cbtn pri' + (D.zone === 'btns' && D.btn === 1 ? ' foc' : '') + '" data-cb="1">' + (D.mic ? 'Use this input' : 'Add mic') + '</button></div>';
      }
    }
    $('box').classList.toggle('wide', D.type === 'chooser' || D.type === 'calib');
    $('box').innerHTML = h;
  }

  // ---------- Input
  function move(rows, i, d) { var j = i + d; while (j >= 0 && j < rows.length && !focusable(rows[j])) j += d; return j >= 0 && j < rows.length ? j : i; }
  function act(a) {
    var D = S.dialog;
    if (D) return dialogAct(a);
    if (a === 'lb') { if (!S.onLib) { S.onLib = true; render(); } return; }
    if (a === 'rb') { if (S.onLib) { S.onLib = false; render(); } return; }
    if (S.onLib) return;
    if (a === 'menu') { toast('Mic check overlay opens (stand-in).', true); return; }
    if (a === 'lt' || a === 'rt') { var ns = Math.max(0, Math.min(SECTIONS.length - 1, S.sec + (a === 'lt' ? -1 : 1))); if (ns !== S.sec) { S.sec = ns; S.page = null; } if (!curRows().some(focusable)) S.zone = 'nav'; render(); return; }
    if (S.zone === 'nav') {
      if (a === 'up' || a === 'down') { var n = Math.max(0, Math.min(SECTIONS.length - 1, S.sec + (a === 'up' ? -1 : 1))); if (n !== S.sec) { S.sec = n; S.page = null; } }
      else if ((a === 'right' || a === 'a') && curRows().some(focusable)) { S.zone = 'rows'; }
      else if (a === 'b') { S.onLib = true; }
      render(); return;
    }
    var rows = curRows(), i = rowIdx(), r = rows[i];
    if (a === 'up' || a === 'down') { setRowIdx(move(rows, i, a === 'up' ? -1 : 1)); render(); return; }
    if (a === 'b') { if (S.page != null) { var num = S.page; S.page = null; S.mem[0] = rowsFor(0).map(function (x) { return x.mic && x.mic.num; }).indexOf(num); } else S.zone = 'nav'; render(); return; }
    if (!r) return;
    if (a === 'left' || a === 'right') {
      var d = a === 'left' ? -1 : 1;
      if (r.kind === 'slider' || r.kind === 'stepper') { var v = Math.max(r.min, Math.min(r.max, r.get() + d * r.step)); if (v !== r.get()) { r.put(v); if (r.label === 'UI sounds') blip(); } }
      else if (r.kind === 'seg') { var sv = Math.max(0, Math.min(r.opts.length - 1, r.get() + d)); if (sv !== r.get()) r.put(sv); }
      else if (r.kind === 'picker') r.put((r.get() + d + r.opts.length) % r.opts.length);
      else if (r.kind === 'color') r.put(nextColor(r.get(), d));
      else if (a === 'left') { S.zone = 'nav'; render(); }
      return;
    }
    if (a === 'a') {
      if (r.kind === 'toggle') r.put(!r.get());
      else if (r.kind === 'picker') r.put((r.get() + 1) % r.opts.length);
      else if (r.kind === 'seg') r.put((r.get() + 1) % r.opts.length);
      else if (r.kind === 'color') r.put(nextColor(r.get(), 1));
      else if ((r.kind === 'action' && !r.inert) || r.kind === 'open') r.act();
      return;
    }
    if (a === 'x' && r.kind === 'folder') r.act();
  }
  function nextColor(c, d) {
    var used = S.mics.filter(function (m) { return m.num !== S.page; }).map(function (m) { return m.color; });
    for (var k = 1; k <= 12; k++) { var n = (c + d * k + 120) % 12; if (used.indexOf(n) < 0) return n; }
    return c;
  }
  function dialogAct(a) {
    var D = S.dialog;
    if (D.type === 'calib') return calAct(a);
    if (D.type === 'confirm') {
      if (a === 'left' || a === 'up') D.focus = 0;
      else if (a === 'right' || a === 'down') D.focus = 1;
      else if (a === 'b') S.dialog = null;
      else if (a === 'a') { var ok = D.focus === 0; S.dialog = null; if (ok) D.onOk(); }
      render(); return;
    }
    chooserAct(a);
  }
  function blip() {
    try {
      var C = blip.c || (blip.c = new (window.AudioContext || window.webkitAudioContext)()), o = C.createOscillator(), g = C.createGain();
      o.frequency.value = 880; g.gain.value = 0.15 * S.set.ui / 100; o.connect(g); g.connect(C.destination); o.start(); o.stop(C.currentTime + 0.05);
    } catch (e) { /* no audio */ }
  }

  var PADKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', x: 'x', X: 'x', q: 'lb', Q: 'lb', e: 'rb', E: 'rb', '[': 'lt', ']': 'rt', m: 'menu', M: 'menu' };
  var KBKEYS = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right', Enter: 'a', Escape: 'b', Backspace: 'b', f: 'x', F: 'x', q: 'lb', Q: 'lb', e: 'rb', E: 'rb', PageUp: 'lt', PageDown: 'rt', m: 'menu', M: 'menu' };
  document.addEventListener('keydown', function (e) {
    var a = (S.emulate ? PADKEYS : KBKEYS)[e.key];
    if (!a) return;
    e.preventDefault();
    S.mouse = false;
    if (!S.emulate) S.device = 'kbm';
    act(a);
  });

  // Mouse: hover moves logical focus (no ring, no scroll), click acts.
  $('s').addEventListener('mousemove', function (e) {
    if (S.dialog) return;
    var row = e.target.closest('[data-i]'), ni = e.target.closest('.ni');
    var changed = !S.mouse;
    S.mouse = true;
    if (row && focusable(curRows()[+row.dataset.i])) { if (S.zone !== 'rows' || rowIdx() !== +row.dataset.i) { S.zone = 'rows'; setRowIdx(+row.dataset.i); changed = true; } }
    if (changed) render();
    void ni;
  });
  $('s').addEventListener('click', function (e) {
    S.mouse = true;
    var t;
    if ((t = e.target.closest('[data-hact]'))) { act(t.dataset.hact); return; }
    if ((t = e.target.closest('[data-tab]'))) { S.onLib = t.dataset.tab === 'lib'; render(); return; }
    if (e.target.closest('#strip')) { act('menu'); return; }
    if (S.dialog) {
      var Dc = S.dialog;
      if (Dc.type === 'calib') {
        if ((t = e.target.closest('[data-k]'))) { var kk = t.dataset.k; if (kk === 'start') calStart(); else { Dc.btn = kk === 'save' ? 0 : 1; calAct('a'); } }
        else if (e.target.id === 'dlg') calAct('b');
        return;
      }
      if ((t = e.target.closest('[data-c]'))) { if (Dc.type === 'confirm') { Dc.focus = +t.dataset.c; dialogAct('a'); } else { S.dialog = null; render(); } }
      else if ((t = e.target.closest('[data-cell]'))) { if (!t.classList.contains('used')) { Dc.ch = +t.dataset.cell; Dc.zone = 'grid'; Dc.found = null; render(); } }
      else if ((t = e.target.closest('[data-cb]'))) { Dc.zone = 'btns'; Dc.btn = +t.dataset.cb; chooserAct('a'); }
      else if ((t = e.target.closest('[data-act]')) && e.target.closest('.crow')) { Dc.zone = 'iface'; chooserAct(t.dataset.act === 'dec' ? 'left' : 'right'); }
      else if (e.target.id === 'dlg') { S.dialog = null; render(); }
      return;
    }
    if ((t = e.target.closest('.ni'))) { S.sec = +t.dataset.sec; S.page = null; S.zone = 'nav'; render(); return; }
    var row = e.target.closest('[data-i]');
    if (!row) return;
    S.zone = 'rows'; setRowIdx(+row.dataset.i);
    var r = curRows()[+row.dataset.i], c = e.target.closest('[data-act]');
    if (!r || !focusable(r)) return;
    if (c) {
      var k = c.dataset.act;
      if (k === 'dec') act('left'); else if (k === 'inc') act('right');
      else if (k === 'seg') r.put(+c.dataset.v);
      else if (k === 'a') act('a'); else if (k === 'x') act('x');
      return;
    }
    if (r.kind === 'open' || r.kind === 'toggle' || r.kind === 'action') act('a'); else render();
  });
  $('s').addEventListener('contextmenu', function (e) { e.preventDefault(); S.mouse = true; act('b'); });

  // Live levels
  setInterval(function () {
    var t = Date.now() / 1000;
    document.querySelectorAll('[data-lvl]').forEach(function (b) {
      var m = micBy(+b.dataset.lvl); if (!m) return;
      var base = (Math.sin(t * (1.3 + m.num * 0.37)) + 1) / 2, v = Math.max(0, Math.min(1, base * base * (m.gain / 100) * 0.9 + Math.random() * 0.08));
      b.style.width = (v * 100) + '%';
    });
    var D = S.dialog;
    document.querySelectorAll('[data-dlvl]').forEach(function (b) { b.style.width = (20 + Math.random() * 35) + '%'; });
    document.querySelectorAll('[data-clvl]').forEach(function (b) {
      if (!D || D.type !== 'chooser') return;
      var k = b.dataset.clvl.split(':'), dev = k[0], ch = +k[1], by = takenBy(dev, ch, null);
      var lit = D.lit && D.lit.dev === dev && D.lit.ch === ch, v;
      if (lit) v = 0.55 + Math.random() * 0.4;
      else if (by) v = Math.pow((Math.sin(t * (1.3 + by.num * 0.37)) + 1) / 2, 2) * 0.8;
      else v = Math.random() * 0.06;
      b.style.width = (v * 100) + '%';
    });
  }, 80);

  // ---------- Review bar
  function paintBar() {
    $('m-pad').classList.toggle('on', S.emulate);
    $('m-kbm').classList.toggle('on', !S.emulate);
    $('keys-help').textContent = S.emulate
      ? 'Keys act as a pad: arrows D-pad · Enter A · Esc B · X · Q/E LB/RB · [ ] LT/RT · M Menu'
      : 'Keyboard: arrows · Enter · Esc/Backspace · F remove folder · PgUp/PgDn section · Q/E tabs · M mic check';
  }
  $('top').addEventListener('mousedown', function (e) { e.preventDefault(); });
  $('top').addEventListener('click', function (e) {
    var b = e.target.closest('button'); if (!b) return;
    if (b.id === 'm-pad') { S.emulate = true; S.device = 'pad'; }
    else if (b.id === 'm-kbm') { S.emulate = false; S.device = 'kbm'; }
    else if (b.dataset.mics) { setMics(+b.dataset.mics); S.sec = 0; }
    else if (b.id === 't-missing') { var m = micBy(2); if (m) m.status = m.status === 'missing' ? 'ok' : 'missing'; else toast('Needs 2 or more mics.', true); }
    else if (b.id === 't-ident') { var m1 = micBy(1); if (m1) m1.status = m1.status === 'ident' ? 'ok' : 'ident'; else toast('Needs a mic.', true); }
    else if (b.id === 't-sing') {
      if (!S.dialog || S.dialog.type !== 'chooser') { S.sec = 0; S.page = null; openChooser(null); }
      singFound();
    }
    else if (b.id === 't-weak') { S.calWeak = !S.calWeak; b.classList.toggle('on', S.calWeak); }
    else if (b.id === 't-nofree') { S.noFree = !S.noFree; b.classList.toggle('on', S.noFree); }
    else if (b.id === 't-folders') { S.folders = []; S.folderSongs = []; S.sec = 4; S.page = null; S.zone = 'rows'; S.mem[4] = 0; }
    else if (b.id === 't-fail') { S.failNext = true; toast('The next change will fail to save.', true); }
    paintBar(); render();
  });

  function scale() {
    var f = $('fit'), k = Math.min(f.clientWidth / 1920, f.clientHeight / 1080), s = $('s');
    s.style.transform = 'scale(' + k + ')';
    s.style.left = (f.clientWidth - 1920 * k) / 2 + 'px';
    s.style.top = (f.clientHeight - 1080 * k) / 2 + 'px';
  }
  addEventListener('resize', scale);
  scale(); paintBar(); render();
})();
