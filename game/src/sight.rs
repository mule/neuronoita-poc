//! What the player could see, hear and feel. See docs/epic-4.md.
//!
//! This is no rule. It reads a finished tick and never changes the game, and the
//! game never reads it: the same input gives the same digest whatever is set
//! here. The viewer owns one `Sight` and draws what it says.
//!
//! Sight spreads outwards from the eyes, cell by cell, like the light in
//! `light.rs`. A cell takes the sight of the one or two cells between it and the
//! eye. Metal ends it. A grain of dust takes only a part, so a falling grain
//! does not switch the view on and off, while a heap or a cloud blocks it. Loose
//! cells are averaged over some ticks, so a falling stream is a steady haze.
use crate::{
    CELL, Character, Game, Guard, HEIGHT, MAX_CHARACTERS, Mood, NoiseKind, WIDTH, digest::feed,
    guard,
};
use sim::{Material::*, World};

const FULL: u32 = 4096;
/// How far the head leans past a corner on the side of the aim, and how far it
/// stretches up, in cells.
const LEAN: i32 = 6;
const STRETCH: i32 = 4;
/// Sight that favours the aim is full to about 63 degrees on each side and gone
/// at 84, as cosines in 1/1024. Around the body it is full to the first distance
/// and gone at the second, in cells.
const AIM: (i32, i32) = (460, 100);
const NEAR: (i32, i32) = (28, 46);
/// Somebody shows from the first value on and vanishes below the second.
const SHOW: (u8, u8) = (80, 40);
/// Ticks for which somebody stays shown after the last clear look.
const HOLD: u8 = 10;
/// Ticks until the mark of where somebody was last seen is gone.
pub const FADE: u16 = 480;
/// It also goes after this many ticks of seeing the place this well, and empty.
const EMPTY: u8 = 20;
const LOOKED: u8 = 150;
/// How far steps and a voice are heard, in cells.
const WALK: i32 = 60;
const RUN: i32 = 85;
const VOICE: i32 = 110;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The player sees everything, and nothing is worked out.
    Off,
    /// The same to every side.
    Round,
    /// Favours the aim. The owner chose it in Trial 4.
    #[default]
    Aimed,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Know {
    /// Out of sight and no danger right now.
    #[default]
    Hidden,
    Seen,
    /// Not seen, but it has a clear line to some part of the player and could
    /// notice them. The player is always told.
    Felt,
}

/// What the player knows of one character. The player is always `Seen`.
#[derive(Debug, Default, Clone, Copy)]
pub struct Mark {
    pub know: Know,
    /// How it was when the player last knew of it. None if that is too long ago
    /// or the place is empty now, and for the dead.
    pub last: Option<Character>,
    /// Ticks since then.
    pub age: u16,
    /// 255 is lit or near, 0 a mere outline far off in the dark.
    pub detail: u8,
    hold: u8,
    empty: u8,
}

/// Something heard from a guard out of sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sound {
    /// In cells: the feet for a step, over the head for a voice.
    pub at: (i32, i32),
    pub reach: i32,
    /// What it became, or None for a step.
    pub voice: Option<Mood>,
}

/// Nothing here allocates after `new`, unless the size of the world changes.
/// This counts the heap calls of 600 looks at guards who see, talk and shoot,
/// while the setting changes.
///
/// ```standalone_crate
/// use game::{Character, Game, Guard, Input, items, scene, sight::{Mode, Sight}};
/// use std::alloc::{GlobalAlloc, Layout, System};
/// use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
///
/// struct Counter;
/// static CALLS: AtomicUsize = AtomicUsize::new(0);
/// unsafe impl GlobalAlloc for Counter {
///     unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
///         CALLS.fetch_add(1, Relaxed);
///         unsafe { System.alloc(layout) }
///     }
///     unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
///         CALLS.fetch_add(1, Relaxed);
///         unsafe { System.dealloc(block, layout) }
///     }
/// }
/// #[global_allocator]
/// static COUNTER: Counter = Counter;
///
/// let mut scene = scene::arena(42);
/// scene.characters.truncate(1);
/// for i in 1..8 {
///     let x = 145 + 9 * i32::from(i);
///     scene.characters.push(Character::new((x * 256, 142 * 256), items::GUARD));
///     scene.guards.push(Guard::new(i, (x - 5, x + 5), (150, 215)));
/// }
/// let mut game = Game::from_scene(scene);
/// let mut sight = Sight::new(Mode::Round);
///
/// // The counter works.
/// CALLS.store(0, Relaxed);
/// drop(std::hint::black_box(vec![0u8; 9]));
/// assert_eq!(CALLS.swap(0, Relaxed), 2);
/// let mut heard = 0;
/// for tick in 0..600 {
///     game.step(Input { held: Input::RIGHT, aim: (30, -4) });
///     sight.set([Mode::Round, Mode::Aimed, Mode::Off][tick / 60 % 3]);
///     sight.look(&game);
///     heard += sight.sounds().len();
/// }
/// assert_eq!(CALLS.load(Relaxed), 0);
/// assert!(heard > 0);
/// ```
pub struct Sight {
    mode: Mode,
    size: (usize, usize),
    /// Where the player looks from: the eyes, past a corner and over an edge.
    eyes: [Option<(i32, i32)>; 3],
    /// Clear view for each cell, 0 to 255: on every side, and as favoured.
    round: Vec<u8>,
    view: Vec<u8>,
    marks: Vec<Mark>,
    sounds: Vec<Sound>,
    /// Where the gaze goes, 1024 long.
    aim: (i32, i32),
    /// The part of the view that passes each cell, of 4096.
    pass: Vec<u16>,
    /// The next look has nothing older to go by.
    fresh: bool,
    /// The next look may be at the same tick again.
    again: bool,
    rows: [Vec<u32>; 2],
    /// 65536 divided by the index.
    share: Vec<u32>,
    /// Distance in 1/16 cell by offset.
    far: Vec<u16>,
}

