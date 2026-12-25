// Checks the baked sprites without the source models.
//   node tools/bake/check.mjs [sheet.png]
// The name is where to save the contact sheet, which is always drawn. It shows
// every outfit, armour and weapon together. CI runs only this file, so it also
// runs the tests beside it, which break one file for each rule.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { FILES, LOCK, readAll, record } from './files.mjs';
import { readLock } from './figure.mjs';
import { MATS, TONES, readGear, readPalettes, weapons } from './gear.mjs';
import { BASIC, CLIPS, LEGS, SETS, count, parts, tilts, sources as needed, wanted } from './moves.mjs';
import { png, readPng } from './png.mjs';
import { Canvas, figure, readSheet } from './sheet.mjs';

/// Moves that stand: the lowest pixel of every frame is on the floor. In a
/// `ground: 'move'` or a strike only that of the lowest frame is.
const STANDS = name => LEGS[name] || BASIC[name]?.ground === 'frame';
const GROUNDED = name => STANDS(name) || BASIC[name]?.ground || CLIPS[name] && !CLIPS[name].air;
/// Seven cells of four pixels, and the hood a little above them when it looks up.
const CROUCH = 32;
/// How far the toe of a kick may be from the front of the body, in pixels.
const TOE = 8;
/// Numbers of the joints, in pairs.
const JOINTS = 18;

/// What is wrong with a set of files, by name. An empty list means nothing.
export function problems(files) {
  const found = [], text = f => files.get(f).toString('utf8');
  const missing = FILES.filter(f => !files.has(f));
  if (missing.length) return missing.map(f => `${f} is missing`);
  let gear, palettes;
  try { gear = readGear(text('assets/gear.txt')); palettes = readPalettes(text('assets/palettes.txt')); } catch (e) { return [e.message]; }

  // ---- gear and colours ----
  const items = weapons(gear).map(w => w.name);
  for (const { id, colours, parts } of gear.outfit) {
    if (!palettes[colours]) found.push(`gear.txt: outfit ${id} has unknown colours ${colours}`);
    for (const p of parts) if (p !== 'body' && p !== 'pack') found.push(`gear.txt: outfit ${id} has unknown part ${p}`);
    if (!parts.includes('body')) found.push(`gear.txt: outfit ${id} has no body`);
  }
  for (const { id, colours } of gear.armour) if (colours && !palettes[colours]) found.push(`gear.txt: armour ${id} has unknown colours ${colours}`);
  for (const w of weapons(gear)) {
    if (!w.boxes.length) found.push(`gear.txt: ${w.name} has no boxes`);
    if (w.hands !== 1 && w.hands !== 2) found.push(`gear.txt: ${w.name} needs one or two hands`);
    if (items.filter(n => n === w.name).length > 1) found.push(`gear.txt: the picture ${w.name} is used twice`);
  }
  for (const kind of ['outfit', 'armour', 'gun', 'blade']) if (!gear[kind].some(r => r.id === 0)) found.push(`gear.txt: no ${kind} 0`);

  // ---- sheets ----
  const sheets = [];
  for (const [set, moves] of Object.entries(SETS)) {
    const say = s => found.push(`${set}: ${s}`);
    let sheet;
    try { sheet = readSheet(text(`assets/sprites/${set}.txt`), readPng(files.get(`assets/sprites/${set}.png`))); } catch (e) { say(e.message); continue; }
    sheets.push(sheet);
    const { image, s: sprites, at, tip, n } = sheet, want = wanted(set, items);
    for (const t of sheet.twice) say(`${t} is there twice`);
    for (const [kind, keys, what] of [['s', want.s, 'sprite'], ['at', want.at, 'joints'], ['tip', want.tip, 'muzzle'], ['n', moves.filter(m => m !== 'aim'), 'frame count']]) {
      const all = new Set(keys);
      for (const k of keys) if (!sheet[kind].has(k)) say(`no ${what} ${k}`);
      for (const k of sheet[kind].keys()) if (!all.has(k)) say(`unknown ${what} ${k}`);
    }
    for (const [name, v] of n) if (moves.includes(name) && v.join() !== [...parts(name), tilts(name).length].join()) say(`${name} has the wrong frame count`);
    for (const [k, v] of at) if (v.length !== JOINTS || !v.every(x => Math.abs(x) < 160)) say(`joints ${k} are wrong`);
    for (const [k, v] of tip) if (v.length !== 2 || !v.every(x => Math.abs(x) < 160)) say(`muzzle ${k} is wrong`);
    if (image.c !== 4) { say('needs an RGBA picture'); continue; }
    for (const [key, v] of sprites) {
      const [x, y, w, h] = v;
      if (v.length !== 6 || !v.every(Number.isInteger) || x < 0 || y < 0 || w < 1 || h < 1 || x + w > image.w || y + h > image.h) { say(`${key} is outside the picture`); v.bad = true; continue; }
      let solid = 0, colour = true, alpha = true;
      for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) {
        const o = (j * image.w + i) * 4, a = image.px[o + 3];
        if (a) { solid++; colour &&= image.px[o] < MATS.length * TONES; }
        alpha &&= a === 0 || a === 255;
      }
      if (!colour) say(`${key} has an unknown colour`);
      if (!alpha) say(`${key} is half clear`);
      // A weapon or jetpack may be wholly behind the body.
      if (/^(body|arm|off)\//.test(key) && solid < 20) say(`${key} is empty`);
    }

    // ---- feet and height ----
    for (const name of moves.filter(m => m !== 'aim')) {
      let lowest = -Infinity;
      for (let f = 0; f < count(name); f++) for (let i = 0; i < tilts(name).length; i++) {
        const v = sprites.get(`body/${name}/${f}/${i}`);
        if (!v || v.bad) continue;
        const foot = v[5] + v[3], pack = sprites.get(`pack/${name}/${f}/${i}`);
        // Whoever lies on the back lies on the jetpack.
        lowest = Math.max(lowest, foot, pack ? pack[5] + pack[3] : foot);
        if (GROUNDED(name) && foot > 0) say(`${name}/${f}/${i} is ${foot} pixels in the floor`);
        if (STANDS(name) && foot < 0) say(`${name}/${f}/${i} floats ${-foot} pixels`);
        for (const w of CLIPS[name] && GROUNDED(name) ? items : []) {
          const s = sprites.get(`${w}/${name}/${f}/${i}`);
          if (s && s[5] + s[3] > 1) say(`${w}/${name}/${f}/${i} is ${s[5] + s[3]} pixels in the floor`);
        }
        const [wind, live] = parts(name), toe = at.get(`${name}/${f}/${i}`)?.[16];
        if (/kick$/.test(name) && f >= wind && f < wind + live && v[4] + v[2] - toe > TOE) say(`${name}/${f}/${i} has its toe on the standing foot`);
        if (name === 'crouch' && -v[5] > CROUCH) say(`${name}/${f}/${i} is ${-v[5]} pixels high`);
      }
      if (GROUNDED(name) && lowest < 0) say(`${name} never touches the floor`);
    }
  }

  // ---- checksums ----
  const lock = readLock(text('assets/models.lock')), sources = [];
  for (const [name, { sha, licence }] of lock) if (!/^[0-9a-f]{64}$/.test(sha) || !licence) found.push(`models.lock: ${name} needs a SHA-256 and a licence note`);
  for (const line of text(LOCK).split(/\r?\n/)) {
    const [kind, sha, name] = line.split(' ');
    if (kind !== 'source') continue;
    sources.push([name, sha]);
    if (lock.get(name)?.sha !== sha) found.push(`${name} in models.lock is not the file of the last bake`);
  }
  const have = new Set(sources.map(([name]) => name));
  for (const name of needed()) if (!have.delete(name)) found.push(`bake.lock does not name ${name}`);
  for (const name of have) found.push(`bake.lock names ${name}, which no move uses`);
  const now = record(files, sources).split('\n'), then = new Set(text(LOCK).split(/\r?\n/));
  for (const line of now) if (!then.has(line)) found.push(`${line.split(' ').at(-1)} has changed since the last bake`);

  // ---- every combination can be drawn ----
  if (!found.length) try { contactSheet(sheets, gear, palettes); } catch (e) { found.push(`contact sheet: ${e.message}`); }
  return found;
}

