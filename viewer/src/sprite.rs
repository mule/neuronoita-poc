//! Placeholder pixels for characters, bolts and flying cells.
//!
//! A character is a stack of layers: body, outfit, armour, blade and gun.
//! Each layer is a row in a table with the same IDs as `game::items`. The
//! tables have the length of the item tables, so a new item needs a new row.
//! #35 adds attack effects.
use game::items::{ARMOUR, BLADES, GUNS, OUTFITS};
use game::{Bolt, CELL, Character, FULL_HEALTH, Flying, HEIGHT, Vector, WIDTH};

type Rgb = [u8; 3];
/// Letters name colours in the layer's palette. Other letters are clear.
/// The six middle columns span the body and one more on each side may stick
/// out. Figures face right and are mirrored to face left.
type Row = &'static [u8; 8];
type Palette = &'static [(u8, Rgb)];

/// Size in cells of the grid that all art and lengths below are drawn on.
/// It is stretched to the body size, so another body needs no new art.
const GRID: (i32, i32) = (6, 12);
const LEGS: i32 = 8;

/// `h` head gear, `s` skin, `v` visor, `t` torso. The rows below are legs.
const TORSO: [Row; LEGS as usize] = [
    b"..hhhh..",
    b".hhhhh..",
    b".hhsvvv.",
    b".h.sss..",
    b"..tttt..",
    b"..tttt..",
    b"..tttt..",
    b"..tttt..",
];

/// `l` near leg, `d` far leg, `b` boots, which the outfit colours.
type Legs = [Row; (GRID.1 - LEGS) as usize];
const STAND: Legs = [b"..llll..", b"..l..l..", b"..l..l..", b"..bb.bb."];
const RUN: [Legs; 4] = [
    [b"..llll..", b".dd..ll.", b".d....l.", b".b....b."],
    [b"..llll..", b"...ll...", b".ddl....", b".b.bb..."],
    [b"..llll..", b".ll..dd.", b".l....d.", b".b....b."],
    [b"..llll..", b"...ldd..", b"...l.b..", b"...bb..."],
];
const RISE: Legs = [b"..llll..", b"..d..ll.", b"..d...b.", b"..bb...."];
const FALL: Legs = [b"..llll..", b"..ddlll.", b"...b..l.", b"......b."];
const FLY: Legs = [b"...lll..", b"...ldl..", b"..ld....", b"..bb...."];

const PLAYER: Palette = &[
    (b'h', [255, 45, 175]),
    (b's', [255, 214, 186]),
    (b'v', [120, 255, 250]),
    (b't', [140, 90, 245]),
    (b'l', [140, 90, 245]),
    (b'd', [110, 60, 205]),
    (b'b', [140, 90, 245]),
];
const DUMMY: Palette = &[
    (b'h', [255, 230, 60]),
    (b's', [255, 230, 60]),
    (b'v', [120, 20, 90]),
    (b't', [255, 230, 60]),
    (b'l', [255, 230, 60]),
    (b'd', [225, 190, 20]),
    (b'b', [255, 230, 60]),
];

struct Outfit {
    /// Starts at the first torso row.
    art: [Row; 4],
    /// Starts at the last torso row. The last row flickers.
    flame: &'static [Row],
    colours: Palette,
}
const OUTFIT_LOOKS: [Outfit; OUTFITS.len()] = [
    Outfit {
        art: [b".pjjjj..", b".pjjkj..", b".pjjkj..", b"..jjjj.."],
        flame: &[
            b".f......",
            b".f......",
            b"ff......",
            b"ff......",
            b"gf......",
            b"gg......",
            b"g.......",
        ],
        colours: &[
            (b'j', [225, 20, 75]),
            (b'k', [255, 150, 200]),
            (b'p', [190, 110, 255]),
            (b'b', [225, 20, 75]),
            (b'f', [255, 255, 255]),
            (b'g', [215, 90, 255]),
        ],
    },
    Outfit {
        art: [b"ppyyyy..", b"ppykky..", b"ppykky..", b"ppyyyy.."],
        flame: &[
            b"........",
            b"ff......",
            b"ff......",
            b"ff......",
            b"gf......",
            b"fg......",
            b"gg......",
            b"gg......",
        ],
        colours: &[
            (b'y', [0, 245, 175]),
            (b'k', [120, 20, 90]),
            (b'p', [255, 235, 60]),
            (b'b', [255, 235, 60]),
            (b'f', [255, 255, 255]),
            (b'g', [0, 245, 175]),
        ],
    },
];

