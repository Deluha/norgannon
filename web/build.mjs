// Builds the page: one file, web/dist/index.html.
//
// usage: cargo build --release
//        cargo build -p page-engine --profile page --target wasm32-unknown-unknown
//        node web/build.mjs
//
// It asks the ordinary `nor` command about the record, then really takes out every line, one at a
// time, and asks again. What came of it goes into the page. If one mark is not what happened, there
// is no page. Then change the record, never the result. NOR=path uses another copy of the command.
import { execFile, execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism } from 'node:os';
import { fileURLToPath } from 'node:url';
import { Script, runInNewContext } from 'node:vm';
import { about } from './about.mjs';
import { clock, files, night, written } from './record.mjs';
import { MARKS, STORY, reason } from './story.js';

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const NOR = process.env.NOR ?? here(`../target/release/nor${process.platform === 'win32' ? '.exe' : ''}`);
const ENGINE = process.env.ENGINE ?? here('../target/wasm32-unknown-unknown/page/page_engine.wasm');
const LIMIT = 60 * 1024; // both from docs/page.md section 9
const ENGINE_LIMIT = 200 * 1024;
// The third lock of docs/page.md section 8, before anything else in the frame.
const NO_WEBRTC = 'delete window.RTCPeerConnection; delete window.webkitRTCPeerConnection;';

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
  const left = lines.flatMap((_, at) => (isGone(at) ? [] : [{ ...lines[at], at }]));
  return json.reports.flatMap((report) => {
    insist(report.count === report.absent.length && report.count > 0, `nor counts ${report.count} lines but shows ${report.absent.length}`);
    return report.absent.map((absent) => {
      insist(!absent.or && !absent.numbers, `nor is not sure what is missing: ${absent.text}`);
      const text = absent.parts.map(unknown).join('');
      const [lo, hi] = absent.place;
      const ghost = { label: report.label, text, absent, left, why: report, isWhole: !absent.parts.some((part) => part.unknown),
        // Between these two lines of the whole record nor looks for it.
        range: [left[lo - 1]?.at ?? -1, left[hi - 1]?.at ?? lines.length] };
      return { ...ghost, ...drawnIn(ghost) };
    });
  });
}

function drawnIn({ absent, left }) {
  const { after, time, isDue } = about(absent, left);
  return { place: left[after - 1]?.at ?? -1, time, isDue };
}

