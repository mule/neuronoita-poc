// Poses the runner for every frame of a move and takes its sprites.
import { add, sub, mul, dot, cross, len, unit, qmul, qrot, qinv, Pose } from './model.mjs';
import { ANGLES, BASIC, CLIPS, LEGS, REST, held, parts, tilts, times } from './moves.mjs';
import { KEYS, key, lerp } from './poses.mjs';
import { HEAD_YAW, LEAN, NEAR, PART, RIGHT, UP, Sheet, arm, ca, grip, rad, sa, screen, shape, view } from './figure.mjs';

const SPINE = [['Spine', 0.3], ['Spine1', 0.3], ['Spine2', 0.4]];
const LOWER = [PART.body, PART.farleg], WHOLE = [...LOWER, PART.near, PART.far];
/// How far the crouch walk of the clip is lowered, to fit the seven cells of the rules.
const CROUCH = 0.27;

/// Angles in degrees towards the viewer from straight ahead.
const heading = v => Math.atan2(dot(v, NEAR), dot(v, RIGHT)) * 180 / Math.PI;
const chest = p => unit(cross(sub(p.at('LeftArm'), p.at('RightArm')), UP));
const squeeze = (a, lo, hi) => { const mid = (lo + hi) / 2, half = (hi - lo) / 2; return mid + half * Math.tanh((a - mid) / half); };
const upright = p => dot(unit(sub(p.at('Neck'), p.at('Hips'))), UP);

export class Poser {
  constructor(figure, items) {
    this.figure = figure;
    this.items = items;
    const stand = this.stand = shape(new Pose(figure.file('clips/0-idle'), 0.1));
    stand.turn('Head', [0, 1, 0], -HEAD_YAW);
    this.ground = figure.lowest(stand);
    this.root = stand.at('Hips');
    this.feet = Object.fromEntries(['Right', 'Left'].map(s => [s, stand.at(s + 'Foot')]));
    this.at = [this.root[0], this.ground, this.root[2]];
    const base = figure.base, rest = new Pose(base);
    this.face = qinv(rest.world[base.name.Head].q);
    const back = v => qrot(qinv(rest.world[base.name.RightHand].q), v);
    // The grip points where the thumb points in the rest pose.
    this.palm = { f: back(unit([-0.45, 0, 1])), u: back(unit([1, 0, 0.45])), palm: back([-1, 0, 0]) };
  }

  bake(name) {
    const sheet = new Sheet();
    if (name === 'aim') this.aim(sheet);
    else if (BASIC[name]) this.basic(name, sheet);
    else if (LEGS[name]) this.legs(name, sheet);
    else this.whole(name, sheet);
    if (name !== 'aim') sheet.text.push(`n ${name} ${parts(name).join(' ')} ${tilts(name).length}`);
    return sheet;
  }

  /// The joints every frame has: near and far shoulder, both nozzles, a point down
  /// the flame, the grip, the blade's tip, head and toe.
  joints(sheet, id, at, p, item, toe) {
    const hand = p.at('RightHand'), blade = this.items.find(i => i.name === 'blade');
    sheet.note('at', id, at, [p.at('RightArm'), p.at('LeftArm'), ...this.figure.nozzles(p), item?.at ?? hand,
      item ? add(item.at, mul(item.f, blade.tip[0])) : hand, p.at('Head'), p.at(toe)], p);
  }
  /// Body and jetpack without arms, and the arm that hangs free.
  bodies(sheet, name, f, i, p, at, toe) {
    const id = `${name}/${f}/${i}`, { figure } = this;
    sheet.take(`body/${id}`, figure.draw(p, at, LOWER), LOWER);
    sheet.take(`pack/${id}`, figure.draw(p, at, [...LOWER, PART.pack]), [PART.pack]);
    if (i === 2) sheet.take(`off/${name}/${f}`, figure.draw(p, p.at('LeftArm'), [PART.far]), [PART.far]);
    this.joints(sheet, id, at, p, undefined, toe);
  }