struct Armour {
    /// Starts at the top of the head.
    art: &'static [Row],
    colours: Palette,
}
const ARMOUR_LOOKS: [Armour; ARMOUR.len()] = [
    Armour {
        art: &[],
        colours: &[],
    },
    Armour {
        art: &[
            b"..aaaa..",
            b".aaaaaa.",
            b".aa.....",
            b"........",
            b".aaaaaa.",
            b".a.aaaa.",
            b"...aeea.",
        ],
        colours: &[(b'a', [255, 255, 255]), (b'e', [60, 70, 255])],
    },
];

struct Blade {
    /// Worn on the back, starting at the top of the head.
    art: &'static [Row],
    colours: Palette,
}
const BLADE_LOOKS: [Blade; BLADES.len()] = [Blade {
    art: &[
        b"........",
        b"m.......",
        b"m.......",
        b"ee......",
        b"e.......",
        b"e.......",
        b"e.......",
        b"e.......",
        b"e.......",
    ],
    colours: &[(b'e', [90, 80, 255]), (b'm', [255, 255, 255])],
}];

/// Lengths are in grid rows. The same colours mark the gun's bolts.
struct Gun {
    barrel: i32,
    double: bool,
    colour: Rgb,
    tip: Rgb,
    tail: i32,
}
const GUN_LOOKS: [Gun; GUNS.len()] = [
    Gun {
        barrel: 4,
        double: false,
        colour: [120, 255, 250],
        tip: [255, 255, 255],
        tail: 5,
    },
    Gun {
        barrel: 5,
        double: true,
        colour: [255, 90, 235],
        tip: [255, 235, 60],
        tail: 2,
    },
];

/// Lighter than the settled cells, in `sim::Material` ID order.
const FLYING: [Rgb; 7] = [
    [120, 120, 130],
    [140, 150, 165],
    [255, 225, 165],
    [110, 205, 255],
    [255, 175, 100],
    [190, 245, 90],
    [230, 240, 250],
];

const HURT_TICKS: u16 = 10;

/// Draw flying cells, characters and bolts, in that order, over the
/// world-sized row-major RGBA8 buffer produced by `frame::rgba`. Anything
/// outside the world is clipped.
pub fn draw(game: &game::Game, pixels: &mut [u8]) {
    let world = game.world();
    let mut image = Image {
        pixels: pixels.as_chunks_mut().0,
        width: world.width() as i32,
    };
    for flying in game.flying().iter().flatten() {
        draw_flying(&mut image, flying);
    }
    draw_characters(&mut image, game.characters(), world.tick());
    for bolt in game.bolts().iter().flatten() {
        draw_bolt(&mut image, bolt);
    }
}

fn draw_characters(image: &mut Image, characters: &[Character], tick: u64) {
    // The player comes first in the list and is drawn on top.
    for (i, character) in characters.iter().enumerate().rev() {
        if character.health != 0 {
            let mut figure = Figure::new((WIDTH, HEIGHT));
            for layer in LAYERS {
                figure.layer(layer, character, i == 0, tick);
            }
            figure.draw(image, cell(character.position), hurt(character));
        }
    }
}

fn cell((x, y): Vector) -> (i32, i32) {
    (x.div_euclid(CELL), y.div_euclid(CELL))
}

/// A fresh character also has zero ticks since damage, but full health.
fn hurt(c: &Character) -> bool {
    c.health < FULL_HEALTH && c.ticks_since_damage < HURT_TICKS
}

struct Image<'a> {
    pixels: &'a mut [[u8; 4]],
    width: i32,
}

impl Image<'_> {
    fn pixel(&mut self, x: i32, y: i32) -> Option<&mut [u8; 4]> {
        if !(0..self.width).contains(&x) || y < 0 {
            return None;
        }
        self.pixels
            .get_mut(y as usize * self.width as usize + x as usize)
    }

    /// Separates bright art from any material behind it.
    fn darken(&mut self, x: i32, y: i32) {
        if let Some([r, g, b, _]) = self.pixel(x, y) {
            for channel in [r, g, b] {
                *channel /= 3;
            }
        }
    }

    fn put(&mut self, x: i32, y: i32, [r, g, b]: Rgb) {
        if let Some(pixel) = self.pixel(x, y) {
            *pixel = [r, g, b, 255];
        }
    }
}

