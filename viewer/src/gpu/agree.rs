//! Does the picture agree with the rules about what is lit? Hiding depends on
//! the rules' light, and the player can judge only the picture's.
use super::scene::{ART, CELLS};
use game::{
    CELL, Character, Game, Input, Lamp, Light, Loadout,
    light::{self, CONE, HIDDEN, LIT, meter},
    scene,
};
use sim::{Cell, Material, World};

/// Most tiles that may lie together at the edge of a beam and differ.
const TOGETHER: usize = 3;
/// Half cells along the side of a tile, the picture's pixels.
const TILE: i32 = 4;

/// Both lights in every open tile of 2x2 cells, from 0 to 255.
pub struct Agreement {
    pub tiles: Vec<Tile>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// In cells.
    pub at: (u32, u32),
    pub picture: u8,
    pub rules: u8,
    /// The same two before they are put on that scale.
    light: [u32; 2],
    /// At the edge of a torch's beam.
    pub edge: bool,
}

/// 0 is hidden, 1 dim and 2 lit.
fn band(light: u8) -> u8 {
    u8::from(light >= HIDDEN) + u8::from(light > LIT)
}

/// Metal and dust stop light.
fn solid(world: &World, x: u32, y: u32) -> bool {
    let cell = world.get(x, y).expect("inside");
    matches!(cell.material, Material::Alloy | Material::Regolith)
}

/// Does the edge of a beam pass this tile or one right beside it? `at` is the
/// tile's middle in half cells. The beam ends at metal and dust, and where even
/// its middle leaves a tile hidden.
fn at_edge(world: &World, lights: &[Light], at: (i32, i32)) -> bool {
    lights.iter().any(|l| {
        let Some(way) = l.cone else { return false };
        let points = (0..9).map(|i| {
            let to = (at.0 + (i % 3 - 1) * TILE, at.1 + (i / 3 - 1) * TILE);
            let (x, y) = (f64::from(to.0 - l.at.0), f64::from(to.1 - l.at.1));
            let far = x.hypot(y).max(1.0);
            let cosine = (x * f64::from(way.0) + y * f64::from(way.1)) / far;
            (to, far, cosine)
        });
        points.clone().any(|p| p.2 < f64::from(CONE.0))
            && points.clone().any(|(to, far, cosine)| {
                cosine > f64::from(CONE.1)
                    && meter((f64::from(l.power) / far) as u32) >= HIDDEN
                    && free(world, l.at, to)
            })
    })
}

/// Is there no metal and no dust on the straight way between two points in half
/// cells?
fn free(world: &World, from: (i32, i32), to: (i32, i32)) -> bool {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    // Four looks for each cell, so the way through a corner is hardly missed.
    let n = 2 * x.abs().max(y.abs()).max(1);
    (0..=n).all(|i| {
        let cell = |from: i32, way: i32| u32::try_from((from * n + way * i).div_euclid(2 * n));
        match (cell(from.0, x), cell(from.1, y)) {
            (Ok(x), Ok(y)) if x < CELLS.0 && y < CELLS.1 => !solid(world, x, y),
            _ => false,
        }
    })
}

impl Agreement {
    /// `picture` is the light in the air at every art pixel. Only tiles without
    /// metal and dust count, because nobody stands in those. Stops if the light
    /// is not a number somewhere, which is an error in a shader.
    pub fn new(game: &Game, picture: &[f32]) -> Self {
        if let Some(i) = picture.iter().position(|l| !l.is_finite()) {
            let (x, y) = (i as u32 % ART.0, i as u32 / ART.0);
            panic!("the light at art pixel {x}, {y} is {}", picture[i]);
        }
        let corners = (0..CELLS.1)
            .step_by(2)
            .flat_map(|y| (0..CELLS.0).step_by(2).map(move |x| (x, y)));
        let tiles = corners
            .filter(|&(x, y)| (0..4).all(|i| !solid(game.world(), x + i % 2, y + i / 2)))
            .map(|(x, y)| {
                let (left, top) = (2 * x, 2 * y);
                let sum: f32 = (0..16)
                    .map(|i| picture[((top + i / 4) * ART.0 + left + i % 4) as usize])
                    .sum();
                let middle = (left as i32 + TILE / 2, top as i32 + TILE / 2);
                let picture = (sum / 16.0 * light::UNIT as f32) as u32;
                let rules = game.light_at(middle.0, middle.1);
                Tile {
                    at: (x, y),
                    picture: meter(picture),
                    rules: meter(rules),
                    light: [picture, rules],
                    edge: at_edge(game.world(), game.lights(), middle),
                }
            })
            .collect();
        Self { tiles }
    }