  // ---- moves without arms ----
  basic(name, sheet) {
    const move = BASIC[name], clip = this.figure.file(move.file), { figure } = this;
    const plain = move.times.map(time => {
      const p = shape(new Pose(clip, time));
      if (move.up !== undefined) {
        p.turn('Hips', [1, 0, 0], -move.up);
        if (move.legs) for (const [s, a] of [['Left', 14], ['Right', -4]]) { p.turn(s + 'UpLeg', [1, 0, 0], a); p.turn(s + 'Leg', [1, 0, 0], a > 0 ? 16 : -6); }
        p.turn('Head', [1, 0, 0], -(90 - move.up) * 0.6);
      }
      return p.turn('Head', [0, 1, 0], -HEAD_YAW);
    });
    const low = Math.min(...plain.map(p => figure.lowest(p)));
    plain.forEach((neutral, f) => {
      const h = neutral.at('Hips'), at = [h[0], move.ground === 'frame' ? figure.lowest(neutral) : move.ground ? low : h[1] - move.hips, h[2]];
      tilts(name).forEach((pitch, i) => {
        const p = neutral.copy(); // the upper body follows the aim
        for (const [b, k] of [['Spine', 0.10], ['Spine1', 0.12], ['Spine2', 0.12], ['Head', 0.34]]) p.turn(b, LEAN, -pitch * k);
        this.bodies(sheet, name, f, i, p, at, 'RightToeBase');
      });
    });
  }
  /// Stance and crouch, and the way into them.
  legs(name, sheet) {
    const move = LEGS[name], face = { face: [0, 55] };
    const rest = () => this.settle(this.sample(REST, face)), crouch = time => this.lower(this.settle(this.sample([LEGS.crouch.clip, time], face)), CROUCH);
    move.times.forEach((time, f) => {
      const one = name === 'ready' ? this.settle(mix(this.stand.copy(), rest(), time)) : name === 'duck' ? this.settle(mix(rest(), crouch(0), time))
        : name === 'crouch' ? crouch(time) : this.settle(this.sample([move.clip, time], face));
      tilts(name).forEach((pitch, i) => {
        const p = one.copy();
        for (const [b, part] of SPINE) p.turn(b, LEAN, -pitch * 0.3 * part);
        this.look(p, 1, true);
        p.turn('Head', LEAN, -pitch * 0.4);
        this.bodies(sheet, name, f, i, p, this.at, 'LeftToeBase');
      });
    });
  }
  /// The aiming arm is drawn once per angle and joined at the shoulder.
  aim(sheet) {
    const { figure } = this;
    ANGLES.forEach((deg, i) => {
      const c = Math.cos(rad(deg)), s = Math.sin(rad(deg)), dir = screen(c, s), up = screen(-s, c), p = this.stand.copy(), at = p.at('RightArm');
      p.reach('RightArm', 'RightForeArm', 'RightHand', add(add(at, mul(dir, 0.205)), mul(NEAR, 0.03)), screen(-0.5 * c - 0.2, -1, 0.35));
      p.point('RightHand', 'RightHandMiddle4', dir);
      const hand = add(p.at('RightHand'), mul(dir, 0.045)), near = figure.draw(p, at, [PART.near]), blade = [Math.cos(rad(deg + 48)), Math.sin(rad(deg + 48))];
      sheet.take(`arm/aim/${i}`, near, [PART.near]);
      for (const item of this.items) {
        const [f, u] = item.blade ? [screen(...blade), screen(-blade[1], blade[0])] : [dir, up];
        sheet.take(`${item.name}/aim/${i}`, arm(near, item, { at: hand, f, u, n: NEAR }), [PART.item]);
        sheet.note('tip', `${item.name}/aim/${i}`, at, [add(hand, add(mul(f, item.tip[0]), mul(u, item.tip[1])))]);
      }
      const both = p.copy(); // the other hand on a long gun
      both.reach('LeftArm', 'LeftForeArm', 'LeftHand', add(hand, add(mul(dir, 0.16), mul(up, -0.02))), screen(0, -1, -0.3));
      both.point('LeftHand', 'LeftHandMiddle4', dir);
      sheet.take(`brace/aim/${i}`, figure.draw(both, at, [PART.far]), [PART.far]);
    });
  }