fn draw_flying(image: &mut Image, flying: &Flying) {
    let (x, y) = cell(flying.position);
    image.put(x, y, FLYING[flying.cell.material as usize]);
}

/// A bright tip and a tail that points back along the path, with dark sides.
fn draw_bolt(image: &mut Image, bolt: &Bolt) {
    let look = &GUN_LOOKS[bolt.gun as usize];
    let (dx, dy) = direction(bolt.velocity).unwrap_or_default();
    let at = |i: i32| {
        let back = |from: i32, d: f32| from - (d * (i * CELL) as f32) as i32;
        cell((back(bolt.position.0, dx), back(bolt.position.1, dy)))
    };
    let side = if dx.abs() > dy.abs() { (0, 1) } else { (1, 0) };
    for (x, y) in (0..=look.tail).map(at) {
        image.darken(x - side.0, y - side.1);
        image.darken(x + side.0, y + side.1);
    }
    for i in (0..=look.tail).rev() {
        let (x, y) = at(i);
        image.put(x, y, if i == 0 { look.tip } else { look.colour });
    }
}

fn direction((x, y): Vector) -> Option<(f32, f32)> {
    let length = (x as f32).hypot(y as f32);
    (length > 0.0).then(|| (x as f32 / length, y as f32 / length))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Body,
    Outfit,
    Armour,
    Blade,
    Gun,
}
/// From back to front.
const LAYERS: [Layer; 5] = [
    Layer::Blade,
    Layer::Body,
    Layer::Outfit,
    Layer::Armour,
    Layer::Gun,
];

/// Room for the body and everything that sticks out of it on each side.
const SIDE: i32 = 48;
const _: () = assert!(WIDTH <= 16 && HEIGHT <= 16);

/// One character before it is placed in the world.
struct Figure {
    size: (i32, i32),
    cells: [[Option<Rgb>; SIDE as usize]; SIDE as usize],
}

impl Figure {
    fn new(size: (i32, i32)) -> Self {
        Self {
            size,
            cells: [[None; SIDE as usize]; SIDE as usize],
        }
    }

