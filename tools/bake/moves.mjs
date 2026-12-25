// Every move the script can bake, and which of them each picture file holds.
import { KEYS } from './poses.mjs';

/// File in `assets/sprites/` and the moves in it. The moves of the full sword
/// fight are in the tables below and only have to be named here.
export const SETS = {
  runner: ['idle', 'walk', 'run', 'jump', 'fall', 'jet', 'swim', 'aim'],
  moves: ['stance', 'ready', 'duck', 'crouch', 'lowslash', 'lowkick', 'cut', 'kick', 'hurt', 'hurt1', 'hurt2', 'flung', 'dead1', 'dead2', 'dead3'],
};
/// Tilts of the upper body when an arm that aims is joined to it.
export const PITCHES = [-60, -30, 0, 30, 60];
/// Angles of the aiming arm.
export const ANGLES = Array.from({ length: 25 }, (_, i) => -90 + i * 7.5);

const range = (n, a, b) => Array.from({ length: n }, (_, i) => a + (b - a) * i / n);
/// A clip at some times, without arms. `ground` puts the feet on the floor in
/// every frame, or the lowest frame of the move. Otherwise the hips are held at
/// a height. `up` turns the lying fall pose upright by that many degrees.
export const BASIC = {
  idle: { file: 'clips/0-idle', times: [3.5, 3.7, 3.9, 0.1, 0.3, 0.5], ground: 'frame' },
  walk: { file: 'runner/walking', times: range(12, 0, 1.0333), ground: 'move' },
  run: { file: 'runner/running', times: range(12, 0, 0.6333), ground: 'move' },
  jump: { file: 'runner/running', times: [0.05, 0.085], hips: 0.50 },
  fall: { file: 'clips/fall1', times: range(8, 0, 4.5), up: 66, hips: 0.50 },
  jet: { file: 'clips/fall1', times: range(6, 0, 0.9), up: 62, hips: 0.50, legs: true },
  swim: { file: 'clips/fall1', times: range(8, 0, 4.5), up: 22, hips: 0.42 },
};
/// Also without arms, from clips fitted like the strikes below. `ready` goes
/// from standing to the stance and `duck` from the stance to the crouch.
export const LEGS = {
  stance: { times: range(8, 0, 1.67), clip: '89-stance' },
  ready: { times: [0.25, 0.5, 0.75] },
  duck: { times: [0.25, 0.5, 0.75] },
  crouch: { times: range(12, 0, 1.13), clip: '524-crouch-walk' },
};