fn unit((x, y): (i32, i32)) -> (i32, i32) {
    let (x, y) = (i64::from(x), i64::from(y));
    let long = ((x * x + y * y) << 16).isqrt().max(1);
    let part = |v: i64| (v * (1024 << 8) / long) as i32;
    (part(x), part(y))
}
fn distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    ((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)).isqrt()
}
/// The cell that somebody looks from. It is at the shoulder, for guards too.
pub fn eye(c: &Character) -> (i32, i32) {
    guard::points(c)[0]
}
/// The last cell before metal or dust, at most this many steps of `way` from `at`.
fn lean(w: &World, at: (i32, i32), way: (i32, i32), steps: i32) -> (i32, i32) {
    let step = |i: i32| (at.0 + way.0 * i, at.1 + way.1 * i);
    let open = |&(x, y): &(i32, i32)| {
        w.get(x as u32, y as u32)
            .is_some_and(|c| !matches!(c.material, Alloy | Regolith))
    };
    (1..=steps).map(step).take_while(open).last().unwrap_or(at)
}

impl Sight {
    pub fn new(mode: Mode) -> Self {
        let mut sight = Self {
            mode,
            size: (0, 0),
            eyes: [None; 3],
            round: vec![],
            view: vec![],
            marks: Vec::with_capacity(MAX_CHARACTERS),
            // A step and a voice each.
            sounds: Vec::with_capacity(2 * MAX_CHARACTERS),
            aim: (0, 0),
            pass: vec![],
            fresh: true,
            again: false,
            rows: [vec![], vec![]],
            share: vec![],
            far: vec![],
        };
        sight.resize((320, 180));
        sight
    }

    fn resize(&mut self, (w, h): (usize, usize)) {
        if self.size == (w, h) {
            return;
        }
        self.size = (w, h);
        self.round = vec![255; w * h];
        self.view = vec![255; w * h];
        self.pass = vec![FULL as u16; w * h];
        self.rows = [vec![0; w], vec![0; w]];
        self.share = (0..w.max(h) as u32).map(|n| 65536 / n.max(1)).collect();
        let far = |i: usize| ((((i % w).pow(2) + (i / w).pow(2)) << 8) as u32).isqrt() as u16;
        self.far = (0..w * h).map(far).collect();
        self.fresh = true;
    }

    /// The viewer's setting. The next look shows all of it at once, and nothing
    /// gets older with that look. Set the same one again before another look at
    /// the same tick, for example after somebody painted a wall.
    pub fn set(&mut self, mode: Mode) {
        if self.mode == Mode::Off && mode != Mode::Off {
            // They tell where everybody is.
            self.marks.clear();
        }
        self.marks.iter_mut().for_each(|m| m.hold = 0);
        self.mode = mode;
        self.again = true;
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Look around. Call once after each tick. Without a player there is nobody
    /// who could miss anything, so all is seen.
    pub fn look(&mut self, game: &Game) {
        let world = game.world();
        self.resize((world.width() as usize, world.height() as usize));
        let everyone = game.characters();
        self.sounds.clear();
        self.marks.resize(everyone.len(), Mark::default());
        let seen = |c: &Character| Mark {
            know: Know::Seen,
            last: (c.health != 0).then_some(*c),
            detail: 255,
            ..Mark::default()
        };
        let off = self.mode == Mode::Off;
        let older = u16::from(!std::mem::take(&mut self.again));
        let you = match everyone.first() {
            Some(you) if !off => you,
            _ => {
                self.fresh = true;
                self.round.fill(255);
                self.view.fill(255);
                for (mark, c) in self.marks.iter_mut().zip(everyone) {
                    *mark = seen(c);
                }
                return;
            }
        };
        self.turn(unit(you.aim()));
        self.stand(world, you);
        self.fill(world);
        self.favour();
        self.marks[0] = seen(you);
        for (i, c) in everyone.iter().enumerate().skip(1) {
            let guard = game.guards().iter().find(|g| usize::from(g.character) == i);
            self.judge(i, you, c, guard, game.visibility(i), older);
        }
        self.hear(game, you);
    }

    /// Clear view for each cell on every side, row by row, 0 to 255.
    pub fn round(&self) -> &[u8] {
        &self.round
    }
    /// The same, or favouring the aim. Only what is in here shows somebody.
    pub fn view(&self) -> &[u8] {
        &self.view
    }
    /// One for each character.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }
    /// What the last tick added.
    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }

