// node --test tools/raw-files.test.mjs
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { rawKind } from './raw-files.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const GLB = Buffer.concat([Buffer.from('glTF'), Buffer.from([2, 0, 0, 0, 12, 0, 0, 0])]);

/** A new repository. `commit` writes files (null deletes) and commits them. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), 'raw-files-'));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid',
      '-c', 'commit.gpgsign=false', '-c', 'core.autocrlf=false', ...args], { cwd: dir, encoding: 'utf8' });
  git('init', '-q');
  const add = (files) => {
    for (const [name, bytes] of Object.entries(files)) {
      if (bytes === null) rmSync(join(dir, name));
      else writeFileSync(join(dir, name), bytes);
    }
    git('add', '-A', '-f');
  };
  const commit = (files) => { add(files); git('commit', '-qm', 'change'); };
  const check = () => {
    const run = spawnSync(process.execPath, [join(here, 'raw-files.mjs')], { cwd: dir, encoding: 'utf8' });
    return { code: run.status, text: run.stdout + run.stderr };
  };
  return { dir, git, add, commit, check };
}

test('a GLB is refused under its own name and under a false one', (t) => {
  for (const name of ['runner.glb', 'RUNNER.GLB', 'runner.png', 'notes ä.txt', 'runner']) {
    const { commit, check } = repository(t);
    commit({ 'README.md': 'hello\n', [name]: GLB });
    const { code, text } = check();
    assert.equal(code, 1, `${name}: ${text}`);
    assert.ok(text.includes(name), text);
  }
});

test('a raw file stays refused after a later commit deletes it', (t) => {
  const { commit, check } = repository(t);
  commit({ 'README.md': 'hello\n' });
  assert.equal(check().code, 0);
  commit({ 'a.png': GLB });
  commit({ 'a.png': null });
  const { code, text } = check();
  assert.equal(code, 1);
  assert.ok(text.includes('a.png'), text);
});

test('a raw file on a merged side branch is found', (t) => {
  const { git, commit, check } = repository(t);
  commit({ 'README.md': 'hello\n' });
  const main = git('branch', '--show-current').trim();
  git('checkout', '-qb', 'side');
  commit({ 'side.dat': GLB });
  commit({ 'side.dat': null });
  git('checkout', '-q', main);
  commit({ 'other.txt': 'x\n' });
  git('merge', '-q', '--no-ff', '-m', 'merge', 'side');
  assert.equal(check().code, 1);
});

test('a staged raw file is refused before it is committed', (t) => {
  const { add, commit, check } = repository(t);
  commit({ 'README.md': 'hello\n' });
  add({ 'a.bin': GLB });
  assert.equal(check().code, 1);
});

test('a second name for known bytes is checked by its ending', (t) => {
  const { commit, check } = repository(t);
  commit({ 'a.txt': 'same\n' });
  commit({ 'b.obj': 'same\n' });
  assert.equal(check().code, 1);
});

test('a shallow copy is refused, because it hides older commits', (t) => {
  const { dir, git, commit, check } = repository(t);
  commit({ 'a.txt': '1\n' });
  commit({ 'a.txt': '2\n' });
  writeFileSync(join(dir, '.git', 'shallow'), git('rev-parse', 'HEAD'));
  const { code, text } = check();
  assert.equal(code, 1);
  assert.match(text, /full history/);
});

test('each kind is known by its first bytes', () => {
  const kinds = {
    glTF: ['glTF\x02', '{"asset":{"version":"2.0"},"meshes":[]}', '\n{\n "scene": 0,\n "asset" : { "extras": {}, "version" : "2.0" } }'],
    FBX: ['Kaydara FBX Binary  \0', '; FBX 7.7.0 project file\n'],
    OBJ: ['v 0 0 0\n', '# made by x\nmtllib a.mtl\r\no body\r\nv -1.5 2e-3 .5 1\r\n'],
    USD: ['PXR-USDC\0', '#usda 1.0\n'],
    Blender: ['BLENDER-v300'],
    compressed: ['PK\x03\x04', Buffer.from([0x1f, 0x8b, 8]), Buffer.from([0x28, 0xb5, 0x2f, 0xfd])],
  };
  for (const [kind, samples] of Object.entries(kinds)) {
    for (const bytes of samples) {
      assert.match(rawKind('a.dat', Buffer.from(bytes)) ?? 'nothing', new RegExp(kind), String(bytes));
    }
  }
  for (const end of ['glb', 'gltf', 'fbx', 'obj', 'usdz', 'usd', 'usda', 'usdc', 'blend', 'blend1']) {
    assert.ok(rawKind(`x/a.${end}`, Buffer.from('')), end);
    assert.ok(rawKind(`x/a.${end.toUpperCase()}`, Buffer.from('')), end);
  }
});

test('an OBJ is known by its first statement, however it is written', () => {
  for (const text of [
    '#made by x\nv 0 0 0\n', '#\n\n  # x\n  v 0 0 0\n', '\tv 1 2 3\n', 'v +1 +2.5 +.5\n', 'v 1. 2.E+3 3\n',
    'vt 0.5 0.5\nv 0 0 0\n', 'v 1 2 3#x\n', 'v 1 2 3 1 0 0\n', 'vn 0 1 0\nv 0 0 0\n', '  vt +0 1\n', 'usemtl a\ns off\nv 0 0 0\n',
    `${'# long header\n'.repeat(20000)}v 0 0 0\n`,
  ]) {
    assert.equal(rawKind('a.dat', Buffer.from(text)), 'OBJ file', text.slice(0, 40));
  }
});

test('text formats are known behind a byte order mark', () => {
  for (const [kind, text] of Object.entries({
    OBJ: 'v 0 0 0\n', FBX: '; FBX 7.7.0 project file\n', USD: '#usda 1.0\n', glTF: '{"asset":{"version":"2.0"}}',
  })) {
    const little = Buffer.from(`\ufeff${text}`, 'utf16le');
    for (const bytes of [Buffer.from(`\ufeff${text}`), little, Buffer.from(little).swap16()]) {
      assert.equal(rawKind('a.dat', bytes), `${kind} file`, bytes.toString('hex', 0, 8));
    }
  }
});

test('JSON is glTF only with a version inside its asset', () => {
  for (const json of [
    '{"asset":{}}', '{"asset":{"name":"lamp"},"version":"2.0"}', '{"asset":"2.0"}', '{"asset":null}',
    '{"list":[{"asset":{"version":"2.0"}}]}', '{"asset":{"version":2}}', '{ not json "asset":{',
  ]) {
    assert.equal(rawKind('a.json', Buffer.from(json)), null, json);
  }
});

test('a glTF that is not strict JSON is still refused', () => {
  const asset = '"asset":{"extras":{},"version":"2.0"}';
  for (const text of [`{/* { " */${asset}}`, `{"a":"\\"}",${asset},}`, `{${asset},}`, `{// note\n${asset}}`, `{${asset}}\0\0`, `{${asset}`]) {
    assert.equal(rawKind('a.dat', Buffer.from(text)), 'glTF file', text);
  }
});

