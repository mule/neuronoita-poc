// The runner: its mesh split into parts and materials, and how a pose of it
// becomes a sprite. No light is painted in, because the game lights the figure.
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { add, sub, mul, unit, cross, qrot, load, mesh, Pose, Buffer3 } from './model.mjs';
import { MATS, TONES } from './gear.mjs';

const YAW = 24;          // degrees the body is turned towards the viewer
export const HEAD_YAW = 26; // and the head on top of that, so the visor shows
const UNIT = 54;         // sprite pixels per model unit, about 50 for the whole body
const TILE = 160, SS = 5; // pixels around a figure while it is drawn, and samples across each
const OX = TILE / 2, OY = TILE * 0.7;
const M = Object.fromEntries(MATS.map((n, i) => [n, i]));
export const PART = { body: 1, pack: 2, near: 3, far: 4, farleg: 5, item: 6 };

export const rad = d => d * Math.PI / 180;
export const ca = Math.cos(rad(YAW)), sa = Math.sin(rad(YAW));
export const RIGHT = [sa, 0, ca], UP = [0, 1, 0], NEAR = [-ca, 0, sa];
/// The axis that leans a body forwards on the screen.
export const LEAN = [ca, 0, -sa];
/// Right, down and depth on the screen, seen from `at`.
export const view = (v, at) => { const p = sub(v, at); return [p[2] * ca + p[0] * sa, -p[1], p[2] * sa - p[0] * ca]; };
export const screen = (f, u, n = 0) => add(add(mul(RIGHT, f), mul(UP, u)), mul(NEAR, n));
/// Turn a point on the screen forwards around the hips, for somersaults.
const spin = (q, pose, c = pose.pivot ?? [0, 0]) => {
  const a = rad(pose.roll ?? 0), x = q[0] - c[0], y = q[1] - c[1];
  return [c[0] + x * Math.cos(a) - y * Math.sin(a), c[1] + x * Math.sin(a) + y * Math.cos(a), q[2]];
};
/// Head, hands and feet are a little large, so they read at this size.
export function shape(p) {
  p.scale = { Head: 1.16, LeftFoot: 1.12, RightFoot: 1.12, LeftToeBase: 1.12, RightToeBase: 1.12, RightHand: 1.2, LeftHand: 1.2 };
  return p;
}

/// Names and checksums in `assets/models.lock`.
export const readLock = text => new Map(text.split(/\r?\n/).filter(l => l && l[0] !== '#').map(l => l.split(/\s+/)).map(([sha, name, licence]) => [name, { sha, licence }]));

export class Figure {
  constructor(folder, lock) {
    Object.assign(this, { folder, lock, used: new Map(), files: {} });
    this.base = this.file('runner/character');
    this.mesh = mesh(this.base);
    this.split();
    this.paint();
  }
  /// A source file, only if it is the one the lock names.
  file(name) {
    return this.files[name] ??= (() => {
      const full = `${name}.glb`, bytes = fs.readFileSync(path.join(this.folder, full)), sha = createHash('sha256').update(bytes).digest('hex');
      if (!this.lock.has(full)) throw Error(`${full} is not in assets/models.lock`);
      if (this.lock.get(full).sha !== sha) throw Error(`${full} is not the file that assets/models.lock names`);
      this.used.set(full, sha);
      return load(bytes);
    })();
  }

