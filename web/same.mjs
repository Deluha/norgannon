// Is the engine in the page the same as the command? Byte for byte, on every log and table in
// examples/ and score/files/, on copies with some lines gone, and on hostile files made up here.
//
// usage: node web/build.mjs && node web/same.mjs
//
// It takes the engine out of the finished page, so it tests what would be published. ENGINE=path
// takes a .wasm file instead, and NOR=path another copy of the command.
import { execFile } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';
import { gzipSync } from 'node:zlib';

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const isWindows = process.platform === 'win32';
// The command runs in another folder, so a path from outside must be a whole one.
const NOR = resolve(process.env.NOR ?? here(`../target/release/nor${isWindows ? '.exe' : ''}`));

// ---- The engine ----

function fromPage() {
  const page = readFileSync(here('dist/index.html'), 'utf8');
  const frame = page.match(/<iframe\b[^>]*?\ssrcdoc="([^"]*)"/)?.[1];
  if (!frame) throw new Error('web/dist/index.html has no frame with a srcdoc');
  const inside = frame.replaceAll('&quot;', '"').replaceAll('&amp;', '&');
  const [, size, text] = inside.match(/<script type="text\/plain" id="engine"(?: data-size="(\d+)")?>([^<]+)<\/script>/) ?? [];
  if (!text) throw new Error('the frame of web/dist/index.html has no engine');
  const engine = Buffer.from(text, 'base64');
  if (!size) return engine;
  // It is packed, and the page unpacks it with this function.
  const unpack = runInNewContext(`${readFileSync(here('unpack.js'), 'utf8')}; unpack`, { Uint8Array, Uint16Array });
  return Buffer.from(unpack(engine, Number(size)));
}

const source = process.env.ENGINE ? readFileSync(process.env.ENGINE) : fromPage();
const engine = await WebAssembly.compile(source);

/// Opens a file as the page does, in a copy of the engine of its own.
async function open(name, file, isLines) {
  const percents = [];
  const { exports } = await WebAssembly.instantiate(engine, { env: { progress: (percent) => percents.push(percent) } });
  const at = exports.input(name.length, file.length) >>> 0;
  new Uint8Array(exports.memory.buffer).set(Buffer.concat([name, file]), at);
  const problem = exports.read(isLines ? 1 : 0);
  const ask = (what, line = 0) => {
    const length = exports.ask(what, line) >>> 0;
    // Copied, because the next answer takes its place. The memory may have moved while it grew.
    return Buffer.from(new Uint8Array(exports.memory.buffer, exports.output() >>> 0, length));
  };
  return { problem, ask, percents };
}

// ---- The command ----

/// What the command prints about this file, in the folder of the file.
function nor(folder, name, ...options) {
  return new Promise((done, failed) => {
    execFile(NOR, [...options, '--', name], { cwd: folder, encoding: 'buffer', maxBuffer: 1 << 30 }, (error, out, complaint) => {
      if (error && typeof error.code !== 'number') failed(error);
      else done({ code: error?.code ?? 0, out, complaint: complaint.toString() });
    });
  });
}

// ---- One file, both ways ----

const PROBLEMS = [[/ is empty$/, 1], [/ looks binary /, 2], [/ is compressed\. /, 3], [/ has more than .* lines\. /, 4]];
const NEWLINE = Buffer.from('\n');
let compared = 0;
let wrong = 0;

/// Where two answers part.
function parting(page, command) {
  let at = 0;
  while (at < Math.min(page.length, command.length) && page[at] === command[at]) at++;
  const piece = (bytes) => JSON.stringify(bytes.subarray(Math.max(0, at - 30), at + 50).toString());
  return `at byte ${at}\n    page:    ${piece(page)}\n    command: ${piece(command)}`;
}

