// A visitor's own file: opening it, what is missing from it, and removing its lines. nor itself does
// the work, in a worker (engine.js). Nothing here decides what is missing. Nothing of the file goes
// anywhere but into the text of this page, and never as anything but text.
import { engine } from './engine.js';
import { PLAIN } from './plain.js';

const LARGEST = 50_000_000;
const DRAWN = 2000;  // never more rows than this
const AROUND = 5;    // lines on both sides of a gap in a longer file
const JUMPED = 50;   // and on both sides of a line that was asked for
const LISTED = 200;  // reports in the list beside the record
const SHORT = 50;

const FATES = { r: 'rebuild', n: 'notice', v: 'vanish' };
let mine = null;     // the file that is open, and what nor said about it
let asking = null;   // the worker that reads a file just now, or a copy without one line

// ---- The engine ----

/// The engine: packed at first, as it came with the page, and then as the first worker unpacked it.
let code = null;
function engineCode() {
  if (!code) {
    const packed = Uint8Array.from(atob($('engine').textContent.trim()), (c) => c.charCodeAt(0));
    return { code: packed.buffer, size: Number($('engine').dataset.size) };
  }
  return { code: code.slice(0) };
}

/// Starts an engine. `hear` gets everything it says. A worker that the browser refuses is replaced
/// by the page itself, never by a worker with an address.
function startEngine(hear) {
  const made = { stop() { made.isStopped = true; } };
  const told = (data) => { if (!made.isStopped) hear(data); };
  const here = () => {
    const port = { postMessage: (data) => { if (data.kind !== 'ready') setTimeout(told, 0, data); } };
    engine(port);
    made.send = (data) => setTimeout(() => { if (!made.isStopped) port.onmessage({ data }); }, 30);
    made.send(made.first);
  };
  let isReady = false;
  try {
    const address = URL.createObjectURL(new Blob([`${unpack}\n(${engine})(self)`], { type: 'text/javascript' }));
    const worker = new Worker(address);
    made.send = (data, moved) => worker.postMessage(data, moved);
    made.stop = () => {
      made.isStopped = true;
      worker.terminate();
    };
    worker.onmessage = ({ data }) => {
      if (data.kind !== 'ready') return told(data);
      isReady = true;
      URL.revokeObjectURL(address);
      made.send(made.first, [made.first.start, made.first.code]);
    };
    worker.onerror = (event) => {
      event.preventDefault();
      if (isReady) return told({ kind: 'stopped' });
      if (!made.isStopped) here();
    };
    made.begin = (first) => { made.first = first; };
  } catch {
    made.begin = (first) => {
      made.first = first;
      here();
    };
  }
  return made;
}

/// Reads the open file, or a copy without the lines `gone`. Gives what the engine said at the end,
/// or null if it was stopped.
async function examine(file, gone, onProgress) {
  const start = await file.held.arrayBuffer();
  return new Promise((done) => {
    const made = startEngine((data) => {
      if (data.kind === 'unpacked') code = data.code;
      else if (data.kind === 'progress') onProgress(data.percent);
      else if (['rows', 'why'].includes(data.kind)) answer(made, data);
      else if (made.isOver) fail(made);
      else {
        made.isOver = true;
        done({ ...data, engine: made });
      }
    });
    made.waiting = new Map();
    asking = { stop() { made.stop(); done(null); } };
    made.begin({ start, ...engineCode(), name: file.name, lines: file.asLines, gone });
  });
}

/// A question to an engine that has read its file.
let questions = 0;
const question = (made, about) => new Promise((done) => {
  const id = ++questions;
  made.waiting.set(id, done);
  made.send({ id, ...about });
});
function answer(made, { id, rows: lines, why }) {
  made.waiting.get(id)?.(lines ?? JSON.parse(why));
  made.waiting.delete(id);
}
function fail(made) {
  if (mine?.engine === made) trouble('stopped');
}

// ---- Opening a file ----

const buttonOf = (text, act, className) => {
  const made = element('button', className, text);
  [made.type, made.onclick] = ['button', act];
  return made;
};

function openFile() {
  if (busy && view === sample) return;
  const text = element('textarea');
  text.setAttribute('aria-label', PLAIN.open.paste);
  [text.placeholder, text.rows, text.spellcheck] = [PLAIN.open.paste, 4, false];
  const note = element('p', 'note');
  note.setAttribute('role', 'status');
  // A large text would take the field very long, so it is read without passing through.
  text.onpaste = (event) => {
    const { files } = event.clipboardData;
    const pasted = files.length ? '' : event.clipboardData.getData('text/plain');
    if (!files.length && !(pasted.length > 20_000)) return;
    event.preventDefault();
    if (files.length) take_(files);
    else begin(new Blob([pasted]), '');
  };
  const title = element('h2', '', PLAIN.open.title);
  title.id = 'opening-title';
  const choose = buttonOf(PLAIN.open.choose, () => $('file').click(), 'main');
  const acts = element('div', 'acts');
  acts.append(buttonOf(PLAIN.open.read, () => {
    if (text.value) begin(new Blob([text.value]), '');
    else note.textContent = PLAIN.open.nothing;
  }), buttonOf(PLAIN.open.close, () => $('opening').close()));
  $('opening').replaceChildren(title, element('p', '', PLAIN.open.how), choose, text, note, acts, element('p', 'quiet', PLAIN.open.stays));
  $('opening').showModal();
  choose.focus();
}