/// Two lines may be missing side by side. Then each is drawn as if the other had come back:
/// otherwise a disc could be put back before it was heard. `later` says that the second of them
/// belongs behind the first, if both stand after the same line.
function besides(ghost, other) {
  const at = ghost.left.filter((line) => line.at <= other.place).length;
  const left = [...ghost.left.slice(0, at), { at: other.place, time: other.time, text: other.text, isOther: true }, ...ghost.left.slice(at)];
  const [lo, hi] = ghost.absent.place;
  const shift = (line) => (line > at ? line + 1 : line);
  const absent = { ...ghost.absent, place: [shift(lo), shift(hi)], likely: shift(ghost.absent.likely) };
  const { after, time, isDue } = about(absent, left);
  const place = left[after - 1]?.at ?? -1;
  return { ...ghost, place, time, isDue, later: place === other.place && left.slice(0, after).some((line) => line.isOther) };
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
  const timed = lines.map(({ time }, at) => ({ at, time, text: texts[at] }));
  const without = async (isGone) => {
    const json = await ask(all.filter((_, at) => !isGone(at)));
    return ghosts(json, timed, isGone);
  };

  const whole = await ask(all, '--audit');
  const before = ghosts(whole, timed, () => false);
  insist(before.length === 1 && before[0].label === 'missing', `${name} should lack exactly one line, not ${told(before)}`);
  const [old] = before;
  // The line after which Corrow's disc was never put back.
  const heard = lines.findLastIndex(({ label }) => label === 'heard');
  insist(old.text === `${texts[heard].match(/disc \d+/)[0]} put back`.replace(/^/, 'shelf: ') && old.place === heard, `${name}: ${old.text} is not what Corrow left undone`);
  const isOld = (ghost) => ghost.label === 'missing' && ghost.text === old.text;
  const FATES = { r: 'rebuild', n: 'notice', v: 'vanish' };
  const kinds = kindsOf(texts);
  insist(whole.marks.length === texts.length && /^[rnv]+$/.test(whole.marks), `${name}: these are no marks: ${whole.marks}`);
  const firstOpening = lines.findIndex(({ label }) => label === 'open');

  const marked = await each(texts, async (text, gone) => {
    const fate = FATES[whole.marks[gone]];
    const found = await without((at) => at === gone);
    const where = `${name}, line ${gone + 1}, "${text}", marked ${fate}`;
    insist(found.filter(isOld).length === 1, `${where}: the line that was missing before must be told once, not ${told(found)}`);
    const news = found.filter((ghost) => !isOld(ghost));
    // nor mentions such a line under "not counted". The page says so, and why.
    const isUncounted = gone === firstOpening && news.length === 1 && news[0].label === 'edge' && news[0].text === text;
    const counted = isUncounted ? [] : news;
    insist(counted.length === (fate === 'vanish' ? 0 : 1), `${where}: nor told ${told(counted)}`);

    const line = { time: lines[gone].time, text, fate };
    if (isUncounted) line.edge = 'uncounted';
    else if (gone === 0 || gone === texts.length - 1) line.edge = 'edge';
    insist(!line.edge || fate === 'vanish', `${where}: it stands at the edge`);

    const [ghost] = counted;
    let still = found.find(isOld);
    if (ghost) {
      insist(ghost.label === 'missing', `${where}: called ${ghost.label}`);
      insist(fate === 'rebuild' ? ghost.text === text : !ghost.isWhole && fits(ghost, text) && says(ghost, kinds[gone]), `${where}: came back as "${ghost.text}"`);
      insist(ghost.range[0] < gone && gone < ghost.range[1], `${where}: nor looks for it elsewhere`);
      insist(ghost.place === gone - 1 && Math.abs(ghost.time - line.time) <= 1, `${where}: drawn after line ${ghost.place + 1}, at ${clock(ghost.time)}`);
      still = besides(still, ghost);
      line.ghost = drawn(ghost);
      if (ghost.isDue) {
        const isOnClock = whole.held_by[gone].reasons.some(({ rule }) => rule === 'clock');
        insist(ghost.time === line.time && isOnClock, `${where}: it was not due at ${clock(ghost.time)}`);
        line.ghost.due = true;
      }
    }
    const isBehind = gone === heard ? still.place === heard - 1 && still.later : still.place === heard && !still.later;
    insist(isBehind, `${where}: "${old.text}" is drawn after line ${still.place + 1}`);
    if (still.place !== old.place || still.time !== old.time) line.old = { ...drawn(still), ...(still.later && { later: true }) };

    const { reasons: habits, more } = whole.held_by[gone];
    insist((habits.length > 0) === (fate !== 'vanish') && more < 20, `${where}: ${habits.length} reasons and ${more} more`);
    for (const habit of habits) insist(isSound(habit, gone, { kinds, texts, lines: timed }), `${where}: this reason is wrong: ${JSON.stringify(habit)}`);
    return { ...line, ...reasons(habits, more, kinds[gone]) };
  });

  // Each visitor leaves as if he or she had never come. Corrow is no visitor.
  const ids = [...new Set(lines.flatMap(({ visit }) => visit ?? []))];
  const corrow = ids.pop();
  insist(texts[lines.findIndex(({ visit }) => visit === corrow)].includes('Corrow'), 'Corrow should come last');
  const visits = await each(ids, async (id) => {
    const gone = lines.flatMap(({ visit }, at) => (visit === id ? [at] : []));
    const found = await without((at) => lines[at].visit === id);
    const news = found.filter((ghost) => !isOld(ghost) && ghost.label !== 'edge');
    const where = `${name}, without visit ${id}`;
    insist(found.filter(isOld).length === 1 && found.find(isOld).place === old.place, `${where}: nor told ${told(found)}`);
    const opening = texts[gone[0]];
    for (const ghost of news) {
      const isIts = news.length === 1 && ghost.label === 'missing' && fits(ghost, opening) && ghost.text.endsWith(`, visit ${id}`);
      const isThere = ghost.range[0] < gone[0] && ghost.range[1] > gone[0] && lines.slice(ghost.place + 1, gone[0]).every(({ visit }) => !visit)
        && (ghost.place < gone[0] || lines.slice(gone.at(-1) + 1, ghost.place + 1).every(({ visit }) => !visit));
      const left = timed.filter((_, at) => !gone.includes(at));
      const around = [left.findLast(({ at }) => at <= ghost.place), left.find(({ at }) => at > ghost.place)];
      const isThen = around[0].time <= ghost.time && ghost.time <= around[1].time;
      insist(isIts && isThere && isThen, `${where}: nor told ${told(news)}`);
    }
    return { gone, news };
  });
  const { gone, news } = visits[2];

  return {
    lines: marked,
    old: { ...drawn(old), why: reasonOf(old, kinds) },
    visit: { who: callerAt(texts, gone[0]), gone, ghosts: news.map(drawn), before: callerAt(texts, gone[0] - 1, -1), after: callerAt(texts, gone.at(-1) + 1, 1) },
    visits: { all: ids.length, noticed: visits.filter((visit) => visit.news.length).length },
  };
}

