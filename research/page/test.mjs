// Opens index.html in Chromium and checks that it keeps its word, then takes four
// pictures into pictures/.
// usage: NODE_PATH="$(npm root -g)" node test.mjs [every|rest]     (no argument: both)
//   every   clicks every line of both records and compares what appears with the mark
//   rest    layout, keyboard, reduced motion, the visit, Corrow's scene, and the pictures
//           (with EXTRA=1, also x-*.png of the other states)
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
const { chromium } = createRequire(process.env.NODE_PATH + '/')('playwright');
const part = process.argv[2] ?? 'all';
const address = pathToFileURL('index.html').href;
const browser = await chromium.launch();
const laptop = { viewport: { width: 1280, height: 800 } };
const phone = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true };
let failures = 0;
const check = (name, ok, note = '') => {
  if (!ok) failures++;
  console.log(ok ? 'ok  ' : 'FAIL', name, note);
};
const extra = (page, name) => process.env.EXTRA && page.screenshot({ path: `pictures/x-${name}.png` });
const errors = [];
async function open(options) {
  const context = await browser.newContext(options);
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => ['error', 'warning'].includes(m.type()) && errors.push(m.text()));
  page.on('request', (r) => r.url() !== address && !r.url().startsWith('data:') && errors.push('request ' + r.url()));
  await page.goto(address);
  return page;
}

/// Clicks every line and reads the outcome off the screen: the words in the panel, the new ghost
/// row and its place. Nothing here looks at the engine's data except the text to compare with.
async function every(which) {
  const page = await open({ ...laptop, reducedMotion: 'reduce' });
  if (which === 'numbered') {
    await page.click("text=Take out Quill's whole visit");
    await page.click('text=Number the visits');
    await page.waitForSelector('[data-ghost=new]');
  }
  const result = await page.evaluate(async () => {
    const list = document.getElementById('rows');
    const tick = () => new Promise((r) => setTimeout(r, 4));
    const total = record.lines.length;
    const wrong = [];
    const seen = { rebuild: 0, notice: 0, vanish: 0 };
    for (let i = 0; i < total; i++) {
      // A line of the visit that is gone comes back first.
      if (!list.querySelector(`[data-line="${i}"]`)) document.querySelector('#acts button').click();
      const target = list.querySelector(`[data-line="${i}"]`);
      const mark = target.className.split(' ')[0];
      const text = target.querySelector('.words').textContent;
      target.firstChild.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }));
      for (let k = 0; k < 100 && (busy || list.querySelector(`[data-line="${i}"]`)); k++) await tick();
      const words = document.getElementById('words').textContent;
      const fresh = [...list.querySelectorAll('[data-ghost=new]')];
      const ghost = fresh[0]?.querySelector('.words').textContent;
      const outcome = !fresh.length && words.startsWith('It is gone, and I have nothing') ? 'vanish'
        : ghost === text && words.includes('I have written it back') ? 'rebuild'
        : ghost?.includes('?') && words.startsWith('Something is gone') ? 'notice' : 'unclear';
      const box = (fresh[0] ?? list.firstChild).getBoundingClientRect();
      const frame = list.parentElement.getBoundingClientRect();
      const inView = !fresh.length || (box.top >= frame.top && box.bottom <= frame.bottom);
      const left = list.querySelectorAll('[data-line]').length === total - 1;
      const old = list.querySelectorAll('[data-ghost=old]').length === 1;
      if (outcome !== mark || fresh.length > 1 || !inView || !left || !old || !words.includes('Prediction kept.')) {
        wrong.push([i + 1, mark, outcome, fresh.length, inView, left, old, text]);
      }
      seen[mark]++;
    }
    return { total, wrong, seen };
  });
  check(`${which}: every line clicked, outcome equals mark, ghost in view`, !result.wrong.length,
    JSON.stringify(result));
}
const sideways = (page) => page.evaluate(() => document.documentElement.scrollWidth > innerWidth || document.getElementById('rows').parentElement.scrollWidth > document.getElementById('rows').parentElement.clientWidth);
const words = (page) => page.evaluate(() => document.getElementById('say').innerText.replace(/\n+/g, ' / '));
const settled = (page) => page.waitForFunction(() => !busy).then(() => page.waitForTimeout(900));
const line = (page, text) => page.locator('#rows [data-line]', { hasText: text }).first().locator('button');

