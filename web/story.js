// What the instrument says about the night at Corrow House, and nothing else. On a visitor's own
// file the page speaks plainly, and those words do not belong here. docs/page.md section 1 has the
// rules of this voice: short sentences, and only what the engine really found.
//
// build.mjs puts this file and page.js into the page. It also reads REASONS for itself.

const NUMBERS = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten',
  'eleven', 'twelve'];
const spelled = (n) => NUMBERS[n] ?? String(n);
const capital = (text) => text[0].toUpperCase() + text.slice(1);

export const MARKS = {
  rebuild: { key: 'I will write it back.', row: 'written back' },
  notice: { key: 'I will know something is gone.', row: 'noticed, but not every word' },
  vanish: { key: 'You will get away with it.', row: 'not noticed' },
};

const EDGE = 'It stands at the edge of the record. I need something on both sides.';

export const STORY = {
  before: { text: 'Missing before you came.', count: (n) => `${spelled(n)} ${n === 1 ? 'line' : 'lines'}` },
  rest: {
    words: 'Choose a line.',
    numbered: 'Every visit has a number now. Choose a line.',
    hint: 'Point at one to see what holds it. Click to remove it. Arrow keys and Enter work too.',
    tap: 'Tap one to see what holds it.',
  },
  preview: {
    rebuild: 'Remove this and I will write it back, word for word.',
    notice: 'Remove this and I will know what is gone, but not every word of it.',
    vanish: 'Remove this and I will not know. Nothing else in the record tells me to expect it.',
    edge: `Remove this and I will not know. ${EDGE}`,
    uncounted: `Remove this and I will not count it as missing. ${EDGE}`,
  },
  more: (n) => `And ${n} more.`,
  removed: {
    rebuild: (text) => `You removed "${text}". I have written it back.`,
    notice: () => 'Something is gone. I know what kind of line it was and where it stood.',
    vanish: () => 'It is gone, and I have nothing to say. I told you that you would get away with it.',
    uncounted: () => 'It is gone. One may be missing there, but I do not count it. You get away with it.',
  },
  kept: {
    rebuild: 'I can place it between two lines, not to the minute. Prediction kept.',
    due: (time) => `It was due at ${time}. Prediction kept.`,
    notice: 'A question mark is a word I could not recover. Prediction kept.',
    vanish: 'Prediction kept.',
    edge: `${EDGE} Prediction kept.`,
    uncounted: `${EDGE} Prediction kept.`,
  },
  next: 'Remove another and this one goes back first.',
  explained: {
    words: 'I did not guess. I read the record once and marked what each line rests on.',
    small: (lines) => `Then the marks were tested. Each of the ${lines} lines was really removed, one at a time, `
      + 'and the rest learned again from nothing. Every mark was right.',
  },
  visit: {
    words: (lines) => `${capital(spelled(lines))} lines, and I have nothing to say. Everyone who could have contradicted you left with them.`,
    small: 'My marks are for one line at a time. I made no promise about a whole visit.',
  },
  numbered: {
    words: (before, after) => `Someone came in between ${before} and ${after}. I do not know who. I know they were numbered.`,
    small: 'One added number per visit. That is all it took.',
    tried: (all, without, with_) => `Tried on ${all} visits, one at a time: I noticed ${without} without numbers and ${with_} with them.`,
  },
  corrow: {
    words: 'You did not remove this. It was missing before you came.',
    small: 'I cannot tell a line taken out from a line never written.',
    answers: (disc, minutes) => [
      ['Who is Corrow?', 'The house was hers. She had me made, to write down everyone who came in. She did not ask to be left out.'],
      [`What was on disc ${disc}?`, `I record that it was heard, for ${minutes} minutes. I do not record what it says.`],
      ['Where is it now?', 'That is not in the file, and nothing in the file points to it.'],
    ],
    last: 'Now show me something of yours.',
  },
  buttons: {
    remove: 'Remove it',
    leave: 'Leave it',
    putBack: 'Put everything back',
    how: 'How could you know?',
    visit: (who) => `Take out ${who}'s whole visit`,
    number: 'Number the visits',
    unnumber: 'Take the numbers away',
    yours: 'Try nor on your own file',
  },
};

/// One habit in the words of the page, made from the pieces that the engine gives.
export function reason({ rule, why, by, after, before, held, of }, line) {
  const quoted = (kind) => `"${kind.replaceAll('{?}', '...')}"`;
  const shared = { 'disc {?}': 'For the same disc, ', 'by {?}': 'For the same visitor, ' };
  if (by && !shared[by]) throw new Error(`the page has no words for lines that share ${by}`);
  const said = (text) => `${by ? shared[by] : ''}${text}. ${held} of ${of} times.`;
  const [it, left, right] = [line, after, before].map((kind) => kind && quoted(kind));
  switch (rule) {
    case 'clock': return said(`${it} comes every ${why.match(/ come every (.+?), /)[1]}`);
    case 'number': return said(`the number in ${it} goes up by ${why.match(/ goes up by (\d+) /)[1]}`).replace(/^t/, 'T');
    case 'before': return said(right ? `${it} comes before ${right}` : `${it} comes last`);
    case 'after': if (left) return said(`${it} comes after ${left}`);
      return said(right ? `${it} comes first, before ${right}` : `${it} comes first`);
    case 'between':
      if (left && right) return said(`${it} comes between ${left} and ${right}`);
      return said(left ? `${it} comes last, after ${left}` : `${it} comes first, before ${right}`);
    default: throw new Error(`the page has no words for the rule ${rule}`);
  }
}
