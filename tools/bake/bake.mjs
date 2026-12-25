// Turns the Meshy models into the sprites the viewer builds in.
//   node tools/bake/bake.mjs <models folder>                    bake everything
//   node tools/bake/bake.mjs <models folder> --compare          bake, but only compare with assets/sprites
//   node tools/bake/bake.mjs <models folder> --try a,b out.png  look at any moves, also ones no set has yet
// Add `--threads n` for more or fewer than four. docs/assets.md explains the rest.
import fs from 'node:fs';
import path from 'node:path';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { LOCK, PICTURES, ROOT, readAll, record } from './files.mjs';
import { Figure, Sheet, readLock } from './figure.mjs';
import { Poser } from './frames.mjs';
import { readGear, readPalettes, weapons } from './gear.mjs';
import { BASIC, CLIPS, LEGS, SETS, count, tilts } from './moves.mjs';
import { png, readPng } from './png.mjs';
import { readSheet, strips } from './sheet.mjs';

const USE = 'Use: node tools/bake/bake.mjs <models folder> [--compare | --try move,move out.png] [--threads n]';

/// Bakes moves on several threads. The result does not depend on their number.
async function bakeMoves(folder, names, threads) {
  const cost = n => n === 'aim' ? 90 : count(n) * tilts(n).length, left = [...names].sort((a, b) => cost(b) - cost(a)), done = {}, used = new Map();
  await Promise.all(Array.from({ length: Math.min(threads, left.length) }, () => new Promise((ok, bad) => {
    const w = new Worker(new URL(import.meta.url), { workerData: folder }), next = () => left.length ? w.postMessage(left.shift()) : (w.terminate(), ok());
    w.on('error', bad);
    w.on('message', r => { done[r.name] = r; r.used.forEach(([n, s]) => used.set(n, s)); next(); });
    next();
  })));
  return { done, used: [...used].sort(([a], [b]) => a < b ? -1 : 1) };
}
function join(done, names) {
  const sheet = new Sheet();
  for (const n of names) { sheet.list.push(...done[n].list); sheet.text.push(...done[n].text); }
  return sheet.pack();
}

async function main(args) {
  const flag = name => { const i = args.indexOf(name); return i < 0 ? undefined : args.splice(i, 1) && i; };
  let i = flag('--threads');
  const threads = i === undefined ? 4 : +args.splice(i, 1)[0];
  const compare = flag('--compare') !== undefined;
  i = flag('--try');
  const [only, out] = i === undefined ? [] : args.splice(i, 2);
  const folder = args[0], every = ['aim', ...Object.keys({ ...BASIC, ...LEGS, ...CLIPS })];
  if (args.length !== 1 || !(threads >= 1) || i !== undefined && !out) { console.error(USE); return 2; }
  if (!fs.existsSync(path.join(folder, 'runner/character.glb'))) { console.error(`${folder} has no runner/character.glb. It must be a copy of the private repository.`); return 2; }
  const start = performance.now(), names = only?.split(',') ?? Object.values(SETS).flat(), unknown = names.filter(n => !every.includes(n));
  if (unknown.length) { console.error(`No such move: ${unknown.join(', ')}. There are ${every.join(', ')}.`); return 2; }
  const { done, used } = await bakeMoves(folder, names, threads), seconds = () => `${((performance.now() - start) / 1000).toFixed(1)} s on ${threads} threads`;
  if (only) {
    const { w, h, px, text } = join(done, names), sheet = readSheet(text, { w, h, c: 4, px });
    const picture = strips(sheet, names, readPalettes(fs.readFileSync(path.join(ROOT, 'assets/palettes.txt'), 'utf8')).runner);
    fs.writeFileSync(out, png(picture.w, picture.h, picture.px));
    console.log(`${out}: ${names.join(', ')}, ${seconds()}`);
    return 0;
  }
  const files = readAll();
  if (compare) {
    let same = true;
    for (const [set, moves] of Object.entries(SETS)) {
      const { w, h, px, text } = join(done, moves), [a, b] = ['png', 'txt'].map(e => files.get(`assets/sprites/${set}.${e}`));
      if (!a || !b) { console.log(`${set}: not baked yet`); same = false; continue; }
      const bytes = a.equals(png(w, h, px)), old = readPng(a), pixels = old.w === w && old.h === h && Buffer.from(old.px).equals(Buffer.from(px)), places = b.toString('utf8').replaceAll('\r\n', '\n') === text;
      console.log(`${set}: file ${bytes ? 'same' : 'packed differently'}, pixels ${pixels ? 'same' : 'DIFFERENT'}, places ${places ? 'same' : 'DIFFERENT'}`);
      same &&= pixels && places; // another zlib packs the same pixels differently
    }
    console.log(`Node ${process.version}, zlib ${process.versions.zlib}, ${process.platform}, ${seconds()}`);
    return same ? 0 : 1;
  }
  fs.mkdirSync(path.join(ROOT, 'assets/sprites'), { recursive: true });
  for (const [set, moves] of Object.entries(SETS)) {
    const { w, h, px, text } = join(done, moves), bytes = png(w, h, px);
    files.set(`assets/sprites/${set}.png`, bytes);
    files.set(`assets/sprites/${set}.txt`, Buffer.from(text));
    console.log(`${set}: ${text.match(/^s /gm).length} sprites, ${w}x${h}, ${(bytes.length / 1024).toFixed(0)} KB and ${(text.length / 1024).toFixed(0)} KB of places`);
  }
  files.set(LOCK, Buffer.from(record(files, used)));
  for (const f of [...PICTURES, LOCK]) fs.writeFileSync(path.join(ROOT, f), files.get(f));
  console.log(seconds());
  return 0;
}

if (isMainThread) process.exitCode = await main(process.argv.slice(2));
else {
  const text = f => fs.readFileSync(path.join(ROOT, 'assets', f), 'utf8'), gear = readGear(text('gear.txt'));
  const items = weapons(gear).map(i => ({ ...i, blade: gear.blade.includes(i) }));
  const figure = new Figure(workerData, readLock(text('models.lock'))), poser = new Poser(figure, items);
  parentPort.on('message', name => { const { list, text } = poser.bake(name); parentPort.postMessage({ name, list, text, used: [...figure.used] }); });
}