async function rest() {
  // Arrival, preview, removal, in both themes.
  for (const colorScheme of ['light', 'dark']) {
    const page = await open({ ...laptop, colorScheme, deviceScaleFactor: 2 });
    const first = await page.evaluate(() => {
      const seen = [...document.querySelectorAll('#rows li')].filter((e) => e.getBoundingClientRect().bottom <= innerHeight);
      return { rows: seen.length, vanish: seen.filter((e) => e.className === 'vanish').length, h1: getComputedStyle(document.querySelector('h1')).fontSize,
        panel: document.getElementById('say').getBoundingClientRect().bottom, row: document.querySelector('#rows button').offsetHeight };
    });
    check(`laptop ${colorScheme}: three losable lines on the first screen`, first.vanish >= 3, JSON.stringify(first));
    check(`laptop ${colorScheme}: no sideways scrolling`, !(await sideways(page)));
    await line(page, 'lamp: lit for Imber').hover();
    if (colorScheme === 'light') await page.screenshot({ path: 'pictures/laptop-light.png' });
    console.log('     preview:', await words(page));
    await page.evaluate(() => {
      addEventListener('click', () => { window.clicked = performance.now(); }, { capture: true, once: true });
      new MutationObserver(() => {
        if (document.querySelector('[data-ghost=new]:not([hidden])')) window.shown ??= performance.now();
      }).observe(document.getElementById('rows'), { subtree: true, childList: true, attributes: true, attributeFilter: ['hidden'] });
    });
    await line(page, 'put back').click();
    await page.waitForFunction(() => window.shown && !busy);
    const took = await page.evaluate(() => shown - clicked);
    check(`laptop ${colorScheme}: ghost starts within 700 ms`, took < 700 && took > 350, `${took.toFixed(0)} ms`);
    await settled(page);
    console.log('     removed:', await words(page));
    check('focus is on the ghost', await page.evaluate(() => document.activeElement.parentElement.dataset.ghost === 'new'));
    if (colorScheme === 'dark') await page.screenshot({ path: 'pictures/laptop-dark.png' });
    await page.click('text=How could you know?');
    console.log('     how:', await words(page));
    await page.context().close();
  }
  // The visit, without and with numbers.
  const page = await open({ ...laptop, deviceScaleFactor: 2 });
  await page.click("text=Take out Quill's whole visit");
  await settled(page);
  check('whole visit: nothing new appears', (await page.locator('[data-ghost=new]').count()) === 0);
  console.log('     visit:', await words(page));
  await page.click('text=Number the visits');
  await settled(page);
  const ghost = page.locator('[data-ghost=new]');
  check('numbered visit: one ghost, in view', (await ghost.count()) === 1 && (await ghost.isVisible()), await ghost.innerText());
  const box = await ghost.boundingBox();
  check('numbered ghost inside the window', box.y > 60 && box.y + box.height < 800, JSON.stringify(box));
  console.log('     numbered:', await words(page));
  await page.screenshot({ path: 'pictures/visit.png' });
  await page.click('text=Put everything back');
  // Corrow.
  await page.click('text=Missing before you came.');
  await page.waitForTimeout(900);
  const old = await page.locator('[data-ghost=old]').boundingBox();
  check("Corrow's line is in view", old.y > 60 && old.y + old.height < 800);
  console.log('     corrow:', await words(page));
  for (const q of ['Who is Corrow?', 'What was on disc 001?', 'Where is it now?']) {
    await page.click(`text=${q}`);
    console.log('     answer:', await words(page));
  }
  await extra(page, 'corrow');
  await page.context().close();

  // Keyboard alone.
  const keys = await open(laptop);
  let tabs = 0;
  do { await keys.keyboard.press('Tab'); tabs++; } while (!(await keys.evaluate(() => !!document.activeElement.closest('#rows'))) && tabs < 20);
  const walked = await keys.evaluate(() => document.querySelectorAll('#rows [tabindex="0"]').length);
  check('the record is one tab stop', walked === 1, `${tabs} tabs to reach it`);
  const total = await keys.locator('#rows li').count();
  const reached = new Set();
  let hidden = 0;
  for (let k = 0; k < total; k++) {
    const [at, seen] = await keys.evaluate(() => {
      const li = document.activeElement.parentElement;
      const b = li.getBoundingClientRect(), f = li.closest('section').getBoundingClientRect();
      return [[...li.parentElement.children].indexOf(li), b.top >= f.top - 1 && b.bottom <= f.bottom + 1];
    });
    reached.add(at);
    if (!seen) hidden++;
    await keys.keyboard.press('ArrowDown');
  }
  check('every row reached with the arrow keys, always in view', reached.size === total && !hidden, `${reached.size} of ${total}`);
  await keys.keyboard.press('Home');
  for (let k = 0; k < 3; k++) await keys.keyboard.press('ArrowDown');
  await keys.keyboard.press('Enter');
  await settled(keys);
  check('Enter removes, focus on the ghost', await keys.evaluate(() => document.activeElement.parentElement.dataset.ghost === 'new'), await words(keys));
  await keys.keyboard.press('z');
  check('Z puts it back', (await keys.locator('[data-line]').count()) === 339);
  await keys.keyboard.press('g');
  check('G goes to the missing line', (await words(keys)).includes('You did not remove this'));
  await keys.keyboard.press('Escape');
  check('Escape closes it', (await words(keys)).startsWith('Choose a line.'), await words(keys));
  await keys.keyboard.press('Home');
  await keys.keyboard.press('Delete');
  await settled(keys);
  check('Delete removes, focus on the next row', await keys.evaluate(() => document.activeElement.parentElement.dataset.line === '1'));

  // Phone.
  for (const colorScheme of ['light', 'dark']) {
    const p = await open({ ...phone, colorScheme, deviceScaleFactor: 2 });
    const layout = await p.evaluate(() => ({ list: document.getElementById('rows').getBoundingClientRect().top | 0,
      sheet: document.getElementById('say').getBoundingClientRect().top | 0,
      lowest: Math.min(...[...document.querySelectorAll('#rows button')].map((b) => b.offsetHeight)) }));
    check(`phone ${colorScheme}: no sideways scrolling, rows 44 px`, !(await sideways(p)) && layout.lowest >= 44, JSON.stringify(layout));
    if (colorScheme === 'light') await extra(p, 'phone-arrival');
    await line(p, 'heard').tap();
    check(`phone ${colorScheme}: the first tap only previews`, (await p.locator('[data-line]').count()) === 339);
    await p.waitForTimeout(100);
    await extra(p, 'phone-preview');
    await p.click('text=Remove it');
    await settled(p);
    const g = await p.locator('[data-ghost=new]').boundingBox();
    const top = await p.evaluate(() => document.getElementById('say').getBoundingClientRect().top);
    check(`phone ${colorScheme}: ghost above the sheet`, g.y >= 0 && g.y + g.height <= top, JSON.stringify([g.y, g.height, top]));
    if (colorScheme === 'light') await p.screenshot({ path: 'pictures/phone.png' });
    await p.click("text=Take out Quill's whole visit");
    await settled(p);
    await p.click('text=Number the visits');
    await settled(p);
    const v = await p.locator('[data-ghost=new]').boundingBox();
    const top2 = await p.evaluate(() => document.getElementById('say').getBoundingClientRect().top);
    check(`phone ${colorScheme}: numbered ghost above the sheet`, v.y >= 0 && v.y + v.height <= top2, JSON.stringify([v.y, v.height, top2]));
    check(`phone ${colorScheme}: still no sideways scrolling`, !(await sideways(p)));
    await extra(p, 'phone-visit');
    await p.context().close();
  }
  // Reduced motion: no pause and no animation.
  const calm = await open({ ...laptop, reducedMotion: 'reduce' });
  const t = await calm.evaluate(async () => {
    const start = performance.now();
    document.querySelector('[data-line="6"] button').click();
    while (!document.querySelector('[data-ghost=new]:not([hidden])')) await new Promise((r) => setTimeout(r, 1));
    return [performance.now() - start, document.getAnimations().length];
  });
  check('reduced motion: final state at once, nothing moves', t[0] < 100 && t[1] === 0, `${t[0].toFixed(0)} ms, ${t[1]} animations`);
  // Between phone and laptop.
  const tablet = await open({ viewport: { width: 820, height: 1100 } });
  check('820 px: no sideways scrolling', !(await sideways(tablet)));
  await extra(tablet, 'tablet');
}

if (part !== 'rest') await Promise.all([every('plain'), every('numbered')]);
if (part !== 'every') await rest();
check('no console errors and no requests', !errors.length, errors.join('; '));
await browser.close();
console.log(failures ? `${failures} FAILED` : 'all passed');
process.exit(failures ? 1 : 0);
