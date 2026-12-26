//! Metal and the wall behind the scene, painted once in code on a grid of art
//! pixels as height and colour. The direction a surface faces comes from its
//! height.
//!
//! The metal sheet covers the whole picture, not only today's metal, so metal
//! painted later has a surface too. The shader finds the edges in the live
//! cells.
use super::scene::ART;
use game::{Game, Lamp};
use sim::{Material, World};
use viewer::art::{self, Area, Setting, hash};

type Colour = [f32; 3];
const W: i32 = ART.0 as i32;
const H: i32 = ART.1 as i32;

const STEEL: Colour = [0.40, 0.44, 0.50];
const DARK: Colour = [0.22, 0.24, 0.29];
const TEAL: Colour = [0.16, 0.38, 0.40];
const RUST: Colour = [0.52, 0.27, 0.15];
const BRICK: Colour = [0.34, 0.27, 0.33];
const CONCRETE: Colour = [0.36, 0.35, 0.42];

const BOARD: Colour = [0.10, 0.10, 0.13];
const CORD: Colour = [0.07, 0.07, 0.09];

/// One painted picture of the whole scene.
pub struct Sheet {
    /// RGBA8. Alpha is 0 where the wall is open to the sky.
    pub colour: Vec<u8>,
    /// RGBA8: the direction it faces, gloss and height.
    pub surface: Vec<u8>,
}

/// `world` is the scene at tick 0.
pub fn metal(world: &World) -> Sheet {
    sheet(world).picture()
}

/// The back wall with what is fixed to it: posts, cables and the boards of
/// its lamps. The boards stay when a lamp breaks. Whatever hangs in the open
/// hangs from the metal of its world.
pub fn wall(game: &Game) -> Sheet {
    behind(game, game.lamps())
}
/// The same with the boards of other lamps.
pub fn behind(game: &Game, lamps: &[Lamp]) -> Sheet {
    let (setting, world) = (art::setting(game), game.world());
    let mut wall = bricks(setting);
    posts(&mut wall, setting, world);
    for &(from, to, sag, thick) in setting.cables {
        wall.cable(from, to, sag, thick);
    }
    boards(&mut wall, world, lamps);
    if let Some((door, _)) = game.door() {
        eye(&mut wall, door.eye);
    }
    wall.picture()
}

/// Smooth noise from 0 to 1.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |f: f32| f * f * (3.0 - 2.0 * f);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let corner = |a: i32, b: i32| hash(ix as i32 + a, iy as i32 + b, seed);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * fx;
    let low = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * fx;
    top + (low - top) * fy
}
fn clouds(x: f32, y: f32, seed: u32) -> f32 {
    noise(x, y, seed) * 0.5
        + noise(x * 2.1, y * 2.1, seed + 1) * 0.3
        + noise(x * 4.3, y * 4.3, seed + 2) * 0.2
}
fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}
fn dim(a: Colour, k: f32) -> Colour {
    a.map(|c| c * k)
}

#[derive(Clone, Copy, Default)]
struct Pixel {
    colour: Colour,
    height: f32,
    gloss: f32,
    solid: bool,
}

struct Layer(Vec<Pixel>);

