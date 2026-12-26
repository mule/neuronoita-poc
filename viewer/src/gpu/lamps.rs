//! Which lamps throw sharp shadows, and how strong the kinds of light are
//! against each other. All of it comes from the game's lists. Nothing here
//! touches the graphics card.
use game::{CELL, Character, Game, MAX_CHARACTERS, light};
use sim::Material;

/// Lamps with sharp shadows in one picture.
pub const LAMPS: usize = 8;
/// Rows of numbers that the shaders read for each of them.
pub const ROWS: usize = 4;
/// A lamp up to this many art pixels long is small enough for sharp shadows.
/// Signs and tubes stay soft, as large lamps are.
const SMALL: i32 = 16;
/// Ticks in which a lamp changes between sharp and soft.
const FADE: f32 = 12.0;
/// A waiting lamp takes a place only if it is this much stronger. Otherwise two
/// equal ones would take turns.
const LEAD: f32 = 1.4;
/// Up to this view the picture shows nothing of a place. See `SEE`.
pub const UNSEEN: u8 = 12;

/// How strong shadows look. Only the picture knows of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Contrast {
    Soft,
    #[default]
    Clear,
    Dramatic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    /// Share of light that surfaces send back.
    pub bounce: f32,
    /// What the wall behind gives back, for each pixel that light travels.
    pub wall: f32,
    /// Light that is there without any lamp.
    pub base: f32,
    /// Signs, tubes, acid and all that bounces.
    pub soft: f32,
    /// The lamps with sharp shadows.
    pub sharp: f32,
    /// How much of their light bounces. It fills in the very shadows that they
    /// throw, so it is less than for the signs.
    pub echo: f32,
}

impl Contrast {
    pub const ALL: [Self; 3] = [Self::Soft, Self::Clear, Self::Dramatic];

    /// The numbers of the light test that the owner approved. Only Soft has a
    /// smaller `echo`, 0.35 instead of 1: a torch's full bounce lit places that
    /// the rules call hidden.
    pub fn balance(self) -> Balance {
        let [bounce, wall, base, soft, sharp, echo] = match self {
            Self::Soft => [1.5, 0.0045, 1.0, 1.0, 1.0, 0.35],
            Self::Clear => [1.5, 0.0040, 0.7, 1.0, 1.2, 0.12],
            Self::Dramatic => [1.0, 0.0020, 0.3, 0.75, 1.4, 0.06],
        };
        Balance {
            bounce,
            wall,
            base,
            soft,
            sharp,
            echo,
        }
    }
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 3]
    }
}

/// How finely light is worked out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Quality {
    Low,
    #[default]
    Mid,
    High,
}

impl Quality {
    pub const ALL: [Self; 3] = [Self::Low, Self::Mid, Self::High];

    /// None for a word that is no quality.
    pub fn named(name: &str) -> Option<Self> {
        let i = ["low", "mid", "high"].iter().position(|n| *n == name)?;
        Some(Self::ALL[i])
    }
    /// Halvings of the picture with one point of light for each pixel.
    pub fn coarse(self) -> usize {
        usize::from(self == Self::Low)
    }
    /// How many levels finer than their steps long rays look, and their most
    /// steps.
    pub fn steps(self) -> (usize, f32) {
        if self == Self::High {
            (2, 96.0)
        } else {
            (1, 48.0)
        }
    }
    /// Rays to each sharp lamp.
    pub fn rays(self) -> f32 {
        [2.0, 4.0, 8.0][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    /// Its place in `Game::lamps`.
    Lamp(usize),
    Torch(usize),
    Flash(usize),
    Jet(usize),
}

/// One small lamp in art pixels, which are the rules' half cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    pub key: Key,
    pub at: (f32, f32),
    /// Where a torch points, with length 1.
    pub way: Option<(f32, f32)>,
    /// Mean light one pixel away, for each colour. It falls with distance.
    pub light: [f32; 3],
    /// Light all round, as a share of the beam.
    pub spill: f32,
    /// Half its width. Larger lamps have softer shadows.
    radius: f32,
    /// How far it hangs from the wall behind. Figures reach 7 pixels out.
    depth: f32,
    /// How bright the lamp's own colour is, as the rules weigh it.
    hue: f32,
}

impl Small {
    pub fn is_fixed(&self) -> bool {
        matches!(self.key, Key::Lamp(_))
    }
    /// The character who has it.
    pub fn owner(&self) -> Option<usize> {
        match self.key {
            Key::Lamp(_) => None,
            Key::Torch(i) | Key::Flash(i) | Key::Jet(i) => Some(i),
        }
    }

