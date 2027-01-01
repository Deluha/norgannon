// Writes the sample record of the page: one long winter night at Corrow House.
//
// usage: node web/record.mjs      writes the three files named corrow in score/files/
//
// It is one night in two copies. In the second, each opening of the door also carries a visit
// number. Nothing here knows the engine: build.mjs asks it, and refuses a night that it is
// wrong about.
import { realpathSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export const SEED = 2;

const VISITORS = `Ashby Imber Quill Tarn Lusk Pell Wicks Harlow Denham Colby Garside Hythe Jessop Kell
  Larch Mottram Nairn Orme Rudd Sedley Thorne Upton Varley Yardley Alder Birkett Coker Dace Elwood
  Fairley Penrose Hollis`.split(/\s+/);

// Said once each, in this order. No five of them may differ in one word only: the engine would
// then take that word for a value, and the remarks for one kind of line.
const REMARKS = [
  'the last of the light', 'rain on the skylight', 'a moth on the inner pane', 'wind from the north side',
  'rain stopped', 'two lanterns on the hill road', 'a dog, far off', 'the gutter is dripping',
  'smoke from the valley', 'one star over the ridge', 'the pane rattled twice', 'an owl, close',
  'mist up to the sill', 'a cart without lamps', 'the moth is gone', 'cloud again',
  'hail, then nothing', 'someone looked in and went on', 'a branch came down by the wall',
  'frost at the lower edge', 'the road is white', 'ice on the latch', 'very still',
  'snow began', 'no lights in the valley', 'a fox crossed the yard', 'snow against the door',
  'fox tracks, already filling', 'the lower pane is covered', 'snow stopped', 'moon behind thin cloud',
  'a crack in the corner pane', 'bright as day for a minute', 'the wind has turned',
  'something slid off the roof', 'a second owl answered', 'long quiet', 'stars down to the hedge',
  'the glass is warm on this side', 'a train, or thunder', 'cold enough to creak'];
const MORNING = ['a robin, too early', 'grey along the ridge', 'first light', 'the snow has kept its shape',
  'milk cart on the lower road'];

const HALF_HOUR = 30;

/// The night that grows from a seed: its lines, each with the minute, a label and the text.
/// Lines of one visit have the number of that visit. The engine sees only the time and the text.
export function night(seed = SEED) {
  // A small random number generator, so that the same seed always gives the same night.
  let state = seed;
  const random = () => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const between = (low, high) => low + Math.floor(random() * (high - low + 1));

  // Three digits, because the engine takes nothing shorter for the name of a thing. Visit
  // numbers start above them, so that a disc and a visit are never confused.
  const discs = Array.from({ length: 290 }, (_, i) => String(i + 2).padStart(3, '0'));
  for (let i = discs.length - 1; i > 0; i--) {
    const j = between(0, i);
    [discs[i], discs[j]] = [discs[j], discs[i]];
  }
  const remarks = [...REMARKS];
  const lines = [];
  let now = 16 * 60 + 31; // minutes since the midnight before
  let nextBell = 16 * 60 + 30;
  let bell = 4112;
  let visit = 308;

  const ring = () => {
    lines.push({ time: nextBell, label: 'bell', text: `clock: bell ${bell++}` });
    nextBell += HALF_HOUR;
  };
  const write = (label, text, minutes, more) => {
    now += minutes;
    while (now >= nextBell) ring();
    lines.push({ time: now, label, text, ...more });
  };
  const remark = () => remarks.length && write('note', `glass: ${remarks.shift()}`, 1);

  const call = (name, key, heard) => {
    // Each step is a minute after the one before, and only a disc takes longer. A bell may ring
    // while a disc is heard, or between two visitors. If it rang between two short steps, the
    // engine would sometimes promise less than it does, and the page would look wrong.
    const steps = [['open', `door: opened by ${name} with key ${key}`, 0], ['lit', `lamp: lit for ${name}`, 1]];
    for (const { disc, minutes, back } of heard) {
      steps.push(['out', `shelf: disc ${disc} taken down by ${name}`, 1],
        ['heard', `plate: disc ${disc} heard by ${name}, ${minutes} minutes`, minutes + 1]);
      if (back) steps.push(['back', `shelf: disc ${disc} put back`, 1]);
      if (random() < 0.35) steps.push(['note']);
    }
    steps.push(['dark', `lamp: put out after ${name}`, 1], ['close', `door: closed after ${name} with key ${key}`, 1]);
    now += between(1, 4);
    const clashes = (start) => {
      let at = start;
      return steps.some(([label, , minutes = 1]) => {
        const from = at;
        at += minutes;
        const rings = Math.floor(at / HALF_HOUR) > Math.floor(from / HALF_HOUR);
        return rings && (label !== 'heard' || at % HALF_HOUR === 0);
      });
    };
    while (clashes(now)) now++;
    for (const [label, text, minutes] of steps) {
      if (label === 'note') remark();
      else write(label, text, minutes, { visit });
    }
    visit++;
  };

  ring();
  remark();
  for (const name of VISITORS) {
    call(name, between(2, 10), Array.from({ length: between(1, 2) }, () => ({
      disc: discs.pop(), minutes: between(3, 12), back: true })));
    if (random() < 0.7) remark();
  }
  // Corrow comes last. She takes down the first disc and does not put it back.
  call('Corrow', 1, [{ disc: '001', minutes: 11, back: false }]);
  // Bells and a few remarks go on until morning. Otherwise her missing line would stand at the
  // edge of the record, where the engine counts nothing.
  const morning = [...MORNING];
  while (morning.length || nextBell <= 32 * 60) {
    now = Math.max(now, nextBell - HALF_HOUR);
    if (morning.length) write('note', `glass: ${morning.shift()}`, between(4, 22));
    if (nextBell <= 32 * 60) ring();
  }
  return lines;
}

export const clock = (minutes) =>
  [Math.floor(minutes / 60) % 24, minutes % 60].map((n) => String(n).padStart(2, '0')).join(':');

/// The same night as a file holds it, without or with visit numbers.
export const written = (lines, numbered) => lines.map(({ time, label, text, visit }) =>
  `${clock(time)} ${text}${numbered && label === 'open' ? `, visit ${visit}` : ''}`);

/// The three files of the scoreboard: both copies, and the label of each line.
export function files(lines) {
  const join = (all) => all.join('\n') + '\n';
  return {
    'corrow-plain.log': join(written(lines, false)),
    'corrow-numbered.log': join(written(lines, true)),
    'corrow.labels': join(lines.map((line) => line.label)),
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  for (const [name, text] of Object.entries(files(night()))) {
    writeFileSync(new URL(`../score/files/${name}`, import.meta.url), text);
  }
}