    /// The gaze follows the aim within a few ticks, so a flick of the mouse
    /// does not flash the whole level.
    fn turn(&mut self, aim: (i32, i32)) {
        let ease = |a: i32, b: i32| a + (b - a) / 4;
        let v = (ease(self.aim.0, aim.0), ease(self.aim.1, aim.1));
        let short = v.0.abs().max(v.1.abs()) < 200;
        self.aim = if self.fresh || short { aim } else { unit(v) };
    }

    fn stand(&mut self, w: &World, you: &Character) {
        // The head can be outside, above the world for example. It looks in from
        // the edge.
        let (x, y) = eye(you);
        let inside = |v: i32, size: usize| v.clamp(0, size.max(1) as i32 - 1);
        let eye = (inside(x, self.size.0), inside(y, self.size.1));
        let side = if self.aim.0 < 0 { -1 } else { 1 };
        let other = |way, steps| Some(lean(w, eye, way, steps)).filter(|&at| at != eye);
        self.eyes = [Some(eye), other((side, 0), LEAN), other((0, -1), STRETCH)];
    }

    fn fill(&mut self, w: &World) {
        for (pass, cell) in self.pass.iter_mut().zip(w.cells()) {
            let now = match cell.material {
                Alloy => 0,
                Regolith => 140 * 16,
                Steam => 236 * 16,
                Acid => 244 * 16,
                Coolant => 252 * 16,
                Empty | Plasma => FULL,
            };
            // Metal, and a hole in it, at once. The rest over about 16 ticks.
            *pass = if self.fresh || now == 0 || *pass == 0 {
                now
            } else {
                (u32::from(*pass) * 15 + now + 8) >> 4
            } as u16;
        }
        self.fresh = false;
        self.round.fill(0);
        for eye in self.eyes.into_iter().flatten() {
            self.spread(eye);
        }
    }

    /// Add the view from one point, a quarter of the world at a time.
    fn spread(&mut self, (cx, cy): (i32, i32)) {
        let (w, h) = self.size;
        let inside = |v: i32, size: usize| usize::try_from(v).ok().filter(|v| *v < size);
        let (Some(cx), Some(cy)) = (inside(cx, w), inside(cy, h)) else {
            return;
        };
        for (east, south) in [(true, true), (false, true), (true, false), (false, false)] {
            let right = if east { w - 1 - cx } else { cx };
            let down = if south { h - 1 - cy } else { cy };
            for y in 0..=down {
                self.rows.swap(0, 1);
                let [now, before] = &mut self.rows;
                let line = if south { cy + y } else { cy - y } * w;
                let mut any = 0;
                for x in 0..=right {
                    // From the one or two cells between this one and the eye.
                    let v = if x == 0 && y == 0 {
                        FULL
                    } else if x >= y {
                        let f = (y as u32 * self.share[x]) >> 8;
                        let side = if y > 0 { before[x - 1] } else { 0 };
                        (now[x - 1] * (256 - f) + side * f) >> 8
                    } else {
                        let f = (x as u32 * self.share[y]) >> 8;
                        let side = if x > 0 { before[x - 1] } else { 0 };
                        (before[x] * (256 - f) + side * f) >> 8
                    };
                    let i = line + if east { cx + x } else { cx - x };
                    let v = (v * u32::from(self.pass[i])) >> 12;
                    now[x] = v;
                    any |= v;
                    self.round[i] = self.round[i].max((v >> 4).min(255) as u8);
                }
                if any == 0 {
                    break;
                }
            }
        }
    }

    fn favour(&mut self) {
        let (Mode::Aimed, Some((ex, ey))) = (self.mode, self.eyes[0]) else {
            self.view.copy_from_slice(&self.round);
            return;
        };
        let w = self.size.0;
        for (i, (out, &v)) in self.view.iter_mut().zip(&self.round).enumerate() {
            if v == 0 {
                *out = 0;
                continue;
            }
            let (dx, dy) = ((i % w) as i32 - ex, (i / w) as i32 - ey);
            let offset = dy.unsigned_abs() as usize * w + dx.unsigned_abs() as usize;
            let far = i32::from(self.far[offset]).max(1);
            let cos = (dx * self.aim.0 + dy * self.aim.1) * 16 / far;
            let ahead = (cos - AIM.1) * 256 / (AIM.0 - AIM.1);
            let near = (NEAR.1 * 16 - far) * 16 / (NEAR.1 - NEAR.0);
            *out = ((i32::from(v) * ahead.max(near).clamp(0, 256)) >> 8) as u8;
        }
    }

