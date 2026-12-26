//! Reads the baked sprites that are built into the viewer, and finds the
//! picture of an item by its ID. `docs/assets.md` explains the files.
//!
//! A pixel holds a material and a tone, not a colour, and no light is painted
//! in. [`Atlas::put`] turns it into colour, normal and glow for the renderer.
//! This file has no window, so the caller decodes the PNG files for it.
use std::collections::HashMap;

/// Sprite pixels across one cell of the game.
pub const PIXELS_PER_CELL: i32 = 4;
/// Sprite pixels that an aiming arm, a weapon or a joint is measured in, right
/// and down from the middle of the feet, for a figure that faces right.
pub type Point = (f32, f32);

/// A decoded picture, four bytes a pixel.
pub struct Image {
    pub width: usize,
    pub rgba: Vec<u8>,
}

const SHEETS: [(&[u8], &str); 2] = [
    (
        include_bytes!("../../assets/sprites/runner.png"),
        include_str!("../../assets/sprites/runner.txt"),
    ),
    (
        include_bytes!("../../assets/sprites/moves.png"),
        include_str!("../../assets/sprites/moves.txt"),
    ),
];
const GEAR: &str = include_str!("../../assets/gear.txt");
const PALETTES: &str = include_str!("../../assets/palettes.txt");
/// Materials in the order of the bake script, each with five tones.
const MATERIALS: [&str; 8] = [
    "cloth", "dark", "pants", "skin", "glow", "metal", "coil", "blade",
];
const TONES: usize = 5;

struct Sprite {
    sheet: usize,
    x: usize,
    y: usize,
    width: i32,
    height: i32,
    /// Its corner, from the joint it is drawn at.
    left: i32,
    top: i32,
}

/// Places on a body, one set for every frame and tilt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    /// The shoulder of the arm that aims, and of the other one.
    pub near: Point,
    pub far: Point,
    pub nozzles: [Point; 2],
    /// A little down the flame of the first nozzle. The flame points along
    /// `thrust` minus `nozzles[0]`.
    pub thrust: Point,
    /// The right hand, and the end of a blade in it. Always a blade, even while
    /// a gun is held. In moves with an arm that aims, it is the hidden hand of
    /// the clip: use [`Atlas::muzzle`] there.
    pub grip: Point,
    pub tip: Point,
    pub head: Point,
    /// The foot that kicks in a kick, otherwise the left one.
    pub toe: Point,
}

/// Frames of the wind-up, the blow and the rest, and the tilts of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frames {
    pub parts: [usize; 3],
    pub tilts: usize,
}

/// Colour and glow of every material and tone.
pub type Palette = [([u8; 3], u8); MATERIALS.len() * TONES];

#[derive(Clone, Copy)]
struct Weapon {
    picture: &'static str,
    both_hands: bool,
}
struct Outfit {
    colours: &'static str,
    pack: bool,
}

/// Where a figure is drawn: colour, and normal with glow and gloss.
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub colour: Vec<[u8; 4]>,
    pub normal: Vec<[u8; 4]>,
}
impl Canvas {
    pub fn new(width: i32, height: i32) -> Self {
        let side = |v: i32| usize::try_from(v).expect("a canvas has no negative side");
        let n = side(width) * side(height);
        Self {
            width,
            height,
            colour: vec![[0; 4]; n],
            normal: vec![[0; 4]; n],
        }
    }
}

pub struct Atlas {
    images: Vec<Image>,
    sprites: HashMap<&'static str, Sprite>,
    joints: HashMap<&'static str, Joints>,
    muzzles: HashMap<&'static str, Point>,
    frames: HashMap<&'static str, Frames>,
    palettes: HashMap<&'static str, Palette>,
    outfits: HashMap<u8, Outfit>,
    armour: HashMap<u8, Option<&'static str>>,
    guns: HashMap<u8, Weapon>,
    blades: HashMap<u8, Weapon>,
}

/// Lines without comments, cut into words.
fn rows(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    text.lines()
        .map(|l| l.split('#').next().unwrap().split_whitespace().collect())
        .filter(|w: &Vec<_>| !w.is_empty())
}