    /// Coordinates start at the top left corner of the body.
    fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        let index = |at: i32, size| usize::try_from(at + (SIDE - size) / 2).ok();
        let row = self.cells.get(index(y, self.size.1)?)?;
        *row.get(index(x, self.size.0)?)?
    }

    fn put(&mut self, x: i32, y: i32, colour: Rgb) {
        let (x, y) = (x + (SIDE - self.size.0) / 2, y + (SIDE - self.size.1) / 2);
        if (0..SIDE).contains(&x) && (0..SIDE).contains(&y) {
            self.cells[y as usize][x as usize] = Some(colour);
        }
    }

    /// Stretch art that starts at grid row `top` to the body size.
    fn art(&mut self, right: bool, top: i32, rows: &[Row], colours: Palette) {
        let (w, h) = self.size;
        // The grid cell under the centre of a body cell.
        let sample = |at: i32, grid: i32, size: i32| ((2 * at + 1) * grid).div_euclid(2 * size);
        for y in 0..2 * h {
            let row = sample(y, GRID.1, h) - top;
            let Some(row) = usize::try_from(row).ok().and_then(|row| rows.get(row)) else {
                continue;
            };
            for x in -w..2 * w {
                let column = sample(x, GRID.0, w) + 1;
                let letter = usize::try_from(column).ok().and_then(|i| row.get(i));
                if let Some((_, colour)) = colours.iter().find(|c| Some(&c.0) == letter) {
                    self.put(if right { x } else { w - 1 - x }, y, *colour);
                }
            }
        }
    }

    fn layer(&mut self, layer: Layer, c: &Character, player: bool, tick: u64) {
        let right = c.facing_right;
        let body = if player { PLAYER } else { DUMMY };
        match layer {
            Layer::Body => {
                self.art(right, 0, &TORSO, body);
                self.art(right, LEGS, legs(c, self.size.0), body);
            }
            Layer::Outfit => {
                let look = &OUTFIT_LOOKS[c.loadout.outfit as usize];
                self.art(right, LEGS - 4, &look.art, look.colours);
                self.art(right, LEGS, legs(c, self.size.0), look.colours);
                if c.movement.jet {
                    let rows = look.flame.len() - (tick / 3 % 2) as usize;
                    self.art(right, LEGS - 1, &look.flame[..rows], look.colours);
                }
            }
            Layer::Armour => {
                let look = &ARMOUR_LOOKS[c.loadout.armour as usize];
                self.art(right, 0, look.art, look.colours);
            }
            Layer::Blade => {
                let look = &BLADE_LOOKS[c.loadout.melee as usize];
                self.art(right, 0, look.art, look.colours);
            }
            Layer::Gun => self.gun(&GUN_LOOKS[c.loadout.ranged as usize], c, body),
        }
    }

    /// A hand at chest height and a barrel along the aim. Without an aim the
    /// gun is lowered.
    fn gun(&mut self, look: &Gun, c: &Character, body: Palette) {
        let (w, h) = self.size;
        let ahead = if c.facing_right { 1 } else { -1 };
        let aim = (i32::from(c.input.aim.0), i32::from(c.input.aim.1));
        let (dx, dy) = direction(aim)
            .or_else(|| direction((ahead, 1)))
            .unwrap_or_default();
        // Work to the right and mirror, so both sides look the same.
        let right = if aim.0 == 0 {
            c.facing_right
        } else {
            aim.0 > 0
        };
        let start = (
            w as f32 * 5.0 / GRID.0 as f32,
            h as f32 * 5.5 / GRID.1 as f32,
        );
        let skin = body
            .iter()
            .find(|c| c.0 == b's')
            .map_or(look.colour, |c| c.1);
        let barrel = (look.barrel * h + GRID.1 / 2) / GRID.1;
        for i in 0..=barrel {
            let x = (start.0 + dx.abs() * i as f32).floor() as i32;
            let y = (start.1 + dy * i as f32).floor() as i32;
            let colour = match i {
                0 => skin,
                _ if i == barrel => look.tip,
                _ => look.colour,
            };
            let mut put = |x, y| self.put(if right { x } else { w - 1 - x }, y, colour);
            put(x, y);
            if look.double && i > 0 {
                if dx.abs() > dy.abs() {
                    put(x, y + 1);
                } else {
                    put(x + 1, y);
                }
            }
        }
    }

    /// Darken the world beside and above the figure so it stands out from
    /// every material. The ground below the feet keeps its colour. When hurt,
    /// the figure turns pale and its rim red.
    fn draw(&self, image: &mut Image, (left, top): (i32, i32), hurt: bool) {
        let span = |size: i32| (size - SIDE) / 2..(size + SIDE) / 2;
        for y in span(self.size.1) {
            for x in span(self.size.0) {
                if let Some(colour) = self.get(x, y) {
                    let pale = |c: u8| ((u16::from(c) + 3 * 255) / 4) as u8;
                    let colour = if hurt { colour.map(pale) } else { colour };
                    image.put(left + x, top + y, colour);
                } else if [(x - 1, y), (x + 1, y), (x, y + 1)]
                    .iter()
                    .any(|&(x, y)| self.get(x, y).is_some())
                {
                    if hurt {
                        image.put(left + x, top + y, [255, 20, 50]);
                    } else {
                        image.darken(left + x, top + y);
                    }
                }
            }
        }
    }
}

