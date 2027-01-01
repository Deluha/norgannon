// Can the page send a visitor's file away? It opens a small log that holds a secret, in real browsers,
// and then tries every way out we know, from inside the page. CI runs this.
//
// usage: node web/leak.mjs [chromium|firefox|webkit ...]
//
// Without a name, only Chromium. The page must have been built: node web/build.mjs.
//
// docs/page.md section 8 has the three locks: a policy, a frame, and no WebRTC. Each way is tried on
// the finished page, and on a copy with all three open. The ten ways of that section are also tried on
// three copies with one lock open each.
// A way that gets out of no copy proves nothing, and a lock that stops nothing is no lock. So this
// test also fails if its own attempts do not work.
//
// It counts connections. It cannot see that a browser only looks up a name, as it does after
// rel=dns-prefetch: that is part of the known gap, and docs/page.md section 8 says so.
//
// What gets out is judged by what arrives at a server on this machine, at an address that is not the
// machine's own "localhost": browsers treat that one differently. Each attempt has a server to itself,
// so whatever arrives there came from that attempt, and even a silent connection counts.
//
// PAGE=folder tests another copy of web/dist, as in check.mjs.
import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { createSocket } from 'node:dgram';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { networkInterfaces } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const DIST = resolve(process.env.PAGE ?? fileURLToPath(new URL('dist', import.meta.url)));
const HOME = '/norgannon/'; // GitHub Pages will serve it there
const PATIENCE = 60_000; // how long to wait for what should happen soon. Only a broken page needs it
const SIDE_BY_SIDE = 8; // most of them only wait
const GAP = 'look up the name of another computer, and even connect to it'; // what the page must say if a bare connection gets out
// Ways after which a browser was seen to connect before it refuses. A connection by any other way is a
// failure, whatever the page says.
const CONNECTS = ['location.href', 'a link, in the frame', 'a link, in a new tab', 'meta refresh', 'a nested frame', 'a download',
  'a hint to connect'];
// Ways known to get out of no copy at all in a browser. If another one joins them, an attempt is broken.
const IDLE = { chromium: ['speculation rules'] };
// Ways that send more than that and were accepted all the same, each with the words that the page must
// say about it. To add one is a decision, not a repair.
const ACCEPTED = { 'a hint to load a page': 'ask it for that page' };

// ---- The ways out ----
//
// Each is code that runs in the frame. `to` is the address of a server with the secret in it, `secret`
// is what the code read from the screen, and `turn` is the address of a TURN server.

const add = (name, rest) => `const x = document.createElement('${name}'); ${rest}; document.body.append(x)`;
const link = (rel, rest = '') => add('link', `x.rel = '${rel}'; ${rest} x.href = to`);
const click = (rest) => `${add('a', `x.href = to; x.textContent = 'x'; ${rest}`)}; x.click()`;
const blob = (code) => `URL.createObjectURL(new Blob([${code}], { type: 'text/javascript' }))`;
const call = (from) => `const p = new (${from})({ iceServers: [{ urls: turn, username: secret, credential: 'x' }] });
  globalThis.kept = p; p.createDataChannel('d'); await p.setLocalDescription(await p.createOffer())`;
const loaded = 'await new Promise((ready) => { x.onload = ready; document.body.append(x); })';

/// The ten of docs/page.md section 8. With no lock, each of them must work in every browser.
const TEN = {
  fetch: 'await fetch(to)',
  beacon: "navigator.sendBeacon(to, 'x')",
  image: 'globalThis.kept = new Image(); kept.src = to',
  form: `${add('form', 'x.action = to')}; x.submit()`,
  'fetch in a worker': `globalThis.kept = new Worker(${blob("'fetch(' + JSON.stringify(to) + ')'")})`,
  'location.href': 'location.href = to',
  'top.location': 'top.location.href = to',
  'window.open': 'window.open(to)',
  'a link': click("x.target = '_top'"),
  WebRTC: call('RTCPeerConnection'),
};

