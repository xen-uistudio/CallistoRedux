'use strict';
const { invoke } = window.__TAURI__.core, { listen } = window.__TAURI__.event;
const $ = id => document.getElementById(id);

// Ort, Name in registry.txt, Text, kleinster und größter Wert, 100 Prozent
const SLIDERS = [
  ['picture', 'Brightness', 'Helligkeit', 60, 200, 100], ['look', 'MouseSpeed', 'Mausempfindlichkeit', 20, 300, 100],
  ['sound', 'SfxVolume', 'Soundeffekte', 0, 8, 8], ['sound', 'MusicVolume', 'Musik', 0, 8, 8],
];
const SWITCHES = [
  ['look', 'ModernHud', 'Modernes HUD'], ['look', 'ModernCockpit', 'Modernes Cockpit'], ['look', 'ModernMenu', 'Moderne Menüs'],
  ['look', 'MouseFlight', 'Mit der Maus fliegen'], ['look', 'MouseInvert', 'Maus senkrecht umkehren'],
  ['quality', 'SmoothMotion', 'Flüssige Bewegung'], ['quality', 'Supersampling', 'Kanten glätten'], ['quality', 'Filtering', 'Texturen glätten'],
  ['quality', 'SharpTextures', 'Texturen schärfen'], ['quality', 'Glow', 'Leuchten'],
];
const ALWAYS = ['Brightness', 'SfxVolume', 'MusicVolume']; // wirken auch im Original
const FORMATS = ['4:3', '16:10', '16:9', '21:9']; // wie in window.rs
const SIGHTS = [[0, 'Wie 1997'], [1, 'Weit'], [2, 'Sehr weit'], [3, 'Maximal']]; // wie in far.rs
const RATES = [[0, 'Wie der Bildschirm'], [30, '30'], [60, '60'], [120, '120'], [144, '144']];

let waiting = null; // { action, slot, button } wartet auf eine Taste

function fail(e) { $('error').textContent = String(e); }
function call(name, args) { $('error').textContent = ''; return invoke(name, args).catch(e => { fail(e); throw e; }); }
function make(tag, props = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

function show(v) {
  const values = Object.fromEntries(v.values), ok = v.version !== null;
  speak(v.language);
  for (const b of $('language').children) b.ariaChecked = b.dataset.code === v.language;
  $('path').textContent = v.folder ?? tr('Noch keine Spieldaten vorhanden');
  $('headline').textContent = tr(ok ? 'Bereit zum Abheben' : 'Spieldaten fehlen noch');
  $('status').textContent = ok ? `${tr('Spielfassung')}: ${v.version}` : v.problem;
  $('status').classList.toggle('bad', !ok && v.folder !== null);
  playable(ok);
  for (const tab of document.querySelectorAll('nav button:not([data-page=game])')) tab.hidden = !ok;
  $('extras').textContent = ok ? v.extras.join(' · ') : '';
  $('mode').hidden = !ok;
  original(values.Original !== 0);
  $('version').hidden = !v.versions.length;
  $('version').replaceChildren(...v.versions.map(x => new Option(x.name, x.folder, false, x.folder === v.folder)));
  if (!ok) $('version').value = '';
  $('place').value = +v.beside;
  $('place').title = tr('Importierte Fassungen ziehen beim Umstellen mit um.');
  $('where').textContent = v.place;
  if (!ok) return;

  for (const id of ['picture', 'sound', 'look', 'quality']) $(id).replaceChildren();
  for (const [place, name, text, min, max, full] of SLIDERS) {
    const out = make('output'), input = make('input', { type: 'range', min, max, value: values[name] });
    const label = () => {
      out.textContent = `${Math.round(input.value * 100 / full)} %`;
      input.style.setProperty('--part', `${(input.value - min) * 100 / (max - min)}%`);
    };
    input.oninput = label;
    input.onchange = () => call('set', { name, value: +input.value });
    label();
    $(place).append(make('label', { className: 'row' }, make('span', { textContent: tr(text) }), out, input));
  }
  const lists = [['picture', 'PictureFormat', 'Bildformat', FORMATS.map((text, i) => [i, text])], ['picture', 'FrameRate', 'Bilder je Sekunde', RATES], ['quality', 'ViewDistance', 'Sichtweite', SIGHTS]];
  for (const [place, name, text, all] of lists) {
    const list = make('select', {}, ...all.map(([v, t]) => new Option(tr(t), v, false, v === values[name])));
    list.onchange = () => call('set', { name, value: +list.value });
    $(place).append(make('label', { className: 'row' }, make('span', { textContent: tr(text) }), list));
  }
  for (const [place, name, text] of SWITCHES) {
    const input = make('input', { type: 'checkbox', checked: values[name] !== 0 });
    input.onchange = () => call('set', { name, value: +input.checked });
    $(place).append(make('label', { className: 'row' }, make('span', { textContent: tr(text) }), input));
  }
  for (const row of document.querySelectorAll('#settings .row')) row.classList.add('ours');
  for (const [place, name] of SLIDERS) if (ALWAYS.includes(name)) [...$(place).children].find(e => e.textContent.startsWith(tr(SLIDERS.find(s => s[1] === name)[2]))).classList.remove('ours');
  showKeys(v.keys);
}

function original(on) {
  document.body.classList.toggle('original', on);
  $('plain').hidden = !on;
  for (const b of $('mode').children) b.ariaChecked = (b.dataset.original === '1') === on;
}
for (const b of $('mode').children) b.onclick = async () => { await call('set', { name: 'Original', value: +b.dataset.original }); original(b.dataset.original === '1'); };

const HINT = 'Klick ändert eine Taste, Rechtsklick löscht sie.';
function showKeys(rows, note = '') {
  waiting = null;
  $('note').textContent = note || tr(HINT);
  // in der Reihenfolge der Liste: acht zum Fliegen, vier für Waffen, der Rest
  const place = row => rows.indexOf(row) < 8 ? 0 : rows.indexOf(row) < 12 ? 1 : 2;
  for (const k of [0, 1, 2]) $(`keys${k}`).replaceChildren(...rows.filter(row => place(row) === k).map(row => make('div', { className: 'key' },
    make('span', { textContent: row.text }),
    ...[0, 1].map(slot => {
      const button = make('button', { className: row.keys[slot] ? '' : 'none', textContent: row.names[slot], title: `${row.text}, ${tr(slot ? 'zweite Taste' : 'Taste')}` });
      button.onclick = () => wait({ action: row.action, slot, button, text: row.names[slot] });
      button.oncontextmenu = () => { if (!waiting) put(row.action, slot, 0); };
      return button;
    }))));
}

function wait(w) {
  cancel();
  waiting = w;
  w.button.textContent = tr('Drücken …');
  w.button.classList.add('wait');
  $('note').textContent = tr('Taste, Maustaste oder Mausrad betätigen, Esc bricht ab.');
}
function cancel() {
  if (!waiting) return;
  waiting.button.textContent = waiting.text;
  waiting.button.classList.remove('wait');
  waiting = null;
  $('note').textContent = tr(HINT);
}
async function put(action, slot, key) {
  const [rows, note] = await call('assign', { action, slot, key });
  showKeys(rows, note);
}

addEventListener('keydown', e => {
  if (!waiting) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.keyCode === 27) cancel();
  else if (e.keyCode < 0xe0) put(waiting.action, waiting.slot, EXACT[e.code] ?? e.keyCode);
}, true);
// das Spiel unterscheidet links und rechts
const EXACT = { ShiftLeft: 0xa0, ShiftRight: 0xa1, ControlLeft: 0xa2, ControlRight: 0xa3, AltLeft: 0xa4, AltRight: 0xa5 };
addEventListener('wheel', e => {
  if (!waiting) return;
  e.preventDefault();
  put(waiting.action, waiting.slot, e.deltaY < 0 ? 0x0a : 0x0b);
}, { capture: true, passive: false });
// die Maustasten nach ihrem Windows-Code: links 1, Mitte 4, rechts 2, dann die beiden seitlichen
let swallow = false;
addEventListener('mousedown', e => {
  swallow = waiting !== null;
  if (!waiting) return;
  e.preventDefault();
  e.stopPropagation();
  put(waiting.action, waiting.slot, [1, 4, 2, 5, 6][e.button]);
}, true);
for (const kind of ['click', 'auxclick', 'contextmenu']) addEventListener(kind, e => {
  if (kind === 'contextmenu') e.preventDefault();
  if (swallow) { e.preventDefault(); e.stopPropagation(); }
}, true);
addEventListener('blur', cancel);