impl Layer {
    fn new() -> Self {
        Self(vec![Pixel::default(); (W * H) as usize])
    }
    fn at(&mut self, x: i32, y: i32) -> Option<&mut Pixel> {
        ((0..W).contains(&x) && (0..H).contains(&y)).then(|| &mut self.0[(y * W + x) as usize])
    }
    fn each(&mut self, r: Area, mut paint: impl FnMut(i32, i32, &mut Pixel)) {
        for y in r[1].max(0)..r[3].min(H) {
            for x in r[0].max(0)..r[2].min(W) {
                paint(x, y, &mut self.0[(y * W + x) as usize]);
            }
        }
    }
    /// A raised plate with a bevel, worn edges and streaks.
    fn plate(&mut self, r: Area, colour: Colour, z: f32, gloss: f32) {
        self.each(r, |x, y, p| {
            let edge = (x - r[0]).min(r[2] - 1 - x).min(y - r[1]).min(r[3] - 1 - y);
            let n = clouds(x as f32 * 0.13, y as f32 * 0.09, 7);
            let streak = noise(x as f32 * 0.7, y as f32 * 0.04, 9);
            let wear = if edge == 0 && hash(x, y, 3) > 0.55 {
                0.35
            } else {
                0.0
            };
            let c = dim(colour, 0.72 + 0.35 * n + 0.18 * streak);
            let c = mix(c, RUST, ((n - 0.58) * 3.0).clamp(0.0, 0.55));
            *p = Pixel {
                colour: mix(c, [0.75, 0.78, 0.82], wear),
                height: z + (edge as f32).min(2.0) * 0.55 + n * 0.25,
                gloss: gloss * (1.1 - n * 0.8),
                solid: true,
            };
        });
    }
    /// A bolt head with a rust run below.
    fn bolt(&mut self, x: i32, y: i32) {
        for i in 1..9 {
            let k = hash(x, y, 5) * (1.0 - i as f32 / 9.0) * 0.5;
            if let Some(p) = self.at(x + i32::from(hash(x, i, 6) > 0.7), y + 1 + i)
                && p.solid
            {
                p.colour = mix(p.colour, RUST, k);
            }
        }
        self.each([x, y, x + 2, y + 2], |_, _, p| {
            p.height += 1.1;
            p.colour = mix(p.colour, [0.7, 0.72, 0.76], 0.35);
            p.gloss = 0.8;
        });
    }
    /// Rows of plates, every other row shifted by half a plate.
    fn panels(&mut self, r: Area, step: (i32, i32), colours: &[Colour], z: f32, gloss: f32) {
        for (row, y) in (r[1]..r[3]).step_by(step.1 as usize).enumerate() {
            let first = r[0] - (row as i32 % 2) * step.0 / 2;
            for x in (first..r[2]).step_by(step.0 as usize) {
                let plate = [
                    x.max(r[0]),
                    y,
                    (x + step.0).min(r[2]),
                    (y + step.1).min(r[3]),
                ];
                let k = hash(x, y, 11);
                let colour = colours[(k * colours.len() as f32) as usize % colours.len()];
                self.plate(plate, dim(colour, 0.85 + 0.3 * hash(x, y, 12)), z, gloss);
                if plate[2] - plate[0] <= 14 || plate[3] - plate[1] <= 11 {
                    continue;
                }
                self.bolt(plate[0] + 3, plate[1] + 3);
                self.bolt(plate[2] - 5, plate[1] + 3);
                if k > 0.72 {
                    // Vents.
                    for top in (plate[1] + 6..).step_by(3).take(3) {
                        self.each([plate[0] + 7, top, plate[2] - 7, top + 1], |_, _, p| {
                            p.height -= 1.2;
                            p.colour = dim(p.colour, 0.35);
                        });
                    }
                }
            }
        }
    }
    fn pipe(&mut self, r: Area, colour: Colour, z: f32) {
        let flat = r[2] - r[0] > r[3] - r[1];
        let (low, high) = if flat { (r[1], r[3]) } else { (r[0], r[2]) };
        let radius = (high - low) as f32 / 2.0;
        self.each(r, |x, y, p| {
            let (across, along) = if flat { (y, x) } else { (x, y) };
            let d = (across as f32 + 0.5 - (low + high) as f32 / 2.0) / radius;
            let n = clouds(x as f32 * 0.1, y as f32 * 0.1, 21);
            let joint = along.rem_euclid(46);
            let c = mix(dim(colour, 0.75 + 0.45 * n), RUST, (n - 0.55) * 2.4);
            *p = Pixel {
                colour: if joint == 5 || joint == 45 {
                    dim(c, 0.45)
                } else {
                    c
                },
                height: z
                    + (1.0 - d * d).max(0.0).sqrt() * radius * 0.85
                    + if joint < 5 { 1.4 } else { 0.0 },
                gloss: 0.9 - n * 0.6,
                solid: true,
            };
        });
    }
    /// A floor with slots.
    fn grating(&mut self, r: Area) {
        self.plate(r, STEEL, 3.0, 0.7);
        self.each([r[0] + 1, r[1] + 2, r[2] - 1, r[3] - 1], |x, _, p| {
            if x % 4 < 2 {
                p.height -= 2.0;
                p.colour = dim(p.colour, 0.3);
            }
        });
    }
    /// A cable that sags between two points.
    fn cable(&mut self, a: (i32, i32), b: (i32, i32), sag: f32, thick: i32) {
        let [ax, ay, bx, by] = [a.0, a.1, b.0, b.1].map(|v| v as f32);
        let steps = ((bx - ax).abs() + (by - ay).abs() + sag) as i32 * 2;
        for i in 0..=steps {
            let t = i as f32 / steps.max(1) as f32;
            let x = (ax + (bx - ax) * t) as i32;
            let y = (ay + (by - ay) * t + sag * 4.0 * t * (1.0 - t)) as i32;
            for k in 0..thick {
                if let Some(p) = self.at(x, y + k) {
                    *p = Pixel {
                        colour: CORD,
                        height: p.height.max(2.0) + if k == 0 { 2.0 } else { 1.0 },
                        gloss: 0.3,
                        solid: true,
                    };
                }
            }
        }
    }
    fn picture(&self) -> Sheet {
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let mut colour = Vec::with_capacity(self.0.len() * 4);
        let mut surface = Vec::with_capacity(self.0.len() * 4);
        for y in 0..H {
            for x in 0..W {
                let p = self.0[(y * W + x) as usize];
                let height = |dx: i32, dy: i32| {
                    let (x, y) = ((x + dx).clamp(0, W - 1), (y + dy).clamp(0, H - 1));
                    let q = self.0[(y * W + x) as usize];
                    if q.solid { q.height } else { p.height - 1.5 }
                };
                let (gx, gy) = (height(-1, 0) - height(1, 0), height(0, -1) - height(0, 1));
                let length = (gx * gx + gy * gy + 2.2).sqrt();
                // Recesses are darker than their surroundings.
                let around = (height(-2, 0) + height(2, 0) + height(0, -2) + height(0, 2)) / 4.0;
                let open = (1.0 - (around - p.height).max(0.0) * 0.16).clamp(0.45, 1.0);
                colour.extend(p.colour.map(|c| byte(c * open)));
                colour.push(if p.solid { 255 } else { 0 });
                surface.extend([
                    byte(gx / length * 0.5 + 0.5),
                    byte(gy / length * 0.5 + 0.5),
                    byte(p.gloss),
                    byte(p.height / 16.0),
                ]);
            }
        }
        Sheet { colour, surface }
    }
}

