//! Sparks, smoke and rain. They read the game and never change it. All of it
//! follows from the seed and the ticks played, so a replay looks the same.
use crate::art::{self, hash};
use crate::sprite::{in_body, off_plate, passes, plate_at_muzzle, plated};
use game::{CELL, Character, Game, WIDTH, items};
use sim::Material::{self, *};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A lit square, for sparks and drops.
    Spark,
    /// A round spot that fades outwards, for flames.
    Glow,
    /// Shines on what is around it, but is not seen itself. The other kinds
    /// give no light. What the rules do not know must stay so weak that a
    /// hidden place does not look lit.
    Light,
    /// Lit by the room instead of shining. The number from 0 to 1 picks its
    /// shape.
    Smoke(f32),
}

/// One particle, in art pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub kind: Kind,
    pub at: (f32, f32),
    /// Half its width.
    pub half: f32,
    /// Red, green, blue and strength. Above 1 it also glows.
    pub colour: [f32; 4],
}

type Point = (f32, f32);
type Colour = [f32; 3];
/// Where the two flames of a jetpack start, and the way they go.
pub type Jet = [(Point, Point); 2];

/// Art pixels of the only size that the new look draws.
const SIZE: (i32, i32) = (640, 360);
/// Most pieces in the air. Weather leaves room for the action.
const MOST: usize = 1500;
const WEATHER: usize = 900;
const MOTES: usize = 90;
/// Ticks of weather before the first one, so that it already rains.
const WARM: u32 = 120;

const HOT: Colour = [2.4, 1.1, 0.35];
const WHITE_HOT: Colour = [2.6, 2.1, 1.5];

#[derive(Clone, Copy, PartialEq)]
enum What {
    Flame,
    Smoke,
    Mist,
    Spark,
    Drop,
    Rain,
    Mote,
}

#[derive(Clone, Copy)]
struct Bit {
    what: What,
    at: Point,
    speed: Point,
    age: f32,
    life: f32,
    size: f32,
    colour: Colour,
    shape: f32,
}

/// What a character did before the tick.
struct Seen {
    submerged: bool,
    grounded: bool,
    alive: bool,
    fall: i32,
    /// Of the gun.
    cooldown: u8,
}

#[derive(Default)]
pub struct Effects {
    dots: Vec<Dot>,
    bits: Vec<Bit>,
    seen: Vec<Seen>,
    /// Where each bolt would strike terrain in this tick, or a chest plate, and
    /// then the side its sparks fly to.
    strikes: Vec<Option<(Point, Option<f32>)>>,
    splashes: Vec<Point>,
    seed: u32,
    /// Ticks since the start, and random numbers drawn in this one.
    clock: u32,
    drawn: i32,
}

impl Effects {
    /// Call right before `Game::step`.
    pub fn before(&mut self, game: &Game) {
        self.seen.clear();
        self.seen.extend(game.characters().iter().map(|c| Seen {
            submerged: c.movement.submerged,
            grounded: c.movement.grounded,
            alive: c.health != 0,
            fall: c.velocity.1,
            cooldown: c.gun_cooldown,
        }));
        self.strikes.clear();
        self.strikes.extend(game.bolts().iter().map(|bolt| {
            let bolt = bolt.as_ref()?;
            let at = (art(bolt.position.0), art(bolt.position.1));
            let speed = (art(bolt.velocity.0), art(bolt.velocity.1));
            strike(game, bolt.owner.into(), at, speed)
        }));
    }

