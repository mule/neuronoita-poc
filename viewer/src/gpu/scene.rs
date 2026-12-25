//! What the renderer needs to know about one moment of the game, without
//! touching the graphics card.
use game::{CELL, Game, Lamp, MAX_CHARACTERS, light};
use sim::Material;
use viewer::{
    art::{self, hash},
    effects::{Dot, Kind},
    sprite,
};

/// The only size the shaders draw.
pub const CELLS: (u32, u32) = (320, 180);
/// Art pixels, two for each cell.
pub const ART: (u32, u32) = (640, 360);
pub const SLOTS: usize = MAX_CHARACTERS;
/// Side of a figure's tile in art pixels.
pub const TILE: usize = 64;
/// The art pixel of a tile where the body's left edge and the ground meet.
pub const FOOT: (i32, i32) = (2 * sprite::FOOT.0, 2 * sprite::FOOT.1);
const _: () = assert!(TILE == 2 * sprite::TILE as usize);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Full,
    Plain,
}

/// `card` tells why the graphics card cannot run the new look. It is asked
/// only if the answer matters, and its reason is returned for the player.
pub fn pick(
    plain: bool,
    cells: (u32, u32),
    card: impl FnOnce() -> Result<(), String>,
) -> (Look, Option<String>) {
    if plain || cells != CELLS {
        return (Look::Plain, None);
    }
    match card() {
        Ok(()) => (Look::Full, None),
        Err(why) => (Look::Plain, Some(why)),
    }
}

/// Screen pixels for a picture that covers this many. Never 0, and never
/// larger than the card's textures.
pub fn picture_size(width: f32, height: f32, largest: u32) -> (u32, u32) {
    let whole = |v: f32| (v.round() as u32).clamp(1, largest);
    (whole(width), whole(height))
}

/// Where one figure's tile goes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    /// Top left corner of the tile in art pixels.
    pub at: (f32, f32),
    pub shown: bool,
    pub hurt: bool,
}

/// One tile for each character: colours side by side, and their surfaces in a
/// second row. `scale` is the number of figure pixels in an art pixel.
pub struct Figures {
    pub scale: usize,
    pub pixels: Vec<u8>,
    pub slots: [Slot; SLOTS],
    /// One tile of colour and one of surface, which `sprites` fills again and
    /// again.
    tile: [Vec<u8>; 2],
}

impl Figures {
    pub fn new(scale: usize) -> Self {
        Self {
            scale,
            pixels: vec![0; TILE * SLOTS * TILE * 2 * 4 * scale * scale],
            slots: [Slot::default(); SLOTS],
            tile: [[0; 4], [128, 128, 0, 0]].map(|p| p.repeat(TILE * TILE * scale * scale)),
        }
    }

    /// Width and height of the picture with all tiles.
    pub fn size(&self) -> (usize, usize) {
        (TILE * SLOTS * self.scale, TILE * 2 * self.scale)
    }

    /// Both tiles are RGBA8. In `surface` red and green are the direction it
    /// faces, 128 straight at the viewer, and blue is how much it shines.
    pub fn set(&mut self, i: usize, slot: Slot, colour: &[u8], surface: &[u8]) {
        self.slots[i] = slot;
        let side = TILE * self.scale;
        let row = self.size().0 * 4;
        for (half, tile) in [colour, surface].into_iter().enumerate() {
            for (y, line) in tile.chunks_exact(side * 4).enumerate() {
                let to = (half * side + y) * row + i * side * 4;
                self.pixels[to..to + side * 4].copy_from_slice(line);
            }
        }
    }

    /// Today's figures, standing exactly where the plain picture has them.
    pub fn sprites(&mut self, game: &Game) {
        self.slots = [Slot::default(); SLOTS];
        let mut small = [0; (sprite::TILE * sprite::TILE * 4) as usize];
        let [mut colour, flat] = std::mem::take(&mut self.tile);
        let (side, cell) = (TILE * self.scale, 2 * self.scale);
        for (i, c) in game.characters().iter().enumerate() {
            if c.health == 0 {
                continue;
            }
            sprite::draw_figure(c, i == 0, game.world().tick(), &mut small);
            let small = small.as_chunks::<4>().0;
            for (at, pixel) in colour.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (at % side / cell, at / side / cell);
                *pixel = small[y * sprite::TILE as usize + x];
            }
            let left = 2 * c.position.0.div_euclid(CELL);
            let ground = 2 * (c.position.1.div_euclid(CELL) + c.height());
            let slot = Slot {
                at: ((left - FOOT.0) as f32, (ground - FOOT.1) as f32),
                shown: true,
                hurt: sprite::hurt(c),
            };
            self.set(i, slot, &colour, &flat);
        }
        self.tile = [colour, flat];
    }
}