// ---- whole bodies: which moment of which clip belongs to which moment of a move ----
// `at` pairs the rules' time (0 to 1 wind-up, 1 to 2 dangerous, 2 to 3 after
// it) with [clip, seconds]. Between two clips the poses are blended. `n` is the
// number of frames in each part. The dangerous part always starts at 1, so the
// blow lands on the tick the rules say.
//   face   how far the chest may turn: away from and towards the viewer
//   key    share of the hand-made pose in the body     hand   and in the sword hand
//   air    hips stay at this height instead of the feet on the floor
//   blade  'palm' lets the sword follow the clip's hand; 'out' points it away from the chest
//   keys   whose key frames give the blade, if not its own     lead   starts the blow this much into it
//   hold   a fixed place for the sword hand and blade
//   any    any weapon may be in the hand, not only the blade
//   toe    the foot of the ninth joint, which should be the one that kicks. Left if not given
//   times  the moments of the frames, for poses made wholly by hand
export const REST = ['89-stance', 0];
const STAB = 't-stab5', SLASH = '219-slash', COMBO = '241-combo', LOW = '202-combo';
export const CLIPS = {
  cut: { n: [4, 4, 6], at: [[0, REST], [0.35, [SLASH, 0.27]], [1, [SLASH, 0.42]], [2, [SLASH, 0.64]], [2.4, [SLASH, 0.74]], [3.12, REST]] },
  rise: { n: [4, 4, 6], at: [[0, [COMBO, 1.22]], [1, [COMBO, 1.44]], [2, [COMBO, 1.78]], [2.4, [COMBO, 1.86]], [3.12, REST]] },
  lunge: { n: [5, 5, 6], at: [[0, REST], [0.5, [STAB, 0.5]], [1, [STAB, 0.72]], [1.5, [STAB, 1.02]], [2.4, [STAB, 1.22]], [3.12, REST]] },
  flurry: { n: [4, 15, 6], at: [[0, REST], [0.9, [STAB, 0.72]], ...[0, 1, 2, 3, 4].flatMap(i => [[1 + i * 0.2, [STAB, 0.93 + i * 0.03]], [1.1 + i * 0.2, [STAB, 0.8]]]), [2, [STAB, 1.12]], [2.5, [STAB, 1.25]], [3.12, REST]] },
  launch: { n: [5, 4, 6], key: 0.45, at: [[0, REST], [1, ['t-uppercut', 0.66]], [2, ['t-uppercut', 0.98]], [2.5, ['t-uppercut', 1.08]], [3.12, REST]] },
  slam: { n: [5, 4, 7], air: [2.02], key: 0.35, at: [[0, ['t-plunge', 1.3]], [1, ['t-plunge', 1.6]], [2, ['t-plunge', 1.9]], [2.03, [LOW, 2.58]], [2.5, [LOW, 2.76]], [3.12, REST]] },
  sweep: { n: [5, 5, 6], key: 0.25, at: [[0, REST], [1, [LOW, 2.52]], [2, [LOW, 2.76]], [2.5, [LOW, 2.95]], [3.12, REST]] },
  kick: { any: true, n: [3, 4, 6], toe: 'RightToeBase', hold: { hand: [-0.16, -0.16, 0.1], blade: [204] }, at: [[0, ['206-kick', 0.27]], [1, ['206-kick', 0.5]], [1.5, ['206-kick', 0.62]], [2, ['206-kick', 0.7]], [2.6, ['206-kick', 0.92]], [3.12, REST]] },
  wheel: { n: [5, 6, 7], spin: true, hand: 0, blade: 'out', at: [[0, REST], [0.2, ['238-axe-spin', 0.3]], [1, ['238-axe-spin', 0.8]], [1.4, ['238-axe-spin', 0.98]], [2, ['238-axe-spin', 1.2]], [2.5, ['238-axe-spin', 1.45]], [3.12, REST]] },
  cleave: { n: [7, 4, 8], at: [[0, REST], [0.5, ['4-attack', 0.62]], [1, ['4-attack', 0.84]], [1.5, ['4-attack', 1.06]], [2, ['4-attack', 1.24]], [2.7, ['4-attack', 1.5]], [3.12, REST]] },
  chop: { n: [10, 4, 9], at: [[0, REST], [0.4, ['128-hammer', 0.75]], [1, ['128-hammer', 1.14]], [1.5, ['4-attack', 1.06]], [2, ['4-attack', 1.24]], [2.6, ['4-attack', 1.55]], [3.12, REST]] },
  gather: { n: [0, 0, 5], key: 0.3, at: [[2, ['97-left-slash', 0.45]], [3, ['97-left-slash', 0.6]]] },
  breaker: { n: [3, 5, 8], key: 0.25, at: [[0, ['97-left-slash', 0.55]], [1, ['97-left-slash', 0.66]], [2, ['97-left-slash', 0.88]], [2.6, ['97-left-slash', 1.05]], [3.12, REST]] },
  furrow: { n: [4, 6, 7], key: 0.4, at: [[0, ['221-upward-slash', 0.3]], [1, ['221-upward-slash', 0.56]], [2, ['221-upward-slash', 1.02]], [2.6, ['221-upward-slash', 1.12]], [3.12, REST]] },
  comet: { n: [4, 5, 6], lead: 0.15, key: 1, air: [2.4], at: [[0, REST], [3, REST]] },
  aircut: { n: [3, 3, 6], air: [9], at: [[0, ['t-jumpslash', 0.55]], [1, ['t-jumpslash', 0.72]], [2, ['t-jumpslash', 0.96]], [3, ['t-jumpslash', 1.1]]] },
  airback: { n: [3, 3, 6], air: [9], key: 0.4, at: [[0, ['t-plunge', 1.35]], [1, ['t-plunge', 1.5]], [2, ['t-plunge', 1.78]], [3, ['t-plunge', 1.92]]] },
  buzz: { n: [4, 18, 6], key: 1, air: [9], at: [[0, REST], [3, REST]] },
  moon: { n: [3, 6, 7], air: [9], key: 0.3, at: [[0, ['452-backflip', 0.46]], [1, ['452-backflip', 0.58]], [2, ['452-backflip', 0.8]], [3, ['t-plunge', 1.85]]] },
  pass: { n: [2, 7, 7], key: 0.35, at: [[0, ['4-attack', 1.7]], [1, ['4-attack', 1.45]], [1.6, [STAB, 1.0]], [2, [STAB, 1.15]], [2.6, [STAB, 1.3]], [3.12, REST]] },
  riposte: { n: [2, 4, 9], key: 0.3, at: [[0, [STAB, 0.6]], [1, [STAB, 0.74]], [1.6, [STAB, 1.02]], [2.6, [STAB, 1.2]], [3.12, REST]] },
  throw: { n: [4, 5, 7], key: 0.45, at: [[0, REST], [1, ['421-throw', 1.3]], [1.5, ['t-throw', 0.98]], [2, ['t-throw', 1.2]], [2.6, ['t-throw', 1.4]], [3.12, REST]] },
  flipkick: { n: [4, 6, 9], air: [2.25], hand: 0, blade: 'palm', at: [[0, ['452-backflip', 0.2]], [0.5, ['206-kick', 0.42]], [1, ['206-kick', 0.6]], [1.25, ['206-kick', 0.64]], [1.55, ['452-backflip', 0.8]], [2, ['452-backflip', 1.06]], [2.3, ['452-backflip', 1.34]], [2.6, ['452-backflip', 1.5]], [3.12, REST]] },
  divekick: { n: [3, 4, 5], air: [2.3], key: 0.55, at: [[0, ['t-divekick', 0.6]], [1, ['t-divekick', 0.74]], [2, ['t-divekick', 0.93]], [2.5, ['t-divekick', 1.07]], [3.12, REST]] },
  parry: { n: [0, 5, 7], key: 0.35, at: [[1, ['149-two-hand-parry', 0]], [1.5, ['149-two-hand-parry', 0.3]], [2, ['149-two-hand-parry', 0.45]], [2.5, ['149-two-hand-parry', 1.1]], [3.12, REST]] },
  turned: { n: [0, 0, 5], key: 0.3, at: [[2, ['148-parry-back', 0.18]], [2.6, ['148-parry-back', 0.45]], [3.2, REST]] },
  dodge: { any: true, n: [0, 9, 7], hand: 0, blade: 'palm', at: [[1, ['159-roll', 0.2]], [2, ['159-roll', 0.9]], [2.6, ['159-roll', 1.12]], [3.2, REST]] },
  pierce: { n: [10, 7, 9], key: 0.3, at: [[0, REST], [1, [STAB, 0.66]], [1.4, [STAB, 0.98]], [2.4, [STAB, 1.22]], [3.12, REST]] },
  hurt: { any: true, n: [0, 0, 7], key: 0.5, at: [[2, ['182-blown-back', 0.42]], [2.35, ['182-blown-back', 0.62]], [2.7, ['178-hit', 0.6]], [3.12, REST]] },
  hurt1: { any: true, n: [0, 0, 7], key: 0.25, keys: 'hurt', at: [[2, ['171-waist', 0.3]], [2.35, ['171-waist', 0.5]], [2.7, ['171-waist', 0.75]], [3.12, REST]] },
  hurt2: { any: true, n: [0, 0, 7], key: 0.25, keys: 'hurt', at: [[2, ['174-face-punch', 0.68]], [2.35, ['174-face-punch', 0.95]], [2.7, ['174-face-punch', 1.8]], [3.12, REST]] },
  open: { any: true, n: [0, 0, 10], key: 0.25, at: [[2, ['175-face-punch', 2.3]], [2.25, ['175-face-punch', 2.6]], [2.75, ['175-face-punch', 3.3]], [3.2, REST]] },
  flung: { any: true, n: [0, 0, 12], air: [9], hand: 0, blade: 'palm', at: [[2, ['187-knock-down', 0.36]], [3, ['187-knock-down', 0.74]]] },
  down: { any: true, n: [0, 0, 26], hand: 0, blade: 'palm', at: [[2, ['187-knock-down', 0.72]], [2.33, ['187-knock-down', 1.5]], [2.43, ['187-knock-down', 1.75]], [2.47, ['344-stand-up', 2.15]], [2.54, ['344-stand-up', 2.75]], [2.6, ['344-stand-up', 3.6]], [2.7, ['344-stand-up', 4.4]], [2.86, ['344-stand-up', 5.05]], [2.95, ['344-stand-up', 5.45]], [3, REST]] },
  dead1: { any: true, n: [0, 0, 10], hand: 0, blade: 'palm', at: [[2, ['189-dying', 0.55]], [3, ['189-dying', 1.45]]] },
  dead2: { any: true, n: [0, 0, 10], hand: 0, blade: 'palm', at: [[2, ['182-blown-back', 0.7]], [3, ['182-blown-back', 1.8]]] },
  block: { n: [0, 0, 6], key: 0.4, at: [[2, ['149-two-hand-parry', 0]], [3, ['149-two-hand-parry', 0.2]]] },
  dead3: { any: true, n: [0, 0, 12], hand: 0, blade: 'palm', at: [[2, ['187-knock-down', 0.72]], [2.75, ['187-knock-down', 1.5]], [3, ['187-knock-down', 1.75]]] },
  lowslash: { n: [3, 5, 2], key: 1, times: [0.3, 0.8, 1, 1.2, 1.4, 1.6, 1.8, 2, 2.4, 2.8] },
  lowkick: { any: true, n: [2, 3, 1], key: 1, times: [0.5, 1, 1.4, 1.6, 2, 2.6] },
};

