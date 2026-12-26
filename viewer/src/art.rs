//! City art, neon signs and the shape of the ruin, on a grid of art pixels,
//! two for each cell.
use game::{Game, Lamp, light};

/// Art pixels in a row and in a column.
const WIDTH: usize = 640;
const HEIGHT: usize = 360;
/// Lamps no thicker than this are filled.
const THIN: i32 = 4;

/// Left, top, right and bottom. The last two are outside.
pub type Area = [i32; 4];
type Colour = [f32; 3];

/// Fixed noise from 0 to 1.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// What stands behind a level. None of it is in the rules.
pub struct Setting {
    /// Left of this the back wall reaches the top of the picture, so no rain
    /// falls there.
    pub indoors: i32,
    /// How far down the back wall is broken off, before it gets its ragged edge,
    /// each up to a column.
    pub wall: &'static [(i32, f32)],
    /// Holes in the back wall that show the city.
    pub windows: &'static [Area],
    /// Left edges of the concrete ribs.
    pub ribs: &'static [i32],
    /// Pipes of steel, rust and teal, by number.
    pub pipes: &'static [(Area, usize)],
    pub panels: &'static [Area],
    /// The left edge and the foot of each lattice post. It reaches up to metal.
    pub posts: &'static [(i32, i32)],
    pub cables: &'static [Cable],
    /// The end of a torn cable that throws sparks now and then.
    pub torn: Option<(i32, i32)>,
    /// Where a pipe on the wall leaks steam.
    pub leak: Option<(i32, i32)>,
}
/// Both ends, how far it sags and its thickness.
pub type Cable = ((i32, i32), (i32, i32), f32, i32);

static ARENA: Setting = Setting {
    indoors: 151,
    wall: &[(151, -99.0), (331, 120.0), (471, 206.0), (640, 150.0)],
    windows: &[[84, 26, 140, 150], [184, 184, 232, 226]],
    ribs: &[2, 118, 236, 366, 470, 612],
    pipes: &[
        ([0, 272, 180, 280], 0),
        ([0, 284, 172, 290], 1),
        ([352, 262, 566, 270], 2),
    ],
    panels: &[[350, 276, 436, 306]],
    posts: &[
        (92, 308),
        (160, 308),
        (276, 308),
        (356, 308),
        (410, 308),
        (450, 308),
        (486, 308),
        (546, 308),
        (600, 308),
    ],
    cables: &[
        ((62, 108), (190, 72), 24.0, 2),
        ((276, 72), (372, 94), 34.0, 2),
        ((280, 70), (368, 152), 22.0, 1),
        ((436, 94), (570, 96), 38.0, 2),
        ((430, 94), (486, 150), 22.0, 1),
        ((10, 110), (84, 168), 18.0, 1),
        // Torn off. Its end throws sparks.
        ((402, 94), (426, 113), 7.0, 1),
    ],
    torn: Some((426, 113)),
    leak: Some((104, 271)),
};

/// All indoors. Windows only where the level is lit or high up, so that they
/// give nobody away and no dark place looks bright.
static HALL: Setting = Setting {
    indoors: WIDTH as i32,
    wall: &[(WIDTH as i32, -99.0)],
    windows: &[
        [22, 112, 64, 172],
        [318, 112, 350, 172],
        [500, 78, 550, 162],
    ],
    ribs: &[92, 212, 300, 384, 562],
    pipes: &[
        ([8, 220, 360, 228], 0),
        ([8, 232, 360, 238], 1),
        ([372, 196, 560, 204], 2),
        ([336, 340, 556, 346], 1),
    ],
    panels: &[[24, 262, 84, 306], [392, 226, 462, 272]],
    posts: &[
        (100, 328),
        (170, 328),
        (232, 328),
        (328, 328),
        (484, 328),
        (536, 328),
    ],
    cables: &[
        ((120, 92), (214, 92), 20.0, 2),
        ((206, 92), (312, 92), 14.0, 1),
        ((372, 62), (418, 96), 16.0, 1),
        ((472, 66), (560, 60), 30.0, 2),
        ((120, 212), (240, 212), 22.0, 1),
        ((250, 212), (300, 224), 8.0, 1),
    ],
    torn: Some((300, 224)),
    leak: Some((196, 219)),
};

/// The setting of a game. Only the dark level has a door.
pub fn setting(game: &Game) -> &'static Setting {
    if game.door().is_some() { &HALL } else { &ARENA }
}

/// Five columns for each row of a letter, from the top.
fn glyph(letter: char) -> [u8; 7] {
    match letter {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [15, 16, 16, 16, 16, 16, 15],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [31, 4, 4, 4, 4, 4, 31],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'ネ' => [4, 31, 2, 4, 14, 21, 4],
        'オ' => [2, 31, 2, 6, 10, 18, 6],
        'ン' => [16, 9, 1, 1, 2, 4, 24],
        _ => [0; 7],
    }
}

