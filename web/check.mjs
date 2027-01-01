// Opens the page in real browsers and tests that it keeps its word. CI runs this.
//
// usage: node web/check.mjs [--pictures FOLDER] [chromium|firefox|webkit ...]
//
// Without a name, only Chromium. The page must have been built: node web/build.mjs.
// --pictures also saves what the main states look like, for a person to read.
//
// It believes only the screen: the rows that can be seen, how their marks are drawn, the words of
// the panel, and where things are. It never asks the page's own variables, nor the data behind them.
// The sentences below are typed from docs/page.md and not taken from story.js, so that neither can
// change alone. Nothing waits for a fixed time where there is something to wait for.
//
// PAGE=folder tests another copy of web/dist. That is how this test itself was tested.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { stripVTControlCharacters } from 'node:util';
import { gzipSync } from 'node:zlib';

const DIST = resolve(process.env.PAGE ?? fileURLToPath(new URL('dist', import.meta.url)));
const HOME = '/norgannon/'; // GitHub Pages will serve it there
const LIMIT = 60 * 1024;
const ENGINE_LIMIT = 200 * 1024;
const PATIENCE = 15_000; // how long to wait for what should happen at once. Only a broken page needs it
const LAPTOP = { width: 1280, height: 720 };
const PHONE = { width: 390, height: 844 };

// ---- What the page must say ----

const KEPT = 'Prediction kept.';
const EDGE = 'It stands at the edge of the record. I need something on both sides.';
const HINT = 'Point at one to see what holds it. Click to remove it. Arrow keys and Enter work too.';
const KEY = { full: 'I will write it back.', half: 'I will know something is gone.',
  empty: 'You will get away with it.' };
const LABEL = { full: 'written back', half: 'noticed, but not every word', empty: 'not noticed' };
const PREVIEW = {
  full: 'Remove this and I will write it back, word for word.',
  half: 'Remove this and I will know what is gone, but not every word of it.',
  empty: 'Remove this and I will not know. Nothing else in the record tells me to expect it.',
  edge: `Remove this and I will not know. ${EDGE}`,
  uncounted: `Remove this and I will not count it as missing. ${EDGE}`,
};
const REMOVED = {
  full: (text) => `You removed "${text}". I have written it back.`,
  half: () => 'Something is gone. I know what kind of line it was and where it stood.',
  empty: () => 'It is gone, and I have nothing to say. I told you that you would get away with it.',
  uncounted: () => 'It is gone. One may be missing there, but I do not count it. You get away with it.',
};
const AFTER = {
  full: `I can place it between two lines, not to the minute. ${KEPT}`,
  half: `A question mark is a word I could not recover. ${KEPT}`,
  empty: KEPT,
  edge: `${EDGE} ${KEPT}`,
  due: (time) => `It was due at ${time}. ${KEPT}`,
};
/// What is said of a line goes by its mark, but the ends of the record have words of their own, and
/// so has the first opening of the door, which nor mentions without counting it.
const sortOf = (rows, at) => {
  if (at === 0 || at === rows.length - 1) return 'edge';
  return at === rows.findIndex(({ text }) => text.startsWith('door: opened')) ? 'uncounted' : rows[at].mark;
};
const isBell = (text) => text.startsWith('clock: bell ');
const NEXT = 'Remove another and this one goes back first.';
const PUT_BACK = 'Put everything back';
const HOW = 'How could you know?';
const NUMBER = 'Number the visits';
const UNNUMBER = 'Take the numbers away';
const CORROW = 'You did not remove this. It was missing before you came.';
const QUESTIONS = ['Who is Corrow?', 'What was on disc 001?', 'Where is it now?'];
const NUMBERS = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten', 'Eleven',
  'Twelve'];

// ---- Playwright, from web/node_modules or from wherever npm keeps what is installed for everybody ----

function playwright() {
  try {
    return createRequire(import.meta.url)('playwright');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    const root = execFileSync('npm', ['root', '-g'], { encoding: 'utf8', shell: process.platform === 'win32' }).trim();
    return createRequire(join(root, 'here.js'))('playwright');
  }
}

// ---- The server: the files of web/dist, and nothing else ----

const log = []; // every path that anybody asked for
const files = new Map(readdirSync(DIST).map((name) => [HOME + name, readFileSync(join(DIST, name))]));
files.set(HOME, files.get(`${HOME}index.html`));
const server = createServer((request, reply) => {
  log.push(request.url);
  const file = files.get(request.url);
  reply.writeHead(file ? 200 : 404, { 'content-type': file ? 'text/html; charset=utf-8' : 'text/plain' });
  reply.end(file ?? 'not here');
});
await new Promise((ready) => { server.listen(0, '127.0.0.1', ready); });
const ADDRESS = `http://127.0.0.1:${server.address().port}${HOME}`;

// ---- Reading the screen. These functions run inside the page ----

/// Everything a visitor can see that matters here. Of a row: its words, how its mark is drawn, and
/// where it is. `isSeen` says that no part of it is outside the window or under something else. That
/// is slow to find out, so it is told only for the missing lines, the row in focus, and row `also`.
/// It comes as text, because Playwright takes long over hundreds of small objects.
function look(also) {
  const isShown = (el) => el.getClientRects().length > 0 && el.getBoundingClientRect().height > 0
    && getComputedStyle(el).visibility === 'visible';
  const markOf = (el) => {
    if (el.innerText.trim()) return el.innerText.trim();
    const style = getComputedStyle(el);
    if (style.borderTopStyle === 'dotted') return 'empty';
    if (style.borderTopStyle !== 'solid') return 'none';
    if (style.backgroundImage !== 'none') return 'half';
    return /^rgba\(.*, 0\)$|^transparent$/.test(style.backgroundColor) ? 'outline' : 'full';
  };
  const isSeen = (el) => {
    const { left, right, top, bottom } = el.getBoundingClientRect();
    return [left + 6, (left + right) / 2, right - 6].every((x) => [top + 2, (top + bottom) / 2, bottom - 2].every((y) =>
      el.contains(document.elementFromPoint(x, y))));
  };
  const items = [...document.querySelectorAll('#rows > li')].filter(isShown);
  const rows = items.map((item, at) => {
    const row = item.firstElementChild;
    const mark = markOf(row.firstElementChild);
    const { top, bottom } = item.getBoundingClientRect();
    const hasFocus = item.contains(document.activeElement);
    const isMissing = !['full', 'half', 'empty'].includes(mark);
    return {
      mark, isMissing, hasFocus, top, bottom,
      height: Math.round(10 * (bottom - top)) / 10, // Firefox counts in sixtieths of a pixel
      time: item.querySelector('time').innerText,
      text: item.querySelector('.words').innerText,
      note: item.querySelector('em')?.innerText ?? '',
      label: row.getAttribute('aria-label'),
      isSeen: isMissing || hasFocus || at === also ? isSeen(item) : undefined,
    };
  });
  const panel = document.querySelector('#say');
  const focus = document.activeElement;
  return JSON.stringify({
    rows,
    words: [...panel.querySelectorAll('p')].filter(isShown).map((p) => p.innerText).join(' '),
    small: [...panel.querySelectorAll('small')].filter(isShown).map((p) => p.innerText),
    buttons: [...panel.querySelectorAll('button, a')].filter(isShown).map((p) => p.innerText),
    isPanelSeen: isSeen(panel),
    live: document.querySelector('[role=status]')?.textContent,
    focus: focus.closest('#rows') ? 'a row' : focus === document.body ? 'nothing' : focus.innerText.slice(0, 40),
  });
}

/// Scrolls a row to the top, the bottom or the middle of the part of the window where rows show,
/// and gives a place in it to point at. `slant` moves that place, or the page would think that the
/// pointer rests.
function bring([at, where, slant]) {
  const isShown = (el) => el.getClientRects().length > 0 && el.getBoundingClientRect().height > 0;
  const item = [...document.querySelectorAll('#rows > li')].filter(isShown)[at];
  const column = document.querySelector('#record');
  const isColumn = /auto|scroll/.test(getComputedStyle(column).overflowY);
  const top = isColumn ? column : document.querySelector('header');
  const edge = isColumn ? top.getBoundingClientRect().top : top.getBoundingClientRect().bottom;
  const bottom = isColumn ? column.getBoundingClientRect().bottom
    : document.querySelector('#say').getBoundingClientRect().top;
  const box = item.getBoundingClientRect();
  const to = { top: edge + 2, bottom: bottom - 2 - box.height, middle: (edge + bottom - box.height) / 2 }[where];
  (isColumn ? column : window).scrollBy({ top: box.top - to, behavior: 'instant' });
  const now = item.getBoundingClientRect();
  return { x: now.left + now.width * (0.4 + 0.1 * slant), y: (now.top + now.bottom) / 2 };
}

