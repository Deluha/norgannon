// What the page does with the sample, and what both records share: rows, disc, panel, pointer and
// keys. own.js does the rest for a visitor's own file. This decides nothing about the sample: `found`
// holds, for each line, the mark, the reasons, and what nor said once that line was really gone.
// build.mjs wrote it. Text enters the page only through textContent.
import { MARKS, STORY } from './story.js';

const $ = (id) => document.getElementById(id);
const found = JSON.parse($('found').textContent);
const list = $('rows');
const narrow = matchMedia('(max-width: 999px), (max-height: 559px)'); // as in page.css
const still = matchMedia('(prefers-reduced-motion: reduce)');
const touch = matchMedia('(hover: none)');

// One removal at a time: `gone` is null, { line }, or { visit: true }.
let record = found.plain;
let gone = null;
let panel = 'rest';   // what is said when nobody points at a line
let busy = false;     // a row is closing or a line is writing itself in
let asked = [];       // questions about Corrow, the latest last
let hasRemoved = false;
let isAsking = false; // the buttons are Remove it and Leave it
let rows = [];        // one element for each line of the record. Of a long file, only some are there

const clock = (minutes) =>
  [Math.floor(minutes / 60) % 24, minutes % 60].map((n) => String(n).padStart(2, '0')).join(':');

function element(name, className, text) {
  const made = document.createElement(name);
  if (className) made.className = className;
  if (text !== undefined) made.textContent = text;
  return made;
}

// ---- The record ----

/// One row. `place` is its time, or its number in a visitor's file.
function row(className, mark, place, text, label) {
  const item = element('li', className);
  const button = element('button', 'row');
  button.type = 'button';
  button.tabIndex = -1;
  button.setAttribute('aria-label', label);
  button.append(mark, element('time', '', place), element('span', 'words', text));
  item.append(button);
  return item;
}

function write() {
  rows = record.lines.map((line, at) => {
    const label = `${clock(line.time)}, ${line.text}. If removed: ${MARKS[line.fate].row}.`;
    const item = row(line.fate, element('span', 'mark'), clock(line.time), line.text, label);
    item.dataset.line = at;
    return item;
  });
  list.replaceChildren(...rows);
  drawKey();
}

const isGone = (at) => (gone?.visit ? record.visit.gone.includes(at) : gone?.line === at);

/// What is missing now: first what the visitor took out, then what was missing before.
function missing() {
  const line = gone && !gone.visit ? record.lines[gone.line] : {};
  const fresh = gone?.visit ? record.visit.ghosts : line.ghost ? [line.ghost] : [];
  return { fresh, old: line.old ?? record.old };
}

/// Shows what is there and what is not. `upTo` holds the new lines back while nothing may happen.
function update({ isWaiting = false, writes = false } = {}) {
  rows.forEach((item, at) => { item.hidden = isGone(at); });
  for (const item of list.querySelectorAll('.ghost')) item.remove();
  const { fresh, old } = missing();
  const news = isWaiting ? [] : fresh.map((ghost) => [ghost, 'new']);
  // After the same line, the one that is put in last stands first.
  const ghosts = old.later ? [[old, 'old'], ...news] : [...news, [old, 'old']];
  for (const [ghost, age] of ghosts) {
    const when = `${ghost.due ? 'due' : 'about'} ${clock(ghost.time)}`;
    const item = row('ghost', element('span', 'plus', '+'), when, ghost.text, `Missing, ${when}: ${ghost.text}.`);
    item.firstChild.append(element('em', '', 'missing'));
    item.dataset.ghost = age;
    item.classList.toggle('writes', writes && age === 'new');
    if (ghost.place < 0) list.prepend(item);
    else rows[ghost.place].after(item);
  }
  if (!list.querySelector('[tabindex="0"]:not([hidden] *)')) stopAt(visible()[0]);
  const shares = Object.keys(MARKS).map(share);
  drawDisc($('disc'), record.lines.length, (at) => (isGone(at) ? undefined : record.lines[at].fate),
    ghosts.map(([ghost]) => ghost.place + 0.5), `Disc of ${record.lines.length} lines: ${shares[0]}% written back, `
    + `${shares[1]}% noticed, ${shares[2]}% lost. Missing now: ${ghosts.length}.`);
}

