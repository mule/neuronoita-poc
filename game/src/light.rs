//! The light the rules read, worked out from the scene's lamps and whatever
//! shines this tick. See docs/epic-4.md.
//!
//! One tile covers 2x2 cells. In a flat world the light of a small lamp falls
//! with distance, not with its square: light = power / distance. The picture
//! does the same sum on the graphics card, so both start from equal numbers.
//!
//! Shadows spread outwards from the lamp. A tile takes the light of the one or
//! two tiles between it and the lamp and dims it by what stands in the tile.
//! That is one visit per tile and lamp, with no rays.
use crate::{CELL, Character, Game, MAX_CHARACTERS, Vector, WIDTH, digest::feed};
use sim::{
    Material::{self, *},
    World,
};

/// Half cells along the side of a tile.
const TILE: i32 = 4;
/// Light units per unit of brightness in the picture.
pub const UNIT: u32 = 65536;
/// Light weaker than this is not followed further. About 1% of `HALF_LIT`.
const FAINT: u32 = 80;
/// Light at which a body counts as half visible.
const HALF_LIT: u32 = 7000;
/// Below this visibility a body is hidden.
pub const HIDDEN: u8 = 50;
/// Above this visibility a body is lit.
pub const LIT: u8 = 130;
/// Cones are full inside the first angle and gone at the second, as cosines
/// in 1/1024. About 13 and 21 degrees to each side.
pub const CONE: (i32, i32) = (997, 956);
/// A little more than the sine of the second angle, in 1/1024.
const CONE_SIDE: i32 = 372;
/// All of a light, for `cast`.
const WHOLE: u32 = 4096;
/// Half cells of a long lamp that one point stands for.
const STEP: i32 = 16;

/// Ticks that a gun's flash lasts. Its power falls evenly.
const FLASH: u8 = 6;
/// Lights that one character can have: torch, its spill, flash and jet.
const LIGHTS_EACH: usize = 4;

/// A lamp or sign, fixed and part of the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamp {
    /// Lamps with the same id break together.
    pub id: u8,
    /// Left, top, right and bottom in half cells, the art's pixels. The right
    /// and bottom edges are outside.
    pub area: [i16; 4],
    pub colour: [u8; 3],
    /// Light of the whole lamp at a distance of one half cell, on the scale of
    /// `Game::light_at`. See `power`.
    pub power: u32,
    /// Bolts pass it, only dust puts it out.
    pub caged: bool,
}

/// Torch, gun flash, jet or blade. Rebuilt every tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    /// Half cells.
    pub at: (i32, i32),
    /// As in `Lamp`.
    pub power: u32,
    pub colour: [u8; 3],
    /// Direction with length 1024, or None to shine all round.
    pub cone: Option<(i32, i32)>,
}

/// A small fixed amount of light for a room that bounced light brightens in
/// the picture. The rules do not follow bounces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomLight {
    /// As in `Lamp`.
    pub area: [i16; 4],
    /// Added to every tile inside, on the scale of `Game::light_at`.
    pub light: u32,
}

/// The power of a lamp or sign from its lit pixels, the art's half cells.
/// `gain` is the light of one pixel in percent, as the picture draws it.
pub const fn power([r, g, b]: [u8; 3], pixels: u32, gain: u32) -> u32 {
    // Red and green count 40% each and blue 20%. The light of a pixel spreads
    // over a circle: 9804 / 65536 is 0.94 / 2 pi, and 0.94 is the average
    // flicker of the tubes.
    let (r, g, b) = (r as u64, g as u64, b as u64);
    let weight = (2 * r * r + 2 * g * g + b * b) / 5;
    let power = weight as u128 * pixels as u128 * gain as u128 * 9804 / 100 / 65025;
    if power > u32::MAX as u128 {
        u32::MAX
    } else {
        power as u32
    }
}

/// Everything about light that lasts from one tick to the next.
#[derive(Default)]
pub(crate) struct State {
    pub lamps: Box<[Lamp]>,
    pub rooms: Box<[RoomLight]>,
    /// One for each lamp. Set by `break_lamp`.
    pub broken: Box<[bool]>,
    pub lights: Vec<Light>,
    /// Index of the lamp worked out this tick.
    pub turn: u8,
    /// Ticks of gun flash left, one for each character.
    flashes: Box<[u8]>,
    grid: Grid,
}

impl State {
    /// `world` is the scene at tick 0. All its light is worked out here, so
    /// the first tick starts from finished light.
    pub fn new(
        world: &World,
        characters: &[Character],
        lamps: Vec<Lamp>,
        rooms: Vec<RoomLight>,
    ) -> Self {
        assert!(lamps.len() <= usize::from(u8::MAX), "too many lamps");
        let mut state = Self {
            broken: vec![false; lamps.len()].into_boxed_slice(),
            lamps: lamps.into_boxed_slice(),
            rooms: rooms.into_boxed_slice(),
            ..Self::default()
        };
        if characters.is_empty() {
            return state;
        }
        state.flashes = vec![0; characters.len()].into_boxed_slice();
        // No tick may allocate, so make room for everything that can shine.
        state.lights = Vec::with_capacity(MAX_CHARACTERS * LIGHTS_EACH);
        state.grid = Grid::new(world, &state.lamps);
        state.list_lights(world, characters, 0);
        if state.has_light() {
            state.grid.occupy(world);
            for (layer, lamp) in state.grid.layers.iter_mut().zip(&state.lamps) {
                layer.look(world, lamp);
                state.grid.cast.lamp(layer, lamp);
            }
            state.grid.add_up(&state.rooms);
            state.grid.shine(&state.lights);
        }
        state
    }

    /// Put out every lamp with this id, from the next light step on. False if
    /// nothing changed: no such lamp, already broken, or in a cage.
    pub fn break_lamp(&mut self, id: u8) -> bool {
        let same = || self.lamps.iter().enumerate().filter(|(_, l)| l.id == id);
        if same().any(|(_, l)| l.caged) {
            return false;
        }
        let mut changed = false;
        for (i, _) in same() {
            changed |= !std::mem::replace(&mut self.broken[i], true);
        }
        changed
    }

    /// The light of lamps and rooms alone, without torches and flashes, at a
    /// point in half cells.
    pub fn fixed_at(&self, x: i32, y: i32) -> u32 {
        self.grid.read(&self.grid.fixed, x, y)
    }

    fn has_light(&self) -> bool {
        !(self.lamps.is_empty() && self.rooms.is_empty() && self.lights.is_empty())
    }