    /// Does its light fall straight on an open place that the player sees? `view`
    /// has four bytes for each cell, the first is the view. It walks from cell to
    /// cell as `WALK` does, on lines to all around, until one gets there.
    pub fn reaches(&self, world: &sim::World, view: &[u8]) -> bool {
        let (w, h) = (world.width() as i32, world.height() as i32);
        let (cells, view) = (world.cells(), view.as_chunks::<4>().0);
        let from = (self.at.0 / 2.0, self.at.1 / 2.0);
        let start = (from.0.floor() as i32, from.1.floor() as i32);
        // The strongest that any contrast makes it.
        let power = grey(self.light) * 1.2;
        let edge = game::light::CONE;
        let edge = (edge.0 as f32 / 1024.0, edge.1 as f32 / 1024.0);
        let weak = |(x, y): (i32, i32), left: f32| {
            let v = (
                2.0 * (x as f32 + 0.5 - from.0),
                2.0 * (y as f32 + 0.5 - from.1),
            );
            let far = v.0.hypot(v.1);
            let beam = self.way.map_or(1.0, |way| {
                let along = (v.0 * way.0 + v.1 * way.1) / far.max(0.01);
                ((along - edge.1) / (edge.0 - edge.1)).clamp(0.0, 1.0) + self.spill
            });
            power * left * beam < super::FAINT * (far * far + 16.0).sqrt()
        };
        let line = |to: (i32, i32)| {
            let d = (to.0 as f32 + 0.5 - from.0, to.1 as f32 + 0.5 - from.1);
            let step = (d.0.signum() as i32, d.1.signum() as i32);
            let slow = (1.0 / d.0.abs().max(1e-5), 1.0 / d.1.abs().max(1e-5));
            let part = |v: f32, d: f32| if d > 0.0 { 1.0 - v.fract() } else { v.fract() };
            let mut next = (part(from.0, d.0) * slow.0, part(from.1, d.1) * slow.1);
            let (mut at, mut left) = (start, 1.0);
            while (0..w).contains(&at.0) && (0..h).contains(&at.1) {
                let i = (at.1 * w + at.0) as usize;
                match cells[i].material {
                    Material::Alloy => return false,
                    Material::Regolith => left *= 0.3,
                    _ if view[i][0] > UNSEEN && !weak(at, left) => return true,
                    _ => {}
                }
                if left < 0.01 || at == to {
                    return false;
                }
                if next.0 < next.1 {
                    (at.0, next.0) = (at.0 + step.0, next.0 + slow.0);
                } else {
                    (at.1, next.1) = (at.1 + step.1, next.1 + slow.1);
                }
            }
            false
        };
        // Lines to every cell of an edge pass through every cell inside it.
        let far = (power * (1.0 + self.spill) / super::FAINT / 2.0).min(1e4) as i32 + 1;
        let across = (start.0 - far).max(0)..(start.0 + far + 1).min(w);
        let down = (start.1 - far).max(0)..(start.1 + far + 1).min(h);
        let ends = |r: &std::ops::Range<i32>| [r.start, r.end - 1];
        ends(&down)
            .into_iter()
            .any(|y| across.clone().any(|x| line((x, y))))
            || ends(&across)
                .into_iter()
                .any(|x| down.clone().any(|y| line((x, y))))
    }