    /// Call right after `Game::step`. `jet` tells for each character where the
    /// sprite's jetpack burns, if it has one and it is on.
    pub fn after(&mut self, game: &Game, jet: impl Fn(usize, &Character) -> Option<Jet>) {
        let world = game.world();
        // Other sizes keep the plain look, which has no particles.
        if (2 * world.width() as i32, 2 * world.height() as i32) != SIZE {
            return;
        }
        if self.clock == 0 {
            self.seed = (world.seed() ^ world.seed() >> 32) as u32;
            for _ in 0..WARM {
                self.tick();
                self.weather(game);
                self.fly(game);
            }
        }
        self.tick();
        self.shots(game);
        for (i, c) in game.characters().iter().enumerate() {
            if c.health != 0 {
                self.character(game, i, c);
                if let Some(jet) = jet(i, c) {
                    self.jet(c, jet);
                }
            }
        }
        self.weather(game);
        self.fly(game);
        self.show();
    }

    /// The action first and the weather last, so that the weather goes first
    /// if there are too many.
    pub fn dots(&self) -> &[Dot] {
        &self.dots
    }

    fn tick(&mut self) {
        self.clock = self.clock.wrapping_add(1).max(1);
        self.drawn = 0;
    }
    /// Random from 0 to 1.
    fn r(&mut self) -> f32 {
        self.drawn += 1;
        hash(self.drawn, self.clock as i32, self.seed)
    }
    /// Random from -1 to 1.
    fn s(&mut self) -> f32 {
        self.r() * 2.0 - 1.0
    }

    fn add(&mut self, what: What, at: Point, speed: Point, life: f32, size: f32, colour: Colour) {
        let most = match what {
            What::Rain | What::Mote => WEATHER,
            _ => MOST,
        };
        if self.bits.len() < most {
            let shape = self.r();
            self.bits.push(Bit {
                what,
                at,
                speed,
                age: 0.0,
                life,
                size,
                colour,
                shape,
            });
        }
    }

    /// Sparks at muzzles and where bolts struck terrain.
    fn shots(&mut self, game: &Game) {
        let tick = game.world().tick();
        for bolt in game.bolts().iter().flatten() {
            if bolt.fired_at + 1 != tick {
                continue;
            }
            let (x, y) = (art(bolt.velocity.0), art(bolt.velocity.1));
            let long = x.hypot(y).max(0.1);
            let at = (art(bolt.position.0) - x, art(bolt.position.1) - y);
            // From the muzzle, not from inside the body.
            let at = (at.0 + x / long * 14.0, at.1 + y / long * 14.0);
            let pellets = items::GUNS
                .get(usize::from(bolt.gun))
                .map_or(1, |g| g.pellets.max(1));
            for _ in 0..(6 / pellets).max(1) {
                let (a, b) = (self.s(), self.r());
                let speed = (x / long * 2.5 * b + a * 0.8, y / long * 2.5 * b - 0.6 * b);
                self.add(What::Spark, at, speed, 14.0 + 10.0 * b, 0.5, HOT);
            }
        }
        for (i, c) in game.characters().iter().enumerate() {
            // Too close for a bolt to show before it is gone.
            if self
                .seen
                .get(i)
                .is_some_and(|s| c.gun_cooldown > s.cooldown)
                && let Some(((x, y), side)) = plate_at_muzzle(game, c)
            {
                self.plate((2.0 * x as f32 + 1.0, 2.0 * y as f32 + 1.0), side as f32);
            }
        }
        for i in 0..self.strikes.len() {
            let gone = game.bolts().get(i).is_none_or(Option::is_none);
            let Some((at, plate)) = self.strikes[i].filter(|_| gone) else {
                continue;
            };
            if let Some(side) = plate {
                self.plate(at, side);
                continue;
            }
            self.add(What::Flame, at, (0.0, 0.0), 7.0, 6.0, [2.4, 1.3, 0.5]);
            for _ in 0..12 {
                let (a, b, life) = (self.s(), self.s(), self.r());
                let speed = (a * 1.7, b * 1.4 - 0.7);
                self.add(What::Spark, at, speed, 26.0 + 24.0 * life, 0.5, HOT);
            }
        }
    }

