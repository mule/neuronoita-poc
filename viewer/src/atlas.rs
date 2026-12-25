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
    /// A little up the flame from the first nozzle.
    pub thrust: Point,
    pub grip: Point,
    /// The end of the blade, if one is held.
    pub tip: Point,
    pub head: Point,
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
        let n = (width * height) as usize;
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

impl Atlas {
    /// `decode` turns the bytes of a PNG file into pixels. The files are part of
    /// the program and `tools/bake/check.mjs` has checked them, so a mistake in
    /// one is a panic at the start.
    pub fn new(decode: impl Fn(&[u8]) -> Image) -> Self {
        let mut atlas = Self {
            images: SHEETS.iter().map(|(png, _)| decode(png)).collect(),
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
        for (sheet, (_, text)) in SHEETS.iter().enumerate() {
            for words in rows(text) {
                let v: Vec<f32> = words[2..].iter().map(|n| n.parse().unwrap()).collect();
                atlas.line(sheet, words[0], words[1], &v);
            }
        }
        for words in rows(PALETTES) {
            let material = MATERIALS.iter().position(|m| *m == words[1]).unwrap();
            let glow = (words[2].parse::<f32>().unwrap() * 255.) as u8;
            let palette = atlas
                .palettes
                .entry(words[0])
                .or_insert([([0; 3], 0); MATERIALS.len() * TONES]);
            for (tone, hex) in words[3..].iter().enumerate() {
                let [_, r, g, b] = u32::from_str_radix(hex, 16).unwrap().to_be_bytes();
                palette[material * TONES + tone] = ([r, g, b], glow);
            }
        }
        for words in rows(GEAR).filter(|w| w[0] != "box") {
            let id = words[1].parse().unwrap();
            let weapon = || Weapon {
                picture: words[2],
                both_hands: words[5] == "2",
            };
            match words[0] {
                "outfit" => {
                    let pack = words[3..].contains(&"pack");
                    let colours = words[2];
                    atlas.outfits.insert(id, Outfit { colours, pack });
                }
                "armour" => {
                    atlas
                        .armour
                        .insert(id, Some(words[2]).filter(|c| *c != "-"));
                }
                "gun" => {
                    atlas.guns.insert(id, weapon());
                }
                "blade" => {
                    atlas.blades.insert(id, weapon());
                }
                other => panic!("unknown word {other} in gear.txt"),
            }
        }
        atlas
    }

    fn line(&mut self, sheet: usize, kind: &str, key: &'static str, v: &[f32]) {
        let point = |i: usize| (v[i * 2], v[i * 2 + 1]);
        match kind {
            "s" => {
                let sprite = Sprite {
                    sheet,
                    x: v[0] as usize,
                    y: v[1] as usize,
                    width: v[2] as i32,
                    height: v[3] as i32,
                    left: v[4] as i32,
                    top: v[5] as i32,
                };
                self.sprites.insert(key, sprite);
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
                self.joints.insert(key, joints);
            }
            "tip" => {
                self.muzzles.insert(key, point(0));
            }
            "n" => {
                let frames = Frames {
                    parts: [0, 1, 2].map(|i| v[i] as usize),
                    tilts: v[3] as usize,
                };
                self.frames.insert(key, frames);
            }
            other => panic!("unknown line {other} in a sheet"),
        }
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
        let (x0, y0) = (at.0.round() as i32 + s.left, at.1.round() as i32 + s.top);
        let (width, height) = (to.width, to.height);
        let spot = |x: i32, y: i32| {
            let x = if left { -1 - x0 - x } else { x0 + x } + feet.0;
            let y = y0 + y + feet.1;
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

    #[test]
    fn every_sprite_is_inside_its_picture() {
        let a = atlas();
        for (key, s) in &a.sprites {
            let (width, height) = size(SHEETS[s.sheet].0);
            assert!(s.x + s.width as usize <= width, "{key}");
            assert!(s.y + s.height as usize <= height, "{key}");
        }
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
            assert!(a.pack(outfit));
            for armour in ids(ARMOUR.len()) {
                assert!(a.colours(outfit, armour).is_some());
            }
        }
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
