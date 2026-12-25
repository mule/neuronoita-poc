// Reads and writes 8-bit PNG files. Plain Node, no packages.
import zlib from 'node:zlib';

export function readPng(b) {
  if (b.toString('latin1', 0, 8) !== '\x89PNG\r\n\x1a\n') throw Error('not a PNG');
  let at = 8, w, h, type;
  const parts = [];
  while (at < b.length) {
    const n = b.readUInt32BE(at), tag = b.toString('latin1', at + 4, at + 8), d = b.subarray(at + 8, at + 8 + n);
    if (tag === 'IHDR') {
      w = d.readUInt32BE(0); h = d.readUInt32BE(4); type = d[9];
      if (d[8] !== 8 || (type !== 2 && type !== 6) || d[12]) throw Error('only plain 8-bit RGB(A) PNG');
    }
    if (tag === 'IDAT') parts.push(d);
    at += n + 12;
  }
  const c = type === 6 ? 4 : 3, row = w * c, raw = zlib.inflateSync(Buffer.concat(parts)), out = new Uint8Array(w * h * c);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (row + 1)], src = y * (row + 1) + 1, to = y * row;
    for (let x = 0; x < row; x++) {
      const l = x >= c ? out[to + x - c] : 0, u = y ? out[to + x - row] : 0, ul = x >= c && y ? out[to + x - row - c] : 0;
      let p = 0;
      if (f === 1) p = l; else if (f === 2) p = u; else if (f === 3) p = (l + u) >> 1;
      else if (f === 4) {
        const q = l + u - ul, a = Math.abs(q - l), d = Math.abs(q - u), e = Math.abs(q - ul);
        p = a <= d && a <= e ? l : d <= e ? u : ul;
      }
      out[to + x] = raw[src + x] + p;
    }
  }
  return { w, h, c, px: out };
}

const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n;
});
const crc = b => { let c = ~0; for (const v of b) c = CRC[(c ^ v) & 255] ^ (c >>> 8); return ~c >>> 0; };

/// The bytes of an RGBA picture.
export function png(w, h, rgba) {
  const raw = Buffer.alloc(h * (w * 4 + 1));
  for (let y = 0; y < h; y++) raw.set(rgba.subarray(y * w * 4, (y + 1) * w * 4), y * (w * 4 + 1) + 1);
  const chunk = (tag, d) => {
    const b = Buffer.alloc(d.length + 12);
    b.writeUInt32BE(d.length); b.write(tag, 4, 'latin1'); d.copy(b, 8);
    b.writeUInt32BE(crc(b.subarray(4, d.length + 8)), d.length + 8);
    return b;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 6;
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', head), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}