const visible = () => [...list.children].filter((item) => !item.hidden && !item.classList.contains('skip'));

/// The record is one stop for the Tab key: the row where the visitor was last.
function stopAt(item) {
  for (const button of list.querySelectorAll('[tabindex="0"]')) button.tabIndex = -1;
  item.firstChild.tabIndex = 0;
}

let isMoved = false; // the page moves the focus now, not the visitor
function focus(item) {
  stopAt(item);
  isMoved = true;
  item.firstChild.focus({ preventScroll: true });
  isMoved = false;
}

const scroller = () => (narrow.matches ? window : $('record'));

/// The part of the window in which rows can be seen.
function frame() {
  // The sheet may be out of sight, below or above. It comes back with the rows.
  if (narrow.matches) return { top: $('yours').parentElement.offsetHeight, bottom: innerHeight - $('say').offsetHeight };
  const { top, bottom } = $('record').getBoundingClientRect();
  return { top: Math.max(top, 0), bottom: Math.min(bottom, innerHeight) };
}

/// Brings rows into sight, if they are not: to the middle, or only as far as needed.
function reveal(items, { isMiddle = false, glides = false } = {}) {
  const top = items[0].getBoundingClientRect().top;
  const bottom = items.at(-1).getBoundingClientRect().bottom;
  const space = frame();
  const margin = isMiddle ? 40 : 4;
  let by = 0;
  if (bottom > space.bottom - margin) by = bottom - space.bottom + margin;
  if (top - by < space.top + margin) by = top - space.top - margin;
  if (!by) return false;
  if (isMiddle) by = (top + bottom - space.top - space.bottom) / 2;
  const isNear = Math.abs(by) < 1500;
  scroller().scrollBy({ top: by, behavior: glides && isNear && !still.matches ? 'smooth' : 'instant' });
  return true;
}

/// Changes the record while one row stays where it is on the screen.
function keeping(item, change) {
  const before = item.getBoundingClientRect().top;
  change();
  const by = item.getBoundingClientRect().top - before;
  if (by) scroller().scrollBy({ top: by, behavior: 'instant' });
}

// ---- The disc: one tick for each line, clockwise from the top ----

const TICKS = 360; // above so many lines, one tick covers several and shows the weakest
const REACH = { rebuild: 92, notice: 68, vanish: 49 };

/// What each tick shows. `fateOf` gives the mark of a line, or nothing if the line is gone.
function ticksOf(lines, fateOf) {
  const count = Math.min(lines, TICKS);
  const weakest = Object.keys(REACH).reverse();
  return Array.from({ length: count }, (_, tick) => {
    const [from, to] = [tick, tick + 1].map((n) => Math.ceil((n * lines) / count));
    const covered = new Set();
    for (let at = from; at < to; at++) covered.add(fateOf(at));
    return weakest.find((fate) => covered.has(fate));
  });
}

/// `at` counts lines, and a missing line stands between two of them.
function tick(at, lines, from, to) {
  const angle = (at / lines) * 2 * Math.PI - Math.PI / 2;
  const point = (r) => `${(r * Math.cos(angle)).toFixed(2)} ${(r * Math.sin(angle)).toFixed(2)}`;
  return `M${point(from)}L${point(to)}`;
}

/// The lines of the drawing: for each mark, what it looks like, and how wide it is.
function strokes(ticks) {
  const width = Math.min(2.6, 280 / ticks.length).toFixed(2);
  return Object.entries(REACH).map(([fate, reach]) => [fate,
    ticks.map((one, at) => (one === fate ? tick(at, ticks.length, 46, reach) : '')).join(''), fate === 'vanish' ? '1.6' : width]);
}