const drawn = ({ text, place, time }) => ({ text, place, time });
const told = (found) => JSON.stringify(found.map(({ label, text, place }) => [label, text, place + 1]));

/// Does the report have every word that lines of this kind share?
function says(ghost, kind) {
  let from = 0;
  return kind.split('{?}').every((piece) => {
    const at = ghost.text.indexOf(piece, from);
    from = at + piece.length;
    return at >= 0;
  });
}

/// A reason is shown to people, so it is held against the record: the lines it rests on are near and
/// of the kinds it names, and how often the habit held is counted anew.
function isSound(habit, gone, { kinds, texts, lines }) {
  const { rule, because, held, of, after, before } = habit;
  const isThere = (kind) => because.some((line) => kinds[line - 1] === kind);
  const isNear = because.length > 0 && because.every((line) => Math.abs(line - 1 - gone) <= 60);
  const named = { after: [after ?? before], before: [before ?? after] }[rule] ?? [after, before].filter(Boolean);
  if (!isNear || !named.every(isThere)) return false;
  if (rule === 'clock' || rule === 'number') {
    const all = lines.filter((_, at) => kinds[at] === kinds[gone]);
    const what = ({ time, text }) => (rule === 'clock' ? time : Number(text.match(/\d+$/)[0]));
    const step = Number(habit.why.match(rule === 'clock' ? / come every (\d+) minutes, / : / goes up by (\d+) /)[1]);
    const steps = all.slice(1).map((line, at) => what(line) - what(all[at]));
    return named.every((kind) => kind === kinds[gone]) && of === steps.length && held === steps.filter((one) => one === step).length;
  }
  const [trueHeld, trueOf] = recount(habit, kinds[gone], kinds, texts);
  return held === trueHeld && of === trueOf && 20 * (of - held) <= held;
}

/// How often a habit held, and how often it could have: [held, of]. Bells and remarks may come at any
/// moment, so they do not count as neighbours, unless the habit names one.
function recount({ rule, by, after, before }, kind, kinds, texts) {
  const shared = { 'disc {?}': /disc (\d+)/, 'by {?}': / (?:by|for|after) ([A-Z]\w+)/ }[by];
  const groups = new Map();
  kinds.forEach((one, at) => {
    if (/^(glass|clock): /.test(one)) return;
    const name = shared ? texts[at].match(shared)?.[1] : 'all';
    if (name) groups.set(name, [...(groups.get(name) ?? []), one]);
  });
  let [held, of] = [0, 0];
  const count = (isHeld) => { of++; held += isHeld; };
  for (const group of groups.values()) {
    const ends = [null, ...group, null];
    if (rule !== 'between') {
      // After a line of one kind, or before it, comes this one.
      const [beside, way] = rule === 'after' ? [after, 1] : [before, -1];
      ends.forEach((one, at) => {
        if (one === beside && (beside !== null || at === (way > 0 ? 0 : ends.length - 1))) count(ends[at + way] === kind);
      });
      continue;
    }
    // Between the two, whether this one is there or not.
    for (let at = 0; at + 1 < ends.length; at++) {
      if (ends[at] !== after) continue;
      const isIn = ends[at + 1] === kind;
      if (ends[at + (isIn ? 2 : 1)] === before) count(isIn);
    }
  }
  return [held, of];
}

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
function reasons(all, more, kind) {
  const why = [];
  for (const one of all) {
    const say = reason(one, kind);
    if (!why.some((other) => other.say === say)) why.push({ say, on: one.because.map((line) => line - 1) });
  }
  why.sort((a, b) => a.say.length - b.say.length);
  return { ...(why.length && { why }), ...(more && { more }) };
}