async function compare({ folder, name, isLines }) {
  const file = readFileSync(join(folder, name));
  const title = `${JSON.stringify(name)}${isLines ? ' --lines' : ''}`;
  const same = (what, page, command) => {
    compared++;
    const [a, b] = [page, command].map((text) => Buffer.from(text));
    if (a.equals(b)) return;
    wrong++;
    console.error(`DIFFERENT: ${title}, ${what}, ${parting(a, b)}`);
  };

  const options = isLines ? ['--lines'] : [];
  const [json, screen, all, audit] = await Promise.all(
    [['--json'], [], ['--json', '--audit'], ['--audit']].map((more) => nor(folder, name, ...options, ...more)),
  );
  const { problem, ask, percents } = await open(Buffer.from(name), file, isLines);

  if (json.code === 2 || problem !== 0) {
    const sentence = json.complaint.replace(/^nor: /, '').replace(/\n$/, '');
    same('the problem', ask(0), sentence);
    same('the kind of problem', String(problem), String(PROBLEMS.find(([words]) => words.test(sentence))?.[1]));
    same('the exit codes', '2,2,2,2', [json, screen, all, audit].map((ran) => ran.code).join());
    same('the other answers', Buffer.concat([1, 2, 3, 4, 5].map((what) => ask(what, 1))), '');
    return 'refused';
  }
  same('the JSON', Buffer.concat([ask(0), NEWLINE]), json.out);
  same('the screen', ask(1), screen.out);
  const { format, lines, marks } = JSON.parse(all.out);
  same('the marks', ask(2), marks);

  const numbers = Array.from({ length: lines }, (_, at) => at + 1);
  if (format === 'log') {
    // No text in the JSON can hold these letters with plain quotes around them.
    const from = all.out.indexOf('"held_by":[') + '"held_by":['.length;
    const page = numbers.map((line) => ask(3, line).toString()).join();
    same('what holds each line', page, all.out.subarray(from, all.out.length - ']}\n'.length));
  } else {
    same('what holds a row', ask(3, 1), 'null');
  }
  // The marks and the numbers come before each line, and no line has a newline in it.
  const shown = audit.out.toString().split('\n').slice(0, -1).map((line) => line.replace(/^(rebuild|notice |vanish ) +\d+  /, ''));
  same('each line', numbers.map((line) => `${ask(4, line)}\n`).join(''), shown.map((line) => `${line}\n`).join(''));

  // The command does not say on which lines a record stands. But it says how many there are.
  const records = numbers.map((line) => ask(5, line).toString());
  if (format === 'log') {
    same('the records', records.join(), numbers.map((line) => `[${line},${line},"row"]`).join());
  } else {
    const fits = (record, at) => {
      const [first, last] = JSON.parse(record);
      return first <= at + 1 && at + 1 <= last && records.slice(first - 1, last).every((other) => other === record);
    };
    same('the lines of each record', String(records.findIndex((record, at) => !fits(record, at))), '-1');
    const count = new Set(records.filter((record) => record.endsWith('"row"]'))).size;
    same('the number of records', String(count), String(JSON.parse(all.out).table.rows));
  }
  const isRising = percents.every((percent, at) => percent <= 100 && percent >= (percents[at - 1] ?? 0));
  same('the progress', String(isRising), 'true');
  return format;
}

/// Pasted text has no file. But for its name, all is as if it had one.
async function comparePasted(folder, file) {
  const name = 'pasted text';
  writeFileSync(join(folder, name), file);
  const page = await open(Buffer.alloc(0), file, false);
  const [json, screen] = await Promise.all([nor(folder, name, '--json'), nor(folder, name)]);
  const command = screen.out.toString().replaceAll(`nor '${name}'`, 'nor FILE');
  for (const [what, a, b] of [['the JSON', `${page.ask(0)}\n`, json.out.toString()], ['the screen', page.ask(1).toString(), command]]) {
    compared++;
    if (a === b) continue;
    wrong++;
    console.error(`DIFFERENT: pasted text, ${what}, ${parting(Buffer.from(a), Buffer.from(b))}`);
  }
}