/// Writes down, for each frame from the next click on, which rows are there and how far a new one
/// has been written. The click is timed by a listener in the page, so no time of the test counts.
function record() {
  const isShown = (el) => el.getClientRects().length > 0 && el.getBoundingClientRect().height > 0;
  const shown = () => [...document.querySelectorAll('#rows > li')].filter(isShown);
  const missing = () => shown().filter((li) => li.querySelector('em'));
  const before = missing().length;
  const count = () => shown().length;
  const all = count();
  window.seenFrames = [];
  document.addEventListener('click', () => {
    const start = performance.now();
    const note = () => {
      const ghosts = missing();
      // How much of each new row is still cut off from the right, in percent.
      const cut = ghosts.length > before ? ghosts.map((li) => {
        const clip = getComputedStyle(li.firstElementChild).clipPath.match(/^inset\((.*)\)$/)?.[1].split(' ') ?? [];
        return Math.max(parseFloat(clip[1] ?? clip[0] ?? 0),
          100 * (1 - Number(getComputedStyle(li.firstElementChild).opacity)));
      }) : [];
      window.seenFrames.push({
        at: performance.now() - start,
        isGone: count() < all || ghosts.length > before,
        isThere: ghosts.length > before,
        hidden: cut.length ? Math.max(...cut) : 100,
        moves: document.getAnimations().filter((one) => one.playState === 'running').length,
      });
    };
    new MutationObserver(note).observe(document.querySelector('#rows'),
      { childList: true, subtree: true, attributes: true });
    const frame = () => {
      note();
      if (performance.now() - start < 20000) requestAnimationFrame(frame);
    };
    frame();
  }, { capture: true, once: true });
}

/// Every text that can be seen, with how well it stands out from what is behind it.
function contrasts() {
  const parse = (colour) => {
    const [, kind, inside] = colour.match(/^(rgba?)\((.*)\)$/) ?? [];
    if (!kind) throw new Error(`cannot read the colour ${colour}`);
    const [r, g, b, a = 1] = inside.split(/[ ,/]+/).map(Number);
    return [r, g, b, a];
  };
  const over = ([r, g, b, a], under) => [r, g, b].map((v, i) => v * a + under[i] * (1 - a));
  const light = (rgb) => rgb.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const out = new Map();
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const text = walk.currentNode.data.trim();
    const el = walk.currentNode.parentElement;
    if (!text || !el.getClientRects().length || getComputedStyle(el).visibility !== 'visible'
      || el.closest('.unseen')) continue;
    // From the paper up: each colour lies over the one before, and a pale parent pales all in it.
    const chain = [];
    for (let up = el; up; up = up.parentElement) chain.unshift(getComputedStyle(up));
    let under = getComputedStyle(document.documentElement).colorScheme.startsWith('dark') ? [0, 0, 0] : [255, 255, 255];
    let opacity = 1;
    for (const style of chain) {
      opacity *= Number(style.opacity);
      const [r, g, b, a] = parse(style.backgroundColor);
      under = over([r, g, b, a * opacity], under);
      if (style.backgroundImage !== 'none') throw new Error(`a text stands on a picture: ${text}`);
    }
    const [r, g, b, a] = parse(chain.at(-1).color);
    const [one, two] = [light(over([r, g, b, a * opacity], under)), light(under)].sort((x, y) => y - x);
    const ratio = (one + 0.05) / (two + 0.05);
    const kind = `${chain.at(-1).color} on ${under.map(Math.round)}`;
    if (!out.has(kind)) out.set(kind, { ratio, text: text.slice(0, 40), kind });
  }
  return [...out.values()];
}

/// What is wider than the place it has.
function tooWide() {
  const wide = [];
  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth) wide.push(`the page: ${root.scrollWidth} in ${root.clientWidth}`);
  const boxes = 'main, .about, #say, #record, #rows, #rows > li, article, article section';
  for (const el of document.querySelectorAll(boxes)) {
    if (el.getClientRects().length && el.scrollWidth > el.clientWidth) {
      const name = el.id || el.className || el.tagName;
      wide.push(`${name}: ${el.scrollWidth} in ${el.clientWidth}, ${el.innerText.slice(0, 40)}`);
    }
  }
  const texts = 'h1, p, button, a, small, svg, .key li, #rows time, #rows .words, #rows em';
  for (const el of document.querySelectorAll(texts)) {
    const box = el.getBoundingClientRect();
    if (box.width && !el.closest('.unseen, pre') && (box.right > root.clientWidth + 0.5 || box.left < -0.5)) {
      wide.push(`${el.tagName} from ${box.left} to ${box.right}: ${el.textContent.slice(0, 40)}`);
    }
  }
  return wide;
}

// ---- Small helpers ----

const isReal = (row) => !row.isMissing;
const textOf = (rows) => rows.map(({ time, text, mark }) => `${time} ${text} [${mark}]`).join('\n');
const inMinutes = (clock) => {
  const [hours, minutes] = clock.replace(/^(about|due) /, '').split(':').map(Number);
  return hours * 60 + minutes;
};
const DAY = 24 * 60;
/// The minute of that clock nearest to one that is known.
const nearest = (clock, known) => inMinutes(clock) + Math.round((known - inMinutes(clock)) / DAY) * DAY;
const escaped = (text) => text.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&');
/// Could this be the missing line? `?` stands for one word.
const fits = (ghost, text) => new RegExp(`^${ghost.split('?').map(escaped).join('[^ ]+')}$`).test(text);

/// Where a missing line stands, checked against the clocks of the lines around it. Gives what is
/// wrong, and `gap`, the number of lines of the record before it.
function placeOf(rows, ghost) {
  const at = rows.indexOf(ghost);
  const before = rows.slice(0, at).findLast(isReal);
  const after = rows.slice(at + 1).find(isReal);
  const gap = rows.slice(0, at).filter(isReal).length;
  const known = inMinutes((before ?? after).time);
  const time = nearest(ghost.time, known);
  const isWrong = (before && known > time) || (after && nearest(after.time, known) < time);
  return { gap, wrong: isWrong ? `${ghost.time} stands between ${before?.time} and ${after?.time}` : '' };
}

/// Waits until something in the page is true. Gives whether it came true, and never throws.
async function until(page, condition, arg) {
  try {
    await page.waitForFunction(condition, arg, { timeout: PATIENCE });
    return true;
  } catch (error) {
    if (error.name === 'TimeoutError') return false;
    throw error;
  }
}

/// The panel begins with these words.
const saying = (page, words) =>
  until(page, (start) => document.querySelector('#say p')?.innerText.startsWith(start), words);
/// The outcome is told: the panel no longer speaks of what would be, and nothing moves any more.
const settled = (page) => until(page, () => !document.querySelector('#say p').innerText.startsWith('Remove this')
  && !document.getAnimations().some((one) => one.playState === 'running'));
/// The same, and the window has stopped scrolling: it stood still for eight looks, one in each frame.
const rested = async (page) => await settled(page) && until(page, () => {
  const place = `${scrollY} ${document.querySelector('#record').scrollTop}`;
  window.stillLooks = place === window.lastPlace ? window.stillLooks + 1 : 0;
  window.lastPlace = place;
  return window.stillLooks >= 8;
});
const button = (page, name) => page.getByRole('button', { name, exact: typeof name === 'string' });
const press = (page, name) => button(page, name).click();
/// Presses a button as a keyboard does, which every browser treats alike.
const enter = async (page, name) => {
  await button(page, name).focus();
  await page.keyboard.press('Enter');
};
const visitButton = /^Take out \w+'s whole visit$/;

const slants = new WeakMap();
/// Points at a visible row, never twice in the same place of one page.
async function point(page, at, where = 'middle') {
  const slant = ((slants.get(page) ?? 0) + 1) % 4;
  slants.set(page, slant);
  const place = await page.evaluate(bring, [at, where, slant]);
  await page.mouse.move(place.x, place.y);
}
/// Removes a row on a laptop. What is said of it comes first. Without that, the words of a removal
/// before this one could be taken for the answer.
async function click(page, at, where) {
  await point(page, at, where);
  await saying(page, 'Remove this');
  await page.mouse.down();
  await page.mouse.up();
}

/// The page as a visitor meets it. What is on it is in the frame, so questions go there, while the
/// mouse, the keys and the window belong to the page. The frame begins where the window does, so a
/// place in one is the same place in the other. `around` is the page around the frame.
function within(page) {
  const asked = ['evaluate', 'waitForFunction', 'locator', 'getByRole', 'setInputFiles'];
  return new Proxy(page, {
    get(_, name) {
      if (name === 'around') return page;
      const of = asked.includes(name) ? page.frames()[1] : page;
      return typeof of[name] === 'function' ? of[name].bind(of) : of[name];
    },
  });
}

// ---- One browser ----

