// Reads a skinned GLB and renders posed parts of it into small G-buffers.
// Plain Node, no packages.
import { readPng } from './png.mjs';

// ---- vectors, quaternions (x, y, z, w) and 3x4 matrices ----
export const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a, k) => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const len = a => Math.hypot(...a);
export const unit = a => mul(a, 1 / Math.max(1e-9, len(a)));
export const qmul = (a, b) => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
  a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
  a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
export const qinv = q => [-q[0], -q[1], -q[2], q[3]];
export const qrot = (q, v) => { const t = mul(cross(q, v), 2); return add(add(v, mul(t, q[3])), cross(q, t)); };
export const turn = (axis, a) => [...mul(unit(axis), Math.sin(a / 2)), Math.cos(a / 2)];
const qunit = q => { const l = Math.hypot(...q); return q.map(v => v / l); };
const between = (a, b) => { const c = cross(a, b), d = dot(a, b); return d < -0.9999 ? turn([1, 0, 0], Math.PI) : qunit([...c, 1 + d]); };
const slerp = (a, b, t) => { // short steps, so a normalised blend is exact enough
  const s = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0 ? -1 : 1;
  return qunit(a.map((v, i) => v * (1 - t) + b[i] * s * t)); };

// ---- GLB ----
/// `b` holds the bytes of the file.
export function load(b) {
  const n = b.readUInt32LE(12), j = JSON.parse(b.subarray(20, 20 + n)), bin = b.subarray(28 + n);
  const get = i => {
    const a = j.accessors[i], v = j.bufferViews[a.bufferView], k = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }[a.type];
    const [T, s] = { 5121: [Uint8Array, 1], 5123: [Uint16Array, 2], 5125: [Uint32Array, 4], 5126: [Float32Array, 4] }[a.componentType];
    const from = (v.byteOffset ?? 0) + (a.byteOffset ?? 0), step = v.byteStride ?? k * s, out = new T(a.count * k);
    for (let e = 0; e < a.count; e++) new Uint8Array(out.buffer, e * k * s, k * s).set(bin.subarray(from + e * step, from + e * step + k * s));
    return out;
  };
  const parent = j.nodes.map(() => -1);
  j.nodes.forEach((o, i) => o.children?.forEach(c => { parent[c] = i; }));
  const order = []; const visit = i => { order.push(i); j.nodes[i].children?.forEach(visit); };
  j.scenes[0].nodes.forEach(visit);
  const name = {}; j.nodes.forEach((o, i) => { name[o.name.replace('mixamorig:', '')] = i; });
  const rest = j.nodes.map(o => ({ t: o.translation ?? [0, 0, 0], q: o.rotation ?? [0, 0, 0, 1] }));
  const anim = j.animations?.[0], tracks = (anim?.channels ?? []).filter(c => c.target.path !== 'scale').map(c => ({
    node: c.target.node, path: c.target.path, time: get(anim.samplers[c.sampler].input), value: get(anim.samplers[c.sampler].output) }));
  return { j, get, parent, order, name, rest, tracks, length: Math.max(0, ...tracks.map(t => t.time.at(-1))), bin };
}
export function mesh(g) {
  const p = g.j.meshes[0].primitives[0], a = p.attributes, img = g.j.bufferViews[g.j.images[0].bufferView];
  return { pos: g.get(a.POSITION), nor: g.get(a.NORMAL), uv: g.get(a.TEXCOORD_0), joints: g.get(a.JOINTS_0), weights: g.get(a.WEIGHTS_0),
    index: g.get(p.indices), skin: g.j.skins[0].joints, inverse: g.get(g.j.skins[0].inverseBindMatrices),
    image: readPng(g.bin.subarray(img.byteOffset ?? 0, (img.byteOffset ?? 0) + img.byteLength)) };
}