$('yours').onclick = openFile;
$('file').onchange = () => {
  const chosen = [...$('file').files];
  // The field forgets the file at once: nothing holds on to it, and the same one can be chosen again.
  $('file').value = '';
  take_(chosen);
};
// A window that is closed keeps nothing of a file.
for (const name of ['opening', 'showing']) $(name).addEventListener('close', () => $(name).replaceChildren());

/// The first of the files that somebody chose or dropped.
function take_(files) {
  const [file] = files;
  if (file) begin(file, file.name, files.length > 1);
}

document.addEventListener('dragover', (event) => {
  event.preventDefault();
  event.dataTransfer.dropEffect = busy && view === sample ? 'none' : 'copy';
  document.body.classList.add('dropping');
});
document.addEventListener('dragleave', (event) => {
  if (!event.relatedTarget) document.body.classList.remove('dropping');
});
document.addEventListener('drop', (event) => {
  event.preventDefault();
  document.body.classList.remove('dropping');
  if (busy && view === sample) return;
  const text = event.dataTransfer.getData('text/plain');
  if (event.dataTransfer.files.length) take_(event.dataTransfer.files);
  else if (text) begin(new Blob([text]), '');
});

/// Opens a file. An empty name means text that was pasted. Whatever goes wrong, the page says so.
function begin(...about) {
  return open_(...about).catch((error) => {
    trouble('stopped');
    throw error;
  });
}

async function open_(file, name, isFirst = false, asLines = false) {
  asking?.stop();
  mine?.engine?.stop();
  for (const name of ['opening', 'showing']) if ($(name).open) $(name).close();
  const opened = { name, asLines, isFirst, lines: null, size: file.size };
  mine = opened;
  view = own;
  [gone, rows, busy] = [null, [], false];
  list.replaceChildren();
  $('record').setAttribute('aria-label', 'The lines of your file');
  document.body.classList.add('own');
  $('intro').hidden = true;
  $('mine').hidden = false;
  reading(null);
  scroller().scrollTo({ top: 0, behavior: 'instant' });
  if (file.size > LARGEST) return trouble('large');
  let bytes;
  try {
    bytes = await file.arrayBuffer();
  } catch {
    return mine === opened ? trouble('unread') : null;
  }
  if (mine !== opened) return null;
  opened.lines = countLines(new Uint8Array(bytes));
  reading(null);
  // What was read is kept: the file itself may grow or go meanwhile.
  opened.held = new Blob([bytes]);
  bytes = null;
  const read = await examine(opened, null, (percent) => { if (mine === opened) reading(percent); });
  if (mine !== opened || !read) return read?.engine.stop();
  asking = null;
  if (read.kind !== 'read') {
    read.engine.stop();
    return trouble(read.kind === 'problem' ? { 1: 'empty', 4: 'large' }[read.problem] ?? 'binary' : read.kind === 'without' ? 'without' : 'stopped');
  }
  const found = JSON.parse(read.found);
  Object.assign(opened, { engine: read.engine, found, report: read.report, marks: read.marks, lines: found.lines, texts: new Map() });
  opened.shares = ['rebuild', 'notice', 'vanish'].map((fate) =>
    read.report.slice(read.report.indexOf('\n')).match(new RegExp(`^  ${fate} +((?:over |under )?\\d+%) `, 'm'))?.[1] ?? (fate === 'vanish' ? '100%' : '0%'));
  tell(opened);
  await draw();
  if (mine !== opened) return null;
  panel = 'rest';
  settle_({ isAloud: false });
  $('live').textContent = $('my-title').textContent;
  $('my-title').focus({ preventScroll: true });
  return null;
}

/// How many lines there are, as nor counts them. UTF-16 is counted well enough for a word of welcome.
function countLines(bytes) {
  let lines = bytes.length && bytes.at(-1) !== 10 && !(bytes.at(-1) === 0 && bytes.at(-2) === 10) ? 1 : 0;
  for (let at = bytes.indexOf(10); at >= 0; at = bytes.indexOf(10, at + 1)) lines++;
  return lines;
}

const heading = (text) => {
  const made = element('h1', '', text);
  [made.id, made.tabIndex] = ['my-title', -1];
  return made;
};
const nameOf = (file) => shown(file.name || PLAIN.pasted);
/// Makes a name, or a missing line from the JSON, as safe as the engine makes the lines themselves:
/// these are the characters of `is_hostile` in src/text.rs.
const HOSTILE = /[\0-\x08\x0a-\x1f\x7f-\x9f\xad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b-\u180f\u200b-\u200f\u2028-\u202e\u2060-\u206f\u3164\ufe00-\ufe0d\ufeff\uffa0\ufff0-\ufffb\u{1bca0}-\u{1bca3}\u{1d173}-\u{1d17a}\u{e0000}-\u{e0fff}]/gu;
const shown = (text) => text.replace(HOSTILE, (c) => {
  const code = c.codePointAt(0).toString(16);
  return c.codePointAt(0) < 128 ? `\\x${code.padStart(2, '0')}` : `\\u{${code}}`;
});

