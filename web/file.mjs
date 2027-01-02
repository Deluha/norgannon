// Opens files of a visitor's in the page and tests what it says of them. CI runs this.
//
// usage: node web/file.mjs [--pictures FOLDER] [chromium|firefox|webkit ...]
//
// Without a name, only Chromium. The page must have been built: node web/build.mjs.
// --pictures also saves what the states look like, for a person to read.
//
// It believes two things only: what can be seen on the screen, and what the real command says of the
// same bytes. When a line is removed on the page, the test takes the same line out of the file and asks
// the command. The sentences below are typed from docs/page.md section 5, or from the page where it
// says more, and not taken from plain.js, so that neither can change alone.
//
// PAGE=folder tests another copy of web/dist, NOR=file another command, and ONLY=part,part only some
// parts. That is how this test itself was tested.
import { execFile } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { gzipSync } from 'node:zlib';
import { DIST, bring, contrasts, each, main, opener, reporter, tooWide, until } from './browser.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const NOR = resolve(process.env.NOR ?? join(ROOT, 'target', 'release', process.platform === 'win32' ? 'nor.exe' : 'nor'));
const TEMP = mkdtempSync(join(tmpdir(), 'nor-page-'));
process.on('exit', () => rmSync(TEMP, { recursive: true, force: true }));

// ---- What the page must say ----

const figure = (n) => String(n).replace(/\B(?=(\d{3})+$)/g, ',');
/// A reason of the command, as the page writes it: a sentence begins with a capital letter.
/// It writes `...` for the {?} of the command, and speaks of itself as `I`.
const plainly = (text) => text.replaceAll('{?}', '...').replaceAll('nor would', 'I would');
const sentence = (why) => plainly(why).replace(/^./u, (c) => c.toUpperCase());
/// `This rests on line 7.`, `lines 7 and 8.`, `lines 7, 8 and 9.`
const restsOn = (lines) => {
  const all = lines.map(figure);
  return all.length === 1 ? `This rests on line ${all[0]}.` : `This rests on lines ${all.slice(0, -1).join(', ')} and ${all.at(-1)}.`;
};
const counted = (n, what) => `${figure(n)} ${what}${n === 1 ? '' : 's'}`;
const SAYS = {
  open: ['Open a log or CSV.', 'Drop a file here, choose one, or paste text.'],
  stays: 'It stays in this tab. This page sends nothing, and your browser blocks every usual way to try. Disconnect first if you would rather check than trust.',
  missing: (n, what) => `${counted(n, what)} ${n === 1 ? 'looks' : 'look'} missing.`,
  none: 'Nothing looks missing.',
  odd: (n) => `Nothing looks missing, but ${n === 1 ? 'one thing is' : `${figure(n)} things are`} unusual.`,
  covers: (share, what) => `That covers the ${share} of ${what}s I can defend. I cannot speak for the rest.`,
  clue: 'A report is a clue, not proof. Look around the place first: the line may be there in another form, or was never due.',
  nothing: 'I found no habit strong enough to use.',
  silence: 'I cannot defend any line of this file, so my silence means nothing here.',
  short: 'This is short. Most habits need twenty examples or more.',
  csv: (n) => `Read as CSV with ${counted(n, 'column')}. The first row is a header.`,
  asLines: 'Read as plain lines instead',
  asTable: 'Read as a table instead',
  only: 'nor reads one file at a time. This is the first one.',
  rest: 'Choose a line.',
  found: 'You did not remove this. I expected it here and did not find it.',
  uncounted: 'It may just fall outside the file, so I do not count it.',
  header: 'This is the header. It names the columns, so it stays.',
  copied: 'Copied. It is the same text that the command prints.',
};
const KEY = { full: 'I would put it back.', half: 'I would notice.', empty: 'I would never know.' };
const LABEL = { full: 'put back', half: 'noticed, but not every word', empty: 'not noticed' };
const PREVIEW = {
  full: 'Remove this and I would put it back, all but the exact time.',
  half: 'Remove this and I would know it was gone, but not all it said.',
  empty: 'Remove this and I would never know.',
  row: 'Remove this and I would put it back.',
};
const REMOVED = {
  full: (n) => `You removed line ${figure(n)}. I have put it back, all but the exact time.`,
  half: (n) => `You removed line ${figure(n)}. I know that something is gone, but not all it said.`,
  empty: (n) => `You removed line ${figure(n)}, and I have nothing to say. I would never know.`,
  row: (n) => `You removed line ${figure(n)}. I have put it back.`,
  uncounted: (n) => `You removed line ${figure(n)}. One may be missing there, but I do not count it.`,
  better: (n) => `You removed line ${figure(n)}. I noticed, although I had not promised it.`,
};
const KEPT = {
  full: 'The mark was right.',
  half: 'A question mark is a part I cannot know. The mark was right.',
  empty: 'The mark was right.',
  uncounted: 'It stands at the edge of the file. I need something on both sides. The mark was right.',
  better: 'A mark promises the least that I would do.',
};
const NEXT = 'Remove another and this one goes back first. Your file is untouched.';
const TROUBLE = {
  binary: ['This does not look like text.', 'Compressed files need unpacking first.'],
  large: ['This page stops at 50 MB.', 'The command goes further.'],
  empty: ['This file is empty.', 'There is no line in it to learn from.'],
  stopped: ['The engine stopped.', 'Your file is untouched and went nowhere. The command may manage it.'],
  without: ['This needs WebAssembly, which this browser has not started.', 'The command-line tool does the same job.'],
};
const COMMAND = 'cargo install --git https://github.com/deluha/norgannon norgannon\nnor yourfile.log';
const PUT_BACK = 'Put it back';
const SAMPLE = 'Back to the sample';
const COPY = 'Copy the report';
const PICTURE = 'Show the picture';
const LARGEST = 50_000_000;
const DRAWN = 2000;

// ---- The files. All of them are invented ----

const pad = (n, width = 2) => String(n).padStart(width, '0');
const clock = (second) => `2026-03-02 ${pad(Math.floor(second / 3600) + 6)}:${pad(Math.floor(second / 60) % 60)}:${pad(second % 60)}`;
/// Jobs that begin and end, two lines each. `words` writes one line of a job. The lines `without` are
/// left out, counted from 0.
function jobs(count, without, words = (job, isEnd) => `job ${job} ${isEnd ? 'done' : 'started'}`, end = '\n') {
  const gone = new Set(without);
  const lines = [];
  for (let n = 0; n < 2 * count; n++) {
    if (!gone.has(n)) lines.push(`${clock(n)} ${words(1000 + Math.floor(n / 2), n % 2 === 1, n)}${end}`);
  }
  return lines.join('');
}
/// A table with one row for each shop and day.
function table(days, shops, without, cells) {
  const rows = ['day,shop,note\n'];
  for (let day = 1; day <= days; day++) {
    for (let shop = 1; shop <= shops; shop++) {
      if (!without.some(([d, s]) => d === day && s === shop)) rows.push(`2026-01-${pad(day)},shop ${shop},${cells(day, shop)}\n`);
    }
  }
  return rows.join('');
}
const wide = (text, isLittle) => {
  const bytes = Buffer.from(`\ufeff${text}`, 'utf16le');
  return isLittle ? bytes : bytes.swap16();
};
const EVIL = ['open <script>window.hacked = 1</script><b>x</b>', 'shut <img src=x onerror="window.hacked=1"> \u202egol.\u2066 \x07\x1b]0;evil\x07 \u200b&amp;'];
const shuffled = (text) => {
  const [head, ...rows] = String(text).trimEnd().split('\n');
  const turn = (row) => [...row].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) % 99991, 7);
  return `${[head, ...rows.sort((a, b) => turn(a) - turn(b) || (a < b ? -1 : 1))].join('\n')}\n`;
};
const MADE = {
  'colours.log': jobs(300, [101], (job, isEnd) => `\x1b[3${isEnd ? 2 : 6}mINFO\x1b[0m job ${job} ${isEnd ? 'done' : 'started'}`, '\r\n'),
  'little.log': wide(jobs(300, [101], (job, isEnd) => `caf\u00e9 ${job} ${isEnd ? 'schlie\u00dft' : '\u00f6ffnet'}`), true),
  'big.log': wide(jobs(300, [101], (job, isEnd) => `caf\u00e9 ${job} ${isEnd ? 'schlie\u00dft' : '\u00f6ffnet'}`, '\r\n'), false),
  'notes.csv': table(30, 10, [[5, 6]], (day, shop) => ((day + shop) % 3 ? '"late"' : '"two\nlines, \n""more"""')),
  'grid.csv': table(30, 20, [[5, 6], [17, 3]], (day, shop) => (day * 7 + shop * 13) % 90),
  // The same rows in no order at all. Then nobody can say where a missing one belongs.
  'shuffled.csv': shuffled(table(30, 20, [[5, 6], [17, 3]], (day, shop) => (day * 7 + shop * 13) % 90)),
  'numbers.log': Array.from({ length: 1900 }, (_, n) => n + 1).filter((n) => n !== 1500 && !(n > 700 && n < 780))
    .map((n) => `${n} the ${['red', 'blue', 'grey'][(n * n) % 3]} light ${n % 7 ? 'went on' : 'went off'}\n`).join(''),
  'months.csv': `day,shop,sold\n${Array.from({ length: 61 }, (_, n) => n).flatMap((n) => Array.from({ length: 20 }, (_, shop) =>
    `2026-${n < 31 ? '01' : '03'}-${pad((n % 31) + 1)},${shop + 1},${(n * 31 + shop * 17) % 97}\n`)).join('')}`,
  // The same words everywhere, missing here and there, and once for two hours. What goes missing far
  // away must not be taken for the line that was removed.
  'ticks.log': Array.from({ length: 900 }, (_, n) => [
    (n * n) % 89 === 4 || (n > 500 && n < 620) ? '' : `2026-01-01 ${pad(Math.floor(n / 60))}:${pad(n % 60)}:00 tick ok\n`,
    (n * 7919) % 11 < 2 ? `2026-01-01 ${pad(Math.floor(n / 60))}:${pad(n % 60)}:00 mail ${(n * 7919) % 9973} came\n` : '',
  ].join('')).join(''),
  'hostile.log': jobs(300, [101], (job, isEnd) => `${EVIL[Number(isEnd)]} job ${job}`),
  'broken.log': Buffer.from(jobs(300, [101], (job, isEnd) => `job\xff ${job} ${isEnd ? 'done' : 'started'}`), 'latin1'),
  'zero.log': `${jobs(300, [101])}x\0y\n`,
  'five-million.log': `${jobs(300, [101])}${'long '.repeat(1_000_000)}\n${clock(700)} the end\n`,
  'wide.log': jobs(60, [101], (job, isEnd) => `${(isEnd ? 'w' : 'm').repeat(30_000)} job ${job} ${isEnd ? 'done' : 'started'}`),
  'half.log': 'one line, and no end of it',
  'blank.log': '\n\n\n',
  'long.log': jobs(9200, Array.from({ length: 250 }, (_, n) => 72 * (n + 1) + 1)),
};
const bytesOf = (content) => (Buffer.isBuffer(content) ? content : Buffer.from(content, 'utf8'));
const made = (name) => ({ name, bytes: bytesOf(MADE[name]) });
const stored = (path) => ({ name: path.split('/').at(-1), bytes: readFileSync(join(ROOT, path)) });