async function test(name, browser, folder) {
  const isFirefox = name === 'firefox';
  const errors = []; // what no page should ever cause
  let addressesOpened = 0;

  async function open({ at = ADDRESS, isPhone = false, isBroken = false, ...options } = {}) {
    const context = await browser.newContext({
      viewport: isPhone ? PHONE : LAPTOP,
      // Firefox has no isMobile. There the phone is a narrow window with touch.
      ...(isPhone && { hasTouch: true, ...(isFirefox ? {} : { isMobile: true }) }),
      ...options,
    });
    const page = await context.newPage();
    page.setDefaultTimeout(PATIENCE);
    if (!isBroken) {
      page.on('pageerror', (error) => errors.push(`error: ${error.message}`));
      page.on('console', (message) => message.type() === 'error' && errors.push(`console: ${message.text()}`));
    }
    page.on('request', (request) => {
      const url = request.url();
      if (url !== at && !/^(data:|blob:|about:)/.test(url) && !isBroken) errors.push(`asked for ${url}`);
    });
    if (at === ADDRESS) addressesOpened++;
    await page.goto(at);
    return options.javaScriptEnabled === false ? page : within(page);
  }

  const see = async (page, also) => JSON.parse(await page.evaluate(look, also));

  /// From the first night to the numbered one, with everything put back.
  async function toNumbers(page) {
    await press(page, visitButton);
    await saying(page, 'Seven lines');
    await press(page, NUMBER);
    await saying(page, 'Someone came in');
    await settled(page);
    await press(page, PUT_BACK);
    await saying(page, 'Every visit has a number');
  }

  /// Compares what came of one removal with what the mark had said. `base` is the untouched record.
  function judge(base, at, now) {
    const wrong = [];
    const rows = base.rows.filter(isReal);
    const old = base.rows.find((row) => row.isMissing);
    const { mark, text, time } = rows[at];
    const sort = sortOf(rows, at);
    const left = now.rows.filter(isReal);
    const due = rows.filter((_, n) => n !== at);
    if (textOf(left) !== textOf(due)) wrong.push(`the other ${left.length} lines or their marks changed`);
    const missing = now.rows.filter((row) => row.isMissing);
    const olds = missing.filter((row) => row.text === old.text);
    // Her own disc never comes back as a new line, so the first is hers and any second is new.
    const news = missing.filter((row) => row !== olds[0]);
    if (olds.length !== 1) wrong.push(`the old missing line is there ${olds.length} times`);
    if (news.length > 1) wrong.push(`${news.length} new missing lines`);
    for (const row of missing) {
      if (row.label !== `Missing, ${row.time}: ${row.text}.`) wrong.push(`label "${row.label}"`);
      const isDrawn = row.mark === '+' && row.note === 'missing' && /^\d\d:\d\d$/.test(row.time.replace(isBell(row.text) ? 'due ' : 'about ', ''));
      if (!isDrawn) wrong.push(`drawn as ${JSON.stringify(row)}`);
      const place = placeOf(now.rows, row);
      if (place.wrong) wrong.push(`"${row.text}", ${place.wrong}`);
    }
    const [ghost] = news;
    const outcome = !ghost ? 'empty' : ghost.text === text ? 'full'
      : ghost.text.includes('?') && fits(ghost.text, text) ? 'half' : `another line, "${ghost.text}"`;
    if (outcome !== mark) wrong.push(`marked ${mark}, came out ${outcome}`);
    if (now.words !== (REMOVED[sort] ?? REMOVED[mark])(text)) wrong.push(`said "${now.words}"`);
    const isSaidEdge = now.small[0] === AFTER.edge;
    const after = ghost && isBell(text) ? AFTER.due(time) : sort === 'uncounted' ? AFTER.edge : AFTER[sort];
    if (now.small[0] !== after) wrong.push(`said "${now.small[0]}"`);
    if (now.small[1] !== NEXT || now.small.length !== 2) wrong.push(`said ${JSON.stringify(now.small)}`);
    if (!now.small.join(' ').includes(KEPT)) wrong.push(`does not say "${KEPT}"`);
    if (now.live !== [now.words, ...now.small].join(' ')) wrong.push(`announced "${now.live}"`);
    const focus = now.rows.find((row) => row.hasFocus);
    const next = ghost ?? left[Math.min(at, left.length - 1)];
    if (focus !== next) wrong.push(`the focus is on ${focus ? `"${focus.text}"` : now.focus}, not on "${next.text}"`);
    if (ghost && !ghost.isSeen) wrong.push('the missing line is out of sight');
    if (!ghost && focus && !focus.isSeen) wrong.push('the next row is out of sight');
    const place = ghost && placeOf(now.rows, ghost);
    return {
      wrong: wrong.map((what) => `line ${at + 1}, "${text}": ${what}`),
      mark, isSaidEdge, what: `${at + 1} ${text}`, isBack: !!ghost, isOwnPlace: place?.gap === at,
      off: ghost ? Math.abs(nearest(ghost.time, inMinutes(time)) - inMinutes(time)) : 0,
    };
  }

  /// Every line of one copy of the night, removed once with the mouse. Several pages share the work:
  /// this one takes each line whose number leaves `part` when divided by `of`.
  async function sweep(isNumbered, part, of) {
    const page = await open({ reducedMotion: 'reduce' });
    if (isNumbered) await toNumbers(page);
    const base = await see(page);
    const rows = base.rows.filter(isReal);
    const results = [];
    let gone = Infinity;
    let shown = base.rows; // what is on the screen now: one line less, and missing lines between the others
    for (let at = part; at < rows.length; at += of) {
      const wrong = [];
      const target = shown.filter(isReal)[at > gone ? at - 1 : at];
      // At the edge of the window, so that the page has to scroll to show what comes back.
      await point(page, shown.indexOf(target), ['top', 'bottom'][results.length % 2]);
      const isTold = await saying(page, 'Remove this');
      const before = await page.evaluate(() => ({
        words: document.querySelector('#say p').innerText,
        small: [...document.querySelectorAll('#say small')].map((el) => el.innerText),
        isHeld: [...document.querySelectorAll('#rows > li > *')].some((el) =>
          getComputedStyle(el).boxShadow !== 'none'),
      }));
      const { mark } = rows[at];
      if (!isTold || before.words !== PREVIEW[sortOf(rows, at)]) {
        wrong.push(`line ${at + 1}, marked ${mark}, pointing at it said "${before.words}"`);
      }
      const reasons = before.small.filter((text) => !/^And \d+ more\.$/.test(text));
      const counts = reasons.map((text) => text.match(/ (\d+) of (\d+) times\.$/)?.slice(1).map(Number));
      if (reasons.length > 2 || before.small.length > reasons.length + 1 || (mark !== 'empty' && !reasons.length)
        || counts.some((count) => !count || count[0] > count[1])) {
        wrong.push(`line ${at + 1}, marked ${mark}, reasons ${JSON.stringify(before.small)}`);
      }
      if (reasons.length && !before.isHeld) wrong.push(`line ${at + 1}: no line is shown as holding it`);
      await page.mouse.down();
      await page.mouse.up();
      if (!await settled(page)) wrong.push(`line ${at + 1}: nothing came of the click`);
      const now = await see(page);
      const result = judge(base, at, now);
      wrong.push(...result.wrong);
      results.push({ ...result, wrong });
      // A page that is broken for every line would take all day.
      if (results.filter((one) => one.wrong.length).length >= 5) break;
      gone = at;
      shown = now.rows;
    }
    await page.context().close();
    return { total: rows.length, results };
  }

  const PARTS = {
    /// Faults that people found by hand, each of them once in the page.
    async mended(check) {
      const isInside = () => [...document.querySelectorAll('#acts > *')].every((el) => {
        const { top, bottom } = el.getBoundingClientRect();
        return top >= 0 && bottom <= innerHeight && el.contains(document.elementFromPoint(el.getBoundingClientRect().left + 9, (top + bottom) / 2));
      });
      const focused = (page) => page.evaluate(() => {
        const el = document.activeElement;
        const { top, bottom } = el.getBoundingClientRect();
        const foot = matchMedia('(max-width: 999px)').matches ? document.querySelector('#say').getBoundingClientRect().top : innerHeight;
        return { text: el.closest('li')?.querySelector('.words')?.innerText ?? el.textContent.slice(0, 40), isBody: el === document.body,
          isRow: !!el.closest('#rows'), isSeen: top >= 0 && bottom <= foot + 1, top, bottom, foot };
      });
      const onRow = (page, at) => page.evaluate((n) => document.querySelectorAll('#rows > li > button')[n].focus(), at);
      const still = { reducedMotion: 'reduce' };

      for (const viewport of [{ width: 1280, height: 640 }, { width: 1000, height: 700 }]) {
        const page = await open({ viewport, ...still });
        const atStart = await page.evaluate(isInside);
        await click(page, 6);
        await settled(page);
        check(`${viewport.width}x${viewport.height}: every button is in the window, before and after a removal`,
          atStart && await page.evaluate(isInside));
        await page.context().close();
      }

      // The keys work before anything is clicked.
      let page = await open(still);
      await page.keyboard.press('g');
      check('G works at once, without a click before it', await saying(page, CORROW));
      await page.context().close();

      // Keys while a line writes itself in.
      page = await open();
      await onRow(page, 6);
      await page.keyboard.press('Delete');
      for (const key of [' ', 'End', 'PageDown', 'Tab', 'ArrowDown']) await page.keyboard.press(key);
      await saying(page, 'You removed');
      await rested(page);
      let now = await focused(page);
      check('no key scrolls away while a line writes itself in', now.isSeen && now.isRow && await page.evaluate(() => scrollY === 0) && await page.around.evaluate(() => scrollY === 0), JSON.stringify(now));
      await page.context().close();

      // A key that is held down.
      page = await open(still);
      await onRow(page, 6);
      await page.keyboard.down('Enter');
      await saying(page, 'You removed');
      const said = await page.evaluate(() => document.querySelector('#live').textContent);
      await page.evaluate(() => { new MutationObserver(() => { window.saidAgain = true; }).observe(document.querySelector('#live'), { childList: true }); });
      for (let n = 0; n < 5; n++) await page.keyboard.down('Enter');
      await page.keyboard.up('Enter');
      check('a key that is held down removes one line and says so once',
        await page.evaluate((text) => !window.saidAgain && document.querySelector('#live').textContent === text, said));
      // With a line gone, Corrow's scene still offers the way back.
      await press(page, /Missing before you came/);
      await saying(page, CORROW);
      check("Corrow's scene offers to put a lost line back", (await see(page)).buttons.includes(PUT_BACK));
      await enter(page, QUESTIONS[2]);
      now = await focused(page);
      check('the focus stays on the question that was asked', now.text === QUESTIONS[2], now.text);
      await page.context().close();

      // Two missing lines side by side stand in the order in which they happened.
      page = await open(still);
      for (const [text, first, second] of [['plate: disc 001', 'plate: disc 001', 'shelf: disc 001 put back'],
        ['lamp: put out after Corrow', 'shelf: disc 001 put back', 'lamp: put out after Corrow']]) {
        const { rows } = await see(page);
        await click(page, rows.findIndex((row) => isReal(row) && row.text.startsWith(text)));
        await settled(page);
        const both = (await see(page)).rows.filter((row) => row.isMissing);
        check(`without "${text}", the missing lines stand in order`, both.length === 2 && both[0].text.startsWith(first)
          && both[1].text.startsWith(second), both.map((row) => `${row.time} ${row.text}`).join(', '));
        await press(page, PUT_BACK);
      }
      await page.context().close();

      // A tablet that is turned.
      page = await open(still);
      await click(page, 150);
      await settled(page);
      for (const width of [900, 1280]) {
        await page.setViewportSize({ width, height: 800 });
        await until(page, (isNarrow) => (document.querySelector('#say').parentElement.tagName === 'MAIN') === isNarrow, width < 1000);
        await rested(page);
        const ghost = (await see(page)).rows.find((row) => row.isMissing && !row.text.includes('001'));
        check(`turned to ${width} px, the missing line is still in sight`, !!ghost?.isSeen, `${ghost?.top}`);
      }
      await page.context().close();

      // A wide screen for fingers: the first tap asks, as on a phone.
      page = await open({ viewport: { width: 1180, height: 820 }, hasTouch: true, ...still });
      await page.locator('#rows > li > button').nth(6).tap();
      await saying(page, 'Remove this');
      const asks = (await see(page)).buttons;
      check('a tap on a wide screen asks first', asks.join() === 'Remove it,Leave it', asks.join(', '));
      await page.context().close();

      // Remove it takes the line that the panel speaks of, also if the keys went on from there.
      page = await open({ viewport: { width: 1180, height: 820 }, hasTouch: true, ...still });
      await page.locator('#rows > li > button').nth(6).tap();
      await saying(page, 'Remove this');
      await page.keyboard.press('ArrowDown');
      const meant = (await see(page)).rows.find((row) => row.hasFocus).text;
      await button(page, 'Remove it').tap();
      await settled(page);
      check('Remove it takes the line in focus', (await see(page)).words === REMOVED.full(meant), meant);
      await page.context().close();

      // Low windows: the words can be read, and the buttons pressed.
      for (const viewport of [{ width: 1000, height: 600 }, { width: 1024, height: 640 }, { width: 1280, height: 400 }, { width: 844, height: 390 }]) {
        page = await open({ viewport, ...still });
        await onRow(page, 6);
        await page.keyboard.press('Delete');
        await saying(page, 'You removed');
        await rested(page);
        const areRead = await page.evaluate(() => [...document.querySelectorAll('#words > *')].every((el) => {
          const { left, top, bottom } = el.getBoundingClientRect();
          return [top + 3, bottom - 3].every((y) => el.contains(document.elementFromPoint(left + 9, y)));
        }));
        now = await focused(page);
        check(`${viewport.width}x${viewport.height}: the answer, the buttons and the missing line are all in sight`,
          areRead && now.isSeen && await page.evaluate(isInside), JSON.stringify({ areRead, ...now }));
        await page.context().close();
      }

      // The layout changes in the middle of a second removal.
      page = await open();
      await click(page, 6);
      await settled(page);
      await click(page, 20);
      await page.setViewportSize({ width: 820, height: 900 });
      await saying(page, 'You removed');
      await rested(page);
      now = await focused(page);
      check('a removal survives a change of layout', now.isRow && now.isSeen, JSON.stringify(now));
      await page.context().close();

      // On a phone, with the keys only.
      page = await open({ isPhone: true, ...still });
      await onRow(page, 6);
      await saying(page, 'Remove this');
      await button(page, 'Leave it').focus();
      await page.keyboard.press('Enter');
      now = await focused(page);
      check('phone: Leave it returns to the row', now.isRow, JSON.stringify(now));
      check('phone: the sheet follows the record for the Tab key', await page.evaluate(() =>
        !!(document.querySelector('#record').compareDocumentPosition(document.querySelector('#say')) & Node.DOCUMENT_POSITION_FOLLOWING)));
      await page.evaluate(() => scrollTo({ top: document.body.scrollHeight, behavior: 'instant' }));
      await page.keyboard.press('g');
      await saying(page, CORROW);
      await rested(page);
      await page.setViewportSize({ width: 390, height: 560 });
      await until(page, () => document.activeElement.getBoundingClientRect().bottom <= document.querySelector('#say').getBoundingClientRect().top + 1);
      now = await focused(page);
      check('phone: a lower window still shows the missing line', now.isSeen, JSON.stringify(now));
      await page.setViewportSize(PHONE);
      await page.keyboard.press('g');
      await rested(page);
      now = await focused(page);
      check('phone: G from below the record brings the missing line above the sheet', now.isSeen, JSON.stringify(now));
      await page.context().close();
    },

    async files(check) {
      const names = readdirSync(DIST);
      check('the page is one file', names.join() === 'index.html', names.join(', '));
      const html = readFileSync(join(DIST, 'index.html'), 'utf8');
      const packed = html.match(/id=&quot;engine&quot;>([\w+/=]+)</)[1];
      const kb = (what) => gzipSync(what, { level: 9 }).length / 1024;
      check('at most 60 KB compressed without the engine', kb(html.replace(packed, '')) * 1024 <= LIMIT, `${kb(html.replace(packed, '')).toFixed(1)} KB`);
      const engine = Buffer.from(packed, 'base64');
      check('the engine at most 200 KB compressed', kb(engine) * 1024 <= ENGINE_LIMIT, `${kb(engine).toFixed(1)} KB. Together ${kb(html).toFixed(1)} KB`);
      const policy = html.match(/<meta http-equiv="Content-Security-Policy" content="([^"]*)">/)?.[1] ?? '';
      const hash = "'sha256-[\\w+/]{43}='";
      check('the policy is that of docs/page.md, word for word', new RegExp(`^default-src 'none'; script-src ${hash} 'wasm-unsafe-eval'; worker-src blob:; `
        + `style-src ${hash}; img-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'$`).test(policy), policy);
      const [around, framed] = [html.replace(/ srcdoc="[^"]*"/, ''), html.match(/ srcdoc="([^"]*)"/)[1].replaceAll('&quot;', '"').replaceAll('&amp;', '&')];
      check('the page around the frame has no script', !/<script|javascript:|\son\w+=/i.test(around));
      check('the frame may run its script and nothing else', (around.match(/<iframe[^>]*>/g) ?? []).join().includes(' sandbox="allow-scripts"')
        && around.match(/<iframe/g).length === 1 && !/allow-(?!scripts")/.test(around) && /<iframe autofocus title="[^"]+"/.test(around));
      check('the frame has no link, because none would open', !/<a\s/i.test(framed));
      check('WebRTC goes before anything else runs', /<script>\s*'use strict';\s*delete window\.RTCPeerConnection; delete window\.webkitRTCPeerConnection;\s/.test(framed)
        && framed.match(/<script>/g).length === 1);
      check('the policy stands before anything it must govern',
        html.indexOf(policy) < html.search(/<(script|style|link|img)\b/));

      const page = await open();
      const pointed = () => [
        ...[...document.querySelectorAll('[src], [srcset], [poster], object, link, image, use')].map((el) =>
          ['src', 'srcset', 'poster', 'data', 'href'].map((name_) => el.getAttribute(name_)).find(Boolean)),
        ...[...document.querySelectorAll('style')].flatMap((el) => el.textContent.match(/@import.*|url\(.*?\)/g) ?? []),
      ].filter((address) => address && !/^(url\(["']?)?data:/.test(address));
      const outside = [...await page.evaluate(pointed), ...await page.around.evaluate(pointed)];
      check('nothing in the page points at another file', !outside.length, outside.join(', '));
      await page.context().close();
    },

    async arrival(check) {
      const page = await open();
      const first = await see(page);
      const rows = first.rows.filter(isReal);
      const old = first.rows.filter((row) => row.isMissing);
      check('the untouched record has exactly one missing line', old.length === 1
        && /^shelf: disc 001 put back$/.test(old[0].text),
        `${rows.length} lines. ${old.map((row) => `${row.time} ${row.text}`)}`);
      check('the old missing line stands where its time allows', old.length === 1 && !placeOf(first.rows, old[0]).wrong,
        old.map((row) => `after line ${placeOf(first.rows, row).gap}`).join());
      check('the first words', first.words === 'Choose a line.' && first.small.join() === HINT,
        JSON.stringify([first.words, ...first.small]));
      const heading = await page.locator('h1').innerText();
      check('the headline',
        heading.replace(/\s+/g, ' ') === 'Remove any line. I have already written down whether I will notice.',
        heading);

      const key = await page.evaluate(() =>
        [...document.querySelectorAll('.key li')].map((li) => li.innerText.replace(/\s+/g, ' ')));
      const due = Object.entries(KEY).map(([mark, words]) =>
        `${words} ${Math.round((100 * rows.filter((row) => row.mark === mark).length) / rows.length)}%`);
      due.push('+ Missing before you came. one line');
      check('the key counts the marks that are in the record', key.join('|') === due.join('|'), key.join(' | '));
      const drawn = await page.evaluate(() => [...document.querySelectorAll('.key .mark, #rows .mark')].map((el) => {
        const { width, height } = el.getBoundingClientRect();
        return `${Math.round(10 * width) / 10} by ${Math.round(10 * height) / 10}`;
      }));
      check('marks are 11 by 16 px', drawn.length === rows.length + 3 && drawn.every((size) => size === '11 by 16'),
        [...new Set(drawn)].join(', '));
      const ticks = await page.evaluate(() => [...document.querySelectorAll('#disc path')].map((path) =>
        [getComputedStyle(path).stroke, (path.getAttribute('d').match(/L/g) ?? []).length]));
      const inks = [...new Set(ticks.map(([colour]) => colour))];
      const ticksOf = (ink) => ticks.filter(([colour]) => colour === ink).reduce((sum, [, n]) => sum + n, 0);
      check('the disc has one tick for each line, and one in colour', inks.length === 2
        && ticksOf(inks[0]) === rows.length
        && ticksOf(inks[1]) === 1, inks.map((ink) => `${ticksOf(ink)} in ${ink}`).join(', '));

      const bad = rows.filter((row) => row.label !== `${row.time}, ${row.text}. If removed: ${LABEL[row.mark]}.`);
      check('each row reads its time, its words and its mark', !bad.length, bad.length ? bad[0].label : rows[3].label);
      check('the missing line reads as missing', old[0]?.label === `Missing, ${old[0]?.time}: ${old[0]?.text}.`,
        old[0]?.label);
      const tall = [...new Set(first.rows.filter(isReal).map((row) => row.height))];
      check('rows are 27 px high on a laptop', tall.join() === '27', tall.join(', '));
      const losable = first.rows.filter((row) => row.mark === 'empty' && row.bottom <= LAPTOP.height).length;
      check('at least three losable lines on the first screen', losable >= 3,
        `${losable} at ${LAPTOP.width} by ${LAPTOP.height}`);

      // Pointing. Nothing is announced: the row has said it already.
      const at = first.rows.findIndex((row) => row.mark === 'full');
      await point(page, at);
      await saying(page, 'Remove this');
      const pointed = await see(page);
      check('pointing tells what would happen, and why', pointed.words === PREVIEW.full && pointed.small.length > 0,
        pointed.small.join(' / '));
      check('pointing announces nothing', pointed.live === first.live, `"${pointed.live}"`);
      const here = await page.evaluate(() => document.querySelector('#disc').lastElementChild.getAttribute('d'));
      check('pointing lights a tick on the disc', here.includes('L'), here);
      // Rows that move under a pointer that rests are not a choice. Nothing tells when a browser has
      // finished with a wheel, so this one waits a little. A slow machine can only make it pass.
      const from = pointed.rows[0].top;
      await page.mouse.wheel(0, 300);
      await until(page, (top) => document.querySelector('#rows > li').getBoundingClientRect().top < top, from);
      await page.waitForTimeout(300);
      const rested = await see(page);
      check('a pointer that rests chooses nothing', rested.rows[0].top < from
        && rested.small.join() === pointed.small.join(), rested.words);
      await page.mouse.move(200, 300);
      check('the pointer leaves and the first words return', await saying(page, 'Choose a line.'));
      check('leaving announces nothing', (await see(page)).live === first.live);
      await page.context().close();
    },

    async removing(check) {
      const page = await open();
      const base = await see(page);
      const rows = base.rows.filter(isReal);
      const firstOf = (mark, from) => rows.findIndex((row, n) => n >= from && row.mark === mark);
      // With the motion on, one of each kind, each while the one before is still gone.
      let gone = Infinity;
      const wrong = [];
      for (const at of [firstOf('full', 9), firstOf('half', 20), firstOf('empty', 4)]) {
        const shown = (await see(page)).rows;
        await click(page, shown.indexOf(shown.filter(isReal)[at > gone ? at - 1 : at]), 'bottom');
        if (!await rested(page)) wrong.push(`line ${at + 1}: no answer`);
        wrong.push(...judge(base, at, await see(page)).wrong);
        gone = at;
      }
      check('with the motion on: one of each mark, and each removal puts the one before back', !wrong.length,
        wrong.join('; '));

      const before = await see(page);
      check('what is offered after a removal', before.buttons.length === 3 && before.buttons[0] === PUT_BACK
        && visitButton.test(before.buttons[1]) && before.buttons[2] === HOW, before.buttons.join(', '));
      await enter(page, HOW);
      await saying(page, 'I did not guess.');
      const how = await see(page);
      check('How could you know?',
        how.words === 'I did not guess. I read the record once and marked what each line rests on.'
        && how.small.join() === `Then the marks were tested. Each of the ${rows.length} lines was really removed, `
        + 'one at a time, and the rest learned again from nothing. Every mark was right.', how.small.join(' '));
      check('the focus is not lost with the button that was pressed', how.focus !== 'nothing', how.focus);
      await press(page, PUT_BACK);
      await saying(page, 'Choose a line.');
      await rested(page);
      const back = await see(page);
      check('Put everything back restores the record', textOf(back.rows) === textOf(base.rows),
        `${back.rows.length} rows`);
      check('the focus goes to the line that came back', back.rows.filter(isReal)[gone].hasFocus
        && back.rows.filter(isReal)[gone].isSeen, back.focus);
      await page.context().close();
    },

    async visit(check) {
      const page = await open();
      const base = await see(page);
      const rows = base.rows.filter(isReal);
      await click(page, 3);
      await settled(page);
      const offer = (await see(page)).buttons.find((text) => visitButton.test(text));
      check('after the first removal a whole visit is offered', !!offer, offer);
      const who = offer.match(/out (\w+)'s/)[1];
      await press(page, offer);
      await saying(page, 'Seven lines');
      await settled(page);
      const without = await see(page);

      // Which lines went, found by comparing the two screens from the top.
      const compare = (whole, left) => {
        const gone = [];
        let to = 0;
        whole.forEach((row, at) => {
          if (left[to] && textOf([row]) === textOf([left[to]])) to++;
          else gone.push(at);
        });
        return { gone, isClean: to === left.length };
      };
      const { gone, isClean } = compare(rows, without.rows.filter(isReal));
      const lines = gone.map((at) => rows[at].text);
      const disc = lines.join(' ').match(/disc (\d+)/)?.[1];
      check('the whole visit goes, and only the visit', isClean && lines.length === 7
        && lines.every((text) => text.includes(who) || text.includes(`disc ${disc}`))
        && !without.rows.some((row) => row.text.includes(who))
        && lines[0].startsWith('door: opened') && lines[6].startsWith('door: closed'),
        lines.join(' / '));
      const old = base.rows.find((row) => row.isMissing);
      const still = (seen) => seen.rows.filter((row) => row.isMissing && row.text === old.text).length === 1;
      check('without numbers nothing is noticed', without.rows.filter((row) => row.isMissing).length === 1
        && still(without));
      check('its words', without.words === `${NUMBERS[gone.length]} lines, and I have nothing to say. `
        + 'Everyone who could have contradicted you left with them.'
        && without.small.join() === 'My marks are for one line at a time. I made no promise about a whole visit.',
        without.words);
      check('its buttons', without.buttons.join() === `${NUMBER},${PUT_BACK}`, without.buttons.join(', '));
      check('the focus stays in the record', without.focus === 'a row', without.focus);

      await press(page, NUMBER);
      await saying(page, 'Someone came in');
      await rested(page);
      const numbered = await see(page);
      const news = numbered.rows.filter((row) => row.isMissing && !/disc 001/.test(row.text));
      const visitOf = (row) => Number(row?.text.match(/, visit (\d+)$/)?.[1]);
      const openings = (from) => from.filter((row) => isReal(row) && row.text.startsWith('door: opened by'));
      const at = numbered.rows.indexOf(news[0]);
      const above = openings(numbered.rows.slice(0, at)).at(-1);
      const below = openings(numbered.rows.slice(at))[0];
      check('one line is noticed, and the old one is still there', news.length === 1 && still(numbered),
        news.map((row) => row.text).join(' / '));
      check('its number is the one between its neighbours',
        /^door: opened by \? with key \?, visit \d+$/.test(news[0]?.text)
        && visitOf(news[0]) === visitOf(above) + 1 && visitOf(news[0]) === visitOf(below) - 1,
        `${above?.text} / ${news[0]?.text} / ${below?.text}`);
      check('it stands where its time allows', news.length === 1 && !placeOf(numbered.rows, news[0]).wrong,
        news[0]?.time);
      check('it is in sight, and has the focus', news[0]?.isSeen && news[0].hasFocus, numbered.focus);
      const nameOf = (row) => row?.text.match(/opened by (\w+)/)[1];
      check('the words with numbers',
        numbered.words === `Someone came in between ${nameOf(above)} and ${nameOf(below)}. `
        + 'I do not know who. I know they were numbered.', numbered.words);
      const visits = openings(rows).length - 1; // all but Corrow
      check('what was tried', numbered.small.join(' ') === 'One added number per visit. That is all it took. '
        + `Tried on ${visits} visits, one at a time: I noticed 0 without numbers and ${visits - 1} with them.`,
        numbered.small[1]);

      await press(page, PUT_BACK);
      await saying(page, 'Every visit has a number');
      const second = await see(page);
      const bare = second.rows.filter(isReal).map((row) =>
        `${row.time} ${row.text.replace(/, visit \d+$/, '')}`).join();
      const counted = openings(second.rows).map(visitOf);
      check('the numbered night is the same night with a number at each opening',
        bare === rows.map((row) => `${row.time} ${row.text}`).join()
        && counted.length === visits + 1 && counted.every((n, k) => n === counted[0] + k) && still(second),
        `visits ${counted[0]} to ${counted.at(-1)}`);
      const wrong = [];
      for (const line of [5, 40, 100]) {
        const shown = (await see(page)).rows;
        await click(page, shown.indexOf(shown.filter(isReal)[line === 5 ? line : line - 1]));
        await rested(page);
        wrong.push(...judge(second, line, await see(page)).wrong);
      }
      check('lines of the numbered night can be removed too', !wrong.length, wrong.join('; '));
      await press(page, PUT_BACK);
      await saying(page, 'Every visit has a number');
      check('Put everything back keeps the numbers', textOf((await see(page)).rows) === textOf(second.rows));
      await enter(page, UNNUMBER);
      await saying(page, 'Choose a line.');
      const end = await see(page);
      check('Take the numbers away returns to the first night', textOf(end.rows) === textOf(base.rows));
      check('the focus is not lost then', end.focus !== 'nothing', end.focus);
      await page.context().close();
    },

    async corrow(check) {
      const page = await open();
      const base = await see(page);
      const disc = base.rows.find((row) => row.isMissing).text.match(/disc (\d+)/)[1];
      const minutes = base.rows.find((row) =>
        row.text.startsWith(`plate: disc ${disc} heard`)).text.match(/(\d+) minutes/)[1];
      await press(page, /Missing before you came/);
      check('the key leads to the line that nobody removed', await saying(page, CORROW) && await rested(page));
      const first = await see(page);
      check('its words', first.words === CORROW
        && first.small.at(-1) === 'I cannot tell a line taken out from a line never written.'
        && / \d+ of \d+ times\.$/.test(first.small[0]), first.small.join(' / '));
      check('it is in sight, and has the focus', first.rows.some((row) => row.isMissing && row.isSeen && row.hasFocus),
        first.focus);
      const answers = {
        'Who is Corrow?': 'The house was hers. She had me made, to write down everyone who came in. '
          + 'She did not ask to be left out.',
        [`What was on disc ${disc}?`]: `I record that it was heard, for ${minutes} minutes. `
          + 'I do not record what it says.',
        'Where is it now?': 'That is not in the file, and nothing in the file points to it.',
      };
      check('three questions', first.buttons.join() === Object.keys(answers).join(), first.buttons.join(' '));
      for (const [question, answer] of Object.entries(answers)) {
        await enter(page, question);
        await saying(page, answer);
        const now = await see(page);
        check(question, now.words === answer && now.live.startsWith(answer) && now.focus !== 'nothing', now.words);
      }
      const last = await see(page);
      check('then the visitor is asked for a file', last.small.join() === 'Now show me something of yours.'
        && /your own file$/.test(last.buttons.at(-1)),
        [...last.small, last.buttons.at(-1)].join(' / '));
      await page.locator('#say').getByText(/your own file$/).click();
      check('which opens the way to it', await until(page, () =>
        document.querySelector('dialog[open] h2')?.innerText === 'Open a log or CSV.'));
      await page.context().close();
    },

    async keyboard(check) {
      const page = await open({ reducedMotion: 'reduce' });
      const base = await see(page);
      const { rows } = base;
      const active = async () => {
        const seen = await see(page);
        return { ...seen, at: seen.rows.findIndex((row) => row.hasFocus) };
      };
      const isIn = () => page.evaluate(() => !!document.activeElement.closest('#rows'));
      // Safari skips buttons unless Alt is held, or a setting of the system says otherwise.
      let tab;
      let steps;
      for (tab of name === 'webkit' ? ['Tab', 'Alt+Tab'] : ['Tab']) {
        for (steps = 0; steps < 20 && !await isIn(); steps++) await page.keyboard.press(tab);
        if (await isIn()) break;
      }
      const isReached = await isIn();
      let now = await active();
      if (name === 'webkit' && !isReached) {
        await page.locator('#rows [tabindex="0"]').focus();
        now = await active();
        check('the record takes the focus', now.at === 0,
          'WebKit did not stop at buttons here, so a script gave the first row the focus');
      } else {
        check('the record is reached with the Tab key', now.at === 0 && now.words.startsWith('Remove this'),
          `${tab} pressed ${steps} times`);
      }
      if (isReached) {
        await page.keyboard.press(tab);
        const isOut = !await isIn();
        await page.keyboard.press(tab.replace('Tab', 'Shift+Tab'));
        check('it is one stop, and keeps its place', isOut && (await active()).at === 0);
      }

      const wrong = [];
      const order = rows.map((_, at) => at);
      const reals = rows.filter(isReal);
      for (const [key, all] of [['ArrowDown', order], ['ArrowUp', order.toReversed()]]) {
        for (const at of all) {
          now = await active();
          const row = now.rows[at];
          if (now.at !== at) wrong.push(`${key}: row ${now.at + 1} instead of ${at + 1}`);
          else if (!row.isSeen) wrong.push(`${key}: row ${at + 1} is out of sight`);
          else if (!row.isMissing && now.words !== PREVIEW[sortOf(reals, reals.indexOf(rows[at]))]) {
            wrong.push(`row ${at + 1}: "${now.words}"`);
          }
          if (wrong.length > 4) break;
          await page.keyboard.press(key);
        }
      }
      check('every row is reached with the arrow keys, down and up, in sight and explained', !wrong.length,
        wrong.join('; ') || `${rows.length} rows`);
      now = await active();
      check('Up stops at the first row', now.at === 0);
      check('moving with the keys announces nothing', now.live === base.live, `"${now.live}"`);
      await page.keyboard.press('End');
      now = await active();
      check('End', now.at === rows.length - 1 && now.rows.at(-1).isSeen, `row ${now.at + 1}`);
      await page.keyboard.press('ArrowDown');
      check('Down stops at the last row', (await active()).at === rows.length - 1);
      await page.keyboard.press('Home');
      now = await active();
      check('Home', now.at === 0 && now.rows[0].isSeen, `row ${now.at + 1}`);

      const real = rows.filter(isReal);
      const down = async (n) => {
        for (let k = 0; k < n; k++) await page.keyboard.press('ArrowDown');
      };
      const full = real.findIndex((row, n) => n > 4 && row.mark === 'full');
      await down(full);
      await page.keyboard.press('Enter');
      await settled(page);
      let result = judge(base, full, await see(page));
      check('Enter removes, and the missing line gets the focus', !result.wrong.length, result.wrong.join('; '));
      await page.keyboard.press('Delete');
      check('Delete does nothing to a missing line', !judge(base, full, await see(page)).wrong.length);
      await page.keyboard.press('g');
      await saying(page, CORROW);
      now = await active();
      check('G goes to the next missing line', now.rows[now.at]?.text.includes('disc 001') && now.rows[now.at].isSeen
        && now.words === CORROW, now.words);
      await page.keyboard.press('Escape');
      await saying(page, 'You removed');
      check('Escape closes what is said of it', (await see(page)).words === REMOVED.full(real[full].text));
      await page.keyboard.press('g');
      now = await active();
      check('G starts again from the top', now.rows[now.at]?.text === real[full].text && now.rows[now.at].isMissing
        && now.rows[now.at].isSeen,
        now.rows[now.at]?.text);
      await page.keyboard.press('z');
      now = await active();
      check('Z puts it back', textOf(now.rows) === textOf(rows) && now.rows[now.at]?.text === real[full].text
        && now.words === 'Choose a line.',
        `focus on ${now.rows[now.at]?.text}`);
      await page.keyboard.press('Home');
      const lost = real.findIndex((row, n) => n > 0 && row.mark === 'empty');
      await down(lost);
      await page.keyboard.press('Delete');
      await settled(page);
      result = judge(base, lost, await see(page));
      check('Delete removes, and the next row gets the focus if nothing comes back', !result.wrong.length,
        result.wrong.join('; '));
      await page.keyboard.press('ArrowUp');
      check('the arrow keys go on from there', (await active()).at === lost - 1);
      await page.keyboard.press('Escape');
      check('Escape leaves the line that was looked at', (await see(page)).words === REMOVED.empty());
      await page.context().close();
    },

    async phone(check) {
      const page = await open({ isPhone: true });
      const base = await see(page);
      const real = base.rows.filter(isReal);
      check('on a phone: every row is at least 44 px high', base.rows.every((row) => row.height >= 44),
        `least ${Math.min(...base.rows.map((row) => row.height))}`);
      check('on a phone: the first words', base.words === 'Choose a line.'
        && base.small.join() === 'Tap one to see what holds it.', base.small.join());
      const sheet = () => page.evaluate(() => {
        const { bottom } = document.querySelector('#say').getBoundingClientRect();
        const record_ = document.querySelector('#rows').getBoundingClientRect().top + scrollY;
        const least = Math.min(...[...document.querySelectorAll('#acts > *, .key button')].map((el) =>
          el.getBoundingClientRect().height));
        return { bottom, record: record_, height: innerHeight, least };
      });
      const tap = async (at, where = 'bottom') => {
        const place = await page.evaluate(bring, [at, where, 0]);
        await page.touchscreen.tap(place.x, place.y);
      };
      const start = await sheet();
      const wrong = [];
      let gone = Infinity;
      for (const [mark, from] of [30, 200].flatMap((n) => ['full', 'half', 'empty'].map((mark_) => [mark_, n]))) {
        const at = real.findIndex((row, n) => n > from && row.mark === mark);
        const before = await see(page);
        const index = before.rows.indexOf(before.rows.filter(isReal)[at > gone ? at - 1 : at]);
        await tap(index);
        await saying(page, 'Remove this');
        const first = await see(page, index);
        if (textOf(first.rows) !== textOf(before.rows)) wrong.push(`${mark}: the first tap changed the record`);
        if (first.words !== PREVIEW[mark] || first.live !== before.live) wrong.push(`${mark}: said "${first.words}"`);
        if (first.buttons.join() !== 'Remove it,Leave it') wrong.push(`${mark}: buttons ${first.buttons}`);
        const isHidden = !first.rows[index].isSeen || !first.isPanelSeen;
        if (isHidden) wrong.push(`${mark}: the sheet hides the line that was tapped`);
        if (gone === Infinity) {
          await press(page, 'Leave it');
          const left = await see(page);
          const isLeft = textOf(left.rows) === textOf(before.rows) && left.words === base.words;
          if (!isLeft) wrong.push('Leave it did not');
          await tap(index);
          await saying(page, 'Remove this');
        }
        await press(page, 'Remove it');
        await rested(page);
        wrong.push(...judge(base, at, await see(page)).wrong);
        const now = await sheet();
        const moved = now.record - start.record;
        if (Math.abs(moved) > 1) wrong.push(`${mark}: the record moved by ${moved} px`);
        const gap = now.height - now.bottom;
        if (Math.abs(gap) > 1) wrong.push(`${mark}: the sheet ends ${gap} px above the bottom`);
        if (now.least < 44) wrong.push(`${mark}: a button is ${now.least} px high`);
        gone = at;
      }
      check('on a phone: tap, two buttons, remove, and what comes back stands above the sheet', !wrong.length,
        wrong.join('; '));
      await press(page, PUT_BACK);
      await saying(page, 'Choose a line.');
      await tap(base.rows.findIndex((row) => row.isMissing));
      check("on a phone: Corrow's line stands above what is said of it", await saying(page, CORROW)
        && await rested(page)
        && (await see(page)).rows.find((row) => row.isMissing).isSeen);
      for (const question of QUESTIONS) await press(page, question);
      await saying(page, 'That is not in the file');
      check('on a phone: and still does after three answers',
        (await see(page)).rows.find((row) => row.isMissing).isSeen);
      await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
      const end = await page.evaluate(() => document.querySelector('#rows').getBoundingClientRect().bottom
        <= document.querySelector('#say').getBoundingClientRect().top + 1);
      check('on a phone: the last row is not under the sheet', end);
      await page.context().close();
    },

    async widths(check) {
      const wrong = [];
      const layouts = {};
      await each([1280, 1000, 999, 820, 760, 390, 320], 2, async (width) => {
        const page = await open({ viewport: { width, height: 800 }, reducedMotion: 'reduce' });
        layouts[width] = await page.evaluate(() => {
          const [left, right, disc] = ['.about h1', '#record', '#disc'].map((name_) =>
            document.querySelector(name_).getBoundingClientRect());
          return `${right.top < left.bottom ? 'two' : 'one'} ${Math.round(disc.width)}`;
        });
        await tour(page, async (state) => {
          const wide = [...await page.evaluate(tooWide), ...await page.around.evaluate(tooWide)];
          if (wide.length) wrong.push(`${width} px, ${state}: ${wide.slice(0, 2).join('; ')}`);
        });
        await page.context().close();
      });
      check('no sideways scrolling and nothing cut off, from 1280 to 320 px, in every state', !wrong.length,
        wrong.slice(0, 4).join(' | '));
      check('two columns from 1000 px, a disc of 160 px below that, and of 104 px below 760',
        /^two/.test(layouts[1280]) && /^two/.test(layouts[1000])
        && [999, 820, 760].every((width) => layouts[width] === 'one 160')
        && [390, 320].every((width) => layouts[width] === 'one 104'),
        JSON.stringify(layouts));
    },

    async contrast(check) {
      for (const colorScheme of ['light', 'dark']) {
        const all = [];
        for (const isPhone of [false, true]) {
          const page = await open({ colorScheme, isPhone, reducedMotion: 'reduce' });
          await tour(page, async (state) =>
            all.push(...[...await page.evaluate(contrasts), ...await page.around.evaluate(contrasts)].map((one) => ({ ...one, state }))));
          await page.context().close();
        }
        all.sort((a, b) => a.ratio - b.ratio);
        check(`every text stands out at least 4.5 to 1, ${colorScheme}`, all.length > 20 && all[0].ratio >= 4.5,
          `least ${all[0].ratio.toFixed(2)}, ${all[0].kind}, ${all[0].state}: "${all[0].text}"`);
        const papers = new Set(all.map(({ kind }) => kind.split(' on ')[1]));
        const due = {
          light: ['230,234,234', '244,246,245', '219,230,246'],
          dark: ['16,22,22', '23,32,32', '26,44,68'],
        }[colorScheme];
        check(`the ${colorScheme} colours are those of docs/page.md`, due.every((paper) => papers.has(paper)),
          [...papers].join(' / '));
      }
    },

    async scriptless(check) {
      const page = await open({ javaScriptEnabled: false });
      const plain = await see(page);
      const other = await open();
      const full = await see(other);
      check('without scripts: the record, its marks and its one missing line', plain.rows.length > 300
        && textOf(plain.rows) === textOf(full.rows)
        && plain.rows.filter((row) => row.isMissing).length === 1, `${plain.rows.length} rows`);
      const keys = await Promise.all([page, other].map((one) => one.locator('.key').innerText()));
      check('without scripts: the same key', keys[0].replace(/\s+/g, ' ') === keys[1].replace(/\s+/g, ' '),
        keys[0].replace(/\s+/g, ' '));
      check('without scripts: the page says what is the matter', /scripts/.test(plain.words) && !plain.buttons.length,
        plain.words);
      const all = (await page.evaluate(contrasts)).sort((a, b) => a.ratio - b.ratio);
      check('without scripts: every text stands out', all[0].ratio >= 4.5, all[0].ratio.toFixed(2));
      const wide = await page.evaluate(tooWide);
      check('without scripts: no sideways scrolling', !wide.length, wide.join('; '));
      await page.context().close();
      await other.context().close();
    },

    async policy(check) {
      const page = await open({ isBroken: true }); // its complaints are wanted
      const before = log.length;
      const tried = await page.evaluate(async () => {
        const broken = [];
        document.addEventListener('securitypolicyviolation',
          (event) => broken.push(event.effectiveDirective || event.violatedDirective));
        const make = (name_, more) => document.body.appendChild(Object.assign(document.createElement(name_), more));
        make('script', { textContent: 'window.ranInside = true' });
        make('script', { src: 'try-script.js' });
        make('style', { textContent: 'h1 { color: rgb(1, 2, 3) !important }' });
        const button = document.body.appendChild(document.createElement('b'));
        button.setAttribute('onclick', 'window.ranInside = true');
        button.click();
        const image = new Promise((done) => {
          make('img', { onload: () => done('got out'), onerror: () => done('stopped'), src: 'try-image.png' });
        });
        const ask = (to) => fetch(to).then(() => 'got out', () => 'stopped');
        navigator.sendBeacon?.('try-beacon', 'a line');
        return {
          fetched: [await ask('try-fetch'), await ask('./')],
          image: await image,
          ran: window.ranInside === true,
          styled: getComputedStyle(document.querySelector('h1')).color === 'rgb(1, 2, 3)',
          broken: [...new Set(broken)],
        };
      });
      // A beacon leaves no sign of its own. Opening the page once more gives it time to arrive.
      await page.goto(ADDRESS);
      addressesOpened++;
      const arrived = log.slice(before).filter((path) => path !== HOME);
      check('the policy stops a script that was put in', !tried.ran && !tried.styled, JSON.stringify(tried.broken));
      check('the policy stops fetch, images and beacons', tried.fetched.join() === 'stopped,stopped'
        && tried.image === 'stopped'
        && !arrived.some((path) => path.includes('try-')), JSON.stringify([tried.fetched, tried.image, arrived]));
      await page.context().close();
    },

    async saved(check) {
      const page = await open({ at: pathToFileURL(join(DIST, 'index.html')).href, reducedMotion: 'reduce' });
      const base = await see(page);
      await click(page, 7);
      await settled(page);
      const { wrong } = judge(base, 7, await see(page));
      check('saved to disk and opened from there, it works too', base.rows.length > 300 && !wrong.length,
        wrong.join('; '));
      await page.context().close();
    },

    async pictures() {
      if (!folder) return;
      mkdirSync(folder, { recursive: true });
      const kinds = ['light', 'dark'].flatMap((theme) => [[theme, false], [theme, true]]);
      await each(kinds, 2, async ([colorScheme, isPhone]) => {
        const page = await open({ colorScheme, isPhone, deviceScaleFactor: 2, reducedMotion: 'reduce' });
        const start = [name, isPhone ? 'phone' : 'laptop', colorScheme].join('-');
        await tour(page, (state) => page.screenshot({ path: join(folder, `${start}-${state}.png`) }));
        await page.context().close();
      });
    },
  };

  /// Walks through the main states and stops in each. Works in every layout.
  async function tour(page, stop) {
    const isNarrow = await page.evaluate(() => innerWidth < 1000);
    const { rows } = await see(page);
    await stop('arrival');
    const at = rows.findIndex((row, n) => n > 4 && row.mark === 'half');
    await point(page, at);
    if (isNarrow) await page.mouse.down().then(() => page.mouse.up());
    await saying(page, 'Remove this');
    await stop('preview');
    if (isNarrow) await press(page, 'Remove it');
    else await page.mouse.down().then(() => page.mouse.up());
    await settled(page);
    await stop('removed');
    await press(page, visitButton);
    await saying(page, 'Seven lines');
    await stop('visit');
    await press(page, NUMBER);
    await saying(page, 'Someone came in');
    await stop('numbered');
    await press(page, PUT_BACK);
    await press(page, UNNUMBER);
    await press(page, /Missing before you came/);
    await saying(page, CORROW);
    await stop('corrow');
    for (const question of QUESTIONS) await press(page, question);
    await saying(page, 'That is not in the file');
    await stop('answers');
  }

  /// The one real time limit. It is tested before anything else runs, so that the browser has the
  /// machine to itself. A busy machine can only make the line late, never early. So the best of three
  /// tries counts for "not later than", and all three for "not before".
  async function timing(check) {
    const tries = [];
    for (let n = 0; n < 3; n++) {
      const page = await open({ reducedMotion: 'no-preference' });
      const { rows } = await see(page);
      const at = rows.findIndex((row, k) => k > 4 + n && row.mark === 'full');
      await page.evaluate(record);
      await click(page, at);
      await settled(page);
      await until(page, () => window.seenFrames.some((frame) => frame.hidden === 0));
      const frames = await page.evaluate(() => window.seenFrames);
      const when = (test_) => Math.round(frames.find(test_)?.at ?? Infinity);
      tries.push({
        gone: when((frame) => frame.isGone),
        starts: when((frame) => frame.hidden < 100),
        half: frames.some((frame) => frame.isThere && frame.hidden > 0 && frame.hidden < 100),
        left: frames.at(-1).hidden,
        isSeen: (await see(page)).rows.filter((row) => row.isMissing && row.hasFocus).every((row) => row.isSeen),
        ends: when((frame) => frame.hidden === 0),
      });
      await page.context().close();
    }
    const starts = tries.map((one) => one.starts);
    const said = tries.map((one) => `gone ${one.gone}, starts ${one.starts}, written ${one.ends} ms`).join('; ');
    check('the missing line starts to appear within 700 ms of the click', Math.min(...starts) <= 700, said);
    check('and not before 300 ms, after the row has closed', starts.every((ms) => ms >= 300)
      && tries.every((one) => one.gone < one.starts), said);
    check('it is written from the left, and not all at once',
      tries.some((one) => one.half && one.ends - one.starts >= 200));
    check('and in the end all of it is there', tries.every((one) => one.ends < Infinity && one.isSeen),
      tries.map((one) => `${one.left}% still hidden`).join(', '));

    const still = [];
    for (let n = 0; n < 3; n++) {
      const page = await open({ reducedMotion: 'reduce' });
      const { rows } = await see(page);
      await page.evaluate(record);
      await click(page, rows.findIndex((row, k) => k > 4 + n && row.mark === 'full'));
      await settled(page);
      await until(page, () => window.seenFrames.some((frame) => frame.hidden === 0));
      const frames = await page.evaluate(() => window.seenFrames);
      still.push({ moves: frames.some((frame) => frame.moves),
        half: frames.some((frame) => frame.isThere && frame.hidden > 0),
        at: Math.round(frames.find((frame) => frame.isThere)?.at ?? Infinity) });
      await page.context().close();
    }
    // At once means without the pause. The best of three again, for the same reason.
    check('with reduced motion it is there at once, and nothing moves', still.every((one) => !one.moves && !one.half)
      && Math.min(...still.map((one) => one.at)) < 300, still.map((one) => `${one.at} ms`).join(', '));
  }

  // ---- Run it all ----

  let failures = 0;
  const report = (lines) => lines.forEach(([what, ok, evidence]) => {
    if (!ok) failures++;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${what}${evidence ? `   ${evidence}` : ''}`);
  });
  /// Runs one part. If it stumbles, that is a failure of its own and the others go on.
  const attempt = async (part, run) => {
    const lines = [];
    try {
      await run((what, ok, evidence = '') => lines.push([what, !!ok, evidence]));
    } catch (error) {
      const why = stripVTControlCharacters(error.message).split('\n').slice(0, 6).join(' ');
      lines.push([`${part} came to its end`, false, why]);
    }
    return lines;
  };

  report(await attempt('timing', timing));

  // The long parts first, so that none is left over at the end.
  const SHARE = 3;
  const sweeps = { 'the night': [], 'the numbered night': [] };
  const jobs = Object.keys(sweeps).flatMap((night, isNumbered) => Array.from({ length: SHARE }, (_, part) => ({
    run: () => attempt(`${night}, part ${part + 1}`,
      async () => { sweeps[night].push(await sweep(!!isNumbered, part, SHARE)); }),
  })));
  jobs.push(...Object.entries(PARTS).map(([part, run]) => ({ run: () => attempt(part, run) })));
  const done = await each(jobs, 5, ({ run }) => run());
  for (const [night, parts] of Object.entries(sweeps)) {
    const results = parts.flatMap((part) => part.results);
    const wrong = results.flatMap((one) => one.wrong);
    const back = results.filter((one) => one.isBack);
    const count = (mark) => results.filter((one) => one.mark === mark).length;
    const own = back.filter((one) => one.isOwnPlace).length;
    const edges = results.filter((one) => one.isSaidEdge).map((one) => one.what);
    const isWhole = parts.length === SHARE && results.length === parts[0].total;
    const lines = [[`${night}: every line removed once, and every mark came true`, isWhole && !wrong.length,
      `${results.length} of ${parts[0]?.total} lines: ${count('full')} written back, ${count('half')} noticed, `
      + `${count('empty')} lost${wrong.slice(0, 5).map((what) => `\n       ${what}`).join('')}`]];
    // After a stop half way, these would say nothing new.
    if (isWhole) {
      lines.push([`${night}: what comes back stands where it stood, within a minute`, own === back.length && back.every((one) => one.off <= 1),
        `${own} of ${back.length}. The farthest is ${Math.max(0, ...back.map((one) => one.off))} minutes off`]);
      lines.push([`${night}: only the two ends and the first opening of the door stand at the edge`, edges.length === 3
        && edges.some((what) => what.startsWith('1 ')) && edges.some((what) => what.startsWith(`${results.length} `))
        && edges.some((what) => what.includes('door: opened by')), edges.join(', ')]);
    }
    done.push(lines);
  }
  done.forEach(report);

  const asked = [...new Set(log)];
  report([
    ['no errors, and no request but for the page', !errors.length, [...new Set(errors)].slice(0, 5).join(' / ')],
    ['the server was asked for the page and for nothing else', asked.join() === HOME && log.length === addressesOpened,
      `${log.length} times, ${asked.join(', ')}`],
  ]);
  log.length = 0;
  return failures;
}

/// Runs a job for each item, some side by side.
async function each(items, width, job) {
  const out = [];
  let next = 0;
  await Promise.all(Array.from({ length: width }, async () => {
    while (next < items.length) {
      const at = next++;
      out[at] = await job(items[at]);
    }
  }));
  return out;
}

const given = process.argv.slice(2);
const option = given.indexOf('--pictures');
const folder = option < 0 ? null : given.splice(option, 2)[1];
const names = given.length ? given : ['chromium'];
if (names.some((name) => !['chromium', 'firefox', 'webkit'].includes(name)) || (option >= 0 && !folder)) {
  console.error('usage: node web/check.mjs [--pictures FOLDER] [chromium|firefox|webkit ...]');
  process.exit(2);
}
const browsers = playwright();
let failures = 0;
for (const name of names) {
  const start = Date.now();
  const browser = await browsers[name].launch();
  const failed = await test(name, browser, folder);
  await browser.close();
  const seconds = Math.round((Date.now() - start) / 1000);
  const verdict = failed ? `${failed} checks failed` : 'every check passed';
  console.log(`${name} ${browser.version()}: ${verdict}, ${seconds} seconds\n`);
  failures += failed;
}
server.close();
process.exitCode = failures ? 1 : 0;