/// The scene's metal as rectangles of art pixels, the widest first in each row.
fn beams(world: &World) -> Vec<Area> {
    let (width, height) = (world.width(), world.height());
    let metal = |x, y| {
        world
            .get(x, y)
            .is_some_and(|c| c.material == Material::Alloy)
    };
    let mut taken = vec![false; (width * height) as usize];
    let mut out = vec![];
    for y in 0..height {
        for x in 0..width {
            let free = |x, y, taken: &[bool]| metal(x, y) && !taken[(y * width + x) as usize];
            if !free(x, y, &taken) {
                continue;
            }
            let right = (x..width).find(|&x| !free(x, y, &taken)).unwrap_or(width);
            let full = |y| (x..right).all(|x| free(x, y, &taken));
            let bottom = (y..height).find(|&y| !full(y)).unwrap_or(height);
            for y in y..bottom {
                let row = (y * width) as usize;
                taken[row + x as usize..row + right as usize].fill(true);
            }
            out.push([x, y, right, bottom].map(|v| 2 * v as i32));
        }
    }
    out
}

fn sheet(world: &World) -> Layer {
    let mut m = Layer::new();
    m.panels(
        [0, 0, W, H],
        (52, 18),
        &[STEEL, DARK, DARK, TEAL],
        0.0,
        0.55,
    );
    for r in beams(world) {
        let (width, height) = (r[2] - r[0], r[3] - r[1]);
        let colour = [STEEL, RUST, TEAL][(hash(r[0], r[1], 13) * 2.99) as usize];
        if height > 12 && width > 12 {
            // Thick ground keeps its panels. Only its top is a floor.
            m.grating([r[0], r[1], r[2], r[1] + 6]);
        } else if height > 4 && width > 12 {
            m.grating(r);
            m.each([r[0], r[1] + 2, r[2], r[3]], |_, _, p| {
                p.colour = mix(p.colour, dim(colour, 0.8), 0.45);
            });
        } else {
            m.plate(r, colour, 2.0, 0.6);
        }
        // A seam with bolts every 20 cells breaks up long beams.
        if (5..=12).contains(&height) {
            for x in (r[0] + 40..r[2] - 6).step_by(40) {
                m.plate([x, r[1], x + 6, r[3]], STEEL, 4.0, 0.8);
                m.bolt(x + 2, r[1] + 2);
            }
        }
    }
    m
}