// ---- The command ----

let runs = 0;
/// What the command prints about these bytes, in a folder of their own.
function command({ name, bytes }, ...flags) {
  const folder = join(TEMP, String(++runs));
  mkdirSync(folder);
  writeFileSync(join(folder, name), bytes);
  return new Promise((done, fail) => {
    execFile(NOR, [name, ...flags], { cwd: folder, maxBuffer: 2 ** 30 }, (error, out, problem) => {
      rmSync(folder, { recursive: true });
      if (error && ![1, 2].includes(error.code)) fail(error);
      else done({ code: error?.code ?? 0, out, problem });
    });
  });
}

const MARK = { rebuild: 'full', notice: 'half', vanish: 'empty' };
/// Everything the command says: its screen, its JSON, and a mark and a text for each line.
async function ask(file, ...flags) {
  const [screen, json, audit] = await Promise.all([[], ['--json', '--audit'], ['--audit']].map((more) => command(file, ...flags, ...more)));
  if (screen.code === 2) return { problem: screen.problem };
  const lines = audit.out.split('\n').slice(0, -1).map((line) => line.match(/^(rebuild|notice|vanish) +(\d+)  ?(.*)$/));
  return {
    screen: screen.out,
    found: JSON.parse(json.out),
    marks: lines.map(([, fate]) => MARK[fate]),
    texts: lines.map(([, , , text]) => text),
    shares: Object.keys(MARK).map((fate) => screen.out.match(new RegExp(`^  ${fate} +((?:under |over )?\\d+%) `, 'm'))?.[1] ?? (fate === 'vanish' ? '100%' : '0%')),
    groups: screen.out.split('\n').filter((line) => line.startsWith('If every ')),
  };
}

/// Control and direction-changing characters as the command writes them.
const visible = (text) => text.replace(/[\0-\x1f\x7f]/g, (c) => `\\x${pad(c.charCodeAt(0).toString(16))}`)
  .replace(/[\x80-\x9f\p{Cf}\p{Zl}\p{Zp}]/gu, (c) => `\\u{${c.codePointAt(0).toString(16)}}`);

/// The missing lines of one answer. `after` turns a line number of a copy into one of the file.
function missingOf({ reports }, lines, after = (line) => line) {
  return reports.flatMap((report) => report.absent.map((absent) => ({
    code: report.code,
    by: report.by,
    label: { missing: 'missing', unusual: 'unusual', edge: 'not counted' }[report.label],
    text: absent.numbers ? absent.numbers.join(' to ') : absent.until ? absent.until
      : visible(absent.parts.map((part) => (part.unknown ? '?' : part.fixed ?? part.value)).join('')),
    many: absent.steps ?? (absent.numbers ? absent.numbers[1] - absent.numbers[0] + 1 : report.count ? 1 : 0),
    at: after(absent.likely),
    place: absent.place,
    time: absent.time,
    isSilence: report.silent_ms !== undefined,
    isNowhere: !!absent.steps && absent.place[0] === 0 && absent.place[1] === lines + 1,
  })));
}

/// Where each line begins and ends, in bytes. In UTF-16 a line end is two bytes.
function cut(bytes, first, last) {
  const isWide = (bytes[0] === 0xff && bytes[1] === 0xfe) || (bytes[0] === 0xfe && bytes[1] === 0xff);
  if (!isWide) {
    const lines = bytes.toString('latin1').split(/(?<=\n)/);
    return Buffer.from(lines.filter((_, n) => n + 1 < first || n + 1 > last).join(''), 'latin1');
  }
  const isLittle = bytes[0] === 0xff;
  const text = (isLittle ? bytes : Buffer.from(bytes).swap16()).toString('utf16le').slice(1);
  return wide(text.split(/(?<=\n)/).filter((_, n) => n + 1 < first || n + 1 > last).join(''), isLittle);
}

// ---- Reading the screen. These functions run inside the page ----

/// Everything a visitor can see that matters here, as text, because Playwright takes long over
/// thousands of small objects.
function look() {
  const isShown = (el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility === 'visible';
  const markOf = (el) => {
    if (el.innerText.trim()) return '+';
    const style = getComputedStyle(el);
    if (style.visibility !== 'visible') return 'none';
    if (style.borderTopStyle === 'dotted') return 'empty';
    if (style.borderTopStyle !== 'solid') return 'odd';
    if (style.backgroundImage !== 'none') return 'half';
    return /^rgba\(.*, 0\)$|^transparent$/.test(style.backgroundColor) ? 'odd' : 'full';
  };
  const isSeen = (el) => {
    const { left, right, top, bottom } = el.getBoundingClientRect();
    return [left + 6, right - 6].every((x) => [top + 2, Math.min(bottom - 2, top + 24)].every((y) => el.contains(document.elementFromPoint(x, y))));
  };
  const texts = (where, what) => [...document.querySelectorAll(`${where} :is(${what})`)].filter(isShown).map((el) => el.innerText.trim());
  const focus = document.activeElement;
  return JSON.stringify({
    title: [...document.querySelectorAll('h1')].filter(isShown).map((el) => el.innerText).join(' | '),
    about: texts('#mine', 'p'),
    notes: texts('dialog[open]', 'h2, p'),
    shell: texts('#mine', 'pre').join(),
    found: [...document.querySelectorAll('#mine .found li')].map((el) => Object.fromEntries(
      [['place', '.place'], ['text', '.words'], ['label', 'em'], ['why', '.why']].map(([name, at]) => [name, el.querySelector(at).textContent]))),
    key: [...document.querySelectorAll('#mine .key li')].map((el) => ({
      mark: markOf(el.firstElementChild), words: el.children[1].innerText, share: el.children[2].innerText })),
    acts: texts('#mine', 'button').filter((text) => !/Why/.test(text)),
    rows: [...document.querySelectorAll('#rows > li')].filter(isShown).map((el) => {
      const row = el.querySelector('button');
      if (!row) return { skip: Number(el.innerText.match(/^([\d,]+) lines? not shown$/)?.[1].replaceAll(',', '')) };
      const hasFocus = row === focus;
      return {
        mark: markOf(row.children[0]), line: Number(row.children[1].textContent) || 0, text: row.children[2].textContent,
        note: el.querySelector('em')?.innerText ?? '', label: row.getAttribute('aria-label'), hasFocus, isSeen: hasFocus && isSeen(el),
      };
    }),
    words: texts('#say', 'p').join(' '),
    small: texts('#say', 'small'),
    buttons: texts('#say', 'button'),
    live: document.querySelector('#live').textContent,
    focus: focus === document.body ? 'nothing' : focus.closest('#rows') ? 'a row' : focus.id || focus.innerText.slice(0, 40),
    isOpen: !!document.querySelector('dialog[open]'),
    disc: document.querySelector('#my-disc')?.getAttribute('aria-label') ?? '',
  });
}

/// How well the words stand out that an empty field shows. They are no text of the page, so the walk
/// over all texts misses them. A canvas turns whatever name a browser has for a colour into numbers.
function hints() {
  const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 });
  const pen = canvas.getContext('2d', { willReadFrequently: true });
  const paint = (colour, opacity) => {
    pen.globalAlpha = opacity;
    pen.fillStyle = colour;
    pen.fillRect(0, 0, 1, 1);
    return [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3);
  };
  const light = (rgb) => rgb.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  return [...document.querySelectorAll('[placeholder]')].filter((el) => el.getClientRects().length && !el.value).map((el) => {
    const { color, opacity } = getComputedStyle(el, '::placeholder');
    const under = paint(getComputedStyle(el).backgroundColor, 1);
    const over = paint(color, Number(opacity));
    const [one, two] = [light(over), light(under)].sort((x, y) => y - x);
    return { ratio: (one + 0.05) / (two + 0.05), text: el.placeholder, kind: `${over} on ${under}` };
  });
}

// ---- Small helpers ----

const see = async (page) => JSON.parse(await page.evaluate(look));
const button = (page, name) => page.getByRole('button', { name, exact: typeof name === 'string' });
const press = (page, name) => button(page, name).click();
/// Presses a button as a keyboard does, which every browser treats alike.
const enter = async (page, name) => {
  await button(page, name).focus();
  await page.keyboard.press('Enter');
};
const isReal = (row) => !!row.line;
const isGhost = (row) => row.mark === '+';

/// The page is done with a file: its heading has the focus, and no longer says that it reads.
const isDone = (page) => until(page, () => {
  const title = document.querySelector('#my-title');
  return title && document.activeElement === title && !title.textContent.startsWith('Reading');
});
const saying = (page, words) => until(page, (start) => document.querySelector('#say p')?.innerText.startsWith(start), words);

/// Gives the page a file, as the browser's own window for choosing one does.
async function give(page, { name, bytes, path }) {
  await page.setInputFiles('#file', path ?? { name, mimeType: 'text/plain', buffer: bytes });
  // A browser without a fast way for WebAssembly may take a while over a table, above all beside others.
  const start = Date.now();
  while (!await isDone(page)) {
    if (Date.now() - start > 60_000) throw new Error(`${name}: the page was never done with it: ${await page.evaluate(() => document.querySelector('#mine').innerText.slice(0, 200))}`);
  }
  return see(page);
}

/// An event of the clipboard or of dragging, with files or text in it. A script cannot make a real one
/// with content in every browser, so what it carries is put in by hand.
function carry([kind, where, files, text]) {
  const held = new DataTransfer();
  for (const [name, content] of files) held.items.add(new File([content], name));
  if (text) held.setData('text/plain', text);
  const event = new Event(kind, { bubbles: true, cancelable: true });
  Object.defineProperty(event, kind === 'paste' ? 'clipboardData' : 'dataTransfer', { value: held });
  document.querySelector(where).dispatchEvent(event);
  return event.defaultPrevented;
}