  /// Which part of the body each triangle belongs to.
  split() {
    const { mesh: body, base } = this, count = body.pos.length / 3;
    const part = this.part = new Uint8Array(body.index.length / 3);
    this.canister = [new Set(), new Set()];
    const seen = {}, link = [];
    for (let v = 0; v < count; v++) link[v] = seen[[0, 1, 2].map(e => Math.round(body.pos[v * 3 + e] * 1e5)).join()] ??= v;
    const root = v => { while (link[v] !== v) v = link[v] = link[link[v]]; return v; };
    for (let t = 0; t < body.index.length; t += 3) for (const e of [1, 2]) link[root(body.index[t + e])] = root(body.index[t]);
    const back = {};
    for (let v = 0; v < count; v++) { const r = root(v); back[r] = Math.max(back[r] ?? -9, body.pos[v * 3 + 2]); }
    const bone = v => {
      const s = {};
      for (let k = 0; k < 4; k++) {
        const n = base.j.nodes[body.skin[body.joints[v * 4 + k]]].name.slice(10);
        const g = /^Right(Arm|ForeArm|Hand)/.test(n) ? 'near' : /^Left(Arm|ForeArm|Hand)/.test(n) ? 'far' : /^Left(UpLeg|Leg|Foot|Toe)/.test(n) ? 'farleg' : /^Right(UpLeg|Leg|Foot|Toe)/.test(n) ? 'leg' : 'body';
        s[g] = (s[g] ?? 0) + body.weights[v * 4 + k];
      }
      return s;
    };
    for (let t = 0; t < part.length; t++) {
      const q = [0, 1, 2].map(e => body.index[t * 3 + e]);
      // The jetpack is the only loose piece wholly behind the back.
      if (back[root(q[0])] < -0.02) { part[t] = PART.pack; q.forEach(v => this.canister[body.pos[v * 3] < 0 ? 0 : 1].add(v)); continue; }
      const s = {};
      for (const v of q) for (const [k, w] of Object.entries(bone(v))) s[k] = (s[k] ?? 0) + w / 3;
      part[t] = s.near > 0.5 ? PART.near : s.far > 0.5 ? PART.far : s.farleg > 0.5 ? PART.farleg : PART.body;
    }
    // Slim limbs vanish at this size, so they are padded outwards a little.
    const padding = this.padding = new Float32Array(count);
    for (let t = 0; t < part.length; t++) for (const e of [0, 1, 2]) {
      const v = body.index[t * 3 + e], y = body.pos[v * 3 + 1];
      if (part[t] === PART.near || part[t] === PART.far) padding[v] = 0.007;
      else if (part[t] !== PART.pack && y < 0.56) padding[v] = Math.min(0.011, (0.56 - y) * 0.15);
    }
    // Legs and jetpack have their own dark material.
    this.dark = Uint8Array.from(part, (p, t) => {
      const y = [0, 1, 2].reduce((s, e) => s + body.pos[body.index[t * 3 + e] * 3 + 1] / 3, 0);
      return p === PART.farleg || p === PART.body && y < 0.62 && y > 0.1 ? M.pants : p === PART.pack ? M.metal : M.dark;
    });
  }
  /// The material of each texel, from its colour.
  paint() {
    const im = this.mesh.image;
    this.texel = new Uint8Array(im.w * im.h);
    for (let i = 0; i < this.texel.length; i++) {
      const [r, g, b] = im.px.subarray(i * im.c, i * im.c + 3), hi = Math.max(r, g, b), lo = Math.min(r, g, b), sat = (hi - lo) / Math.max(1, hi);
      this.texel[i] = b > r + 50 && g > r + 40 && hi > 110 ? M.glow : r > b + 28 && sat > 0.24 && hi > 70 ? M.skin : hi > 125 ? M.cloth : M.dark;
    }
  }

  skin(pose) { return pose.cache ??= pose.skin(this.mesh); }
  /// The height of the lowest point of a pose.
  lowest(pose) {
    const s = this.skin(pose);
    let y = 9;
    for (let v = 0; v < this.padding.length; v++) y = Math.min(y, s.P[v * 3 + 1] + unit(s.N.subarray(v * 3, v * 3 + 3))[1] * this.padding[v]);
    return y;
  }
  /// Both nozzles of the jetpack, and a point 0.1 down the flame of the first.
  nozzles(pose) {
    const s = this.skin(pose), w = pose.world[pose.g.name.Spine2], inv = [-w.q[0], -w.q[1], -w.q[2], w.q[3]];
    const end = side => {
      const v = [...this.canister[side]].map(v => [...s.P.subarray(v * 3, v * 3 + 3)]).map(v => [v, qrot(inv, sub(v, w.t))[1]]).sort((a, b) => a[1] - b[1]).slice(0, 20);
      return mul(v.reduce((a, b) => add(a, b[0]), [0, 0, 0]), 1 / 20);
    };
    const ends = [end(0), end(1)];
    return [...ends, sub(ends[0], qrot(w.q, [0, 0.1, 0]))];
  }

  /// Rasterise the wanted parts of a pose around `at`.
  draw(pose, at, parts) {
    const { mesh: body, part, padding, dark, texel } = this, im = body.image, s = this.skin(pose), b = new Buffer3(TILE * SS);
    b.place = this.placer(pose, at);
    b.pose = pose;
    const P = [], N = [];
    for (let v = 0; v < padding.length; v++) {
      const n = s.N.subarray(v * 3, v * 3 + 3);
      P[v] = b.place(add(s.P.subarray(v * 3, v * 3 + 3), mul(unit(n), padding[v])));
      N[v] = spin(view(n, [0, 0, 0]), pose, [0, 0]);
    }
    for (let t = 0; t < part.length; t++) if (parts.includes(part[t])) {
      const q = [0, 1, 2].map(e => body.index[t * 3 + e]);
      b.triangle(q.map(v => P[v]), q.map(v => N[v]), q.map(v => [body.uv[v * 2], body.uv[v * 2 + 1]]), part[t], (u, v) => {
        const i = Math.min(im.h - 1, v * im.h | 0) * im.w + Math.min(im.w - 1, u * im.w | 0);
        return [texel[i] === M.dark ? dark[t] : texel[i], im.px.subarray(i * im.c, i * im.c + 3)];
      });
    }
    return b;
  }
  placer(pose, at) {
    const k = UNIT * SS;
    return v => { const q = spin(view(v, at), pose); return [q[0] * k + OX * SS, q[1] * k + OY * SS, q[2]]; };
  }
}