/// How far down the wall is broken off at a column, in art pixels.
fn broken(setting: &Setting, x: i32) -> f32 {
    let ragged = 40.0 * (clouds(x as f32 * 0.045, 3.0, 51) - 0.5) + 6.0 * hash(x / 5, 0, 52);
    let top = setting.wall.iter().find(|(end, _)| x < *end);
    top.map_or(-99.0, |t| t.1) + ragged
}

/// Brickwork and concrete ribs, broken open to the sky.
fn bricks(setting: &Setting) -> Layer {
    let mut l = Layer::new();
    l.each([0, 0, W, H], |x, y, p| {
        if (y as f32) < broken(setting, x) + 5.0 * hash(x / 5, y / 4, 52) {
            return;
        }
        let row = y.div_euclid(7);
        let along = x + (row % 2) * 7;
        let (inside, brick) = (along.rem_euclid(14), along.div_euclid(14));
        let n = clouds(x as f32 * 0.05, y as f32 * 0.05, 53);
        let plaster = clouds(x as f32 * 0.022 + 9.0, y as f32 * 0.03, 54) > 0.52;
        let damp = noise(x as f32 * 0.35, y as f32 * 0.02, 56);
        let (colour, height) = if plaster {
            (dim(CONCRETE, 0.7 + 0.4 * n), 1.6 + n)
        } else if inside == 0 || y.rem_euclid(7) == 0 {
            (dim(BRICK, 0.4), 0.0)
        } else {
            (
                dim(BRICK, 0.75 + 0.4 * hash(brick, row, 55)),
                1.0 + 0.5 * hash(brick, row, 57) + 0.3 * hash(x, y, 58),
            )
        };
        *p = Pixel {
            colour: dim(colour, 0.62 + 0.5 * damp),
            height,
            gloss: 0.25 * damp,
            solid: true,
        };
    });
    for &left in setting.ribs {
        l.each([left, 0, left + 14, H], |x, y, p| {
            if p.solid {
                let edge = (x - left).min(left + 13 - x) as f32;
                let n = clouds(x as f32 * 0.1, y as f32 * 0.07, 61);
                *p = Pixel {
                    colour: dim(CONCRETE, 0.7 + 0.5 * n),
                    height: 3.0 + edge.min(3.0) * 0.8,
                    gloss: 0.15,
                    solid: true,
                };
            }
        });
    }
    for &r in setting.windows {
        window(&mut l, r);
    }
    let kinds = [dim(STEEL, 0.7), dim(RUST, 0.8), dim(TEAL, 0.7)];
    for &(r, kind) in setting.pipes {
        l.pipe(r, kinds[kind], 3.0);
    }
    for &r in setting.panels {
        l.panels(r, (28, 18), &[DARK, TEAL], 2.0, 0.4);
    }
    l
}

/// A tall window without glass. Its bars are left.
fn window(l: &mut Layer, r: Area) {
    let [left, top, right, bottom] = r;
    l.plate([left - 4, top - 4, right + 4, bottom + 5], DARK, 3.0, 0.4);
    l.each(r, |_, _, p| *p = Pixel::default());
    for x in (left + 18..right - 6).step_by(19) {
        l.plate([x, top, x + 3, bottom], DARK, 3.0, 0.4);
    }
    for y in (top + 26..bottom - 8).step_by(28) {
        l.plate([left, y, right, y + 2], DARK, 3.0, 0.4);
    }
}