/// Compares two lists of what is missing: what the screen shows, and what the command reported.
/// Lines of one kind that stand in one place may share a row. Then the row must count them.
function compareMissing(rows, due) {
  const wrong = [];
  const left = due.filter((one) => !one.isNowhere).map((one) => ({ ...one }));
  let at = 0;
  let before = null;
  for (const row of rows) {
    if (row.skip) at += row.skip;
    if (row.line) at = row.line;
    if (!isGhost(row)) {
      before = null;
      continue;
    }
    const [, text, many] = row.text.match(/^(.*?)(?: \(([\d,]+) (?:lines?|rows?|steps?)\)| \(silent for [\d,]+ \w+\))?$/s);
    const isSilent = / \(silent for [\d,]+ \w+\)$/.test(row.text);
    let count = many ? Number(many.replaceAll(',', '')) : 1;
    const long = text.match(/^(.*) \.\.\. and ([\d,]+) more characters$/s);
    const isSame = (one) => (long ? long[1].includes(one.text.slice(0, 1900)) && Number(long[2].replaceAll(',', '')) < one.text.length : text === one.text || text.endsWith(` ${one.text}`));
    const fits = (one) => one.at === at && one.label === row.note && isSame(one);
    const mine = left.filter(fits);
    if (!mine.length) {
      wrong.push(`"${row.text}" (${row.note}) after line ${at} is not what the command says`);
      continue;
    }
    for (const one of mine) {
      if (count <= 0 && one.many) break;
      count -= one.many;
      left.splice(left.indexOf(one), 1);
    }
    if (isSilent !== mine[0].isSilence) wrong.push(`"${row.text}" after line ${at} ${isSilent ? 'is called silent, and no clock stopped there' : 'is a clock that stopped, and is not called silent'}`);
    if (count !== 0 && mine[0].many) wrong.push(`"${row.text}" after line ${at}: counts ${many ?? 1}`);
    // The moments that are shown are those of the command.
    const [early, late] = [mine[0].time?.[0], mine.at(-1).time?.[1]].map((time) => time?.match(/\d\d:\d\d(:\d\d)?/)[0]);
    const when = text.slice(0, text.indexOf(mine[0].text.slice(0, 1900)));
    if (early && !(when.includes(early) && when.includes(late))) wrong.push(`"${row.text}": the command says ${early} to ${late}`);
    if (before && mine[0].time && before.time && before.time[0] > mine[0].time[0] && before.time[1] > mine[0].time[1]) {
      wrong.push(`"${row.text}" stands after "${before.text}", and happened before it`);
    }
    before = mine[0];
    if (row.label !== `${row.note[0].toUpperCase()}${row.note.slice(1)}, ${at ? `after line ${figure(at)}` : 'before the first line'}: ${row.text}` && row.text.length < 300) {
      wrong.push(`reads "${row.label}"`);
    }
  }
  if (left.length) wrong.push(`not shown: ${left.slice(0, 3).map((one) => `"${one.text}" after line ${one.at}`).join(', ')}`);
  return wrong;
}

/// Everything that is on the screen of an open file, against what the command says of it.
function compare(seen, said, { name, isFirst = false, isPasted = false }) {
  const wrong = [];
  const due = (what, is, want) => JSON.stringify(is) !== JSON.stringify(want) && wrong.push(`${what}: "${is}", not "${want}"`);
  const { found, shares } = said;
  const what = found.format === 'csv' ? 'row' : 'line';
  const missing = missingOf(found, found.lines);
  const isNothing = shares[2] === '100%' && !found.reports.length;
  const odd = found.reports.filter(({ label }) => label === 'unusual').length;
  due('heading', seen.title, found.missing ? SAYS.missing(found.missing, what) : isNothing ? SAYS.nothing : odd ? SAYS.odd(odd) : SAYS.none);
  due('announced', seen.live, seen.title);
  due('first line', seen.about[0], `${isPasted ? 'pasted text' : name}, ${counted(found.lines, 'line')}`);
  const is = (text, isDue) => seen.about.includes(text) !== isDue && wrong.push(`${isDue ? 'does not say' : 'says'} "${text}"`);
  is(SAYS.silence, isNothing);
  is(SAYS.clue, found.missing > 0 || odd > 0);
  is(SAYS.short, found.lines < 50);
  is(SAYS.only, isFirst);
  // What is left of a hundred, in the words that the command has for very little and very much.
  const rest = { 'under 1%': 'over 99%', 'over 99%': 'under 1%' }[shares[2]] ?? `${100 - parseInt(shares[2], 10)}%`;
  const covers = seen.about.filter((text) => text.startsWith('That covers'));
  due('covers', covers, !found.missing && !isNothing && !odd ? [SAYS.covers(rest, what)] : []);
  due('table', seen.about.filter((text) => text.startsWith('Read as CSV')), found.table ? [SAYS.csv(found.table.columns.length)] : []);
  due('asks', seen.about.includes(`If any one ${what} were deleted:`), true);
  due('key', seen.key.map(({ mark, words, share }) => [mark, words, share].join()), Object.keys(KEY).map((mark, n) => [mark, KEY[mark], shares[n]].join()));
  due('groups', seen.about.filter((text) => text.startsWith('If every ')), said.groups.map(plainly));
  due('disc', seen.disc, `Disc of ${counted(found.lines, 'line')}. If one were deleted: ${shares[0]} put back, ${shares[1]} noticed, ${shares[2]} never known.`);
  due('entries', seen.found.length, Math.min(found.reports.length, 200));
  let from = 0;
  for (const [n, entry] of seen.found.entries()) {
    const report = found.reports[n];
    const first = missing[from];
    from += report.absent.length;
    const place = first.isNowhere ? 'in no one place' : first.at ? `after line ${figure(first.at)}` : 'before the first line';
    const counts = Number(entry.text.match(/and ([\d,]+) more like it$/)?.[1].replaceAll(',', '') ?? 0)
      + Number(entry.text.match(/\(([\d,]+) (?:line|row|step)s?\)/)?.[1].replaceAll(',', '') ?? (report.count ? 1 : 0));
    if (entry.place !== place || entry.label !== first.label || entry.why !== 'Why' || !entry.text.includes(first.text.slice(0, 200)) || counts !== report.count) {
      wrong.push(`entry ${n + 1}: ${JSON.stringify(entry).slice(0, 300)}, not ${place}, ${first.label}, ${first.text.slice(0, 200)}, ${report.count}`);
    }
  }
  wrong.push(...compareRows(seen, said, missing));
  return wrong;
}

/// The lines of the file on the screen, their marks, and what is missing between them.
function compareRows({ rows, about }, { found, marks, texts }, missing, gone = [0, 0]) {
  const wrong = [];
  const lines = rows.filter(isReal);
  const places = missing.filter((one) => !one.isNowhere);
  const isWhole = lines.length + gone[1] - gone[0] + (gone[0] ? 1 : 0) === found.lines;
  if (rows.length > DRAWN + 250 || rows.filter((row) => !row.skip).length > DRAWN) wrong.push(`${rows.length} rows are drawn`);
  let at = 0;
  let isAside = false;
  for (const row of rows) {
    if (isGhost(row)) continue;
    if (gone[0] && at === gone[0] - 1) at = gone[1];
    if (row.skip) {
      at += row.skip;
      continue;
    }
    at += 1;
    const text = texts[at - 1];
    isAside = row.mark === 'none';
    if (row.line !== at) wrong.push(`line ${row.line} stands where line ${at} should`);
    else if (isAside ? found.format !== 'csv' : row.mark !== marks[at - 1]) wrong.push(`line ${at} is marked ${row.mark}, not ${marks[at - 1]}`);
    else if (text.length <= DRAWN ? row.text !== text : !row.text.startsWith(text.slice(0, 1900))) wrong.push(`line ${at} reads "${row.text.slice(0, 200)}", not "${text.slice(0, 200)}"`);
    else if (text.length < 300 && row.label !== `Line ${at}: ${text}${isAside ? '' : `. If removed: ${LABEL[row.mark]}.`}`) wrong.push(`line ${at} is read as "${row.label}"`);
    if (wrong.length > 4) return wrong;
  }
  if (gone[0] && at === gone[0] - 1) at = gone[1];
  if (at !== found.lines) wrong.push(`${at} of ${found.lines} lines are drawn or said not to be`);
  if (!isWhole && !about.some((text) => text.startsWith('The file is long, so only some of it is drawn here: '))) wrong.push('does not say that only some lines are drawn');
  const some = about.join(' ').match(/the lines around the first ([\d,]+) of ([\d,]+) gaps/);
  if (some) {
    const drawn = rows.filter(isGhost).length;
    if (Number(some[1].replaceAll(',', '')) !== drawn || Number(some[2].replaceAll(',', '')) !== places.length) wrong.push(`says "${some[0]}", and ${drawn} of ${places.length} are drawn`);
    return wrong;
  }
  return [...wrong, ...compareMissing(rows, missing)];
}

// ---- One browser ----

