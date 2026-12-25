// Where the parts of the asset path are, and what a bake writes down about itself.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { readGear, shapes } from './gear.mjs';
import { SETS } from './moves.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.join(here, '../..');
/// The scripts that decide what is in a picture.
const SCRIPTS = ['bake', 'figure', 'files', 'frames', 'gear', 'model', 'moves', 'png', 'poses'].map(n => `tools/bake/${n}.mjs`);
export const PICTURES = Object.keys(SETS).flatMap(n => [`assets/sprites/${n}.png`, `assets/sprites/${n}.txt`]);
export const LOCK = 'assets/sprites/bake.lock';
export const FILES = [...SCRIPTS, 'assets/gear.txt', 'assets/palettes.txt', 'assets/models.lock', LOCK, ...PICTURES];

/// Git may write text files with other line ends on Windows.
export const sha = (name, bytes) => createHash('sha256').update(name.endsWith('.png') ? bytes : bytes.toString('utf8').replaceAll('\r\n', '\n')).digest('hex');
/// All files by name. A missing one is left out.
export const readAll = (root = ROOT) => new Map(FILES.filter(f => fs.existsSync(path.join(root, f))).map(f => [f, fs.readFileSync(path.join(root, f))]));

/// What `bake.lock` must say, except for the sources: `sources` are [name, sha].
export function record(files, sources) {
  return ['# Written by tools/bake/bake.mjs. Do not edit: bake again instead.',
    ...sources.map(([name, s]) => `source ${s} ${name}`),
    ...SCRIPTS.map(f => `script ${sha(f, files.get(f))} ${f}`),
    `weapons ${sha('', Buffer.from(shapes(readGear(files.get('assets/gear.txt').toString('utf8')))))} assets/gear.txt`,
    ...PICTURES.map(f => `picture ${sha(f, files.get(f))} ${f}`)].join('\n') + '\n';
}