function reading(percent) {
  const title = $('my-title');
  const words = PLAIN.reading(mine.lines);
  if (title?.textContent !== words) {
    $('mine').replaceChildren(heading(words), element('p', 'progress'));
    $('live').textContent = words;
  }
  $('mine').querySelector('.progress').textContent = percent === null ? '' : PLAIN.progress(percent);
  if ($('acts').firstChild?.textContent !== PLAIN.buttons.sample) {
    $('words').replaceChildren();
    $('acts').replaceChildren(buttonOf(PLAIN.buttons.sample, toSample));
  }
}

/// Nothing came of it. The page says why, and what else can be done.
function trouble(what) {
  mine?.engine?.stop();
  // A page has 4 GB at most, and each line takes some of it.
  if (what === 'stopped' && mine?.lines > 200_000) what = 'heavy';
  const [title, more] = PLAIN.trouble[what];
  [mine, gone, busy] = [{ trouble: what }, null, false];
  list.replaceChildren();
  rows = [];
  const parts = [heading(title), element('p', '', more)];
  if (['large', 'without', 'stopped', 'heavy'].includes(what)) {
    const shell = element('pre');
    shell.append(element('code', '', `${PLAIN.install}\n${PLAIN.run}`));
    shell.tabIndex = 0;
    parts.push(shell);
  }
  const acts = element('div', 'acts');
  acts.append(buttonOf(PLAIN.buttons.another, openFile, 'main'), buttonOf(PLAIN.buttons.sample, toSample));
  $('mine').replaceChildren(...parts, acts);
  say(title, [more], [], { isNew: false });
  $('words').replaceChildren();
  $('my-title').focus({ preventScroll: true });
}

/// Back to the night at Corrow House, as it was left.
function toSample() {
  asking?.stop();
  mine?.engine?.stop();
  [mine, asking, view, busy] = [null, null, sample, false];
  [gone, panel, asked] = [null, 'rest', []];
  $('record').setAttribute('aria-label', 'The record');
  $('mine').replaceChildren();
  $('mine').hidden = true;
  $('intro').hidden = false;
  document.body.classList.remove('own');
  write();
  update();
  settle();
  scroller().scrollTo({ top: 0, behavior: 'instant' });
  focus(rows[0]);
}

// ---- What was found ----

const what = () => (mine.found.format === 'csv' ? 'row' : 'line');

/// The missing lines of one answer of nor, in the order of the file. Lines of one kind that stand
/// in one place are one entry, as they are on the screen of the command.
function entriesOf(found, after = (line) => line) {
  const entries = [];
  for (const report of found.reports) {
    for (const absent of report.absent) {
      const { place: [lo, hi], likely, time, numbers, steps, until: end } = absent;
      const text = absent.parts.map((part) => (part.unknown ? '?' : shown(part.fixed ?? part.value))).join('');
      const many = steps ?? (numbers ? numbers[1] - numbers[0] + 1 : report.count ? 1 : 0);
      const last = entries.at(-1);
      const part = { lo: after(lo), hi: after(hi), numbers };
      if (last?.report === report && last.text === text && last.near === likely && time && last.time) {
        last.many += many;
        last.parts.push(part);
        [last.lo, last.hi] = [Math.min(last.lo, part.lo), Math.max(last.hi, part.hi)];
        last.time = [last.time[0], time[1]];
        continue;
      }
      // A day that no shop has belongs to no place in a file that is sorted by shop.
      const isNowhere = lo === 0 && hi === found.lines + 1 && !!steps;
      const label = numbers ? `${numbers.map((n) => String(n)).join(' to ')}` : end ? `${text} to ${end}` : text;
      entries.push({ report, text, words: label, near: likely, at: after(likely), lo: part.lo, hi: part.hi, parts: [part], time, many, isNowhere });
    }
  }
  return entries;
}

/// When a missing line was due, or between which moments. The day is left out if it is the same.
function when({ time, report }) {
  if (!time) return '';
  const [early, late] = time;
  const clockOf = (text) => text.match(/\d\d:\d\d(:\d\d)?([.,]\d+)?/)?.[0].replace(/[.,]\d+$/, '');
  const hours = [early, late].map(clockOf);
  const isOneDay = hours.every(Boolean) && early.replace(/\d\d:\d\d.*/, '') === late.replace(/\d\d:\d\d.*/, '');
  const [from, to] = isOneDay ? hours : [early, late];
  if (from === to) return `${early === late && / come every /.test(report.why) ? 'due' : 'about'} ${from}`;
  return `${from} to ${to}`;
}