/// `places` are the numbers of lines before which something is missing.
function drawDisc(disc, lines, fateOf, places, label) {
  const path = (className, d, width) => {
    const made = document.createElementNS('http://www.w3.org/2000/svg', 'path');
    made.setAttribute('class', className);
    made.setAttribute('d', d || 'M0 0');
    if (width) made.setAttribute('stroke-width', width);
    return made;
  };
  const inward = places.map((place) => tick(place, lines, 20, 100)).join('');
  disc.replaceChildren(...strokes(ticksOf(lines, fateOf)).map((one) => path(...one)), path('gone', inward), path('here', ''));
  disc.setAttribute('aria-label', label);
}

/// Lights the tick of one line, or none.
function light(disc, at, lines) {
  disc.lastChild?.setAttribute('d', at === undefined ? 'M0 0' : tick(at, lines, 40, 100));
}

const share = (fate) =>
  Math.round((100 * record.lines.filter((line) => line.fate === fate).length) / record.lines.length);

function drawKey() {
  const entries = Object.entries(MARKS).map(([fate, { key }]) => {
    const item = element('li', fate);
    item.append(element('span', 'mark'), element('span', '', key), element('span', 'count', `${share(fate)}%`));
    return item;
  });
  const before = element('li', 'before');
  const jump = element('button');
  jump.type = 'button';
  jump.append(element('span', 'plus', '+'), element('span', '', STORY.before.text), element('span', 'count', STORY.before.count(1)));
  jump.onclick = () => choose(list.querySelector('[data-ghost=old]'));
  before.append(jump);
  $('key').replaceChildren(...entries, before);
}

// ---- What I say ----

/// Fills the panel. Each of `acts` is [text, what it does, class]; `null` leaves the buttons alone.
/// `isNew` says that the words must be read, so the column may move for them.
function say(words, small, acts, { isGhostly = false, isAloud = true, isNew = panel !== 'rest' || !isAloud } = {}) {
  $('say').classList.toggle('ghostly', isGhostly);
  $('words').replaceChildren(element('p', '', words), ...small.map((text) => element('small', '', text)));
  if (acts) {
    isAsking = false;
    // A button that was pressed is replaced, and the focus must not get lost with it.
    const pressed = $('acts').contains(document.activeElement) ? document.activeElement.textContent : null;
    $('acts').replaceChildren(...acts.map(([text, act, className]) => {
      const made = element('button', className, text);
      [made.type, made.onclick] = ['button', act];
      return made;
    }));
    if (pressed !== null) {
      const all = [...$('acts').children];
      const next = all.find((button) => button.textContent === pressed) ?? all[0];
      if (next) next.focus({ preventScroll: true });
      else focus(list.querySelector('[tabindex="0"]').parentElement);
    }
  }
  // In a low window the buttons would cover the words, so the column moves up.
  const column = document.querySelector('.about');
  const hidden = $('say').getBoundingClientRect().bottom - column.getBoundingClientRect().bottom;
  if (!narrow.matches && hidden > 0 && isNew) column.scrollTop += hidden + 20;
  if (isAloud) $('live').textContent = [words, ...small].join(' ');
}

const { buttons } = STORY;
const putBack = () => [buttons.putBack, restore];
const wholeVisit = () => [buttons.visit(record.visit.who), takeVisit];