    /// The best view of a body: three points across at three heights.
    fn on_body(&self, c: &Character) -> u8 {
        let (w, h) = self.size;
        let (left, top) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
        let tall = c.height();
        let mut best = 0;
        for y in [top + 1, top + tall / 2, top + tall - 2] {
            for x in [left, left + WIDTH / 2, left + WIDTH - 1] {
                if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                    best = best.max(self.view[y as usize * w + x as usize]);
                }
            }
        }
        best
    }

    /// `older` is the ticks since the last look.
    fn judge(
        &mut self,
        i: usize,
        you: &Character,
        c: &Character,
        g: Option<&Guard>,
        lit: u8,
        older: u16,
    ) {
        let seen = self.on_body(c);
        // It is not there any more if the player can see the place.
        let last = self.marks[i].last;
        let empty = last.is_some_and(|c| self.on_body(&c) > LOOKED);
        let m = &mut self.marks[i];
        let limit = if m.know == Know::Seen { SHOW.1 } else { SHOW.0 };
        m.hold = if seen >= limit {
            HOLD
        } else {
            m.hold.saturating_sub(1)
        };
        let alive = c.health != 0;
        m.know = if m.hold > 0 {
            Know::Seen
        } else if alive && g.is_some_and(|g| g.watching) {
            Know::Felt
        } else {
            Know::Hidden
        };
        let near = distance(eye(you), eye(c));
        m.detail = (i32::from(lit) * 2).max((110 - near) * 5).clamp(0, 255) as u8;
        if m.know != Know::Hidden {
            (m.last, m.age, m.empty) = (alive.then_some(*c), 0, 0);
            return;
        }
        m.age = m.age.saturating_add(older);
        m.empty = if empty {
            m.empty.saturating_add(older as u8)
        } else {
            0
        };
        if m.empty > EMPTY || m.age > FADE {
            m.last = None;
        }
    }

    /// Steps and voices of guards out of sight. Walls do not stop them.
    fn hear(&mut self, game: &Game, you: &Character) {
        for noise in game.noises() {
            let i = usize::from(noise.character);
            let (reach, voice) = match noise.kind {
                NoiseKind::Walk => (WALK, None),
                NoiseKind::Run => (RUN, None),
                NoiseKind::Voice(mood) => (VOICE, Some(mood)),
            };
            let near = distance(eye(you), eye(&game.characters()[i])) <= reach;
            if near && self.marks[i].know != Know::Seen {
                let up = if voice.is_some() { HEIGHT } else { 0 };
                let at = (noise.at.0, noise.at.1 - up);
                self.sounds.push(Sound { at, reach, voice });
            }
        }
    }

    /// Everything the picture is told, to compare two machines in tests. It has
    /// no part in the game's digest.
    pub fn digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut to = |bytes: &[u8]| {
            for &b in bytes {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        };
        to(&self.round);
        to(&self.view);
        for m in &self.marks {
            let at = m.last.map_or((i32::MIN, i32::MIN), |c| c.position);
            feed!(to; m.know as u8, m.age, m.detail, m.hold, m.empty, at.0, at.1);
        }
        feed!(to; self.sounds.len() as u16);
        for s in &self.sounds {
            let voice = s.voice.map_or(0, |mood| 1 + mood as u8);
            feed!(to; s.at.0, s.at.1, s.reach, voice);
        }
        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FULL_HEALTH, Input, LOW, Loadout, RoomLight, items, scene};
    use sim::{Cell, Material};

    type Fill = (Material, [i32; 4]);

    const FLOOR: i32 = 100;
    const GROUND: Fill = (Alloy, [0, FLOOR, 320, 104]);

    fn paint(w: &mut World, &(m, [x0, y0, x1, y1]): &Fill) {
        for y in y0..y1 {
            for x in x0..x1 {
                w.set(x as u32, y as u32, Cell::new(m)).unwrap();
            }
        }
    }
    fn body((x, feet): (i32, i32), loadout: Loadout) -> Character {
        Character::new((x * CELL, (feet - HEIGHT) * CELL), loadout)
    }
    /// A player with the left edge and feet at `you`, and guards at their posts
    /// who look to the given side.
    fn room(fill: &[Fill], you: (i32, i32), guards: &[(i32, i32, bool)]) -> scene::Description {
        let mut world = World::new(320, 180, 1).unwrap();
        fill.iter().for_each(|f| paint(&mut world, f));
        let mut scene = scene::Description::new(world);
        scene.characters.push(body(you, Loadout::default()));
        for (i, &(x, feet, looks_right)) in guards.iter().enumerate() {
            scene.characters.push(body((x, feet), items::GUARD));
            scene.guards.push(Guard {
                looks_right,
                ..Guard::new(i as u8 + 1, (x, x), (x, x))
            });
        }
        scene
    }
    fn game(fill: &[Fill], you: (i32, i32), guards: &[(i32, i32, bool)]) -> Game {
        Game::from_scene(room(fill, you, guards))
    }
    fn duck(c: &mut Character) {
        c.movement.low = true;
        c.position.1 += (HEIGHT - LOW) * CELL;
    }
    /// The view of a player who aims to the right, crouched or not.
    fn view(fill: &[Fill], you: (i32, i32), low: bool) -> Sight {
        let mut game = game(fill, you, &[]);
        if low {
            duck(&mut game.characters[0]);
        }
        let mut s = Sight::new(Mode::Round);
        s.look(&game);
        s
    }
    /// The same from the eyes alone, without the other two points.
    fn plain_view(fill: &[Fill], you: (i32, i32), low: bool) -> Sight {
        let mut s = view(fill, you, low);
        s.eyes[1..].fill(None);
        s.round.fill(0);
        s.spread(s.eyes[0].unwrap());
        s
    }
    fn at(s: &Sight, x: i32, y: i32) -> u8 {
        s.round[y as usize * 320 + x as usize]
    }

    #[test]
    fn open_space_is_seen_and_walls_end_it() {
        let s = view(&[(Alloy, [150, 60, 154, 140])], (100, 100), false);
        assert!(at(&s, 30, 20) > 240 && at(&s, 170, 15) > 200, "around it");
        assert!(at(&s, 145, 90) > 240 && at(&s, 200, 95) < 5, "behind it");
    }

    /// One bolt hole is enough to look through, at the very next look.
    #[test]
    fn a_hole_opens_a_view_at_once() {
        let mut game = game(&[(Alloy, [150, 0, 152, 180])], (120, 100), &[]);
        let mut s = Sight::new(Mode::Round);
        s.look(&game);
        assert_eq!(at(&s, 200, 90), 0);
        paint(&mut game.world, &(Empty, [150, 88, 152, 91]));
        s.look(&game);
        assert!(at(&s, 200, 90) > 120, "{}", at(&s, 200, 90));
    }

    /// The same with the player's own gun and sword.
    #[test]
    fn a_shot_and_a_cut_open_a_view() {
        for (first, x) in [(0, 100), (Input::SWAP, 108)] {
            let wall = [GROUND, (Alloy, [118, 0, 120, FLOOR])];
            let mut game = game(&wall, (x, FLOOR), &[]);
            let mut s = Sight::new(Mode::Round);
            let behind = |s: &Sight| (80..FLOOR).map(|y| at(s, 150, y)).max().unwrap();
            s.look(&game);
            assert_eq!(behind(&s), 0);
            for tick in 0..90 {
                let held = match tick {
                    0 => first,
                    _ if tick % 30 == 20 => Input::ATTACK,
                    _ => 0,
                };
                game.step(Input { held, aim: (40, 0) });
                s.look(&game);
            }
            assert!(behind(&s) > 80, "{first} {}", behind(&s));
        }
    }

    /// A grain takes a bit of the view, a heap all of it.
    #[test]
    fn a_grain_dims_and_a_heap_blocks() {
        let grain = plain_view(&[(Regolith, [130, 90, 131, 91])], (100, 100), false);
        let behind = at(&grain, 200, 90);
        assert!(behind > 120 && behind < 200, "{behind}");
        let heap = plain_view(&[(Regolith, [130, 80, 138, 100])], (100, 100), false);
        assert!(at(&heap, 200, 90) < 5);
    }

    /// Crouching behind cover of 8 cells hides the body, and stretching still
    /// looks over it. Cover of 14 cells needs standing up.
    #[test]
    fn a_crouched_player_can_peek_over_low_cover() {
        let cover = |h: i32| [GROUND, (Alloy, [112, FLOOR - h, 116, FLOOR])];
        let far = |s: &Sight| at(s, 200, 88);
        assert!(far(&view(&cover(8), (104, FLOOR), true)) > 200);
        assert!(far(&plain_view(&cover(8), (104, FLOOR), true)) < 60);
        assert!(far(&view(&cover(14), (104, FLOOR), true)) < 60);
    }

    /// Three cells from an edge the leaning head looks almost straight down.
    #[test]
    fn leaning_looks_over_an_edge() {
        let deck = [(Alloy, [0, 60, 110, 66])];
        let below = |s: Sight| at(&s, 114, 130);
        let (leaning, not) = (
            below(view(&deck, (102, 60), false)),
            below(plain_view(&deck, (102, 60), false)),
        );
        assert!(leaning > 200 && not < 60, "{leaning} {not}");
    }

    #[test]
    fn a_wall_stops_the_head_too() {
        let game = game(&[(Alloy, [106, 60, 108, 100])], (100, 100), &[]);
        let mut s = Sight::new(Mode::Round);
        s.look(&game);
        // The eye is in column 103, and the wall three further on.
        assert_eq!(s.eyes[0], Some((103, 90)));
        assert_eq!(s.eyes[1], Some((105, 90)));
        assert!(at(&s, 140, 90) < 5);
    }

    /// Through a gap of eight cells only the crouched eye sees along the floor.
    #[test]
    fn crouching_looks_through_a_low_gap() {
        let wall = [GROUND, (Alloy, [120, 0, 126, 92])];
        let far = |low| at(&plain_view(&wall, (100, FLOOR), low), 220, 92);
        assert!(far(true) > 200 && far(false) < 40);
    }

    #[test]
    fn the_aim_narrows_sight_but_not_up_close() {
        let mut game = game(&[], (160, 102), &[]);
        game.characters[0].input.aim = (60, 0);
        let mut s = Sight::new(Mode::Aimed);
        for _ in 0..30 {
            s.look(&game);
        }
        let v = |x: usize, y: usize| s.view[y * 320 + x];
        assert!(v(300, 92) > 240 && v(240, 30) > 200, "ahead");
        assert!(v(20, 92) == 0 && v(140, 92) > 240, "behind, far and near");
        assert!(s.round[92 * 320 + 20] > 240);
        // All around again, and everything when it is off.
        s.set(Mode::Round);
        s.look(&game);
        assert_eq!(s.view, s.round);
        s.set(Mode::Off);
        s.look(&game);
        assert!(s.view.iter().chain(&s.round).all(|v| *v == 255));
    }

    #[test]
    fn it_fits_any_world_and_needs_no_player() {
        let mut s = Sight::new(Mode::Round);
        for world in [sim::scene::chamber(42), sim::scene::stress(42)] {
            let game = Game::without_player(world);
            s.look(&game);
            assert_eq!(s.view.len(), game.world().cells().len());
            assert!(s.view.iter().all(|v| *v == 255) && s.marks.is_empty());
        }
        // Taller than wide, with somebody in it.
        let mut scene = scene::Description::new(World::new(40, 200, 1).unwrap());
        scene.characters.push(body((10, 190), Loadout::default()));
        s.look(&Game::from_scene(scene));
        assert_eq!(s.view.len(), 40 * 200);
        assert!(s.view.iter().all(|v| *v > 240));
    }

    /// The dead are shown while they are seen, and leave no mark.
    #[test]
    fn eight_characters_have_a_mark_each_and_the_dead_leave_none() {
        let guards: Vec<_> = (0..7).map(|i| (140 + 20 * i, FLOOR, true)).collect();
        let mut game = game(&[GROUND], (100, FLOOR), &guards);
        let mut s = Sight::new(Mode::Round);
        s.look(&game);
        assert_eq!(s.marks.len(), 8);
        assert!(
            s.marks
                .iter()
                .all(|m| m.know == Know::Seen && m.last.is_some())
        );
        game.characters[3].health = 0;
        s.look(&game);
        assert_eq!(
            (s.marks[3].know, s.marks[3].last.is_some()),
            (Know::Seen, false)
        );
        paint(&mut game.world, &(Alloy, [120, 0, 122, FLOOR]));
        for _ in 0..HOLD {
            s.look(&game);
        }
        assert!(s.marks[1..].iter().all(|m| m.know == Know::Hidden));
        assert_eq!(
            (s.marks[3].last.is_some(), s.marks[2].last.is_some()),
            (false, true)
        );
    }

    /// Through the low gap the guard sees legs that the standing player's eyes
    /// cannot look along.
    #[test]
    fn a_guard_at_the_legs_is_felt() {
        let wall = [GROUND, (Alloy, [120, 0, 126, 92])];
        let scene = |light| {
            let mut scene = room(&wall, (108, FLOOR), &[(200, FLOOR, false)]);
            let area = [0, 0, 640, 360];
            scene.rooms.push(RoomLight { area, light });
            let mut game = Game::from_scene(scene);
            duck(&mut game.characters[1]);
            game
        };
        let know = |light| {
            let mut game = scene(light);
            game.characters[1].input.held = Input::DOWN;
            crate::guard::step(&mut game);
            let mut s = Sight::new(Mode::Round);
            // Only from the eyes: the head past the corner would see it.
            s.look(&game);
            (game.guards()[0].watching, s.marks[1].know)
        };
        assert!(know(1 << 20).0);
        assert_ne!(know(1 << 20).1, Know::Hidden);
        assert_eq!(know(0), (false, Know::Hidden));
    }

    /// Runs, turns, jumps and shoots at random in a small level with a guard on
    /// each floor. Whoever could notice the player is known, and nobody shoots
    /// without a warning of at least 18 ticks.
    #[test]
    fn no_danger_goes_untold() {
        let level = [
            GROUND,
            (Alloy, [0, 60, 130, 64]),
            (Alloy, [150, 60, 320, 64]),
            (Alloy, [90, 30, 94, 60]),
            (Alloy, [200, 64, 204, 91]),
            (Alloy, [160, 92, 172, FLOOR]),
            (Regolith, [240, 94, 252, FLOOR]),
            (Alloy, [120, 72, 124, FLOOR]),
        ];
        let shots: usize = std::thread::scope(|scope| {
            let runs = (0..8u32).map(|seed| {
                let level = &level;
                scope.spawn(move || {
                    let you = [(140, FLOOR), (60, FLOOR), (100, 60), (260, 60)][seed as usize % 4];
                    let guards = [(280, FLOOR, false), (20, 60, true), (220, 60, false)];
                    let mut scene = room(level, you, &guards);
                    scene.guards[0].patrol = (210, 300);
                    scene.guards[0].leash = (130, 310);
                    scene.guards[1].leash = (5, 120);
                    scene.guards[2].leash = (155, 300);
                    let area = [0, 0, 640, 360];
                    let light = [40, 1 << 20][seed as usize % 2];
                    scene.rooms.push(RoomLight { area, light });
                    let mut game = Game::from_scene(scene);
                    let mut s = Sight::new([Mode::Round, Mode::Aimed][seed as usize / 2 % 2]);
                    let mut n = seed.wrapping_mul(0x9e37_79b1) | 1;
                    let (mut held, mut shots) = (0, 0);
                    let mut warned = [0; 4];
                    for tick in 0..900 {
                        if tick % 18 == 0 {
                            n ^= n << 13;
                            n ^= n >> 17;
                            n ^= n << 5;
                            held = [
                                Input::RIGHT,
                                Input::LEFT,
                                0,
                                Input::DOWN,
                                Input::RIGHT | Input::JUMP,
                                Input::LEFT | Input::JUMP,
                                Input::ATTACK,
                            ][(n >> 8) as usize % 7];
                        }
                        let side = if n & 1 == 0 { 90 } else { -90 };
                        game.step(Input {
                            held,
                            aim: (side, 0),
                        });
                        s.look(&game);
                        for bolt in game.bolts().iter().flatten() {
                            if bolt.owner != 0 && bolt.fired_at + 1 == game.world().tick() {
                                shots += 1;
                                let had = warned[usize::from(bolt.owner)];
                                assert!(had >= 18, "seed {seed} tick {tick}: {had}");
                            }
                        }
                        for g in game.guards() {
                            let i = usize::from(g.character);
                            let known = s.marks[i].know != Know::Hidden;
                            assert!(known || !g.watching, "seed {seed} tick {tick}");
                            warned[i] = if known { warned[i] + 1 } else { 0 };
                        }
                    }
                    shots
                })
            });
            let runs: Vec<_> = runs.collect();
            runs.into_iter().map(|run| run.join().unwrap()).sum()
        });
        assert!(shots > 9, "{shots}");
    }

    /// Somebody who goes out of sight leaves a mark, which goes away when the
    /// player sees that nobody is there.
    #[test]
    fn the_last_seen_mark_is_kept_and_cleared() {
        let mut game = game(&[GROUND], (100, FLOOR), &[(130, FLOOR, true)]);
        let mut s = Sight::new(Mode::Round);
        s.look(&game);
        assert_eq!(s.marks[1].know, Know::Seen);
        let place = game.characters[1].position;
        // A wall comes between them, and behind it the guard walks away.
        paint(&mut game.world, &(Alloy, [115, 0, 116, FLOOR]));
        for tick in 1..15 {
            s.look(&game);
            let hidden = s.marks[1].know == Know::Hidden;
            assert_eq!(hidden, tick >= i32::from(HOLD), "{tick}");
        }
        game.characters[1].position.0 = 250 * CELL;
        s.look(&game);
        let mark = s.marks[1];
        assert_eq!((mark.know, mark.age), (Know::Hidden, 6));
        assert_eq!(mark.last.unwrap().position, place);
        let mut waited = Sight::new(Mode::Round);
        waited.marks.clone_from(&s.marks);
        // Seen from the hole on, but behind another wall.
        paint(&mut game.world, &(Alloy, [200, 0, 201, FLOOR]));
        paint(&mut game.world, &(Empty, [115, 0, 116, FLOOR]));
        for _ in 0..EMPTY {
            s.look(&game);
        }
        assert!(s.marks[1].last.is_some());
        s.look(&game);
        assert!(s.marks[1].last.is_none());
        // Nobody looks there again.
        paint(&mut game.world, &(Alloy, [115, 0, 116, FLOOR]));
        for age in 7..=FADE {
            waited.look(&game);
            assert_eq!(waited.marks[1].age, age);
        }
        assert!(waited.marks[1].last.is_some());
        waited.look(&game);
        assert!(waited.marks[1].last.is_none());
    }

    /// Steps and voices from below the floor are heard, and a guard in sight or
    /// one who stands is not marked.
    #[test]
    fn hidden_guards_are_heard() {
        let heard = |speed: i32, hidden: bool| {
            let you = if hidden { (140, 60) } else { (140, FLOOR) };
            let deck = (Alloy, [0, 60, 320, 62]);
            let mut game = game(&[GROUND, deck], you, &[(170, FLOOR, true)]);
            game.guards.list[0].patrol = (170, 170);
            let mut s = Sight::new(Mode::Round);
            let mut all = vec![];
            for _ in 0..60 {
                let body = &mut game.characters[1];
                body.velocity.0 = speed;
                body.movement.grounded = true;
                crate::guard::finish(&mut game, 0);
                s.look(&game);
                all.extend_from_slice(s.sounds());
            }
            all
        };
        assert!(heard(0, true).is_empty());
        assert!(heard(96, false).is_empty() && heard(320, false).is_empty());
        let (walk, run) = (heard(96, true), heard(320, true));
        assert_eq!((walk.len(), run.len()), (3, 5));
        assert!(
            walk.iter()
                .all(|s| s.at.1 == FLOOR && s.reach == WALK && s.voice.is_none())
        );
        assert!(run.iter().all(|s| s.reach == RUN));

        let voice = |x: i32| {
            let deck = (Alloy, [0, 60, 320, 62]);
            let mut game = game(&[GROUND, deck], (140, 60), &[(x, FLOOR, true)]);
            game.guards.list[0].mood = Mood::Alert;
            crate::guard::finish(&mut game, 1 << 1);
            let mut s = Sight::new(Mode::Round);
            s.look(&game);
            s.sounds().to_vec()
        };
        let said = voice(170);
        assert_eq!(said.len(), 1);
        assert_eq!((said[0].voice, said[0].reach), (Some(Mood::Alert), VOICE));
        assert_eq!(said[0].at, (173, FLOOR - HEIGHT));
        assert!(voice(280).is_empty(), "too far");
    }

    /// An unlit guard far off is only an outline, a lit one is clear.
    #[test]
    fn light_decides_how_clear_a_far_guard_is() {
        let detail = |light: u32, x: i32| {
            let mut scene = room(&[GROUND], (60, FLOOR), &[(x, FLOOR, true)]);
            let area = [0, 0, 640, 360];
            scene.rooms.push(RoomLight { area, light });
            let mut s = Sight::new(Mode::Round);
            s.look(&Game::from_scene(scene));
            assert_eq!(s.marks[1].know, Know::Seen);
            s.marks[1].detail
        };
        assert_eq!((detail(0, 200), detail(1 << 20, 200)), (0, 255));
        assert_eq!(detail(0, 100), 255);
        assert!((1..255).contains(&detail(0, 150)));
    }

    /// Whatever the player's sight is set to, the same input gives the same
    /// game. The recording has every attack.
    #[test]
    fn sight_never_changes_the_game_and_repeats_itself() {
        let text = include_str!("../tests/fixtures/attacks.rec");
        let recording = crate::record::Recording::decode(text).unwrap();
        let play = |mode: Option<Mode>| {
            let mut scene = scene::arena(42);
            for (i, x) in [(1, 174), (2, 210)] {
                scene
                    .guards
                    .push(Guard::new(i, (x, x + 10), (x - 30, x + 30)));
            }
            let mut game = Game::from_scene(scene);
            let mut s = Sight::new(mode.unwrap_or_default());
            let runs = recording.runs.iter();
            for input in runs.flat_map(|&(n, input)| std::iter::repeat_n(input, n as usize)) {
                game.step(input);
                if mode.is_some() {
                    s.look(&game);
                }
            }
            (game.digest(), s.digest())
        };
        // Windows made these. The same on Linux means both see alike.
        let all = [
            (Mode::Off, "3fa36eadf7c324cd"),
            (Mode::Round, "b57fb1b37abe878c"),
            (Mode::Aimed, "237642e5086d15ef"),
        ];
        std::thread::scope(|scope| {
            let alone = scope.spawn(|| play(None).0);
            let runs = all.map(|(mode, _)| scope.spawn(move || play(Some(mode))));
            let alone = alone.join().unwrap();
            for ((mode, digest), run) in all.into_iter().zip(runs) {
                let (game, sight) = run.join().unwrap();
                assert_eq!(game, alone, "{mode:?}");
                assert_eq!(format!("{sight:016x}"), digest, "{mode:?}");
            }
        });
    }

    /// A stream of falling grains in front of the eye is a steady haze, and it
    /// clears again. Without the averaging the view behind it jumps every tick.
    #[test]
    fn falling_grains_do_not_flicker() {
        let mut game = game(&[], (100, 100), &[]);
        let mut s = Sight::new(Mode::Round);
        let (mut low, mut high) = (255, 0);
        for t in 0..240 {
            for (x, y) in (0..180).flat_map(|y| (130..133).map(move |x| (x, y))) {
                let grain = t < 200 && (y + x * 2 + 5 - t % 5) % 5 == 0;
                let m = if grain { Regolith } else { Empty };
                paint(&mut game.world, &(m, [x, y, x + 1, y + 1]));
            }
            s.look(&game);
            if (60..200).contains(&t) {
                low = low.min(at(&s, 200, 90));
                high = high.max(at(&s, 200, 90));
            }
        }
        assert!(high - low < 30 && low > 60, "{low} to {high}");
        assert!(at(&s, 200, 90) > 230, "{}", at(&s, 200, 90));
        assert_eq!(game.characters[0].health, FULL_HEALTH);
    }

    /// Above the top of the world, for example.
    #[test]
    fn eyes_outside_the_world_look_in_from_its_edge() {
        for (w, h) in [(40, 30), (1, 1), (7, 50)] {
            for (x, y) in [(-4, -2), (-60, 3), (w + 9, h + 9), (3, -40), (w - 2, h)] {
                for (mode, right) in [Mode::Round, Mode::Aimed].map(|m| (m, x < 0)) {
                    let world = World::new(w as u32, h as u32, 1).unwrap();
                    let mut scene = scene::Description::new(world);
                    let you = Character::new((x * CELL, y * CELL), Loadout::default());
                    scene.characters.push(you);
                    let mut game = Game::from_scene(scene);
                    game.characters[0].input.aim = (if right { 60 } else { -60 }, 10);
                    let mut s = Sight::new(mode);
                    s.look(&game);
                    assert!(s.view().contains(&255), "{w} {h} {x} {y} {mode:?}");
                }
            }
        }
    }

    /// Everybody is known in Off. That is forgotten, and only that.
    #[test]
    fn a_new_setting_shows_at_once_and_ages_nothing() {
        let wall = (Alloy, [150, 0, 152, FLOOR]);
        let hidden = game(&[GROUND, wall], (100, FLOOR), &[(200, FLOOR, true)]);
        let mut s = Sight::new(Mode::Off);
        s.look(&hidden);
        assert!(s.marks()[1].last.is_some());
        s.set(Mode::Round);
        s.look(&hidden);
        assert!(s.marks()[1].know == Know::Hidden && s.marks()[1].last.is_none());

        // Seen, and then behind a new wall for 30 ticks.
        let open = game(&[GROUND], (100, FLOOR), &[(200, FLOOR, true)]);
        let mut s = Sight::new(Mode::Round);
        s.look(&open);
        (0..30).for_each(|_| s.look(&hidden));
        let age = s.marks()[1].age;
        assert!(age > 15 && s.marks()[1].last.is_some());
        s.set(Mode::Aimed);
        s.look(&hidden);
        assert_eq!(s.marks()[1].age, age);
        s.look(&hidden);
        assert_eq!(s.marks()[1].age, age + 1);
        // Nobody stays for ten ticks when the setting hides them.
        let mut behind = game(&[GROUND], (100, FLOOR), &[(200, FLOOR, true)]);
        behind.characters[0].input.aim = (-60, 0);
        let mut s = Sight::new(Mode::Round);
        s.look(&behind);
        assert!(s.marks()[1].know == Know::Seen);
        s.set(Mode::Aimed);
        s.look(&behind);
        assert!(s.marks()[1].know == Know::Hidden);
    }
}