/// `count` numbers.
fn numbers(words: &[&str], count: usize) -> Result<Vec<f32>, String> {
    if words.len() != count {
        return Err(format!("{} numbers instead of {count}", words.len()));
    }
    let number = |w: &&str| w.parse().ok().filter(|n: &f32| n.is_finite());
    let bad = |w: &&str| format!("\"{w}\" is not a number");
    words.iter().map(|w| number(w).ok_or(bad(w))).collect()
}
/// A whole number from `least` to 65,535.
fn whole(n: f32, least: i32) -> Result<i32, String> {
    if n.fract() == 0. && n >= least as f32 && n <= 65_535. {
        Ok(n as i32)
    } else {
        Err(format!("{n} is not a whole number from {least} to 65535"))
    }
}
fn add<K: std::hash::Hash + Eq, V>(map: &mut HashMap<K, V>, key: K, v: V) -> Result<(), String> {
    match map.insert(key, v) {
        None => Ok(()),
        Some(_) => Err("is there twice".into()),
    }
}

impl Atlas {
    /// `decode` turns the bytes of a PNG file into pixels. The files are part of
    /// the program and `tools/bake/check.mjs` has checked them, so a mistake in
    /// one, or in the decoder, is a panic at the start that names the line.
    pub fn new(decode: impl Fn(&[u8]) -> Image) -> Self {
        let images = SHEETS.iter().map(|(png, _)| decode(png)).collect();
        let texts = SHEETS.map(|(_, text)| text);
        Self::read(images, &texts, PALETTES, GEAR).unwrap_or_else(|e| panic!("{e}"))
    }

    fn read(
        images: Vec<Image>,
        sheets: &[&'static str],
        palettes: &'static str,
        gear: &'static str,
    ) -> Result<Self, String> {
        let mut atlas = Self {
            images,
            sprites: HashMap::new(),
            joints: HashMap::new(),
            muzzles: HashMap::new(),
            frames: HashMap::new(),
            palettes: HashMap::new(),
            outfits: HashMap::new(),
            armour: HashMap::new(),
            guns: HashMap::new(),
            blades: HashMap::new(),
        };
        if atlas.images.len() != sheets.len() {
            return Err("not one picture for each list".into());
        }
        for (i, image) in atlas.images.iter().enumerate() {
            let row = image.width.saturating_mul(4);
            if image.rgba.is_empty() || row == 0 || !image.rgba.len().is_multiple_of(row) {
                let n = image.rgba.len();
                return Err(format!("sheet {i}: {n} bytes in rows of {row}"));
            }
        }
        for (sheet, text) in sheets.iter().enumerate() {
            for words in rows(text) {
                atlas
                    .line(sheet, &words)
                    .map_err(|e| format!("sheet {sheet}, {}: {e}", words.join(" ")))?;
            }
        }
        atlas.read_palettes(palettes)?;
        for words in rows(gear).filter(|w| w[0] != "box") {
            atlas
                .item(&words)
                .map_err(|e| format!("gear.txt, {}: {e}", words.join(" ")))?;
        }
        Ok(atlas)
    }

    fn read_palettes(&mut self, text: &'static str) -> Result<(), String> {
        let mut seen = HashMap::new();
        for words in rows(text) {
            let mut read = || {
                let [name, material, glow, tones @ ..] = &words[..] else {
                    return Err("too few words".to_string());
                };
                let m = MATERIALS.iter().position(|m| m == material);
                let m = m.ok_or("unknown material")?;
                add(&mut seen, (*name, m), ())?;
                let glow = numbers(&[glow], 1)?[0];
                if !(0. ..=1.).contains(&glow) || tones.len() != TONES {
                    return Err(format!("needs a glow from 0 to 1 and {TONES} colours"));
                }
                let empty = [([0; 3], 0); MATERIALS.len() * TONES];
                let palette = self.palettes.entry(name).or_insert(empty);
                for (tone, hex) in tones.iter().enumerate() {
                    let colour = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6);
                    let colour = colour.ok_or(format!("{hex} is not a colour"))?;
                    let [_, r, g, b] = colour.to_be_bytes();
                    palette[m * TONES + tone] = ([r, g, b], (glow * 255.) as u8);
                }
                Ok(())
            };
            read().map_err(|e| format!("palettes.txt, {}: {e}", words.join(" ")))?;
        }
        for name in self.palettes.keys() {
            if let Some(m) = (0..MATERIALS.len()).find(|m| !seen.contains_key(&(*name, *m))) {
                return Err(format!("palettes.txt, {name}: no {}", MATERIALS[m]));
            }
        }
        Ok(())
    }