const SAY = {
  rest(how) {
    const isNumbered = record === found.numbered;
    const hint = narrow.matches || touch.matches ? STORY.rest.tap : STORY.rest.hint;
    const acts = [...(hasRemoved || !narrow.matches ? [wholeVisit()] : []), ...(isNumbered ? [[buttons.unnumber, unnumber]] : [])];
    say(isNumbered ? STORY.rest.numbered : STORY.rest.words, [hint], acts, how);
  },
  removed(how) {
    const { text, fate, edge, ghost } = record.lines[gone.line];
    const kept = ghost?.due ? STORY.kept.due(clock(ghost.time)) : STORY.kept[edge ?? fate];
    say(STORY.removed[edge === 'uncounted' ? edge : fate](text), [kept, STORY.next],
      [putBack(), wholeVisit(), [buttons.how, () => turnTo('explained'), 'link']], { isGhostly: fate !== 'vanish', ...how });
  },
  explained(how) {
    say(STORY.explained.words, [STORY.explained.small(record.lines.length)], [putBack(), wholeVisit()], how);
  },
  visit(how) {
    const { visit, visits } = record;
    if (record === found.plain) {
      say(STORY.visit.words(visit.gone.length), [STORY.visit.small], [[buttons.number, number, 'main'], putBack()], how);
      return;
    }
    say(STORY.numbered.words(visit.before, visit.after),
      [STORY.numbered.small, STORY.numbered.tried(visits.all, found.plain.visits.noticed, visits.noticed)],
      [putBack()], { isGhostly: true, ...how });
  },
  corrow(how) {
    const disc = record.old.text.match(/\d+/)[0];
    const heard = record.lines.find((line) => line.text.startsWith(`plate: disc ${disc} heard`));
    const answers = STORY.corrow.answers(disc, heard.text.match(/(\d+) minutes/)[1]);
    const latest = answers.find(([question]) => question === asked.at(-1));
    const acts = answers.map(([question]) => [question, () => {
      asked = [...asked.filter((other) => other !== question), question];
      turnTo('corrow');
    }, asked.includes(question) ? 'asked' : '']);
    const small = latest ? [] : [record.old.why, STORY.corrow.small];
    if (asked.length === answers.length) {
      small.push(STORY.corrow.last);
      acts.push([buttons.yours, openFile, 'main']);
    }
    if (gone) acts.push(putBack());
    say(latest ? latest[1] : STORY.corrow.words, small, acts, { isGhostly: true, ...how });
  },
};

/// Says what fits the present state. A pointer that leaves a line says nothing aloud.
function settle(how) {
  unmark();
  SAY[panel](how);
}

function turnTo(next) {
  panel = next;
  settle();
}

const ofState = () => (gone ? (gone.visit ? 'visit' : 'removed') : 'rest');

// ---- Pointing at a line ----

function unmark() {
  for (const item of list.querySelectorAll('.now, .rests')) item.classList.remove('now', 'rests');
  light($('disc'));
}

/// `asks` says that a tap chose the line, so that removing it takes another.
function preview(item, asks = narrow.matches || isAsking) {
  if (busy) return;
  if (item.dataset.ghost) {
    settle({ isAloud: false });
    item.classList.add('now');
    return;
  }
  const at = Number(item.dataset.line);
  const { fate, edge, why = [], more } = record.lines[at];
  unmark();
  item.classList.add('now');
  for (const line of why.flatMap(([, on]) => on)) rows[line].classList.add('rests');
  light($('disc'), at, record.lines.length);
  const small = why.map(([sentence]) => found.sentences[sentence]);
  if (more) small.push(STORY.more(more));
  const leave = () => {
    settle();
    focus(item);
  };
  const acts = [[buttons.remove, () => remove(at), 'main'], [buttons.leave, leave]];
  say(STORY.preview[edge ?? fate], small, asks ? acts : null, { isAloud: false });
  isAsking = asks;
}

// ---- Removing ----

const wait = (ms) => new Promise((done) => { setTimeout(done, still.matches ? 0 : ms); });

function close(items) {
  if (still.matches) return null;
  return Promise.all(items.map((item) => {
    const frames = [{ height: `${item.offsetHeight}px`, opacity: 1 }, { height: '0px', opacity: 0 }];
    return item.animate(frames, { duration: 160, easing: 'ease-in' }).finished;
  }));
}