/// Times of the frames: the first and last of each part sit on its ends.
export const times = name => CLIPS[name].times ?? CLIPS[name].n.flatMap((n, part) => Array.from({ length: n }, (_, i) =>
  part === 0 ? (i + 1) / n
    : part === 1 ? 1 + (n > 1 ? i / (n - 1) : 0) * 0.999 + 0.0005 + (CLIPS[name].lead ?? 0) * (1 - i / n)
      : 2 + (n > 1 ? i / (n - 1) : 0) * 0.98 + 0.0006));
/// The tilts a move is baked in, in degrees.
export const tilts = name => !CLIPS[name] ? PITCHES : KEYS[name]?.rolls ? [-90, -60, -30, 0, 30, 60, 90] : KEYS[name]?.pitches ? [-30, 0, 30] : [0];
/// Frames of the wind-up, the blow and the rest. Moves without a blow are all rest.
export const parts = name => CLIPS[name]?.n ?? [0, 0, (BASIC[name] ?? LEGS[name]).times.length];
export const count = name => parts(name).reduce((a, b) => a + b);

/// The source files behind the sets.
export function sources() {
  const all = new Set(['runner/character', 'clips/0-idle']), clip = ([name]) => all.add(`clips/${name}`);
  for (const name of Object.values(SETS).flat()) {
    if (BASIC[name]) all.add(BASIC[name].file);
    if (LEGS[name]?.clip) clip([LEGS[name].clip]);
    if (name === 'ready' || name === 'duck') clip(REST);
    if (name === 'duck') clip([LEGS.crouch.clip]);
    CLIPS[name]?.at?.forEach(([, at]) => clip(at));
  }
  return [...all].map(n => `${n}.glb`).sort();
}

/// Every line a set must have: sprites, `at` for joints and `tip` for muzzles.
export function wanted(set, items) {
  const s = [], at = [], tip = [];
  for (const name of SETS[set]) {
    if (name === 'aim') {
      ANGLES.forEach((_, i) => {
        s.push(...['arm', 'brace', ...items].map(l => `${l}/aim/${i}`));
        tip.push(...items.map(l => `${l}/aim/${i}`));
      });
      continue;
    }
    for (let f = 0; f < count(name); f++) {
      const hold = CLIPS[name] ? held(name, items) : [];
      if (!CLIPS[name]) s.push(`off/${name}/${f}`);
      tilts(name).forEach((_, i) => {
        s.push(...['body', 'pack', ...hold].map(l => `${l}/${name}/${f}/${i}`));
        at.push(`${name}/${f}/${i}`);
      });
    }
  }
  return { s, at, tip };
}
/// Weapons that can be in the hand during a whole-body move.
export const held = (name, items) => CLIPS[name].any ? items : ['blade'];