    /// A row of gear.txt.
    fn item(&mut self, words: &[&'static str]) -> Result<(), String> {
        let [kind, id, name, more @ ..] = words else {
            return Err("too few words".into());
        };
        let id = id.parse::<u8>();
        let id = id.map_err(|_| "the ID is not from 0 to 255")?;
        let known = |colours: &'static str| match self.palettes.contains_key(colours) {
            true => Ok(colours),
            false => Err(format!("no colours {colours}")),
        };
        match (*kind, more) {
            ("outfit", _) => {
                let (colours, pack) = (known(name)?, more.contains(&"pack"));
                add(&mut self.outfits, id, Outfit { colours, pack })
            }
            ("armour", []) => {
                let over = Some(*name).filter(|c| *c != "-").map(known).transpose()?;
                add(&mut self.armour, id, over)
            }
            ("gun" | "blade", _) => {
                let map = match *kind {
                    "gun" => &mut self.guns,
                    _ => &mut self.blades,
                };
                let weapon = match more {
                    // It looks like one above it.
                    [] => map.values().find(|w| w.picture == *name).copied(),
                    [_, _, hands @ ("1" | "2")] => Some(Weapon {
                        picture: name,
                        both_hands: *hands == "2",
                    }),
                    _ => return Err("needs a tip and 1 or 2 hands".into()),
                };
                add(map, id, weapon.ok_or("no such picture above it")?)
            }
            _ => Err("unknown kind of line".into()),
        }
    }