/// The dots of a word, `step` dots from one letter to the next.
fn dots(word: &str, step: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    word.chars().zip(0..).flat_map(move |(letter, i)| {
        (0..7).zip(glyph(letter)).flat_map(move |(y, bits)| {
            (0..5)
                .filter(move |x| bits >> (4 - x) & 1 != 0)
                .map(move |x| (i * step.0 + x, i * step.1 + y))
        })
    })
}

/// What the game's signs say. The rules know only a lamp's area and colour, so
/// a word shows on every lamp of its colour that it fills exactly. A new sign
/// needs a row here, or it is a frame.
const WORDS: [([u8; 3], &str, (i32, i32)); 4] = [
    ([255, 31, 140], "NEURO", ACROSS),
    ([255, 31, 140], "ネオン", DOWN),
    ([255, 140, 31], "RAMEN", ACROSS),
    ([140, 255, 38], "ACID", ACROSS),
];
const ACROSS: (i32, i32) = (6, 0);
const DOWN: (i32, i32) = (0, 9);

/// Is this lamp a sign, and not a tube or a bulb?
pub fn is_sign(lamp: &Lamp) -> bool {
    let [left, top, right, bottom] = lamp.area.map(i32::from);
    (right - left).min(bottom - top) > THIN
}

/// The art pixels where a lamp shines: letters, a frame or all of a thin tube.
/// Some may be outside the picture.
pub fn tubes(lamp: &Lamp) -> Vec<(i32, i32)> {
    let [left, top, right, bottom] = lamp.area.map(i32::from);
    let (width, height) = (right - left, bottom - top);
    let all = || (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    if !is_sign(lamp) {
        return all().collect();
    }
    for (colour, word, step) in WORDS {
        let last = word.chars().count() as i32 - 1;
        let size = (last * step.0 + 5, last * step.1 + 7);
        let scale = height / size.1;
        if colour == lamp.colour && scale > 0 && (width, height) == (size.0 * scale, size.1 * scale)
        {
            let square = |(x, y)| {
                (0..scale * scale)
                    .map(move |i| (left + x * scale + i % scale, top + y * scale + i / scale))
            };
            return dots(word, step).flat_map(square).collect();
        }
    }
    let side = |x| x == left || x == right - 1;
    let end = |y| y == top || y == bottom - 1;
    all().filter(|&(x, y)| side(x) != end(y)).collect()
}

/// Paint the lamps that shine over a clear picture of 640×360 art pixels. Red,
/// green and blue are the colour of the tube. Any alpha above 0 makes it shine,
/// and 255 gives off all of that colour's light. A lamp gives off as much light
/// as in the rules, whatever its shape.
pub fn signs(lamps: &[Lamp], picture: &mut [[u8; 4]]) {
    let height = picture.len() / WIDTH;
    for lamp in lamps.iter().filter(|l| l.power != 0) {
        let mut tubes = tubes(lamp);
        tubes.retain(|&(x, y)| (0..WIDTH as i32).contains(&x) && (0..height as i32).contains(&y));
        let whole = light::power(lamp.colour, tubes.len() as u32, 100).max(1);
        let alpha = (f64::from(lamp.power) / f64::from(whole) * 255.0).round();
        let [r, g, b] = lamp.colour;
        for (x, y) in tubes {
            picture[y as usize * WIDTH + x as usize] = [r, g, b, alpha.clamp(1.0, 255.0) as u8];
        }
    }
}

/// Size of the city's picture, with its three rows of towers below each other.
pub const CITY: (usize, usize) = (900, 3 * HEIGHT);
/// Pixels of one row of towers.
const ROW: usize = CITY.0 * HEIGHT;

/// The far, middle and near towers. RGBA8. Alpha is 0 outside, 128 for walls
/// and 255 for lights. None of these lights reaches the scene.
pub fn city() -> Vec<[u8; 4]> {
    let mut picture = vec![[0; 4]; CITY.0 * CITY.1];
    for (row, rows) in ROWS.iter().zip(picture.as_chunks_mut::<ROW>().0) {
        let mut x = -10;
        for n in 0.. {
            if x >= CITY.0 as i32 {
                break;
            }
            x += row.tower(&mut Sheet(rows), x, n);
        }
    }
    picture
}

/// One row of towers, with sizes in art pixels.
struct Row {
    seed: u32,
    width: f32,
    /// Where its towers end, and how much higher they may be.
    top: (f32, f32),
    /// From one window to the next.
    window: (i32, i32),
    /// Share of windows that are lit.
    lit: f32,
    gap: f32,
    /// Size of a dot in its signs, or 0 for no signs.
    signs: i32,
}
const ROWS: [Row; 3] = [
    Row {
        seed: 100,
        width: 14.0,
        top: (150.0, 110.0),
        window: (2, 3),
        lit: 0.32,
        gap: 0.0,
        signs: 0,
    },
    Row {
        seed: 140,
        width: 26.0,
        top: (190.0, 150.0),
        window: (3, 4),
        lit: 0.26,
        gap: 22.0,
        signs: 1,
    },
    Row {
        seed: 180,
        width: 44.0,
        top: (262.0, 130.0),
        window: (5, 7),
        lit: 0.13,
        gap: 60.0,
        signs: 2,
    },
];
const WINDOW_LIGHTS: [Colour; 5] = [
    [1.0, 0.72, 0.4],
    [0.45, 0.8, 1.0],
    [1.0, 0.35, 0.7],
    [0.95, 0.9, 0.75],
    [0.4, 1.0, 0.85],
];
const SIGN_LIGHTS: [Colour; 6] = [
    [1.0, 0.12, 0.55],
    [0.10, 0.85, 1.0],
    [1.0, 0.55, 0.12],
    [0.55, 1.0, 0.15],
    [0.55, 0.25, 1.0],
    [1.0, 0.13, 0.08],
];
const CITY_WORDS: [&str; 6] = ["HOTEL", "BAR", "ネオン", "RAMEN", "CORE", "NEON"];

fn pick<T: Copy>(from: &[T], k: f32) -> T {
    from[(k * from.len() as f32) as usize % from.len()]
}

struct Sheet<'a>(&'a mut [[u8; 4]]);