    /// White and back at the shooter, so it looks like no other hit.
    fn plate(&mut self, at: Point, side: f32) {
        self.add(What::Flame, at, (0.0, 0.0), 6.0, 5.0, [2.2, 2.2, 2.4]);
        for _ in 0..18 {
            let (a, b, life) = (self.r(), self.s(), self.r());
            let speed = (side * (0.8 + 2.4 * a), b * 1.8 - 0.6);
            let white = [2.4, 2.2, 1.6];
            self.add(What::Spark, at, speed, 22.0 + 20.0 * life, 0.5, white);
        }
    }

    fn character(&mut self, game: &Game, i: usize, c: &Character) {
        let (left, feet) = (
            art(c.position.0),
            art(c.position.1) + 2.0 * c.height() as f32,
        );
        let middle = left + WIDTH as f32;
        let speed = (art(c.velocity.0), art(c.velocity.1));
        let Some(seen) = self.seen.get(i).filter(|s| s.alive) else {
            return;
        };
        let fall = art(seen.fall);
        let landed = c.movement.grounded && !seen.grounded;
        if c.movement.submerged && !seen.submerged && fall > 1.2 {
            let colour = match material(game, (middle, feet - 1.0)) {
                Acid => [0.35, 1.0, 0.1],
                _ => [0.25, 0.55, 0.75],
            };
            for _ in 0..34 {
                let (a, b) = (self.s(), self.r());
                let up = -1.2 - 2.6 * b * (1.2 - a.abs());
                let at = (middle + a * 9.0, feet - 16.0);
                self.add(What::Drop, at, (a * 1.9, up), 70.0, 0.5, colour);
            }
        }
        let running = c.movement.grounded && speed.0.abs() > 1.2;
        let steps = if landed && fall > 3.0 {
            8
        } else {
            usize::from(running && self.clock.is_multiple_of(5))
        };
        for _ in 0..steps {
            // Boots kick up dust.
            let (a, b) = (self.s(), self.r());
            let dusty = material(game, (middle, feet + 1.0)) == Regolith;
            let (size, colour) = if dusty {
                (4.5, [0.55, 0.36, 0.24])
            } else {
                (3.0, [0.20, 0.20, 0.24])
            };
            let wide = if landed { 0.8 } else { 0.1 };
            let speed = (-speed.0 * 0.15 + a * wide, -0.15 - 0.2 * b);
            let at = (middle + a * 3.0, feet - 1.0);
            self.add(What::Smoke, at, speed, 26.0 + 14.0 * b, size, colour);
        }
    }

    /// Fire, sparks and smoke below a jetpack. Its light is in the game's list.
    fn jet(&mut self, c: &Character, jet: Jet) {
        let speed = (art(c.velocity.0), art(c.velocity.1));
        let hot = if c.loadout.outfit == 0 {
            [1.9, 0.75, 0.28]
        } else {
            [0.35, 1.5, 1.5]
        };
        for (at, way) in jet {
            for _ in 0..2 {
                let (a, b, c, life) = (self.s(), self.r(), self.s(), self.r());
                let fast = 2.2 + 1.7 * b;
                let push = (
                    way.0 * fast + a * 0.35 + speed.0 * 0.5,
                    way.1 * fast + speed.1 * 0.5,
                );
                let from = (at.0 + way.0 * b * 3.0 + c * 0.6, at.1 + way.1 * b * 3.0);
                self.add(What::Flame, from, push, 6.0 + 8.0 * life, 2.2, hot);
            }
            self.add(What::Flame, at, speed, 2.0, 2.6, WHITE_HOT);
        }
        let (at, way) = jet[0];
        if self.clock.is_multiple_of(2) {
            let (a, b) = (self.s(), self.r());
            let from = (at.0 + way.0 * 14.0, at.1 + way.1 * 14.0);
            let push = (a * 0.5, 1.3 + b);
            let grey = [0.34, 0.30, 0.36];
            self.add(What::Smoke, from, push, 50.0 + 40.0 * b, 5.0, grey);
        }
        if self.clock.is_multiple_of(3) {
            let (a, b) = (self.s(), self.r());
            let colour = hot.map(|c| c * 1.5);
            self.add(
                What::Spark,
                at,
                (a * 1.2, 3.0 + b),
                20.0 + 20.0 * b,
                0.5,
                colour,
            );
        }
    }

