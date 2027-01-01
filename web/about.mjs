// Where a missing line is drawn, and at about what time.
//
// The engine says between which lines it belongs, and the earliest and the latest minute. Inside
// that place the page draws it at the usual distance from its steadiest neighbour. Where the minute
// leaves several places, the one that the engine calls `likely` decides. All this is a drawing, no
// finding: no mark and no outcome depends on it.

const median = (all) => [...all].sort((a, b) => a - b)[all.length >> 1];
const escaped = (text) => text.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&');
const source = (line) => line.text.split(' ', 1)[0];
/// Something that stands beside fewer of its like than one in so many is no neighbour: a bell may
/// ring anywhere.
const SELDOM = 20;

/// `lines` are those of the damaged file, each with its `time` in minutes and its `text`, and
/// `absent` is one entry from the JSON. Gives the number of lines before it, and the minute.
export function about(absent, lines) {
  const [lo, hi] = absent.place;
  const [early, late] = absent.time.map((clock) => nearest(clock, lines[Math.max(lo, 1) - 1].time));
  const isDue = early === late;
  let time = early;
  if (!isDue) {
    const kind = new RegExp(`^${absent.parts.map((part) => (part.fixed ? escaped(part.fixed) : '.*')).join('')}$`);
    const like = lines.flatMap((line, at) => (kind.test(line.text) ? [at] : []));
    const sides = [1, -1].flatMap((way) => {
      // How far its like stand from the line before them, or from the one after, and what that is.
      const pairs = like.filter((at) => lines[at - way]).map((at) => [source(lines[at - way]), Math.abs(lines[at].time - lines[at - way].time)]);
      const isNeighbour = (line) => pairs.filter(([name]) => name === source(line)).length * SELDOM >= pairs.length;
      // Before it, the last line in its place that is such a neighbour. Behind it, the end of its place.
      const from = way > 0 ? lines.slice(Math.max(lo - 1, 0), hi - 1).findLast(isNeighbour) : lines[hi - 1];
      if (!pairs.length || !from) return [];
      const usual = median(pairs.map(([, distance]) => distance));
      return [{ time: from.time + way * usual, steady: pairs.filter(([, distance]) => distance === usual).length / pairs.length }];
    });
    sides.sort((a, b) => b.steady - a.steady);
    if (sides.length) time = Math.min(Math.max(sides[0].time, early), late);
  }
  // Places that agree with the minute: nothing later stands before, nothing earlier behind.
  let [first, last] = [lo, hi - 1];
  while (first < last && lines[first].time < time) first++;
  while (last > first && lines[last - 1].time > time) last--;
  return { after: Math.min(Math.max(absent.likely, first), last), time, isDue };
}

/// A clock reads the same every day. This is the minute nearest to another that is known.
function nearest(clock, known) {
  const [hours, minutes] = clock.split(':').map(Number);
  const day = 24 * 60;
  const time = hours * 60 + minutes;
  return time + Math.round((known - time) / day) * day;
}