impl Sheet<'_> {
    fn put(&mut self, x: i32, y: i32, colour: Colour, lit: bool) {
        if (0..CITY.0 as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            let [r, g, b] = colour.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            self.0[y as usize * CITY.0 + x as usize] = [r, g, b, if lit { 255 } else { 128 }];
        }
    }
}

impl Row {
    /// Paint the tower number `n` at `x`. Returns the way to the next one.
    fn tower(&self, sheet: &mut Sheet, x: i32, n: i32) -> i32 {
        let seed = self.seed;
        let r = |k| hash(n, seed as i32, seed + k);
        let dim = |c: Colour, k: f32| c.map(|v| v * k);
        let width = (self.width * (0.7 + 1.1 * r(1))) as i32;
        let mut top = (self.top.0 - self.top.1 * r(2) * r(2) * 1.6 - 20.0 * r(3)) as i32;
        if self.signs == 2 && r(4) > 0.55 {
            top += 40;
        }
        let wall = dim([0.09, 0.10, 0.16], 0.7 + 0.6 * r(5));
        let lit = self.lit * (0.3 + 1.4 * r(6));
        let usual = pick(&WINDOW_LIGHTS, r(7));
        let (sx, sy) = self.window;
        for y in top.max(0)..HEIGHT as i32 {
            let down = y - top;
            let inset = if down < 12 && r(8) > 0.5 {
                width / 4
            } else {
                0
            };
            for along in inset..width - inset {
                let shade = if along == inset {
                    1.7
                } else if down % (sy * 6) == 0 {
                    0.6
                } else {
                    1.0 + 0.3 * hash(along / 6, down / 9, seed)
                };
                sheet.put(x + along, y, dim(wall, shade), false);
                let window = along % sx < sx - 1
                    && down % sy < sy / 2
                    && down > 4
                    && (2..width - 2).contains(&along);
                let (cx, cy) = (along / sx, down / sy);
                // Some floors and stairwells are lit as a whole.
                let floor = hash(n, cy, seed + 9) > 0.9 && hash(cx, cy, seed) < 0.7;
                let stairs = hash(n, cx, seed + 10) > 0.94;
                if window && (hash(n * 977 + cx, cy, seed + 11) < lit || floor || stairs) {
                    let colour = if hash(cx, cy, seed + 12) > 0.7 {
                        pick(&WINDOW_LIGHTS, hash(cx, cy, seed + 13))
                    } else {
                        usual
                    };
                    let bright = 0.35 + 0.5 * hash(cx, cy, seed + 14);
                    sheet.put(x + along, y, dim(colour, bright), true);
                }
            }
        }
        if r(15) > 0.45 {
            // A mast with a red light.
            let (middle, tall) = (x + width / 2, (8.0 + 26.0 * r(16)) as i32);
            for up in 1..tall {
                let half = if self.signs == 2 && up % 7 == 0 { 2 } else { 0 };
                (-half..=half).for_each(|d| sheet.put(middle + d, top - up, wall, false));
            }
            sheet.put(middle, top - tall, [1.0, 0.15, 0.12], true);
        }
        if self.signs > 0 && r(17) > 0.45 {
            let colour = pick(&SIGN_LIGHTS, r(18));
            let word = pick(&CITY_WORDS, r(19));
            let k = self.signs;
            let (left, first) = (x + width - 8 * k, top + 14 + (20.0 * r(20)) as i32);
            let long = word.chars().count() as i32 * 8 * k + 4;
            for y in first - 3..first + long {
                (left - 3..left + 5 * k + 3)
                    .for_each(|x| sheet.put(x, y, [0.05, 0.05, 0.08], false));
                sheet.put(left - 3, y, dim(colour, 0.7), true);
            }
            for (x, y) in dots(word, (0, 8)) {
                (0..k * k).for_each(|i| {
                    sheet.put(left + x * k + i % k, first + y * k + i / k, colour, true)
                });
            }
        }
        width + (r(21) * r(21) * self.gap) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::Game;

    fn painted(lamps: &[Lamp]) -> Vec<[u8; 4]> {
        let mut picture = vec![[0; 4]; WIDTH * HEIGHT];
        signs(lamps, &mut picture);
        picture
    }

    fn lamp(area: [i16; 4], power: u32) -> Lamp {
        Lamp {
            id: 0,
            area,
            colour: [255, 0, 0],
            power,
            caged: false,
        }
    }

    #[test]
    fn every_lamp_of_the_arena_gives_the_light_that_the_rules_say() {
        for lamp in Game::arena(42).lamps() {
            let picture = painted(&[*lamp]);
            let [left, top, right, bottom] = lamp.area.map(|v| v as usize);
            let mut light = 0.0;
            for (i, [r, g, b, a]) in picture.into_iter().enumerate() {
                if a != 0 {
                    let (x, y) = (i % WIDTH, i / WIDTH);
                    assert!((left..right).contains(&x) && (top..bottom).contains(&y));
                    assert_eq!([r, g, b], lamp.colour);
                    light += f64::from(light::power(lamp.colour, 1000, 100)) / 1000.0
                        * f64::from(a)
                        / 255.0;
                }
            }
            let want = f64::from(lamp.power);
            assert!((light - want).abs() < 0.02 * want, "{lamp:?} {light}");
        }
    }

    /// The rules count these pixels too, in `game/src/arena.rs`.
    #[test]
    fn the_signs_of_the_arena_have_their_letters() {
        let count: Vec<_> = Game::arena(42)
            .lamps()
            .iter()
            .map(|l| tubes(l).len())
            .collect();
        assert_eq!(count, [765, 250, 156, 90, 64, 84, 40, 24]);
        let ramen = Game::arena(42).lamps()[3];
        let lit = tubes(&ramen);
        let row = |y| -> String {
            let at = |x| (588 + x, 116 + y);
            (0..29)
                .map(|x| if lit.contains(&at(x)) { '#' } else { '.' })
                .collect()
        };
        assert_eq!(row(0), "####...###..#...#.#####.#...#");
        assert_eq!(row(3), "####..#####.#.#.#.####..#.#.#");
    }

    #[test]
    fn other_lamps_are_frames_and_odd_ones_do_not_panic() {
        let count = |lamp| painted(&[lamp]).iter().filter(|p| p[3] != 0).count();
        assert_eq!(count(lamp([10, 10, 30, 20], 1 << 20)), 52);
        assert_eq!(count(lamp([10, 10, 30, 12], 1 << 20)), 40);
        assert_eq!(count(lamp([630, 350, 700, 351], u32::MAX)), 10);
        assert_eq!(count(lamp([-5, -5, 1, 1], 1 << 20)), 0);
        assert_eq!(count(lamp([9, 9, 9, 9], 1)), 0);
        assert_eq!(count(lamp([20, 20, 10, 10], 1)), 0);
        assert_eq!(count(lamp([10, 10, 30, 20], 0)), 0);
        // The size of NEURO in another colour.
        assert_eq!(count(lamp([306, 177, 393, 198], 1 << 20)), 2 * (85 + 19));
        assert!(painted(&[]).iter().all(|p| *p == [0; 4]));
    }

    #[test]
    fn the_city_has_three_rows_with_lights_and_is_the_same_every_time() {
        let picture = city();
        assert!(picture == city());
        let mut above = 0;
        for row in picture.as_chunks::<ROW>().0 {
            let share = |a| row.iter().filter(|p| p[3] == a).count() as f32 / row.len() as f32;
            let (sky, lit) = (share(0), share(255));
            assert!(sky > 0.1 && (0.01..0.3).contains(&lit), "{sky} {lit}");
            // Nearer rows leave more sky free.
            let free = row[..CITY.0 * 100].iter().filter(|p| p[3] == 0).count();
            assert!(free > above);
            above = free / 2;
        }
    }
}
