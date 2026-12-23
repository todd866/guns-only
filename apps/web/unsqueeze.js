// Opens what pack.py has squeezed with LZMA, which comes out a quarter smaller than the gzip that a browser opens by
// itself. The layout is that of a .lzma file: a byte of settings, four of the window's size, eight of the length, and
// then one long number, read a bit at a time against how likely each bit was thought to be.
const TOP = 0x1000000, EVEN = 1024;

/** @param {Uint8Array} file @returns {Uint8Array} */
export function unsqueeze(file) {
  let settings = file[0];
  const lc = settings % 9; settings = settings / 9 | 0;
  const lp = settings % 5, pb = settings / 5 | 0;
  const length = new DataView(file.buffer, file.byteOffset).getUint32(5, true);
  const out = new Uint8Array(length);
  // How likely a 0 is, of 2048: everything in one table, one part after another.
  const MATCH = 0, REP = 192, REP0 = 204, REP1 = 216, REP2 = 228, LONG = 240, SLOT = 432, SPECIAL = 688, ALIGN = 816,
    LENGTH = 832, AGAIN = 1346, LITERAL = 1860;
  const odds = new Uint16Array(LITERAL + (0x300 << lc + lp)).fill(EVEN);
  let next = 13, range = 0xFFFFFFFF, code = 0;
  for (let i = 0; i < 5; i++) code = (code << 8 | file[next++]) >>> 0;

  function bit(at) {
    const p = odds[at], bound = Math.imul(range >>> 11, p) >>> 0;
    let b;
    if (code < bound) {
      range = bound;
      odds[at] = p + (2048 - p >> 5);
      b = 0;
    } else {
      range -= bound;
      code -= bound;
      odds[at] = p - (p >> 5);
      b = 1;
    }
    if (range < TOP) {
      range = range << 8 >>> 0;
      code = (code << 8 | file[next++]) >>> 0;
    }
    return b;
  }
  /** So many bits down a tree, the highest first. */
  function tree(at, bits) {
    let m = 1;
    for (let i = 0; i < bits; i++) m = m << 1 | bit(at + m);
    return m - (1 << bits);
  }
  /** The same, the lowest first. */
  function backward(at, bits) {
    let m = 1, sum = 0;
    for (let i = 0; i < bits; i++) {
      const b = bit(at + m);
      m = m << 1 | b;
      sum |= b << i;
    }
    return sum;
  }
  function plain(bits) {
    let sum = 0;
    while (bits--) {
      range >>>= 1;
      const b = code >= range ? 1 : 0;
      if (b) code -= range;
      if (range < TOP) {
        range = range << 8 >>> 0;
        code = (code << 8 | file[next++]) >>> 0;
      }
      sum = sum << 1 | b;
    }
    return sum;
  }
  /** How long a copy is. */
  function long(at, place) {
    if (!bit(at)) return 2 + tree(at + 2 + (place << 3), 3);
    if (!bit(at + 1)) return 10 + tree(at + 130 + (place << 3), 3);
    return 18 + tree(at + 258, 8);
  }

  const places = (1 << pb) - 1, lines = (1 << lp) - 1;
  // The last four distances copied from, and what the last few things were.
  let a = 0, b = 0, c = 0, d = 0, state = 0, at = 0;
  while (at < length) {
    const place = at & places, s = (state << 4) + place;
    if (!bit(MATCH + s)) {
      const before = at ? out[at - 1] : 0;
      const literal = LITERAL + 0x300 * (((at & lines) << lc) + (before >> 8 - lc));
      let m = 1;
      if (state > 6) {
        // Straight after a copy, the byte that would have come next is a hint.
        let hint = out[at - a - 1];
        while (m < 0x100) {
          const h = hint >> 7 & 1;
          hint <<= 1;
          const got = bit(literal + (1 + h << 8) + m);
          m = m << 1 | got;
          if (got !== h) break;
        }
      }
      while (m < 0x100) m = m << 1 | bit(literal + m);
      out[at++] = m;
      state = state < 4 ? 0 : state < 10 ? state - 3 : state - 6;
      continue;
    }
    let count;
    if (bit(REP + state)) {
      if (!bit(REP0 + state)) {
        if (!bit(LONG + s)) {
          out[at] = out[at - a - 1];
          at++;
          state = state < 7 ? 9 : 11;
          continue;
        }
      } else {
        let far;
        if (!bit(REP1 + state)) far = b;
        else {
          if (!bit(REP2 + state)) far = c;
          else { far = d; d = c; }
          c = b;
        }
        b = a;
        a = far;
      }
      count = long(AGAIN, place);
      state = state < 7 ? 8 : 11;
    } else {
      [d, c, b] = [c, b, a];
      count = long(LENGTH, place);
      state = state < 7 ? 7 : 10;
      const slot = tree(SLOT + (Math.min(count - 2, 3) << 6), 6);
      a = slot;
      if (slot > 3) {
        const bits = (slot >> 1) - 1;
        a = (2 | slot & 1) << bits;
        if (slot < 14) a += backward(SPECIAL + a - slot, bits);
        else a = (a + (plain(bits - 4) << 4) + backward(ALIGN, 4)) >>> 0;
      }
    }
    if (a >= at) throw new Error("a squeezed file is damaged");
    for (const end = Math.min(at + count, length); at < end; at++) out[at] = out[at - a - 1];
  }
  return out;
}