const said = (entry) => [when(entry), entry.words, entry.many > 1 ? PLAIN.many(entry.many, entry.report.steps ? 'step' : what())
  : entry.report.silent_ms !== undefined ? PLAIN.silent(entry.report.silent_ms) : ''].filter(Boolean).join(' ');

/// The left column: what is missing first, and how far to trust that second.
function tell(file) {
  const { found, report, shares } = file;
  const entries = entriesOf(found);
  file.entries = entries;
  const defended = found.audit.one_line.rebuild + found.audit.one_line.notice;
  const isNothing = !defended && !found.reports.length;
  const odd = found.reports.filter(({ label }) => label === 'unusual').length;
  const title = found.missing ? PLAIN.missing(found.missing, what()) : isNothing ? PLAIN.nothing : odd ? PLAIN.odd(odd) : PLAIN.none;
  const disc = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  for (const [name, value] of Object.entries({ class: 'disc', id: 'my-disc', viewBox: '-101 -101 202 202', role: 'img' })) disc.setAttribute(name, value);
  const parts = [disc, element('p', 'quiet', PLAIN.about(nameOf(file), file.lines)), heading(title)];
  const add = (text, className) => parts.push(element('p', className, text));
  if (file.isFirst) add(PLAIN.only);
  if (isNothing) add(PLAIN.silence);
  else if (!found.missing && !odd) {
    // All but what could vanish. The command never rounds to nothing or to all: "under 1%".
    const [, side, lost] = shares[2].match(/^(over |under )?(\d+)%$/);
    add(PLAIN.covers(`${{ 'over ': 'under ', 'under ': 'over ' }[side] ?? ''}${100 - lost}%`, what()));
  }
  if (found.reports.some(({ label }) => label !== 'edge')) add(PLAIN.clue);
  if (file.lines < SHORT) add(PLAIN.short);
  const acts = element('div', 'acts');
  if (found.table) {
    add(PLAIN.table(found.table.columns.length));
    acts.append(buttonOf(PLAIN.asLines, () => begin(file.held, file.name, false, true)));
  } else if (file.asLines) {
    add(PLAIN.lines);
    acts.append(buttonOf(PLAIN.asTable, () => begin(file.held, file.name)));
  }
  acts.prepend(buttonOf(PLAIN.buttons.copy, () => copy(file)), buttonOf(PLAIN.buttons.picture, () => showPicture(file)),
    buttonOf(PLAIN.buttons.another, openFile));
  acts.append(buttonOf(PLAIN.buttons.sample, toSample, 'link'));
  parts.push(acts);
  // One entry for each report, the surest first, in the order of the command.
  const heads = found.reports.map((one) => entries.find((entry) => entry.report === one)).filter(Boolean);
  if (heads.length) {
    const all = element('ol', 'found');
    all.setAttribute('aria-label', title);
    for (const entry of heads.slice(0, LISTED)) {
      const item = element('li');
      const button = buttonOf('', () => toEntry(entry));
      const others = entry.report.count - entry.many;
      const words = cutTo(said(entry), 300) + (others > 0 && entry.many ? ` ${PLAIN.others(others)}` : '');
      button.append(element('span', 'place', entry.isNowhere ? PLAIN.nowhere : PLAIN.after(entry.near)), element('span', 'words', words),
        element('em', '', PLAIN.labels[entry.report.label]), element('span', 'why', PLAIN.why));
      item.append(button);
      all.append(item);
    }
    parts.push(all);
    if (heads.length > LISTED) add(PLAIN.more(heads.length - LISTED));
    if (heads.some(({ report: { label } }) => label === 'unusual')) add(PLAIN.unusual, 'quiet');
  }
  add(PLAIN.audit(what()), 'audit');
  const key = element('ul', 'key');
  Object.keys(PLAIN.marks).forEach((fate, at) => {
    const item = element('li', fate);
    item.append(element('span', 'mark'), element('span', '', PLAIN.marks[fate].key), element('span', 'count', shares[at]));
    key.append(item);
  });
  parts.push(key);
  // The command's own sentences about whole groups. The first line of the screen names the file.
  for (const line of report.split('\n').slice(1).filter((one) => one.startsWith('If every '))) add(cutTo(PLAIN.plainly(line), 400));
  file.note = element('p', 'quiet');
  parts.push(file.note);
  if (file.lines > DRAWN) parts.push(jumper(file));
  $('mine').replaceChildren(...parts);
}

const cutTo = (text, most) => (text.length > most ? `${text.slice(0, most)}${PLAIN.cut(text.length - most)}` : text);

function jumper(file) {
  const box = element('p', 'jump');
  const field = element('input');
  [field.type, field.min, field.max, field.inputMode, field.id] = ['number', 1, file.lines, 'numeric', 'line'];
  const label = element('label', '', PLAIN.jump);
  label.htmlFor = 'line';
  const go = async () => {
    const line = Math.min(Math.max(Math.round(Number(field.value)) || 1, 1), file.lines);
    if (busy) return;
    // A line that is out goes back before it is looked at.
    if (gone && line >= gone.from && line <= gone.to) await putBack_();
    if (mine !== file) return;
    field.value = line;
    file.jump = line;
    await draw();
    if (mine !== file || !rows[line - 1]) return;
    focus(rows[line - 1]);
    preview_(rows[line - 1]);
    reveal([rows[line - 1]], { isMiddle: true });
  };
  field.onkeydown = (event) => { if (event.key === 'Enter') go(); };
  box.append(label, field, buttonOf(PLAIN.go, go));
  return box;
}

