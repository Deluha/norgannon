// Builds the page: one file, web/dist/index.html.
//
// usage: cargo build --release && node web/build.mjs
//
// It asks the ordinary `nor` command about the record, then really takes out every line, one at a
// time, and asks again. What came of it goes into the page. If one mark is not what happened, there
// is no page. Then change the record, never the result. NOR=path uses another copy of the command.
import { execFile } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { fileURLToPath } from 'node:url';
import { about } from './about.mjs';
import { clock, files, night, written } from './record.mjs';
import { MARKS, STORY, reason } from './story.js';

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const NOR = process.env.NOR ?? here(`../target/release/nor${process.platform === 'win32' ? '.exe' : ''}`);
const LIMIT = 60 * 1024; // docs/page.md section 9

const insist = (ok, what) => {
  if (!ok) throw new Error(what);
};

// ---- Asking nor ----

/// The JSON of nor about these lines. Exit code 1 only says that something is missing.
function ask(lines, ...options) {
  return new Promise((done, failed) => {
    const nor = execFile(NOR, [...options, '--json', '-'], { maxBuffer: 1 << 28 }, (error, out, complaint) => {
      if (error && error.code !== 1) failed(new Error(complaint || error.message));
      else done(JSON.parse(out));
    });
    nor.stdin.on('error', () => {}); // what went wrong is told above
    nor.stdin.end(lines.join('\n') + '\n');
  });
}

/// Runs a job for each item, a few side by side.
async function each(items, job) {
  const out = [];
  let next = 0;
  await Promise.all(Array.from({ length: availableParallelism() }, async () => {
    while (next < items.length) {
      const at = next++;
      out[at] = await job(items[at], at);
    }
  }));
  return out;
}

const unknown = (part) => (part.unknown ? '?' : part.fixed ?? part.value);

/// Every line that nor reports in a copy of the record from which some lines are gone.
/// `place` is the line of the whole record after which it is drawn, -1 before the first.
function ghosts(json, lines, isGone) {
  const left = lines.flatMap((_, at) => (isGone(at) ? [] : [at]));
  const there = left.map((at) => lines[at]);
  return json.reports.flatMap((report) => report.absent.map((absent) => {
    insist(!absent.or && !absent.numbers, `nor is not sure what is missing: ${absent.text}`);
    const { after, time } = about(absent, there);
    const text = absent.parts.map(unknown).join('');
    return { label: report.label, text, isWhole: !absent.parts.some((part) => part.unknown), place: after ? left[after - 1] : -1, time, why: report };
  }));
}

/// Could this be the line, apart from the words that nor does not know?
function fits(ghost, text) {
  let from = 0;
  return ghost.text.split('?').every((piece, n) => {
    const at = text.indexOf(piece, from);
    from = at + piece.length;
    return n ? at >= 0 : at === 0;
  });
}

// ---- One copy of the record ----