/// A copy of the samples with a weapon in it: boxes along f (aim), u (up) and
/// n (viewer) from the grip `at`.
export function arm(b, item, { at, f, u, n }) {
  const out = b.copy(), { place, pose } = b;
  for (const s of item.boxes) {
    const p = (a, b, c) => add(at, add(add(mul(f, a), mul(u, b)), mul(n, c))), mid = (s.u0 + s.u1) / 2;
    const end = [[s.u0, s.u1], [mid + (s.u0 - mid) * s.tip, mid + (s.u1 - mid) * s.tip]];
    const c = [0, 1].map(e => [0, 1].map(v => [-1, 1].map(w => p(e ? s.f1 : s.f0, end[e][v], w * s.n))));
    const face = (q, dir) => {
      const nn = spin(view(dir, [0, 0, 0]), pose, [0, 0]), t = q.map(v => place(v)), tone = [s.tone * 255, 0, 0];
      for (const k of [[0, 1, 2], [0, 2, 3]]) out.triangle(k.map(i => t[i]), [nn, nn, nn], null, PART.item, () => [s.mat, tone]);
    };
    for (const w of [0, 1]) face([c[0][0][w], c[1][0][w], c[1][1][w], c[0][1][w]], mul(n, w ? 1 : -1));
    for (const v of [0, 1]) face([c[0][v][0], c[1][v][0], c[1][v][1], c[0][v][1]], mul(u, v ? 1 : -1));
    for (const e of [0, 1]) face([c[e][0][0], c[e][1][0], c[e][1][1], c[e][0][1]], mul(f, e ? 1 : -1));
  }
  return out;
}
/// A weapon held as the hand is, with its top on the thumb's side. `blade` is
/// the grip for a blade, which leaves the fist on that side. No barrel goes into
/// the `floor`.
export function grip(pose, blade, item, floor) {
  if (item.blade) return blade;
  const hand = pose.at('RightHand');
  let f = unit(sub(pose.at('RightHandMiddle4'), hand));
  const least = (floor + 0.03 - hand[1]) / (item.tip[0] + 0.045);
  if (f[1] < least && least < 1) { const k = Math.sqrt(1 - least * least) / (Math.hypot(f[0], f[2]) || 1); f = [f[0] * k, least, f[2] * k]; }
  const d = blade.f[0] * f[0] + blade.f[1] * f[1] + blade.f[2] * f[2];
  const u = unit(sub(blade.f, mul(f, d)));
  return { at: add(hand, mul(f, 0.045)), f, u, n: unit(cross(f, u)) };
}

// How bright the texture is for each material, so that tones are comparable.
const REF = [232, 58, 46, 180, 230, 58, 230, 230];
/// Small bright details must survive.
const KEEP = [1, 1, 1, 1.3, 1.9, 1, 1.9, 1];
const around = [1, -1, TILE, -TILE, TILE + 1, TILE - 1, 1 - TILE, -TILE - 1];