test('JSON with comments passes when the version is not directly in the asset', () => {
  for (const text of [
    '{ // ok\n "asset": {"name":"lamp"}, "version": "2.0" }',
    '{"asset":{"tool":{"version":"2.0"}},}',
    '{"asset":{"name":"} \\" \\"version\\":\\"2.0\\""},}',
    '{"list":[{"asset":{"version":"2.0"}}],}',
    '{"asset":{ // "version":"2.0"\n},}',
  ]) {
    assert.equal(rawKind('a.json', Buffer.from(text)), null, text);
  }
});

// The first two took about 10 seconds each with patterns that backtrack. The
// limit is far above the few milliseconds they need now.
test('large hostile files are checked quickly', () => {
  const ones = '1'.repeat(2000);
  for (const [name, text] of Object.entries({
    digits: `v ${ones} ${ones}x\n`,
    assets: `{${'"asset":{'.repeat(40000)}`,
    'long digits': `v ${ones.repeat(200)} ${ones.repeat(200)}x\n`,
    'closed assets': `{${'"asset":{},'.repeat(100000)}`,
    versions: `{"asset":{${'"version":"1'.repeat(100000)}`,
    'escaped quotes': `{${'\\"'.repeat(500000)}`,
    'open comments': `{${'/*'.repeat(500000)}`,
    slashes: `{${'/ '.repeat(500000)}`,
    spaces: `v${' '.repeat(1000000)}x\n`,
    'blank lines': `${' \n'.repeat(500000)}x\n`,
  })) {
    const start = performance.now();
    assert.equal(rawKind('a.dat', Buffer.from(text)), null, name);
    const taken = performance.now() - start;
    assert.ok(taken < 3000, `${name} took ${Math.round(taken)} ms`);
  }
});

test('ordinary files pass', () => {
  for (const [name, bytes] of Object.entries({
    'a.png': '\x89PNG\r\n', 'a.json': '{"name":"asset"}', 'a.md': '# v 1 2 3\ntext\n', 'a.rs': 'v\n', 'b.md': 'v 2 is out\n', 'c.txt': 'vn is a normal\n', 'd.txt': 'v 1 2 3abc\n', 'e.txt': 'vt 1 2px\n', 'odd': '\xfe\xffabc',
    'a.rec': 'version 2\nscene arena\n', 'empty': '',
  })) {
    assert.equal(rawKind(name, Buffer.from(bytes, 'latin1')), null, name);
  }
});

test('.gitignore refuses the same endings in any case', (t) => {
  const { dir, git } = repository(t);
  copyFileSync(join(here, '..', '.gitignore'), join(dir, '.gitignore'));
  const names = ['a.glb', 'a.GLB', 'a.gltf', 'a.Fbx', 'a.obj', 'a.usdz', 'a.usd', 'a.usda', 'a.usdc',
    'a.blend', 'a.blend1', 'deep/er/a.USDZ'];
  const ignored = git('-c', 'core.ignorecase=false', 'check-ignore', ...names).trim().split('\n');
  assert.deepEqual(ignored, names);
  const kept = spawnSync('git', ['check-ignore', 'a.png', 'a.object', 'blend.rs'], { cwd: dir });
  assert.equal(kept.status, 1);
});
