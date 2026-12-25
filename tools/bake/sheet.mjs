// Reads baked sheets and puts layers together, to look at them without the game.
import { CLIPS, count, tilts } from './moves.mjs';

/// Places, joints, muzzles and frame counts of a sheet, with its pixels.
export function readSheet(text, image) {
  const sheet = { image, s: new Map(), at: new Map(), tip: new Map(), n: new Map(), twice: [] };
  for (const line of text.split(/\r?\n/)) {
    if (!line) continue;
    const [kind, key, ...v] = line.split(' ');
    if (!(sheet[kind] instanceof Map)) throw Error(`unknown line "${line}"`);
    if (sheet[kind].has(key)) sheet.twice.push(`${kind} ${key}`);
    sheet[kind].set(key, v.map(Number));
  }
  return sheet;
}
export class Canvas {
  constructor(w, h, back = [44, 30, 62]) {
    Object.assign(this, { w, h, px: new Uint8Array(w * h * 4) });
    for (let i = 0; i < w * h; i++) this.px.set([...back, 255], i * 4);
  }
  /// A sprite with its origin at x, y. Says how many pixels it set.
  put(sheet, key, x, y, colours, zoom = 1) {
    const s = sheet.s.get(key), { image } = sheet;
    if (!s) throw Error(`no picture ${key}`);
    let set = 0;
    for (let j = 0; j < s[3]; j++) for (let i = 0; i < s[2]; i++) {
      const o = ((s[1] + j) * image.w + s[0] + i) * 4;
      if (!image.px[o + 3]) continue;
      const c = colours.rgb[image.px[o]];
      if (!c) throw Error(`${key} has a pixel without a colour`);
      set++;
      const X = (Math.round(x) + s[4] + i) * zoom, Y = (Math.round(y) + s[5] + j) * zoom;
      for (let v = 0; v < zoom * zoom; v++) {
        const a = X + v % zoom, b = Y + (v / zoom | 0);
        if (a >= 0 && b >= 0 && a < this.w && b < this.h) this.px.set(c, (b * this.w + a) * 4);
      }
    }
    return set;
  }
}
/// One figure, layer by layer in the order of docs/assets.md. `look` has colours,
/// model parts and a weapon, and `aim` is the angle of the arm that points.
export function figure(canvas, sheets, move, f, i, x, y, look, aim = 12, zoom = 1) {
  const sheet = sheets.find(s => s.n.has(move)), arms = sheets.find(s => s.s.has('arm/aim/0')), id = `${move}/${f}/${i}`, { colours, weapon } = look;
  if (!sheet) throw Error(`no pictures of ${move}`);
  const at = sheet.at.get(id), put = (s, key, dx = 0, dy = 0) => canvas.put(s, key, x + dx, y + dy, colours, zoom);
  if (!at) throw Error(`no joints of ${id}`);
  if (CLIPS[move]) {
    for (const part of look.parts) put(sheet, `${part}/${id}`);
    if (sheet.s.has(`${weapon.name}/${id}`)) put(sheet, `${weapon.name}/${id}`);
    return;
  }
  if (weapon.hands === 2) put(arms, `brace/aim/${aim}`, at[0], at[1]); else put(sheet, `off/${move}/${f}`, at[2], at[3]);
  for (const part of look.parts) put(sheet, `${part}/${id}`);
  put(arms, `arm/aim/${aim}`, at[0], at[1]);
  put(arms, `${weapon.name}/aim/${aim}`, at[0], at[1]);
}

const CELL = [104, 76, 60]; // width, height and floor of one figure on a sheet
/// One row a move, twice enlarged, at the middle tilt. Red marks the blow, and
/// the line is seven cells above the floor.
export function strips(sheet, names, colours, zoom = 2) {
  names = names.filter(n => n !== 'aim');
  const [W, H, FLOOR] = CELL, out = new Canvas(Math.max(...names.map(count)) * W * zoom, names.length * H * zoom);
  const bar = (x, y, w, c) => { for (let i = 0; i < w * zoom; i++) out.px.set(c, (y * zoom * out.w + x * zoom + i) * 4); };
  names.forEach((name, row) => {
    const [wind, live] = sheet.n.get(name), mid = tilts(name).length >> 1;
    for (let f = 0; f < count(name); f++) {
      bar(f * W, row * H + FLOOR, W, [110, 90, 140]); bar(f * W, row * H + FLOOR - 28, W, [70, 52, 92]);
      if (f >= wind && f < wind + live) bar(f * W, row * H, W, [220, 60, 60]);
      for (const layer of ['off', 'body', 'pack', 'blade']) {
        const at = sheet.at.get(`${name}/${f}/${mid}`), key = layer === 'off' ? `off/${name}/${f}` : `${layer}/${name}/${f}/${mid}`;
        if (sheet.s.has(key)) out.put(sheet, key, f * W + W / 2 + (layer === 'off' ? at[2] : 0), row * H + FLOOR + (layer === 'off' ? at[3] : 0), colours, zoom);
      }
    }
  });
  return out;
}