    /// How bright its own colour is, from 0 to 1.
    pub fn glow(&self) -> f32 {
        self.hue
    }
}

/// Mean light one pixel away from a lamp of the rules, for each colour. Added
/// up as the rules weigh colours, it is their power.
pub fn colour(colour: [u8; 3], power: u32) -> [f32; 3] {
    let bright = hue(colour).max(1e-6);
    let square = colour.map(|c| (f32::from(c) / 255.0).powi(2));
    square.map(|c| c / bright * power as f32 / light::UNIT as f32)
}

fn hue(colour: [u8; 3]) -> f32 {
    grey(colour.map(|c| (f32::from(c) / 255.0).powi(2)))
}

/// Red and green count 40% each and blue 20%, as in `light::power`.
pub fn grey([r, g, b]: [f32; 3]) -> f32 {
    0.4 * r + 0.4 * g + 0.2 * b
}

/// Every lamp that is small and shines, fixed ones first.
pub fn small(game: &Game) -> Vec<Small> {
    let mut out: Vec<_> = game
        .lamps()
        .iter()
        .enumerate()
        .filter(|(_, l)| !game.lamp_broken(l.id))
        .filter_map(|(i, l)| {
            let [left, top, right, bottom] = l.area.map(i32::from);
            let (wide, high) = (right - left, bottom - top);
            let clear = clear(game, [left, top, right, bottom]);
            (wide.max(high) <= SMALL && clear > 0.0).then(|| Small {
                key: Key::Lamp(i),
                at: ((left + right) as f32 / 2.0, (top + bottom) as f32 / 2.0),
                way: None,
                light: colour(l.colour, l.power).map(|c| c * clear),
                spill: 1.0,
                radius: wide.min(high) as f32 / 2.0,
                depth: 15.0,
                hue: hue(l.colour),
            })
        })
        .collect();
    let mut owners = Owners::default();
    let mut lights = game.lights().iter().peekable();
    while let Some(l) = lights.next() {
        let mut at = (l.at.0 as f32, l.at.1 as f32);
        let (key, radius, depth) = match owners.of(game.characters(), l) {
            Some(key @ Key::Jet(_)) => (key, 2.5, 22.0),
            Some(key @ Key::Flash(_)) => (key, 1.0, 14.0),
            Some(key) => (key, 1.2, 11.0),
            None => continue,
        };
        if let Key::Flash(_) = key {
            // The rules cast from the middle of a tile. Close to a corner that
            // turns the whole shadow. A flash is too short to be seen moving
            // there, so it can start from the same point.
            let middle = [l.at.0, l.at.1].map(|v| v.div_euclid(4) * 4 + 2);
            if clear(game, [middle[0], middle[1], middle[0] + 1, middle[1] + 1]) == 1.0 {
                at = (middle[0] as f32, middle[1] as f32);
            }
        }
        // What spills from a torch follows its beam.
        let spill = match (l.cone, lights.peek()) {
            (Some(_), Some(next)) if next.cone.is_none() && next.at == l.at => {
                let spill = next.power as f32 / l.power.max(1) as f32;
                lights.next();
                spill
            }
            (cone, _) => f32::from(u8::from(cone.is_none())),
        };
        out.push(Small {
            key,
            at,
            way: l.cone.map(|(x, y)| (x as f32 / 1024.0, y as f32 / 1024.0)),
            light: colour(l.colour, l.power),
            spill,
            radius,
            depth,
            hue: hue(l.colour),
        });
    }
    out
}

/// Finds out whose light each one in the list is, because the list does not
/// say. It is in the order of the characters, and everybody with a torch or a
/// jet on has one there. No two lights get the same key.
#[derive(Default)]
struct Owners {
    /// Characters whose torch, flash and jet are already found.
    found: [[bool; MAX_CHARACTERS]; 3],
}

impl Owners {
    fn of(&mut self, characters: &[Character], l: &light::Light) -> Option<Key> {
        // Jets are orange and flashes blue.
        let (kind, key): (usize, fn(usize) -> Key) = match l.cone {
            Some(_) => (0, Key::Torch),
            None if l.colour[0] > l.colour[2] => (2, Key::Jet),
            None => (1, Key::Flash),
        };
        let found = &mut self.found[kind];
        let mut left = characters.iter().zip(found.iter()).enumerate();
        let mut left = left.by_ref().filter(|(_, (c, found))| {
            let on = [c.torch, true, c.movement.jet][kind];
            c.health != 0 && on && !**found
        });
        let owner = if kind == 1 {
            // Who shot is not known, so it is the one with the nearest muzzle.
            let far = |c: &Character| {
                let (x, y) = muzzle(c);
                (x - l.at.0 as f32).hypot(y - l.at.1 as f32)
            };
            left.min_by(|(_, (a, _)), (_, (b, _))| far(a).total_cmp(&far(b)))
        } else {
            left.next()
        };
        let (i, _) = owner?;
        found[i] = true;
        Some(key(i))
    }
}

/// Where a character's gun flashes unless a wall is closer, in art pixels: 14
/// from the shoulder towards the aim. See `list_lights` in light.rs.
fn muzzle(c: &Character) -> (f32, f32) {
    let half = |v: i32| v.div_euclid(CELL / 2) as f32;
    let (x, y) = (half(c.centre().0), half(c.position.1) + 5.0);
    let aim = c.input.aim;
    let way = (
        2.0 * f32::from(aim.0),
        2.0 * f32::from(aim.1) + (c.height() - 5) as f32,
    );
    let length = way.0.hypot(way.1);
    if aim == (0, 0) || length == 0.0 {
        return (x + if c.facing_right { 14.0 } else { -14.0 }, y);
    }
    (x + 14.0 * way.0 / length, y + 14.0 * way.1 / length)
}

/// How much of a lamp is free, as the rules count it.
fn clear(game: &Game, [left, top, right, bottom]: [i32; 4]) -> f32 {
    let (mut sum, mut n) = (0.0, 0.0);
    for y in top.div_euclid(2)..(bottom + 1).div_euclid(2) {
        for x in left.div_euclid(2)..(right + 1).div_euclid(2) {
            n += 1.0;
            sum += match game.world().get(x as u32, y as u32).map(|c| c.material) {
                Some(Material::Alloy) | None => 0.0,
                Some(Material::Regolith) => 0.2,
                Some(_) => 1.0,
            };
        }
    }
    sum / f32::max(n, 1.0)
}

#[derive(Clone, Copy, Debug)]
struct Place {
    lamp: Small,
    /// 1 is all sharp and 0 all soft.
    share: f32,
    leaving: bool,
}

/// Chooses the lamps with sharp shadows. One that loses its place turns soft
/// over a few ticks before another gets it, so nothing jumps.
#[derive(Default)]
pub struct Choice {
    places: [Option<Place>; LAMPS],
    /// All small lamps of the last tick.
    known: Vec<Key>,
}

impl Choice {
    /// `focus` is where the action is. Without one only strength counts.
    pub fn update(&mut self, lamps: &[Small], focus: Option<(f32, f32)>, ticks: u64) {
        let score = |l: &Small| {
            // A beam cannot be drawn softly, so torches always have a place.
            let first = if l.way.is_some() { 1e6 } else { 1.0 };
            let far = focus.map_or(0.0, |f| (f.0 - l.at.0).hypot(f.1 - l.at.1));
            first * grey(l.light) / (far + 60.0)
        };
        let step = ticks.min(60) as f32 / FADE;
        for place in &mut self.places {
            let Some(p) = place else { continue };
            match lamps.iter().find(|l| l.key == p.lamp.key) {
                Some(&lamp) => p.lamp = lamp,
                None => {
                    *place = None;
                    continue;
                }
            }
            p.share = if p.leaving {
                p.share - step
            } else {
                (p.share + step).min(1.0)
            };
            // Twelve twelfths do not add up to exactly one.
            if p.share < 1e-4 {
                *place = None;
            }
        }
        let placed =
            |places: &[Option<Place>], key| places.iter().flatten().any(|p| p.lamp.key == key);
        let mut waiting: Vec<_> = lamps
            .iter()
            .filter(|l| !placed(&self.places, l.key))
            .collect();
        waiting.sort_by(|a, b| score(b).total_cmp(&score(a)).then(a.key.cmp(&b.key)));
        let mut waiting = waiting.into_iter().peekable();
        for place in &mut self.places {
            if place.is_none()
                && let Some(&lamp) = waiting.next()
            {
                // One that was not lit before has nothing to change from.
                let new = !self.known.contains(&lamp.key);
                *place = Some(Place {
                    lamp,
                    share: if new { 1.0 } else { step.min(1.0) },
                    leaving: false,
                });
            }
        }
        // Everyone who waits may push out one lamp, the same one until it is gone.
        // A lamp that nobody beats any more stays after all.
        let mut asked = [false; LAMPS];
        for lamp in waiting {
            let beam = lamp.way.is_some();
            // A flash is over before a place gets free.
            if matches!(lamp.key, Key::Flash(_)) {
                continue;
            }
            let places = self.places.iter_mut().zip(&mut asked);
            let weakest = places
                .filter_map(|(p, asked)| Some((p.as_mut()?, asked)))
                .filter(|(p, asked)| {
                    let lead = if p.leaving { 1.0 } else { LEAD };
                    let beaten = beam || score(lamp) > lead * score(&p.lamp);
                    p.lamp.way.is_none() && !**asked && beaten
                })
                .min_by(|(a, _), (b, _)| {
                    let order = b.leaving.cmp(&a.leaving);
                    order.then(score(&a.lamp).total_cmp(&score(&b.lamp)))
                });
            let Some((p, asked)) = weakest else { continue };
            if beam {
                // A beam cannot wait.
                (p.lamp, p.share, p.leaving) = (*lamp, 1.0, false);
            } else {
                p.leaving = true;
            }
            *asked = true;
        }
        for (place, asked) in self.places.iter_mut().zip(asked) {
            if let Some(p) = place
                && !asked
            {
                p.leaving = false;
            }
        }
        self.known.clear();
        self.known.extend(lamps.iter().map(|l| l.key));
    }