/// The first art pixel below the metal over this one.
fn metal_above(world: &World, (x, y): (i32, i32)) -> Option<i32> {
    let metal = |y: i32| {
        world
            .get((x / 2) as u32, y as u32)
            .is_some_and(|c| c.material == Material::Alloy)
    };
    let from = y / 2;
    (0..from).rev().find(|&y| metal(y)).map(|y| 2 * y + 2)
}

/// Lattice posts from the ground to the platforms above.
fn posts(l: &mut Layer, setting: &Setting, world: &World) {
    for &(x, foot) in setting.posts {
        let Some(top) = metal_above(world, (x, foot - 8)) else {
            continue;
        };
        l.each([x, top, x + 6, foot], |px, y, p| {
            let across = px - x;
            let lace =
                (y - top + across).rem_euclid(12) < 2 || (y - top - across).rem_euclid(12) < 2;
            if across == 0 || across == 5 || lace {
                *p = Pixel {
                    colour: dim(STEEL, 0.55),
                    height: 5.0,
                    gloss: 0.4,
                    solid: true,
                };
            }
        });
    }
}

/// The round eye of a door on its plate.
fn eye(l: &mut Layer, (x, y): (i32, i32)) {
    l.plate([x - 8, y - 6, x + 8, y + 7], STEEL, 4.0, 0.7);
    l.each([x - 4, y - 4, x + 5, y + 5], |px, py, p| {
        let far = (px - x).pow(2) + (py - y).pow(2);
        if far <= 18 {
            p.colour = if far <= 8 { [0.05, 0.05, 0.09] } else { DARK };
            p.height = if far <= 8 { 3.0 } else { 6.0 };
            p.gloss = 0.9;
        }
    });
}

