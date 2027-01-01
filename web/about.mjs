// Where a missing line is drawn, and at about what time.
//
// The engine says between which lines it belongs, and the earliest and the latest minute. Inside
// that place the page draws it at the usual distance from its steadiest neighbour. Where the minute
// leaves several places, the one that the engine calls `likely` decides. All this is a drawing, no
// finding: no mark and no outcome depends on it.

const median = (all) => [...all].sort((a, b) => a - b)[all.length >> 1];

/// `lines` are those of the damaged file, each with its `time` in minutes and its `text`, and
/// `absent` is one entry from the JSON. Gives the number of lines before it, and the minute.
export function about(absent, lines) {
  const [lo, hi] = absent.place;
  const [early, late] = absent.time.map((clock) => nearest(clock, lines[Math.max(lo, 1) - 1].time));
  let time = early;
  if (early !== late) {
    const kind = new RegExp(`^${absent.parts.map((part) => (part.fixed ? RegExp.escape?.(part.fixed)
      ?? part.fixed.replace(/[\\^$.*+?()[\]{}|]/g, '\\$&') : '.*')).join('')}$`);
    const like = lines.flatMap((line, at) => (kind.test(line.text) ? [at] : []));
    // How far its like stand from the line before them, and from the one after.
    const sides = [
      { from: lines[absent.likely - 1], way: 1, all: like.filter((at) => at > 0).map((at) => lines[at].time - lines[at - 1].time) },
      { from: lines[hi - 1], way: -1, all: like.filter((at) => at + 1 < lines.length).map((at) => lines[at + 1].time - lines[at].time) },
    ].filter((side) => side.from && side.all.length).map((side) => {
      const usual = median(side.all);
      return { time: side.from.time + side.way * usual, steady: side.all.filter((x) => x === usual).length / side.all.length };
    });
    sides.sort((a, b) => b.steady - a.steady);
    if (sides.length) time = Math.min(Math.max(sides[0].time, early), late);
  }
  // Places that agree with the minute: nothing later stands before, nothing earlier behind.
  let [first, last] = [lo, hi - 1];
  while (first < last && lines[first].time < time) first++;
  while (last > first && lines[last - 1].time > time) last--;
  return { after: Math.min(Math.max(absent.likely, first), last), time };
}

/// A clock reads the same every day. This is the minute nearest to another that is known.
function nearest(clock, known) {
  const [hours, minutes] = clock.split(':').map(Number);
  const day = 24 * 60;
  const time = hours * 60 + minutes;
  return time + Math.round((known - time) / day) * day;
}
