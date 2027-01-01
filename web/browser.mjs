// What the tests of the page share: the browsers, a server, a page with its frame, and questions about
// what can be seen. check.mjs tests the sample with it, and file.mjs a visitor's own file.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { basename, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripVTControlCharacters } from 'node:util';

/// The page to test. PAGE=folder names another copy of web/dist.
export const DIST = resolve(process.env.PAGE ?? fileURLToPath(new URL('dist', import.meta.url)));
export const HOME = '/norgannon/'; // GitHub Pages will serve it there
export const PATIENCE = 15_000; // how long to wait for what should happen at once. Only a broken page needs it
export const LAPTOP = { width: 1280, height: 720 };
export const PHONE = { width: 390, height: 844 };

// ---- Playwright, from web/node_modules or from wherever npm keeps what is installed for everybody ----

export function playwright() {
  try {
    return createRequire(import.meta.url)('playwright');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    const root = execFileSync('npm', ['root', '-g'], { encoding: 'utf8', shell: process.platform === 'win32' }).trim();
    return createRequire(join(root, 'here.js'))('playwright');
  }
}

// ---- The server: the files of web/dist, and nothing else ----

export const log = []; // every path that anybody asked for
const files = new Map(readdirSync(DIST).map((name) => [HOME + name, readFileSync(join(DIST, name))]));
files.set(HOME, files.get(`${HOME}index.html`));
const server = createServer((request, reply) => {
  log.push(request.url);
  const file = files.get(request.url);
  reply.writeHead(file ? 200 : 404, { 'content-type': file ? 'text/html; charset=utf-8' : 'text/plain' });
  reply.end(file ?? 'not here');
});
await new Promise((ready) => { server.listen(0, '127.0.0.1', ready); });
export const ADDRESS = `http://127.0.0.1:${server.address().port}${HOME}`;

// ---- Reading the screen. These functions run inside the page ----