/// The rows close, nothing happens for a moment, and then the missing line writes itself in.
async function take(next, lines) {
  if (busy) return;
  busy = true;
  unmark();
  const items = lines.map((at) => rows[at]);
  // What was taken out before goes back first.
  if (gone) keeping(items[0].hidden ? visible()[0] : items[0], () => { gone = null; update(); });
  if (next.visit && reveal(items, { isMiddle: true })) await wait(300);
  await close(items);
  gone = next;
  hasRemoved = true;
  update({ isWaiting: true });
  await wait(350);
  update({ writes: true });
  const ghost = list.querySelector('[data-ghost=new]');
  const last = lines.at(-1);
  // Without an answer, go on at the next row.
  const there = visible();
  const target = ghost ?? there.find((item) => Number(item.dataset.line) > last) ?? there.at(-1);
  panel = ofState();
  settle();
  focus(target);
  reveal([target], { isMiddle: true, glides: true });
  busy = false;
}

const remove = (at) => take({ line: at }, [at]);
const takeVisit = () => take({ visit: true }, record.visit.gone);

/// Changes between the two copies of the night, with nothing taken out.
function turnToRecord(next) {
  const top = visible().find((item) => item.dataset.line && item.getBoundingClientRect().bottom > frame().top);
  const at = top?.dataset.line;
  const before = top?.getBoundingClientRect().top;
  [record, gone] = [next, null];
  write();
  update();
  if (at) scroller().scrollBy({ top: rows[at].getBoundingClientRect().top - before, behavior: 'instant' });
}

function number() {
  if (busy) return;
  turnToRecord(found.numbered);
  takeVisit();
}

function unnumber() {
  if (busy) return;
  turnToRecord(found.plain);
  turnTo('rest');
}

function restore() {
  if (busy || !gone) return;
  const first = rows[gone.visit ? record.visit.gone[0] : gone.line];
  const beside = visible().find((item) => item.dataset.line && item.getBoundingClientRect().bottom > frame().top);
  keeping(beside ?? visible()[0], () => { gone = null; update(); });
  turnTo('rest');
  focus(first);
  reveal([first], { isMiddle: true, glides: true });
}

/// A missing line was chosen. The old one opens Corrow's scene; a new one says again what it said.
function choose(item) {
  if (busy) return;
  if (item.dataset.ghost === 'old') asked = [];
  turnTo(item.dataset.ghost === 'old' ? 'corrow' : ofState());
  item.classList.add('now');
  focus(item);
  reveal([item], { isMiddle: true, glides: true });
}

function nextMissing() {
  const all = visible();
  const from = all.indexOf(document.activeElement?.closest('li'));
  const next = all.find((item, at) => at > from && item.dataset.ghost) ?? all.find((item) => item.dataset.ghost);
  if (next) view.choose(next);
}

// ---- Whose record is it? ----

/// What a row does when it is pointed at, removed or chosen: here the sample, in own.js a visitor's file.
const sample = { preview, remove, choose, restore, settle, leave: () => turnTo(ofState()) };
let view = sample;

// ---- Pointer and keyboard ----

let pointer = null; // where it was when it last chose a row
list.addEventListener('pointermove', (event) => {
  if (busy || narrow.matches || event.pointerType === 'touch') return;
  const item = event.target.closest('li:not(.skip)');
  // Rows that move under a resting pointer are not a choice.
  if (!item || (pointer && Math.hypot(event.clientX - pointer.x, event.clientY - pointer.y) < 6)) return;
  pointer = { x: event.clientX, y: event.clientY };
  if (!item.classList.contains('now')) view.preview(item);
});
let isTouch = false;
let touched = -Infinity; // when a finger last left the record
list.addEventListener('touchend', (event) => { touched = event.timeStamp; }, { passive: true });
list.addEventListener('pointerdown', (event) => {
  pointer = { x: event.clientX, y: event.clientY };
  // Some browsers say `mouse` in the click that follows a touch.
  isTouch = event.pointerType === 'touch' || event.timeStamp - touched < 1000;
});
list.addEventListener('pointerleave', (event) => {
  if (!busy && !narrow.matches && event.pointerType !== 'touch') view.settle({ isAloud: false });
});
list.addEventListener('click', (event) => {
  const item = event.target.closest('li');
  if (!item || item.classList.contains('skip') || busy) return;
  const isKey = event.detail === 0;
  if (item.dataset.ghost) view.choose(item);
  else if ((narrow.matches || isTouch) && !isKey) {
    stopAt(item);
    view.preview(item, true);
    reveal([item]);
  } else view.remove(Number(item.dataset.line));
});