async function examine(lines, numbered) {
  const name = numbered ? 'the numbered night' : 'the night';
  const all = written(lines, numbered);
  const texts = all.map((line) => line.slice(6));
  const timed = lines.map(({ time }, at) => ({ time, text: texts[at] }));
  const without = async (isGone) => {
    const json = await ask(all.filter((_, at) => !isGone(at)));
    return ghosts(json, timed, isGone);
  };

  const whole = await ask(all, '--audit');
  const before = ghosts(whole, timed, () => false);
  insist(before.length === 1 && before[0].label === 'missing', `${name} should lack exactly one line: ${JSON.stringify(before)}`);
  const [old] = before;
  const FATES = { r: 'rebuild', n: 'notice', v: 'vanish' };
  const kinds = kindsOf(texts);

  const marked = await each(texts, async (text, gone) => {
    const fate = FATES[whole.marks[gone]];
    const found = await without((at) => at === gone);
    const where = `${name}, line ${gone + 1}, "${text}", marked ${fate}`;
    const isOld = (ghost) => ghost.label === 'missing' && ghost.text === old.text;
    const still = found.find(isOld);
    insist(still, `${where}: without it, the line that was missing before is no longer told`);
    const news = found.filter((ghost) => ghost !== still);
    const counted = news.filter((ghost) => ghost.label !== 'edge');
    const [ghost] = counted;
    insist(counted.length === (fate === 'vanish' ? 0 : 1), `${where}: nor told ${JSON.stringify(counted.map((g) => [g.label, g.text]))}`);
    if (ghost) {
      insist(ghost.label === 'missing', `${where}: called ${ghost.label}`);
      insist(fate === 'rebuild' ? ghost.text === text : !ghost.isWhole && fits(ghost, text), `${where}: came back as "${ghost.text}"`);
    }
    const line = { time: lines[gone].time, text, fate };
    // nor mentions such a line under "not counted". The page says why it does not count.
    const isEdge = gone === 0 || gone === texts.length - 1 || news.some((g) => g.label === 'edge');
    if (isEdge) insist(fate === 'vanish', `${where}: it stands at the edge`);
    if (isEdge) line.edge = true;
    if (ghost) line.ghost = drawn(ghost);
    if (still.place !== old.place || still.time !== old.time) line.old = drawn(still);
    return { ...line, ...reasons(whole.held_by[gone], kinds[gone]) };
  });

  // Each visitor leaves as if he or she had never come. Corrow is no visitor.
  const ids = [...new Set(lines.flatMap(({ visit }) => visit ?? []))];
  const corrow = ids.pop();
  insist(texts[lines.findIndex(({ visit }) => visit === corrow)].includes('Corrow'), 'Corrow should come last');
  const visits = await each(ids, async (id) => {
    const isGone = (at) => lines[at].visit === id;
    const found = await without(isGone);
    const news = found.filter((ghost) => ghost.label !== 'edge' && ghost.text !== old.text);
    return { id, isGone, news, old: found.find((ghost) => ghost.text === old.text) };
  });
  // How well the missing lines are placed, for whoever changes about.mjs.
  const back = marked.flatMap((line, at) => (line.ghost ? [{ ...line, at }] : []));
  const drawing = { all: back.length, place: back.filter((x) => x.ghost.place === x.at - 1).length,
    minute: back.filter((x) => x.ghost.time === x.time).length };
  const quill = visits[2];
  insist(quill.old && quill.old.place === old.place, `${name}: without the visit, the line that was missing before has moved`);
  const gone = lines.flatMap((_, at) => (quill.isGone(at) ? [at] : []));
  insist(quill.news.length === (numbered ? 1 : 0), `${name}: a whole visit was answered with ${quill.news.length} lines`);

  const rule = reasonOf(old, whole, kinds);
  return {
    lines: marked,
    old: { ...drawn(old), why: rule },
    visit: { who: callerAt(texts, gone[0]), gone, ghosts: quill.news.map(drawn), before: callerAt(texts, gone[0] - 1, -1), after: callerAt(texts, gone.at(-1) + 1, 1) },
    visits: { all: ids.length, noticed: visits.filter((visit) => visit.news.length).length },
    drawing,
  };
}

const drawn = ({ text, place, time }) => ({ text, place, time });

/// The name in the nearest opening of the door, from a line on.
function callerAt(texts, from, step = 1) {
  for (let at = from; texts[at]; at += step) {
    const name = texts[at].match(/^door: opened by (\w+)/);
    if (name) return name[1];
  }
  throw new Error('nobody came in there');
}

/// What to call each line in a sentence: names and numbers are left open, as nor leaves them.
function kindsOf(texts) {
  return texts.map((text) => (text.startsWith('glass: ') ? text
    : text.replace(/\d+/g, '{?}').replace(/ (by|for|after) [A-Z]\w+/, ' $1 {?}')));
}

/// At most two reasons, the plainest first, and the same habit only once.
function reasons({ reasons: all, more }, kind) {
  const why = [];
  for (const one of all) {
    const say = reason(one, kind);
    const known = why.find((other) => other.say === say);
    if (known) more++;
    else why.push({ say, on: one.because.map((line) => line - 1) });
  }
  why.sort((a, b) => a.say.length - b.say.length);
  return { ...(why.length && { why }), ...(more && { more }) };
}

/// The same for the line that was missing before: nor gives its reason as a sentence with line
/// numbers, which the page does not show. So it names the two lines beside it.
function reasonOf({ text, why: { why, because, held, of } }, whole, kinds) {
  insist(/stands between lines like/.test(why) && because.length === 2, `no words for this reason: ${why}`);
  const [after, before] = because.map((line) => kinds[line - 1]);
  return reason({ rule: 'between', after, before, held, of }, kindsOf([text])[0]);
}

// ---- What the record must be like ----

function inspect({ lines, visits }, numbered) {
  const share = lines.filter((line) => line.fate === 'vanish' && line.text.startsWith('glass: ')).length / lines.length;
  insist(share >= 0.1 && share <= 0.15, `${(100 * share).toFixed(1)}% of the lines are remarks that may vanish, not 10% to 15%`);
  insist(lines.slice(0, 20).filter((line) => line.fate === 'vanish').length >= 3, 'fewer than three lines near the top may vanish');
  insist(lines.length <= 360, 'the disc has room for 360 lines');
  insist(visits.noticed === (numbered ? visits.all - 1 : 0), `${visits.noticed} of ${visits.all} whole visits were noticed`);
}