// ---- Its lines ----

/// Which lines are drawn: all of them, or those around each gap and around a line that was asked for.
function planOf(file) {
  const drawn = new Set();
  const add = (from, to) => {
    for (let at = Math.max(from, 1); at <= Math.min(to, file.lines); at++) drawn.add(at);
  };
  const entries = file.now ?? file.entries;
  const places = entries.filter((entry) => !entry.isNowhere);
  if (file.lines + places.length <= DRAWN) {
    add(1, file.lines);
    return { drawn, places, shown: '' };
  }
  if (file.jump) add(file.jump - JUMPED, file.jump + JUMPED);
  if (gone) add(gone.from - AROUND, gone.to + AROUND);
  const isNew = (entry) => file.fresh?.includes(entry);
  const gaps = [];
  for (const entry of [...places].sort((a, b) => isNew(b) - isNew(a))) {
    if (drawn.size + gaps.length + 1 + 2 * AROUND > DRAWN) break;
    add(entry.at - AROUND + 1, entry.at + AROUND);
    // The reasons speak of these lines, so they should be there to be seen.
    if (!gone && drawn.size + 3 * (AROUND + 1) < DRAWN) for (const line of entry.report.because) add(line, line);
    gaps.push(entry);
  }
  if (!drawn.size) add(1, 2 * JUMPED);
  // The newest came first only to be sure of a place. Now all stand as they happened.
  return { drawn, places: places.filter((entry) => gaps.includes(entry)), shown: !places.length ? PLAIN.start : gaps.length < places.length ? PLAIN.aroundSome(gaps.length, places.length) : PLAIN.around };
}

/// Draws the lines and what is missing between them.
async function draw({ writes = false } = {}) {
  const file = mine;
  const { drawn, places, shown: part } = planOf(file);
  const wanted = [...drawn].filter((line) => !file.texts.has(line));
  if (file.texts.size > 5 * DRAWN) file.texts.clear();
  if (wanted.length) for (const one of await question(file.engine, { rows: [...drawn].filter((line) => !file.texts.has(line)) })) file.texts.set(one.line, one);
  if (mine !== file) return;
  file.note.textContent = part ? PLAIN.partly(part) : '';
  file.note.hidden = !part;
  rows = [];
  const made = [];
  const ghostsAt = new Map();
  for (const entry of places) ghostsAt.set(entry.at, [...(ghostsAt.get(entry.at) ?? []), entry]);
  const ghosts = (at) => {
    for (const entry of ghostsAt.get(at) ?? []) made.push(ghostRow(file, entry, writes));
  };
  ghosts(0);
  let before = 0;
  const skip = (n) => {
    if (n > 0) made.push(element('li', 'skip', PLAIN.skipped(n)));
  };
  for (const line of [...drawn].sort((a, b) => a - b)) {
    skip(line - before - 1);
    before = line;
    rows[line - 1] = lineRow(file, file.texts.get(line));
    made.push(rows[line - 1]);
    ghosts(line);
  }
  skip(file.lines - before);
  list.replaceChildren(...made);
  list.style.setProperty('--digits', `${String(file.lines).length}ch`);
  if (gone) for (let line = gone.from; line <= gone.to; line++) if (rows[line - 1]) rows[line - 1].hidden = true;
  const isOut = (at) => gone && at >= gone.from - 1 && at < gone.to;
  const first = visible()[0];
  if (first) stopAt(first);
  const [written, noticed, lost] = file.shares;
  drawDisc($('my-disc'), file.lines, (at) => (isOut(at) || isAside(file, at) ? undefined : FATES[file.marks[at]]),
    places.filter(isCounted).map((entry) => entry.at), `Disc of ${counted(file.lines, 'line')}. If one were deleted: ${written} put back, ${noticed} noticed, ${lost} never known.`);
}

/// What may just fall outside the file is no gap, so the disc leaves it out.
const isCounted = ({ report }) => report.label !== 'edge';

/// The header of a table, and the further lines of a row that has several, have no mark of their own.
function isAside(file, at) {
  const line = file.texts.get(at + 1);
  return !!line && (line.sort !== 'row' || line.first !== line.line);
}

function lineRow(file, { line, first, sort, text, cut }) {
  const fate = sort === 'row' ? FATES[file.marks[first - 1]] : 'aside';
  const words = text + (cut ? PLAIN.cut(cut) : '');
  const label = `Line ${line}: ${cutTo(words, 300)}${sort === 'row' ? `. If removed: ${PLAIN.marks[fate].row}.` : ''}`;
  const item = row(fate, element('span', 'mark'), String(line), words, label);
  item.dataset.line = line - 1;
  return item;
}