/// Strides follow the distance covered, so feet do not slide.
fn legs(c: &Character, width: i32) -> &'static Legs {
    let (vx, vy) = c.velocity;
    if c.movement.jet {
        &FLY
    } else if !c.movement.grounded && vy < 0 {
        &RISE
    } else if !c.movement.grounded && vy > 0 {
        &FALL
    } else if vx.abs() >= CELL / 8 {
        let stride = c.position.0.div_euclid(CELL * width * 5 / GRID.0);
        let step = if c.facing_right { stride } else { -stride };
        &RUN[step.rem_euclid(4) as usize]
    } else {
        &STAND
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{Game, Loadout};
    use sim::{Cell, Material, World};

    const SIZES: [(i32, i32); 2] = [(WIDTH, HEIGHT), (8, 16)];
    const STRIDE: i32 = CELL * WIDTH * 5 / 6;

    fn standing() -> Character {
        let mut c = Character::new((20 * CELL, 20 * CELL), Loadout::default());
        c.movement.grounded = true;
        c.input.aim = (30, 0);
        c
    }

    /// Every pose that a player must be able to tell apart.
    fn poses() -> Vec<(&'static str, Character)> {
        let base = standing();
        let mut poses = vec![("stand", base)];
        let mut add = |name, edit: &dyn Fn(&mut Character)| {
            let mut c = base;
            edit(&mut c);
            poses.push((name, c));
        };
        add("face left", &|c| c.facing_right = false);
        for (i, name) in ["run 0", "run 1", "run 2", "run 3"].into_iter().enumerate() {
            add(name, &|c| {
                c.velocity.0 = 320;
                c.position.0 = (4 + i as i32) * STRIDE;
            });
        }
        add("rise", &|c| {
            c.movement.grounded = false;
            c.velocity.1 = -300;
        });
        add("fall", &|c| {
            c.movement.grounded = false;
            c.velocity.1 = 300;
        });
        add("fly", &|c| {
            c.movement.grounded = false;
            c.movement.jet = true;
        });
        add("aim up", &|c| c.input.aim = (0, -30));
        add("aim down", &|c| c.input.aim = (0, 30));
        add("aim back", &|c| c.input.aim = (-30, 0));
        add("hurt", &|c| {
            c.health = FULL_HEALTH / 2;
            c.ticks_since_damage = 0;
        });
        poses
    }

    fn layer(size: (i32, i32), layer: Layer, c: &Character) -> Figure {
        let mut figure = Figure::new(size);
        figure.layer(layer, c, true, 0);
        figure
    }

    fn whole(size: (i32, i32), c: &Character) -> Figure {
        let mut figure = Figure::new(size);
        for layer in LAYERS {
            figure.layer(layer, c, true, 0);
        }
        figure
    }

    fn painted(figure: &Figure) -> impl Iterator<Item = (i32, i32, Rgb)> + '_ {
        (-SIDE..SIDE)
            .flat_map(|y| (-SIDE..SIDE).map(move |x| (x, y)))
            .filter_map(|(x, y)| figure.get(x, y).map(|colour| (x, y, colour)))
    }

    fn differences(a: &Figure, b: &Figure) -> usize {
        let cells = a.cells.iter().flatten().zip(b.cells.iter().flatten());
        cells.filter(|(a, b)| a != b).count()
    }

    /// A grey picture, so both painted and darkened cells show.
    fn canvas(width: i32, height: i32, paint: impl Fn(&mut Image)) -> Vec<[u8; 4]> {
        let mut pixels = vec![[99, 99, 99, 255]; (width * height) as usize];
        paint(&mut Image {
            pixels: &mut pixels,
            width,
        });
        pixels
    }

    fn with(loadout: Loadout, mut c: Character) -> Character {
        c.loadout = loadout;
        c
    }

    type Slot = (Layer, usize, fn(&mut Loadout) -> &mut u8);

    #[test]
    fn each_slot_changes_only_its_own_layer_and_every_item_looks_different() {
        let slots: [Slot; 4] = [
            (Layer::Outfit, OUTFITS.len(), |l| &mut l.outfit),
            (Layer::Armour, ARMOUR.len(), |l| &mut l.armour),
            (Layer::Blade, BLADES.len(), |l| &mut l.melee),
            (Layer::Gun, GUNS.len(), |l| &mut l.ranged),
        ];
        for size in SIZES {
            for (pose, c) in poses() {
                for (slot, count, id) in slots {
                    let item = |i: usize| {
                        let mut loadout = Loadout::default();
                        *id(&mut loadout) = i as u8;
                        with(loadout, c)
                    };
                    for (a, b) in (0..count).flat_map(|b| (0..b).map(move |a| (a, b))) {
                        let (a, b) = (item(a), item(b));
                        for other in LAYERS {
                            let changed =
                                differences(&layer(size, other, &a), &layer(size, other, &b));
                            assert_eq!(changed > 0, other == slot, "{pose} {slot:?} {other:?}");
                        }
                        // Still clear once the other layers cover parts of it.
                        let seen = differences(&whole(size, &a), &whole(size, &b));
                        assert!(seen >= 5, "{pose} {slot:?}: {seen} cells differ");
                    }
                }
            }
        }
    }

    #[test]
    fn every_pose_looks_different() {
        let shown: Vec<_> = poses()
            .into_iter()
            .map(|(name, mut c)| {
                let characters = |c| canvas(100, 60, |image| draw_characters(image, &[c], 0));
                c.position = if name.starts_with("run") {
                    c.position
                } else {
                    (4 * STRIDE, c.position.1)
                };
                // Compare poses in place, not positions.
                let left = c.position.0 / CELL;
                let pixels = characters(c);
                let crop: Vec<_> = (0..60)
                    .flat_map(|y| (left - 14..left + 20).map(move |x| (x, y)))
                    .map(|(x, y)| pixels[(y * 100 + x) as usize])
                    .collect();
                (name, crop)
            })
            .collect();
        for (i, (a, first)) in shown.iter().enumerate() {
            for (b, second) in &shown[..i] {
                let changed = first.iter().zip(second).filter(|(a, b)| a != b).count();
                // Opposite strides only swap the near and far leg.
                assert!(changed >= 5, "{a} and {b}: {changed} pixels differ");
            }
        }
    }

    #[test]
    fn legs_show_the_movement_and_the_jet_burns_below_the_feet() {
        for size in SIZES {
            let bodies: Vec<_> = ["stand", "run 0", "run 1", "run 3", "rise", "fall", "fly"]
                .into_iter()
                .map(|name| {
                    let mut c = poses().into_iter().find(|p| p.0 == name).unwrap().1;
                    // Strides grow with the body.
                    c.position.0 = c.position.0 / STRIDE * (CELL * size.0 * 5 / 6);
                    (name, layer(size, Layer::Body, &c), whole(size, &c))
                })
                .collect();
            for (i, (a, first, all)) in bodies.iter().enumerate() {
                for (b, second, _) in &bodies[..i] {
                    let changed = differences(first, second);
                    assert!(changed >= 5, "{a} and {b}: {changed} cells differ");
                }
                let below = painted(all).any(|p| p.1 >= size.1);
                assert_eq!(below, *a == "fly", "{a}");
            }
        }
    }

    #[test]
    fn only_recent_damage_looks_hurt() {
        let mut c = standing();
        assert!(!hurt(&c), "a fresh character has zero ticks since damage");
        c.health -= 1;
        assert!(hurt(&c));
        c.ticks_since_damage = HURT_TICKS;
        assert!(!hurt(&c));
    }

    #[test]
    fn facing_left_mirrors_every_layer() {
        for size in SIZES {
            for (pose, mut c) in poses() {
                c.position.0 = 0;
                let right = with(
                    Loadout {
                        ranged: 1,
                        armour: 1,
                        ..Loadout::default()
                    },
                    c,
                );
                let mut left = right;
                left.facing_right = !right.facing_right;
                left.input.aim.0 = -right.input.aim.0;
                for each in LAYERS {
                    let left = layer(size, each, &left);
                    let right = layer(size, each, &right);
                    assert_eq!(painted(&left).count(), painted(&right).count());
                    for (x, y, colour) in painted(&right) {
                        assert_eq!(left.get(size.0 - 1 - x, y), Some(colour), "{pose} {each:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_gun_points_along_the_aim() {
        for size in SIZES {
            for (ranged, look) in GUN_LOOKS.iter().enumerate() {
                for aim in [
                    (30, 0),
                    (30, 30),
                    (0, 30),
                    (-30, 30),
                    (-30, 0),
                    (-30, -30),
                    (0, -30),
                    (30, -30),
                ] {
                    let mut c = standing();
                    c.loadout.ranged = ranged as u8;
                    c.input.aim = aim;
                    let figure = layer(size, Layer::Gun, &c);
                    let find = |colour| painted(&figure).find(|p| p.2 == colour).unwrap();
                    let (hand, tip) = (find([255, 214, 186]), find(look.tip));
                    let points = |from: i32, to: i32, aim: i16| {
                        // A second barrel row may shift the tip by one cell.
                        if aim == 0 {
                            from.abs_diff(to) <= 1
                        } else {
                            (to - from) * i32::from(aim.signum()) >= 2
                        }
                    };
                    assert!(points(hand.0, tip.0, aim.0), "{size:?} {ranged} {aim:?}");
                    assert!(points(hand.1, tip.1, aim.1), "{size:?} {ranged} {aim:?}");
                }
            }
        }
    }

    #[test]
    fn the_same_art_fills_any_body_size() {
        for size in [SIZES[0], SIZES[1], (5, 10), (16, 16)] {
            let body = layer(size, Layer::Body, &standing());
            let range = |of: fn(&(i32, i32, Rgb)) -> i32| {
                let all: Vec<_> = painted(&body).map(|p| of(&p)).collect();
                (*all.iter().min().unwrap(), *all.iter().max().unwrap())
            };
            assert_eq!(range(|p| p.0), (0, size.0 - 1));
            assert_eq!(range(|p| p.1), (0, size.1 - 1));
        }
        // A larger body keeps every colour and grows each layer.
        for each in LAYERS {
            let c = with(
                Loadout {
                    armour: 1,
                    ..Loadout::default()
                },
                standing(),
            );
            let (small, large) = (layer((6, 12), each, &c), layer((8, 16), each, &c));
            assert!(painted(&large).count() > painted(&small).count());
            for (_, _, colour) in painted(&small) {
                assert!(painted(&large).any(|p| p.2 == colour), "{each:?}");
            }
        }
    }

    fn bolt(gun: u8, x: i32, y: i32, velocity: Vector) -> Bolt {
        Bolt {
            owner: 0,
            gun,
            position: (x * CELL + 99, y * CELL + 99),
            velocity,
            remaining: 0,
            fired_at: 0,
            hits: 0,
        }
    }

    fn flying(material: Material, x: i32, y: i32) -> Flying {
        Flying {
            owner: 0,
            cell: Cell::new(material),
            position: (x * CELL + 99, y * CELL + 99),
            velocity: (0, 0),
            landing: (0, 0),
            stopped: false,
            handled: 0,
        }
    }

    #[test]
    fn drawing_is_clipped_at_every_world_edge() {
        const MARGIN: i32 = 40;
        let (w, h) = (24, 18);
        for y in (-30..h + 30).step_by(3) {
            for x in (-30..w + 30).step_by(3) {
                let all = |offset: i32| {
                    move |image: &mut Image| {
                        let (x, y) = (x + offset, y + offset);
                        let mut c = standing();
                        c.position = (x * CELL, y * CELL);
                        c.movement.jet = true;
                        draw_flying(image, &flying(Material::Acid, x, y - 3));
                        draw_characters(image, &[c], 0);
                        draw_bolt(image, &bolt(0, x + 9, y, (-900, 900)));
                    }
                };
                let small = canvas(w, h, all(0));
                let wide = w + 2 * MARGIN;
                let large = canvas(wide, h + 2 * MARGIN, all(MARGIN));
                for (i, pixel) in small.iter().enumerate() {
                    let (px, py) = (i as i32 % w, i as i32 / w);
                    let same = (py + MARGIN) * wide + px + MARGIN;
                    assert_eq!(*pixel, large[same as usize], "({x}, {y}) at ({px}, {py})");
                }
            }
        }
    }

    #[test]
    fn colours_stand_out_against_every_material() {
        let materials: Vec<[u8; 4]> = [
            Material::Empty,
            Material::Alloy,
            Material::Regolith,
            Material::Coolant,
            Material::Plasma,
            Material::Acid,
            Material::Steam,
        ]
        .into_iter()
        .flat_map(|material| {
            let mut world = World::new(16, 16, 1).unwrap();
            for i in 0..256 {
                world.set(i % 16, i / 16, Cell::new(material)).unwrap();
            }
            let mut pixels = vec![0; 1024];
            crate::frame::rgba(&world, &mut pixels).unwrap();
            pixels.as_chunks().0.to_vec()
        })
        .collect();
        let mut palettes = vec![PLAYER, DUMMY];
        palettes.extend(OUTFIT_LOOKS.iter().map(|look| look.colours));
        palettes.extend(ARMOUR_LOOKS.iter().map(|look| look.colours));
        palettes.extend(BLADE_LOOKS.iter().map(|look| look.colours));
        let colours = palettes
            .into_iter()
            .flatten()
            .map(|c| c.1)
            .chain(GUN_LOOKS.iter().flat_map(|look| [look.colour, look.tip]))
            .chain([FLYING[2], FLYING[3], FLYING[5]]);
        for colour in colours {
            for material in &materials {
                let square: i32 = colour
                    .iter()
                    .zip(material)
                    .map(|(&a, &b)| (i32::from(a) - i32::from(b)).pow(2))
                    .sum();
                assert!(square >= 60 * 60, "{colour:?} on {material:?}: {square}");
            }
        }
    }

    #[test]
    fn a_dark_rim_surrounds_the_body_but_not_the_ground() {
        let pixels = canvas(60, 60, |image| draw_characters(image, &[standing()], 0));
        let at = |x: i32, y: i32| pixels[(y * 60 + x) as usize];
        assert_eq!(at(22, 19), [33, 33, 33, 255]);
        assert_eq!(at(20 + WIDTH, 20 + 1), [99, 99, 99, 255]);
        assert_eq!(at(20 + WIDTH, 20 + HEIGHT - 1), [33, 33, 33, 255]);
        for x in 0..60 {
            assert_eq!(at(x, 20 + HEIGHT), [99, 99, 99, 255]);
        }
    }

    #[test]
    fn bolts_and_flying_cells_have_their_own_looks() {
        for (gun, look) in GUN_LOOKS.iter().enumerate() {
            let pixels = canvas(40, 40, |image| {
                draw_bolt(image, &bolt(gun as u8, 20, 20, (1536, 0)));
            });
            let row = &pixels[20 * 40..21 * 40];
            let rgb = |[r, g, b]: Rgb| [r, g, b, 255];
            assert_eq!(row[20], rgb(look.tip));
            assert_eq!(row[21], [99, 99, 99, 255]);
            let tail = 20 - look.tail as usize;
            assert!(row[tail..20].iter().all(|&p| p == rgb(look.colour)));
            assert_eq!(row[tail - 1], [99, 99, 99, 255]);
        }
        assert_ne!(GUN_LOOKS[0].colour, GUN_LOOKS[1].colour);
        for material in [Material::Regolith, Material::Coolant, Material::Acid] {
            let pixels = canvas(9, 9, |image| draw_flying(image, &flying(material, 4, 5)));
            let [r, g, b] = FLYING[material as usize];
            for (i, pixel) in pixels.iter().enumerate() {
                let expected = if i == 5 * 9 + 4 {
                    [r, g, b, 255]
                } else {
                    [99, 99, 99, 255]
                };
                assert_eq!(*pixel, expected);
            }
        }
    }

    #[test]
    fn the_dead_are_not_drawn_and_the_player_is_in_front() {
        let mut dead = standing();
        dead.health = 0;
        let blank = canvas(60, 60, |_| {});
        assert_eq!(
            canvas(60, 60, |image| draw_characters(image, &[dead], 0)),
            blank
        );
        let both = [standing(), standing()];
        assert_eq!(
            canvas(60, 60, |image| draw_characters(image, &both, 0))[21 * 60 + 23],
            [255, 45, 175, 255]
        );
        assert_ne!(
            canvas(60, 60, |image| draw_characters(image, &[dead, both[1]], 0)),
            canvas(60, 60, |image| draw_characters(image, &both[..1], 0)),
            "dummies differ from the player"
        );
    }

    #[test]
    fn the_arena_shows_every_character_and_other_scenes_are_untouched() {
        let show = |game: &Game| {
            let mut before = vec![0; game.world().cells().len() * 4];
            crate::frame::rgba(game.world(), &mut before).unwrap();
            let mut after = before.clone();
            draw(game, &mut after);
            assert!(after.chunks(4).all(|p| p[3] == 255));
            (before, after)
        };
        let game = Game::arena(42);
        let (before, after) = show(&game);
        for c in game.characters() {
            let (left, top) = cell(c.position);
            for y in top..top + HEIGHT {
                let changed = (left..left + WIDTH)
                    .map(|x| (y * 320 + x) as usize * 4)
                    .filter(|&i| before[i..i + 4] != after[i..i + 4])
                    .count();
                assert!(changed >= 3, "row {y}");
            }
        }
        let (before, after) = show(&Game::without_player(sim::scene::chamber(42)));
        assert_eq!(before, after);
    }
}