    /// What goes on without anybody: rain, dust in the air, fumes, a leaking
    /// pipe and a torn cable.
    fn weather(&mut self, game: &Game) {
        let setting = art::setting(game);
        let rain = if setting.indoors < SIZE.0 { 4 } else { 0 };
        for _ in 0..rain {
            // It blows to the left, so some of it starts outside.
            let x = setting.indoors as f32 + self.r() * 550.0;
            let fast = 5.0 + 1.6 * self.r();
            let colour = [0.10, 0.12, 0.17];
            self.add(
                What::Rain,
                (x, -4.0),
                (-0.16 * fast, fast),
                120.0,
                0.5,
                colour,
            );
        }
        let motes = self.bits.iter().filter(|b| b.what == What::Mote).count();
        for _ in motes..MOTES {
            let at = (self.r() * SIZE.0 as f32, self.r() * 306.0);
            let life = 300.0 + 500.0 * self.r();
            self.add(What::Mote, at, (0.0, 0.0), life, 0.5, [0.22, 0.22, 0.26]);
        }
        if self.clock.is_multiple_of(3) {
            // Look down one column, and let acid there give off fumes.
            let x = self.r() * SIZE.0 as f32;
            let surface = (1..SIZE.1 / 2).find(|&y| {
                let is = |y: i32| material(game, (x, 2.0 * y as f32));
                is(y) == Acid && is(y - 1) == Empty
            });
            if let Some(y) = surface {
                let (a, b) = (self.s(), self.r());
                let at = (x, 2.0 * y as f32 - 2.0);
                let push = (a * 0.1, -0.22 - 0.2 * b);
                let colour = [0.24, 0.46, 0.10];
                self.add(What::Mist, at, push, 90.0 + 50.0 * b, 6.0, colour);
            }
        }
        let point = |(x, y): (i32, i32)| (x as f32, y as f32);
        let leaking = self.clock % 520 < 160 && self.clock.is_multiple_of(4);
        if let Some(leak) = setting.leak.map(point)
            && leaking
            && material(game, leak) == Empty
        {
            let (a, b) = (self.s(), self.r());
            let push = (a * 0.15, -0.6 - 0.5 * b);
            let grey = [0.55, 0.58, 0.66];
            self.add(What::Smoke, leak, push, 100.0 + 60.0 * b, 6.0, grey);
        }
        let burst = self.clock % 24 < 5 && hash((self.clock / 24) as i32, 3, self.seed) > 0.72;
        if let Some(at) = setting.torn.map(point)
            && burst
            && material(game, at) == Empty
        {
            for _ in 0..6 {
                let (a, b) = (self.s(), self.r());
                let push = (a * 1.7, 0.4 - 1.5 * b);
                let blue = [1.6, 1.9, 2.6];
                self.add(What::Spark, at, push, 45.0 + 45.0 * b, 0.5, blue);
            }
            self.add(What::Flame, at, (0.0, 0.0), 3.0, 9.0, [0.7, 0.9, 1.6]);
        }
    }