    /// Tiles that are lit in one and hidden in the other.
    pub fn swapped(&self) -> Vec<Tile> {
        let apart = |t: &&Tile| band(t.picture).abs_diff(band(t.rules)) == 2;
        self.tiles.iter().filter(apart).copied().collect()
    }

    /// The swapped tiles that count as wrong. At the edge of a beam the light
    /// goes from hidden to lit within a tile or two. There a tile passes if the
    /// rules have the picture's band in an open tile directly beside it, unless
    /// more than `TOGETHER` such tiles touch.
    pub fn wrong(&self) -> Vec<Tile> {
        let beside = |t: &Tile| {
            self.tiles.iter().any(|n| {
                n.at.0.abs_diff(t.at.0) + n.at.1.abs_diff(t.at.1) == 2
                    && band(n.rules) == band(t.picture)
            })
        };
        let (mut left, mut wrong): (Vec<_>, Vec<_>) = self
            .swapped()
            .into_iter()
            .partition(|t| t.edge && beside(t));
        while let Some(first) = left.pop() {
            let mut group = vec![first];
            let mut i = 0;
            while let Some(&t) = group.get(i) {
                let touches =
                    |n: &Tile| n.at.0.abs_diff(t.at.0) <= 2 && n.at.1.abs_diff(t.at.1) <= 2;
                let (near, far) = left.into_iter().partition(touches);
                group.extend::<Vec<_>>(near);
                left = far;
                i += 1;
            }
            if group.len() > TOGETHER {
                wrong.extend(group);
            }
        }
        wrong
    }

    /// Places for a standing body, 3x6 tiles, that are lit in one and hidden in
    /// the other. A body counts by the average of its light, so this is what
    /// decides whether somebody who looks hidden is seen.
    pub fn bodies(&self) -> usize {
        let (width, height) = ((CELLS.0 / 2) as usize, (CELLS.1 / 2) as usize);
        let mut grid = vec![None; width * height];
        for t in &self.tiles {
            grid[(t.at.1 / 2) as usize * width + (t.at.0 / 2) as usize] = Some(t.light);
        }
        let mut swapped = 0;
        for (x, y) in (0..=height - 6).flat_map(|y| (0..=width - 3).map(move |x| (x, y))) {
            let mut sum = [0, 0];
            let open = (0..18).all(|i| {
                grid[(y + i / 3) * width + x + i % 3].is_some_and(|l| {
                    // The same limit as in `Game::visibility`.
                    let [picture, rules] = l.map(|l| l.min(1 << 20));
                    sum = [sum[0] + picture, sum[1] + rules];
                    true
                })
            });
            let [picture, rules] = sum.map(|s| band(meter(s / 18)));
            swapped += usize::from(open && picture.abs_diff(rules) == 2);
        }
        swapped
    }

    pub fn holds(&self) -> bool {
        self.wrong().is_empty() && self.bodies() == 0
    }