    /// A line in the list of a sheet.
    fn line(&mut self, sheet: usize, words: &[&'static str]) -> Result<(), String> {
        let [kind, key, v @ ..] = words else {
            return Err("too few words".into());
        };
        let count = match *kind {
            "s" => 6,
            "at" => 18,
            "tip" => 2,
            "n" => 4,
            _ => return Err("unknown kind of line".into()),
        };
        let v = numbers(v, count)?;
        let point = |i: usize| (v[i * 2], v[i * 2 + 1]);
        match *kind {
            "s" => {
                let sprite = Sprite {
                    sheet,
                    x: whole(v[0], 0)? as usize,
                    y: whole(v[1], 0)? as usize,
                    width: whole(v[2], 1)?,
                    height: whole(v[3], 1)?,
                    left: whole(v[4], -65_535)?,
                    top: whole(v[5], -65_535)?,
                };
                self.check_pixels(&sprite)?;
                add(&mut self.sprites, key, sprite)
            }
            "at" => {
                let joints = Joints {
                    near: point(0),
                    far: point(1),
                    nozzles: [point(2), point(3)],
                    thrust: point(4),
                    grip: point(5),
                    tip: point(6),
                    head: point(7),
                    toe: point(8),
                };
                add(&mut self.joints, key, joints)
            }
            "tip" => add(&mut self.muzzles, key, point(0)),
            _ => {
                let part = |i: usize| whole(v[i], 0).map(|n| n as usize);
                let frames = Frames {
                    parts: [part(0)?, part(1)?, part(2)?],
                    tilts: whole(v[3], 1)? as usize,
                };
                add(&mut self.frames, key, frames)
            }
        }
    }

    /// That a sprite is inside its picture and every pixel has a colour, so that
    /// `put` cannot fail in the middle of a game.
    fn check_pixels(&self, s: &Sprite) -> Result<(), String> {
        let image = &self.images[s.sheet];
        let (right, bottom) = (s.x + s.width as usize, s.y + s.height as usize);
        if right > image.width || bottom > image.rgba.len() / 4 / image.width {
            return Err("outside the picture".into());
        }
        for y in s.y..bottom {
            let row = &image.rgba[(y * image.width + s.x) * 4..(y * image.width + right) * 4];
            let mut solid = row.as_chunks::<4>().0.iter().filter(|p| p[3] > 0);
            if let Some(p) = solid.find(|p| usize::from(p[0]) >= MATERIALS.len() * TONES) {
                return Err(format!("a pixel has the unknown tone {}", p[0]));
            }
        }
        Ok(())
    }

    /// Frames of a move such as `run`, if it is baked.
    pub fn frames(&self, name: &str) -> Option<Frames> {
        self.frames.get(name).copied()
    }
    /// Joints of a frame such as `run/3/2`: move, frame and tilt.
    pub fn joints(&self, frame: &str) -> Option<Joints> {
        self.joints.get(frame).copied()
    }
    /// The muzzle of a gun or the end of a blade such as `pistol/aim/12`, from
    /// the near shoulder.
    pub fn muzzle(&self, key: &str) -> Option<Point> {
        self.muzzles.get(key).copied()
    }
    /// Whether there is such a sprite. `off/run/0` tells that `run` has no arms of
    /// its own and carries an arm that aims, unlike a cut or a fall.
    pub fn has(&self, key: &str) -> bool {
        self.sprites.contains_key(key)
    }

    /// The first word of a gun's sprites, by its row in `game::items::GUNS`.
    pub fn gun(&self, id: u8) -> Option<&'static str> {
        self.guns.get(&id).map(|w| w.picture)
    }
    /// The same for `game::items::BLADES`.
    pub fn blade(&self, id: u8) -> Option<&'static str> {
        self.blades.get(&id).map(|w| w.picture)
    }
    /// Whether the other arm, `brace`, reaches for this gun while it aims.
    pub fn braced(&self, gun: u8) -> bool {
        self.guns.get(&gun).is_some_and(|w| w.both_hands)
    }
    /// Whether this armour has a row in gear.txt, even one that changes nothing.
    pub fn armoured(&self, armour: u8) -> bool {
        self.armour.contains_key(&armour)
    }
    /// Whether an outfit shows the jetpack, the layer `pack`.
    pub fn pack(&self, outfit: u8) -> bool {
        self.outfits.get(&outfit).is_some_and(|o| o.pack)
    }
    /// The colours of an outfit under some armour. `None` if the outfit has no
    /// picture.
    pub fn colours(&self, outfit: u8, armour: u8) -> Option<&Palette> {
        let own = self.outfits.get(&outfit)?.colours;
        let over = self.armour.get(&armour).copied().flatten();
        self.palettes.get(over.unwrap_or(own))
    }

    /// Draws one sprite with its joint at `at` from the feet, which are on the
    /// corner between pixels at `feet`. `left` mirrors the whole figure around
    /// them. `edge` darkens what lies just outside the sprite, so that a sleeve
    /// stands out from the jacket. `false` means that there is no such sprite.
    #[allow(clippy::too_many_arguments)]
    pub fn put(
        &self,
        to: &mut Canvas,
        key: &str,
        feet: (i32, i32),
        at: Point,
        left: bool,
        palette: &Palette,
        edge: bool,
    ) -> bool {
        let Some(s) = self.sprites.get(key) else {
            return false;
        };
        let image = &self.images[s.sheet];
        // Wide enough that a place far outside the canvas cannot overflow.
        let far = |v: f32, side: i32| i64::from(v.round() as i32) + i64::from(side);
        let (x0, y0) = (far(at.0, s.left), far(at.1, s.top));
        let (width, height) = (i64::from(to.width), i64::from(to.height));
        let spot = |x: i32, y: i32| {
            let (x, y) = (x0 + i64::from(x), y0 + i64::from(y) + i64::from(feet.1));
            let x = if left { -1 - x } else { x } + i64::from(feet.0);
            let inside = (0..width).contains(&x) && (0..height).contains(&y);
            inside.then(|| (y * width + x) as usize)
        };
        let source = |x: i32, y: i32| {
            let inside = (0..s.width).contains(&x) && (0..s.height).contains(&y);
            let i = inside.then(|| ((s.y + y as usize) * image.width + s.x + x as usize) * 4)?;
            let p = &image.rgba[i..i + 4];
            (p[3] > 0).then_some([p[0], p[1], p[2]])
        };
        if edge {
            for y in -1..=s.height {
                for x in -1..=s.width {
                    let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                    if source(x, y).is_none()
                        && beside.iter().any(|d| source(x + d.0, y + d.1).is_some())
                        && let Some(o) = spot(x, y)
                    {
                        for v in &mut to.colour[o][..3] {
                            *v = (u32::from(*v) * 133 / 256) as u8;
                        }
                    }
                }
            }
        }
        for y in 0..s.height {
            for x in 0..s.width {
                if let (Some([tone, right, down]), Some(o)) = (source(x, y), spot(x, y)) {
                    let ([r, g, b], glow) = palette[usize::from(tone)];
                    to.colour[o] = [r, g, b, 255];
                    let right = if left { 255 - right } else { right };
                    to.normal[o] = [right, down, glow, 150];
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::items::{ARMOUR, BLADES, GUNS, OUTFITS};

    /// Width and height in the head of a PNG file.
    fn size(png: &[u8]) -> (usize, usize) {
        let at = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
        (at(16), at(20))
    }
    /// The real places with made-up pixels, each different from its neighbours.
    /// `check.mjs` looks at the real ones.
    fn atlas() -> Atlas {
        Atlas::new(|png| {
            let (width, height) = size(png);
            let pixel = |i: usize| {
                let v = i.wrapping_mul(2_654_435_761) >> 7;
                let solid = if v.is_multiple_of(5) { 0 } else { 255 };
                [(v % 40) as u8, (v >> 8) as u8, (v >> 16) as u8, solid]
            };
            let rgba = (0..width * height).flat_map(pixel).collect();
            Image { width, rgba }
        })
    }

    /// A small picture of 4 by 2 pixels with its files, some changed.
    fn small(tone: u8, bytes: usize, sheet: &str, palettes: &str, gear: &str) -> Option<String> {
        let rgba = [tone, 128, 128, 255].repeat(8)[..bytes].to_vec();
        let texts = [sheet, palettes, gear].map(|t| &*t.to_string().leak());
        let images = vec![Image { width: 4, rgba }];
        Atlas::read(images, &texts[..1], texts[1], texts[2]).err()
    }

    #[test]
    fn a_broken_file_is_refused() {
        let all = PALETTES;
        let good = "s body/a/0/0 1 0 3 2 -1 -2";
        assert_eq!(small(39, 32, good, all, GEAR), None);
        let sheet = |text| small(39, 32, text, all, GEAR);
        let gear = |text| small(39, 32, good, all, text);
        let short = all.trim_end().rsplit_once('\n').unwrap().0;
        for (error, part) in [
            (small(40, 32, good, all, GEAR), "unknown tone 40"),
            (small(39, 28, good, all, GEAR), "28 bytes in rows of 16"),
            (small(39, 0, good, all, GEAR), "0 bytes"),
            (sheet("s a 2 0 3 2 0 0"), "outside the picture"),
            (sheet("s a 0 1 3 2 0 0"), "outside the picture"),
            (sheet("s a -1 0 3 2 0 0"), "whole number"),
            (sheet("s a 0.5 0 3 2 0 0"), "whole number"),
            (sheet("s a 0 0 0 2 0 0"), "whole number"),
            (sheet("s a 0 0 3 2 1e9 0"), "whole number"),
            (sheet("s a 0 0 3 2 0"), "5 numbers instead of 6"),
            (sheet("at a 1 2"), "2 numbers instead of 18"),
            (sheet("tip a 1 NaN"), "not a number"),
            (sheet("n a 1 1 1 0"), "whole number"),
            (sheet("s"), "too few words"),
            (sheet("what a 1"), "unknown kind"),
            (sheet("tip a 1 2\ntip a 1 2"), "twice"),
            (small(39, 32, good, short, GEAR), "palettes.txt, "),
            (small(39, 32, good, "x hair 0 0 0 0 0 0", ""), "material"),
            (small(39, 32, good, "x skin 2 0 0 0 0 0", ""), "glow"),
            (gear("outfit 256 lift body"), "0 to 255"),
            (gear("outfit 1.5 lift body"), "0 to 255"),
            (gear("outfit 0 nobody body"), "no colours nobody"),
            (gear("armour 0 - what"), "unknown kind"),
            (gear("armour 0 -\narmour 0 -"), "twice"),
            (gear("gun 0 pistol 0.2 0 3"), "hands"),
            (gear("gun 0 pistol"), "no such picture"),
            (gear("gun 0"), "too few words"),
        ] {
            let error = error.expect(part);
            assert!(error.contains(part), "{error} instead of {part}");
        }
    }

    /// What the guards need: no jetpack, and the picture of another weapon.
    #[test]
    fn items_can_share_a_picture_and_go_without_a_jetpack() {
        let gear = format!("{GEAR}\noutfit 200 guard body\ngun 200 scatter\nblade 200 blade\n");
        let a = Atlas::read(vec![], &[], PALETTES, gear.leak()).unwrap();
        assert!(!a.pack(200) && a.colours(200, 0).is_some());
        assert!(a.gun(200) == a.gun(1) && a.braced(200));
        assert_eq!(a.blade(200), a.blade(0));
    }

    #[test]
    fn places_far_away_draw_nothing() {
        let a = atlas();
        let palette = a.colours(0, 0).unwrap();
        let mut c = Canvas::new(8, 8);
        for left in [false, true] {
            for far in [i32::MIN, i32::MAX] {
                let at = (far as f32, far as f32);
                assert!(a.put(&mut c, "body/run/0/2", (far, far), at, left, palette, true));
            }
        }
        assert!(c.colour.iter().all(|c| c[3] == 0));
    }

    #[test]
    fn every_item_has_its_picture() {
        let a = atlas();
        let ids = |n: usize| 0..n as u8;
        for gun in ids(GUNS.len()) {
            let name = a.gun(gun).unwrap();
            for i in 0..25 {
                assert!(a.has(&format!("{name}/aim/{i}")), "{name} {i}");
                assert!(a.muzzle(&format!("{name}/aim/{i}")).is_some());
            }
            assert!(a.has(&format!("{name}/kick/0/0")));
        }
        assert!(a.braced(1) && !a.braced(0));
        for blade in ids(BLADES.len()) {
            assert!(a.has(&format!("{}/cut/0/1", a.blade(blade).unwrap())));
        }
        for outfit in ids(OUTFITS.len()) {
            for armour in ids(ARMOUR.len()) {
                assert!(a.colours(outfit, armour).is_some());
            }
        }
        assert!(a.pack(0) && a.pack(1));
        assert_ne!(a.colours(0, 0), a.colours(1, 0));
        assert_ne!(a.colours(0, 0), a.colours(0, 1));
        assert!(a.gun(200).is_none() && a.colours(200, 0).is_none());
    }

    #[test]
    fn every_frame_has_its_layers_and_joints() {
        let a = atlas();
        assert_eq!(a.frames("cut").unwrap().parts, [4, 4, 6]);
        for (name, frames) in &a.frames {
            for f in 0..frames.parts.iter().sum() {
                for tilt in 0..frames.tilts {
                    let id = format!("{name}/{f}/{tilt}");
                    assert!(a.has(&format!("body/{id}")) && a.has(&format!("pack/{id}")));
                    assert!(a.joints(&id).is_some(), "{id}");
                }
            }
        }
    }

    /// The last row of a standing body is the one above the floor.
    #[test]
    fn feet_touch_the_floor() {
        let a = atlas();
        for name in ["idle", "stance", "ready", "duck", "crouch"] {
            for f in 0..a.frames(name).unwrap().parts[2] {
                for tilt in 0..5 {
                    let s = &a.sprites[format!("body/{name}/{f}/{tilt}").as_str()];
                    assert_eq!(s.top + s.height, 0, "{name}/{f}/{tilt}");
                }
            }
        }
    }

    #[test]
    fn left_mirrors_right() {
        let a = atlas();
        let palette = a.colours(0, 0).unwrap();
        let joints = a.joints("run/3/2").unwrap();
        let [right, left] = [false, true].map(|left| {
            let mut c = Canvas::new(128, 96);
            for (key, at, edge) in [
                ("off/run/3", joints.far, false),
                ("body/run/3/2", (0., 0.), false),
                ("pack/run/3/2", (0., 0.), false),
                ("arm/aim/15", joints.near, true),
                ("pistol/aim/15", joints.near, false),
            ] {
                assert!(a.put(&mut c, key, (64, 80), at, left, palette, edge));
            }
            c
        });
        assert!(right.colour.iter().filter(|c| c[3] > 0).count() > 400);
        for y in 0..96 {
            for x in 0..128 {
                let (one, two) = (y * 128 + x, y * 128 + 127 - x);
                assert_eq!(right.colour[one], left.colour[two]);
                let (n, m) = (right.normal[one], left.normal[two]);
                let turned = if n[3] > 0 { 255 - n[0] } else { 0 };
                assert_eq!([turned, n[1], n[2], n[3]], m);
            }
        }
    }

    #[test]
    fn a_missing_sprite_draws_nothing_and_edges_are_cut_off() {
        let a = atlas();
        let palette = a.colours(0, 0).unwrap();
        let mut c = Canvas::new(8, 8);
        assert!(!a.put(
            &mut c,
            "body/hop/0/0",
            (4, 8),
            (0., 0.),
            false,
            palette,
            true
        ));
        assert!(c.colour.iter().all(|c| c[3] == 0));
        assert!(a.put(
            &mut c,
            "body/run/0/2",
            (4, 8),
            (0., 0.),
            true,
            palette,
            true
        ));
        assert!(c.colour.iter().any(|c| c[3] > 0));
    }
}