// ---- The files ----

const jobs = (count) => Array.from({ length: count }, (_, at) => [
  `2026-03-01 10:${String(at % 60).padStart(2, '0')}:01 job ${4000 + at} started by user${at % 3}`,
  `2026-03-01 10:${String(at % 60).padStart(2, '0')}:02 job ${4000 + at} finished`,
]).flat();
/// One job has no end, so that there is something to report.
const log = jobs(60).filter((_, at) => at !== 61);
const day = (at) => new Date(Date.UTC(2026, 0, 1 + at)).toISOString().slice(0, 10);
const sales = Array.from({ length: 40 }, (_, at) => ['Leeds', 'York', 'Hull'].map((shop, n) => [day(at), shop, String(7 + ((at * 13 + n * 5) % 50))])).flat();
const without = sales.filter((_, at) => at !== 52);
const quoted = (rows) => `date,shop,"units\nsold"\n${rows.map(([date, shop, units], at) => `${date},${shop},"${at % 4 ? units : `${units} ""x""\n\nmore`}"\n`).join('')}`;
const utf16 = (text, isLittle) => {
  const bytes = Buffer.from(`\ufeff${text}`, 'utf16le');
  return isLittle ? bytes : bytes.swap16();
};
const text = (lines, end = '\n') => lines.join(end) + end;

/// Name and contents.
const HOSTILE = [
  ['html.log', text(log.map((line) => line.replace('user1', '<img src=x onerror=alert(1)></script>&quot;&amp;"\'')))],
  ['control.log', text(log.map((line) => line.replace('user1', '\x1b[31mred\x1b[0m\x07\x7f\u009b\u202e\u2066\u200b\u{e0041}\t\u2714\ufe0f')))],
  ['coloured.log', text(log.map((line) => `\x1b[32m${line.slice(0, 19)}\x1b[0m${line.slice(19)}`))],
  ['long-line.log', text([...log.slice(0, 40), `x ${'long '.repeat(400_000)}`, 'y'.repeat(1_000_000), ...log.slice(40)])],
  ['broken-utf8.log', Buffer.concat([Buffer.from(text(log)), Buffer.from([0xff, 0xfe, 0x20, 0xe2, 0x82, 0x0a, 0xc0, 0x80, 0x0a]), Buffer.from(text(log))])],
  ['utf16-little.log', utf16(text(log), true)],
  ['utf16-big.log', utf16(text(log), false)],
  ['utf16-odd.log', Buffer.concat([utf16(text(log), true), Buffer.from([0x3d, 0xd8, 0x41])])],
  ['utf16-zero.log', utf16('ab\0c\n', false)],
  ['utf16-empty.log', utf16('', true)],
  ['utf16.csv', utf16(`date,shop,units\n${text(without.map((row) => row.join()))}`, true)],
  ['mark.log', `\ufeff${text(log)}`],
  ['only-mark.log', '\ufeff'],
  ['no-newline.log', log.join('\n')],
  ['windows.log', text(log, '\r\n')],
  ['returns.log', text(log, '\r\r\n')],
  ['old-mac.log', text(log, '\r')],
  ['blank.log', '\n\n\r\n\n'],
  ['one.log', 'x'],
  ['empty.log', ''],
  ['zero.log', Buffer.from('a\nb\0c\n')],
  ['late-zero.log', Buffer.concat([Buffer.from(text([...log, ...log])), Buffer.from('a\0b\n')])],
  ['packed.log', gzipSync(text(log))],
  ['gap.csv', `date,shop,units\n${text(without.map((row) => row.join()))}`],
  ['windows.csv', text(['date,shop,units', ...without.map((row) => row.join())], '\r\n')],
  ['semicolons.csv', text(['date;shop;units', ...without.map((row) => row.join(';'))])],
  ['notes.csv', `# made by hand\n#\ndate,shop,units\n\n${text(without.map((row) => row.join()))}\n\r\n`],
  ['cells.csv', quoted(without)],
  ['cells-windows.csv', quoted(without).replaceAll('\n', '\r\n')],
  ['never-closed.csv', `date,shop,units\n${text(without.map((row) => row.join()))}2026-03-01,"York,7\n\n`],
  ['unread.csv', `date,shop,units\n${text(without.map((row) => row.join()))}2026-03-01,York\n2026-03-01,"Yo\nrk"\n`],
  ['hostile.csv', `date,<b>shop</b>\x1b[31m,"=un""its"\n${text(without.map((row) => row.join().replace('York', '<script>\u202e')))}`],
  // A log that is asked for with --lines as well, and has something to report.
  ['jobs.csv', text(log)],
  // Names.
  ['two words.log', text(log)],
  ["it's; $(reboot) `x` & co.log", text(log)],
  ['-f.log', text(log)],
  ['caf\u00e9 \u{1f600}.log', text(log)],
  ['\u6f22.csv', `date,shop,units\n${text(without.map((row) => row.join()))}`],
  ['a\u202eb\u200b.log', text(log)],
  ['empty one\u2028.log', ''],
  ['packed; x.log', gzipSync('x')],
];
if (!isWindows) {
  HOSTILE.push(
    ['"quoted" <b>\\.log', text(log)],
    ['\x1b[31mred\x07.log', text(log)],
    ['new\nline.csv', `date,shop,units\n${text(without.map((row) => row.join()))}`],
    ['zero \x1b.log', Buffer.from('\0')],
    ['packed\x1b.log', gzipSync('x')],
  );
}