    /// Last in the tick, so the guards of the next one read finished light.
    ///
    /// A break shows at once. Anything else that changes a lamp's light shows
    /// when it is that lamp's turn, so at most one lamp is worked out per tick.
    /// Bit i of `fired` marks a shot by character i, from `ranged::step`.
    ///
    /// Nothing here allocates. This counts the heap calls of 600 ticks with
    /// eight characters who all have torches, shots, jets, breaking lamps and
    /// falling dust.
    ///
    /// ```standalone_crate
    /// use game::{Game, Input, Lamp, scene};
    /// use sim::{Cell, Material::*};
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
    /// scene.characters.extend_from_within(..);
    /// for c in &mut scene.characters {
    ///     c.torch = true;
    /// }
    /// // Out of the line of fire.
    /// scene.lamps.push(Lamp { id: 99, area: [8, 8, 40, 12], ..scene.lamps[0] });
    /// let mut game = Game::from_scene(scene);
    ///
    /// // The counter works.
    /// CALLS.store(0, Relaxed);
    /// drop(std::hint::black_box(vec![0u8; 9]));
    /// assert_eq!(CALLS.swap(0, Relaxed), 2);
    /// let mut most = 0;
    /// for tick in 0..600u32 {
    ///     game.world_mut().set(tick * 7 % 320, 20, Cell::new(Regolith));
    ///     if tick == 300 {
    ///         assert!(game.break_lamp(99));
    ///     }
    ///     let jump = if tick % 60 < 40 { Input::JUMP } else { 0 };
    ///     game.step(Input { held: Input::ATTACK | jump, aim: (30, -9) });
    ///     most = most.max(game.lights().len());
    /// }
    /// assert_eq!(CALLS.load(Relaxed), 0);
    /// assert_eq!(most, 8 * 2 + 2);
    /// ```
    pub fn step(&mut self, world: &World, characters: &[Character], fired: u8) {
        let shone = self.has_light();
        self.list_lights(world, characters, fired);
        // Without a source the grid is dark and stays so.
        if !shone && !self.has_light() {
            return;
        }
        let Self {
            lamps,
            rooms,
            broken,
            lights,
            turn,
            grid,
            ..
        } = self;
        let moved = grid.occupy(world);
        let mut changed = false;
        *turn = (usize::from(*turn) + 1)
            .checked_rem(lamps.len())
            .unwrap_or(0) as u8;
        for (i, (layer, lamp)) in grid.layers.iter_mut().zip(&**lamps).enumerate() {
            if broken[i] {
                if !layer.out {
                    layer.put_out();
                    changed = true;
                }
                continue;
            }
            layer.stale |= moved;
            if i == usize::from(*turn) && layer.look(world, lamp) {
                grid.cast.lamp(layer, lamp);
                changed = true;
            }
        }
        if changed {
            grid.add_up(rooms);
        }
        grid.shine(lights);
    }

    /// List what the living characters shine with this tick.
    fn list_lights(&mut self, world: &World, characters: &[Character], fired: u8) {
        self.lights.clear();
        for (i, (c, flash)) in characters.iter().zip(&mut self.flashes).enumerate() {
            if c.health == 0 {
                *flash = 0;
                continue;
            }
            *flash = if fired >> i & 1 != 0 {
                FLASH
            } else {
                flash.saturating_sub(1)
            };
            let (from, way) = (shoulder(c), direction(c));
            if c.torch {
                // The others carry weaker and warmer torches.
                let (power, colour) = if i == 0 {
                    (7 * UNIT, [235, 240, 255])
                } else {
                    (5 * UNIT, [255, 190, 130])
                };
                let beam = Light {
                    at: ahead(world, from, way, 8),
                    power,
                    colour,
                    cone: Some(way),
                };
                self.lights.push(beam);
                // Some light spills back on whoever holds it.
                self.lights.push(Light {
                    power: power / 12,
                    cone: None,
                    ..beam
                });
            }
            if *flash > 0 {
                self.lights.push(Light {
                    at: ahead(world, from, way, 14),
                    power: 2 * UNIT * u32::from(*flash),
                    colour: [120, 220, 255],
                    cone: None,
                });
            }
            if c.movement.jet {
                // Two cells below the feet.
                let (x, y) = c.centre();
                let middle = (half_cells(x), half_cells(y));
                self.lights.push(Light {
                    at: ahead(world, middle, (0, 1024), c.height() + 4),
                    power: 3 * UNIT,
                    colour: [255, 170, 90],
                    cone: None,
                });
            }
        }
    }

    pub fn digest(&self, to: &mut impl FnMut(&[u8])) {
        let State {
            lamps,
            rooms,
            broken,
            lights,
            turn,
            flashes,
            grid,
        } = self;
        feed!(to; lamps.len() as u16);
        for (&lamp, &broken) in lamps.iter().zip(broken) {
            let Lamp {
                id,
                area,
                colour,
                power,
                caged,
            } = lamp;
            feed!(to; id, area[0], area[1], area[2], area[3]);
            to(&colour);
            feed!(to; power, caged as u8, broken as u8);
        }
        feed!(to; rooms.len() as u16);
        for &RoomLight { area, light } in rooms {
            feed!(to; area[0], area[1], area[2], area[3], light);
        }
        feed!(to; lights.len() as u16);
        for &light in lights {
            let Light {
                at,
                power,
                colour,
                cone,
            } = light;
            feed!(to; at.0, at.1, power);
            to(&colour);
            feed!(to; cone.is_some() as u8);
            if let Some((x, y)) = cone {
                feed!(to; x, y);
            }
        }
        feed!(to; turn);
        feed!(to; flashes.len() as u16);
        to(flashes);
        grid.digest(to);
    }
}

fn half_cells(v: i32) -> i32 {
    v.div_euclid(CELL / 2)
}
/// Where torch and gun are held, in half cells: in the middle of the third
/// row of cells.
fn shoulder(c: &Character) -> Vector {
    (half_cells(c.centre().0), half_cells(c.position.1) + 5)
}
/// From the shoulder to the aim, with length 1024. The aim counts from the
/// centre, which is lower.
fn direction(c: &Character) -> Vector {
    let x = 2 * i64::from(c.input.aim.0);
    let y = 2 * i64::from(c.input.aim.1) + i64::from(c.height() - 5);
    // No aim, or one at the shoulder itself.
    if c.input.aim == (0, 0) || (x, y) == (0, 0) {
        return (if c.facing_right { 1024 } else { -1024 }, 0);
    }
    // 256 times the length, so that a short aim keeps its direction.
    let length = ((x * x + y * y) << 16).isqrt().max(1);
    let scale = |v: i64| (v * 1024 * 256 / length) as i32;
    (scale(x), scale(y))
}
/// The last point before metal, dust or the end of the world, at most `far`
/// half cells away. A light must not start inside a wall or behind it.
fn ahead(world: &World, from: Vector, way: Vector, far: i32) -> Vector {
    (1..=far)
        .map(|i| (from.0 + way.0 * i / 1024, from.1 + way.1 * i / 1024))
        .take_while(|&(x, y)| !matches!(material(world, x, y), None | Some(Alloy | Regolith)))
        .last()
        .unwrap_or(from)
}
/// None outside the world.
fn material(world: &World, x: i32, y: i32) -> Option<Material> {
    let cell = |v: i32| u32::try_from(v.div_euclid(2)).ok();
    world.get(cell(x)?, cell(y)?).map(|c| c.material)
}