/// The same for the line that was missing before: nor gives its reason as a sentence with line
/// numbers, which the page does not show. So it names the two lines beside it.
function reasonOf({ text, place, why: { why, because, held, of } }, kinds) {
  insist(/stands between lines like/.test(why) && because[0] === place + 1 && because[1] === place + 2, `no words for this reason: ${why}`);
  insist(held < of && 20 * (of - held) <= held && why.startsWith(`${held} of ${of} times`), `this is no habit: ${why}`);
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
  // A build that stops must not leave the page before it standing.
  rmSync(here('dist'), { recursive: true, force: true });
  insist(existsSync(NOR), `${NOR} is not there. Run cargo build --release first`);
  insist(existsSync(ENGINE), `${ENGINE} is not there. Run cargo build -p page-engine --profile page --target wasm32-unknown-unknown first`);
  const lines = night();
  for (const [name, text] of Object.entries(files(lines))) {
    insist(read(`../score/files/${name}`) === text, `score/files/${name} is another night. Run node web/record.mjs, then see docs/scoreboard.md section 5`);
  }
  const [plain, numbered] = await Promise.all([examine(lines, false), examine(lines, true)]);
  inspect(plain, false);
  inspect(numbered, true);

  const { rows, key } = plainly(plain);
  const { gzipSync } = await import('node:zlib');
  const wasm = readFileSync(ENGINE);
  const small = execFileSync('xz', ['--format=lzma', '--lzma1=preset=9e,lc=3,pb=0', '--stdout'], { input: wasm, maxBuffer: 1 << 26 });
  const unpack = runInNewContext(`${read('unpack.js')}; unpack`, { Uint8Array, Uint16Array });
  insist(wasm.equals(Buffer.from(unpack(small, wasm.length))), 'the engine does not come out as it went in');
  // One script, so what the files hand to each other need not be imported. The comments stay here: a
  // visitor should not have to download them.
  const code = ['story.js', 'plain.js', 'unpack.js', 'engine.js', 'page.js', 'own.js']
    .map((name) => read(name).replace(/^export /gm, '').replace(/^import .*\n/gm, '').replace(/^ *\/\/.*\n/gm, '')).join('\n');
  insist(!/<\/script|<!--/i.test(code), 'the script would end too early');
  new Script(code); // throws if two files use one name
  const style = `\n${read('page.css').replace(/\/\*.*?\*\/\n?/gs, '')}`;
  const script = `\n'use strict';\n${NO_WEBRTC}\n${code}`;
  const found = JSON.stringify(packed({ plain, numbered })).replaceAll('<', '\\u003c');
  const filled = (name, parts) => read(name).replace(/\{\{([A-Z]+)\}\}/g, (_, part) => parts[part]);
  const framed = (engine) => filled('frame.html', { STYLE: style, ENGINE: engine, SIZE: wasm.length, FOUND: found, SCRIPT: script })
    .replaceAll('&', '&amp;').replaceAll('"', '&quot;');
  // docs/page.md section 8. The frame takes on this policy.
  const policy = `default-src 'none'; script-src ${locked(script)} 'wasm-unsafe-eval'; worker-src blob:; style-src ${locked(style)}; `
    + "img-src data: blob:; connect-src 'none'; form-action 'none'; base-uri 'none'";
  const pageWith = (engine) => filled('page.html', { POLICY: policy, STYLE: style, KEY: key, ROWS: rows, FRAME: framed(engine) });
  const page = pageWith(small.toString('base64'));

  const weight = (what) => gzipSync(what, { level: 9 }).length;
  const [all, without, engine] = [weight(page), weight(pageWith('')), small.length];
  insist(without <= LIMIT, `the page is ${without} bytes compressed without the engine, more than ${LIMIT}`);
  insist(engine <= ENGINE_LIMIT, `the engine is ${engine} bytes compressed, more than ${ENGINE_LIMIT}`);
  mkdirSync(here('dist'), { recursive: true });
  writeFileSync(here('dist/index.html'), page);

  for (const [name, record] of Object.entries({ plain, numbered })) {
    const count = (fate) => record.lines.filter((line) => line.fate === fate).length;
    console.log(`${name.padEnd(9)} ${record.lines.length} lines removed one at a time, every mark true: `
      + `${count('rebuild')} written back, ${count('notice')} noticed, ${count('vanish')} lost. `
      + `Whole visits noticed: ${record.visits.noticed} of ${record.visits.all}`);
  }
  const kb = (bytes) => `${(bytes / 1024).toFixed(1)} KB`;
  console.log(`web/dist/index.html: ${kb(page.length)}, ${kb(all)} compressed. Without the engine ${kb(without)}, the engine alone ${kb(engine)}`);
}

await build();