const work = mkdtempSync(join(tmpdir(), 'nor-same-'));
const all = [];
const add = (folder, name) => {
  all.push({ folder, name, isLines: false });
  if (name.endsWith('.csv')) all.push({ folder, name, isLines: true });
};
const began = Date.now();
try {
  for (const folder of [here('../examples/'), here('../score/files/')]) {
    for (const name of readdirSync(folder).filter((name) => /\.(log|csv)$/.test(name)).sort()) {
      add(folder, name);
      // And as if somebody had taken out the same few lines on every run.
      const bytes = readFileSync(join(folder, name), 'latin1');
      const lines = bytes.match(/[^\n]*\n|[^\n]+$/g);
      const gone = [0.2, 0.47, 0.471, 0.8].map((part) => Math.floor(part * lines.length));
      const copies = join(work, folder.includes('score') ? 'score' : 'examples');
      mkdirSync(copies, { recursive: true });
      writeFileSync(join(copies, name), lines.filter((_, at) => !gone.includes(at)).join(''), 'latin1');
      add(copies, name);
    }
  }
  const made = join(work, 'made');
  mkdirSync(made);
  for (const [name, contents] of HOSTILE) {
    writeFileSync(join(made, name), contents);
    add(made, name);
  }

  const kinds = { log: 0, csv: 0, refused: 0 };
  let next = 0;
  await Promise.all(Array.from({ length: availableParallelism() }, async () => {
    while (next < all.length) kinds[await compare(all[next++])]++;
  }));
  await comparePasted(work, Buffer.from(text(log)));
  await comparePasted(work, Buffer.from(quoted(without)));
  // If these were read as something else, less would be tested than it seems.
  if (!kinds.log || !kinds.csv || !kinds.refused) throw new Error(`nothing of one kind was read: ${JSON.stringify(kinds)}`);
  const seconds = ((Date.now() - began) / 1000).toFixed(1);
  console.log(`${all.length} files, ${kinds.log} read as logs, ${kinds.csv} as tables, ${kinds.refused} refused by both. ${compared} answers compared, ${wrong} different. ${seconds} s`);
} finally {
  rmSync(work, { recursive: true, force: true });
}
process.exitCode = wrong ? 1 : 0;