// ---- pose ----
export class Pose {
  constructor(g, time) {
    this.g = g; this.local = g.rest.map(o => ({ t: [...o.t], q: [...o.q] })); this.scale = {};
    if (time !== undefined) for (const k of g.tracks) {
      let i = 0; while (i < k.time.length - 2 && k.time[i + 1] <= time) i++;
      const f = Math.min(1, Math.max(0, (time - k.time[i]) / (k.time[i + 1] - k.time[i])));
      const c = k.path === 'rotation' ? 4 : 3, at = e => [...k.value.subarray(e * c, e * c + c)];
      if (c === 4) this.local[k.node].q = slerp(at(i), at(i + 1), f);
      else this.local[k.node].t = at(i).map((v, e) => v * (1 - f) + at(i + 1)[e] * f);
    }
    this.solve();
  }
  solve() {
    this.world = [];
    for (const i of this.g.order) {
      const p = this.world[this.g.parent[i]], l = this.local[i];
      this.world[i] = p ? { t: add(p.t, qrot(p.q, l.t)), q: qmul(p.q, l.q) } : { t: l.t, q: l.q };
    }
    return this;
  }
  at(bone) { return this.world[this.g.name[bone]].t; }
  /// Turn a bone in model space: x points to the left hand, y up, z ahead.
  turn(bone, axis, degrees) {
    const i = this.g.name[bone], p = this.world[this.g.parent[i]].q, r = turn(axis, degrees * Math.PI / 180);
    this.local[i].q = qmul(qmul(qmul(qinv(p), r), p), this.local[i].q);
    return this.solve();
  }
  /// Point a bone at a model-space direction, with the least twist.
  point(bone, child, dir) {
    const i = this.g.name[bone], now = unit(sub(this.at(child), this.at(bone))), r = between(now, unit(dir));
    const p = this.world[this.g.parent[i]].q;
    this.local[i].q = qmul(qmul(qmul(qinv(p), r), p), this.local[i].q);
    return this.solve();
  }
  /// Two-bone reach. `pole` is the side the middle joint goes to.
  reach(a, b, c, target, pole) {
    const from = this.at(a), l1 = len(sub(this.at(b), from)), l2 = len(sub(this.at(c), this.at(b)));
    const to = sub(target, from), d = Math.min(len(to), (l1 + l2) * 0.999), u = unit(to);
    const x = (l1 * l1 - l2 * l2 + d * d) / (2 * d), y = Math.sqrt(Math.max(0, l1 * l1 - x * x));
    const side = unit(sub(pole, mul(u, dot(pole, u))));
    this.point(a, b, add(mul(u, x), mul(side, y)));
    return this.point(b, c, sub(add(from, mul(u, d)), this.at(b)));
  }
  copy() { const p = new Pose(this.g); p.local = this.local.map(o => ({ t: [...o.t], q: [...o.q] })); p.scale = { ...this.scale }; return p.solve(); }
  /// Skinned positions and normals.
  skin(m) {
    const J = m.skin.map((n, k) => { const w = this.world[n], s = this.scale[this.g.j.nodes[n].name.replace('mixamorig:', '')] ?? 1;
      const I = m.inverse.subarray(k * 16, k * 16 + 16), r = [0, 1, 2, 3].map(c => qrot(w.q, [I[c * 4] * s, I[c * 4 + 1] * s, I[c * 4 + 2] * s]));
      r[3] = add(r[3], w.t); return r.flat(); });
    const n = m.pos.length / 3, P = new Float32Array(n * 3), N = new Float32Array(n * 3);
    for (let v = 0; v < n; v++) {
      const x = m.pos[v * 3], y = m.pos[v * 3 + 1], z = m.pos[v * 3 + 2], a = m.nor[v * 3], b = m.nor[v * 3 + 1], c = m.nor[v * 3 + 2];
      for (let k = 0; k < 4; k++) { const w = m.weights[v * 4 + k]; if (!w) continue; const M = J[m.joints[v * 4 + k]];
        for (let e = 0; e < 3; e++) { P[v * 3 + e] += w * (M[e] * x + M[3 + e] * y + M[6 + e] * z + M[9 + e]); N[v * 3 + e] += w * (M[e] * a + M[3 + e] * b + M[6 + e] * c); } }
    }
    return { P, N };
  }
}

// ---- raster ----
/// Samples: depth towards the viewer, part, material, tone, colour, normal.
export class Buffer3 {
  constructor(size) { const n = size * size; this.size = size; this.depth = new Float32Array(n).fill(-1e9); this.part = new Uint8Array(n);
    this.mat = new Uint8Array(n); this.rgb = new Uint8Array(n * 3); this.nor = new Float32Array(n * 3);
    this.box = [size, size, -1, -1]; } // samples outside it are empty
  copy() { const b = Object.assign(Object.create(Buffer3.prototype), this); for (const k of ['depth', 'part', 'mat', 'rgb', 'nor']) b[k] = this[k].slice(); b.box = [...this.box]; return b; }
  /// `at` gives screen x, screen y and depth of a corner, `paint(u, v)` the material and colour.
  triangle(p, n, uv, part, paint) {
    const S = this.size, [a, b, c] = p, area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (Math.abs(area) < 1e-9) return;
    const x0 = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))), x1 = Math.min(S - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
    const y0 = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))), y1 = Math.min(S - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
    const B = this.box;
    B[0] = Math.min(B[0], x0); B[1] = Math.min(B[1], y0); B[2] = Math.max(B[2], x1); B[3] = Math.max(B[3], y1);
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const X = x + 0.5, Y = y + 0.5;
      const w0 = ((b[0] - X) * (c[1] - Y) - (b[1] - Y) * (c[0] - X)) / area, w1 = ((c[0] - X) * (a[1] - Y) - (c[1] - Y) * (a[0] - X)) / area, w2 = 1 - w0 - w1;
      if (w0 < 0 || w1 < 0 || w2 < 0) continue;
      const d = a[2] * w0 + b[2] * w1 + c[2] * w2, i = y * S + x;
      if (d <= this.depth[i]) continue;
      const m = paint(uv ? uv[0][0] * w0 + uv[1][0] * w1 + uv[2][0] * w2 : 0, uv ? uv[0][1] * w0 + uv[1][1] * w1 + uv[2][1] * w2 : 0);
      this.depth[i] = d; this.part[i] = part; this.mat[i] = m[0]; this.rgb.set(m[1], i * 3);
      for (let e = 0; e < 3; e++) this.nor[i * 3 + e] = n[0][e] * w0 + n[1][e] * w1 + n[2][e] * w2;
    }
  }
}