// ---- The page ----

const escaped = (text) => text.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);

/// The record and the key as plain text, for browsers without scripts. page.js draws both anew.
function plainly({ lines, old }) {
  const row = (fate, mark, time, text, note) => `<li class="${fate}"><div class="row"><span class="${mark}">${mark === 'plus' ? '+' : ''}</span>`
    + `<time>${time}</time> <span class="words">${escaped(text)}</span>${note}</div></li>`;
  const rows = lines.flatMap((line, at) => {
    const mine = row(line.fate, 'mark', clock(line.time), line.text, `<span class="unseen">. If removed: ${MARKS[line.fate].row}.</span>`);
    return at === old.place ? [mine, row('ghost', 'plus', `about ${clock(old.time)}`, old.text, ' <em>missing</em>')] : [mine];
  });
  const key = Object.entries(MARKS).map(([fate, { key: words }]) => `<li class="${fate}"><span class="mark"></span><span>${words}</span>`
    + `<span class="count">${Math.round((100 * lines.filter((line) => line.fate === fate).length) / lines.length)}%</span></li>`);
  key.push(`<li class="before"><span class="plus">+</span><span>${STORY.before.text}</span><span class="count">${STORY.before.count(1)}</span></li>`);
  return { rows: rows.join('\n'), key: key.join('\n') };
}

const read = (name) => readFileSync(here(name), 'utf8').replaceAll('\r\n', '\n');
const locked = (text) => `'sha256-${createHash('sha256').update(text).digest('base64')}'`;

/// Two reasons are often the same sentence for many lines, so each sentence is kept once.
function packed(found) {
  const sentences = [];
  const number = new Map();
  const keep = (say) => {
    if (!number.has(say)) number.set(say, sentences.push(say) - 1);
    return number.get(say);
  };
  for (const { lines } of Object.values(found)) {
    for (const line of lines) line.why = line.why?.map(({ say, on }) => [keep(say), on]);
  }
  return { sentences, ...found };
}

async function build() {
  insist(existsSync(NOR), `${NOR} is not there. Run cargo build --release first`);
  const lines = night();
  for (const [name, text] of Object.entries(files(lines))) {
    insist(read(`../score/files/${name}`) === text, `score/files/${name} is another night. Run node web/record.mjs, then see docs/scoreboard.md section 5`);
  }
  const [plain, numbered] = await Promise.all([examine(lines, false), examine(lines, true)]);
  inspect(plain, false);
  inspect(numbered, true);

  const { all, place, minute } = plain.drawing;
  console.log(`Of ${all} lines that come back, ${place} stand in their own place and ${minute} have the right minute`);
  delete plain.drawing;
  delete numbered.drawing;

  const { rows, key } = plainly(plain);
  const style = `\n${read('page.css')}`;
  // One script, so what the two files hand to each other need not be imported.
  const script = `\n'use strict';\n${read('story.js').replace(/^export /gm, '')}\n${read('page.js').replace(/^import .*\n/gm, '')}`;
  const policy = `default-src 'none'; script-src ${locked(script)}; style-src ${locked(style)}; img-src data:; `
    + "connect-src 'none'; form-action 'none'; base-uri 'none'";
  const found = JSON.stringify(packed({ plain, numbered })).replaceAll('<', '\\u003c');
  const parts = { POLICY: policy, STYLE: style, KEY: key, ROWS: rows, FOUND: found, SCRIPT: script };
  const page = read('page.html').replace(/\{\{([A-Z]+)\}\}/g, (_, name) => parts[name]);

  const { gzipSync } = await import('node:zlib');
  const size = gzipSync(page, { level: 9 }).length;
  insist(size <= LIMIT, `the page is ${size} bytes compressed, more than ${LIMIT}`);
  mkdirSync(here('dist'), { recursive: true });
  writeFileSync(here('dist/index.html'), page);

  for (const [name, record] of Object.entries({ plain, numbered })) {
    const count = (fate) => record.lines.filter((line) => line.fate === fate).length;
    console.log(`${name.padEnd(9)} ${record.lines.length} lines removed one at a time, every mark true: `
      + `${count('rebuild')} written back, ${count('notice')} noticed, ${count('vanish')} lost. `
      + `Whole visits noticed: ${record.visits.noticed} of ${record.visits.all}`);
  }
  console.log(`web/dist/index.html: ${(page.length / 1024).toFixed(0)} KB, ${(size / 1024).toFixed(1)} KB compressed`);
}

await build();