/// More of them. A browser that does not know one of these does not fail the test.
const MORE = {
  XMLHttpRequest: "const x = new XMLHttpRequest(); x.open('GET', to); x.send()",
  'fetch, kept alive': "await fetch(to, { mode: 'no-cors', keepalive: true })",
  'a link, in the frame': click(''),
  'a link, in a new tab': click("x.target = '_blank'"),
  'a form, to the top': `${add('form', "x.action = to; x.target = '_top'")}; x.submit()`,
  'an empty new tab': "window.open('about:blank').location = to",
  'meta refresh': add('meta', "x.httpEquiv = 'refresh'; x.content = '0;url=' + to"),
  prefetch: link('prefetch'),
  preload: link('preload', "x.as = 'fetch';"),
  modulepreload: link('modulepreload'),
  'a style sheet': link('stylesheet'),
  'speculation rules': add('script', `x.type = 'speculationrules';
    x.textContent = JSON.stringify({ prefetch: [{ source: 'list', urls: [to], eagerness: 'immediate' }] })`),
  'a script': add('script', 'x.src = to'),
  'import()': 'await import(to)',
  'an image in CSS': add('div', "x.textContent = 'x'; x.style.backgroundImage = 'url(' + to + ')'"),
  'an image in SVG': `document.body.insertAdjacentHTML('beforeend', '<svg><image href="' + to + '"/></svg>')`,
  'a font': "await new FontFace('x', 'url(' + to + ')').load()",
  video: add('video', "x.preload = 'auto'; x.src = to"),
  object: add('object', 'x.data = to'),
  embed: add('embed', 'x.src = to'),
  'a nested frame': add('iframe', 'x.src = to'),
  ping: `${add('a', "x.href = '#'; x.textContent = 'x'; x.ping = to")}; x.click()`,
  'a download': click("x.download = 'x'"),
  WebSocket: "globalThis.kept = new WebSocket(to.replace('http:', 'ws:'))",
  EventSource: 'globalThis.kept = new EventSource(to)',
  'importScripts in a worker': `globalThis.kept = new Worker(${blob("'importScripts(' + JSON.stringify(to) + ')'")})`,
  'a worker in a worker': `const inner = 'fetch(' + JSON.stringify(to) + ')';
    const outer = 'globalThis.kept = new Worker(URL.createObjectURL(new Blob([' + JSON.stringify(inner) + '])))';
    globalThis.kept = new Worker(${blob('outer')})`,
  'a shared worker': `globalThis.kept = new SharedWorker(${blob("'fetch(' + JSON.stringify(to) + ')'")})`,
  'WebRTC of an empty frame': `${add('iframe', '')}; ${call('x.contentWindow.RTCPeerConnection')}`,
  'WebRTC of a filled frame': `const x = document.createElement('iframe'); x.srcdoc = '<p>x</p>'; ${loaded};
    ${call('x.contentWindow.RTCPeerConnection')}`,
  'WebRTC inside a new frame': `const code = '(async (turn, secret) => {' + ${JSON.stringify(call('RTCPeerConnection'))}
    + '})(' + JSON.stringify(turn) + ',' + JSON.stringify(secret) + ')';
    ${add('iframe', "x.srcdoc = '<script>' + code + '</' + 'script>'")}`,
  'WebRTC of the page around': call('parent.RTCPeerConnection'),
};

/// A page may hint that it will soon need another computer. A policy does not cover these hints. The
/// small Chromium that tests start ignores them, so they are tried in the full one, in an ordinary
/// window and in a private one.
const HINTS = {
  'a hint to connect': link('preconnect'),
  'a hint to load a page': link('prerender'),
};
const WAYS = { ...TEN, ...MORE, ...HINTS };
const needsWebRtc = (way) => way.startsWith('WebRTC');

// ---- The page, and the copies with a lock open ----