/// Sprites on their way into one picture.
export class Sheet {
  constructor() { this.list = []; this.text = []; }
  /// Reduce samples of the chosen parts to sprite pixels and keep the trimmed result.
  take(key, b, parts) {
    const wanted = Array.from({ length: 7 }, (_, p) => parts.includes(p));
    const T = TILE, idx = new Int16Array(T * T).fill(-1), dep = new Float32Array(T * T).fill(-9), nor = new Float32Array(T * T * 2);
    const [bx, by, cx, cy] = b.box.map(v => v / SS | 0);
    for (let y = by; y <= cy; y++) for (let x = bx; x <= cx; x++) {
      let n = 0, d = 0, nx = 0, ny = 0, far = 0;
      const count = new Float32Array(8), tone = new Float32Array(8);
      for (let j = 0; j < SS; j++) for (let i = 0; i < SS; i++) {
        const q = (y * SS + j) * b.size + x * SS + i, p = b.part[q];
        if (!p || !wanted[p]) continue;
        const m = b.mat[q], N = b.nor.subarray(q * 3, q * 3 + 3), l = Math.max(1e-6, Math.hypot(...N)), c = b.rgb.subarray(q * 3, q * 3 + 3);
        n++; d += b.depth[q]; nx += N[0] / l; ny += N[1] / l; far += p === PART.farleg || p === PART.far ? 1 : 0;
        count[m]++; tone[m] += (p === PART.item ? c[0] / 255 : (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / REF[m]) * 0.8;
      }
      if (n < SS * SS * 0.46) continue;
      const i = y * T + x;
      dep[i] = d / n; nor[i * 2] = nx / n; nor[i * 2 + 1] = ny / n;
      let m = 0;
      const kept = Float32Array.from(count, (c, k) => c * KEEP[k]);
      for (let k = 1; k < 8; k++) if (kept[k] > kept[m]) m = k;
      idx[i] = m * TONES + Math.min(4, Math.max(0, Math.floor(tone[m] / (kept[m] / KEEP[m]) * 4.6 - 0.15 - (far > n / 2 ? 1 : 0))));
    }
    // A darker line where one limb passes in front of another.
    const cut = idx.slice();
    for (let y = 1; y < T - 1; y++) for (let x = 1; x < T - 1; x++) {
      const i = y * T + x, m = idx[i] / TONES | 0;
      if (idx[i] < 0 || m === M.glow) continue;
      const near = Math.max(...[1, -1, T, -T].map(o => idx[i + o] < 0 ? -9 : dep[i + o]));
      if (near > dep[i] + 0.045) cut[i] = Math.max(m * TONES, idx[i] - 2);
    }
    // Lone pixels read as noise at this size.
    for (let y = 1; y < T - 1; y++) for (let x = 1; x < T - 1; x++) {
      const i = y * T + x, m = cut[i] / TONES | 0;
      idx[i] = cut[i];
      if (cut[i] < 0) continue;
      const next = around.map(o => cut[i + o]);
      if (m !== M.glow && m !== M.coil && !next.includes(cut[i])) {
        const f = {};
        let best = cut[i], most = 2;
        for (const a of next) if (a >= 0 && (f[a] = (f[a] ?? 0) + 1) > most) { most = f[a]; best = a; }
        idx[i] = best;
      }
      if (next.filter(a => a >= 0).length < 2) idx[i] = -1;
    }
    let x0 = T, y0 = T, x1 = -1, y1 = -1;
    for (let y = 0; y < T; y++) for (let x = 0; x < T; x++) if (idx[y * T + x] >= 0) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
    if (x1 < 0) x0 = y0 = x1 = y1 = 0; // wholly hidden: one clear pixel
    if (x0 === 0 && x1 > 0 || y0 === 0 && y1 > 0 || x1 === T - 1 || y1 === T - 1) throw Error(`${key} does not fit its tile`);
    const w = x1 - x0 + 1, h = y1 - y0 + 1, px = new Uint8Array(w * h * 4), e = v => Math.max(0, Math.min(255, Math.round((v * 0.42 + 0.5) * 255)));
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const i = (y + y0) * T + x + x0;
      if (idx[i] >= 0) px.set([idx[i], e(nor[i * 2]), e(nor[i * 2 + 1]), 255], (y * w + x) * 4);
    }
    this.list.push({ key, w, h, px, ox: x0 - OX, oy: y0 - OY });
  }
  /// Points in sprite pixels from the feet.
  note(kind, key, at, points, pose = {}) {
    this.text.push(`${kind} ${key} ${points.map(p => spin(view(p, at), pose).slice(0, 2).map(v => (v * UNIT).toFixed(1)).join(' ')).join(' ')}`);
  }
  /// The picture and its list of places.
  pack() {
    const W = 1024;
    let x = 0, y = 0, row = 0;
    for (const s of [...this.list].sort((p, q) => q.h - p.h)) {
      if (x + s.w > W) { x = 0; y += row; row = 0; }
      s.x = x; s.y = y; x += s.w; row = Math.max(row, s.h);
    }
    const H = y + row, px = new Uint8Array(W * H * 4);
    for (const s of this.list) for (let r = 0; r < s.h; r++) px.set(s.px.subarray(r * s.w * 4, (r + 1) * s.w * 4), ((s.y + r) * W + s.x) * 4);
    return { w: W, h: H, px, text: [...this.list.map(s => `s ${s.key} ${s.x} ${s.y} ${s.w} ${s.h} ${s.ox} ${s.oy}`), ...this.text].join('\n') + '\n' };
  }
}