/// A tone for each cell, in layers like sand. The game's cells have none.
pub fn tones() -> Vec<u8> {
    let tone = |x: i32, y: i32| {
        let layer = ((y * 2 / 5) % 3) as f32 * 0.18;
        (255.0 * (0.15 + layer + 0.45 * hash(2 * x, 2 * y, 77))) as u8
    };
    let (width, height) = (CELLS.0 as i32, CELLS.1 as i32);
    (0..height)
        .flat_map(|y| (0..width).map(move |x| tone(x, y)))
        .collect()
}

/// Four bytes for each cell: material, tone, life, and 255 if it is flying.
/// Flying cells show only where nothing else is.
pub fn cells(game: &Game, tones: &[u8], out: &mut [u8]) {
    let world = game.world();
    let out = out.as_chunks_mut::<4>().0;
    for ((cell, &tone), pixel) in world.cells().iter().zip(tones).zip(&mut *out) {
        *pixel = [cell.material as u8, tone, cell.life, 0];
    }
    for f in game.flying().iter().flatten() {
        let (x, y) = (f.position.0.div_euclid(CELL), f.position.1.div_euclid(CELL));
        let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
            continue;
        };
        if world
            .get(x, y)
            .is_some_and(|c| c.material == Material::Empty)
        {
            out[(y * world.width() + x) as usize] = [f.cell.material as u8, 128, f.cell.life, 255];
        }
    }
}

/// The lamps that nobody has broken.
pub fn shining(game: &Game) -> impl Iterator<Item = &Lamp> {
    game.lamps().iter().filter(|l| !game.lamp_broken(l.id))
}

/// Marks the signs with a bad contact in a picture of art pixels: every fourth
/// lamp of those that are signs.
pub fn contacts(lamps: &[Lamp]) -> Vec<[u8; 4]> {
    let mut picture = vec![[0; 4]; (ART.0 * ART.1) as usize];
    for lamp in lamps.iter().filter(|l| l.id % 4 == 2 && art::is_sign(l)) {
        for (x, y) in art::tubes(lamp) {
            let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
                continue;
            };
            if x < ART.0 && y < ART.1 {
                picture[(y * ART.0 + x) as usize] = [lamp.id, 0, 0, 0];
            }
        }
    }
    picture
}

/// What shines and moves. Jets, gun flashes and the light that spills from a
/// torch come from the game's list, each as strong as in the rules. A torch's
/// beam waits for sharp shadows (E4.9). A bolt's light is not in the rules. It
/// is only for the picture.
pub fn action(game: &Game, dots: &mut Vec<Dot>) {
    let mut add = |kind, at, half, colour: [f32; 3], strength: f32| {
        let [r, g, b] = colour.map(|c| c * strength);
        dots.push(Dot {
            kind,
            at,
            half,
            colour: [r, g, b, 1.0],
        });
    };
    let square = |colour: [u8; 3]| colour.map(|c| (f32::from(c) / 255.0).powi(2));
    let pixels = |v: i32| v as f32 * 2.0 / CELL as f32;
    for bolt in game.bolts().iter().flatten() {
        let at = (pixels(bolt.position.0), pixels(bolt.position.1));
        let colour = square(sprite::gun_colour(bolt.gun));
        add(Kind::Glow, at, 7.0, colour, 1.6);
        add(Kind::Light, at, 5.0, colour, 0.3);
    }
    for light in game.lights().iter().filter(|l| l.cone.is_none()) {
        let at = (light.at.0 as f32, light.at.1 as f32);
        let colour = square(light.colour);
        // Spread over a dot that fades outwards, a third of a full circle.
        let half = 5.0;
        let area = std::f32::consts::PI * half * half / 3.0;
        let pixel = light::power(light.colour, 1000, 100).max(1) as f32 / 1000.0;
        let strength = light.power as f32 / pixel / area;
        add(Kind::Light, at, half, colour, strength);
        // A faint haze around it. The sprites have the flames and flashes.
        let seen = (light.power as f32 / (12 * light::UNIT) as f32).min(1.0);
        add(Kind::Glow, at, 14.0, colour, 0.25 * seen.sqrt());
    }
}