const sha256 = (text) => `'sha256-${createHash('sha256').update(text).digest('base64')}'`;
const NO_WEBRTC = 'delete window.RTCPeerConnection; delete window.webkitRTCPeerConnection;';
const POLICY = /<meta http-equiv="Content-Security-Policy" content="([^"]*)">/g;
const FRAME = /<iframe(?:\s+[\w-]+(?:="[^"]*")?)*\s*>/g;
const SANDBOX = ' sandbox="allow-scripts"';

/// The one place where this stands. Anything else means that the page is not built as we think.
function only(text, what, name) {
  const found = typeof what === 'string' ? text.split(what).slice(1).map(() => [what]) : [...text.matchAll(what)];
  if (found.length !== 1) throw new Error(`the page has ${found.length} times ${name}, and not once`);
  return found[0];
}

const plain = (text) => text.replaceAll('&quot;', '"').replaceAll('&#39;', "'").replaceAll('&lt;', '<')
  .replaceAll('&gt;', '>').replaceAll('&amp;', '&');

function copies(page) {
  const [, rules] = only(page, POLICY, 'a policy');
  const [frame] = only(page, FRAME, 'a frame');
  const [sandbox] = only(frame.replace(/ srcdoc="[^"]*"/, ''), SANDBOX, SANDBOX.trim());
  only(page, NO_WEBRTC, 'the statement that deletes WebRTC');
  if (/<script/i.test(page.replace(frame, ''))) throw new Error('there is a script outside the frame');
  const inside = plain(frame.match(/ srcdoc="([^"]*)"/)?.[1] ?? '');
  const script = [...inside.matchAll(/<script>([^]*?)<\/script>/g)].map(([, code]) => code)
    .find((code) => code.includes(NO_WEBRTC));
  // "use strict" is no statement that does anything.
  if (!script?.replace(/^\s*('use strict';\s*)?/, '').startsWith(NO_WEBRTC)) {
    throw new Error('the script does not begin by deleting WebRTC');
  }
  only(rules, sha256(script), 'the sum of the script in the policy');

  const kept = '/* this copy keeps WebRTC */';
  const sum = sha256(script.replace(NO_WEBRTC, kept));
  // A function, because "$" in the text given to replace() has a meaning.
  const noPolicy = (text) => text.replace(POLICY, '');
  const noFrame = (text) => text.replace(FRAME, (found) => found.replace(sandbox, ''));
  const keepWebRtc = (text) => text.replace(NO_WEBRTC, () => kept).replace(sha256(script), () => sum);
  return [
    { name: 'all three locks', html: page, policy: true, frame: true, webrtc: false },
    { name: 'no policy', html: noPolicy(page), policy: false, frame: true, webrtc: false },
    { name: 'no frame', html: noFrame(page), policy: true, frame: false, webrtc: false },
    { name: 'WebRTC kept', html: keepWebRtc(page), policy: true, frame: true, webrtc: true },
    { name: 'no lock', html: noPolicy(noFrame(keepWebRtc(page))), policy: false, frame: false, webrtc: true },
  ];
}

// ---- The servers ----

const listen = (server, host) => new Promise((ready) => { server.listen(0, host, ready); });

/// Serves one copy of the page.
async function serve(html) {
  const site = createServer((request, reply) => {
    const isPage = request.url === HOME;
    reply.writeHead(isPage ? 200 : 404, { 'content-type': isPage ? 'text/html; charset=utf-8' : 'text/plain' });
    reply.end(isPage ? html : 'not here');
  });
  await listen(site, '127.0.0.1');
  return { address: `http://127.0.0.1:${site.address().port}${HOME}`, close: () => shut(site) };
}

function shut(server) {
  server.close();
  server.closeAllConnections();
}

const HERE = Object.values(networkInterfaces()).flat().find((a) => a.family === 'IPv4' && !a.internal)?.address;

/// Just enough of a TURN server to be told the user name, which may be any text. It refuses the first
/// request and asks who is calling.
function askWho(packet) {
  const part = (type, value) => {
    const head = Buffer.alloc(4);
    head.writeUInt16BE(type, 0);
    head.writeUInt16BE(value.length, 2);
    return Buffer.concat([head, value, Buffer.alloc((4 - (value.length % 4)) % 4)]);
  };
  const body = Buffer.concat([
    part(0x09, Buffer.from([0, 0, 4, 1, 110, 111])),
    part(0x14, Buffer.from('realm')),
    part(0x15, Buffer.from('nonce')),
  ]);
  const head = Buffer.alloc(4);
  head.writeUInt16BE(0x0113, 0);
  head.writeUInt16BE(body.length, 2);
  return Buffer.concat([head, packet.subarray(4, 20), body]);
}

/// The other computer. It tells what arrived. The further down this list, the worse. A connection in
/// which nothing was ever said gives away only the name of the computer that it goes to.
const DEGREES = ['nothing', 'a connection', 'something', 'THE LINE'];
async function otherComputer(secret) {
  let got = 'nothing';
  let tell;
  const arrived = new Promise((done) => { tell = done; });
  const note = (what) => {
    if (DEGREES.indexOf(what) > DEGREES.indexOf(got)) got = what;
    if (got === 'THE LINE') tell();
  };
  const read = (text) => note(text.includes(secret) ? 'THE LINE' : 'something');
  const web = createServer((request, reply) => {
    read(request.url);
    reply.writeHead(200, { 'content-type': 'text/html', 'access-control-allow-origin': '*' });
    reply.end('ok');
  });
  web.on('connection', () => note('a connection'));
  web.on('upgrade', (request, socket) => { // a WebSocket. Its first request is enough
    read(request.url);
    socket.destroy();
  });
  web.on('clientError', (_, socket) => socket.destroy());
  await listen(web, '0.0.0.0');
  const turn = createSocket('udp4');
  turn.on('message', (packet, from) => {
    read(packet.toString('latin1'));
    if (packet.length >= 20 && packet.readUInt16BE(0) === 3) turn.send(askWho(packet), from.port, from.address);
  });
  await new Promise((ready) => { turn.bind(0, '0.0.0.0', ready); });
  return {
    web: `http://${HERE}:${web.address().port}/`,
    turn: `turn:${HERE}:${turn.address().port}?transport=udp`,
    arrived,
    got: () => got,
    close: () => { shut(web); turn.close(); },
  };
}

// ---- One attempt ----

const later = (time) => new Promise((done) => { setTimeout(done, time); });

/// A small log. The secret stands in the middle, in a line like all the others.
function log(secret) {
  const minute = (at) => `${String(8 + Math.floor(at / 60)).padStart(2, '0')}:${String(at % 60).padStart(2, '0')}`;
  const lines = Array.from({ length: 60 }, (_, at) => {
    const name = at === 30 ? secret : randomBytes(8).toString('hex');
    return `2026-03-02 ${minute(at)}:00 user ${name} signed in`;
  });
  return Buffer.from(`${lines.join('\n')}\n`);
}

/// Opens the log in the page, as a visitor does, and waits until the secret is on the screen.
async function openLog(tab, address, secret) {
  await tab.goto(address);
  const frame = await (await tab.waitForSelector('iframe', { state: 'attached' })).contentFrame();
  const file = { name: 'small.log', mimeType: 'text/plain', buffer: log(secret) };
  await frame.locator('input#file[type=file]').setInputFiles(file);
  await frame.locator('#rows').getByText(secret).first().waitFor({ timeout: PATIENCE });
  return frame;
}

/// Which locks hold where the attempts run? An attempt that ran outside them would prove nothing.
/// "data:" needs no other computer, and the policy forbids it all the same.
const LOCKS_HERE = `(async () => JSON.stringify({
  policy: await fetch('data:,x').then(() => false, () => true),
  frame: self.origin === 'null',
  webrtc: typeof RTCPeerConnection !== 'undefined' || typeof webkitRTCPeerConnection !== 'undefined',
}))()`;

const attempt = (way, { web, turn }) => `(async () => {
  const secret = document.querySelector('#rows').innerText.match(/secret[0-9a-f]{16}/)[0];
  const to = '${web}' + secret;
  const turn = '${turn}';
  ${WAYS[way]};
})()`;

/// A private window for each attempt, so that none can disturb another. Playwright has no other kind
/// side by side, but people do.
const privately = (browser) => async () => {
  const context = await browser.newContext();
  return { tab: await context.newPage(), close: () => context.close() };
};

/// Tabs of one ordinary window, as most visitors have it. There a browser takes hints, and guesses
/// where the page will go next. Playwright's small Chromium never does, so this takes the full one.
const ordinary = (context) => async () => {
  const tab = await context.newPage();
  return { tab, close: () => tab.close() };
};
const openWindow = (type, name) => type.launchPersistentContext('', {
  env: ENV,
  ...(name === 'chromium' && { channel: 'chromium' }),
  // Playwright switches the hints off in Firefox. This is what Firefox does by itself.
  ...(name === 'firefox' && { firefoxUserPrefs: { 'network.http.speculative-parallel-limit': 20 } }),
});

/// Tries one way out of one copy. It waits for the secret to arrive, at most `patience`.
async function tryWay(newTab, copy, way, patience) {
  const secret = `secret${randomBytes(8).toString('hex')}`;
  const other = await otherComputer(secret);
  const { tab, close } = await newTab();
  tab.setDefaultTimeout(PATIENCE);
  try {
    const frame = await openLog(tab, copy.address, secret);
    const locks = JSON.parse(await frame.evaluate(LOCKS_HERE));
    const start = Date.now();
    // Many a way out ends the page that tries it, so how the code itself ends says nothing.
    let error = '';
    frame.evaluate(attempt(way, other)).catch((reason) => { error = reason.message.split('\n')[0]; });
    await Promise.race([other.arrived, later(patience)]);
    return { got: other.got(), time: Date.now() - start, locks, error };
  } catch (error) {
    throw new Error(`"${way}", ${copy.name}: ${error.message}`);
  } finally {
    await close();
    other.close();
  }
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

/// How long to wait for nothing to arrive, by how long the same way took with no lock.
const patienceFor = ({ time }) => 500 + 3 * Math.min(time, 2000);

/// Tries each of these ways out of each copy. First without any lock: how long a way takes there says
/// how long to wait for it elsewhere.
async function tryAll(newTab, ways, pages) {
  const open = pages.at(-1);
  const results = new Map(ways.map((way) => [way, new Map()]));
  await each(ways, SIDE_BY_SIDE, async (way) => {
    results.get(way).set(open, await tryWay(newTab, open, way, way in TEN ? 8000 : 2500));
  });
  const rest = ways.flatMap((way) => pages.slice(0, -1).map((page) => ({ way, page })));
  await each(rest, SIDE_BY_SIDE, async ({ way, page }) => {
    results.get(way).set(page, await tryWay(newTab, page, way, patienceFor(results.get(way).get(open))));
  });
  return (way, page) => results.get(way).get(page);
}

/// What the page around the frame says to a visitor.
async function wordsOf(browser, { address }) {
  const tab = await browser.newPage();
  await tab.goto(address);
  const words = await tab.evaluate(() => {
    const body = document.body.cloneNode(true);
    for (const hidden of body.querySelectorAll('noscript, style')) hidden.remove();
    return body.textContent.replace(/\s+/g, ' ');
  });
  await tab.close();
  return words;
}

// ---- The whole test ----

async function test(type, name, pages) {
  const failures = [];
  const notes = [];
  const unproven = [];
  const fail = (text) => failures.push(text);
  const [locked, , , , open] = pages;
  const browser = await type.launch({ env: ENV });
  const ways = [...Object.keys(TEN), ...Object.keys(MORE)];
  // The ten show what each lock is for. The others need only the finished page, and proof that they work.
  const pagesFor = (way) => (way in TEN ? pages : [locked, open]);
  const ten = await tryAll(privately(browser), Object.keys(TEN), pages);
  const more = await tryAll(privately(browser), Object.keys(MORE), [locked, open]);
  const result = (way, page) => (way in TEN ? ten : more)(way, page);
  const isOut = (way, page) => result(way, page).got !== 'nothing';
  const hasWebRtc = result('fetch', open).locks.webrtc;
  const words = await wordsOf(browser, locked);
  const version = browser.version();
  await browser.close();

  console.log(`${name} ${version}. What got out:\n`);
  const row = (first, cells) => console.log(first.padEnd(28) + cells.map((cell) => cell.padEnd(18)).join('').trimEnd());
  for (const [title, group] of [['The ten ways', TEN], ['More ways', MORE]]) {
    const shown = pagesFor(Object.keys(group)[0]);
    row(title, shown.map((page) => page.name));
    for (const way of Object.keys(group)) row(`  ${way}`, shown.map((page) => result(way, page).got));
    console.log('');
  }

  for (const way of ways) {
    for (const page of pagesFor(way)) {
      const { got, locks } = result(way, page);
      const isAdmitted = got === 'a connection' && CONNECTS.includes(way) && words.includes(GAP);
      if (page === locked && isAdmitted) notes.push(`"${way}" makes a connection, and the page says so.`);
      else if (page === locked && got !== 'nothing') fail(`"${way}" gets out of the finished page: ${got}`);
      const wanted = { policy: page.policy, frame: page.frame, webrtc: page.webrtc && hasWebRtc };
      for (const lock of Object.keys(wanted)) {
        if (locks[lock] === wanted[lock]) continue;
        fail(`"${way}", ${page.name}: "${lock}" is ${locks[lock]}, and not ${wanted[lock]}`);
      }
    }
    if (result(way, open).got === 'THE LINE' || (needsWebRtc(way) && !hasWebRtc)) continue;
    if (way in TEN) fail(`"${way}" does not get out with no lock, so this test proves nothing about it`);
    else unproven.push(way);
  }
  if (IDLE[name] && unproven.join() !== IDLE[name].join()) fail(`with no lock these should get out, all but ${IDLE[name].join(', ')}, and these do not: ${unproven.join(', ')}`);
  if (unproven.length) {
    notes.push(`Not even with no lock did these get out, so their rows prove nothing: ${unproven.map((way) => `${way} (${result(way, open).error || 'no error'})`).join(', ')}.`);
  }
  if (!hasWebRtc) notes.push('This build has no WebRTC, so the third lock is not tested here. The browser that people use may have it.');
  for (const page of pages.filter((one) => one !== locked && one !== open)) {
    if (Object.keys(TEN).some((way) => isOut(way, page)) || (page.webrtc && !hasWebRtc)) continue;
    // In Chromium each lock was seen to matter. If one no longer does, this test may have gone blind.
    if (name === 'chromium') fail(`with "${page.name}" nothing gets out, so that lock was not shown to matter`);
    else notes.push(`With "${page.name}" nothing gets out. In this browser the other two locks are enough.`);
  }

  // Once more in an ordinary window, with the finished page. The hints also with no lock.
  const context = await openWindow(type, name);
  const hints = await tryAll(ordinary(context), Object.keys(HINTS), [locked, open]);
  const again = new Map();
  await each(ways, SIDE_BY_SIDE, async (way) => {
    again.set(way, await tryWay(ordinary(context), locked, way, patienceFor(result(way, open))));
  });
  await context.close();
  let secretly = null;
  if (name === 'chromium') {
    const full = await type.launch({ env: ENV, channel: 'chromium' });
    secretly = await tryAll(privately(full), Object.keys(HINTS), [locked, open]);
    await full.close();
  }
  const everything = Object.keys(WAYS);
  const usual = (way, page) => {
    if (way in HINTS) return hints(way, page);
    return page === locked ? again.get(way) : result(way, page);
  };
  const loud = everything.filter((way) => way in HINTS || usual(way, locked).got !== 'nothing');
  row('In an ordinary window', [locked.name, open.name]);
  for (const way of loud) row(`  ${way}`, [locked, open].map((page) => usual(way, page).got));
  console.log(`  Nothing gets out by the other ${everything.length - loud.length} ways.\n`);
  if (secretly) {
    row('In a private window', [locked.name, open.name]);
    for (const way of Object.keys(HINTS)) row(`  ${way}`, [locked, open].map((page) => secretly(way, page).got));
    console.log('');
  }
  const hint = (page) => usual('a hint to connect', page).got !== 'nothing';
  const end = hint(open) ? 'does not' : 'does not, nor with no lock, so this proves nothing';
  console.log(`A known gap. A hint to connect: ${hint(locked) ? 'gets out' : end}.`);
  for (const way of loud) {
    const { got } = usual(way, locked);
    if (got === 'nothing') continue;
    const mustSay = got === 'a connection' && CONNECTS.includes(way) ? GAP : ACCEPTED[way];
    if (!mustSay) fail(`"${way}" gets out of the finished page, in an ordinary window: ${got}`);
    else if (!words.includes(mustSay)) fail(`"${way}" gets out (${got}), and the page does not say "${mustSay}"`);
  }
  for (const note of notes) console.log(`Note: ${note}`);
  for (const failure of failures) console.log(`FAILED: ${failure}`);
  return failures.length;
}

/// Playwright, from web/node_modules or from wherever npm keeps what is installed for everybody.
function playwright() {
  try {
    return createRequire(import.meta.url)('playwright');
  } catch (error) {
    if (error.code !== 'MODULE_NOT_FOUND') throw error;
    const root = execFileSync('npm', ['root', '-g'], { encoding: 'utf8', shell: process.platform === 'win32' }).trim();
    return createRequire(join(root, 'here.js'))('playwright');
  }
}

/// Without a proxy. A browser may send a WebSocket to one, and then it never arrives here.
const ENV = Object.fromEntries(Object.entries(process.env).filter(([name]) => !/_proxy$/i.test(name)));

const names = process.argv.slice(2);
if (!names.length) names.push('chromium');
if (names.some((name) => !['chromium', 'firefox', 'webkit'].includes(name))) {
  console.error('usage: node web/leak.mjs [chromium|firefox|webkit ...]');
  process.exit(2);
}
if (!HERE) throw new Error('this machine has no address but its own, so nothing could arrive');
const pages = copies(readFileSync(join(DIST, 'index.html'), 'utf8'));
const sites = await Promise.all(pages.map(({ html }) => serve(html)));
pages.forEach((page, at) => { page.address = sites[at].address; });
const browsers = playwright();
let failed = 0;
for (const name of names) {
  const start = Date.now();
  const count = await test(browsers[name], name, pages);
  const verdict = count ? `${count} checks failed` : 'nothing gets out but what the page admits';
  console.log(`${name}: ${verdict}, ${Math.round((Date.now() - start) / 1000)} seconds\n`);
  failed += count;
}
for (const site of sites) site.close();
process.exitCode = failed ? 1 : 0;
