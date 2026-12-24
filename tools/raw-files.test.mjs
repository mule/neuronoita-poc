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
    glTF: ['glTF\x02', '{"asset":{"version":"2.0"},"meshes":[]}', '\ufeff\n{\n "scene": 0,\n "asset" : { } }'],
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

test('ordinary files pass', () => {
  for (const [name, bytes] of Object.entries({
    'a.png': '\x89PNG\r\n', 'a.json': '{"name":"asset"}', 'a.md': '# v 1 2 3\ntext\n', 'a.rs': 'v\n',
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
