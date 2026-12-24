// Puts the engine's findings into the page. usage: node build.mjs   (nor.json + page.html -> index.html)
// The build stops if one mark is not what really happened.
import { readFileSync, writeFileSync } from 'node:fs';

const found = JSON.parse(readFileSync('nor.json', 'utf8'));
const sentences = []; // each reason is stored once; lines refer to it by number
const at = (say) => {
  if (!sentences.includes(say)) sentences.push(say);
  return sentences.indexOf(say);
};
const data = { sentences };
for (const [name, record] of Object.entries(found)) {
  const wrong = record.lines.filter((l) => !l.kept);
  if (wrong.length) throw new Error(`${name}: ${wrong.length} marks were not kept`);
  data[name] = {
    ...record,
    lines: record.lines.map((l) => ({
      time: l.time, text: l.text, fate: l.fate, outcome: l.outcome,
      why: l.why.map((w) => ({ say: at(w.say), on: w.on })),
      ...(l.more && { more: l.more }),
      ...(l.ghosts.length && { ghosts: l.ghosts.map(({ why, lo, hi, ...g }) => g) }),
      ...(l.others && { others: l.others }),
    })),
  };
}
const json = JSON.stringify(data).replace(/</g, '\\u003c');
writeFileSync('index.html', readFileSync('page.html', 'utf8').replace('{{FOUND}}', () => json));