function ghostRow(file, entry, writes) {
  const label = PLAIN.labels[entry.report.label];
  const words = cutTo(said(entry), 2000);
  const item = row('ghost', element('span', 'plus', '+'), '', words, `${label[0].toUpperCase()}${label.slice(1)}, ${PLAIN.after(entry.at)}: ${cutTo(words, 300)}`);
  item.firstChild.append(element('em', '', label));
  const isNew = !!file.fresh?.includes(entry);
  item.dataset.ghost = isNew ? 'new' : 'old';
  item.classList.toggle('writes', writes && isNew);
  item.entry = entry;
  return item;
}

/// Without times there is none that could come back wrong.
const hasTimes = () => mine.found.format !== 'csv' && mine.found.from !== null;
const named = (column) => cutTo(shown(column), 60);

/// A missing line that was chosen in the list.
async function toEntry(entry) {
  if (busy) return;
  const file = mine;
  if (gone) await putBack_();
  if (mine !== file) return;
  let item = entryRow(entry);
  if (!item && !entry.isNowhere) {
    file.jump = entry.near || 1;
    await draw();
    item = entryRow(entry);
  }
  if (item) choose_(item);
  else if (!entry.isNowhere && rows[(entry.near || 1) - 1]) {
    reveal([rows[(entry.near || 1) - 1]], { isMiddle: true });
    explain(entry);
  } else explain(entry);
}
const entryRow = (entry) => [...list.querySelectorAll('.ghost')].find((item) => item.entry === entry);

// ---- What is said of a line ----

/// The evidence behind one report.
function explain(entry) {
  // With a line out, nor counts the lines of the copy. The reason must speak of those on the screen,
  // so it is the one that the whole file gave. What only the copy lacks has none.
  const known = gone ? mine.entries.find((one) => one.text === entry.text && one.report.label === entry.report.label
    && one.report.code === entry.report.code && overlaps(one, entry)) : entry;
  const small = entry.report.label === 'edge' ? [PLAIN.uncounted] : [];
  if (known) small.push(cutTo(reasonIn(known.report), 600));
  if (known?.report.because.length) small.push(PLAIN.because(known.report.because));
  say(PLAIN.found, small, gone ? [[PLAIN.buttons.putBack, putBack_]] : [], { isGhostly: true, isNew: true });
  for (const line of known?.report.because ?? []) rows[line - 1]?.classList.add('rests');
}
const reasonIn = ({ why }) => capital(shown(PLAIN.plainly(why)));

function settle_(how) {
  for (const item of list.querySelectorAll('.now, .rests')) item.classList.remove('now', 'rests');
  if ($('my-disc')) light($('my-disc'));
  if (!mine?.found) return;
  if (!gone?.came) {
    const { words, hint, tap } = PLAIN.rest;
    say(words, [narrow.matches || touch.matches ? tap : hint], [], { isNew: false, ...how });
    return;
  }
  const { from, came } = gone;
  const isRow = !hasTimes() && came === 'rebuild';
  say((isRow ? PLAIN.removed.row : PLAIN.removed[came])(from), [PLAIN.kept[came], PLAIN.next],
    [[PLAIN.buttons.putBack, putBack_]], { isGhostly: !['vanish', 'broken'].includes(came), isNew: true, ...how });
}

function preview_(item, asks = narrow.matches || isAsking) {
  if (busy || !mine?.found) return;
  settle_({ isAloud: false });
  item.classList.add('now');
  if (item.dataset.ghost) return;
  const file = mine;
  const at = Number(item.dataset.line);
  const line = file.texts.get(at + 1);
  light($('my-disc'), at, file.lines);
  const leave = () => {
    settle_();
    focus(item);
  };
  if (line.sort !== 'row') {
    say(line.sort === 'header' ? PLAIN.header : PLAIN.blank, [], asks ? [[PLAIN.buttons.leave, leave]] : null, { isAloud: false });
    isAsking = asks;
    return;
  }
  const fate = FATES[file.marks[line.first - 1]];
  const isTable = file.found.format === 'csv';
  const words = !hasTimes() && fate === 'rebuild' ? PLAIN.preview.row : PLAIN.preview[fate];
  const acts = asks ? [[PLAIN.buttons.remove, () => remove_(at), 'main'], [PLAIN.buttons.leave, leave]] : null;
  const grid = file.found.table?.grid;
  const first = fate === 'vanish' ? (!isTable && (at === 0 || at === file.lines - 1) ? [PLAIN.edge] : [])
    : isTable ? [grid ? PLAIN.grid({ key: grid.key.map(named), step: named(grid.step) }) : PLAIN.otherRows] : [];
  const tellIt = (small, acts_) => {
    say(words, small, acts_, { isAloud: false });
    isAsking = asks;
  };
  tellIt(first, acts);
  if (isTable || fate === 'vanish') return;
  question(file.engine, { why: at + 1 }).then((held) => {
    if (mine !== file || busy || !item.classList.contains('now') || !held) return;
    tellIt([...new Set(held.reasons.map((reason_) => cutTo(reasonIn(reason_), 400))), ...(held.more ? [PLAIN.andMore(held.more)] : [])], null);
    for (const { because } of held.reasons) for (const one of because) rows[one - 1]?.classList.add('rests');
  });
}