    /// Move everything, and let it bounce, spread or splash.
    fn fly(&mut self, game: &Game) {
        for d in &mut self.bits {
            d.age += 1.0;
            match d.what {
                What::Flame => d.speed = (d.speed.0 * 0.93, d.speed.1 * 0.93),
                What::Smoke | What::Mist => {
                    d.speed.0 = d.speed.0 * 0.96 + (d.shape - 0.5) * 0.012;
                    d.speed.1 = d.speed.1 * 0.96 - 0.012;
                }
                What::Spark | What::Drop => d.speed.1 += 0.085,
                What::Mote => {
                    let t = d.age * 0.02 + d.shape * 40.0;
                    d.speed = (0.10 * t.sin() - 0.04, 0.05 * (t * 1.7).cos() + 0.02);
                }
                What::Rain => {}
            }
            let next = (d.at.0 + d.speed.0, d.at.1 + d.speed.1);
            // Rain falls faster than thin platforms are thick.
            let steps = if d.what == What::Rain { 4 } else { 1 };
            let hit = (1..=steps).any(|i| {
                let k = i as f32 / steps as f32;
                let at = (d.at.0 + d.speed.0 * k, d.at.1 + d.speed.1 * k);
                at.1 > 0.0 && blocks(material(game, at))
            });
            if !hit {
                d.at = next;
                continue;
            }
            match d.what {
                What::Spark if d.age > 2.0 => {
                    if blocks(material(game, (next.0, d.at.1))) {
                        d.speed.0 *= -0.5;
                    } else {
                        d.speed.1 *= -0.42;
                    }
                    d.age += 6.0;
                }
                What::Rain => {
                    self.splashes.push(d.at);
                    d.age = d.life;
                }
                What::Drop if d.speed.1 > 0.0 => d.age = d.life,
                // Exhaust spreads along what it hits.
                What::Flame => {
                    d.speed.0 += (d.shape - 0.5) * 2.4;
                    d.speed.1 *= -0.15;
                }
                What::Smoke | What::Mist => {
                    d.speed.0 += (d.shape - 0.5) * 0.5;
                    d.speed.1 *= -0.1;
                    d.age += d.age / d.life;
                }
                What::Spark | What::Drop | What::Mote => d.at = next,
            }
        }
        for i in 0..self.splashes.len() {
            let (x, y) = self.splashes[i];
            let (a, b) = (self.s(), self.r());
            let push = (a * 0.6, -0.4 - 0.5 * b);
            let colour = [0.16, 0.19, 0.26];
            self.add(What::Drop, (x, y - 1.0), push, 14.0, 0.5, colour);
        }
        self.splashes.clear();
        let wide = -20.0..SIZE.0 as f32 + 80.0;
        self.bits
            .retain(|d| d.age < d.life && wide.contains(&d.at.0) && d.at.1 < SIZE.1 as f32);
    }

    fn show(&mut self) {
        self.dots.clear();
        let weather = |b: &&Bit| matches!(b.what, What::Rain | What::Mote);
        let action = self.bits.iter().filter(|b| !weather(b));
        for bit in action.chain(self.bits.iter().filter(weather)) {
            bit.show(&mut self.dots);
        }
    }
}

impl Bit {
    fn show(&self, dots: &mut Vec<Dot>) {
        let k = self.age / self.life;
        let left = 1.0 - k;
        let (kind, half, strength) = match self.what {
            What::Smoke => (
                Kind::Smoke(self.shape),
                self.size * (0.7 + 2.0 * k),
                0.62 * left * (k * 9.0).min(1.0),
            ),
            What::Mist => (
                Kind::Smoke(self.shape),
                self.size * (0.8 + 1.8 * k),
                0.34 * left * (k * 6.0).min(1.0),
            ),
            What::Flame => (Kind::Glow, self.size * (1.1 - 0.75 * k), left.powf(1.4)),
            What::Mote => (
                Kind::Spark,
                self.size,
                0.5 * (std::f32::consts::PI * k).sin(),
            ),
            What::Spark | What::Drop | What::Rain => (Kind::Spark, self.size, 1.0 - k * k),
        };
        let [r, g, b] = self.colour;
        // Flames cool from white to red.
        let colour = if self.what == What::Flame {
            [
                r * (0.35 + 0.65 * left),
                g * left * left.max(0.4),
                b * left * left,
            ]
        } else {
            self.colour
        };
        // Streaks for what moves fast.
        let (steps, gap) = match self.what {
            What::Rain => (7, 1.0 / self.speed.0.hypot(self.speed.1).max(1.0)),
            What::Spark => (3, 0.4),
            _ => (1, 0.0),
        };
        for i in 0..steps {
            let back = i as f32 * gap;
            let at = (
                self.at.0 - self.speed.0 * back,
                self.at.1 - self.speed.1 * back,
            );
            let at = if kind == Kind::Spark {
                (at.0.floor() + 0.5, at.1.floor() + 0.5)
            } else {
                at
            };
            dots.push(Dot {
                kind,
                at,
                half,
                colour: [
                    colour[0],
                    colour[1],
                    colour[2],
                    strength * (1.0 - i as f32 / steps as f32),
                ],
            });
        }
    }
}