/// Every outfit with every armour and weapon, one row each.
export function contactSheet(sheets, gear, palettes) {
  const looks = gear.outfit.flatMap(o => gear.armour.flatMap(a => weapons(gear).map(weapon => ({ parts: o.parts, colours: palettes[a.colours ?? o.colours], weapon }))));
  const poses = [['idle', 0, 2, 12], ['idle', 2, 4, 20], ['walk', 3, 2, 12], ['run', 1, 2, 12], ['run', 6, 1, 6], ['jump', 0, 3, 16], ['fall', 2, 1, 5], ['jet', 3, 2, 12], ['swim', 3, 2, 12], ['stance', 0, 2, 12], ['duck', 1, 2, 12], ['crouch', 2, 2, 12],
    ['crouch', 6, 4, 20], ['lowkick', 3, 0], ['kick', 5, 0], ['hurt', 0, 0], ['hurt1', 1, 0], ['hurt2', 1, 0], ['flung', 6, 0], ['dead1', 5, 0], ['dead2', 9, 0], ['dead3', 11, 0], ['cut', 6, 1], ['lowslash', 6, 0]];
  const W = 84, H = 84, out = new Canvas(poses.length * W, looks.length * H);
  looks.forEach((look, r) => poses.forEach(([move, f, i, aim], c) => {
    if (gear.gun.includes(look.weapon) && (move === 'cut' || move === 'lowslash')) return;
    figure(out, sheets, move, f, i, c * W + W / 2 - 4, r * H + H - 12, look, aim);
  }));
  return out;
}

function main(save) {
  const files = readAll(), found = problems(files);
  if (found.length) {
    console.error(`${found.slice(0, 40).join('\n')}${found.length > 40 ? `\nand ${found.length - 40} more` : ''}\ndocs/assets.md explains how to bake again.`);
    return 1;
  }
  const read = f => files.get(f).toString('utf8'), sheets = Object.keys(SETS).map(n => readSheet(read(`assets/sprites/${n}.txt`), readPng(files.get(`assets/sprites/${n}.png`))));
  const sheet = contactSheet(sheets, readGear(read('assets/gear.txt')), readPalettes(read('assets/palettes.txt')));
  if (save) fs.writeFileSync(save, png(sheet.w, sheet.h, sheet.px));
  console.log(`${sheets.reduce((n, s) => n + s.s.size, 0)} sprites are complete, and the contact sheet of ${sheet.w}x${sheet.h} ${save ? `is in ${save}` : 'could be drawn'}.`);
  const tests = path.join(path.dirname(fileURLToPath(import.meta.url)), 'check.test.mjs');
  return spawnSync(process.execPath, ['--test', tests], { stdio: 'inherit' }).status ?? 1;
}
if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main(process.argv[2]);