// ---- Removing a line ----

/// Does one stretch of the file reach into the other? In a table the order of the rows often means
/// nothing, so there a place excludes nothing.
const overlaps = (x, y) => mine.found.format === 'csv' || Math.max(x.lo, y.lo) < Math.min(x.hi, y.hi);

/// What is new in the answer about the copy, and may stand for the lines `from` to `to`, which were
/// taken out. This follows the judge of the scoreboard, `fresh` in score/src/trial.rs: something that
/// was missing before excuses one thing with the same label and words in the same place, and no more.
/// Of a table, the key and the step say which row is meant: docs/scoreboard.md section 2.
function freshOf(before, now, from, to) {
  const known = new Map();
  for (const entry of before) {
    for (const part of entry.parts) {
      const kind = `${entry.report.label} ${entry.text}`;
      if (!known.has(kind)) known.set(kind, []);
      known.get(kind).push({ ...part, guest: null });
    }
  }
  const holds = (old, part) => (!old.numbers || !part.numbers ? !old.numbers === !part.numbers
    : old.numbers[0] <= part.numbers[0] && part.numbers[1] <= old.numbers[1]);
  const moved = (old, part) => (old.lo !== part.lo) + (old.hi !== part.hi);
  const all = now.flatMap((entry) => entry.parts.map((part) => {
    const excuses = (known.get(`${entry.report.label} ${entry.text}`) ?? []).filter((old) => overlaps(old, part) && holds(old, part));
    return { entry, excuses, least: Math.min(2, ...excuses.map((old) => moved(old, part))) };
  }));
  // What has not moved is excused first. Where there is no room, a guest may move on.
  const settles = (one, asked) => one.excuses.some((old) => {
    if (asked.has(old)) return false;
    asked.add(old);
    if (old.guest && !settles(old.guest, asked)) return false;
    old.guest = one;
    return true;
  });
  const news = new Set(all.sort((a, b) => a.least - b.least).filter((one) => !settles(one, new Set())).map(({ entry }) => entry));
  return now.filter((entry) => news.has(entry) && (entry.report.by?.length || (entry.lo < from && entry.hi > to)));
}

async function remove_(at) {
  const file = mine;
  if (busy || !file?.found) return;
  const line = file.texts.get(at + 1);
  if (line.sort !== 'row') return preview_(rows[at], false);
  busy = true;
  const { first: from, last: to } = line;
  const fate = FATES[file.marks[from - 1]];
  settle_({ isAloud: false });
  // What was taken out before goes back first.
  if (gone) {
    [gone, file.now, file.fresh] = [null, null, null];
    await draw();
    if (mine !== file) return;
  }
  const items = Array.from({ length: to - from + 1 }, (_, n) => rows[from - 1 + n]).filter(Boolean);
  await close(items);
  if (mine !== file) return;
  gone = { from, to };
  for (const item of items) item.hidden = true;
  const slow = setTimeout(() => say(PLAIN.again.words(from), [PLAIN.again.small], [[PLAIN.stop, () => asking?.stop()]], { isNew: true }), 400);
  const [read] = await Promise.all([examine(file, [from, to], (percent) => {
    const small = $('words').querySelector('small');
    if (small?.textContent.startsWith(PLAIN.again.small)) small.textContent = `${PLAIN.again.small} ${PLAIN.progress(percent)}`;
  }), wait(350)]);
  clearTimeout(slow);
  read?.engine.stop();
  if (mine !== file) return;
  asking = null;
  // If nothing is left, or nothing that can be read, there is nothing to say either.
  if (!read || !['read', 'problem'].includes(read.kind)) {
    [gone, busy] = [null, false];
    await draw();
    settle_();
    return read && trouble('stopped');
  }
  const after = (n) => (n < from ? n : n + to - from + 1);
  const found = read.kind === 'read' ? JSON.parse(read.found) : { reports: [], lines: 0, format: file.found.format };
  file.now = entriesOf(found, after);
  file.fresh = found.format === file.found.format ? freshOf(file.entries, file.now, from, to) : [];
  gone.came = outcome(file, line, fate);
  await draw({ writes: true });
  const ghost = list.querySelector('[data-ghost=new]');
  const there = visible();
  const target = ghost ?? there.find((item) => Number(item.dataset.line) >= to) ?? there.at(-1);
  settle_();
  if (target) {
    focus(target);
    reveal([target], { isMiddle: true, glides: true });
  }
  busy = false;
}

/// Compares what nor had promised with what it said once the line was gone.
function outcome({ fresh }, { text, cut }, fate) {
  const counted_ = fresh.filter(isCounted);
  if (!counted_.length) return fate !== 'vanish' ? 'broken' : fresh.length ? 'uncounted' : 'vanish';
  if (fate === 'vanish') return 'better';
  if (fate === 'notice') return 'notice';
  return counted_.some((one) => isSame(one.text, text, cut)) ? 'rebuild' : 'almost';
}