    /// How sharp a lamp's shadows are. The rest of its light is soft.
    pub fn share(&self, key: Key) -> f32 {
        let place = self.places.iter().flatten().find(|p| p.lamp.key == key);
        place.map_or(0.0, |p| p.share)
    }

    /// The areas of the game's fixed lamps that have a place, and how sharp they
    /// are. That part of their light is not soft.
    pub fn fixed(&self, game: &Game) -> impl Iterator<Item = ([f32; 4], f32)> {
        self.places
            .iter()
            .flatten()
            .filter_map(|p| match p.lamp.key {
                Key::Lamp(i) => Some((game.lamps().get(i)?.area.map(f32::from), p.share)),
                _ => None,
            })
    }

    /// Four rows for each place: x, y, radius and where figures begin, then
    /// strength, spill, distance from the wall and holder, then direction, then
    /// colour. Strength 0 is no lamp.
    pub fn numbers(&self, sharp: f32) -> [[f32; 4]; LAMPS * ROWS] {
        let mut rows = [[0.0; 4]; LAMPS * ROWS];
        for (rows, place) in rows.as_chunks_mut::<ROWS>().0.iter_mut().zip(&self.places) {
            let Some(Place { lamp: l, share, .. }) = place else {
                continue;
            };
            let strength = grey(l.light);
            let [r, g, b] = l.light.map(|c| c / strength.max(1e-6));
            let (x, y) = l.way.unwrap_or_default();
            // The torch's own holder would black out the beam.
            let holder = match l.key {
                Key::Torch(i) => i as f32,
                _ => -1.0,
            };
            *rows = [
                [l.at.0, l.at.1, l.radius, 6.6],
                [strength * share * sharp, l.spill, l.depth, holder],
                [x, y, 0.0, 0.0],
                [r, g, b, 0.0],
            ];
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{Guard, Input, Lamp, Loadout, scene};
    use sim::Cell;

    fn lamp(i: usize, x: f32, power: f32) -> Small {
        Small {
            key: Key::Lamp(i),
            at: (x, 100.0),
            way: None,
            light: [power; 3],
            spill: 1.0,
            radius: 2.0,
            depth: 15.0,
            hue: 1.0,
        }
    }
    fn torch(i: usize) -> Small {
        Small {
            key: Key::Torch(i),
            way: Some((1.0, 0.0)),
            ..lamp(0, 600.0, 0.1)
        }
    }
    fn shares(choice: &Choice, n: usize) -> Vec<f32> {
        (0..n).map(|i| choice.share(Key::Lamp(i))).collect()
    }

    #[test]
    fn contrast_is_clear_unless_asked_and_steps_through_all() {
        assert_eq!(Contrast::default(), Contrast::Clear);
        assert_eq!(Contrast::ALL.map(Contrast::next), {
            use Contrast::*;
            [Clear, Dramatic, Soft]
        });
        let all = Contrast::ALL.map(Contrast::balance);
        let falls = |of: fn(&Balance) -> f32| all.is_sorted_by(|a, b| of(a) > of(b));
        // More contrast is less light in the shadows and more in the beam.
        assert!(falls(|b| b.base) && falls(|b| b.echo) && falls(|b| b.wall));
        assert!(falls(|b| -b.sharp));
        let clear = Balance {
            bounce: 1.5,
            wall: 0.004,
            base: 0.7,
            soft: 1.0,
            sharp: 1.2,
            echo: 0.12,
        };
        assert_eq!(all[1], clear);
    }

    #[test]
    fn quality_is_mid_unless_named() {
        assert_eq!(Quality::default(), Quality::Mid);
        let named = ["low", "mid", "high"].map(|n| Quality::named(n).unwrap());
        assert_eq!(named, [Quality::Low, Quality::Mid, Quality::High]);
        assert_eq!(named.map(Quality::rays), [2.0, 4.0, 8.0]);
        assert_eq!(Quality::named("ultra"), None);
    }

    /// The picture's light comes from the game's numbers alone.
    #[test]
    fn a_lamp_keeps_its_colour_and_power() {
        for rgb in [[255, 60, 20], [90, 200, 255], [255; 3]] {
            let light = colour(rgb, 3 * light::UNIT);
            assert!((grey(light) - 3.0).abs() < 1e-4);
            let square = |c: u8| (f32::from(c) / 255.0).powi(2);
            assert!((light[0] / light[1] - square(rgb[0]) / square(rgb[1])).abs() < 1e-3);
        }
        assert_eq!(colour([0; 3], 0), [0.0; 3]);
    }

    #[test]
    fn only_small_lamps_of_the_game_are_sharp_and_broken_or_buried_ones_are_out() {
        let mut scene = scene::arena(42);
        let wide = scene.lamps.iter().filter(|l| l.area[2] - l.area[0] > 16);
        assert!(wide.count() > 0);
        let small_lamp = Lamp {
            id: 40,
            area: [240, 200, 246, 204],
            ..scene.lamps[0]
        };
        scene.lamps.push(small_lamp);
        let last = scene.lamps.len() - 1;
        let mut game = Game::from_scene(scene);
        let find = |game: &Game| small(game).into_iter().find(|l| l.key == Key::Lamp(last));
        let found = find(&game).unwrap();
        assert_eq!((found.at, found.radius), ((243.0, 202.0), 2.0));
        let power = small_lamp.power as f32 / light::UNIT as f32;
        assert!((grey(found.light) / power - 1.0).abs() < 1e-4);
        for l in small(&game) {
            let Key::Lamp(i) = l.key else { panic!("{l:?}") };
            let [left, top, right, bottom] = game.lamps()[i].area;
            assert!((right - left).max(bottom - top) <= 16);
        }
        // Dust on half of it lets a fifth through there, as in the rules.
        for y in 100..102 {
            for x in [120, 121, 122] {
                let grain = Cell::new([Material::Regolith, Material::Empty][x as usize % 2]);
                game.world_mut().set(x, y, grain).unwrap();
            }
        }
        let share = grey(find(&game).unwrap().light) / power;
        assert!((share - (2.0 * 0.2 + 1.0) / 3.0).abs() < 1e-4, "{share}");
        assert!(game.break_lamp(40));
        assert_eq!(find(&game), None);
    }

    #[test]
    fn torch_flash_and_jet_are_told_apart() {
        let mut game = Game::arena(42);
        let mut seen = vec![];
        for tick in 0..40 {
            let held = match tick {
                0 => Input::TORCH,
                1..20 => 0,
                20..30 => Input::JUMP,
                _ => Input::ATTACK,
            };
            game.step(Input { held, aim: (30, 0) });
            let lights: Vec<_> = small(&game).into_iter().filter(|l| !l.is_fixed()).collect();
            // A torch's beam and spill are one lamp here and two in the rules.
            assert_eq!(lights.len() + 1, game.lights().len(), "tick {tick}");
            for l in lights {
                if !seen.contains(&l.key) {
                    seen.push(l.key);
                }
                assert_eq!(l.way.is_some(), l.key == Key::Torch(0));
            }
        }
        seen.sort_unstable();
        assert_eq!(seen, [Key::Torch(0), Key::Flash(0), Key::Jet(0)]);
    }

    #[test]
    fn a_flash_starts_from_the_middle_of_the_rules_tile() {
        let mut scene = scene::arena(42);
        scene.characters[0] = Character::new((151 * CELL, 142 * CELL), Loadout::default());
        let mut game = Game::from_scene(scene);
        let held = Input::ATTACK;
        game.step(Input { held, aim: (30, 7) });
        let flash = small(&game).into_iter().find(|l| l.key == Key::Flash(0));
        let at = flash.expect("a shot").at;
        assert_eq!((at.0 % 4.0, at.1 % 4.0), (2.0, 2.0));
        let rules = game.lights()[0].at;
        assert_eq!(
            (rules.0.div_euclid(4), rules.1.div_euclid(4)),
            (at.0 as i32 / 4, at.1 as i32 / 4)
        );
    }

    #[test]
    fn eight_strongest_are_sharp_and_equal_ones_do_not_take_turns() {
        let mut choice = Choice::default();
        let mut lamps: Vec<_> = (0..12).map(|i| lamp(i, 50.0 * i as f32, 4.0)).collect();
        choice.update(&lamps, Some((0.0, 100.0)), 1);
        let first = shares(&choice, 12);
        assert_eq!(first, [vec![1.0; 8], vec![0.0; 4]].concat());
        // The ninth is a little stronger at times, or nearer.
        for tick in 0..400 {
            lamps[8].light = [4.0 + (tick % 3) as f32 * 0.5; 3];
            let x = 10.0 * (tick % 5) as f32;
            choice.update(&lamps, Some((x, 100.0)), 1);
            assert_eq!(shares(&choice, 12), first, "tick {tick}");
        }
    }

    #[test]
    fn a_change_of_places_is_slow_and_happens_once() {
        let mut choice = Choice::default();
        let lamps: Vec<_> = (0..12).map(|i| lamp(i, 50.0 * i as f32, 4.0)).collect();
        choice.update(&lamps, Some((0.0, 100.0)), 1);
        // The player goes to the other end.
        let mut turns = 0;
        let mut last = shares(&choice, 12);
        for _ in 0..200 {
            choice.update(&lamps, Some((550.0, 100.0)), 1);
            let now = shares(&choice, 12);
            for (a, b) in last.iter().zip(&now) {
                assert!((a - b).abs() <= 1.0 / FADE + 1e-3, "{last:?} {now:?}");
                turns += usize::from(*a > 0.0 && *b <= 0.0);
            }
            // Those that have a place at both ends keep it.
            assert_eq!(now[4..8], [1.0; 4], "{now:?}");
            last = now;
        }
        assert!(last[4..].iter().all(|s| *s == 1.0), "{last:?}");
        assert_eq!(turns, 4);
        // While paused nothing moves.
        choice.update(&lamps, Some((0.0, 100.0)), 0);
        assert_eq!(shares(&choice, 12), last);
    }

    /// Eight equal lamps, all sharp.
    fn full() -> (Choice, Vec<Small>) {
        let mut choice = Choice::default();
        let lamps: Vec<_> = (0..8).map(|i| lamp(i, 50.0 * i as f32, 4.0)).collect();
        choice.update(&lamps, None, 1);
        assert_eq!(shares(&choice, 8), [1.0; 8]);
        (choice, lamps)
    }

    #[test]
    fn a_newcomer_costs_one_place() {
        for newcomers in 1..4 {
            let (mut choice, mut lamps) = full();
            lamps.extend((0..newcomers).map(|i| lamp(8 + i, 500.0, 8.0)));
            let mut least = vec![1.0f32; 8];
            for _ in 0..60 {
                choice.update(&lamps, None, 1);
                let now = shares(&choice, 8);
                least.iter_mut().zip(now).for_each(|(l, s)| *l = l.min(s));
            }
            // All others were at full share the whole time.
            let stayed = least.iter().filter(|s| **s == 1.0).count();
            assert_eq!(stayed, 8 - newcomers, "{least:?}");
            let now = shares(&choice, 8 + newcomers);
            assert!(now[8..].iter().all(|s| *s == 1.0), "{now:?}");
        }
    }

    #[test]
    fn a_lamp_that_is_not_beaten_any_more_comes_back() {
        let (mut choice, mut lamps) = full();
        lamps.push(lamp(8, 500.0, 8.0));
        (0..6).for_each(|_| choice.update(&lamps, None, 1));
        let low = shares(&choice, 8).into_iter().fold(1.0, f32::min);
        assert!(low > 0.3 && low < 0.7, "{low}");
        lamps.pop();
        // The step of this tick was already decided.
        choice.update(&lamps, None, 1);
        let mut last = low - 1.0 / FADE - 1e-3;
        for _ in 0..12 {
            choice.update(&lamps, None, 1);
            let now = shares(&choice, 8).into_iter().fold(1.0, f32::min);
            assert!(now >= last, "{now} after {last}");
            last = now;
        }
        assert_eq!(last, 1.0);
    }

    #[test]
    fn a_short_flash_takes_no_place_from_a_lamp() {
        let (mut choice, lamps) = full();
        for tick in 0..40 {
            let mut lit = lamps.clone();
            // As in the rules, its power falls over six ticks.
            if tick < 6 {
                lit.push(Small {
                    key: Key::Flash(0),
                    ..lamp(0, 200.0, 12.0 - 2.0 * tick as f32)
                });
            }
            choice.update(&lit, None, 1);
            assert_eq!(shares(&choice, 8), [1.0; 8], "tick {tick}");
        }
    }

    #[test]
    fn a_torch_is_sharp_even_while_all_places_change() {
        let (mut choice, mut lamps) = full();
        lamps.extend((8..16).map(|i| lamp(i, 500.0, 8.0)));
        (0..3).for_each(|_| choice.update(&lamps, None, 1));
        assert!(shares(&choice, 8).iter().all(|s| *s < 1.0));
        // As many as there are characters, one after the other.
        for i in 0..LAMPS {
            lamps.push(torch(i));
            choice.update(&lamps, None, 1);
            for torch in 0..=i {
                assert_eq!(choice.share(Key::Torch(torch)), 1.0, "{torch} of {i}");
            }
        }
    }

    /// Two characters this many cells apart, both with a torch to the right.
    fn pair(apart: i32) -> Game {
        let mut scene = scene::arena(42);
        for (i, c) in scene.characters.iter_mut().enumerate().take(2) {
            let place = ((150 + apart * i as i32) * CELL, (154 - game::HEIGHT) * CELL);
            *c = Character {
                torch: true,
                ..Character::new(place, Loadout::default())
            };
        }
        scene.guards.clear();
        Game::from_scene(scene)
    }

    #[test]
    fn two_torches_close_together_keep_their_holders() {
        for apart in [0, 1, 4, 7, -4] {
            let game = pair(apart);
            let lights: Vec<_> = small(&game).into_iter().filter(|l| !l.is_fixed()).collect();
            let keys: Vec<_> = lights.iter().map(|l| l.key).collect();
            assert_eq!(keys, [Key::Torch(0), Key::Torch(1)], "{apart} apart");
            let x = |i: usize| game.characters()[i].centre().0 * 2 / CELL + 8;
            assert_eq!(
                [lights[0].at.0, lights[1].at.0],
                [x(0), x(1)].map(|x| x as f32)
            );
        }
    }

    /// A guard's muzzle reaches to the player it shoots at from close by.
    #[test]
    fn two_flashes_close_together_have_different_owners() {
        let mut scene = scene::arena(42);
        let place = |x: i32| (x * CELL, (154 - game::HEIGHT) * CELL);
        scene.characters[0] = Character::new(place(150), Loadout::default());
        scene.characters[1] = Character::new(place(157), Loadout::default());
        scene.guards = vec![Guard::new(1, (157, 157), (157, 157))];
        let mut game = Game::from_scene(scene);
        let mut both = 0;
        for tick in 0..60 {
            // Both guns take 12 ticks. The guard's first shot is at about 18.
            let held = if tick < 17 { 0 } else { Input::ATTACK };
            game.step(Input {
                held,
                aim: (-30, 0),
            });
            let lights = small(&game).into_iter();
            let lights: Vec<_> = lights.filter(|l| matches!(l.key, Key::Flash(_))).collect();
            if lights.len() < 2 {
                continue;
            }
            both += 1;
            for (i, l) in lights.iter().enumerate() {
                assert_eq!(l.key, Key::Flash(i));
                let (x, y) = muzzle(&game.characters()[i]);
                // It starts from the middle of a tile.
                assert!((l.at.0 - x).abs() <= 4.0 && (l.at.1 - y).abs() <= 4.0);
            }
        }
        assert!(both > 0, "never both at once");
    }

    #[test]
    fn a_torch_is_sharp_at_once_and_a_lamp_that_goes_out_leaves_at_once() {
        let mut choice = Choice::default();
        let mut lamps: Vec<_> = (0..9).map(|i| lamp(i, 50.0 * i as f32, 4.0)).collect();
        choice.update(&lamps, None, 1);
        lamps.push(torch(0));
        choice.update(&lamps, None, 1);
        assert_eq!(choice.share(Key::Torch(0)), 1.0);
        let left = shares(&choice, 9).iter().filter(|s| **s == 1.0).count();
        assert_eq!(left, 7);
        lamps.retain(|l| l.key != Key::Lamp(0));
        choice.update(&lamps, None, 1);
        assert_eq!(choice.share(Key::Lamp(0)), 0.0);
    }

    #[test]
    fn the_shader_gets_the_strength_that_is_sharp() {
        let mut choice = Choice::default();
        choice.update(&[lamp(0, 30.0, 2.0), torch(3)], None, 1);
        let rows = choice.numbers(1.5);
        let (places, _) = rows.as_chunks::<ROWS>();
        // The torch is first. Its holder does not shade it.
        assert_eq!(places[0][1][3], 3.0);
        assert_eq!(places[0][2][..2], [1.0, 0.0]);
        assert_eq!(places[1][0][..2], [30.0, 100.0]);
        assert_eq!((places[1][1][0], places[1][1][3]), (3.0, -1.0));
        assert_eq!(places[1][3], [1.0, 1.0, 1.0, 0.0]);
        assert!(places[2..].iter().flatten().flatten().all(|v| *v == 0.0));
    }

    #[test]
    fn light_reaches_a_view_through_a_gap_and_only_there() {
        let mut world = sim::World::new(320, 180, 1).unwrap();
        let wall = |world: &mut sim::World, y: std::ops::Range<u32>, m| {
            y.for_each(|y| world.set(150, y, Cell::new(m)).map(drop).unwrap());
        };
        wall(&mut world, 0..180, Material::Alloy);
        // The player sees all to the left of the wall.
        let view: Vec<u8> = (0..320 * 180)
            .flat_map(|i| [if i % 320 < 150 { 255 } else { 0 }, 0, 0, 0])
            .collect();
        let beam = |x: f32, y: f32| Small {
            at: (400.0, 200.0),
            way: Some((x, y)),
            spill: 0.0,
            light: [3.0; 3],
            ..torch(1)
        };
        let round = Small {
            way: None,
            ..beam(0.0, 0.0)
        };
        assert!(!round.reaches(&world, &view));
        // One cell is enough, but only for a beam that goes there.
        wall(&mut world, 100..101, Material::Empty);
        assert!(round.reaches(&world, &view));
        assert!(beam(-1.0, 0.0).reaches(&world, &view));
        assert!(!beam(1.0, 0.0).reaches(&world, &view));
        assert!(!beam(-0.7, -0.7).reaches(&world, &view));
        // Nobody looks there.
        assert!(!round.reaches(&world, &vec![0; view.len()]));
        // Too weak to be drawn so far away.
        let weak = Small {
            light: [0.05; 3],
            ..round
        };
        assert!(!weak.reaches(&world, &view));
        // Dust dims it, and a heap blocks it.
        let dust = |world: &mut sim::World, x: std::ops::Range<u32>| {
            x.for_each(|x| {
                world
                    .set(x, 100, Cell::new(Material::Regolith))
                    .map(drop)
                    .unwrap()
            });
        };
        dust(&mut world, 150..151);
        assert!(round.reaches(&world, &view));
        dust(&mut world, 150..156);
        assert!(!round.reaches(&world, &view));
        // Also from outside the world.
        for at in [(-9.0, 50.0), (700.0, 400.0)] {
            assert!(!Small { at, ..round }.reaches(&world, &view));
        }
    }
}