    pub fn summary(&self) -> String {
        let n = self.tiles.len();
        let mut apart: Vec<_> = self
            .tiles
            .iter()
            .map(|t| t.picture.abs_diff(t.rules))
            .collect();
        apart.sort_unstable();
        let other = |t: &&Tile| band(t.picture) != band(t.rules);
        let other = self.tiles.iter().filter(other).count();
        let wrong = self.wrong();
        let worst = wrong.iter().max_by_key(|t| t.picture.abs_diff(t.rules));
        format!(
            "median {}, p95 {} apart, {:.1}% one band off, {} swapped, {} wrong{}, {} bodies",
            apart[n / 2],
            apart[(95 * n).div_ceil(100) - 1],
            100.0 * other as f64 / n as f64,
            self.swapped().len(),
            wrong.len(),
            worst.map_or(String::new(), |t| format!(", worst {t:?}")),
            self.bodies()
        )
    }
}

/// Its name, what the player does, and where it starts.
pub type Moment = (String, Vec<Input>, Game);

/// Moments of the arena in which light is easy to get wrong.
pub fn moments() -> Vec<Moment> {
    let idle = |n| vec![Input::default(); n];
    let hold = |n, held, aim| vec![Input { held, aim }; n];
    // Puts the player somewhere else, feet on row `y`.
    let from = |x: i32, y: i32, torch: bool| {
        let mut scene = scene::arena(42);
        let body = Character::new((x * CELL, (y - game::HEIGHT) * CELL), Loadout::default());
        scene.characters[0] = Character { torch, ..body };
        scene
    };
    let game = Game::from_scene;
    let dark = |mut g: Game, ids: &[u8]| {
        ids.iter().for_each(|&id| assert!(g.break_lamp(id)));
        g
    };
    let mut all = scene::arena(42);
    all.characters.iter_mut().for_each(|c| c.torch = true);
    let mut hole = from(138, 154, true);
    for y in 138..148 {
        hole.world.set(148, y, Cell::new(Material::Empty)).unwrap();
    }
    let mut buried = scene::arena(42);
    for (x, y) in (138..154).flat_map(|y| (6..24).map(move |x| (x, y))) {
        if (x - 15i32).abs() < y - 137 && y >= 144 {
            let grain = Cell::new(Material::Regolith);
            buried.world.set(x as u32, y as u32, grain).unwrap();
        }
    }
    let mut lamps = scene::arena(42);
    // A room with more small lamps than can be sharp.
    lamps.lamps = (0..10)
        .map(|i| Lamp {
            id: i,
            area: [30 + 60 * i as i16, 240, 36 + 60 * i as i16, 244],
            ..lamps.lamps[7]
        })
        .collect();
    [
        ("start", idle(40), game(scene::arena(42))),
        (
            "torch at the thin wall",
            hold(40, 0, (30, 0)),
            game(from(138, 154, true)),
        ),
        // With the signs on, light through the wall would only go from dim to lit.
        (
            "torch at the thin wall, signs out",
            hold(40, 0, (30, 0)),
            dark(game(from(138, 154, true)), &[0, 1, 2, 3, 4, 5]),
        ),
        ("torch through a hole", hold(40, 0, (30, -1)), game(hole)),
        (
            "torch at a platform",
            hold(40, 0, (2, -30)),
            game(from(156, 154, true)),
        ),
        ("four torches", hold(40, 0, (30, -8)), game(all)),
        (
            "jet",
            hold(34, Input::JUMP | Input::RIGHT, (30, 0)),
            game(from(150, 154, false)),
        ),
        (
            "shot under the thin platform",
            hold(3, Input::ATTACK, (0, -30)),
            game(from(156, 97, false)),
        ),
        (
            "acid sign out",
            idle(40),
            dark(game(scene::arena(42)), &[3]),
        ),
        (
            "all signs out",
            idle(40),
            dark(game(scene::arena(42)), &[0, 1, 2, 3, 4, 5]),
        ),
        (
            "torch with all signs out",
            hold(40, 0, (30, -8)),
            dark(game(from(180, 154, true)), &[0, 1, 2, 3, 4, 5]),
        ),
        ("lamp buried", idle(60), game(buried)),
        ("ten small lamps", idle(40), game(lamps)),
    ]
    .map(|(name, inputs, game)| (name.to_string(), inputs, game))
    .into()
}

