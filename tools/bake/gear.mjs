// Reads `assets/gear.txt` and `assets/palettes.txt`.
export const MATS = ['cloth', 'dark', 'pants', 'skin', 'glow', 'metal', 'coil', 'blade'];
export const TONES = 5;

const lines = text => text.split(/\r?\n/).map(l => l.replace(/#.*/, '').trim()).filter(Boolean).map(l => l.split(/\s+/));
const number = v => { if (v === undefined || !Number.isFinite(+v)) throw Error(`gear.txt: "${v}" is not a number`); return +v; };

/// Rows by kind, in the order of the file.
export function readGear(text) {
  const gear = { outfit: [], armour: [], gun: [], blade: [] };
  let item;
  for (const [kind, ...w] of lines(text)) {
    if (kind === 'box') {
      if (!item) throw Error('gear.txt: a box before any weapon');
      const [f0, f1, u0, u1, n] = w.slice(0, 5).map(number);
      if (!MATS.includes(w[5])) throw Error(`gear.txt: unknown material ${w[5]}`);
      item.boxes.push({ f0, f1, u0, u1, n, mat: MATS.indexOf(w[5]), tone: number(w[6]), tip: number(w[7] ?? 1) });
      continue;
    }
    if (!gear[kind]) throw Error(`gear.txt: unknown word ${kind}`);
    const id = number(w[0]);
    if (gear[kind].some(r => r.id === id)) throw Error(`gear.txt: ${kind} ${id} is there twice`);
    item = undefined;
    if (kind === 'outfit') gear.outfit.push({ id, colours: w[1], parts: w.slice(2) });
    else if (kind === 'armour') gear.armour.push({ id, colours: w[1] === '-' ? undefined : w[1] });
    else gear[kind].push(item = { id, name: w[1], tip: [number(w[2]), number(w[3])], hands: number(w[4]), boxes: [] });
  }
  return gear;
}
export const weapons = gear => [...gear.gun, ...gear.blade];
/// What of the gear is in the pictures. Rows for outfits need no new bake.
export const shapes = gear => JSON.stringify(weapons(gear).map(({ name, tip, boxes }) => ({ name, tip, boxes })));

/// Forty colours for each name, five tones for each material, and its glow.
export function readPalettes(text) {
  const all = {};
  for (const [name, mat, glow, ...tones] of lines(text)) {
    const set = all[name] ??= { rgb: Array(MATS.length * TONES), glow: [] }, m = MATS.indexOf(mat);
    if (m < 0) throw Error(`palettes.txt: unknown material ${mat} in ${name}`);
    if (set.glow[m] !== undefined) throw Error(`palettes.txt: ${name} ${mat} is there twice`);
    if (tones.length !== TONES || !tones.every(t => /^[0-9a-f]{6}$/i.test(t))) throw Error(`palettes.txt: ${name} ${mat} needs ${TONES} colours`);
    if (!(+glow >= 0 && +glow <= 1)) throw Error(`palettes.txt: ${name} ${mat} has glow ${glow}`);
    set.glow[m] = +glow;
    tones.forEach((t, i) => { set.rgb[m * TONES + i] = [0, 2, 4].map(e => parseInt(t.slice(e, e + 2), 16)); });
  }
  for (const [name, set] of Object.entries(all)) MATS.forEach((m, i) => { if (set.glow[i] === undefined) throw Error(`palettes.txt: ${name} has no ${m}`); });
  return all;
}