function playable(on) { for (const b of document.querySelectorAll('.play')) b.disabled = !on; }

const tabs = [...document.querySelectorAll('nav button')];
for (const tab of tabs) tab.onclick = () => {
  cancel();
  document.body.dataset.page = tab.dataset.page;
  for (const t of tabs) {
    t.setAttribute('aria-selected', t === tab);
    $(t.dataset.page).hidden = t !== tab;
  }
};
for (const b of $('language').children) b.onclick = async () => { if (!busy && !playing) show(await call('set_language', { code: b.dataset.code })); };
$('choose').onclick = async () => show(await call('choose'));
$('version').onchange = async e => show(await call('select', { folder: e.target.value }));

let busy = false; // Import läuft
let doing = 'Import läuft';
const bring = from => work('Import läuft', 'import_game', { from });
async function work(name, command, args) {
  if (busy || playing) return;
  doing = name;
  busy = true;
  const [title, text] = [$('headline').textContent, $('status').textContent], playable = !$('play').disabled;
  document.body.classList.add('busy');
  try { show(await call(command, args)); }
  catch { $('headline').textContent = title; $('status').textContent = text; $('play').disabled = !playable; $('mode').hidden = !playable; }
  busy = false;
  document.body.classList.remove('busy');
  $('progress').hidden = true;
}
listen('import', e => {
  $('headline').textContent = tr(doing);
  $('status').textContent = `${e.payload} %`;
  $('mode').hidden = true;
  $('progress').hidden = false;
  $('progress').ariaValueNow = e.payload;
  $('progress').firstChild.style.width = `${e.payload}%`;
});
$('place').onchange = async e => {
  const old = 1 - e.target.value;
  await work('Spieldaten ziehen um', 'set_place', { beside: e.target.value === '1' });
  if ($('error').textContent) e.target.value = old;
};
$('file').onclick = () => bring('file');
$('folder').onclick = () => bring('folder');
listen('tauri://drag-enter', () => { $('drop').hidden = busy || playing; });
listen('tauri://drag-leave', () => { $('drop').hidden = true; });
listen('tauri://drag-drop', e => {
  $('drop').hidden = true;
  if (!e.payload.paths.length) return;
  tabs[0].onclick();
  bring(e.payload.paths[0]);
});

let playing = false;
$('defaults').onclick = async () => showKeys(await call('default_keys'), tr('Standardbelegung geladen.'));
for (const button of document.querySelectorAll('.play')) button.onclick = async () => {
  if (busy || playing) return;
  playing = true;
  $('curtain').hidden = false; // darüber legt sich das Spiel
  document.body.classList.add('playing');
  try { show(await call('play')); } catch { }
  playing = false;
  $('curtain').hidden = true;
  document.body.classList.remove('playing');
};
call('load').then(show);