/// Scrolls a row to the top, the bottom or the middle of the part of the window where rows show,
/// and gives a place in it to point at. `slant` moves that place, or the page would think that the
/// pointer rests.
export function bring([at, where, slant]) {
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

/// Every text that can be seen, with how well it stands out from what is behind it.
export function contrasts() {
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
export function tooWide() {
  const wide = [];
  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth) wide.push(`the page: ${root.scrollWidth} in ${root.clientWidth}`);
  const boxes = 'main, .about, #say, #record, #rows, #rows > li, .intro, .found, .found li, .acts, .jump, dialog, article, article section';
  for (const el of document.querySelectorAll(boxes)) {
    if (el.getClientRects().length && el.scrollWidth > el.clientWidth) {
      const name = el.id || el.className || el.tagName;
      wide.push(`${name}: ${el.scrollWidth} in ${el.clientWidth}, ${el.innerText.slice(0, 40)}`);
    }
  }
  const texts = 'h1, h2, p, button, a, small, svg, img, input, textarea, .key li, .found span, .skip, #rows time, #rows .words, #rows em';
  for (const el of document.querySelectorAll(texts)) {
    const box = el.getBoundingClientRect();
    if (box.width && !el.closest('.unseen, pre') && (box.right > root.clientWidth + 0.5 || box.left < -0.5)) {
      wide.push(`${el.tagName} from ${box.left} to ${box.right}: ${el.textContent.slice(0, 40)}`);
    }
  }
  return wide;
}

// ---- Small helpers ----

/// Waits until something in the page is true. Gives whether it came true, and never throws.
export async function until(page, condition, arg) {
  try {
    await page.waitForFunction(condition, arg, { timeout: PATIENCE });
    return true;
  } catch (error) {
    if (error.name === 'TimeoutError') return false;
    throw error;
  }
}

/// The page as a visitor meets it. What is on it is in the frame, so questions go there, while the
/// mouse, the keys and the window belong to the page. The frame begins where the window does, so a
/// place in one is the same place in the other. `around` is the page around the frame.
function within(page) {
  const asked = ['evaluate', 'waitForFunction', 'locator', 'getByRole', 'setInputFiles'];
  return new Proxy(page, {
    get(_, name) {
      if (name === 'around') return page;
      if (name === 'keyboard') return { down: (...x) => page.keyboard.down(...x), up: (...x) => page.keyboard.up(...x), type: (...x) => page.keyboard.type(...x), press: async (key) => { const f = page.frames()[1];
        await f.evaluate(() => { if (!window.KV) { window.KV = []; addEventListener('keydown', (v) => KV.push(v.key), true); } KV.push('MARK'); }).catch(() => {}); await page.keyboard.press(key); await new Promise((r) => setTimeout(r, 30));
        const k = await f.evaluate(() => [KV.slice(KV.lastIndexOf('MARK')), document.hasFocus(), busy, document.activeElement.outerHTML.slice(0, 80)]).catch(() => null); if (k && k[0].length < 2) console.log('LOSTKEY', key, JSON.stringify(k)); } };
      if (name === 'mouse') return { move: (...x) => page.mouse.move(...x), wheel: (...x) => page.mouse.wheel(...x), down: async () => { const f = page.frames()[1];
        await f.evaluate(() => { if (window.EV) return; window.EV = []; const put = (x) => { EV.push(`${Math.round(performance.now())} ${x} hf=${document.hasFocus()} busy=${busy} top=${document.querySelector('#record').scrollTop}`); if (EV.length > 60) EV.shift(); };
          for (const e of ['pointermove', 'pointerdown', 'mousedown', 'pointerup', 'mouseup', 'pointercancel', 'click', 'auxclick', 'dragstart', 'selectstart', 'focusin', 'focusout', 'keydown', 'blur', 'focus', 'resize', 'scroll', 'visibilitychange'])
            addEventListener(e, (v) => put(`${e} ${v.pointerType ?? ''} ${v.clientX ?? ''},${v.clientY ?? ''} d=${v.detail} ${v.target === window ? 'WINDOW' : `${v.target.nodeName}.${v.target.className} #${v.target.closest?.('li')?.dataset.line}`}`), true); }).catch(() => {});
        await f.evaluate(() => { EV.push(`MARK hf=${document.hasFocus()} busy=${busy} isTouch=${isTouch} vis=${document.visibilityState}`); }).catch(() => {});
        await page.mouse.down(); }, up: async () => { await page.mouse.up(); const f = page.frames()[1]; await new Promise((r) => setTimeout(r, 60));
        const log = await f.evaluate(() => { const at = EV.findLastIndex((x) => x.startsWith('MARK')); return EV.slice(at).some((x) => x.includes(' click ')) ? null : EV.slice(Math.max(at - 12, 0)); }).catch(() => null);
        if (log) console.log('LOST', JSON.stringify(log)); } };
      const of = asked.includes(name) ? page.frames()[1] : page;
      return typeof of[name] === 'function' ? of[name].bind(of) : of[name];
    },
  });
}

/// Opens the page again and again in one browser, and remembers what no page should ever cause.
export function opener(name, browser) {
  const isFirefox = name === 'firefox';
  const errors = [];
  const seen = { errors, opened: 0 };
  /// `isBroken` is for a page whose complaints are wanted.
  seen.open = async ({ at = ADDRESS, isPhone = false, isBroken = false, ...options } = {}) => {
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
    if (at === ADDRESS) seen.opened++;
    await page.goto(at);
    return options.javaScriptEnabled === false ? page : within(page);
  };
  return seen;
}

/// Runs a job for each item, some side by side.
export async function each(items, width, job) {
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

// ---- Running it ----

/// Prints what was tested, and counts what failed.
export function reporter(name) {
  const told = { failures: 0 };
  told.report = (lines) => lines.forEach(([what, ok, evidence]) => {
    if (!ok) told.failures++;
    console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}: ${what}${evidence ? `   ${evidence}` : ''}`);
  });
  /// Runs one part. If it stumbles, that is a failure of its own and the others go on.
  told.attempt = async (part, run) => {
    const lines = [];
    try {
      await run((what, ok, evidence = '') => lines.push([what, !!ok, evidence]));
    } catch (error) {
      const why = stripVTControlCharacters(error.message).split('\n').slice(0, 6).join(' ');
      lines.push([`${part} came to its end`, false, why]);
    }
    return lines;
  };
  /// The last checks: what the page caused and what it asked for, in all that was done.
  told.end = ({ errors, opened }) => {
    const asked = [...new Set(log)];
    told.report([
      ['no errors, and no request but for the page', !errors.length, [...new Set(errors)].slice(0, 5).join(' / ')],
      ['the server was asked for the page and for nothing else', asked.join() === HOME && log.length === opened,
        `${log.length} times, ${asked.join(', ')}`],
    ]);
    log.length = 0;
    return told.failures;
  };
  return told;
}

/// Reads what was typed, and tests one browser after the other.
export async function main(test) {
  const given = process.argv.slice(2);
  const option = given.indexOf('--pictures');
  const folder = option < 0 ? null : given.splice(option, 2)[1];
  const names = given.length ? given : ['chromium'];
  if (names.some((name) => !['chromium', 'firefox', 'webkit'].includes(name)) || (option >= 0 && !folder)) {
    console.error(`usage: node web/${basename(process.argv[1])} [--pictures FOLDER] [chromium|firefox|webkit ...]`);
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
}