/// Light passing one cell of each material, of 256, for a tile's width of
/// travel through a quarter of it. From the picture's absorption per pixel.
///
/// Metal blocks. A sheet of one cell fills half of its tiles, so 4% of the
/// light passes it, and less than a thousandth passes three cells. No ray of
/// the picture passes either.
fn pass(m: Material) -> u64 {
    match m {
        Alloy => 48,
        Regolith => 190,
        Coolant => 253,
        Acid => 248,
        Steam => 251,
        Empty | Plasma => 256,
    }
}

/// The parts of a lamp that one point each stands for, along its longer side.
fn parts(lamp: &Lamp) -> impl Iterator<Item = [i32; 4]> + use<> {
    let [x0, y0, x1, y1] = lamp.area.map(i32::from);
    let (wide, high) = (x1 - x0, y1 - y0);
    let n = (wide.max(high) / STEP).max(1);
    (0..n).map(move |i| {
        if wide >= high {
            [x0 + wide * i / n, y0, x0 + wide * (i + 1) / n, y1]
        } else {
            [x0, y0 + high * i / n, x1, y0 + high * (i + 1) / n]
        }
    })
}
/// How much of a part is free, of `WHOLE`. Buried pixels keep a fifth of
/// their light, as in the picture, and those inside metal give none.
fn clear(world: &World, [x0, y0, x1, y1]: [i32; 4]) -> u32 {
    let (mut sum, mut n) = (0, 0);
    for y in y0.div_euclid(2)..(y1 + 1).div_euclid(2) {
        for x in x0.div_euclid(2)..(x1 + 1).div_euclid(2) {
            n += 1;
            sum += match material(world, x * 2, y * 2) {
                Some(Alloy) | None => 0,
                Some(Regolith) => WHOLE / 5,
                _ => WHOLE,
            };
        }
    }
    sum / n.max(1)
}

/// The light of one lamp.
struct Layer {
    light: Vec<u32>,
    /// How clear each of the lamp's parts was when it was last worked out.
    /// Dust can move onto a lamp without changing any tile.
    clear: Vec<u32>,
    /// Something in the world has moved since then.
    stale: bool,
    /// Put out after a break.
    out: bool,
}
impl Layer {
    /// Note how clear the lamp is now. True if it must be worked out again.
    fn look(&mut self, world: &World, lamp: &Lamp) -> bool {
        let mut changed = std::mem::take(&mut self.stale);
        for (was, part) in self.clear.iter_mut().zip(parts(lamp)) {
            let now = clear(world, part);
            changed |= std::mem::replace(was, now) != now;
        }
        changed
    }
    fn put_out(&mut self) {
        self.light.fill(0);
        (self.stale, self.out) = (false, true);
    }
}

/// Light on every tile. A world of 320x180 cells has 160x90 tiles.
#[derive(Default)]
struct Grid {
    cast: Caster,
    /// One for each lamp.
    layers: Vec<Layer>,
    /// Lamps and room light together.
    fixed: Vec<u32>,
    /// Everything.
    total: Vec<u32>,
    before: Vec<u16>,
}

/// Spreads one light over the tiles.
#[derive(Default)]
struct Caster {
    width: usize,
    height: usize,
    /// Light that passes a tile, of 256.
    through: Vec<u16>,
    /// 2^20 / distance in half cells, by tile offset.
    inverse: Vec<u32>,
    /// 65536 / n.
    share: Vec<u32>,
    rows: [Vec<u32>; 2],
}

impl Grid {
    /// Dark and with every lamp still to be worked out.
    fn new(world: &World, lamps: &[Lamp]) -> Self {
        let width = world.width().div_ceil(2) as usize;
        let height = world.height().div_ceil(2) as usize;
        let tiles = width * height;
        let distance = |i: usize| {
            let (x, y) = ((i % width) as u64, (i / width) as u64);
            // In 1/16 half cell. Inside the light's own tile it is 2.
            ((x * x + y * y) << 12).isqrt().max(32)
        };
        Self {
            cast: Caster {
                width,
                height,
                through: vec![256; tiles],
                inverse: (0..tiles)
                    .map(|i| ((1 << 24) / distance(i)) as u32)
                    .collect(),
                share: (0..width.max(height) as u32)
                    .map(|n| 65536 / n.max(1))
                    .collect(),
                rows: [vec![0; width], vec![0; width]],
            },
            layers: lamps
                .iter()
                .map(|lamp| Layer {
                    light: vec![0; tiles],
                    clear: vec![0; parts(lamp).count()],
                    stale: true,
                    out: false,
                })
                .collect(),
            fixed: vec![0; tiles],
            total: vec![0; tiles],
            before: vec![256; tiles],
        }
    }

    /// Light at a point in half cells, 0 outside.
    fn at(&self, x: i32, y: i32) -> u32 {
        self.read(&self.total, x, y)
    }
    fn read(&self, light: &[u32], x: i32, y: i32) -> u32 {
        let Caster { width, height, .. } = self.cast;
        let (Ok(x), Ok(y)) = (
            usize::try_from(x.div_euclid(TILE)),
            usize::try_from(y.div_euclid(TILE)),
        ) else {
            return 0;
        };
        if x < width && y < height {
            light[y * width + x]
        } else {
            0
        }
    }

    /// Note what light passes now. True if that changed anywhere.
    fn occupy(&mut self, world: &World) -> bool {
        let Caster { width, through, .. } = &mut self.cast;
        std::mem::swap(through, &mut self.before);
        let across = world.width() as usize;
        let rows = world.cells().chunks(2 * across);
        for (tiles, two) in through.chunks_exact_mut(*width).zip(rows) {
            let (top, low) = two.split_at(across);
            for (x, tile) in tiles.iter_mut().enumerate() {
                // An odd world ends in the middle of a tile.
                let at = |row: &[sim::Cell], x: usize| row.get(x).map_or(Empty, |c| c.material);
                let four = [
                    at(top, 2 * x),
                    at(top, 2 * x + 1),
                    at(low, 2 * x),
                    at(low, 2 * x + 1),
                ];
                *tile = if four == [Empty; 4] {
                    256
                } else {
                    (four.map(pass).iter().product::<u64>() >> 24) as u16
                };
            }
        }
        *through != self.before
    }

