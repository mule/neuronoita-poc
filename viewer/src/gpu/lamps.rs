//! Which lamps throw sharp shadows, and how strong the kinds of light are
//! against each other. All of it comes from the game's lists. Nothing here
//! touches the graphics card.
use game::{CELL, Character, Game, light};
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
    let mut lights = game.lights().iter().peekable();
    while let Some(l) = lights.next() {
        let mut at = (l.at.0 as f32, l.at.1 as f32);
        let (key, radius, depth) = match owner(game, l) {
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
                let spill = next.power as f32 / l.power as f32;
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

/// Whose light this is. The list does not say, but every light starts within
/// a few cells of the one who makes it.
fn owner(game: &Game, l: &light::Light) -> Option<Key> {
    let half = |v: i32| v.div_euclid(CELL / 2);
    let near = |x: i32, y: i32| (x - l.at.0).pow(2) + (y - l.at.1).pow(2);
    let alive = || {
        game.characters()
            .iter()
            .enumerate()
            .filter(|c| c.1.health != 0)
    };
    let middle = |c: &Character| half(c.centre().0);
    let hand = |c: &Character| near(middle(c), half(c.position.1) + 5);
    if l.cone.is_some() {
        let holder = alive()
            .filter(|(_, c)| c.torch)
            .min_by_key(|(_, c)| hand(c));
        return holder.map(|(i, _)| Key::Torch(i));
    }
    // A jet shines straight below its owner. Its light may start higher than
    // usual when the ground is close.
    let feet = |c: &Character| half(c.position.1) + 2 * c.height() + 4;
    let jet = alive()
        .filter(|(_, c)| c.movement.jet && middle(c) == l.at.0)
        .filter(|(_, c)| (half(c.centre().1)..=feet(c)).contains(&l.at.1))
        .filter(|_| l.colour[0] > l.colour[2])
        .min_by_key(|(_, c)| near(middle(c), feet(c)));
    match jet {
        Some((i, _)) => Some(Key::Jet(i)),
        None => alive()
            .min_by_key(|(_, c)| hand(c))
            .map(|(i, _)| Key::Flash(i)),
    }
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
            if p.share <= 0.0 {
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
        for lamp in waiting {
            // A beam cannot wait.
            let beam = lamp.way.is_some();
            let staying = self.places.iter_mut().flatten().filter(|p| !p.leaving);
            let weakest = staying.min_by(|a, b| score(&a.lamp).total_cmp(&score(&b.lamp)));
            match weakest {
                Some(p) if beam && p.lamp.way.is_none() => {
                    *p = Place {
                        lamp: *lamp,
                        share: 1.0,
                        leaving: false,
                    }
                }
                Some(p) if score(lamp) > LEAD * score(&p.lamp) => p.leaving = true,
                _ => break,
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
    use game::{Input, Lamp, Loadout, scene};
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
            last = now;
        }
        assert!(last[4..].iter().all(|s| *s == 1.0), "{last:?}");
        assert_eq!(turns, 4);
        // While paused nothing moves.
        choice.update(&lamps, Some((0.0, 100.0)), 0);
        assert_eq!(shares(&choice, 12), last);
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
}