/// Is this the line that was taken out, all but its time? So its beginning and its end together are
/// what came back. Spaces beside the time and codes for colours are not promised either.
function isSame(back, line, isCut) {
  // A byte that is no character is one `\ufffd` in the JSON, and `\xff` in the line.
  const [a, b] = [back, line].map((text) => shown(text).replace(/\\x1b\[[ -?]*[@-~]/g, '').replace(/(\\x[89a-f][0-9a-f]|\ufffd)+/g, '\ufffd')
    .replace(/\s+/g, ' ').trim());
  let [start, end] = [0, 0];
  while (start < a.length && a[start] === b[start]) start++;
  while (end < a.length && a.at(-1 - end) === b.at(-1 - end)) end++;
  // Of a very long line only the beginning is here. All of that must be in what came back.
  return isCut ? a.includes(b.slice(-500)) : start + end >= a.length;
}

async function putBack_() {
  const file = mine;
  if (busy || !gone || !file?.found) return;
  const at = gone.from - 1;
  [gone, file.now, file.fresh] = [null, null, null];
  await draw();
  if (mine !== file) return;
  settle_();
  if (!rows[at]) return;
  focus(rows[at]);
  reveal([rows[at]], { isMiddle: true, glides: true });
}

function choose_(item) {
  if (busy) return;
  settle_({ isAloud: false });
  item.classList.add('now');
  explain(item.entry);
  if (item.dataset.ghost === 'new') settle_();
  item.classList.add('now');
  focus(item);
  reveal([item], { isMiddle: true, glides: true });
}

const own = { preview: preview_, remove: remove_, choose: choose_, restore: putBack_, settle: settle_, leave: settle_ };

// ---- The report and the picture, to take along ----

const isLight = { '--page': '#e6eaea', '--ink': '#17201f', '--quiet': '#4f5c5a', '--ghost': '#0b4fa8' };

function showing(title, ...parts) {
  const head = element('h2', '', title);
  head.id = 'showing-title';
  const acts = element('div', 'acts');
  acts.append(buttonOf(PLAIN.buttons.close, () => $('showing').close()));
  $('showing').replaceChildren(head, ...parts, acts);
  $('showing').showModal();
}

/// In the frame the browser refuses `navigator.clipboard`. This older way is allowed after a click.
function copy(file) {
  const text = element('textarea');
  [text.value, text.readOnly, text.rows] = [file.report, true, 8];
  text.setAttribute('aria-label', PLAIN.buttons.copy);
  const pressed = document.activeElement;
  document.body.append(text);
  text.select();
  const isCopied = document.execCommand('copy');
  text.remove();
  pressed?.focus({ preventScroll: true });
  if (isCopied) say(PLAIN.copied, [], null, { isNew: true });
  else {
    showing(PLAIN.buttons.copy, element('p', '', PLAIN.uncopied), text);
    text.select();
  }
}

/// 1200 by 630, always in the light colours: the disc, the three numbers, and the name of the tool.
function pictureOf(file) {
  const canvas = element('canvas');
  [canvas.width, canvas.height] = [1200, 630];
  const pen = canvas.getContext('2d');
  const fonts = getComputedStyle(document.documentElement);
  const voice = fonts.getPropertyValue('--voice');
  pen.fillStyle = isLight['--page'];
  pen.fillRect(0, 0, 1200, 630);
  pen.save();
  pen.translate(320, 315);
  pen.scale(2.45, 2.45);
  pen.strokeStyle = isLight['--ink'];
  for (const [, d, width] of strokes(ticksOf(file.lines, (at) => (isAside(file, at) ? undefined : FATES[file.marks[at]])))) {
    pen.lineWidth = width;
    pen.stroke(new Path2D(d));
  }
  pen.strokeStyle = isLight['--ghost'];
  pen.lineWidth = 3;
  for (const entry of file.entries) if (!entry.isNowhere && isCounted(entry)) pen.stroke(new Path2D(tick(entry.at, file.lines, 20, 100)));
  pen.restore();
  file.shares.forEach((share_, at) => {
    const y = 145 + at * 130;
    pen.fillStyle = isLight['--ink'];
    pen.font = `72px ${voice}`;
    pen.fillText(share_, 640, y);
    pen.fillStyle = isLight['--quiet'];
    pen.font = `30px ${voice}`;
    pen.fillText(PLAIN.picture.lines[at], 642, y + 38);
  });
  pen.fillStyle = isLight['--ink'];
  pen.font = `30px ${voice}`;
  pen.fillText(PLAIN.picture.name, 640, 545);
  return canvas.toDataURL('image/png');
}

function showPicture(file) {
  const image = element('img');
  [image.width, image.height] = [1200, 630];
  image.alt = PLAIN.picture.alt(file.shares, what());
  image.src = pictureOf(file);
  showing(PLAIN.picture.title, image, element('p', '', PLAIN.picture.how));
}