/// Moments of the dark level: its lamps on, broken and buried, a torch in its
/// dark, the shaft of light that opens the door, and the three ways through.
pub fn hall_moments() -> Vec<Moment> {
    let idle = |n| vec![Input::default(); n];
    // Left edge and feet in half cells, as in `scene::hall`.
    let from = |x: i32, feet: i32, torch: bool| {
        let mut scene = scene::hall(42);
        let place = (x / 2 * CELL, (feet / 2 - game::HEIGHT) * CELL);
        let body = Character::new(place, Loadout::default());
        scene.characters[0] = Character { torch, ..body };
        scene
    };
    let game = Game::from_scene;
    let unlit = |mut scene: scene::Description| {
        scene.lamps.retain(|l| l.id != scene::HALL_LAMP);
        game(scene)
    };
    let mut broken = Game::hall(42);
    for lamp in scene::hall(42).lamps {
        // Two of them share an id. Caged ones stay.
        if !lamp.caged && !broken.lamp_broken(lamp.id) {
            assert!(broken.break_lamp(lamp.id));
        }
    }
    let aim = |aim| vec![Input { held: 0, aim }; 40];
    let mut moments: Vec<Moment> = [
        ("hall, start", idle(40), Game::hall(42)),
        ("hall, open lamps broken", idle(40), broken),
        ("hall, lamp out", idle(40), unlit(scene::hall(42))),
        (
            "hall, torch below the catwalk",
            aim((30, 0)),
            unlit(from(440, 328, true)),
        ),
        (
            "hall, torch at the eye",
            aim((7, -21)),
            game(from(584, 328, true)),
        ),
        (
            "hall, torch in the crawlway",
            aim((30, -4)),
            game(from(420, 352, true)),
        ),
    ]
    .map(|(name, inputs, game)| (name.to_string(), inputs, game))
    .into();
    // Dust falls, lies on the lamp, the vault is still shut, and it is open.
    let way = inputs(DARK_WAY);
    moments.extend(recorded("the dark way", &way, &[480, 600, 840, way.len()]));
    moments.extend(hall_ways());
    moments
}
const DARK_WAY: &str = include_str!("../../../game/tests/fixtures/hall-dark.rec");

/// The three ways through the dark level every two seconds. The glow of the
/// player's own weapon must not make its surroundings look lit.
fn hall_ways() -> Vec<Moment> {
    let gallery = include_str!("../../../game/tests/fixtures/hall-gallery.rec");
    let crawlway = include_str!("../../../game/tests/fixtures/hall-crawlway.rec");
    let ways = [
        ("the dark way", DARK_WAY),
        ("the gallery", gallery),
        ("the crawlway", crawlway),
    ];
    let every = |(name, text)| {
        let inputs = inputs(text);
        let ends: Vec<_> = (120..inputs.len()).step_by(120).collect();
        recorded(name, &inputs, &ends)
    };
    ways.into_iter().flat_map(every).collect()
}

/// What a recording of the dark level plays, tick by tick.
fn inputs(text: &str) -> Vec<Input> {
    let recording = game::record::Recording::decode(text).expect("a valid fixture");
    let run = |&(n, input): &(u64, Input)| std::iter::repeat_n(input, n as usize);
    recording.runs.iter().flat_map(run).collect()
}

fn recorded(name: &str, inputs: &[Input], ends: &[usize]) -> Vec<Moment> {
    let moment = |&end: &usize| {
        let name = format!("{name} at tick {end}");
        (name, inputs[..end].to_vec(), Game::hall(42))
    };
    ends.iter().map(moment).collect()
}

