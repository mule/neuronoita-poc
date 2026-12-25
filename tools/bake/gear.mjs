// Reads `assets/gear.txt` and `assets/palettes.txt`.
export const MATS = ['cloth', 'dark', 'pants', 'skin', 'glow', 'metal', 'coil', 'blade'];
export const TONES = 5;

const lines = text => text.split(/\r?\n/).map(l => l.replace(/#.*/, '').trim()).filter(Boolean).map(l => l.split(/\s+/));
// The viewer reads these files too, so only what it can read is allowed.
const number = v => { if (!/^-?\d+(\.\d+)?$/.test(v)) throw Error(`gear.txt: "${v}" is not a number`); return +v; };
const row = v => { if (!/^\d+$/.test(v) || +v > 255) throw Error(`gear.txt: "${v}" is not an ID from 0 to 255`); return +v; };
const words = (kind, w, ...counts) => { if (!counts.includes(w.length)) throw Error(`gear.txt: "${kind} ${w.join(' ')}" has ${w.length + 1} words instead of ${counts.map(c => c + 1).join(' or ')}`); };

/// Rows by kind, in the order of the file.
export function readGear(text) {
  const gear = { outfit: [], armour: [], gun: [], blade: [] };
  let item;
  for (const [kind, ...w] of lines(text)) {
    if (kind === 'box') {
      if (!item) throw Error('gear.txt: a box without a weapon of its own above it');
      words(kind, w, 7, 8);
      const [f0, f1, u0, u1, n] = w.slice(0, 5).map(number);
      if (!MATS.includes(w[5])) throw Error(`gear.txt: unknown material ${w[5]}`);
      item.boxes.push({ f0, f1, u0, u1, n, mat: MATS.indexOf(w[5]), tone: number(w[6]), tip: number(w[7] ?? 1) });
      continue;
    }
    if (!gear[kind]) throw Error(`gear.txt: unknown word ${kind}`);
    const id = row(w[0]);
    if (gear[kind].some(r => r.id === id)) throw Error(`gear.txt: ${kind} ${id} is there twice`);
    item = undefined;
    if (kind === 'armour') words(kind, w, 2);
    if (kind === 'gun' || kind === 'blade') words(kind, w, 2, 5);
    if (kind === 'outfit') gear.outfit.push({ id, colours: w[1], parts: w.slice(2) });
    else if (kind === 'armour') gear.armour.push({ id, colours: w[1] === '-' ? undefined : w[1] });
    else if (w.length === 2) { // the picture of a weapon above
      const like = gear[kind].find(r => r.name === w[1]);
      if (!like) throw Error(`gear.txt: ${kind} ${id} uses ${w[1]}, but no ${kind} above it has that picture`);
      gear[kind].push({ id, name: w[1], like: like.id });
    } else gear[kind].push(item = { id, name: w[1], tip: [number(w[2]), number(w[3])], hands: number(w[4]), boxes: [] });
  }
  return gear;
}
/// The weapons with pictures of their own.
export const weapons = gear => [...gear.gun, ...gear.blade].filter(w => w.like === undefined);
/// What of the gear is in the pictures. Rows for outfits, and for weapons that use
/// the picture of another, need no new bake.
export const shapes = gear => JSON.stringify(weapons(gear).map(({ name, tip, boxes }) => ({ name, tip, boxes })));

/// Forty colours for each name, five tones for each material, and its glow.
export function readPalettes(text) {
  const all = {};
  for (const [name, mat, glow, ...tones] of lines(text)) {
    const set = all[name] ??= { rgb: Array(MATS.length * TONES), glow: [] }, m = MATS.indexOf(mat);
    if (m < 0) throw Error(`palettes.txt: unknown material ${mat} in ${name}`);
    if (set.glow[m] !== undefined) throw Error(`palettes.txt: ${name} ${mat} is there twice`);
    if (tones.length !== TONES || !tones.every(t => /^[0-9a-f]{6}$/i.test(t))) throw Error(`palettes.txt: ${name} ${mat} needs ${TONES} colours`);
    if (!/^[01](\.\d+)?$/.test(glow) || +glow > 1) throw Error(`palettes.txt: ${name} ${mat} has glow ${glow}`);
    set.glow[m] = +glow;
    tones.forEach((t, i) => { set.rgb[m * TONES + i] = [0, 2, 4].map(e => parseInt(t.slice(e, e + 2), 16)); });
  }
  for (const [name, set] of Object.entries(all)) MATS.forEach((m, i) => { if (set.glow[i] === undefined) throw Error(`palettes.txt: ${name} has no ${m}`); });
  return all;
}