/// Smoke, then what is seen, then light. Each is drawn into its own picture.
pub fn picture_of(kind: Kind) -> usize {
    match kind {
        Kind::Smoke(_) => 0,
        Kind::Spark | Kind::Glow => 1,
        Kind::Light => 2,
    }
}

/// How many particles of each picture to draw, the first ones of each, when at
/// most `most` fit. Light goes before sparks and sparks before smoke, because
/// light changes what the player can make out.
pub fn room(dots: &[Dot], most: usize) -> [usize; 3] {
    let mut count = [0; 3];
    for dot in dots {
        count[picture_of(dot.kind)] += 1;
    }
    let mut left = most;
    for n in count.iter_mut().rev() {
        *n = left.min(*n);
        left -= *n;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::shaders;
    use game::{Character, Input, Loadout, scene::Description};
    use sim::{Cell, World};

    fn game(count: i32) -> Game {
        let world = World::new(CELLS.0, CELLS.1, 42).unwrap();
        let body = |i| Character::new(((10 + 30 * i) * CELL, 60 * CELL), Loadout::default());
        Game::from_scene(Description {
            characters: (0..count).map(body).collect(),
            ..Description::new(world)
        })
    }

    #[test]
    fn broken_lamps_go_dark_and_a_new_game_has_them_all() {
        let mut game = Game::arena(42);
        let all = game.lamps().len();
        assert_eq!(shining(&game).count(), all);
        assert!(game.break_lamp(0));
        // The big sign and its frame share an id.
        assert_eq!(shining(&game).count(), all - 2);
        assert!(shining(&game).all(|l| l.id != 0));
        assert_eq!(shining(&Game::arena(42)).count(), all);
    }

    #[test]
    fn the_new_look_needs_its_size_and_a_card_that_can_draw_it() {
        let able = || Ok(());
        let unasked = || panic!("the card does not matter");
        assert_eq!(pick(false, CELLS, able), (Look::Full, None));
        assert_eq!(pick(true, CELLS, unasked), (Look::Plain, None));
        for scene in [sim::scene::chamber(42), sim::scene::stress(42)] {
            let size = (scene.width(), scene.height());
            assert_eq!(pick(false, size, unasked), (Look::Plain, None));
        }
        assert_eq!(
            pick(false, CELLS, || Err("too old".into())),
            (Look::Plain, Some("too old".into()))
        );
        let arena = Game::arena(1);
        assert_eq!((arena.world().width(), arena.world().height()), CELLS);
    }

    #[test]
    fn the_picture_is_whole_pixels_that_a_card_can_hold() {
        assert_eq!(picture_size(1920.0, 1079.6, 16384), (1920, 1080));
        assert_eq!(picture_size(0.0, -3.0, 16384), (1, 1));
        assert_eq!(picture_size(9000.0, 5062.5, 4096), (4096, 4096));
    }

    #[test]
    fn eight_figures_have_their_own_tiles_and_stand_where_the_sprites_do() {
        let game = game(8);
        let mut figures = Figures::new(1);
        figures.sprites(&game);
        assert_eq!(figures.size(), (512, 128));
        assert_eq!(figures.pixels.len(), 512 * 128 * 4);
        let plain = |i: usize| {
            let c = &game.characters()[i];
            let mut tile = vec![0; (sprite::TILE * sprite::TILE * 4) as usize];
            sprite::draw_figure(c, i == 0, 0, &mut tile);
            tile
        };
        for (i, slot) in figures.slots.iter().enumerate() {
            assert!(slot.shown && !slot.hurt);
            // The left foot is on the ground, two art pixels for each cell.
            let foot = (slot.at.0 as i32 + FOOT.0, slot.at.1 as i32 + FOOT.1);
            assert_eq!(foot, (2 * (10 + 30 * i as i32), 2 * 72));
            let small = plain(i);
            for y in 0..TILE {
                for x in 0..TILE {
                    let at = (y * 512 + i * TILE + x) * 4;
                    let from = (y / 2 * 32 + x / 2) * 4;
                    assert_eq!(figures.pixels[at..at + 4], small[from..from + 4]);
                    let surface = at + TILE * 512 * 4;
                    assert_eq!(figures.pixels[surface..surface + 2], [128, 128]);
                }
            }
        }
        assert_ne!(plain(0), plain(1), "the player looks different");
    }

    #[test]
    fn a_finer_figure_fills_its_own_slot_only() {
        let mut figures = Figures::new(2);
        let tile = vec![9; TILE * TILE * 4 * 4];
        let slot = Slot {
            at: (1.5, 2.0),
            shown: true,
            hurt: true,
        };
        figures.set(7, slot, &tile, &tile);
        assert_eq!(figures.size(), (1024, 256));
        assert_eq!(figures.slots[7], slot);
        for (i, pixel) in figures.pixels.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(pixel[0] == 9, i % 1024 >= 7 * 128, "{i}");
        }
    }

    #[test]
    fn the_dead_and_missing_leave_their_slots_empty() {
        let mut game = game(2);
        let mut figures = Figures::new(1);
        figures.sprites(&game);
        assert_eq!(
            figures
                .slots
                .map(|s| s.shown)
                .iter()
                .filter(|s| **s)
                .count(),
            2
        );
        // Acid from the ground up.
        for tick in 0..2000 {
            for x in 0..60 {
                for y in 50..90 {
                    game.world_mut()
                        .set(x, y, Cell::new(Material::Acid))
                        .unwrap();
                }
            }
            game.step(Input::default());
            if game.characters()[0].health == 0 {
                figures.sprites(&game);
                assert!(!figures.slots[0].shown);
                return;
            }
            assert!(tick < 1999, "the player survived");
        }
    }

    #[test]
    fn cells_keep_their_place_and_flying_ones_fill_only_gaps() {
        let mut game = Game::arena(42);
        let tones = tones();
        let mut bytes = vec![0; 320 * 180 * 4];
        let mut seen = 0;
        // Fly low over the first pool to throw drops.
        for tick in 0..300 {
            let held = Input::RIGHT | if tick % 40 > 10 { Input::JUMP } else { 0 };
            game.step(Input { held, aim: (30, 0) });
            cells(&game, &tones, &mut bytes);
            for (cell, b) in game.world().cells().iter().zip(bytes.as_chunks::<4>().0) {
                if cell.material == Material::Empty {
                    seen += usize::from(b[3] == 255);
                } else {
                    assert_eq!((b[0], b[3]), (cell.material as u8, 0));
                }
            }
        }
        assert!(seen > 0, "nothing flew");
    }

    /// Steps once and returns what shines.
    fn shone(game: &mut Game, held: u16) -> Vec<Dot> {
        game.step(Input { held, aim: (30, 0) });
        let mut dots = vec![];
        action(game, &mut dots);
        dots
    }

    fn of(dots: &[Dot], kind: Kind) -> Vec<Dot> {
        dots.iter().copied().filter(|d| d.kind == kind).collect()
    }

    /// Adds up what the shaders do with `SKY` and `ABOVE` on every eighth
    /// art pixel of the arena. City windows, rain and sparks give no light at
    /// all, so this is everything that comes from outside.
    #[test]
    fn the_sky_leaves_a_hidden_place_hidden() {
        let game = Game::arena(42);
        let wall = super::super::materials::wall(game.world(), &[]).colour;
        let open: Vec<bool> = wall.as_chunks::<4>().0.iter().map(|p| p[3] == 0).collect();
        let metal: Vec<bool> = game
            .world()
            .cells()
            .iter()
            .map(|c| c.material == Material::Alloy)
            .collect();
        let grey = |[r, g, b]: [f32; 3]| 0.4 * r + 0.4 * g + 0.2 * b;
        let [top, low] = shaders::SKY.map(grey);
        let mut most = 0.0f32;
        for (x, y) in (4..360)
            .step_by(8)
            .flat_map(|y| (4..640).step_by(8).map(move |x| (x, y)))
        {
            let mut sum = 0.0;
            for turn in 0..32 {
                let (up, right) = (turn as f32 * std::f32::consts::TAU / 32.0).sin_cos();
                let at = |i: i32| {
                    (
                        x as f32 + right * (2 * i) as f32,
                        y as f32 - up * (2 * i) as f32,
                    )
                };
                for i in 0.. {
                    let (x, y) = at(i);
                    if y < 0.0 {
                        sum += grey(shaders::ABOVE);
                    }
                    if !(0.0..360.0).contains(&y) || !(0.0..640.0).contains(&x) {
                        break;
                    }
                    let (x, y) = (x as usize, y as usize);
                    if metal[y / 2 * 320 + x / 2] {
                        break;
                    }
                    if open[y * 640 + x] {
                        sum += 2.0 * (top + (low - top) * y as f32 / 360.0);
                    }
                }
            }
            most = most.max(sum / 32.0);
        }
        let units = |light: f32| (light * light::UNIT as f32) as u32;
        assert!(light::meter(units(most)) < light::HIDDEN * 3 / 4, "{most}");
        assert!(light::meter(units(most)) > light::HIDDEN / 4, "{most}");
    }

    #[test]
    fn only_small_signs_stutter() {
        let game = Game::arena(42);
        let marked = contacts(game.lamps());
        let count = marked.iter().filter(|p| p[0] != 0).count();
        assert_eq!(count, 90, "the letters of RAMEN");
    }

    #[test]
    fn light_is_dropped_last_when_there_are_too_many() {
        let dot = |kind| Dot {
            kind,
            at: (0.0, 0.0),
            half: 1.0,
            colour: [1.0; 4],
        };
        let mut dots = vec![dot(Kind::Smoke(0.5)); 50];
        dots.extend([dot(Kind::Spark); 30]);
        dots.extend([dot(Kind::Glow); 10]);
        dots.extend([dot(Kind::Light); 20]);
        assert_eq!(room(&dots, 200), [50, 40, 20]);
        assert_eq!(room(&dots, 110), [50, 40, 20]);
        assert_eq!(room(&dots, 80), [20, 40, 20]);
        assert_eq!(room(&dots, 25), [0, 5, 20]);
        assert_eq!(room(&dots, 7), [0, 0, 7]);
        assert_eq!(room(&[], 7), [0; 3]);
    }

    #[test]
    fn flashes_and_bolts_shine() {
        let mut game = game(1);
        assert!(shone(&mut game, 0).is_empty());
        let dots = shone(&mut game, Input::ATTACK);
        let bolt = game.bolts().iter().flatten().next().unwrap();
        let glows = of(&dots, Kind::Glow);
        assert_eq!(glows.len(), 2, "the bolt and the flash");
        assert_eq!(glows[0].at.0, bolt.position.0 as f32 / 128.0);
        // The bolt's own light is weak next to the flash.
        let lights = of(&dots, Kind::Light);
        assert_eq!(lights.len(), 2);
        assert!(
            lights[0].colour[1] < 0.1 * lights[1].colour[1],
            "{lights:?}"
        );
    }

    /// The jet, the gun's flash and what spills from a torch.
    #[test]
    fn moving_lights_have_the_place_colour_and_strength_of_the_rules() {
        let mut game = game(1);
        shone(&mut game, Input::TORCH);
        let mut most = 0;
        for tick in 0..60 {
            let held = Input::JUMP | if tick > 30 { Input::ATTACK } else { 0 };
            let mut dots = of(&shone(&mut game, held), Kind::Light);
            // The bolts come first, and are not in the rules.
            dots.drain(..game.bolts().iter().flatten().count());
            // The beam waits for sharp shadows (E4.9).
            let round = game.lights().iter().filter(|l| l.cone.is_none());
            let round: Vec<_> = round.collect();
            assert_eq!(dots.len(), round.len());
            most = most.max(round.len());
            for (dot, light) in dots.iter().zip(round) {
                assert_eq!(dot.at, (light.at.0 as f32, light.at.1 as f32));
                // The fall-off of the shader's DOT over all pixels.
                let mut sum = 0.0;
                for (x, y) in (-9..9).flat_map(|y| (-9..9).map(move |x| (x, y))) {
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    let r = (x * x + y * y) / (dot.half * dot.half);
                    sum += (1.0 - r).max(0.0).powi(2);
                }
                let [r, g, b] = [0, 1, 2].map(|i| (dot.colour[i] * sum).sqrt());
                let [red, green, blue] = light.colour.map(|c| f32::from(c) / 255.0);
                assert!((r / g - red / green).abs() < 0.01 && (b / g - blue / green).abs() < 0.01);
                let one = game::light::power(light.colour, 1000, 100) as f32 / 1000.0;
                let power = (r / red).powi(2) * one;
                assert!(
                    (power / light.power as f32 - 1.0).abs() < 0.05,
                    "{light:?} {power}"
                );
            }
        }
        assert_eq!(most, 3);
    }
}