    fn add_up(&mut self, rooms: &[RoomLight]) {
        self.fixed.fill(0);
        for layer in &self.layers {
            for (sum, light) in self.fixed.iter_mut().zip(&layer.light) {
                *sum = sum.saturating_add(*light);
            }
        }
        for RoomLight { area, light } in rooms {
            let [x0, y0, x1, y1] = area.map(i32::from);
            for (i, sum) in self.fixed.iter_mut().enumerate() {
                // By the middle of the tile.
                let x = (i % self.cast.width) as i32 * TILE + TILE / 2;
                let y = (i / self.cast.width) as i32 * TILE + TILE / 2;
                if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                    *sum = sum.saturating_add(*light);
                }
            }
        }
    }

    fn shine(&mut self, lights: &[Light]) {
        self.total.copy_from_slice(&self.fixed);
        for light in lights {
            self.cast.add(&mut self.total, light, WHOLE);
        }
    }

    /// Everything a later tick reads. `fixed` is the sum of the parts before
    /// it, and `before` is overwritten first.
    fn digest(&self, to: &mut impl FnMut(&[u8])) {
        // Folding a grid by numbers first is several times as fast as by bytes.
        fn fold(numbers: impl Iterator<Item = u32>) -> u64 {
            numbers.fold(0xcbf29ce484222325, |hash, n| {
                (hash ^ u64::from(n)).wrapping_mul(0x100000001b3)
            })
        }
        for layer in &self.layers {
            let Layer {
                light,
                clear,
                stale,
                out,
            } = layer;
            feed!(to; *stale as u8, *out as u8, fold(clear.iter().copied()));
            feed!(to; fold(light.iter().copied()));
        }
        feed!(to; fold(self.cast.through.iter().map(|&t| t.into())));
        feed!(to; fold(self.total.iter().copied()));
    }
}

impl Caster {
    /// Work one lamp out anew.
    fn lamp(&mut self, layer: &mut Layer, lamp: &Lamp) {
        layer.light.fill(0);
        let n = layer.clear.len() as u32;
        for ([x0, y0, x1, y1], &clear) in parts(lamp).zip(&layer.clear) {
            let point = Light {
                at: ((x0 + x1).div_euclid(2), (y0 + y1).div_euclid(2)),
                power: lamp.power / n,
                colour: lamp.colour,
                cone: None,
            };
            self.add(&mut layer.light, &point, clear);
        }
    }

    /// Add one light. `start` is how much of it shines, of `WHOLE`.
    fn add(&mut self, out: &mut [u32], l: &Light, start: u32) {
        let (width, height) = (self.width as i32, self.height as i32);
        let (cx, cy) = (l.at.0.div_euclid(TILE), l.at.1.div_euclid(TILE));
        if !(0..width).contains(&cx) || !(0..height).contains(&cy) || l.power == 0 || start == 0 {
            return;
        }
        let reach = (l.power / FAINT / TILE as u32).clamp(1, i32::MAX as u32) as i32;
        for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let mut right = if sx > 0 { width - 1 - cx } else { cx }.min(reach);
            let mut down = if sy > 0 { height - 1 - cy } else { cy }.min(reach);
            // A cone that points away leaves only the light's own tile.
            if l.cone
                .is_some_and(|d| sx * d.0 < -CONE_SIDE || sy * d.1 < -CONE_SIDE)
            {
                (right, down) = (0, 0);
            }
            // The axes belong to one quadrant each.
            let first = (usize::from(sx < 0), usize::from(sy < 0));
            for y in 0..=down as usize {
                self.rows.swap(0, 1);
                let [now, before] = &mut self.rows;
                let line = (cy + sy * y as i32) as usize * self.width;
                let mut any = 0;
                for x in 0..=right as usize {
                    let v = if x == 0 && y == 0 {
                        start
                    } else if x >= y {
                        let f = (y as u32 * self.share[x]) >> 8;
                        let side = if y > 0 { before[x - 1] } else { 0 };
                        (now[x - 1] * (256 - f) + side * f) >> 8
                    } else {
                        let f = (x as u32 * self.share[y]) >> 8;
                        let side = if x > 0 { before[x - 1] } else { 0 };
                        (before[x] * (256 - f) + side * f) >> 8
                    };
                    let i = line + (cx + sx * x as i32) as usize;
                    let v = (v * u32::from(self.through[i])) >> 8;
                    now[x] = v;
                    any |= v;
                    if v == 0 || x < first.0 || y < first.1 {
                        continue;
                    }
                    let near = u64::from(self.inverse[y * self.width + x]);
                    let mut light = (u64::from(l.power) * near) >> 20;
                    if let Some(d) = l.cone
                        && x + y > 0
                    {
                        let along = sx * x as i32 * d.0 + sy * y as i32 * d.1;
                        let cos = (i64::from(along * TILE) * near as i64) >> 20;
                        let inside = (cos as i32 - CONE.1).clamp(0, CONE.0 - CONE.1);
                        light = light * inside as u64 / (CONE.0 - CONE.1) as u64;
                    }
                    let light = (light * u64::from(v)) >> 12;
                    out[i] = out[i].saturating_add(light as u32);
                }
                // Nothing gets past a row that is dark from end to end.
                if any == 0 {
                    break;
                }
            }
        }
    }
}

impl Game {
    /// The scene's lamps, broken ones included.
    pub fn lamps(&self) -> &[Lamp] {
        &self.light.lamps
    }
    /// False for an id that no lamp has.
    pub fn lamp_broken(&self, id: u8) -> bool {
        let State { lamps, broken, .. } = &self.light;
        lamps.iter().zip(broken).any(|(l, &b)| b && l.id == id)
    }
    /// What shines besides the lamps this tick.
    pub fn lights(&self) -> &[Light] {
        &self.light.lights
    }
    /// Put out every lamp with this id, for good. It shows after the next tick.
    /// False if nothing changed: no such lamp, already broken, or in a cage.
    pub fn break_lamp(&mut self, id: u8) -> bool {
        self.light.break_lamp(id)
    }
    /// The rules' light at a point in half cells, as of the last tick. 0
    /// outside the world and in a game without characters.
    pub fn light_at(&self, x: i32, y: i32) -> u32 {
        self.light.grid.at(x, y)
    }
    /// How well lit a character is: the average light on its body, below
    /// `HIDDEN` hidden and above `LIT` lit. 0 for an ID that nobody has.
    pub fn visibility(&self, character: usize) -> u8 {
        let Some(c) = self.characters().get(character) else {
            return 0;
        };
        let (x, y) = (half_cells(c.position.0), half_cells(c.position.1));
        let rows = c.height() / 2;
        // One point for each tile. The limit keeps the sum in range.
        let mut sum = 0;
        for row in 0..rows {
            for column in 0..WIDTH / 2 {
                let (x, y) = (x + 2 + column * TILE, y + 2 + row * TILE);
                sum += self.light_at(x, y).min(1 << 20);
            }
        }
        meter(sum / (rows * WIDTH / 2) as u32)
    }
}