  // ---- whole bodies ----
  whole(name, sheet) {
    const hold = held(name, this.items.map(i => i.name)), { figure } = this;
    times(name).forEach((time, f) => tilts(name).forEach((pitch, i) => {
      const { p, item } = this.frame(name, time, pitch), id = `${name}/${f}/${i}`;
      // A crouch made by hand stands on whatever is lowest.
      const at = KEYS[name]?.low ? [this.root[0], figure.lowest(p), this.root[2]] : this.at, body = figure.draw(p, at, WHOLE);
      sheet.take(`body/${id}`, body, WHOLE);
      sheet.take(`pack/${id}`, figure.draw(p, at, [...WHOLE, PART.pack]), [PART.pack]);
      for (const w of this.items) if (hold.includes(w.name)) sheet.take(`${w.name}/${id}`, arm(body, w, grip(p, item, w, at[1])), [PART.item]);
      this.joints(sheet, id, at, p, item, CLIPS[name].toe ?? 'LeftToeBase');
    }));
  }
  /// A pose made of key frames only. The aim leans a strike a little, and turns
  /// a flight all the way.
  posed(o, pitch = 0, { rolls, low } = {}) {
    if (rolls) { o = { ...o, roll: [o.roll[0] - pitch * Math.min(1, o.roll[0] / 86)] }; pitch = 0; }
    const p = this.stand.copy(), { root } = this;
    move(p, screen(...o.hip));
    const tilt = o.lean - pitch * 0.35;
    for (const [b, part] of [['Hips', 0.35], ['Spine', 0.2], ['Spine1', 0.2], ['Spine2', 0.25]]) p.turn(b, LEAN, tilt * part);
    p.turn('Head', LEAN, -tilt * (low ? 0.75 : 0.6) - o.head[0] - pitch * 0.4);
    for (const [s, foot] of [['Right', o.near], ['Left', o.far]]) {
      const rest = this.feet[s], n = -rest[0] * ca + rest[2] * sa, at = add([root[0], rest[1], root[2]], screen(foot[0], foot[1], n * 0.7));
      p.reach(s + 'UpLeg', s + 'Leg', s + 'Foot', at, screen(1, low ? 0.35 : 0.25, s === 'Right' ? 0.25 : -0.1));
      p.point(s + 'Foot', s + 'ToeBase', screen(Math.cos(rad(foot[2])), Math.sin(rad(foot[2])) - 0.42, s === 'Right' ? 0.2 : 0));
    }
    const c = Math.cos(rad(pitch)), s = Math.sin(rad(pitch)), [f, u, n] = o.hand;
    const item = swing(p, [f * c - u * s, f * s + u * c, n].reduce((v, x, i) => add(v, mul([RIGHT, UP, NEAR][i], x)), [0, 0, 0]), o.blade[0] + pitch * Math.cos(rad(o.flat[0])), rad(o.flat[0]));
    p.reach('LeftArm', 'LeftForeArm', 'LeftHand', add(p.at('LeftArm'), screen(...o.off)), screen(-0.6, -1, -0.3));
    p.roll = o.roll[0]; p.pivot = view(p.at('Hips'), this.at);
    return { p, item };
  }
  /// A clip at a time, standing in place and never with its back to the viewer.
  sample([name, time], o) {
    const p = shape(new Pose(this.figure.file(`clips/${name}`), time)), i = p.g.name.Hips, up = upright(p);
    // Lying and rolling bodies are seen from the side as they are.
    if (!o.spin) {
      const a = heading(chest(p)), [lo, hi] = o.face ?? [-12, 62], part = Math.min(1, Math.max(0, (up - 0.35) / 0.4)), deg = (a - squeeze(a, lo, hi)) * part * -this.sign;
      if (part && Math.abs(deg) > 0.1) p.turn('Hips', UP, deg);
    }
    p.local[i].t = [0, p.local[i].t[1], 0];
    return p.solve();
  }
  /// Which way `turn` counts, found once by trying it.
  get sign() {
    if (!this.way) { const p = this.stand.copy(), a = heading(chest(p)); p.turn('Hips', UP, 10); this.way = Math.sign(heading(chest(p)) - a); }
    return this.way;
  }
  /// The body of a move at a time of the rules.
  between(o, time) {
    let i = 0;
    while (i < o.at.length - 2 && o.at[i + 1][0] <= time) i++;
    const [ta, a] = o.at[i], [tb, b] = o.at[i + 1], t = Math.max(0, Math.min(1, (time - ta) / (tb - ta)));
    return a[0] === b[0] ? this.sample([a[0], lerp(a[1], b[1], t)], o) : mix(this.sample(a, o), this.sample(b, o), t * t * (3 - 2 * t));
  }
  /// Hips over the middle between their own place and the feet; feet on the floor.
  settle(p, air) {
    const feet = mul(add(p.at('LeftFoot'), p.at('RightFoot')), 0.5), h = p.at('Hips'), f = air === undefined ? dot(sub(feet, h), RIGHT) * 0.5 : 0;
    p.cache = undefined;
    const y = air === undefined ? this.ground - this.figure.lowest(p) : this.root[1] + air - h[1], place = add(this.root, mul(RIGHT, -f));
    return move(p, [place[0] - h[0], y, place[2] - h[2]]);
  }
  /// Bend the knees: hips down by `d`, feet where they were.
  lower(p, d) {
    const feet = ['Right', 'Left'].map(s => [p.at(s + 'Foot'), sub(p.at(s + 'ToeBase'), p.at(s + 'Foot'))]);
    move(p, [0, -d, 0]);
    ['Right', 'Left'].forEach((s, k) => { p.reach(s + 'UpLeg', s + 'Leg', s + 'Foot', feet[k][0], screen(1, 0.25, k ? -0.1 : 0.25)); p.point(s + 'Foot', s + 'ToeBase', feet[k][1]); });
    p.turn('Spine', LEAN, 14);
    p.cache = undefined;
    return move(p, [0, this.ground - this.figure.lowest(p), 0]); // a bent foot may reach lower
  }
  /// The face looks ahead and a little to the viewer, not at the floor.
  look(p, amount = 1, still = false) {
    const at = () => qrot(qmul(p.world[p.g.name.Head].q, this.face), [0, 0, 1]), a = heading(at());
    p.turn('Head', UP, ((still ? 48 : squeeze(a, 34, 64)) - a) * this.sign * amount);
    const v = at(), down = Math.asin(Math.max(-1, Math.min(1, v[1]))) * 180 / Math.PI, want = still ? 0 : squeeze(down, -14, 28), axis = cross(v, UP);
    if (len(axis) > 0.2) p.turn('Head', unit(axis), (want - down) * amount);
  }
  /// The body and the blade of one frame.
  frame(name, time, pitch) {
    const o = CLIPS[name], own = KEYS[o.keys ?? name];
    if (o.key === 1) return this.posed(key(name, time), pitch, own);
    let p = this.between(o, time);
    const home = Math.max(0, (time - 2.5) / 0.55), k = (own || o.hold) && { ...(own ? key(o.keys ?? name, Math.min(3, time)) : key('cut', 0)), ...o.hold };
    if (o.key) p = mix(p, this.posed({ ...k, roll: [0] }).p, o.key);
    this.settle(p, o.air && time < o.air[0] ? (k?.hip?.[1] ?? 0.04) : undefined);
    const up = upright(p);
    if (pitch) for (const [b, part] of SPINE) p.turn(b, LEAN, -pitch * 0.35 * part);
    if (up > 0.5) this.look(p, Math.min(1, (up - 0.5) * 4));
    let item;
    if (o.blade === 'palm') {
      const q = p.world[p.g.name.RightHand], f = qrot(q.q, this.palm.f), u = qrot(q.q, this.palm.u);
      item = { at: add(q.t, mul(qrot(q.q, this.palm.palm), 0.045)), f, u, n: unit(cross(f, u)) };
    } else if (o.blade === 'out') { // straight arm, level, all the way around
      const v = sub(p.at('RightHand'), mul(add(p.at('LeftArm'), p.at('RightArm')), 0.5)), f = unit([v[0], v[1] * 0.3, v[2]]);
      p.reach('RightArm', 'RightForeArm', 'RightHand', add(p.at('RightArm'), mul(unit([v[0], v[1] * 0.5 - 0.03, v[2]]), 0.3)), [0, -1, 0]);
      p.point('RightHand', 'RightHandMiddle4', f);
      const u = unit(cross(UP, f));
      item = { at: add(p.at('RightHand'), mul(f, 0.03)), f, u, n: unit(cross(f, u)) };
    } else {
      const c = Math.cos(rad(pitch)), s = Math.sin(rad(pitch)), [f, u, n] = k.hand, away = rad(k.flat[0]);
      const want = lerp(screen(f * c - u * s, f * s + u * c, n), screen(...key('cut', 0).hand), home), has = sub(p.at('RightHand'), p.at('RightArm'));
      item = swing(p, lerp(has, want, o.hand ?? 0.8), k.blade[0] + pitch * Math.cos(away), away);
    }
    p.cache = undefined;
    return { p, item: this.tidy(name, o, item, time) };
  }
  /// Both ends of a move are close to the stance, and no blade cuts the floor.
  tidy(name, o, item, time) {
    const back = /down|dead|flung|gather|block/.test(name) ? 0 : Math.max(0, (time - 2.5) / 0.55), deg = rad(key('cut', 0).blade[0]);
    let f = back ? unit(lerp(item.f, screen(Math.cos(deg), Math.sin(deg)), back)) : item.f;
    if (!o.air || time >= o.air[0]) {
      const least = (this.ground + 0.015 - item.at[1]) / 0.64;
      if (f[1] < least && least < 1) { const flat = Math.hypot(f[0], f[2]) || 1, k = Math.sqrt(1 - least * least) / flat; f = [f[0] * k, least, f[2] * k]; }
    }
    if (f === item.f) return item;
    const u = unit(sub(item.u, mul(f, dot(item.u, f))));
    return { ...item, f, u, n: unit(cross(f, u)) };
  }
}