const SCROLLING = ['ArrowDown', 'ArrowUp', 'ArrowLeft', 'ArrowRight', 'PageDown', 'PageUp', 'Home', 'End', ' ', 'Tab'];
document.addEventListener('keydown', (event) => {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  // Somebody who types, or has a window open, does not speak to the record.
  if (document.activeElement?.matches('input, textarea') || document.querySelector('dialog[open]')) return;
  // While a line writes itself in, no key may scroll it out of sight or take the focus elsewhere.
  if (busy && SCROLLING.includes(event.key)) return event.preventDefault();
  const item = document.activeElement?.closest('#rows li');
  const all = visible();
  const at = all.indexOf(item);
  // A key that is held down removes one line, not one after the other.
  if (event.repeat && (item ? !['ArrowDown', 'ArrowUp'].includes(event.key) : /^[zg]$/i.test(event.key))) {
    return event.key === 'Tab' ? undefined : event.preventDefault();
  }
  // Nothing has the focus yet, so the first arrow goes to the record.
  if (!item && !narrow.matches && !busy && ['ArrowDown', 'ArrowUp'].includes(event.key) && document.activeElement?.matches('body, #my-title')) {
    const start = list.querySelector('[tabindex="0"]')?.parentElement;
    if (!start) return;
    event.preventDefault();
    focus(start);
    view.preview(start);
    reveal([start]);
    return;
  }
  const steps = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 };
  if (item && event.key in steps) {
    event.preventDefault();
    if (busy) return;
    const next = all[Math.min(Math.max(steps[event.key], 0), all.length - 1)];
    focus(next);
    view.preview(next);
    reveal([next]);
  } else if (item?.dataset.line && ['Delete', 'Backspace'].includes(event.key)) {
    event.preventDefault();
    view.remove(Number(item.dataset.line));
  } else if (event.key.toLowerCase() === 'z') view.restore();
  else if (event.key.toLowerCase() === 'g') nextMissing();
  else if (event.key === 'Escape' && !busy) view.leave();
});
// A browser says again what has the focus when its window comes back to the front. That is nobody's
// choice, and the record must stay where it was scrolled to.
let left = null;
addEventListener('blur', (event) => { if (event.target === window) left = document.activeElement; });
// Coming in with the Tab key is like pointing.
list.addEventListener('focusin', (event) => {
  const isBack = event.target === left;
  left = null;
  if (isBack || busy || isMoved || !event.target.matches(':focus-visible')) return;
  view.preview(event.target.closest('li'));
  reveal([event.target.closest('li')]);
});

/// In one column the sheet comes after the record, for the Tab key as for the eye.
function arrange() {
  if (narrow.matches) document.querySelector('main').append($('say'));
  else document.querySelector('.about').append($('say'));
}
// The record moves into another scroller when a tablet is turned, and the visitor with it.
narrow.addEventListener('change', () => {
  const hasFocus = $('say').contains(document.activeElement);
  arrange();
  if (busy) return; // the removal that is under way will say and show what came of it
  view.settle({ isAloud: false });
  if (hasFocus) $('acts').firstChild?.focus({ preventScroll: true });
  if (!narrow.matches) scrollTo({ top: 0, behavior: 'instant' });
  const here = list.querySelector('[data-ghost=new]') ?? list.querySelector('[tabindex="0"]')?.parentElement;
  if (here && here !== visible()[0]) reveal([here], { isMiddle: true });
});
// A window that gets lower must not leave the missing line under the sheet.
addEventListener('resize', () => {
  const line = list.querySelector('[data-ghost=new]') ?? list.querySelector('.now');
  const box = line?.getBoundingClientRect();
  if (!busy && box && narrow.matches && box.top > 0 && box.bottom > frame().bottom) reveal([line]);
});

arrange();
write();
update();
settle({ isAloud: false });