/// Light on the scale from 0 to 255. `HALF_LIT` is the middle.
pub fn meter(light: u32) -> u8 {
    let light = light.min(1 << 20);
    (255 * light / (light + HALF_LIT)) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Loadout, scene::Description};
    use sim::Cell;

    fn empty() -> World {
        World::new(320, 180, 42).unwrap()
    }
    fn fill(world: &mut World, [x0, y0, x1, y1]: [u32; 4], m: Material) {
        for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
            world.set(x, y, Cell::new(m)).unwrap();
        }
    }
    /// A floor at row 170 and one character on it, far to the left.
    fn room(lamps: Vec<Lamp>) -> Description {
        let mut world = empty();
        fill(&mut world, [0, 170, 320, 180], Alloy);
        Description {
            characters: vec![standing(10)],
            lamps,
            ..Description::new(world)
        }
    }
    fn standing(x: i32) -> Character {
        // In the middle of its cell, where an idle body settles.
        Character::new((x * CELL + CELL / 2, 158 * CELL), Loadout::default())
    }
    /// A small lamp in the middle of a tile.
    fn lamp(id: u8, x: i16, y: i16) -> Lamp {
        Lamp {
            id,
            area: [x - 2, y - 2, x + 2, y + 2],
            colour: [255; 3],
            power: 8 * UNIT,
            caged: false,
        }
    }
    fn idle(game: &mut Game, ticks: usize) {
        for _ in 0..ticks {
            game.step(Input::default());
        }
    }
    fn torch_on(game: &mut Game) {
        game.step(Input {
            held: Input::TORCH,
            aim: (60, 0),
        });
    }

    #[test]
    fn light_falls_with_distance_and_stops_at_walls() {
        let power = 8 * UNIT;
        let open = Game::from_scene(room(vec![lamp(0, 322, 182)]));
        for d in [40, 80, 120] {
            for (x, y) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
                let (got, want) = (open.light_at(322 + x, 182 + y), power / d as u32);
                assert!(got.abs_diff(want) <= want / 50 + 1, "{x},{y}: {got} {want}");
            }
        }
        for wall in [Alloy, Regolith] {
            let mut scene = room(vec![lamp(0, 322, 182)]);
            // Four cells thick with a hole of four.
            fill(&mut scene.world, [180, 0, 184, 88], wall);
            fill(&mut scene.world, [180, 92, 184, 170], wall);
            let shut = Game::from_scene(scene);
            assert!(
                shut.light_at(402, 182) > open.light_at(402, 182) / 2,
                "hole"
            );
            assert!(
                shut.light_at(402, 262) < open.light_at(402, 262) / 8,
                "wall"
            );
        }
    }

    /// The arena has walls of one cell and floors of three. Both must look and
    /// be dark behind, wherever they lie on the grid of tiles.
    #[test]
    fn thin_metal_blocks_and_a_fresh_hole_lets_light_through() {
        let scene = || room(vec![lamp(0, 322, 182)]);
        let open = Game::from_scene(scene());
        for at in [180, 181] {
            for (thick, most) in [(1, 25), (3, 1000)] {
                let mut wall = scene();
                fill(&mut wall.world, [at, 0, at + thick, 170], Alloy);
                let mut floor = scene();
                let row = at - 70;
                fill(&mut floor.world, [0, row, 320, row + thick], Alloy);
                // Straight behind it, and at a slant.
                for (scene, places) in [
                    (wall, [(402, 182), (402, 262)]),
                    (floor, [(322, 262), (402, 262)]),
                ] {
                    let mut game = Game::from_scene(scene);
                    for (x, y) in places {
                        let (got, all) = (game.light_at(x, y), open.light_at(x, y));
                        assert!(got < all / most, "{thick} at {at}: {got} of {all}");
                    }
                    // A cut through the side that faces the lamp.
                    let (x, y) = places[0];
                    let hole = if x == 322 {
                        [156, row, 166, row + thick]
                    } else {
                        [at, 86, at + thick, 96]
                    };
                    fill(game.world_mut(), hole, Empty);
                    idle(&mut game, 1);
                    let (got, all) = (game.light_at(x, y), open.light_at(x, y));
                    assert!(got > all * 9 / 10, "hole {thick} at {at}: {got} of {all}");
                }
            }
        }
    }

    #[test]
    fn light_is_the_same_on_every_side() {
        let mut scene = room(vec![lamp(0, 322, 182)]);
        scene.world = empty();
        // A few things in the way, the same in all four quarters.
        for (x, y, m) in [(12, 5, Alloy), (30, 31, Regolith), (7, 40, Coolant)] {
            for (x, y) in [
                (160 + x, 90 + y),
                (161 - x, 90 + y),
                (160 + x, 91 - y),
                (161 - x, 91 - y),
            ] {
                scene.world.set(x, y, Cell::new(m)).unwrap();
            }
        }
        let game = Game::from_scene(scene);
        for y in 0..44 {
            for x in 0..79 {
                let at = |sx: i32, sy: i32| game.light_at(322 + sx * x * TILE, 182 + sy * y * TILE);
                let one = at(1, 1);
                assert!(one > 0);
                assert_eq!([at(-1, 1), at(1, -1), at(-1, -1)], [one; 3], "{x},{y}");
            }
        }
    }

    #[test]
    fn dust_buries_a_lamp_within_one_round() {
        // A long sign, a tall one and a lamp in a cage.
        let long = Lamp {
            area: [300, 180, 364, 188],
            ..lamp(0, 0, 0)
        };
        let tall = Lamp {
            area: [300, 160, 308, 224],
            ..lamp(0, 0, 0)
        };
        let caged = Lamp {
            caged: true,
            ..lamp(0, 332, 184)
        };
        for buried in [long, tall, caged] {
            let weak = |id, x| Lamp {
                power: UNIT / 8,
                ..lamp(id, x, 40)
            };
            let lamps = vec![buried, weak(1, 40), weak(2, 600)];
            let round = lamps.len();
            let mut game = Game::from_scene(room(lamps));
            idle(&mut game, 1);
            let before = game.light_at(334, 250);
            // Dust that metal holds up, just around the lamp.
            let [x0, y0, x1, y1] = buried.area.map(|v| v as u32 / 2);
            let [x0, y0, x1, y1] = [
                x0 / 2 * 2,
                y0 / 2 * 2,
                x1.div_ceil(2) * 2,
                y1.div_ceil(2) * 2,
            ];
            fill(game.world_mut(), [x0 - 2, y0, x0, y1 + 2], Alloy);
            fill(game.world_mut(), [x1, y0, x1 + 2, y1 + 2], Alloy);
            fill(game.world_mut(), [x0, y1, x1, y1 + 2], Alloy);
            fill(game.world_mut(), [x0, y0, x1, y1], Regolith);
            idle(&mut game, round);
            let after = game.light_at(334, 250);
            assert!(after < before / 8, "{before} {after}");
        }
    }

    /// The tile holds the same before and after, only the lamp does not.
    #[test]
    fn a_grain_that_moves_onto_a_lamp_within_a_tile_dims_it() {
        let small = Lamp {
            area: [320, 182, 324, 184],
            ..lamp(0, 0, 0)
        };
        let mut scene = room(vec![small]);
        fill(&mut scene.world, [160, 92, 162, 93], Alloy);
        fill(&mut scene.world, [160, 90, 162, 91], Regolith);
        let mut game = Game::from_scene(scene);
        let before = game.light_at(322, 150);
        idle(&mut game, 1);
        assert_eq!(game.world().get(160, 91).unwrap().material, Regolith);
        assert!(game.light_at(322, 150) < before / 3);
    }

    #[test]
    fn a_break_shows_the_same_tick_and_cages_hold() {
        let mut lamps = vec![lamp(7, 200, 100), lamp(7, 210, 100), lamp(9, 500, 100)];
        lamps.push(Lamp {
            caged: true,
            ..lamp(5, 350, 200)
        });
        for turn in 0..lamps.len() {
            let mut game = Game::from_scene(room(lamps.clone()));
            idle(&mut game, turn);
            let (near, far) = (game.light_at(202, 140), game.light_at(502, 140));
            assert!(game.break_lamp(7));
            assert!(game.lamp_broken(7) && !game.lamp_broken(9));
            idle(&mut game, 1);
            assert!(game.light_at(202, 140) < near / 3);
            assert!(game.light_at(502, 140) < far);
            // Exactly as if the lamps had never been there.
            let without = Game::from_scene(room(lamps[2..].to_vec()));
            assert_eq!(game.light.grid.total, without.light.grid.total);
            assert!(!game.break_lamp(7), "already broken");
            assert!(!game.break_lamp(5), "in a cage");
            assert!(!game.break_lamp(99), "no such lamp");
            assert!(!game.lamp_broken(5));
            // A broken lamp stays dark when something moves.
            let dark = game.light_at(202, 140);
            fill(game.world_mut(), [300, 20, 302, 22], Alloy);
            idle(&mut game, 5);
            assert_eq!(game.light_at(202, 140), dark);
        }
    }

    #[test]
    fn one_lamp_a_tick_is_worked_out_and_a_round_catches_up() {
        let lamps: Vec<_> = (0..5)
            .map(|i| lamp(i, 60 + 120 * i16::from(i), 90))
            .collect();
        let mut game = Game::from_scene(room(lamps));
        let mut dust = 7u32;
        for tick in 0..107 {
            // Something new every tick for a while, then rest.
            if tick < 100 {
                dust = dust.wrapping_mul(1664525).wrapping_add(1013904223);
                let (x, y) = (dust >> 8, dust >> 20);
                let m = [Alloy, Empty][(dust >> 6) as usize % 2];
                game.world_mut().set(x % 320, y % 160, Cell::new(m));
            }
            let layers = |g: &Game| -> Vec<_> {
                g.light
                    .grid
                    .layers
                    .iter()
                    .map(|l| l.light.clone())
                    .collect()
            };
            let before = layers(&game);
            idle(&mut game, 1);
            assert_eq!(usize::from(game.light.turn), (tick + 1) % 5);
            for (i, (a, b)) in before.iter().zip(layers(&game)).enumerate() {
                assert!(i == usize::from(game.light.turn) || *a == b, "tick {tick}");
            }
            // The last change came at tick 99.
            if tick >= 99 + 5 {
                let mut fresh = room(game.lamps().to_vec());
                for (i, cell) in game.world().cells().iter().enumerate() {
                    fresh
                        .world
                        .set(i as u32 % 320, i as u32 / 320, *cell)
                        .unwrap();
                }
                let fresh = Game::from_scene(fresh);
                assert_eq!(game.light.grid.total, fresh.light.grid.total);
            }
        }
    }

    #[test]
    fn the_torch_lights_a_scene_without_lamps() {
        let mut game = Game::from_scene(room(vec![]));
        idle(&mut game, 3);
        assert!(game.light.grid.total.iter().all(|&v| v == 0));
        assert_eq!(game.visibility(0), 0);
        torch_on(&mut game);
        let [beam, spill] = game.lights() else {
            panic!("{:?}", game.lights());
        };
        assert_eq!((beam.at.0, beam.power), (27 + 7, 7 * UNIT));
        assert!(beam.cone.is_some() && spill.cone.is_none());
        let (y, power) = (beam.at.1, beam.power);
        let along = game.light_at(beam.at.0 + 100, y + 4);
        assert!(along.abs_diff(power / 100) < power / 1000, "{along}");
        // Behind and above there is only the spill.
        assert!(game.light_at(beam.at.0 + 20, y - 100) < along / 5);
        assert!(game.visibility(0) > HIDDEN, "it gives its owner away");
        // Off again, and dark again.
        idle(&mut game, 1);
        torch_on(&mut game);
        assert!(game.lights().is_empty());
        assert!(game.light.grid.total.iter().all(|&v| v == 0));
    }

    #[test]
    fn a_torch_that_is_on_at_the_start_shines_at_once() {
        let mut scene = room(vec![]);
        scene.characters[0].torch = true;
        scene.characters.push(standing(200));
        scene.characters[1].torch = true;
        let game = Game::from_scene(scene);
        assert_eq!(game.world().tick(), 0);
        assert_eq!(game.lights().len(), 4);
        assert_ne!(game.lights()[0].colour, game.lights()[2].colour);
        assert!(game.visibility(0) > HIDDEN && game.visibility(1) > HIDDEN);
        assert_eq!(game.visibility(2), 0, "nobody");
    }

    #[test]
    fn the_dead_give_no_light() {
        let mut game = Game::from_scene(room(vec![]));
        torch_on(&mut game);
        game.step(Input {
            held: Input::ATTACK | Input::JUMP,
            aim: (60, 0),
        });
        assert_eq!(game.lights().len(), 3, "torch, its spill and a flash");
        game.characters[0].movement.jet = true;
        game.characters[0].pending_damage = u16::MAX;
        idle(&mut game, 1);
        assert_eq!(game.characters()[0].health, 0);
        assert!(game.characters()[0].torch, "still switched on");
        assert!(game.lights().is_empty());
        assert!(game.light.grid.total.iter().all(|&v| v == 0));
    }

    #[test]
    fn a_shot_flashes_for_six_ticks_also_at_a_wall_and_after_a_swap() {
        for (shot, wall) in [Input::ATTACK, Input::SECOND]
            .into_iter()
            .flat_map(|shot| [(shot, false), (shot, true)])
        {
            let mut scene = room(vec![]);
            if wall {
                fill(&mut scene.world, [17, 120, 21, 170], Alloy);
            }
            let mut game = Game::from_scene(scene);
            let mut powers = vec![];
            for tick in 0..60 {
                let held = [shot, Input::SWAP].get(tick).copied().unwrap_or(0);
                game.step(Input { held, aim: (60, 0) });
                powers.extend(game.lights().iter().map(|l| l.power / UNIT));
                if tick == 0 && wall {
                    let (front, behind) = (game.light_at(30, 326), game.light_at(46, 326));
                    assert!(behind < front / 4, "{front} {behind}");
                }
            }
            assert_eq!(powers, [12, 10, 8, 6, 4, 2], "shot {shot}, wall {wall}");
        }
    }

    #[test]
    fn a_light_never_starts_behind_a_wall() {
        // One cell thick, right in front of the body and under its feet.
        let mut scene = room(vec![]);
        fill(&mut scene.world, [16, 100, 17, 170], Alloy);
        scene.characters[0].torch = true;
        scene.characters[0].movement.jet = true;
        let game = Game::from_scene(scene);
        assert_eq!(game.lights().len(), 3);
        for light in game.lights() {
            assert!(light.at.0 < 32 && light.at.1 < 340, "{light:?}");
        }
    }

    /// Nothing stands at the edges of the arena, but the world ends there.
    #[test]
    fn lights_stay_inside_at_every_open_edge() {
        let edges = [
            ("left", (0, 80), (-60, 0)),
            ("right", (314, 80), (60, 0)),
            ("top", (100, 0), (0, -60)),
            ("bottom", (100, 173), (0, 60)),
        ];
        for (edge, (x, y), aim) in edges {
            let mut c = Character::new((x * CELL, y * CELL), Loadout::default());
            c.movement.low = edge == "bottom";
            c.torch = true;
            c.movement.jet = true;
            c.input.aim = aim;
            let mut game = Game::from_scene(Description {
                characters: vec![c],
                ..Description::new(empty())
            });
            let check = |game: &Game| {
                assert_eq!(game.lights().len(), 3, "{edge}");
                for l in game.lights() {
                    let inside = (0..640).contains(&l.at.0) && (0..360).contains(&l.at.1);
                    assert!(inside, "{edge}: {l:?}");
                    assert!(game.light_at(l.at.0, l.at.1) > 0, "{edge}: {l:?}");
                }
                assert!(game.visibility(0) > HIDDEN, "{edge}");
            };
            // Torch, spill and jet, then torch, spill and flash.
            check(&game);
            let held = Input::ATTACK | if edge == "bottom" { Input::DOWN } else { 0 };
            game.step(Input { held, aim });
            check(&game);
        }
    }

    #[test]
    fn the_jet_shines_below_the_feet() {
        let mut game = Game::from_scene(room(vec![]));
        let up = Input {
            held: Input::JUMP,
            aim: (9, 0),
        };
        (0..30).for_each(|_| game.step(up));
        let c = game.characters()[0];
        assert!(c.movement.jet);
        let feet = half_cells(c.position.1) + 2 * c.height();
        assert_eq!(game.lights().len(), 1);
        assert!((3..=5).contains(&(game.lights()[0].at.1 - feet)));
        assert!(game.visibility(0) > 0);
    }

    #[test]
    fn every_way_of_aiming_gives_a_direction_of_the_same_length() {
        let mut c = standing(10);
        for low in [false, true] {
            c.movement.low = low;
            for x in [i16::MIN, -300, -1, 0, 1, 300, i16::MAX] {
                for y in [i16::MIN, -4, -3, -1, 0, 1, 300, i16::MAX] {
                    if (x, y) == (0, 0) || (low && (x, y) == (0, -1)) {
                        continue;
                    }
                    c.input.aim = (x, y);
                    let (dx, dy) = direction(&c);
                    let length = (dx * dx + dy * dy).isqrt();
                    assert!((1010..=1030).contains(&length), "{x},{y}: {dx},{dy}");
                    c.input.aim.0 = x.saturating_neg();
                    assert!((direction(&c).0 + dx).abs() <= 1);
                }
            }
        }
        // No aim, and one from the low body's centre to its own shoulder.
        c.facing_right = false;
        for aim in [(0, 0), (0, -1)] {
            c.input.aim = aim;
            assert_eq!(direction(&c), (-1024, 0));
        }
    }

    /// Skipping the quarters a cone points away from must change nothing.
    #[test]
    fn a_cone_reaches_every_tile_inside_it() {
        let world = empty();
        let mut grid = Grid::new(&world, &[]);
        let mut c = standing(10);
        for (x, y) in (0..360)
            .step_by(7)
            .map(|a| f64::from(a).to_radians().sin_cos())
        {
            c.input.aim = ((x * 9000.0) as i16, (y * 9000.0) as i16);
            let way = direction(&c);
            let light = Light {
                at: (322, 182),
                power: 7 * UNIT,
                colour: [255; 3],
                cone: Some(way),
            };
            grid.shine(&[light]);
            for ty in 0..90 {
                for tx in 0..160 {
                    let (x, y) = (i64::from(tx - 80), i64::from(ty - 45));
                    let along = x * i64::from(way.0) + y * i64::from(way.1);
                    let length = ((x * x + y * y) * 1024 * 1024).isqrt();
                    let cos = along * 1024 / length.max(1);
                    let lit = grid.at(tx * TILE, ty * TILE) > 0;
                    if (x, y) == (0, 0) || cos > i64::from(CONE.1) + 3 {
                        assert!(lit, "{way:?} {x},{y}");
                    } else if cos < i64::from(CONE.1) - 3 {
                        assert!(!lit, "{way:?} {x},{y}");
                    }
                }
            }
        }
    }

    #[test]
    fn extreme_numbers_stay_in_range() {
        assert_eq!(power([255; 3], 60, 100), 60 * 9804);
        assert_eq!(power([255; 3], 100_000, 500), u32::MAX);
        assert_eq!(power([255; 3], u32::MAX, u32::MAX), u32::MAX);
        for v in [i32::MIN, i32::MAX, -129, -128, -1, 0, 127, 128] {
            let exact = (i64::from(v) * 2).div_euclid(CELL.into());
            assert_eq!(i64::from(half_cells(v)), exact);
        }
    }

    #[test]
    fn a_cooldown_without_a_shot_gives_no_flash() {
        let mut scene = room(vec![]);
        scene.characters[0].gun_cooldown = 10;
        let mut game = Game::from_scene(scene);
        for _ in 0..12 {
            assert!(game.lights().is_empty());
            idle(&mut game, 1);
        }
    }

    #[test]
    fn room_light_adds_to_every_tile_inside() {
        let mut scene = room(vec![lamp(0, 322, 182)]);
        let plain = Game::from_scene(room(scene.lamps.clone()));
        scene.rooms = vec![RoomLight {
            area: [400, 100, 440, 120],
            light: 900,
        }];
        let mut game = Game::from_scene(scene);
        for ticks in [0, 3] {
            idle(&mut game, ticks);
            for (x, y, more) in [
                (400, 100, 900),
                (439, 119, 900),
                (440, 110, 0),
                (420, 99, 0),
            ] {
                assert_eq!(game.light_at(x, y), plain.light_at(x, y) + more, "{x},{y}");
            }
        }
        assert!(game.break_lamp(0));
        idle(&mut game, 1);
        assert_eq!(game.light_at(410, 110), 900);
    }

    #[test]
    fn visibility_is_the_average_on_the_body_as_it_stands() {
        let mut scene = room(vec![]);
        let head = RoomLight {
            area: [20, 316, 32, 328],
            light: HALF_LIT,
        };
        scene.rooms = vec![head];
        let mut game = Game::from_scene(scene);
        assert_eq!(game.visibility(0), meter(HALF_LIT / 2), "half of the body");
        // Feet stay on the same row.
        game.characters[0].movement.low = true;
        game.characters[0].position.1 += 5 * CELL;
        assert_eq!(game.visibility(0), 0, "ducked under it");
        assert_eq!((meter(0), meter(HALF_LIT), meter(u32::MAX)), (0, 127, 253));
    }

    #[test]
    fn without_characters_there_is_no_light_work() {
        let mut scene = room(vec![lamp(0, 322, 182)]);
        scene.characters.clear();
        let mut game = Game::from_scene(scene);
        idle(&mut game, 3);
        assert!(game.light.grid.total.is_empty() && game.light.grid.layers.is_empty());
        assert_eq!((game.light_at(322, 182), game.light.turn), (0, 0));
        assert_eq!(game.lamps().len(), 1);
    }

    #[test]
    fn worlds_of_any_size_and_lights_at_their_edges_work() {
        for (w, h) in [(1, 1), (7, 20), (33, 31), (400, 40)] {
            let mut scene = Description::new(World::new(w, h, 1).unwrap());
            scene.characters = vec![Character::new((0, 0), Loadout::default())];
            scene.characters[0].torch = true;
            scene.lamps = vec![
                lamp(0, 2 * w as i16, 2 * h as i16),
                lamp(1, -2, -2),
                Lamp {
                    area: [i16::MIN, 0, i16::MAX, 2],
                    power: u32::MAX,
                    ..lamp(2, 0, 0)
                },
                Lamp {
                    area: [4, 4, 4, 4],
                    ..lamp(3, 0, 0)
                },
            ];
            let mut game = Game::from_scene(scene);
            idle(&mut game, 8);
            assert!(game.light_at(0, 0) > 0);
            for (x, y) in [
                (-1, 0),
                (0, -1),
                (2 * w as i32 + 4, 0),
                (i32::MIN, i32::MAX),
            ] {
                assert_eq!(game.light_at(x, y), 0);
            }
        }
    }

    #[test]
    fn the_digest_covers_the_grid() {
        let build = || Game::from_scene(room(vec![lamp(0, 322, 182), lamp(1, 90, 90)]));
        let mut seen = vec![build().digest()];
        assert_eq!(seen[0], build().digest());
        let changes: [fn(&mut State); 7] = [
            |s| s.grid.total[7] += 1,
            |s| s.grid.cast.through[7] -= 1,
            |s| s.grid.layers[1].light[7] += 1,
            |s| s.grid.layers[1].clear[0] -= 1,
            |s| s.grid.layers[1].stale = true,
            |s| s.grid.layers[1].out = true,
            |s| s.flashes[0] = 1,
        ];
        for change in changes {
            let mut game = build();
            change(&mut game.light);
            seen.push(game.digest());
        }
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count);
    }

    /// The number was made on Windows, so a pass on Linux means that both
    /// agree on every light value. Only the light step runs, so changes to
    /// movement and guns leave it alone.
    #[test]
    fn six_hundred_lit_ticks_give_the_same_digest_everywhere() {
        let mut scene = room(vec![lamp(0, 322, 182), lamp(1, 90, 90), lamp(2, 500, 250)]);
        scene.characters.push(standing(200));
        let Description {
            mut world,
            mut characters,
            lamps,
            ..
        } = scene;
        let mut state = State::new(&world, &characters, lamps, vec![]);
        let mut hash = 0xcbf29ce484222325u64;
        for tick in 0..600i32 {
            let m = [Regolith, Alloy, Acid, Empty][tick as usize / 3 % 4];
            let (x, y) = (tick * 37 % 320, tick * 23 % 170);
            world.set(x as u32, y as u32, Cell::new(m)).unwrap();
            for (c, way) in characters.iter_mut().zip([1, -1]) {
                c.position.0 += way * 50;
                c.input.aim = ((40 - tick % 81) as i16, (tick % 31 - 15) as i16);
                c.torch = tick % 90 > 30;
                c.movement.jet = tick % 70 < 20;
                c.movement.low = tick % 110 < 40;
            }
            if tick == 300 {
                assert!(state.break_lamp(1));
            }
            let fired = [3, 0, 1, 0][tick as usize % 4];
            state.step(&world, &characters, fired);
            // Hashing is slow, and a wrong light stays in the lamps' sums.
            if tick % 20 != 19 {
                continue;
            }
            state.digest(&mut |bytes| {
                for &b in bytes {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
                }
            });
        }
        assert_eq!(format!("{hash:016x}"), "9eac515a482bc417");
    }
}