/// Move the hips, and everything with them.
function move(p, by) {
  const i = p.g.name.Hips, w = p.world[p.g.parent[i]]?.q ?? [0, 0, 0, 1];
  p.local[i].t = add(p.local[i].t, qrot(qinv(w), by));
  p.cache = undefined;
  return p.solve();
}
function mix(a, b, t) {
  if (t <= 0) return a;
  if (t >= 1) return b;
  const p = a.copy();
  p.local.forEach((o, i) => {
    const q = a.local[i].q, r = b.local[i].q, s = q.reduce((n, v, k) => n + v * r[k], 0) < 0 ? -1 : 1, m = q.map((v, k) => v * (1 - t) + r[k] * s * t), l = Math.hypot(...m);
    o.q = m.map(v => v / l);
    o.t = lerp(a.local[i].t, b.local[i].t, t);
  });
  return p.solve();
}
/// Hand at `v` from the shoulder with the blade at an angle, turned `away` out of
/// the picture. The fist closes across the grip, and the blade leaves it on the
/// thumb's side.
function swing(p, v, degrees, away) {
  const deg = rad(degrees), f = screen(Math.cos(deg) * Math.cos(away), Math.sin(deg), Math.cos(deg) * Math.sin(away)), u = screen(-Math.sin(deg) * Math.cos(away), Math.cos(deg), -Math.sin(deg) * Math.sin(away));
  p.reach('RightArm', 'RightForeArm', 'RightHand', add(p.at('RightArm'), v), screen(-0.5, -1, 0.35));
  p.point('RightHand', 'RightHandMiddle4', add(unit(v), mul(f, 0.6)));
  const at = add(p.at('RightHand'), mul(unit(sub(p.at('RightHandMiddle4'), p.at('RightHand'))), 0.03));
  return { at, f, u, n: unit(cross(f, u)) };
}
