// Refuse raw 3D files. They belong in the private repository, see
// docs/epic-4.md. A file that a later commit deletes stays public, so this
// reads every file of every commit behind HEAD, and whatever is staged.
//
//   node tools/raw-files.mjs
import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

const ENDING = /\.(glb|gltf|fbx|obj|usd[acz]?|blend\d*)$/i;
const STARTS = [
  ['glTF', 'glTF'],
  ['Kaydara FBX', 'FBX'],
  ['; FBX', 'FBX'],
  ['PXR-USDC', 'USD'],
  ['#usda', 'USD'],
  ['BLENDER', 'Blender'],
  // USDZ is a zip file and Blender saves with gzip or zstd. No archive has a
  // place here, since it could hold anything.
  ['PK\x03\x04', 'compressed'],
  ['\x1f\x8b', 'compressed'],
  ['\x28\xb5\x2f\xfd', 'compressed'],
];
const NUMBER = String.raw`[ \t]+[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?`;
const VERTEX = new RegExp(`^[ \\t]*(?:v(?:${NUMBER}){3}|v[tn](?:${NUMBER}){2})`);

/** Text without its byte order mark, which also tells the encoding. */
function decode(bytes) {
  const mark = bytes.toString('latin1', 0, 2);
  if (mark === '\xff\xfe') return bytes.toString('utf16le', 2);
  if (mark === '\xfe\xff') {
    // Skip an odd last byte, which swap16 rejects.
    return Buffer.from(bytes.subarray(2, bytes.length - (bytes.length % 2))).swap16().toString('utf16le');
  }
  return bytes.toString('utf8').replace(/^\ufeff/, '');
}

/** OBJ has no fixed start. Its first statement is a vertex, or names before one. */
function isObj(text) {
  for (const [line] of text.matchAll(/[^\r\n]+/g)) {
    if (!/^[ \t]*(?:$|#|(?:mtllib|usemtl|o|g|s)(?:[ \t]|$))/.test(line)) return VERTEX.test(line);
  }
  return false;
}

/** glTF requires a version such as "2.0" inside its asset. */
function isGltf(text) {
  if (!/^\s*\{/.test(text)) return false;
  try {
    const version = JSON.parse(text).asset?.version;
    return typeof version === 'string' && /^\d+\.\d+$/.test(version);
  } catch {
    // Some programs also read broken JSON, so look for the same words.
    return /"asset"\s*:\s*\{[^]*?"version"\s*:\s*"\d+\.\d+"/.test(text);
  }
}

/** What a file is if it is refused, otherwise null. */
export function rawKind(path, bytes) {
  if (ENDING.test(path)) return '3D file ending';
  const text = decode(bytes);
  for (const start of [bytes.toString('latin1', 0, 16), text]) {
    const known = STARTS.find(([magic]) => start.startsWith(magic));
    if (known) return `${known[1]} file`;
  }
  if (isGltf(text)) return 'glTF file';
  return isObj(text) ? 'OBJ file' : null;
}

const git = (args, input) =>
  execFileSync('git', args, { input, maxBuffer: 2 ** 30, stdio: ['pipe', 'pipe', 'inherit'] });

/** Every path and content behind HEAD, and in the index, as "content path". */
function listed() {
  const found = new Map();
  const add = (mode, id, path) => {
    // Skip deletions and links to other repositories.
    if (!/^0+$/.test(id) && mode !== '160000') found.set(`${id} ${path}`, [id, path]);
  };
  const log = git(['log', 'HEAD', '--root', '-m', '--raw', '--no-abbrev', '--no-renames', '-z', '--format=']);
  const parts = log.toString().split('\0');
  for (let i = 0; i < parts.length; i++) {
    const change = /^\s*:\d+ (\d+) [0-9a-f]+ ([0-9a-f]+) \w+$/.exec(parts[i]);
    if (change) add(change[1], change[2], parts[++i]);
  }
  for (const line of git(['ls-files', '--full-name', '-s', '-z', ':/']).toString().split('\0')) {
    const entry = /^(\d+) ([0-9a-f]+) \d\t(.*)$/s.exec(line);
    if (entry) add(entry[1], entry[2], entry[3]);
  }
  return [...found.values()];
}

/** The bytes of each content id. */
function contents(ids) {
  const out = git(['cat-file', '--batch'], ids.join('\n') + '\n');
  const found = new Map();
  let at = 0;
  for (const id of ids) {
    const end = out.indexOf(10, at);
    const [, type, size] = out.toString('latin1', at, end).split(' ');
    if (type !== 'blob') throw new Error(`cannot read ${id}`);
    found.set(id, out.subarray(end + 1, end + 1 + Number(size)));
    at = end + 2 + Number(size);
  }
  return found;
}

function main() {
  if (git(['rev-parse', '--is-shallow-repository']).toString().trim() !== 'false') {
    console.error('Raw file check needs the full history. Run git fetch --unshallow first.');
    return 1;
  }
  const files = listed();
  // An empty list would mean that Git's output was misread.
  if (files.length === 0) throw new Error('found no files to check');
  const bytes = contents([...new Set(files.map(([id]) => id))]);
  const refused = files.flatMap(([id, path]) => {
    const kind = rawKind(path, bytes.get(id));
    return kind ? [`${path}: ${kind} (${id.slice(0, 12)})`] : [];
  });
  if (refused.length === 0) {
    console.log(`No raw 3D files in ${files.length} versions of files.`);
    return 0;
  }
  console.error(`${refused.join('\n')}
Raw 3D files must not be in any commit of this public repository. Take them
out of the commits themselves. Deleting them in a new commit is not enough.`);
  return 1;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) process.exitCode = main();
