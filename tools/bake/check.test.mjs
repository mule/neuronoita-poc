// One broken file for each rule of check.mjs.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { problems } from './check.mjs';
import { LOCK, ROOT, readAll, record } from './files.mjs';
import { readGear, shapes } from './gear.mjs';
import { png, readPng } from './png.mjs';

const RUNNER = 'assets/sprites/runner.txt', PICTURE = 'assets/sprites/runner.png', MOVES = 'assets/sprites/moves.txt';
const good = readAll();
const sources = files => files.get(LOCK).toString().split(/\r?\n/).filter(l => l.startsWith('source')).map(l => l.split(' ')).map(([, sha, name]) => [name, sha]);
/// The files with one of them changed. `seal` writes the checksums again, so
/// that only the rule in question is broken.
function broken(name, change, seal = true) {
  const files = new Map(good), old = files.get(name), now = change(name.endsWith('.png') ? old : old.toString().replaceAll('\r\n', '\n'));
  assert.ok(!old.equals(Buffer.from(now)), 'the change did nothing');
  files.set(name, Buffer.from(now));
  // A file that cannot be read has no checksum to write.
  if (seal && !/^(gear|palettes)\.txt/.test(problems(files)[0])) files.set(LOCK, Buffer.from(record(files, sources(files))));
  return problems(files);
}
/// A change to the first pixel of the sprite `body/idle/0/0`.
const pixel = change => b => {
  const image = readPng(b), s = good.get(RUNNER).toString().match(/^s body\/idle\/0\/0 (\d+) (\d+) (\d+) (\d+)/m).slice(1).map(Number);
  for (let y = s[1]; y < s[1] + s[3]; y++) for (let x = s[0]; x < s[0] + s[2]; x++) {
    const o = (y * image.w + x) * 4;
    if (image.px[o + 3] && change(image.px, o)) return png(image.w, image.h, image.px);
  }
  return png(image.w, image.h, image.px);
};
const move = (key, i, by) => t => t.replace(new RegExp(`^${key} .*`, 'm'), l => { const w = l.split(' '); w[i] = Number(w[i]) + by; return w.join(' '); });
const CASES = [
  ['a sprite outside the picture', RUNNER, move('s body/run/3/2', 2, 1000), /body\/run\/3\/2 is outside/],
  ['a missing frame', RUNNER, t => t.replace(/^s body\/run\/3\/2 .*\n/m, ''), /no sprite body\/run\/3\/2/],
  ['a missing frame of a weapon', MOVES, t => t.replace(/^s pistol\/kick\/2\/0 .*\n/m, ''), /no sprite pistol\/kick\/2\/0/],
  ['a frame nobody knows', RUNNER, t => t.replace('s body/run/3/2 ', 's body/hop/3/2 '), /unknown sprite body\/hop/],
  ['a frame twice', RUNNER, t => t + t.match(/^s body\/run\/3\/2 .*\n/m)[0], /body\/run\/3\/2 is there twice/],
  ['missing joints', RUNNER, t => t.replace(/^at run\/3\/2 .*\n/m, ''), /no joints run\/3\/2/],
  ['joints cut short', RUNNER, t => t.replace(/^(at run\/3\/2 .*) \S+$/m, '$1'), /joints run\/3\/2 are wrong/],
  ['a missing muzzle', RUNNER, t => t.replace(/^tip pistol\/aim\/4 .*\n/m, ''), /no muzzle pistol\/aim\/4/],
  ['a wrong frame count', MOVES, move('n cut', 2, 1), /cut has the wrong frame count/],
  ['an unknown colour in a sprite', PICTURE, pixel((px, o) => { px[o] = 40; return true; }), /body\/idle\/0\/0 has an unknown colour/],
  ['a half clear pixel', PICTURE, pixel((px, o) => { px[o + 3] = 90; return true; }), /body\/idle\/0\/0 is half clear/],
  ['an empty body', PICTURE, pixel((px, o) => { px[o + 3] = 0; }), /body\/idle\/0\/0 is empty/],
  ['feet in the floor', RUNNER, move('s body/walk/0/2', 7, 9), /walk\/0\/2 is \d+ pixels in the floor/],
  ['feet above the floor', RUNNER, move('s body/idle/0/2', 7, -2), /idle\/0\/2 floats 2 pixels/],
  ['a crouch that is too high', MOVES, t => move('s body/crouch/0/2', 5, 8)(move('s body/crouch/0/2', 7, -8)(t)), /crouch\/0\/2 is \d+ pixels high/],
  ['a weapon without pictures', 'assets/gear.txt', t => `${t}gun 200 rifle 0.4 0 2\nbox 0 0.4 0 0.05 0.02 metal 0.8\n`, /no sprite rifle\/aim\/0/],
  ['a box of unknown material', 'assets/gear.txt', t => t.replace('metal 0.85', 'cheese 0.85'), /unknown material cheese/],
  ['an outfit in unknown colours', 'assets/gear.txt', t => t.replace('outfit 1 lift', 'outfit 1 pink'), /outfit 1 has unknown colours pink/],
  ['an item twice', 'assets/gear.txt', t => t.replace('outfit 1 lift', 'outfit 0 lift'), /outfit 0 is there twice/],
  ...['1.5', '-1', '300', '0x1', 'one'].map(id => [`the ID ${id}`, 'assets/gear.txt', t => t.replace('outfit 1 lift', `outfit ${id} lift`), /is not an ID from 0 to 255/]),
  ['words too many', 'assets/gear.txt', t => t.replace('armour 1 plate', 'armour 1 plate what'), /has 4 words instead of 3/],
  ['words too few', 'assets/gear.txt', t => t.replace(' coil 0.75', ' coil'), /has 7 words instead of 8 or 9/],
  ['a weapon like one that is not there', 'assets/gear.txt', t => `${t}gun 200 rifle\n`, /no gun above it has that picture/],
  ['a gun that looks like a blade', 'assets/gear.txt', t => `${t}gun 200 blade\n`, /no gun above it has that picture/],
  ['two weapons that share a name', 'assets/gear.txt', t => `${t}gun 200 pistol 0.2 0 1\nbox 0 0.4 0 0.05 0.02 metal 0.8\n`, /the picture pistol is used twice/],
  ['a kick that follows the wrong foot', MOVES, move('at lowkick/3/0', 18, -30), /lowkick\/3\/0 has its toe on the standing foot/],
  ['a gun in the floor', MOVES, move('s scatter/lowkick/3/0', 7, 5), /scatter\/lowkick\/3\/0 is \d+ pixels in the floor/],
  ['a colour set without skin', 'assets/palettes.txt', t => t.replace(/^lift skin.*\n/m, ''), /lift has no skin/],
  ['a colour that is none', 'assets/palettes.txt', t => t.replace(/ffffff$/m, 'fffffg'), /needs 5 colours/],
  ['a source without a licence', 'assets/models.lock', t => t.replace(/  library$/m, ''), /needs a SHA-256 and a licence note/],
];
test('the files in the repository are right', () => assert.deepEqual(problems(good), []));
for (const [name, file, change, says] of CASES) test(name, () => assert.match(broken(file, change).join('\n'), says));
test('checksums tell of a change that broke nothing else', () => {
  assert.deepEqual(broken('tools/bake/figure.mjs', t => `${t}\n`, false), ['tools/bake/figure.mjs has changed since the last bake']);
  assert.deepEqual(broken('assets/gear.txt', t => t.replace('metal 0.85', 'metal 0.8'), false), ['assets/gear.txt has changed since the last bake']);
  assert.deepEqual(broken(PICTURE, pixel((px, o) => { px[o] ^= 1; return true; }), false), [`${PICTURE} has changed since the last bake`]);
  assert.match(broken('assets/models.lock', t => t.replace(/^[0-9a-f]{8}/m, '00000000'), false).join(), /runner\/character.glb in models.lock is not the file of the last bake/);
});
test('the lock names every source, and no other', () => {
  const change = (from, to) => { const files = new Map(good); files.set(LOCK, Buffer.from(good.get(LOCK).toString().replace(from, to))); return problems(files); };
  assert.deepEqual(change(/^source .* clips\/206-kick.glb\r?\n/m, ''), ['bake.lock does not name clips/206-kick.glb']);
  assert.ok(change('clips/206-kick.glb', 'clips/4-attack.glb').includes('bake.lock names clips/4-attack.glb, which no move uses'));
});
test('a missing file is named', () => {
  const files = new Map(good);
  files.delete(PICTURE);
  assert.deepEqual(problems(files), [`${PICTURE} is missing`]);
});
test('colours and outfits need no new bake, and line ends do not matter', () => {
  assert.deepEqual(broken('assets/palettes.txt', t => t.replace('4a4866', '4a4867'), false), []);
  assert.deepEqual(broken('assets/gear.txt', t => t.replace('outfit 1 lift', 'outfit 200 guard body\noutfit 1 lift'), false), []);
  // A guard without a jetpack and with a gun that looks like the pistol.
  assert.deepEqual(broken('assets/gear.txt', t => `${t}outfit 200 guard body\ngun 200 pistol\nblade 200 blade\n`, false), []);
  const files = new Map([...good].map(([n, b]) => [n, n.endsWith('.png') ? b : Buffer.from(b.toString().replace(/\r?\n/g, '\r\n'))]));
  assert.deepEqual(problems(files), []);
  assert.equal(shapes(readGear(files.get('assets/gear.txt').toString())), shapes(readGear(good.get('assets/gear.txt').toString())));
});
test('no file names a folder of one PC', () => {
  const at = f => path.join(ROOT, f), list = dir => fs.readdirSync(at(dir)).map(f => `${dir}/${f}`).filter(f => fs.statSync(at(f)).isFile() && !f.endsWith('.png'));
  for (const f of [...list('tools/bake'), ...list('assets'), ...list('assets/sprites')]) assert.doesNotMatch(fs.readFileSync(at(f), 'utf8'), /\b[A-Z]:[\\/]\w|\/(?:home|Users)\/\w/, f);
});
