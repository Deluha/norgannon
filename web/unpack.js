// Unpacks the engine. It is packed with LZMA, because that is a fifth smaller than what browsers
// can unpack by themselves. build.mjs packs it with the command `xz --format=lzma`, unpacks it again
// with this function, and compares. own.js hands this over to the worker, so it stands alone.

/// `packed` begins with the 13 bytes of the .lzma format. `size` is the length of what is inside.
function unpack(packed, size) {
  const first = packed[0];
  const [lc, lp, pb] = [first % 9, Math.floor(first / 9) % 5, Math.floor(first / 45)];
  const out = new Uint8Array(size);
  const chances = (n) => new Uint16Array(n).fill(1024);
  const [isMatch, isLong] = [chances(192), chances(192)];
  const [isRep, isRep0, isRep1, isRep2] = [chances(12), chances(12), chances(12), chances(12)];
  const literals = chances(0x300 << (lc + lp));
  const [slots, places, lowest] = [chances(256), chances(128), chances(16)];
  const lengths = [chances(2 + 16 * 8 * 2 + 256), chances(2 + 16 * 8 * 2 + 256)];

  // The five bytes after the header fill the reader.
  let [range, code, from] = [0xffffffff, 0, 13];
  for (let n = 0; n < 5; n++) code = ((code << 8) | packed[from++]) >>> 0;
  const refill = () => {
    if (range >= 0x1000000) return;
    range = (range << 8) >>> 0;
    code = ((code << 8) | packed[from++]) >>> 0;
  };
  const bit = (of, at) => {
    const chance = of[at];
    const bound = (range >>> 11) * chance;
    let is = 0;
    if (code < bound) {
      range = bound;
      of[at] = chance + ((2048 - chance) >> 5);
    } else {
      range -= bound;
      code -= bound;
      of[at] = chance - (chance >> 5);
      is = 1;
    }
    refill();
    return is;
  };
  const tree = (of, start, bits) => {
    let at = 1;
    for (let n = 0; n < bits; n++) at = at * 2 + bit(of, start + at);
    return at - (1 << bits);
  };
  const reversed = (of, start, bits) => {
    let [at, value] = [1, 0];
    for (let n = 0; n < bits; n++) {
      const is = bit(of, start + at);
      at = at * 2 + is;
      value |= is << n;
    }
    return value;
  };
  const even = (bits) => {
    let value = 0;
    for (let n = 0; n < bits; n++) {
      range >>>= 1;
      const is = code >= range ? 1 : 0;
      if (is) code -= range;
      value = value * 2 + is;
      refill();
    }
    return value;
  };
  const lengthOf = (of, where) => {
    if (!bit(of, 0)) return 2 + tree(of, 2 + where * 8, 3);
    if (!bit(of, 1)) return 10 + tree(of, 2 + 128 + where * 8, 3);
    return 18 + tree(of, 2 + 256, 8);
  };

  let [state, rep0, rep1, rep2, rep3, at] = [0, 0, 0, 0, 0, 0];
  while (at < size) {
    const where = at & ((1 << pb) - 1);
    if (!bit(isMatch, state * 16 + where)) {
      const before = at ? out[at - 1] : 0;
      const start = 0x300 * (((at & ((1 << lp) - 1)) << lc) + (before >> (8 - lc)));
      let value = 1;
      if (state >= 7) {
        let like = out[at - rep0 - 1];
        while (value < 256) {
          const due = (like >> 7) & 1;
          like <<= 1;
          const is = bit(literals, start + ((1 + due) << 8) + value);
          value = value * 2 + is;
          if (is !== due) break;
        }
      }
      while (value < 256) value = value * 2 + bit(literals, start + value);
      out[at++] = value;
      state = state < 4 ? 0 : state < 10 ? state - 3 : state - 6;
      continue;
    }
    let length;
    if (bit(isRep, state)) {
      if (!bit(isRep0, state)) {
        if (!bit(isLong, state * 16 + where)) {
          state = state < 7 ? 9 : 11;
          out[at] = out[at - rep0 - 1];
          at++;
          continue;
        }
      } else {
        let distance = rep1;
        if (bit(isRep1, state)) {
          distance = rep2;
          if (bit(isRep2, state)) [distance, rep3] = [rep3, rep2];
          rep2 = rep1;
        }
        [rep1, rep0] = [rep0, distance];
      }
      length = lengthOf(lengths[1], where);
      state = state < 7 ? 8 : 11;
    } else {
      [rep3, rep2, rep1] = [rep2, rep1, rep0];
      length = lengthOf(lengths[0], where);
      state = state < 7 ? 7 : 10;
      const slot = tree(slots, Math.min(length - 2, 3) * 64, 6);
      rep0 = slot;
      if (slot >= 4) {
        const bits = (slot >> 1) - 1;
        rep0 = (2 | (slot & 1)) * 2 ** bits;
        if (slot < 14) rep0 += reversed(places, rep0 - slot, bits);
        else rep0 += even(bits - 4) * 16 + reversed(lowest, 0, 4);
      }
    }
    if (rep0 >= at) throw new Error('the engine is damaged');
    for (const end = Math.min(at + length, size); at < end; at++) out[at] = out[at - rep0 - 1];
  }
  return out;
}