async function test(name, browser, folder) {
  const browsing = opener(name, browser);
  const { open } = browsing;
  const told = reporter(name);
  const still = { reducedMotion: 'reduce' };
  const quote = (wrong) => wrong.slice(0, 4).map((one) => `\n       ${one.slice(0, 600)}`).join('');

  /// Points at a row that is drawn, by its line, as the mouse of a visitor does.
  const slants = new WeakMap();
  async function point(page, line) {
    const slant = ((slants.get(page) ?? 0) + 1) % 4;
    slants.set(page, slant);
    const at = await page.evaluate((n) => [...document.querySelectorAll('#rows > li:not([hidden])')]
      .findIndex((el) => el.querySelector('time')?.textContent === String(n)), line);
    await toTop(page);
    // Firefox may put a scroller back to where it was a moment ago, so this looks where the pointer is.
    for (let tries = 1; ; tries++) {
      const place = await page.evaluate(bring, [at, 'middle', slant]);
      await page.mouse.move(place.x, place.y);
      const isThere = await page.evaluate(([{ x, y }, n]) => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(() =>
        done(document.elementFromPoint(x, y)?.closest('li')?.querySelector('time')?.textContent === String(n)))); }), [place, line]);
      if (isThere || tries === 3) return place;
    }
  }
  /// Playwright may have scrolled the page around the frame to reach a button. Places count from its top.
  const toTop = (page) => page.around.evaluate(() => scrollTo({ top: 0, behavior: 'instant' }));
  const isDrawn = (page, line) => page.evaluate((n) => [...document.querySelectorAll('#rows time')].some((el) => el.textContent === String(n)), line);
  /// Goes to a row with the arrow keys, from the one beside it.
  async function walk(page, line) {
    const isFirst = await page.evaluate((n) => {
      const all = [...document.querySelectorAll('#rows > li:not([hidden]) > button')];
      const at = all.findIndex((el) => el.children[1].textContent === String(n));
      all[at].focus({ preventScroll: true });
      return at === 0;
    }, line);
    await page.keyboard.press('ArrowUp');
    if (!isFirst) await page.keyboard.press('ArrowDown');
  }
  async function jump(page, line) {
    await page.locator('#line').fill(String(line));
    await enter(page, 'Go');
    await until(page, (n) => document.activeElement.querySelector('time')?.textContent === String(n), line);
  }

  /// Removes one line with the mouse or a key, does the same to the file, and compares. Gives what is
  /// wrong, and what came of it.
  async function removeOne(page, file, said, line, isKey, flags = []) {
    const wrong = [];
    const isTable = said.found.format === 'csv';
    if (!await isDrawn(page, line)) await jump(page, line);
    const mark = (await see(page)).rows.find((row) => row.line === line)?.mark;
    // Without times, nothing is said of them.
    const isTimeless = isTable || said.found.from === null;
    const fate = mark === 'full' && isTimeless ? 'row' : mark;
    // What is said of it first, with the reasons of the command.
    if (isKey) await walk(page, line);
    else await point(page, line);
    const reasons = isTable || mark === 'empty' ? [] : [...new Set(said.found.held_by[line - 1].reasons.map(({ why }) => sentence(why)))];
    await until(page, ([words, why]) => document.querySelector('#say p')?.innerText === words
      && (!why || [...document.querySelectorAll('#say small')].some((el) => el.innerText === why)), [PREVIEW[fate], reasons[0]]);
    const before = await see(page);
    if (before.words !== PREVIEW[fate]) wrong.push(`line ${line}, pointing at it says "${before.words}"`);
    if (reasons.length && before.small.slice(0, reasons.length).join() !== reasons.join()) wrong.push(`line ${line}: reasons ${before.small.join(' / ')}, not ${reasons.join(' / ')}`);
    if (isKey) await page.keyboard.press(line % 2 ? 'Delete' : 'Enter');
    else {
      await page.mouse.down();
      await page.mouse.up();
    }
    if (!await saying(page, 'You removed line')) wrong.push(`line ${line}: nothing came of it`);
    await until(page, () => document.activeElement.closest('#rows') && !document.getAnimations().some((one) => one.playState === 'running'));
    const now = await see(page);

    // The same, done to the file.
    let last = line;
    while (said.sorts?.[last] === 'more') last += 1;
    const length = last - line + 1;
    const copy = await ask({ name: file.name, bytes: cut(file.bytes, line, last) }, ...flags);
    const after = (n) => (n < line ? n : n + length);
    const missing = copy.problem ? [] : missingOf(copy.found, copy.found.lines, after);
    wrong.push(...compareRows(now, said, missing, [line, last]).map((one) => `without line ${line}: ${one}`));

    // What is new, and fits the gap. An entry that was there before does not count. Which row of a
    // table is meant is said by its key and its step, so there the place does not matter:
    // docs/scoreboard.md section 2.
    const isMeant = (one) => one.by?.length > 0 || (one.place[0] < line && one.place[1] >= line);
    // What was missing there before, under the same label and with the same words, excuses one.
    const old = missingOf(said.found, said.found.lines);
    const excuse = (one) => {
      const [from, to] = [after(one.place[0]), after(one.place[1])];
      const fits = old.filter((was) => was.label === one.label && was.text === one.text
        && (isTable || Math.max(was.place[0], from) < Math.min(was.place[1], to)));
      const moved = (was) => (was.place[0] !== from) + (was.place[1] !== to);
      fits.sort((a, b) => moved(a) - moved(b));
      if (fits.length) old.splice(old.indexOf(fits[0]), 1);
      return fits.length > 0;
    };
    // A byte that is not UTF-8 is a code in a line of the file, and one sign in the JSON.
    const bare = (text) => text.replace(/\\x[89a-f][0-9a-f]/g, '\ufffd').replace(/\\x1b\[\d*m/g, '').replace(/^\S+ \d\d:\d\d:\d\d(\.\d+)? |^\w{3} \d+ \d\d:\d\d:\d\d |^\d\d:\d\d /, '').replace(/\s+/g, ' ').trim();
    const fresh = missing.filter((one) => !excuse(one) && isMeant(one));
    const news = fresh.filter((one) => one.label !== 'not counted');
    const isBack = news.some((one) => bare(one.text) === bare(said.texts[line - 1]));
    const outcome = !news.length ? (fresh.length && mark === 'empty' ? 'uncounted' : 'empty') : mark === 'empty' ? 'better' : isBack && mark === 'full' ? 'full' : 'half';
    if (outcome !== mark && !['better', 'uncounted'].includes(outcome)) wrong.push(`line ${line}: marked ${mark}, and the command says ${outcome}`);
    const words = outcome === 'full' && isTimeless ? 'row' : outcome;
    if (now.words !== REMOVED[words](line)) wrong.push(`line ${line}, ${outcome}: says "${now.words}"`);
    if (now.small.join(' ') !== `${KEPT[outcome]} ${NEXT}`) wrong.push(`line ${line}: says "${now.small.join(' ')}"`);
    if (now.live !== [now.words, ...now.small].join(' ')) wrong.push(`line ${line}: announced "${now.live}"`);
    if (now.buttons.join() !== PUT_BACK) wrong.push(`line ${line}: offers ${now.buttons.join(', ')}`);
    const focus = now.rows.find((row) => row.hasFocus);
    if (!focus?.isSeen) wrong.push(`line ${line}: the focus is on ${now.focus}, ${focus ? 'out of sight' : ''}`);
    else if (fresh.length ? !isGhost(focus) || !fresh.some((one) => focus.text.includes(one.text.slice(0, 1900))) : !isReal(focus) && !isGhost(focus)) wrong.push(`line ${line}: the focus is on "${focus.text}"`);
    return { wrong, outcome };
  }

  /// About eight lines of a file: some of each mark, and both ends.
  function linesOf(said, isFirstRow = () => true) {
    const usable = said.marks.map((mark, at) => [mark, at + 1]).filter(([, line]) => isFirstRow(line));
    const out = [usable[0][1], usable.at(-1)[1]];
    for (const [mark, count] of [['full', 3], ['half', 3], ['empty', 2]]) {
      const all = usable.filter((one) => one[0] === mark && !out.includes(one[1]));
      for (let n = 1; n <= count && all.length; n++) out.push(all[Math.floor((n * all.length) / (count + 1))][1]);
    }
    return [...new Set(out)];
  }

  /// `also` are lines of which the page once said something false.
  async function removing(check, file, sorts, also = []) {
    const said = await ask(file);
    said.sorts = sorts;
    const page = await open(still);
    const base = await give(page, file);
    const wrong = [];
    const outcomes = {};
    const lines = [...new Set([...also, ...linesOf(said, (line) => (sorts ? sorts[line - 1] === 'row' : said.found.format !== 'csv' || line > 1))])];
    for (const [n, line] of lines.entries()) {
      const one = await removeOne(page, file, said, line, n % 2 === 1);
      wrong.push(...one.wrong);
      outcomes[one.outcome] = (outcomes[one.outcome] ?? 0) + 1;
      // Every other one goes back by its own button or key. The next removal puts the others back.
      if (n % 2 === 0 || n === lines.length - 1) {
        if (n % 4 === 0) await page.keyboard.press('z');
        else await press(page, PUT_BACK);
        await saying(page, SAYS.rest);
        const back = await see(page);
        const due = compareRows(back, said, missingOf(said.found, said.found.lines));
        if (due.length) wrong.push(`after line ${line} was put back: ${due[0]}`);
        const focus = back.rows.find((row) => row.hasFocus);
        if (focus?.line !== line || !focus.isSeen) wrong.push(`after line ${line} was put back, the focus is on ${focus?.line ?? back.focus}`);
      }
      if (wrong.length > 6) break;
    }
    check(`${file.name}: what comes back is what the command reports, in its place, and every mark came true`, !wrong.length,
      `${lines.length} lines, ${base.rows.length} rows. ${Object.entries(outcomes).map(([what, count]) => `${count} ${what}`).join(', ')}${quote(wrong)}`);
    if (said.found.format === 'csv') {
      if (!await isDrawn(page, 1)) await jump(page, 1);
      await point(page, 1);
      const isSaid = await saying(page, SAYS.header);
      await page.mouse.down();
      await page.mouse.up();
      const after = await see(page);
      check(`${file.name}: the header stays`, isSaid && after.rows[0].line === 1 && after.words === SAYS.header && !after.buttons.length, after.words);
    }
    await page.context().close();
  }

  /// Opens a file and compares all of it. Gives the page, for what comes next.
  async function opened(check, file, { flags = [], title = file.name } = {}) {
    const said = await ask(file, ...flags);
    const page = await open(still);
    const seen = await give(page, file);
    const wrong = compare(seen, said, file);
    check(`${title}: numbers, sentences, marks and missing lines are those of the command`, !wrong.length,
      `${seen.title} ${seen.key.map(({ share }) => share).join(', ')}${quote(wrong)}`);
    return { page, said, seen };
  }

  /// The text that a press on the button puts into the clipboard, caught on its way.
  async function copied(page) {
    await page.evaluate(() => {
      window.caught = null;
      document.addEventListener('copy', () => {
        const from = document.activeElement;
        window.caught = from.value?.slice(from.selectionStart, from.selectionEnd) ?? String(getSelection());
      }, { once: true });
    });
    await enter(page, COPY);
    await saying(page, SAYS.copied);
    return page.evaluate(() => window.caught);
  }

  /// Remembers the page before a file is opened. Gives a function that looks for what a file put there.
  async function watch(check, page) {
    const known = 'B BUTTON CIRCLE DIV EM H1 HEADER INPUT LABEL LI MAIN OL P PATH PRE CODE SECTION SPAN SVG TIME UL DIALOG SMALL SCRIPT BODY H2 TEXTAREA'.split(' ');
    const census = () => page.evaluate(() => ({
      tags: [...new Set([...document.body.querySelectorAll('*')].map((el) => el.tagName.toUpperCase()))],
      scripts: document.scripts.length, bold: document.querySelectorAll('b').length, hacked: window.hacked, title: document.title, address: location.href,
      odd: [...new Set(document.body.innerText.match(/[\0-\x08\x0b-\x1f\x7f-\x9f\u200b-\u200f\u2028-\u202e\u2060-\u206f]/g) ?? [])].map((c) => c.codePointAt(0).toString(16)),
      labels: [...document.querySelectorAll('[aria-label]')].filter((el) => /[\0-\x08\x0e-\x1f\x7f-\x9f\u200b-\u200f\u202a-\u202e\u2066-\u2069]/.test(el.getAttribute('aria-label'))).length,
    }));
    const outside = () => page.around.evaluate(() => `${document.title} ${location.href} ${window.hacked}`);
    const [first, around] = [await census(), await outside()];
    return async (what) => {
      const now = await census();
      const strange = now.tags.filter((tag) => !known.includes(tag));
      const wide = [...await page.evaluate(tooWide), ...await page.around.evaluate(tooWide)];
      check(`${what}: nothing of it becomes an element, runs, or changes the title or the address`, !strange.length && now.scripts === first.scripts && now.bold === first.bold && !now.hacked
        && now.title === first.title && now.address === first.address && await outside() === around, JSON.stringify([strange, now.hacked, now.title]));
      check(`${what}: control and direction-changing characters are codes`, !now.odd.length && !now.labels, `${now.odd.join(', ')}, ${now.labels} labels`);
      check(`${what}: nothing scrolls sideways`, !wide.length, wide.slice(0, 2).join('; '));
    };
  }

  const PARTS = {
    async states(check) {
      const page = await open(still);
      const way = (seen) => seen.acts.join() === `Open another,${SAMPLE}`;
      await enter(page, 'Open a file');
      let now = await see(page);
      check('the window for opening: its words', now.isOpen && now.notes[0] === SAYS.open[0] && now.notes[1] === SAYS.open[1]
        && now.notes.includes(SAYS.stays), now.notes.join(' / '));
      check('and the focus is on the button that chooses a file', now.focus === 'Choose a file', now.focus);
      await page.keyboard.press('Escape');
      now = await see(page);
      check('Escape closes it, and the focus returns', !now.isOpen && now.focus === 'yours', now.focus);

      const gz = gzipSync(jobs(300, []));
      const troubles = [
        ['a zero byte', 'binary', { name: 'photo.bin', bytes: Buffer.from('\x89PNG\r\n\0\0\0\rIHDR', 'latin1') }],
        ['gzip', 'binary', { name: 'app.log.gz', bytes: gz }],
        ['an empty file', 'empty', { name: 'empty.log', bytes: Buffer.alloc(0) }],
        ['one byte too many', 'large', { name: 'large.log', path: large(1) }],
      ];
      for (const [what, kind, file] of troubles) {
        now = await give(page, file);
        const [title, more] = TROUBLE[kind];
        check(`${what}: "${title}" and a way on`, now.title === title && now.about.join() === more && way(now) && now.live === `${title} ${more}`
          && now.rows.length === 0 && !now.words && (kind === 'large') === (now.shell === COMMAND), JSON.stringify([now.title, now.about, now.shell, now.acts, now.live]));
      }
      // Exactly at the limit it is read. That takes long, so the test leaves.
      await page.setInputFiles('#file', large(0));
      const isReading = await until(page, () => /^Reading [\d,]+ lines\.$/.test(document.querySelector('#my-title')?.textContent));
      now = await see(page);
      check('50,000,000 bytes are not refused', isReading, now.title);
      const canLeave = now.buttons.includes(SAMPLE) || now.acts.includes(SAMPLE);
      check('while it is read there is a way to leave', canLeave, `buttons: ${[...now.acts, ...now.buttons].join(', ') || 'none'}`);
      if (canLeave) {
        await press(page, SAMPLE);
        now = await see(page);
        check('and it works', now.title.startsWith('Remove any line.') && now.rows.length > 300, now.title);
      }

      // The same for an engine that stops, and for a browser that starts none.
      const wasm = Buffer.from([0, 97, 115, 109, 1, 0, 0, 0, 1, 12, 2, 96, 2, 127, 127, 1, 127, 96, 1, 127, 1, 127, 3, 3, 2, 0, 1, 5, 3, 1, 0, 16,
        7, 25, 3, 6, 109, 101, 109, 111, 114, 121, 2, 0, 5, 105, 110, 112, 117, 116, 0, 0, 4, 114, 101, 97, 100, 0, 1,
        10, 10, 2, 4, 0, 65, 0, 11, 3, 0, 0, 11]);
      for (const [kind, code] of [['stopped', wasm], ['without', Buffer.from('no engine at all')]]) {
        const broken = await open(still);
        await broken.evaluate(([text, isPacked]) => {
          const engine = document.querySelector('#engine');
          engine.textContent = text;
          if (!isPacked) delete engine.dataset.size;
        }, [code.toString('base64'), kind === 'without']);
        now = await give(broken, { name: 'app.log', bytes: bytesOf(jobs(300, [])) });
        const [title, more] = TROUBLE[kind];
        check(`"${title}" and a way on`, now.title === title && now.about.join() === more && way(now) && now.shell === COMMAND && now.live === `${title} ${more}`,
          JSON.stringify([now.title, now.about, now.shell, now.acts, now.live]));
        await press(broken, SAMPLE);
        now = await see(broken);
        check('and the sample is still there', now.title.startsWith('Remove any line.') && now.rows.length > 300 && now.focus === 'a row', now.focus);
        await broken.context().close();
      }
      await page.context().close();
    },

    /// Reading, and the number of lines that are read.
    async reading(check) {
      const page = await open(still);
      await page.evaluate(() => {
        window.titles = [];
        const note = () => {
          const words = [document.querySelector('#my-title')?.textContent, document.querySelector('.progress')?.textContent, document.querySelector('#live').textContent];
          if (JSON.stringify(window.titles.at(-1)) !== JSON.stringify(words)) window.titles.push(words);
        };
        new MutationObserver(note).observe(document.body, { childList: true, subtree: true, characterData: true });
      });
      const file = made('long.log');
      const lines = String(MADE['long.log']).split('\n').length - 1;
      await give(page, file);
      const titles = await page.evaluate(() => window.titles);
      const words = `Reading ${figure(lines)} lines.`;
      check('while it reads, it says how many lines', titles.some((one) => one[0] === words) && titles.some((one) => one[2] === words), words);
      const steps = titles.map(([, one]) => one?.match(/^(\d+)% done\.$/)?.[1]).filter(Boolean).map(Number);
      check('and how far it is', steps.length > 2 && steps.every((step, n) => !n || step >= steps[n - 1]) && steps.at(-1) <= 100, steps.join(', '));
      await page.context().close();
    },

    async compared(check) {
      const files = [...['auth.log', 'bad.log', 'beats.log', 'checkout.log', 'good-1.log', 'sales.csv'].map((one) => `examples/${one}`),
        ...['corrow-numbered.log', 'corrow-plain.log', 'git.log', 'php.log', 'postgres.log', 'redis.log', 'replica.log', 'rivers.csv', 'weather.csv'].map((one) => `score/files/${one}`)];
      const all = [...files.map(stored), ...['colours.log', 'little.log', 'big.log', 'notes.csv', 'grid.csv', 'numbers.log', 'months.csv', 'broken.log', 'zero.log', 'half.log', 'blank.log'].map(made)];
      const lines = await each(all, 2, async (file) => {
        const out = [];
        const note = (...one) => out.push([one[0], !!one[1], one[2] ?? '']);
        const { page, said, seen } = await opened(note, file);
        const text = await copied(page);
        let at = 0;
        while (text[at] && text[at] === said.screen[at]) at++;
        note(`${file.name}: Copy the report gives the text of the command, to the byte`, text === said.screen,
          text === said.screen ? `${text.length} characters` : `differs at ${at}: "${text.slice(at, at + 60)}", not "${said.screen.slice(at, at + 60)}"`);
        // Each entry of the list leads to its place, and says why.
        const wrong = [];
        for (const [n, entry] of seen.found.slice(0, 6).entries()) {
          await page.locator('#mine .found button').nth(n).click();
          const { because } = said.found.reports[n];
          const why = sentence(said.found.reports[n].why);
          // What is not counted says so before its reason.
          const first = said.found.reports[n].label === 'edge' ? 1 : 0;
          await until(page, (start) => [...document.querySelectorAll('#say small')].some((el) => el.innerText.startsWith(start)), why.slice(0, 200));
          const now = await see(page);
          if (now.words !== SAYS.found || now.small[first] !== why || (first && now.small[0] !== SAYS.uncounted)) wrong.push(`${entry.text}: says ${now.words} ${now.small.join(' ')}`);
          if (because.length && now.small[first + 1] !== restsOn(because)) wrong.push(`${entry.text}: says ${now.small[first + 1]}`);
          const row = now.rows.find((one) => one.hasFocus);
          if (entry.place !== 'in no one place' && !(row && isGhost(row) && row.isSeen)) wrong.push(`${entry.text}: the focus is on ${row?.text ?? now.focus}`);
          const unseen = because.filter((line) => !now.rows.some((one) => one.line === line));
          if (unseen.length) wrong.push(`${entry.text}: rests on line ${unseen.join(' and ')}, which is not drawn`);
        }
        if (seen.found.length) note(`${file.name}: Why leads to the line, and gives the reason of the command`, !wrong.length, quote(wrong));
        await page.context().close();
        return out;
      });
      lines.flat().forEach((one) => check(...one));
    },

    /// A table that is read as plain lines, and back.
    async lines(check) {
      const file = made('grid.csv');
      const { page, seen } = await opened(check, file, { title: 'grid.csv as a table' });
      check('a table offers to be read as lines', seen.acts.includes(SAYS.asLines) && !seen.acts.includes(SAYS.asTable), seen.acts.join(', '));
      await press(page, SAYS.asLines);
      await isDone(page);
      const plain = await ask(file, '--lines');
      const now = await see(page);
      const wrong = compare(now, plain, file);
      check('grid.csv as lines: numbers, sentences, marks and missing lines are those of --lines', !wrong.length && now.about.includes('Read as plain lines.'), quote(wrong));
      const text = await copied(page);
      check('and the report is that of --lines', text === plain.screen, text === plain.screen ? '' : text.slice(0, 300));
      await press(page, SAYS.asTable);
      await isDone(page);
      const back = await see(page);
      check('and back', back.title === seen.title && back.acts.includes(SAYS.asLines) && JSON.stringify(back.rows) === JSON.stringify(seen.rows), back.title);
      await page.context().close();
    },

    async removingLogs(check) {
      await removing(check, stored('score/files/corrow-plain.log'));
      await removing(check, made('colours.log'));
      await removing(check, made('big.log'));
      await removing(check, made('ticks.log'), undefined, [13, 39]);
    },
    async removingMore(check) {
      await removing(check, stored('examples/checkout.log'));
      await removing(check, made('little.log'));
      await removing(check, made('broken.log'));
    },
    async removingTables(check) {
      await removing(check, made('grid.csv'));
      await removing(check, made('shuffled.csv'));
      // Which lines begin a row, worked out from the quotes alone.
      let isInside = false;
      const sorts = String(MADE['notes.csv']).split('\n').slice(0, -1).map((line, n) => {
        const sort = isInside ? 'more' : n ? 'row' : 'header';
        if ((line.match(/"/g) ?? []).length % 2) isInside = !isInside;
        return sort;
      });
      await removing(check, made('notes.csv'), sorts);
      // Three lines of Corrow's own visit: two lines are missing at once, and the order matters.
      const file = stored('score/files/corrow-plain.log');
      const said = await ask(file);
      const page = await open(still);
      await give(page, file);
      const wrong = [];
      for (const [n, text] of said.texts.entries()) {
        if (/plate: disc 001|lamp: put out after Corrow/.test(text)) wrong.push(...(await removeOne(page, file, said, n + 1, true)).wrong);
      }
      check('two missing lines side by side stand in the order in which they happened', !wrong.length, quote(wrong));
      await page.context().close();
    },

    async hostile(check) {
      const page = await open(still);
      const clean = await watch(check, page);
      const file = { ...made('hostile.log'), name: '<img src=x onerror="window.hacked=1">\u202egol.exe' };
      const said = await ask({ ...file, name: 'hostile.log' });
      const seen = await give(page, file);
      await clean('a hostile file');
      const wrong = compare(seen, said, { name: '<img src=x onerror="window.hacked=1">\\u{202e}gol.exe' });
      check('a hostile file: it reads like the command', !wrong.length, quote(wrong));
      const line = said.marks.findIndex((mark, n) => mark === 'full' && n > 20 && said.texts[n].includes('shut')) + 1;
      const one = await removeOne(page, file, said, line, false).catch((error) => ({ wrong: [error.message] }));
      check('a hostile file: a line of it can be removed', !one.wrong.length, quote(one.wrong));
      await clean('after a removal');
      await page.locator('#mine .found button').first().click();
      await clean('its evidence');

      // The names of columns come from the file too.
      const named = { name: 'named.csv', bytes: bytesOf(String(MADE['grid.csv']).replace(/^.*/, 'da\u202Ete,sh\u202Eop\u200B,<b>n</b>')) };
      await give(page, named);
      await point(page, 40);
      await until(page, () => document.querySelector('#say p')?.innerText.startsWith('Remove this'));
      const said_ = await page.evaluate(() => document.querySelector('#words').textContent);
      check('a hostile table: the names of its columns show as codes', said_.includes('one row per sh\\u{202e}op\\u{200b} per da\\u{202e}te') && !/[\u202e\u200b]/.test(said_), said_);
      await clean('a hostile table');
      // A table that is dropped while the picture of another is open.
      await press(page, 'Show the picture');
      await give(page, made('little.log'));
      check('a new file closes what was open of the last', !(await page.evaluate(() => document.querySelector('dialog[open]'))));
      await press(page, 'Back to the sample');
      const kept = await page.evaluate(() => [...document.querySelectorAll('dialog, textarea, input, #mine, #words')].map((el) => (el.value ?? '') + el.textContent).join(''));
      check('back at the sample, nothing of a file is kept in the page', !/caf\u00e9|little/.test(kept), kept.slice(0, 200));

      await page.context().close();
    },

    async ways(check) {
      const page = await open(still);
      const file = { name: 'pasted text', bytes: bytesOf(jobs(40, [21])) };
      const said = await ask(file);
      said.screen = said.screen.replace("nor 'pasted text'", 'nor FILE');
      // Choosing, through the browser's own window.
      await press(page, 'Open a file');
      const [chooser] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Choose a file')]);
      await chooser.setFiles({ name: 'chosen.log', mimeType: 'text/plain', buffer: file.bytes });
      await isDone(page);
      let now = await see(page);
      let wrong = compare(now, said, { name: 'chosen.log' });
      check('a file is chosen', !wrong.length && !now.isOpen, quote(wrong));
      // The same file once more: the field must have forgotten it.
      await press(page, 'Open another');
      const [again] = await Promise.all([page.waitForEvent('filechooser'), press(page, 'Choose a file')]);
      await again.setFiles({ name: 'chosen.log', mimeType: 'text/plain', buffer: file.bytes });
      await isDone(page);
      check('and the same one again', (await see(page)).title === now.title);

      // Typing into the field, or pasting a short text.
      await press(page, 'Open another');
      await press(page, 'Read this text');
      now = await see(page);
      check('without a text, it says so', now.isOpen && now.notes.includes('There is no text in it yet.'), now.notes.join(' / '));
      await page.locator('dialog textarea').fill(String(file.bytes));
      for (const key of ['g', 'z', 'Delete', 'Backspace']) await page.keyboard.press(key);
      now = await see(page);
      check('typing in the field does nothing to the record', now.isOpen && now.words === SAYS.rest, now.words);
      await page.locator('dialog textarea').fill(String(file.bytes));
      await press(page, 'Read this text');
      await isDone(page);
      now = await see(page);
      wrong = compare(now, said, { isPasted: true });
      const text = await copied(page);
      check('a pasted text is read', !wrong.length && !now.isOpen && text === said.screen, quote(wrong) + (text === said.screen ? '' : text.slice(-90)));
      // A large one goes past the field.
      await press(page, 'Open another');
      const large_ = jobs(2000, [1001]);
      const isStopped = await page.evaluate(carry, ['paste', 'dialog textarea', [], large_]);
      await isDone(page);
      now = await see(page);
      wrong = compare(now, await ask({ name: 'x', bytes: bytesOf(large_) }), { isPasted: true });
      check('a large text is read without passing through the field', isStopped && !wrong.length && !now.isOpen, quote(wrong));
      await press(page, 'Open another');
      await page.evaluate(carry, ['paste', 'dialog textarea', [['copied.log', String(file.bytes)]], '']);
      await isDone(page);
      now = await see(page);
      check('a file is pasted', now.about[0] === 'copied.log, 79 lines' && !now.isOpen, now.about[0]);
      // Dropping, also onto the open window.
      const dropped = async (files, text_) => {
        await page.evaluate(carry, ['dragover', '#record', files, text_]);
        const isShown = await page.evaluate(() => document.body.classList.contains('dropping'));
        const isCaught = await page.evaluate(carry, ['drop', '#record', files, text_]);
        await isDone(page);
        return { ...await see(page), isCaught: isShown && isCaught && !await page.evaluate(() => document.body.classList.contains('dropping')) };
      };
      now = await dropped([['one.log', String(file.bytes)]], '');
      wrong = compare(now, said, { name: 'one.log' });
      check('a file is dropped', now.isCaught && !wrong.length, quote(wrong));
      now = await dropped([['first.log', String(file.bytes)], ['second.log', 'x\n']], '');
      wrong = compare(now, said, { name: 'first.log', isFirst: true });
      check('of several files the first is read, and the page says so', now.isCaught && !wrong.length, quote(wrong));
      now = await dropped([], String(file.bytes));
      wrong = compare(now, said, { isPasted: true });
      check('a text is dropped', now.isCaught && !wrong.length, quote(wrong));
      await page.context().close();
    },

    async long(check) {
      const file = made('long.log');
      const { page, said, seen } = await opened(check, file);
      const isShort = (rows) => rows.filter((row) => !row.skip).length <= DRAWN;
      check('a long file: never more than 2,000 rows', isShort(seen.rows), `${seen.rows.length} of ${said.found.lines} lines, ${seen.rows.filter(isGhost).length} gaps`);
      const wrong = [];
      const missing = missingOf(said.found, said.found.lines);
      // Back and forth, with the button and with Enter, and beyond both ends.
      for (const [typed, line] of [['9000', 9000], ['18000', 18000], ['999999', said.found.lines], ['0', 1], ['5001', 5001]]) {
        await page.locator('#line').fill(typed);
        if (line % 2) await page.locator('#line').press('Enter');
        else await press(page, 'Go');
        await until(page, (n) => document.activeElement.querySelector('time')?.textContent === String(n), line);
        const now = await see(page);
        const row = now.rows.find((one) => one.hasFocus);
        if (row?.line !== line || !row.isSeen) wrong.push(`${typed}: the focus is on ${row?.line ?? now.focus}`);
        if (row && now.words !== PREVIEW[row.mark]) wrong.push(`${typed}: says "${now.words}"`);
        if (!isShort(now.rows)) wrong.push(`${typed}: ${now.rows.length} rows`);
        wrong.push(...compareRows(now, said, missing));
      }
      check('going to a line works, also far from any gap', !wrong.length, quote(wrong));
      const gone = [];
      for (const [n, line] of [5001, 5010, 12345].entries()) gone.push(...(await removeOne(page, file, said, line, n % 2 === 0)).wrong);
      check('lines far from any gap can be removed', !gone.length, quote(gone));
      await press(page, PUT_BACK);
      await saying(page, SAYS.rest);
      const back = compareRows(await see(page), said, missing);
      check('and put back', !back.length, quote(back));
      // Reading it all again can take a while, so there is a way to stop. The engine really reads it here,
      // but its answer is held back, or a fast one would be done before anybody can press the button.
      await walk(page, 12345);
      await page.evaluate(() => {
        const send = Worker.prototype.postMessage;
        window.hurry = () => { Worker.prototype.postMessage = send; };
        Worker.prototype.postMessage = function slow(data, ...moved) {
          if (data.gone) {
            const hear = this.onmessage;
            this.onmessage = (event) => { if (event.data.kind !== 'read') hear.call(this, event); };
          }
          send.call(this, data, ...moved);
        };
      });
      await page.keyboard.press('Delete');
      const isOffered = await until(page, () => document.querySelector('#say button')?.innerText === 'Stop');
      const meanwhile = await see(page);
      if (isOffered) await press(page, 'Stop');
      await saying(page, SAYS.rest);
      const stopped = await see(page);
      const same = compareRows(stopped, said, missing);
      check('a removal can be stopped, and nothing is gone then', isOffered && meanwhile.words === 'Line 12,345 is out. Reading the rest again from nothing.' && !same.length && stopped.focus === 'a row',
        `${meanwhile.words} ${stopped.focus}${quote(same)}`);
      await page.evaluate(() => window.hurry());
      const again = await removeOne(page, file, said, 12345, true);
      check('and then the line can be removed after all', !again.wrong.length, quote(again.wrong));
      // A gap that is not drawn can be reached too.
      await page.locator('#mine .found button').last().click();
      const row = (await see(page)).rows.find((one) => one.hasFocus);
      check('the last gap in the list can be reached', row && isGhost(row) && row.isSeen, row?.text);
      await page.context().close();
    },

    async picture(check) {
      const file = made('grid.csv');
      const pictures = [];
      for (const name_ of ['first-name.csv', 'quite-another-name.csv']) {
        const { page, said } = await opened(() => {}, { ...file, name: name_ });
        await enter(page, PICTURE);
        await until(page, () => document.querySelector('dialog[open] img')?.complete);
        const now = await page.evaluate(() => {
          const image = document.querySelector('dialog[open] img');
          const canvas = Object.assign(document.createElement('canvas'), { width: 1200, height: 630 });
          const pen = canvas.getContext('2d');
          pen.drawImage(image, 0, 0);
          const { data } = pen.getImageData(0, 0, 1200, 630);
          // How many pixels are not of the paper, in each part of the picture, and how many are blue.
          const parts = { disc: [60, 60, 580, 570], one: [630, 85, 1190, 195], two: [630, 215, 1190, 325], three: [630, 345, 1190, 455], name: [630, 500, 1190, 570], edge: [0, 0, 1200, 10] };
          const inks = {};
          let blue = 0;
          for (const [part, [left, top, right, bottom]] of Object.entries(parts)) {
            inks[part] = 0;
            for (let y = top; y < bottom; y++) {
              for (let x = left; x < right; x++) {
                const at = 4 * (1200 * y + x);
                const far = Math.abs(data[at] - data[0]) + Math.abs(data[at + 1] - data[1]) + Math.abs(data[at + 2] - data[2]);
                if (far > 60) inks[part]++;
                if (data[at + 2] > data[at] + 100) blue++;
              }
            }
          }
          const dialog = document.querySelector('dialog[open]');
          // Firefox changes a few pixels by a little each time, so that nobody can be known again by them.
          const coarse = [];
          for (let y = 5; y < 630; y += 10) for (let x = 5; x < 1200; x += 10) coarse.push(data[4 * (1200 * y + x)] >> 4);
          return { coarse: coarse.join(), inks, blue, width: image.naturalWidth, height: image.naturalHeight, src: image.src, alt: image.alt, html: dialog.outerHTML.replace(image.src, ''), text: dialog.innerText };
        });
        pictures.push(now.coarse);
        if (pictures.length === 1) {
          check('the picture is an ordinary image, 1200 by 630', now.width === 1200 && now.height === 630 && now.src.startsWith('data:image/png;base64,'), `${now.width} by ${now.height}, ${now.src.slice(0, 22)}`);
          const { disc, one, two, three, name: title, edge } = now.inks;
          check('it has the disc, three numbers and the name of nor', disc > 5000 && [one, two, three, title].every((ink) => ink > 800) && !edge && now.blue > 50, `${JSON.stringify(now.inks)}, ${now.blue} blue`);
          check('its description has the three numbers', now.alt === `A disc with one tick for each row. If any one row were deleted: ${said.shares[0]} nor would put back, ${said.shares[1]} it would notice, ${said.shares[2]} it would never know.`, now.alt);
        }
        check(`no name of a file near it: ${name_}`, !now.html.includes(name_.slice(0, 8)) && !now.html.includes('shop'), now.text.replace(/\s+/g, ' '));
        await press(page, 'Close');
        const closed = await see(page);
        check('closed, and the focus returns', !closed.isOpen && closed.focus === PICTURE, closed.focus);
        await page.context().close();
      }
      check('the same file under another name gives the same picture', pictures[0] === pictures[1]);
    },

    async keyboard(check) {
      const file = made('numbers.log');
      const said = await ask(file);
      const page = await open(still);
      let now = await give(page, file);
      check('after opening, the heading has the focus and is announced', now.focus === 'my-title' && now.live === now.title, now.live);
      const ghosts = now.rows.filter(isGhost);
      await page.keyboard.press('g');
      now = await see(page);
      const at = (seen) => seen.rows.findIndex((row) => row.hasFocus);
      check('G goes to the first missing line, and says why', now.rows[at(now)]?.text === ghosts[0].text && now.rows[at(now)].isSeen
        && now.live.startsWith(`${SAYS.found} ${sentence(said.found.reports[0].why)}`), now.live);
      const visited = [];
      for (let n = 0; n < ghosts.length; n++) {
        await page.keyboard.press('g');
        const next = await see(page);
        visited.push(next.rows[at(next)].text);
      }
      check('and to each of the others, and from the last to the first', visited.join() === [...ghosts.slice(1), ghosts[0]].map((row) => row.text).join(), visited.join(' / '));
      await page.keyboard.press('Escape');
      now = await see(page);
      check('Escape leaves it', now.words === SAYS.rest && now.focus === 'a row', now.words);
      await page.keyboard.press('Home');
      const walk = [at(await see(page))];
      const silent = (await see(page)).live;
      for (const key of ['ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowUp', 'End', 'ArrowDown', 'ArrowUp', 'Home', 'ArrowUp']) {
        await page.keyboard.press(key);
        now = await see(page);
        walk.push(now.rows[at(now)]?.isSeen ? at(now) : 'out of sight');
      }
      const last = now.rows.length - 1;
      check('the arrows, Home and End move', walk.join() === [0, 1, 2, 3, 2, last, last, last - 1, 0, 0].join(), walk.join());
      check('moving announces nothing', now.live === silent, now.live);
      await page.locator('#rows [tabindex="0"]').focus();
      check('the record is one stop', await page.locator('#rows [tabindex="0"]').count() === 1);

      await page.keyboard.press('ArrowDown');
      await page.keyboard.press('ArrowDown');
      await page.keyboard.down('Delete');
      await saying(page, 'You removed line 3');
      await page.keyboard.down('Delete');
      await page.keyboard.down('Delete');
      await page.keyboard.up('Delete');
      now = await see(page);
      check('a key that is held down removes one line', now.words.startsWith('You removed line 3.') && now.rows.filter(isReal).length === said.found.lines - 1, now.words);
      await page.keyboard.press('Escape');
      check('Escape keeps what was said of a removal', (await see(page)).words.startsWith('You removed line 3.'));
      await page.keyboard.press('z');
      now = await see(page);
      check('Z puts it back, and says so', now.rows[at(now)].line === 3 && now.words === SAYS.rest && now.live.startsWith(SAYS.rest), now.live);
      await page.keyboard.press('z');
      check('Z again does nothing', JSON.stringify((await see(page)).rows) === JSON.stringify(now.rows));

      // The focus is never lost, whatever button is pressed.
      const places = {};
      await enter(page, COPY);
      await saying(page, SAYS.copied);
      now = await see(page);
      places[COPY] = now.focus;
      check('copying is announced', now.live === SAYS.copied, now.live);
      await enter(page, PICTURE);
      await page.keyboard.press('Escape');
      places[PICTURE] = (await see(page)).focus;
      await enter(page, 'Open another');
      await page.keyboard.press('Escape');
      places['Open another'] = (await see(page)).focus;
      check('the focus returns to the button that was pressed', Object.entries(places).every(([name_, focus]) => name_ === focus), JSON.stringify(places));
      await page.keyboard.press('g');
      do await page.keyboard.press('ArrowDown'); while (isGhost((await see(page)).rows.find((row) => row.hasFocus)));
      const line = (await see(page)).rows.find((row) => row.hasFocus).line;
      await page.keyboard.press('Enter');
      await saying(page, 'You removed line');
      await enter(page, PUT_BACK);
      now = await see(page);
      check('Put it back gives the focus to the line', now.rows.find((row) => row.hasFocus)?.line === line, now.focus);
      await enter(page, SAMPLE);
      now = await see(page);
      check('Back to the sample gives the focus to its first line', now.focus === 'a row' && at(now) === 0, now.focus);
      await page.context().close();

      // In a field, keys are letters.
      const other = await open(still);
      const base = await give(other, stored('examples/checkout.log'));
      await other.locator('#line').focus();
      for (const key of ['g', 'z', 'Delete', 'ArrowDown', 'Home', 'Escape']) await other.keyboard.press(key);
      now = await see(other);
      check('typing in the field for a line does nothing to the record', now.focus === 'line' && now.words === base.words && JSON.stringify(now.rows) === JSON.stringify(base.rows), now.focus);
      await other.context().close();
    },

    async phone(check) {
      const file = stored('score/files/corrow-plain.log');
      const said = await ask(file);
      const page = await open({ isPhone: true, ...still });
      const base = await give(page, file);
      const wrong = compare(base, said, file);
      check('on a phone: the same numbers, marks and missing lines', !wrong.length, quote(wrong));
      check('on a phone: the first words', base.small.join() === 'Tap one to see what holds it, and to remove it here. Your file is never changed.', base.small.join());
      const at = base.rows.findIndex((row, n) => n > 60 && row.mark === 'full');
      const { line } = base.rows[at];
      const tap = async (n) => {
        await toTop(page);
        const place = await page.evaluate(bring, [n, 'bottom', 0]);
        await page.touchscreen.tap(place.x, place.y);
      };
      await tap(at);
      await saying(page, 'Remove this');
      await until(page, () => document.querySelectorAll('#say small').length);
      let now = await see(page);
      check('on a phone: a tap asks first, and gives the reasons', now.words === PREVIEW.full && now.buttons.join() === 'Remove it,Leave it' && now.small[0] === said.found.held_by[line - 1].reasons[0].why.replace(/^./u, (c) => c.toUpperCase()),
        [now.words, ...now.small, ...now.buttons].join(' / '));
      await press(page, 'Leave it');
      now = await see(page);
      check('on a phone: Leave it', now.words === SAYS.rest && !now.buttons.length && now.focus === 'a row', now.words);
      await tap(at);
      await saying(page, 'Remove this');
      await press(page, 'Remove it');
      await saying(page, 'You removed');
      now = await see(page);
      const sheet = await page.evaluate(() => {
        const { top, bottom } = document.querySelector('#say').getBoundingClientRect();
        const row = document.activeElement.getBoundingClientRect();
        return { gap: innerHeight - bottom, isAbove: row.bottom <= top + 1 && row.top > 0,
          least: Math.min(...[...document.querySelectorAll('#say button, #mine button, #rows button')].filter((el) => el.getClientRects().length).map((el) => el.getBoundingClientRect().height)) };
      });
      check('on a phone: what comes back stands above the sheet', now.words === REMOVED.full(line) && isGhost(now.rows.find((row) => row.hasFocus) ?? {}) && sheet.isAbove && Math.abs(sheet.gap) <= 1, `${now.words} ${JSON.stringify(sheet)}`);
      check('on a phone: everything to press is at least 44 px high', sheet.least >= 44, `${sheet.least}`);
      await press(page, PUT_BACK);
      const ghost = (await see(page)).rows.findIndex(isGhost);
      await tap(ghost);
      await saying(page, SAYS.found);
      now = await see(page);
      check('on a phone: a missing line says why', now.rows.find((row) => row.hasFocus)?.isSeen && now.small[0] === sentence(said.found.reports[0].why), now.small.join(' '));
      await page.context().close();
    },

    async widths(check) {
      const wrong = [];
      const colours = [];
      let states = 0;
      for (const sizes of [[1280, 1000], [390, 999, 820, 760, 320]]) {
        const page = await open({ viewport: { width: sizes[0], height: 800 }, ...still });
        await tour(page, async (state) => {
          states++;
          for (const width of sizes) {
            await page.setViewportSize({ width, height: 800 });
            const wide = [...await page.evaluate(tooWide), ...await page.around.evaluate(tooWide)];
            if (wide.length) wrong.push(`${width} px, ${state}: ${wide.slice(0, 2).join('; ')}`);
          }
          await page.setViewportSize({ width: sizes[0], height: 800 });
          for (const colorScheme of ['dark', 'light']) {
            await page.emulateMedia({ colorScheme, ...still });
            const all = [...await page.evaluate(contrasts), ...await page.around.evaluate(contrasts)];
            colours.push(...all.map((one) => ({ ...one, state: `${state}, ${colorScheme}, ${sizes[0]} px` })));
            colours.push(...(await page.evaluate(hints)).map((one) => ({ ...one, state: `${state}, ${colorScheme}, ${sizes[0]} px` })));
          }
        });
        await page.context().close();
      }
      check('no sideways scrolling and nothing cut off, from 1280 to 320 px, in every state', !wrong.length && states > 20, `${states} states${quote(wrong)}`);
      colours.sort((a, b) => a.ratio - b.ratio);
      check('every text stands out at least 4.5 to 1, in both themes, in every state', colours.length > 50 && colours[0].ratio >= 4.5,
        `least ${colours[0].ratio.toFixed(2)}, ${colours[0].kind}, ${colours[0].state}: "${colours[0].text}"`);
    },

    /// Without a worker the page does the work itself.
    async workerless(check) {
      const file = made('colours.log');
      const said = await ask(file);
      const breaks = {
        'throws': () => { window.Worker = class { constructor() { throw new Error('no worker'); } }; },
        'fires an error': () => {
          window.Worker = class {
            constructor() { setTimeout(() => this.onerror?.(new ErrorEvent('error', { cancelable: true, message: 'no worker' }))); }

            postMessage() {}

            terminate() {}
          };
        },
      };
      for (const [what, breakIt] of Object.entries(breaks)) {
        const page = await open(still);
        await page.evaluate(breakIt);
        const wrong = compare(await give(page, file), said, file);
        check(`a worker that ${what}: the file is read all the same`, !wrong.length, quote(wrong));
        const one = wrong.length ? { wrong: ['there is no line to remove'] } : await removeOne(page, file, said, 42, true);
        check(`a worker that ${what}: a line can be removed`, !one.wrong.length, quote(one.wrong));
        await page.context().close();
      }
    },

    async traces(check) {
      const page = await open(still);
      const sample = await see(page);
      const around = () => page.around.evaluate(() => [localStorage.length, sessionStorage.length, document.cookie, location.href, document.title, history.length]);
      const inside = () => page.evaluate(() => [location.href, document.title, ...['localStorage', 'sessionStorage'].map((name_) => {
        try { return window[name_].length; } catch { return 'refused'; }
      })]);
      const before = JSON.stringify([await around(), await inside()]);
      // A second file while the first is read. The answer about the first must never show.
      const small = made('colours.log');
      const first = { ...stored('examples/checkout.log'), name: 'slow.log' };
      const start = Date.now();
      await give(page, first);
      const took = Date.now() - start;
      await page.setInputFiles('#file', { name: first.name, mimeType: 'text/plain', buffer: first.bytes });
      await until(page, () => document.querySelector('#my-title')?.textContent.startsWith('Reading'));
      await page.evaluate(() => {
        window.names = new Set();
        new MutationObserver(() => window.names.add(document.querySelector('#mine .quiet')?.textContent)).observe(document.body, { childList: true, subtree: true });
      });
      const seen = await give(page, small);
      const wrong = compare(seen, await ask(small), small);
      // An answer that must not come gives no sign, so this waits for as long as it would have taken.
      await page.waitForTimeout(2 * took);
      wrong.push(...compare(await see(page), await ask(small), small));
      await removeOne(page, small, await ask(small), 51, true).then((one) => wrong.push(...one.wrong));
      const names = await page.evaluate(() => [...window.names].filter(Boolean));
      check('a second file while the first is read: only the second is told', !wrong.length && !names.some((text) => text.includes('slow.log')), quote(wrong) + names.join(' / '));
      // A file while a line is out of the one before.
      const other = made('grid.csv');
      const next = compare(await give(page, other), await ask(other), other);
      check('another file while a line is out', !next.length, quote(next));

      // Back to the sample, also with a line out of the file.
      await page.locator('#rows button').nth(30).focus();
      await page.keyboard.press('Delete');
      await saying(page, 'You removed');
      await press(page, SAMPLE);
      const back = await see(page);
      const isSame = JSON.stringify(back.rows.map((row) => [row.mark, row.text, row.label])) === JSON.stringify(sample.rows.map((row) => [row.mark, row.text, row.label]));
      check('back to the sample: it is as it was', isSame && back.title === sample.title && back.words === sample.words && !back.found.length && back.small.join() === sample.small.join(),
        [back.title, back.words, ...back.small].join(' / '));
      await toTop(page);
      const place = await page.evaluate(bring, [6, 'middle', 1]);
      await page.mouse.move(place.x, place.y);
      await saying(page, 'Remove this and I will write it back');
      await page.mouse.down();
      await page.mouse.up();
      await saying(page, 'You removed "');
      const removed = await see(page);
      check('and works as before', removed.words === `You removed "${sample.rows[6].text}". I have written it back.` && removed.buttons.includes('Put everything back'), removed.words);
      check('nothing in any storage, a cookie, the address or the title', JSON.stringify([await around(), await inside()]) === before
        && (await page.context().storageState()).origins.length === 0 && (await page.context().cookies()).length === 0, before);
      await page.context().close();
    },

    async saved(check) {
      const page = await open({ at: pathToFileURL(join(DIST, 'index.html')).href, ...still });
      const file = made('colours.log');
      const said = await ask(file);
      const wrong = compare(await give(page, file), said, file);
      wrong.push(...(await removeOne(page, file, said, 42, false)).wrong);
      check('saved to disk and opened from there, it opens a file too', !wrong.length, quote(wrong));
      await page.context().close();
    },

    async pictures() {
      if (!folder) return;
      mkdirSync(folder, { recursive: true });
      const kinds = ['light', 'dark'].flatMap((theme) => [[theme, false], [theme, true]]);
      await each(kinds, 2, async ([colorScheme, isPhone]) => {
        const page = await open({ colorScheme, isPhone, deviceScaleFactor: 2, ...still });
        const start = [name, 'file', isPhone ? 'phone' : 'laptop', colorScheme].join('-');
        await tour(page, (state) => page.screenshot({ path: join(folder, `${start}-${state}.png`) }));
        await page.context().close();
      });
    },
  };

  /// A file of 50,000,000 bytes, or of some more.
  function large(more) {
    const path = join(TEMP, `${LARGEST + more}.log`);
    const line = '2026-03-02 06:00:00 a line of a large file\n';
    writeFileSync(path, Buffer.alloc(LARGEST + more, line));
    return path;
  }

  /// Walks through the states of an open file and stops in each.
  async function tour(page, stop) {
    const isNarrow = await page.evaluate(() => innerWidth < 1000);
    await press(page, 'Open a file');
    await press(page, 'Read this text');
    await stop('opening');
    await press(page, 'Close');
    const file = stored('score/files/corrow-plain.log');
    const { rows } = await give(page, file);
    await stop('missing');
    await page.locator('#mine .found button').first().click();
    await saying(page, SAYS.found);
    await stop('why');
    const { line } = rows.find((row, n) => n > 4 && row.mark === 'half');
    const choose = async () => {
      await point(page, line);
      if (isNarrow) await page.mouse.down().then(() => page.mouse.up());
      await saying(page, 'Remove this');
    };
    await choose();
    await stop('preview');
    await choose();
    if (isNarrow) await press(page, 'Remove it');
    else await page.mouse.down().then(() => page.mouse.up());
    await saying(page, 'You removed');
    await stop('removed');
    await press(page, PICTURE);
    await stop('picture');
    await press(page, 'Close');
    await give(page, stored('examples/checkout.log'));
    await stop('long');
    await give(page, made('notes.csv'));
    await stop('table');
    await press(page, SAYS.asLines);
    await isDone(page);
    await stop('lines');
    await give(page, stored('examples/beats.log'));
    await stop('none');
    await give(page, stored('examples/bad.log'));
    await stop('nothing');
    await give(page, { ...made('hostile.log'), name: `${'a-very-long-name-'.repeat(12)}.log` });
    await stop('hostile');
    await give(page, made('wide.log'));
    await stop('wide');
    await page.setInputFiles('#file', large(0));
    await until(page, () => /^Reading \d/.test(document.querySelector('#my-title')?.textContent));
    await stop('reading');
    await give(page, { name: 'large.log', path: large(1) });
    await stop('large');
    await give(page, { name: 'photo.bin', bytes: Buffer.from('a\0b') });
    await stop('binary');
  }

  /// The time limits, tested before anything else runs, so that the browser has the machine to itself.
  /// A busy machine can only make it slower, so the best of three counts.
  async function timing(check) {
    const long = jobs(1001, [101, 1501]);
    const grid = table(31, 64, [[5, 6]], (day, shop) => (day * 7 + shop * 13) % 90);
    for (const [what, file] of [['a log of 2,000 lines', { name: 'speed.log', bytes: bytesOf(long) }],
      ['a table of 1,984 lines, all of them drawn', { name: 'speed.csv', bytes: bytesOf(grid) }]]) {
      const tries = [];
      let lines = 0;
      for (let n = 0; n < 3; n++) {
        const page = await open({ reducedMotion: 'no-preference' });
        await page.evaluate(() => {
          window.took = {};
          document.querySelector('#file').addEventListener('change', () => {
            const start = performance.now();
            const note = () => {
              const is = {
                missing: document.querySelector('#mine .found li') && document.querySelector('#rows .ghost em'),
                audit: document.querySelectorAll('#mine .key .count').length === 3 && !!document.querySelector('#rows .mark'),
              };
              // Counted only once the browser has drawn it.
              for (const [name_, isThere] of Object.entries(is)) {
                if (isThere && !window.took[name_]) {
                  window.took[name_] = Infinity;
                  requestAnimationFrame(() => setTimeout(() => { window.took[name_] = Math.round(performance.now() - start); }));
                }
              }
            };
            new MutationObserver(note).observe(document.body, { childList: true, subtree: true });
          }, { capture: true });
        });
        const seen = await give(page, file);
        lines = seen.rows.filter(isReal).length;
        await until(page, () => window.took.missing < Infinity && window.took.audit < Infinity);
        tries.push(await page.evaluate(() => window.took));
        await page.context().close();
      }
      const best = (name_) => Math.min(...tries.map((one) => one[name_]));
      check(`${what}: its missing lines within 1 second`, best('missing') <= 1000, `${lines} lines drawn, ${tries.map((one) => one.missing).join(', ')} ms`);
      check(`${what}: every line audited within 5 seconds`, best('audit') <= 5000, `${tries.map((one) => one.audit).join(', ')} ms`);
    }
  }

  /// Lines that are very long. What is on the screen stays short, and the page stays quick. This runs
  /// alone, because it is timed and heavy.
  async function huge(check) {
    const page = await open(still);
    const clean = await watch(check, page);
    // A machine with nothing else to do needs three seconds at most. The limit is for a busy one.
    const within = 10_000;
    for (const name_ of ['five-million.log', 'wide.log']) {
      const long = made(name_);
      const due = await ask(long);
      await page.evaluate(() => document.querySelector('#file').addEventListener('change', () => { window.began = performance.now(); }, { capture: true, once: true }));
      const seen = await give(page, long);
      const took = await page.evaluate(() => Math.round(performance.now() - window.began));
      const not = compare(seen, due, long);
      check(`${name_}: reads like the command`, !not.length, quote(not));
      check(`${name_}: is read within ${within / 1000} seconds`, took < within, `${took} ms`);
      const at = name_ === 'wide.log' ? 42 : 600;
      const words = seen.rows.find((row) => row.line === at).text;
      check(`${name_}: a long line says how much is not shown`, words.length < 2100 && / \.\.\. and [\d,]+ more characters$/.test(words)
        && Number(words.match(/and ([\d,]+) more/)[1].replaceAll(',', '')) + words.indexOf(' ... and ') === due.texts[at - 1].length, words.slice(-60));
      const before = Date.now();
      const result = await removeOne(page, long, due, at, false);
      check(`${name_}: the long line can be removed`, !result.wrong.length && Date.now() - before < 2 * within, `${Date.now() - before} ms${quote(result.wrong)}`);
      await clean(name_);
    }
    await page.context().close();
  }

  /// The browsers of one machine share one clipboard, so this runs alone too.
  async function clipboard(check) {
    const file = stored('examples/checkout.log');
    const { screen } = await ask(file);
    const page = await open(still);
    await give(page, file);
    await press(page, COPY);
    const isSaid = await saying(page, SAYS.copied);
    await press(page, 'Open another');
    await page.locator('dialog textarea').focus();
    await page.keyboard.press('ControlOrMeta+v');
    await until(page, () => document.querySelector('dialog textarea').value);
    const text = await page.locator('dialog textarea').inputValue();
    check('the report arrives in the clipboard, and can be pasted', isSaid && text === screen, text === screen ? `${text.length} characters` : `"${text.slice(0, 80)}"`);
    await page.context().close();
  }

  // ---- Run it all ----

  const { report, attempt } = told;
  const only = process.env.ONLY?.split(',');
  const isWanted = ([part]) => !only || only.includes(part);
  for (const [part, run] of Object.entries({ timing, clipboard, huge }).filter(isWanted)) report(await attempt(part, run));
  // The long parts first, so that none is left over at the end.
  const order = ['compared', 'widths', 'hostile', 'removingMore', 'removingLogs', 'removingTables', 'long'];
  const rank = ([part]) => (order.includes(part) ? order.indexOf(part) : order.length);
  const jobs_ = Object.entries(PARTS).filter(isWanted).sort((a, b) => rank(a) - rank(b));
  const done = await each(jobs_, 4, async ([part, run]) => {
    const start = Date.now();
    const lines = await attempt(part, run);
    if (only) lines.push([`${part} took ${Date.now() - start} ms`, true, '']);
    return lines;
  });
  done.forEach(report);
  return told.end(browsing);
}

await main(test);