/// A torch at many places of the arena in many directions, half of them with
/// the signs out and some with shots. Too many for each run. Close to a corner
/// the rules' tiles turn a shadow, so a few of these are known to be wrong. See
/// docs/viewer.md.
pub fn poses() -> Vec<Moment> {
    let ways = [
        (30, 0),
        (-30, 2),
        (0, -30),
        (20, -20),
        (-20, -20),
        (25, 9),
        (30, -9),
        (-30, -9),
        (12, -28),
        (-12, -28),
    ];
    let mut out = vec![];
    for (i, x) in (7..313).step_by(6).enumerate() {
        for (j, aim) in ways.into_iter().enumerate() {
            let mut scene = scene::arena(42);
            let empty = |x, y| {
                let cell = scene.world.get(x, y).expect("inside");
                cell.material == Material::Empty
            };
            let free = |feet: &u32| (0..72).all(|i| empty(x + i % 6, feet - 1 - i / 6));
            let Some(feet) = (140..=154).rev().find(free) else {
                continue;
            };
            let place = (x as i32 * CELL, (feet as i32 - game::HEIGHT) * CELL);
            let body = Character::new(place, Loadout::default());
            scene.characters[0] = Character {
                torch: true,
                ..body
            };
            let mut game = Game::from_scene(scene);
            let dark = (i + j) % 2 == 0;
            if dark {
                (0..6).for_each(|id| assert!(game.break_lamp(id)));
            }
            let held = if j == 3 { Input::ATTACK } else { 0 };
            let name = format!("torch at {x} towards {aim:?}, signs out: {dark}");
            out.push((name, vec![Input { held, aim }; 3], game));
        }
    }
    out
}

/// The same world twice. In the second the player stands somewhere else and
/// everybody has a torch on, so any difference in a still is a character's.
pub fn quiet_and_busy() -> [Moment; 2] {
    [false, true].map(|busy| {
        let mut scene = scene::arena(42);
        if busy {
            let place = (156 * CELL, (154 - game::HEIGHT) * CELL);
            scene.characters[0] = Character::new(place, Loadout::default());
            scene.characters.iter_mut().for_each(|c| c.torch = true);
        }
        let inputs = vec![Input::default(); 40];
        (format!("busy: {busy}"), inputs, Game::from_scene(scene))
    })
}

/// The same room twice. A guard stands behind a wall at two places, hurt and
/// next to a lamp. Its shadow would fall where the player sees over the wall.
/// With player sight on, the two must look the same.
pub fn hidden_guards() -> [Moment; 2] {
    [200, 232].map(|x| {
        let mut world = World::new(CELLS.0, CELLS.1, 42).unwrap();
        for (left, top, right, bottom) in [(0, 154, 320, 180), (150, 110, 153, 154)] {
            for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
                world.set(x, y, Cell::new(Material::Alloy)).unwrap();
            }
        }
        let body = |x: i32, loadout| {
            let place = (x * CELL, (154 - game::HEIGHT) * CELL);
            Character::new(place, loadout)
        };
        let mut scene = scene::Description::new(world);
        scene.lamps = vec![Lamp {
            area: [424, 300, 430, 304],
            ..scene::arena(42).lamps[7]
        }];
        let guard = Character {
            health: game::FULL_HEALTH / 3,
            ..body(x, game::items::GUARD)
        };
        scene.characters = vec![body(60, Loadout::default()), guard];
        // It looks the other way, or it could notice the player.
        let mut guard = game::Guard::new(1, (x, x), (x, x));
        guard.looks_right = true;
        scene.guards = vec![guard];
        let inputs = vec![Input::default(); 40];
        (format!("guard at {x}"), inputs, Game::from_scene(scene))
    })
}

/// Rooms on both sides of a wall, with a lamp on the right and eight or one on the
/// left. The player stands on the left. `metal` is more metal.
fn two_rooms(lamps: i16, you: i32, metal: &[[u32; 4]], others: &[Character]) -> Game {
    let mut world = World::new(CELLS.0, CELLS.1, 42).unwrap();
    let rooms = [[0, 154, 320, 180], [150, 0, 153, 154]];
    for &[left, top, right, bottom] in rooms.iter().chain(metal) {
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            world.set(x, y, Cell::new(Material::Alloy)).unwrap();
        }
    }
    let mut scene = scene::Description::new(world);
    let xs = (0..lamps).map(|i| 24 + 32 * i).chain([500]);
    scene.lamps = xs
        .enumerate()
        .map(|(i, x)| Lamp {
            id: i as u8,
            area: [x, 230, x + 6, 234],
            ..scene::arena(42).lamps[7]
        })
        .collect();
    let place = (you * CELL, (154 - game::HEIGHT) * CELL);
    scene.characters = vec![Character::new(place, Loadout::default())];
    scene.characters.extend(others);
    Game::from_scene(scene)
}