/// Art pixels from the game's units.
fn art(v: i32) -> f32 {
    v as f32 * 2.0 / CELL as f32
}

/// The cell at an art pixel. Outside the world there is nothing.
fn material(game: &Game, (x, y): Point) -> Material {
    let cell = |v: f32| (v / 2.0).floor() as i32;
    let (Ok(x), Ok(y)) = (u32::try_from(cell(x)), u32::try_from(cell(y))) else {
        return Empty;
    };
    game.world().get(x, y).map_or(Empty, |c| c.material)
}

fn blocks(m: Material) -> bool {
    !matches!(m, Empty | Steam | Plasma)
}

/// The last free place before terrain or a chest plate on a bolt's next stretch,
/// and for a plate the side its sparks fly to. Nothing for any other body.
fn strike(game: &Game, owner: usize, from: Point, speed: Point) -> Option<(Point, Option<f32>)> {
    let steps = speed.0.hypot(speed.1).ceil().max(1.0);
    let at = |i: i32| {
        let k = i as f32 / steps;
        (from.0 + speed.0 * k, from.1 + speed.1 * k)
    };
    // `signum` of 0.0 is 1.0.
    let way = if speed.0 == 0.0 {
        0
    } else {
        speed.0.signum() as i32
    };
    for i in 0..=steps as i32 {
        let before = at((i - 1).max(0));
        if blocks(material(game, at(i))) {
            return Some((before, None));
        }
        let cell = |v: f32| (v / 2.0).floor() as i32;
        let place = (cell(at(i).0), cell(at(i).1));
        let mut everyone = game.characters().iter().enumerate();
        let body =
            everyone.find(|(j, c)| !passes(game, owner, *j) && c.health != 0 && in_body(c, place));
        if let Some((_, c)) = body {
            return plated(c, way).then(|| (before, Some(off_plate(c, way) as f32)));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{Input, Loadout, record::Recording, scene::Description};
    use sim::{Cell, World};

    fn attacks() -> Vec<Input> {
        let text = include_str!("../../game/tests/fixtures/attacks.rec");
        let runs = Recording::decode(text).unwrap().runs;
        runs.into_iter()
            .flat_map(|(n, input)| std::iter::repeat_n(input, n as usize))
            .collect()
    }

    fn step(game: &mut Game, effects: &mut Effects, input: Input) {
        effects.before(game);
        game.step(input);
        effects.after(game, jet);
    }

    /// Flames that go straight down from the middle of a character's back.
    fn jet(_: usize, c: &Character) -> Option<Jet> {
        let at = (art(c.position.0), art(c.position.1) + 7.0);
        c.movement.jet.then_some([(at, (0.0, 1.0)); 2])
    }

    fn count(effects: &Effects, what: What) -> usize {
        effects.bits.iter().filter(|b| b.what == what).count()
    }

    #[test]
    fn effects_change_no_digest_and_a_replay_looks_the_same() {
        let (mut bare, mut game) = (Game::arena(42), Game::arena(42));
        let (mut effects, mut twin) = (Effects::default(), Effects::default());
        let mut most = 0;
        for (tick, input) in attacks().into_iter().enumerate() {
            bare.step(input);
            twin.before(&game);
            step(&mut game, &mut effects, input);
            twin.after(&game, jet);
            // Working out a digest takes longer than a tick.
            if tick % 50 == 0 {
                assert_eq!(bare.digest(), game.digest(), "{tick}");
            }
            let dots = effects.dots();
            assert!(dots == twin.dots(), "{tick}");
            most = most.max(dots.len());
            for dot in dots {
                assert!(dot.kind != Kind::Light, "only the game's list gives light");
                assert!(dot.half > 0.0 && dot.at.0.is_finite() && dot.at.1.is_finite());
                assert!(dot.colour.iter().all(|c| (0.0..10.0).contains(c)));
            }
        }
        assert_eq!(bare.digest(), game.digest());
        assert!((800..4000).contains(&most), "{most}");
        // Another seed has other weather.
        let first = |seed| {
            let mut effects = Effects::default();
            step(&mut Game::arena(seed), &mut effects, Input::default());
            effects
        };
        assert!(first(7).dots() != first(42).dots());
    }

    /// If there is no room for all, the last ones are left out.
    #[test]
    fn the_weather_comes_after_the_action() {
        let mut effects = Effects::default();
        let speed = (0.0, 5.0);
        for what in [What::Rain, What::Mote, What::Spark, What::Smoke] {
            effects.add(what, (300.0, 50.0), speed, 100.0, 0.5, [0.1; 3]);
        }
        effects.show();
        let kinds: Vec<_> = effects.dots().iter().map(|d| d.colour[3]).collect();
        // Three dots of a spark, one of smoke, seven of rain and one mote.
        assert_eq!(kinds.len(), 12);
        assert!(matches!(effects.dots()[3].kind, Kind::Smoke(_)));
        for _ in 0..2 * MOST {
            effects.add(What::Rain, (300.0, 50.0), speed, 100.0, 0.5, [0.1; 3]);
        }
        assert_eq!(effects.bits.len(), WEATHER, "room is left for the action");
    }

    #[test]
    fn rain_falls_from_the_first_tick_and_stays_out_of_the_dry() {
        let (mut game, mut effects) = (Game::arena(42), Effects::default());
        for _ in 0..200 {
            step(&mut game, &mut effects, Input::default());
            assert!(count(&effects, What::Rain) > 50);
            for drop in effects.bits.iter().filter(|b| b.what == What::Rain) {
                // The wind carries it a little way in.
                assert!(drop.at.0 > art::setting(&game).indoors as f32 - 60.0);
                assert!(!blocks(material(&game, drop.at)));
                // Dry below the platform at 92 to 142, but for the wind.
                let (x, y) = drop.at;
                assert!(!((190.0..260.0).contains(&x) && (72.0..130.0).contains(&y)));
            }
        }
    }

    /// One character in an empty world with a pool below it.
    fn over(material: Material) -> Game {
        let mut world = World::new(320, 180, 42).unwrap();
        for (x, y) in (100..200).flat_map(|x| (120..180).map(move |y| (x, y))) {
            world.set(x, y, Cell::new(material)).unwrap();
        }
        Game::from_scene(Description {
            characters: vec![Character::new((150 * CELL, 60 * CELL), Loadout::default())],
            ..Description::new(world)
        })
    }

    #[test]
    fn shots_jets_landings_and_dives_show() {
        let (mut game, mut effects) = (over(Alloy), Effects::default());
        let fire = Input {
            held: Input::ATTACK,
            aim: (0, 100),
        };
        let mut flames = 0;
        for _ in 0..12 {
            step(&mut game, &mut effects, fire);
            flames = flames.max(count(&effects, What::Flame));
        }
        assert_eq!(flames, 1, "one flash where the shot struck");
        assert!(count(&effects, What::Spark) >= 12);

        let up = Input {
            held: Input::JUMP,
            aim: (100, 0),
        };
        (0..40).for_each(|_| step(&mut game, &mut effects, up));
        assert!(game.characters()[0].movement.jet && count(&effects, What::Flame) > 30);

        let smoke = |effects: &Effects| count(effects, What::Smoke);
        let mut most = (0, 0);
        for _ in 0..300 {
            let old = smoke(&effects);
            step(&mut game, &mut effects, Input::default());
            most = most.max((smoke(&effects).saturating_sub(old), old));
        }
        assert!(game.characters()[0].movement.grounded && most.0 >= 6);

        let (mut game, mut effects) = (over(Coolant), Effects::default());
        let mut drops = 0;
        for _ in 0..120 {
            let old = count(&effects, What::Drop);
            step(&mut game, &mut effects, Input::default());
            drops = drops.max(count(&effects, What::Drop).saturating_sub(old));
        }
        assert!(drops > 20, "{drops}");
    }

    /// The sparks of a chest plate fly back.
    #[test]
    fn a_chest_plate_throws_sparks_back() {
        // From afar, and so close that no bolt shows.
        for x in [140, 109] {
            sparks_fly_back_from(x);
        }
    }

    /// From straight above on a guard who looks right.
    #[test]
    fn a_plate_hit_from_above_throws_sparks_too() {
        let mut scene = Description::new(World::new(320, 180, 42).unwrap());
        let guard = Character::new((140 * CELL, 60 * CELL), items::GUARD);
        scene.characters = vec![Character::new((0, 0), Loadout::default()), guard];
        let game = Game::from_scene(scene);
        let (_, side) = strike(&game, 0, (286.0, 100.0), (0.0, 40.0)).unwrap();
        assert_eq!(side, Some(1.0));
    }

    /// The bolts of guards fly through other guards.
    #[test]
    fn no_sparks_between_guards() {
        let body = |x: i32| Character::new((x * CELL, 60 * CELL), items::GUARD);
        let hit = |guards: &[u8]| {
            let mut scene = Description::new(World::new(320, 180, 42).unwrap());
            scene.characters = vec![body(20), body(100), body(140)];
            scene.characters[2].facing_right = false;
            let guard = |i: &u8| game::Guard::new(*i, (100, 100), (100, 100));
            scene.guards = guards.iter().map(guard).collect();
            let game = Game::from_scene(scene);
            strike(&game, 1, (260.0, 130.0), (40.0, 0.0))
        };
        assert!(hit(&[2]).is_some());
        assert_eq!(hit(&[1, 2]), None);
    }

    fn sparks_fly_back_from(x: i32) {
        let world = World::new(320, 180, 42).unwrap();
        let mut scene = Description::new(world);
        let body = |x: i32, loadout| Character::new((x * CELL, 60 * CELL), loadout);
        scene.characters = vec![body(100, Loadout::default()), body(x, items::GUARD)];
        scene.characters[1].facing_right = false;
        let (mut game, mut effects) = (Game::from_scene(scene), Effects::default());
        for tick in 0..12 {
            let old = count(&effects, What::Spark);
            let held = if tick == 0 { Input::ATTACK } else { 0 };
            step(
                &mut game,
                &mut effects,
                Input {
                    held,
                    aim: (100, 0),
                },
            );
            // More than those at the muzzle.
            if count(&effects, What::Spark) >= old + 18 {
                let sparks = effects.bits.iter().filter(|b| b.what == What::Spark);
                let new: Vec<_> = sparks.rev().take(18).collect();
                let edge = 2.0 * x as f32 + 2.0;
                assert!(new.iter().all(|b| b.speed.0 < 0.0 && b.at.0 < edge));
                return;
            }
        }
        panic!("no sparks");
    }

    #[test]
    fn worlds_of_another_size_have_none() {
        let mut effects = Effects::default();
        let mut game = Game::without_player(sim::scene::chamber(42));
        step(&mut game, &mut effects, Input::default());
        assert!(effects.dots().is_empty());
    }
}