/// A dark board behind each sign, with its tubes unlit. In the open it hangs
/// on two rods.
fn boards(l: &mut Layer, world: &World, lamps: &[Lamp]) {
    let area = |lamp: &Lamp| lamp.area.map(i32::from);
    for (i, lamp) in lamps.iter().enumerate() {
        if !art::is_sign(lamp) {
            if lamp.caged {
                let [left, top, right, _] = area(lamp);
                l.plate([left - 2, top - 3, right + 2, top], DARK, 6.0, 0.6);
            }
            continue;
        }
        // Lamps that break together share a board.
        let same = |l: &&Lamp| l.id == lamp.id && art::is_sign(l);
        if lamps[..i].iter().any(|l| same(&l)) {
            continue;
        }
        let mut r = area(lamp);
        for other in lamps.iter().filter(same).map(area) {
            r = [
                r[0].min(other[0]),
                r[1].min(other[1]),
                r[2].max(other[2]),
                r[3].max(other[3]),
            ];
        }
        let r = [r[0] - 4, r[1] - 4, r[2] + 4, r[3] + 4];
        for x in [r[0] + 5, r[2] - 6] {
            let open = l.at(x, r[1] - 1).is_some_and(|p| !p.solid);
            if let Some(top) = metal_above(world, (x, r[1])).filter(|_| open) {
                l.cable((x, top), (x, r[1]), 0.0, 1);
            }
        }
        l.plate(r, BOARD, 5.0, 0.5);
    }
    for lamp in lamps.iter().filter(|l| art::is_sign(l)) {
        let colour = lamp.colour.map(|c| 0.10 + 0.12 * f32::from(c) / 255.0);
        for (x, y) in art::tubes(lamp) {
            if let Some(p) = l.at(x, y) {
                p.colour = colour;
                p.height += 1.0;
                p.gloss = 0.8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metal_has_a_surface_everywhere_and_the_wall_is_open_above() {
        let game = game::Game::arena(42);
        let (wall, metal) = (wall(&game), metal(game.world()));
        let size = (W * H) as usize;
        for m in [&wall, &metal] {
            assert_eq!((m.colour.len(), m.surface.len()), (size * 4, size * 4));
        }
        let [wall, metal] = [&wall, &metal].map(|m| m.colour.as_chunks::<4>().0);
        // Whatever cell is painted later, it is not a black hole.
        for (i, p) in metal.iter().enumerate() {
            assert!(p[3] == 255 && p[..3].iter().any(|&c| c > 8), "{i}: {p:?}");
        }
        let open = wall.iter().filter(|p| p[3] == 0).count();
        assert!((size / 10..size / 2).contains(&open), "{open} open pixels");
        let ground = &wall[(300 * W) as usize..(301 * W) as usize];
        assert!(ground.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn beams_cover_all_metal_once() {
        let game = game::Game::arena(42);
        let mut cover = vec![0; 320 * 180];
        for [left, top, right, bottom] in beams(game.world()) {
            for y in top / 2..bottom / 2 {
                for x in left / 2..right / 2 {
                    cover[(y * 320 + x) as usize] += 1;
                }
            }
        }
        for (cell, n) in game.world().cells().iter().zip(cover) {
            assert_eq!(n, i32::from(cell.material == Material::Alloy));
        }
    }

    #[test]
    fn painting_is_the_same_every_time() {
        let game = game::Game::arena(42);
        let paint = || [metal(game.world()), wall(&game)].map(|m| (m.colour, m.surface));
        assert!(paint() == paint());
    }

    #[test]
    fn a_sign_has_a_board_with_dark_tubes_and_hangs_from_metal() {
        let game = game::Game::arena(42);
        let bare = behind(&game, &[]).colour;
        let full = wall(&game).colour;
        let at = |picture: &[u8], x: usize, y: usize| {
            let i = (y * 640 + x) * 4;
            <[u8; 4]>::try_from(&picture[i..i + 4]).unwrap()
        };
        // RAMEN hangs in front of the sky, below a platform that ends at 96.
        assert_eq!(at(&bare, 594, 113)[3], 0);
        assert_eq!(at(&full, 594, 113)[3], 255);
        assert_eq!(at(&bare, 589, 105)[3], 0);
        assert_eq!(at(&full, 589, 105)[3], 255);
        assert_eq!(at(&full, 589, 105), at(&full, 589, 100));
        // Unlit tubes are still lighter than the board, which has some rust.
        let tubes = art::tubes(&game.lamps()[3]);
        let mean = |lit: bool| {
            let inside = (116..123).flat_map(|y| (588..617).map(move |x| (x, y)));
            let red: Vec<_> = inside
                .filter(|p| tubes.contains(p) == lit)
                .map(|(x, y)| u32::from(at(&full, x as usize, y as usize)[0]))
                .collect();
            red.iter().sum::<u32>() / red.len() as u32
        };
        assert!(mean(true) > mean(false) + 10);
    }

    /// In both levels.
    #[test]
    fn whatever_moves_on_the_wall_is_in_free_cells() {
        for game in [Game::arena(42), Game::hall(42)] {
            let setting = art::setting(&game);
            let ends = [setting.torn, setting.leak].map(Option::unwrap);
            for (x, y) in ends {
                let cell = game.world().get(x as u32 / 2, y as u32 / 2).unwrap();
                assert_eq!(cell.material, Material::Empty, "{x}, {y}");
            }
            let end = ((ends[0].1 * W + ends[0].0) * 4) as usize;
            assert_eq!(wall(&game).colour[end + 3], 255);
        }
    }

    /// No rain falls in the dark level, so the sky shows only in its windows.
    #[test]
    fn the_dark_level_is_open_only_at_its_windows() {
        let game = Game::hall(42);
        let setting = art::setting(&game);
        let wall = wall(&game).colour;
        for (i, p) in wall.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (i as i32 % W, i as i32 / W);
            let mut windows = setting.windows.iter();
            let inside = windows.any(|r| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y));
            assert!(p[3] == 255 || inside, "{x}, {y}");
        }
        for r in setting.windows {
            for (x, y) in (r[1]..r[3]).flat_map(|y| (r[0]..r[2]).map(move |x| (x, y))) {
                let cell = game.world().get(x as u32 / 2, y as u32 / 2).unwrap();
                assert_eq!(cell.material, Material::Empty, "{x}, {y}");
            }
        }
    }
}