/// Somebody out of sight without and with a torch: first behind a wall without a
/// gap, next to eight lamps that the player sees, then below a gap that the beam
/// goes through. Its place, in cells, is always dark.
pub const HIDDEN_AT: i32 = 215;
pub fn hidden_torches() -> [[Moment; 2]; 2] {
    [false, true].map(|gap| {
        [false, true].map(|torch| {
            let place = (HIDDEN_AT * CELL, (154 - game::HEIGHT) * CELL);
            let mut other = Character::new(place, game::items::GUARD);
            other.torch = torch;
            other.facing_right = false;
            other.input.aim = (-60, -40);
            let mut game = two_rooms(if gap { 1 } else { 8 }, 60, &[], &[other]);
            if gap {
                for (x, y) in (90..112).flat_map(|y| (150..153).map(move |x| (x, y))) {
                    let empty = Cell::new(Material::Empty);
                    game.world_mut().set(x, y, empty).unwrap();
                }
            }
            let name = format!("gap: {gap}, torch: {torch}");
            (name, vec![Input::default(); 20], game)
        })
    })
}

/// The player on the left with a crate in the right room, on the right without
/// it, and on the left again. In between, player sight is off for a while.
pub fn away_and_back() -> [Moment; 3] {
    let with = [[230, 120, 260, 154]];
    [(60, &with[..]), (190, &[]), (60, &[])].map(|(you, metal)| {
        let game = two_rooms(1, you, metal, &[]);
        (format!("player at {you}"), vec![Input::default(); 20], game)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Open tiles in a square of eight, all dim but for the given ones.
    fn some(tiles: &[(u32, u32, u8, u8, bool)]) -> Agreement {
        let light = |v: u8| 7000 * u32::from(v) / (255 - u32::from(v));
        let mut all = vec![];
        for (x, y) in (0..8).flat_map(|y| (0..8).map(move |x| (x, y))) {
            let own = tiles.iter().find(|t| (t.0, t.1) == (x, y));
            let (picture, rules, edge) = own.map_or((90, 90, false), |t| (t.2, t.3, t.4));
            all.push(Tile {
                at: (2 * x, 2 * y),
                picture,
                rules,
                light: [light(picture), light(rules)],
                edge,
            });
        }
        Agreement { tiles: all }
    }

    #[test]
    fn lit_against_hidden_is_wrong_and_one_band_is_not() {
        assert!(some(&[(3, 3, 49, 130, false), (5, 5, 131, 50, false)]).holds());
        for (picture, rules) in [(49, 131), (131, 49)] {
            let one = some(&[(3, 3, picture, rules, false)]);
            assert_eq!((one.swapped().len(), one.wrong().len()), (1, 1));
        }
    }

    #[test]
    fn at_the_edge_of_a_beam_the_rules_may_agree_one_tile_further() {
        let beside = (4, 3, 140, 140, true);
        assert!(some(&[(3, 3, 140, 30, true), beside]).holds());
        // Not without the beam, not across a corner and not alone.
        assert!(!some(&[(3, 3, 140, 30, false), beside]).holds());
        assert!(!some(&[(3, 3, 140, 30, true), (4, 4, 140, 140, true)]).holds());
        assert!(!some(&[(3, 3, 140, 30, true)]).holds());
        // Three may touch, also at corners. Four may not.
        let line = |n: u32| -> Vec<_> {
            (1..=n)
                .flat_map(|i| [(i, i, 140, 30, true), (i + 1, i, 140, 140, true)])
                .collect()
        };
        assert_eq!(some(&line(3)).swapped().len(), 3);
        assert!(some(&line(3)).holds());
        assert_eq!(some(&line(4)).wrong().len(), 4);
    }

    #[test]
    fn the_edge_of_a_beam_is_its_side() {
        let mut world = World::new(CELLS.0, CELLS.1, 42).unwrap();
        let beam = Light {
            at: (2, 102),
            power: 7 * light::UNIT,
            colour: [255; 3],
            cone: Some((1024, 0)),
        };
        // 17 degrees up is between full and gone.
        assert!(at_edge(&world, &[beam], (102, 71)));
        assert!(!at_edge(&world, &[beam], (102, 102)));
        assert!(!at_edge(&world, &[beam], (102, 30)));
        let round = Light { cone: None, ..beam };
        assert!(!at_edge(&world, &[round], (102, 71)));
        // At 268 half cells the beam leaves a tile hidden.
        assert!(at_edge(&world, &[beam], (242, 32)));
        assert!(!at_edge(&world, &[beam], (302, 12)));
        let weak = Light { power: 1, ..beam };
        assert!(!at_edge(&world, &[weak], (102, 71)));
        // Not behind a wall one cell thick, but still in front of it.
        for y in 0..CELLS.1 {
            world.set(40, y, Cell::new(Material::Alloy)).unwrap();
        }
        assert!(!at_edge(&world, &[beam], (102, 71)));
        assert!(at_edge(&world, &[beam], (62, 84)));
    }

    #[test]
    #[should_panic = "the light at art pixel 5, 2 is NaN"]
    fn light_that_is_not_a_number_is_an_error() {
        let mut picture = vec![0.1; (ART.0 * ART.1) as usize];
        picture[(2 * ART.0 + 5) as usize] = f32::NAN;
        Agreement::new(&Game::arena(42), &picture);
    }

    #[test]
    fn a_body_counts_by_its_average() {
        let block: Vec<_> = (0..18)
            .map(|i| (2 + i % 3, 1 + i / 3, 140, 20, false))
            .collect();
        assert!(some(&block).bodies() > 0);
        assert_eq!(some(&block[..9]).bodies(), 0);
        // Very bright light has a limit, as for a body in the rules.
        let mut bright = some(&[]);
        bright
            .tiles
            .iter_mut()
            .for_each(|t| t.light = [u32::MAX; 2]);
        assert_eq!(bright.bodies(), 0);
    }

    /// The rules' own light, as a picture of twice the cells.
    #[test]
    fn a_picture_with_the_rules_light_agrees_with_them() {
        let game = Game::arena(42);
        let at = |i: u32| game.light_at((i % ART.0) as i32, (i / ART.0) as i32);
        let picture: Vec<_> = (0..ART.0 * ART.1)
            .map(|i| at(i) as f32 / light::UNIT as f32)
            .collect();
        let same = Agreement::new(&game, &picture);
        assert!(same.tiles.len() > 11_000);
        assert!(same.tiles.iter().all(|t| t.picture.abs_diff(t.rules) <= 1));
        assert!(same.holds());
        let night = Agreement::new(&game, &vec![0.0; picture.len()]);
        assert!(night.wrong().len() > 1000 && night.bodies() > 1000);
    }

    #[test]
    fn every_moment_can_be_played() {
        assert_eq!(moments().len(), 13);
        for (name, inputs, mut game) in moments() {
            inputs.iter().for_each(|&input| game.step(input));
            assert!(game.characters()[0].health > 0, "{name}");
        }
        // Ten are staged, then come the ways. The lamp of the hall burns in the
        // first and is buried in the tenth.
        let hall = hall_moments();
        assert_eq!(hall.len(), 10 + 26);
        let ends = [&hall[0], &hall[9]];
        let light = ends.map(|(_, inputs, _)| {
            let mut game = Game::hall(42);
            inputs.iter().for_each(|&input| game.step(input));
            game.light_at(490, 306)
        });
        assert!(light[0] > 3000 && light[1] < 1500, "{light:?}");
        let [quiet, busy] = quiet_and_busy();
        assert!(quiet.2.world().cells() == busy.2.world().cells());
    }
}
