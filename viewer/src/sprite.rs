//! Attacks, bolts, hits and bars for both looks, and the plain figures.
//!
//! The new look has its figures from `runner`. A plain one is a stack of
//! layers: a sheathed blade, body, outfit, armour and the weapon in hand. Each
//! layer is a row in a table with the same IDs as `game::items`. A new item
//! gets a row at the end of its table. An ID without a row draws nothing.
//!
//! Swings and kicks are drawn from the game state. [`Effects`] adds what one
//! state cannot show: shots, impacts, hits and deaths.
use crate::runner::Runner;
use game::items::{ARMOUR, BLADES, GUNS, KICK, OUTFITS, Strike};
use game::sight::{Know, Mode, Sight};
use game::{Action, Bolt, CELL, Character, FULL_HEALTH, Flying, Game, HEIGHT, Hand, Vector, WIDTH};

use sim::{Material, World};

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

/// The other leg is stretched out by `Figure::kicking_leg`.
const KICKING: Legs = [b"..dddd..", b"...dd...", b"...d....", b"..bb...."];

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
const OUTFIT_LOOKS: &[Outfit] = &[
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
    Outfit {
        art: [b"..jjjj..", b"..jkkj..", b"..jjjj..", b"..jkkj.."],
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
            (b'j', [255, 0, 20]),
            (b'k', [120, 20, 90]),
            (b'b', [255, 0, 20]),
            (b'f', [255, 255, 255]),
            (b'g', [255, 0, 20]),
        ],
    },
];

struct Armour {
    /// Starts at the top of the head.
    art: &'static [Row],
    colours: Palette,
}
const ARMOUR_LOOKS: &[Armour] = &[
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
    // Only the chest, on the side it looks to.
    Armour {
        art: &[
            b"........",
            b"........",
            b"........",
            b"........",
            b"...aaaa.",
            b"....aea.",
            b"....aaa.",
        ],
        colours: &[(b'a', [255, 255, 255]), (b'e', [255, 0, 20])],
    },
];

struct Blade {
    /// Worn on the back, starting at the top of the head.
    art: &'static [Row],
    colours: Palette,
}
const BLADE_LOOKS: &[Blade] = &[Blade {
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
const GUN_LOOKS: &[Gun] = &[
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
    Gun {
        barrel: 4,
        double: true,
        colour: [255, 0, 20],
        tip: [255, 255, 255],
        tail: 5,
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
/// Bars and the header warn from here down.
pub const LOW_HEALTH: u16 = FULL_HEALTH * 3 / 10;

const WHITE: Rgb = [255, 255, 255];
const RED: Rgb = [255, 20, 50];
const SWEEP: Rgb = [175, 170, 255];
const JET: Rgb = [120, 255, 250];

/// Colour of the gun and its bolts.
pub fn gun_colour(id: u8) -> Rgb {
    GUN_LOOKS.get(usize::from(id)).map_or(WHITE, |l| l.colour)
}

/// Colour of the weapon in hand, for the header.
pub fn weapon_colour(c: &Character) -> Rgb {
    match c.hand {
        Hand::Gun => gun_colour(c.loadout.ranged),
        Hand::Sword => SWEEP,
    }
}

/// Contact with acid and plasma together takes at most this much per tick.
/// Every weapon takes more, even through plate.
pub const CONTACT_UNITS: u16 = 60;

const FLASH_TICKS: u8 = 3;
const IMPACT_TICKS: u8 = 6;
const PLATE_TICKS: u8 = 10;
const HIT_TICKS: u8 = 8;
const NUMBER_TICKS: u8 = 45;
const DEATH_TICKS: u8 = 40;

/// What a character looked like before the tick.
#[derive(Clone, Copy)]
struct Seen {
    character: Character,
    /// Ticks since the last shot, up to `FLASH_TICKS`.
    shot: u8,
    /// Row of the gun that fired it.
    gun: u8,
}

enum Kind {
    /// A bolt stopped here.
    Impact(Rgb),
    /// A chest plate stopped a bolt here, which flew left or right.
    Plate(i32),
    /// An attack took this many points from character `target`. Later hits
    /// push the number up by a line.
    Hit {
        target: usize,
        points: u16,
        line: i32,
    },
    Death {
        character: Character,
        player: bool,
    },
}

struct Effect {
    kind: Kind,
    at: (i32, i32),
    /// Where a bolt was right before.
    from: (i32, i32),
    age: u8,
}

/// Where a bolt stops, and where it was right before.
struct Stop {
    at: (i32, i32),
    from: (i32, i32),
    kind: Kind,
}

/// Short-lived pictures found by comparing the game before and after a tick.
/// Ages count ticks, so pausing freezes them and a replay repeats them.
#[derive(Default)]
pub struct Effects {
    seen: Vec<Seen>,
    /// Where each bolt slot would end this tick.
    stops: Vec<Option<Stop>>,
    active: Vec<Effect>,
}

impl Effects {
    /// Call right before `Game::step`.
    pub fn before(&mut self, game: &Game) {
        let shots: Vec<_> = self.seen.iter().map(|s| (s.shot, s.gun)).collect();
        self.seen.clear();
        self.seen
            .extend(game.characters().iter().enumerate().map(|(i, c)| {
                let (shot, gun) = shots.get(i).copied().unwrap_or((FLASH_TICKS, 0));
                Seen {
                    character: *c,
                    shot,
                    gun,
                }
            }));
        self.stops.clear();
        self.stops.extend(
            game.bolts()
                .iter()
                .map(|b| b.as_ref().and_then(|b| stop(game, b))),
        );
    }

    /// Call right after `Game::step`.
    pub fn after(&mut self, game: &Game) {
        for effect in &mut self.active {
            effect.age += 1;
        }
        self.active.retain(|e| {
            e.age
                < match e.kind {
                    Kind::Impact(_) => IMPACT_TICKS,
                    Kind::Plate(_) => PLATE_TICKS,
                    Kind::Hit { .. } => NUMBER_TICKS,
                    Kind::Death { .. } => DEATH_TICKS,
                }
        });
        for (stop, bolt) in self.stops.iter_mut().zip(game.bolts()) {
            if bolt.is_some() {
                *stop = None;
            }
        }
        for (seen, c) in self.seen.iter().zip(game.characters()) {
            if c.gun_cooldown > seen.character.gun_cooldown {
                self.stops.push(point_blank(game, c));
            }
        }
        for Stop { at, from, kind } in self.stops.drain(..).flatten() {
            self.active.push(Effect {
                kind,
                at,
                from,
                age: 0,
            });
        }
        for (i, (seen, c)) in self.seen.iter_mut().zip(game.characters()).enumerate() {
            let old = &seen.character;
            if c.gun_cooldown > old.gun_cooldown {
                (seen.shot, seen.gun) = (0, fired(c));
            } else {
                seen.shot = (seen.shot + 1).min(FLASH_TICKS);
            }
            let at = cell(c.position);
            let lost = old.health.saturating_sub(c.health);
            if lost > CONTACT_UNITS {
                for effect in &mut self.active {
                    if let Kind::Hit { target, line, .. } = &mut effect.kind
                        && *target == i
                    {
                        *line += 1;
                    }
                }
                self.active.push(Effect {
                    kind: Kind::Hit {
                        target: i,
                        points: lost.div_ceil(60),
                        line: 0,
                    },
                    at,
                    from: at,
                    age: 0,
                });
            }
            if old.health != 0 && c.health == 0 {
                self.active.push(Effect {
                    kind: Kind::Death {
                        character: *c,
                        player: i == 0,
                    },
                    at,
                    from: at,
                    age: 0,
                });
            }
        }
    }
}

/// Row of the gun that a character fired in this tick. The second shot is known
/// by its longer pause.
fn fired(c: &Character) -> u8 {
    let row = |id: u8| GUNS.get(usize::from(id));
    match row(c.loadout.ranged).and_then(|g| g.second) {
        Some(id) if row(id).is_some_and(|g| g.interval == c.gun_cooldown) => id,
        _ => c.loadout.ranged,
    }
}

/// A shot that starts and stops within one tick never shows as a bolt. Follow
/// the aim instead. The shot has already lifted what it hit, so this can be a
/// cell or two behind the true spot. One picture stands for a whole fan.
fn point_blank(game: &Game, c: &Character) -> Option<Stop> {
    let row = fired(c);
    let gun = GUNS.get(usize::from(row))?;
    let owner = game.characters().iter().position(|o| std::ptr::eq(o, c))? as u8;
    let fired_at = game.world().tick().checked_sub(1)?;
    let left = game.bolts().iter().flatten();
    let left = left.filter(|b| (b.owner, b.fired_at) == (owner, fired_at));
    if left.count() >= usize::from(gun.pellets) {
        return None;
    }
    let (dx, dy) = direction(c.aim())?;
    let part = |d: f32| (d * gun.speed as f32) as i32;
    stop(
        game,
        &Bolt {
            owner,
            gun: row,
            position: c.shoulder(),
            velocity: (part(dx), part(dy)),
            remaining: i32::from(gun.range) * CELL,
            fired_at,
            hits: 0,
        },
    )
}

/// Does this character's chest plate stop a bolt that flies `way`?
pub fn plated(c: &Character, way: i32) -> bool {
    let front = way == 0 || (way < 0) == c.facing_right;
    let armour = ARMOUR.get(usize::from(c.loadout.armour));
    front && armour.is_some_and(|a| a.stops_front)
}

/// Does a bolt of `owner` fly through this character? Through its own shooter,
/// and guards do not hit each other.
pub fn passes(game: &Game, owner: usize, id: usize) -> bool {
    let guard = |id| game.guards().iter().any(|g| usize::from(g.character) == id);
    id == owner || guard(owner) && guard(id)
}

/// Where sparks fly from a chest plate that stopped a bolt flying `way`: back
/// at the shooter, or to the front if it came straight from above or below.
pub fn off_plate(c: &Character, way: i32) -> i32 {
    match way.signum() {
        0 if c.facing_right => 1,
        0 => -1,
        way => -way,
    }
}

/// A chest plate that stopped the shot which `shooter` fired in this tick and
/// that never showed as a bolt: the cell before it, and where sparks fly.
pub fn plate_at_muzzle(game: &Game, shooter: &Character) -> Option<((i32, i32), i32)> {
    let Stop { at, from, kind } = point_blank(game, shooter)?;
    let Kind::Plate(way) = kind else {
        return None;
    };
    let c = game.characters().iter().find(|c| in_body(c, at))?;
    Some((from, off_plate(c, way)))
}

pub fn in_body(c: &Character, (x, y): (i32, i32)) -> bool {
    let (left, top) = cell(c.position);
    (left..left + WIDTH).contains(&x) && (top..top + c.height()).contains(&y)
}

/// The first cell of terrain that would stop the bolt on its next stretch, also
/// inside the shooter's own body, or else the end of the stretch. On a target
/// the hit itself is shown, and rings would cover it. A chest plate stops it
/// without a hit. A bolt at the end of its range or leaving the world just
/// fades.
fn stop(game: &Game, bolt: &Bolt) -> Option<Stop> {
    let colour = GUN_LOOKS.get(usize::from(bolt.gun))?.colour;
    let world = game.world();
    let speed = GUNS.get(usize::from(bolt.gun))?.speed;
    if bolt.remaining <= speed {
        return None;
    }
    let steps = 2 * speed / CELL;
    let mut at = cell(bolt.position);
    let mut from = at;
    for i in 0..=steps {
        let before = at;
        let along = |from: i32, v: i32| from + v * i / steps;
        at = cell((
            along(bolt.position.0, bolt.velocity.0),
            along(bolt.position.1, bolt.velocity.1),
        ));
        if at != before {
            from = before;
        }
        let (x, y) = (u32::try_from(at.0).ok()?, u32::try_from(at.1).ok()?);
        use sim::Material::{Empty, Plasma, Steam};
        let blocked = !matches!(world.get(x, y)?.material, Empty | Plasma | Steam);
        let body =
            game.characters().iter().enumerate().find(|(i, c)| {
                !passes(game, bolt.owner.into(), *i) && c.health != 0 && in_body(c, at)
            });
        if blocked {
            break;
        }
        if let Some((_, c)) = body {
            let kind = Kind::Plate(bolt.velocity.0.signum());
            return plated(c, bolt.velocity.0).then_some(Stop { at, from, kind });
        }
    }
    Some(Stop {
        at,
        from,
        kind: Kind::Impact(colour),
    })
}

/// Can a flash at `from` be seen at `to`? It shows on what it lights, but not
/// on the other side of a wall.
fn lights(world: &World, from: (i32, i32), to: (i32, i32)) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = 2 * dx.abs().max(dy.abs()).max(1);
    let mut wall = false;
    (1..=steps).all(|i| {
        let along = |from: i32, d: i32| (2 * (from * steps + d * i) + steps).div_euclid(2 * steps);
        let (x, y) = (along(from.0, dx), along(from.1, dy));
        let solid = world
            .get(x as u32, y as u32)
            .is_some_and(|c| matches!(c.material, Material::Alloy | Material::Regolith));
        wall |= solid;
        solid || !wall
    })
}

/// Draw everything that is not a settled cell over the world-sized row-major
/// RGBA8 buffer produced by `frame::rgba`. Anything outside the world is
/// clipped.
pub fn draw(game: &Game, effects: &Effects, pixels: &mut [u8]) {
    let world = game.world();
    let mut image = Image {
        pixels: pixels.as_chunks_mut().0,
        width: world.width() as i32,
        view: None,
    };
    for flying in game.flying().iter().flatten() {
        draw_flying(&mut image, flying);
    }
    draw_attacks(&mut image, game, |_| true);
    for effect in &effects.active {
        if let Kind::Death { character, player } = &effect.kind {
            draw_death(&mut image, character, *player, effect.age);
        }
    }
    draw_characters(&mut image, game.characters(), world.tick());
    for c in game.characters() {
        draw_blade(&mut image, c);
    }
    draw_front(&mut image, game, effects, None, None);
}

/// What the new look shows over the world and the figures of `runner`: the
/// reach of attacks, bolts, hits, the aim, bars and numbers. The buffer is as
/// large as the world and has straight alpha, 0 where there is no mark. With
/// `sight`, what belongs to a hidden character is left out, and bolts and impacts
/// show only in places in view.
pub fn draw_marks(
    game: &Game,
    effects: &Effects,
    runner: &Runner,
    sight: Option<&Sight>,
    pixels: &mut [u8],
) {
    let sight = sight.filter(|s| s.mode() != Mode::Off);
    pixels.fill(0);
    let world = game.world();
    let mut image = Image {
        pixels: pixels.as_chunks_mut().0,
        width: world.width() as i32,
        view: None,
    };
    let shown = |i: usize| !hidden(sight, i);
    let swinging = |c: &Character| c.swing.action != Action::Idle;
    if game.characters().iter().any(swinging) {
        draw_attacks(&mut image, game, shown);
        // Figures stand in front of these.
        let everyone = game.characters().iter().enumerate();
        for (i, c) in everyone.filter(|(i, _)| shown(*i)) {
            runner.cover(i, c, |x, y| {
                if let Some(pixel) = image.pixel(x, y) {
                    *pixel = [0; 4];
                }
            });
        }
    }
    draw_front(&mut image, game, effects, Some(runner), sight);
    // The helpers blend as if on black, so colours are dimmed by their alpha.
    for [r, g, b, a] in image.pixels {
        if (1..255).contains(a) {
            for channel in [r, g, b] {
                *channel = (u16::from(*channel) * 255 / u16::from(*a)).min(255) as u8;
            }
        }
    }
}

/// Where attacks reach. Figures cover this.
fn draw_attacks(image: &mut Image, game: &Game, shown: impl Fn(usize) -> bool) {
    let everyone = game.characters().iter().enumerate();
    for (_, c) in everyone.filter(|(i, _)| shown(*i)) {
        draw_sweep(image, c);
        draw_kick(image, c);
    }
}

/// Does the player not know of this character?
fn hidden(sight: Option<&Sight>, i: usize) -> bool {
    let mark = sight.and_then(|s| s.marks().get(i));
    mark.is_some_and(|m| m.know == Know::Hidden)
}

/// Marks that cover the figures. Without a `runner` the figures are plain.
fn draw_front<'a>(
    image: &mut Image<'a>,
    game: &Game,
    effects: &Effects,
    runner: Option<&Runner>,
    sight: Option<&'a Sight>,
) {
    let characters = game.characters();
    for (i, (seen, c)) in effects.seen.iter().zip(characters).enumerate() {
        let shoots = seen.shot < FLASH_TICKS && c.health != 0 && c.hand == Hand::Gun;
        if shoots && !hidden(sight, i) {
            let muzzle = match runner {
                Some(runner) => runner.muzzle(i, c),
                None => Some(plain_muzzle(c)),
            };
            if let Some(muzzle) = muzzle {
                draw_flash(image, muzzle, seen.gun, seen.shot);
            }
        }
    }
    // These belong to a place and not to somebody.
    image.view = sight.map(Sight::view);
    for bolt in game.bolts().iter().flatten() {
        // The gun covers the way of the first tick.
        let new = bolt.fired_at + 1 == game.world().tick();
        draw_bolt(image, bolt, if new { 0 } else { i32::MAX });
    }
    for effect in &effects.active {
        image.view = None;
        match effect.kind {
            Kind::Impact(colour) => {
                image.view = sight.map(Sight::view);
                let lit = |to| lights(game.world(), effect.from, to);
                draw_burst(image, effect.at, effect.age, colour, lit);
            }
            Kind::Plate(way) => {
                image.view = sight.map(Sight::view);
                draw_plate(image, effect.at, way, effect.age);
            }
            Kind::Hit { target, .. } if effect.age < HIT_TICKS && !hidden(sight, target) => {
                // Follow the target, since most attacks push it.
                let (x, y) = characters
                    .get(target)
                    .filter(|c| c.health != 0)
                    .map_or(effect.at, |c| cell(c.position));
                let height = characters.get(target).map_or(HEIGHT, Character::height);
                draw_hit(image, (x, y), height, effect.age);
            }
            _ => {}
        }
    }
    image.view = None;
    if let Some(player) = characters.first() {
        draw_aim(image, player);
    }
    let everyone = characters.iter().enumerate().rev();
    for (i, c) in everyone.filter(|(i, _)| !hidden(sight, *i)) {
        draw_bars(image, c, i == 0, game.world().tick());
    }
    for effect in &effects.active {
        if let Kind::Hit {
            target,
            points,
            line,
        } = effect.kind
            && !hidden(sight, target)
        {
            let (x, y) = characters
                .get(target)
                .filter(|c| c.health != 0)
                .map_or(effect.at, |c| cell(c.position));
            let top = y - 11 - 6 * line - i32::from(effect.age / 12);
            draw_number(image, (x + WIDTH / 2, top), points);
        }
    }
}

/// The blade measures from the shoulder, and so does this. Visits the cells of the arc with their distance and their angle from
/// the aim in degrees, negative on the side where the sweep starts.
fn arc_cells(c: &Character, mut visit: impl FnMut(i32, i32, f32, f32)) {
    let Some(blade) = BLADES.get(usize::from(c.loadout.melee)) else {
        return;
    };
    // The middle line lies between two columns, the shoulder within a row.
    let (ox, oy) = cell(c.shoulder());
    let Some((ax, ay)) = direction((c.swing.aim.0.into(), c.swing.aim.1.into())) else {
        return;
    };
    let side = swing_side(c);
    let reach = i32::from(blade.reach);
    for y in -reach..=reach {
        for x in -reach..reach {
            let (dx, dy) = (x as f32 + 0.5, y as f32);
            let distance = dx.hypot(dy);
            let angle = side * (ax * dy - ay * dx).atan2(ax * dx + ay * dy).to_degrees();
            if distance <= reach as f32 && angle.abs() <= f32::from(blade.arc_degrees) / 2.0 {
                visit(ox + x, oy + y, distance, angle);
            }
        }
    }
}

/// 1 when the sweep turns clockwise, -1 for its mirror image.
fn swing_side(c: &Character) -> f32 {
    match c.swing.aim.0.signum() {
        0 if c.facing_right => 1.0,
        0 => -1.0,
        x => f32::from(x),
    }
}

/// Ticks into the active part. Negative during the wind-up.
fn active_age(c: &Character, strike: &Strike) -> i32 {
    i32::from(c.swing.age) - i32::from(strike.windup)
}

fn blade_of(c: &Character) -> Option<&'static game::items::Blade> {
    (c.swing.action == Action::Blade && c.health != 0)
        .then(|| BLADES.get(usize::from(c.loadout.melee)))?
}

/// Ticks that the outline of an attack stays after its last active tick.
const LINGER: i32 = 4;

/// Where the blade points, in degrees from the aim.
fn blade_angle(blade: &game::items::Blade, age: i32) -> f32 {
    let part = (age + 1) as f32 / f32::from(blade.strike.active);
    (part.clamp(0.0, 1.0) - 0.5) * f32::from(blade.arc_degrees)
}

/// The whole arc hits during every active tick. Its outer edge shows how far.
fn draw_sweep(image: &mut Image, c: &Character) {
    let Some(blade) = blade_of(c) else { return };
    let age = active_age(c, &blade.strike);
    let late = age - i32::from(blade.strike.active) + 1;
    if age < 0 || late > LINGER {
        return;
    }
    let at = blade_angle(blade, age);
    let fade = 1.0 - late.max(0) as f32 / (LINGER + 1) as f32;
    arc_cells(c, |x, y, distance, angle| {
        if distance > f32::from(blade.reach) - 1.3 {
            image.mix(x, y, SWEEP, fade);
        } else if angle <= at {
            let behind = 1.0 - (at - angle) / f32::from(blade.arc_degrees);
            image.mix(x, y, SWEEP, 0.5 * behind * fade);
        }
    });
}

/// Held where the sweep ended until the recovery is over.
fn draw_blade(image: &mut Image, c: &Character) {
    let Some(blade) = blade_of(c) else { return };
    let Some(look) = BLADE_LOOKS.get(usize::from(c.loadout.melee)) else {
        return;
    };
    let age = active_age(c, &blade.strike);
    let Some((ax, ay)) = direction((c.swing.aim.0.into(), c.swing.aim.1.into())) else {
        return;
    };
    let (sin, cos) = (swing_side(c) * blade_angle(blade, age).to_radians()).sin_cos();
    let (dx, dy) = (ax * cos - ay * sin, ax * sin + ay * cos);
    let (x, y) = cell(c.shoulder());
    let (ox, oy) = (x as f32, y as f32 + 0.5);
    let edge = look.colours[0].1;
    let across = if dx.abs() > dy.abs() { (0, 1) } else { (1, 0) };
    // Half steps leave no gaps on diagonals.
    let line: Vec<_> = (8..2 * i32::from(blade.reach))
        .map(|i| i as f32 / 2.0)
        .map(|r| ((ox + dx * r).floor() as i32, (oy + dy * r).floor() as i32))
        .collect();
    for &(x, y) in &line {
        image.put(x - across.0, y - across.1, edge);
        image.put(x + across.0, y + across.1, edge);
    }
    for (x, y) in line {
        image.put(x, y, WHITE);
    }
}

/// How far from the shoulder the aim marker sits, just outside the blade.
const MARKER: std::ops::Range<i32> = 16..19;

/// A short stroke towards the aim. The next blade swing and shot go through
/// it. The next kick goes to its side.
fn draw_aim(image: &mut Image, c: &Character) {
    if c.health == 0 {
        return;
    }
    let Some((dx, dy)) = direction(c.aim()) else {
        return;
    };
    let (ox, oy) = cell(c.shoulder());
    // Work to the right and mirror, so both sides look the same.
    let right = dx > 0.0 || dx == 0.0 && c.facing_right;
    let at = |r: i32| {
        let x = (dx.abs() * r as f32).floor() as i32;
        let y = (dy * r as f32 + 0.5).floor() as i32;
        (if right { ox + x } else { ox - 1 - x }, oy + y)
    };
    for (x, y) in MARKER.map(at) {
        for (i, j) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            image.darken(x + i, y + j);
        }
    }
    for (x, y) in MARKER.map(at) {
        image.put(x, y, WHITE);
    }
}

/// Shade the box that the kick hits and mark its far side.
fn draw_kick(image: &mut Image, c: &Character) {
    if c.swing.action != Action::Kick || c.health == 0 {
        return;
    }
    let age = active_age(c, &KICK.strike);
    let late = age - i32::from(KICK.strike.active) + 1;
    if age < 0 || late > LINGER {
        return;
    }
    let fade = 1.0 - late.max(0) as f32 / (LINGER + 1) as f32;
    let (left, top) = cell(c.position);
    let (width, height) = (
        i32::from(KICK.width),
        i32::from(KICK.height).min(c.height()),
    );
    let column = |n: i32| {
        if c.swing.aim.0 < 0 {
            left - 1 - n
        } else {
            left + WIDTH + n
        }
    };
    let foot = top + c.height() - 1;
    for row in 0..height {
        for n in 0..width {
            let strength = if n == width - 1 {
                1.0
            } else {
                0.4 * (n + 1) as f32 / width as f32
            };
            image.mix(column(n), foot - row, [255, 215, 120], strength * fade);
        }
    }
    if c.swing.wall_kicked {
        // Push-off dashes in front of the body.
        for n in 0..i32::from(KICK.wall_distance) {
            for row in [2, 5, 8].map(|row| row * c.height() / HEIGHT) {
                image.put(column(n), foot - row, WHITE);
            }
        }
    }
}

/// The end of a plain gun and the way it points, in cells.
fn plain_muzzle(c: &Character) -> Muzzle {
    let grip = Grip::new((WIDTH, c.height()), c);
    let look = GUN_LOOKS.get(usize::from(c.loadout.ranged));
    let out = look.map_or(0, |look| barrel(look, c.height()) + 1);
    let (x, y) = grip.at(out as f32, 0.0);
    let (left, top) = cell(c.position);
    let side = if grip.right { 1.0 } else { -1.0 };
    let middle = |v: i32| v as f32 + 0.5;
    (
        (middle(left + x), middle(top + y)),
        (side * grip.along.0, grip.along.1),
    )
}

/// Length of a plain gun on a body of this height, in cells.
fn barrel(look: &Gun, height: i32) -> i32 {
    (look.barrel * height + GRID.1 / 2) / GRID.1
}

/// A flash in front of the barrel: narrow for one bolt, wide for a fan.
fn draw_flash(image: &mut Image, ((x, y), (dx, dy)): Muzzle, gun: u8, age: u8) {
    let Some(look) = GUN_LOOKS.get(usize::from(gun)) else {
        return;
    };
    // Work to the right and mirror, so both sides look the same.
    let left = dx < 0.0;
    let x = if left { -x } else { x };
    let across = if dx.abs() > dy.abs() { (0, 1) } else { (1, 0) };
    let at = |i: i32, j: i32| {
        let (x, y) = (x + dx.abs() * i as f32, y + dy * i as f32);
        let (x, y) = (
            x.floor() as i32 + across.0 * j,
            y.floor() as i32 + across.1 * j,
        );
        (if left { -1 - x } else { x }, y)
    };
    let length = if look.double { 6 } else { 4 } - i32::from(age);
    for i in 0..length {
        let wide = if look.double {
            i / 2 + 1
        } else {
            i32::from(i == 1)
        };
        for j in -wide..=wide {
            let (x, y) = at(i, j);
            let colour = if i < 2 && age == 0 { WHITE } else { look.tip };
            image.put(x, y, colour);
        }
    }
}

/// A solid spark that opens into a ring.
fn draw_burst(
    image: &mut Image,
    (cx, cy): (i32, i32),
    age: u8,
    colour: Rgb,
    lit: impl Fn((i32, i32)) -> bool,
) {
    let radius = 2 + i32::from(age) / 2;
    for y in -radius..=radius {
        for x in -radius..=radius {
            let d2 = x * x + y * y;
            let inside = d2 <= radius * radius + 1 && lit((cx + x, cy + y));
            if inside && age < 2 {
                image.put(cx + x, cy + y, WHITE);
            } else if inside && d2 > (radius - 1) * (radius - 1) + 1 {
                image.put(cx + x, cy + y, colour);
            }
        }
    }
}

/// Sparks that bounce back off a plate. No red and no number: it did nothing.
fn draw_plate(image: &mut Image, (cx, cy): (i32, i32), way: i32, age: u8) {
    const YELLOW: Rgb = [255, 235, 120];
    let age = i32::from(age);
    if age < 3 {
        // The plate rings from top to bottom.
        for y in -3..=3 {
            image.put(cx, cy + y, WHITE);
        }
    }
    for (up, long) in [(-2, 3), (-1, 4), (0, 5), (1, 4), (2, 3)] {
        for i in age / 2..(age / 2 + 3).min(2 + long) {
            let colour = if age < 3 { WHITE } else { YELLOW };
            image.put(cx - way * (1 + i), cy + up * (2 + i) / 2, colour);
        }
    }
}

/// A white spark on the chest, then rays that fly off around the body, so the
/// body itself stays visible.
fn draw_hit(image: &mut Image, (left, top): (i32, i32), height: i32, age: u8) {
    if age < 2 {
        draw_burst(
            image,
            (left + WIDTH / 2, top + height / 2),
            0,
            WHITE,
            |_| true,
        );
    }
    let out = 1 + i32::from(age) / 2;
    for i in out..out + 3 {
        for x in [left - 1 - i, left + WIDTH + i] {
            image.put(x, top - i / 2, WHITE);
            image.put(x, top + height / 2, RED);
            image.put(x, top + height - 1 + i / 2, WHITE);
        }
    }
}

/// The figure bursts apart, falls and thins out.
fn draw_death(image: &mut Image, c: &Character, player: bool, age: u8) {
    let mut figure = Figure::new((WIDTH, c.height()));
    for layer in LAYERS {
        figure.layer(layer, c, player, 0);
    }
    let (left, top) = cell(c.position);
    let t = f32::from(age);
    for y in 0..c.height() {
        for x in 0..WIDTH {
            let Some(colour) = figure.get(x, y) else {
                continue;
            };
            let noise = ((y * WIDTH + x) as u32).wrapping_mul(0x9e37_79b9) >> 24;
            if noise * u32::from(DEATH_TICKS) < u32::from(age.saturating_sub(12)) * 330 {
                continue;
            }
            let spread = 0.12 + noise as f32 / 1500.0;
            let dx = (x as f32 - 2.5) * spread * t;
            let dy = (y as f32 - 8.0) * spread * t * 0.7 + 0.012 * t * t;
            let colour = if age < 4 { WHITE } else { colour };
            image.put(left + x + dx as i32, top + y + dy as i32, colour);
        }
    }
}

/// Health once damaged, and for the player the battery once used. Bars blink
/// at low health and with an empty battery.
fn draw_bars(image: &mut Image, c: &Character, player: bool, tick: u64) {
    if c.health == 0 {
        return;
    }
    let (left, top) = cell(c.position);
    let blink = (tick / 8).is_multiple_of(2);
    // Stay in view when the head touches the top of the world.
    let row = (top - 5).max(1);
    if c.health < FULL_HEALTH {
        let low = c.health <= LOW_HEALTH;
        let colour = match c.health {
            _ if low && blink => WHITE,
            _ if low => RED,
            h if h <= FULL_HEALTH * 6 / 10 => [255, 200, 40],
            _ => [90, 255, 110],
        };
        draw_bar(image, (left, row), c.health, FULL_HEALTH, colour);
    }
    let capacity = OUTFITS
        .get(usize::from(c.loadout.outfit))
        .map_or(0, |o| o.capacity);
    if player && c.energy < capacity {
        let empty = battery_empty(c);
        draw_bar(image, (left, row + 2), c.energy, capacity, JET);
        if empty && blink {
            for x in -2..WIDTH + 2 {
                image.put(left + x, row + 2, RED);
            }
        }
    }
}

/// Fewer than four jet ticks left. In the air with the jump key held, the
/// charge stays near zero because each new tick of charge is burnt at once.
pub fn battery_empty(c: &Character) -> bool {
    c.energy < 8
}

fn draw_bar(image: &mut Image, (left, y): (i32, i32), value: u16, full: u16, colour: Rgb) {
    let width = WIDTH + 4;
    let filled = (i32::from(value) * width).div_euclid(i32::from(full).max(1));
    for y in y - 1..=y + 1 {
        for x in -3..=width - 2 {
            image.put(left + x, y, [18, 20, 24]);
        }
    }
    for x in 0..width {
        let on = x < filled.max(i32::from(value > 0));
        image.put(left - 2 + x, y, if on { colour } else { [70, 70, 80] });
    }
}

const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// Points on a dark plate, centred on `x`.
fn draw_number(image: &mut Image, (x, top): (i32, i32), points: u16) {
    let digits: Vec<_> = points.to_string().bytes().map(|b| b - b'0').collect();
    let width = 4 * digits.len() as i32 - 1;
    let left = x - width / 2;
    for y in -1..=5 {
        for x in -1..=width {
            image.put(left + x, top + y, [18, 20, 24]);
        }
    }
    for (i, digit) in digits.into_iter().enumerate() {
        for (y, row) in DIGITS[usize::from(digit)].into_iter().enumerate() {
            for x in (0..3).filter(|x| row & (4 >> x) != 0) {
                image.put(left + 4 * i as i32 + x, top + y as i32, [255, 240, 120]);
            }
        }
    }
}

fn draw_characters(image: &mut Image, characters: &[Character], tick: u64) {
    // The player comes first in the list and is drawn on top.
    for (i, character) in characters.iter().enumerate().rev() {
        if character.health != 0 {
            let mut figure = Figure::new((WIDTH, character.height()));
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
pub fn hurt(c: &Character) -> bool {
    c.health < FULL_HEALTH && c.ticks_since_damage < HURT_TICKS
}

/// A place and a direction of length 1, in cells of the world.
type Muzzle = ((f32, f32), (f32, f32));

struct Image<'a> {
    pixels: &'a mut [[u8; 4]],
    width: i32,
    /// What the player sees of each cell. Only what is in view is drawn.
    view: Option<&'a [u8]>,
}

/// The view from which a mark shows, about half way from none to clear.
pub const IN_VIEW: u8 = 83;

impl Image<'_> {
    fn pixel(&mut self, x: i32, y: i32) -> Option<&mut [u8; 4]> {
        if !(0..self.width).contains(&x) || y < 0 {
            return None;
        }
        let i = y as usize * self.width as usize + x as usize;
        if let Some(view) = self.view
            && view.get(i).is_none_or(|v| *v < IN_VIEW)
        {
            return None;
        }
        self.pixels.get_mut(i)
    }

    /// Separates bright art from any material behind it.
    fn darken(&mut self, x: i32, y: i32) {
        if let Some([r, g, b, a]) = self.pixel(x, y) {
            for channel in [r, g, b] {
                *channel /= 3;
            }
            *a = 255 - (255 - *a) / 3;
        }
    }

    /// Move the pixel towards `colour`. Strength 1 replaces it.
    fn mix(&mut self, x: i32, y: i32, colour: Rgb, strength: f32) {
        if let Some(pixel) = self.pixel(x, y) {
            for (old, new) in pixel.iter_mut().zip(colour) {
                *old = (f32::from(*old) + (f32::from(new) - f32::from(*old)) * strength) as u8;
            }
            let clear = f32::from(255 - pixel[3]) * (1.0 - strength);
            pixel[3] = 255 - clear as u8;
        }
    }

    fn put(&mut self, x: i32, y: i32, [r, g, b]: Rgb) {
        if let Some(pixel) = self.pixel(x, y) {
            *pixel = [r, g, b, 255];
        }
    }
}

fn draw_flying(image: &mut Image, flying: &Flying) {
    let colour = FLYING[flying.cell.material as usize];
    let ((px, py), (vx, vy)) = (flying.position, flying.velocity);
    // Fast cells leave a short trail that shows where they come from.
    if !flying.stopped && (vx as f32).hypot(vy as f32) >= CELL as f32 {
        let (x, y) = cell((px - vx, py - vy));
        image.mix(x, y, colour, 0.5);
    }
    let (x, y) = cell((px, py));
    image.put(x, y, colour);
}

/// A bright tip and a tail that points back along the path, with dark sides.
/// The tail has at most `longest` cells.
fn draw_bolt(image: &mut Image, bolt: &Bolt, longest: i32) {
    let Some(look) = GUN_LOOKS.get(usize::from(bolt.gun)) else {
        return;
    };
    let (dx, dy) = direction(bolt.velocity).unwrap_or_default();
    let at = |i: i32| {
        let back = |from: i32, d: f32| from - (d * (i * CELL) as f32) as i32;
        cell((back(bolt.position.0, dx), back(bolt.position.1, dy)))
    };
    let side = if dx.abs() > dy.abs() { (0, 1) } else { (1, 0) };
    let tail = look.tail.min(longest);
    for (x, y) in (0..=tail).map(at) {
        image.darken(x - side.0, y - side.1);
        image.darken(x + side.0, y + side.1);
    }
    for i in (0..=tail).rev() {
        let (x, y) = at(i);
        image.put(x, y, if i == 0 { look.tip } else { look.colour });
    }
}

fn direction((x, y): Vector) -> Option<(f32, f32)> {
    let length = (x as f32).hypot(y as f32);
    (length > 0.0).then_some((x as f32 / length, y as f32 / length))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer {
    Body,
    Outfit,
    Armour,
    /// On the back while the gun is in hand.
    Sheath,
    Hand,
}
/// From back to front.
const LAYERS: [Layer; 5] = [
    Layer::Sheath,
    Layer::Body,
    Layer::Outfit,
    Layer::Armour,
    Layer::Hand,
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
                self.kicking_leg(c, body);
            }
            Layer::Outfit => {
                let Some(look) = OUTFIT_LOOKS.get(usize::from(c.loadout.outfit)) else {
                    return;
                };
                self.art(right, LEGS - 4, &look.art, look.colours);
                self.art(right, LEGS, legs(c, self.size.0), look.colours);
                self.kicking_leg(c, look.colours);
                if c.movement.jet {
                    let rows = look.flame.len() - (tick / 3 % 2) as usize;
                    self.art(right, LEGS - 1, &look.flame[..rows], look.colours);
                }
            }
            Layer::Armour => {
                if let Some(look) = ARMOUR_LOOKS.get(usize::from(c.loadout.armour)) {
                    self.art(right, 0, look.art, look.colours);
                }
            }
            Layer::Sheath => {
                if c.hand == Hand::Gun
                    && let Some(look) = BLADE_LOOKS.get(usize::from(c.loadout.melee))
                {
                    self.art(right, 0, look.art, look.colours);
                }
            }
            Layer::Hand => match c.hand {
                Hand::Gun => {
                    if let Some(look) = GUN_LOOKS.get(usize::from(c.loadout.ranged)) {
                        self.gun(look, c, body);
                    }
                }
                // `draw_blade` shows a swing.
                Hand::Sword => {
                    if c.swing.action != Action::Blade
                        && let Some(look) = BLADE_LOOKS.get(usize::from(c.loadout.melee))
                    {
                        self.sword(look, c);
                    }
                }
            },
        }
    }

    /// A stretched leg with a boot at its end. It draws only the parts whose
    /// letters are in the palette, like the art.
    fn kicking_leg(&mut self, c: &Character, colours: Palette) {
        if c.swing.action != Action::Kick {
            return;
        }
        let (w, h) = self.size;
        let age = active_age(c, &KICK.strike);
        let full = w;
        let length = if age < 0 {
            1
        } else {
            let late = age - i32::from(KICK.strike.active) + 1;
            (full - late.max(0) / 2).max(1)
        };
        let find = |letter| colours.iter().find(|c| c.0 == letter).map(|c| c.1);
        let hip = h * LEGS / GRID.1;
        let start = w / 2;
        for i in start..w + length {
            let boot = i >= w + length - 2;
            let Some(colour) = find(if boot { b'b' } else { b'l' }) else {
                continue;
            };
            let x = if c.swing.aim.0 < 0 { w - 1 - i } else { i };
            for y in if boot { hip - 2..=hip } else { hip - 1..=hip } {
                self.put(x, y, colour);
            }
        }
    }

    /// A hand at chest height and a barrel along the aim. Without an aim the
    /// gun is lowered.
    fn gun(&mut self, look: &Gun, c: &Character, body: Palette) {
        let h = self.size.1;
        let grip = Grip::new(self.size, c);
        let skin = body
            .iter()
            .find(|c| c.0 == b's')
            .map_or(look.colour, |c| c.1);
        let barrel = barrel(look, h);
        for i in 0..=barrel {
            let colour = match i {
                0 => skin,
                _ if i == barrel => look.tip,
                _ => look.colour,
            };
            let (x, y) = grip.at(i as f32, 0.0);
            self.put(x, y, colour);
            if look.double && i > 0 {
                let (x, y) = grip.at(i as f32, 1.0);
                self.put(x, y, colour);
            }
        }
    }

    /// Held up in front, ready to strike.
    fn sword(&mut self, look: &Blade, c: &Character) {
        let mut grip = Grip::new(self.size, c);
        grip.along = (0.6, -0.8);
        // A kick keeps its side while the aim may cross over.
        grip.right = c.facing_right;
        let edge = look.colours[0].1;
        for i in 0..=10 * self.size.1 / GRID.1 {
            for (across, colour) in [(0.0, WHITE), (1.0, edge)] {
                let (x, y) = grip.at(i as f32, across);
                self.put(x, y, colour);
            }
        }
    }

    /// Darken the world beside and above the figure so it stands out from
    /// every material. The ground below the feet keeps its colour. When hurt,
    /// the rim turns red. The figure keeps its colours, so it still shows
    /// which way it faces.
    fn draw(&self, image: &mut Image, (left, top): (i32, i32), hurt: bool) {
        let span = |size: i32| (size - SIDE) / 2..(size + SIDE) / 2;
        for y in span(self.size.1) {
            for x in span(self.size.0) {
                if let Some(colour) = self.get(x, y) {
                    image.put(left + x, top + y, colour);
                } else if [(x - 1, y), (x + 1, y), (x, y + 1)]
                    .iter()
                    .any(|&(x, y)| self.get(x, y).is_some())
                {
                    if hurt {
                        image.put(left + x, top + y, RED);
                    } else {
                        image.darken(left + x, top + y);
                    }
                }
            }
        }
    }
}

/// Where the hand is and where the gun points, inside the body box.
struct Grip {
    size: (i32, i32),
    start: (f32, f32),
    /// Worked out to the right and mirrored, so both sides look the same.
    along: (f32, f32),
    right: bool,
}

impl Grip {
    fn new(size: (i32, i32), c: &Character) -> Self {
        let ahead = if c.facing_right { 1 } else { -1 };
        // Without an aim the weapon hangs a little.
        let aim = if c.input.aim == (0, 0) {
            (ahead, 1)
        } else {
            c.aim()
        };
        let (dx, dy) = direction(aim).unwrap_or_default();
        Self {
            size,
            start: (
                size.0 as f32 * 5.0 / GRID.0 as f32,
                // The middle of the third row, like `Character::shoulder`.
                2.5 * size.1 as f32 / c.height() as f32,
            ),
            along: (dx.abs(), dy),
            right: if aim.0 == 0 {
                c.facing_right
            } else {
                aim.0 > 0
            },
        }
    }

    /// The cell `out` along the barrel and `across` below or in front of it.
    fn at(&self, out: f32, across: f32) -> (i32, i32) {
        let (dx, dy) = self.along;
        let (sx, sy) = if dx > dy.abs() {
            (0.0, across)
        } else {
            (across, 0.0)
        };
        let x = (self.start.0 + dx * out + sx).floor() as i32;
        let y = (self.start.1 + dy * out + sy).floor() as i32;
        (if self.right { x } else { self.size.0 - 1 - x }, y)
    }
}

/// Strides follow the distance covered, so feet do not slide.
fn legs(c: &Character, width: i32) -> &'static Legs {
    let (vx, vy) = c.velocity;
    if c.swing.action == Action::Kick {
        &KICKING
    } else if c.movement.jet {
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
    use game::{Game, Loadout, items::ARMOUR};
    use sim::{Cell, Material, World};

    const SIZES: [(i32, i32); 2] = [(WIDTH, HEIGHT), (8, 16)];
    const STRIDE: i32 = CELL * WIDTH * 5 / 6;

    fn standing() -> Character {
        let mut c = Character::new((20 * CELL, 20 * CELL), Loadout::default());
        c.movement.grounded = true;
        c.input.aim = (30, 0);
        c
    }

    fn swing(action: Action, age: u8, aim: (i16, i16)) -> game::Swing {
        game::Swing {
            action,
            age,
            aim,
            ..Default::default()
        }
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
        for (name, age) in [("kick back", 0), ("kick", 3)] {
            add(name, &|c| c.swing = swing(Action::Kick, age, (1, 0)));
        }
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
            view: None,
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
            (Layer::Sheath, BLADES.len(), |l| &mut l.melee),
            (Layer::Hand, GUNS.len(), |l| &mut l.ranged),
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
                left.swing.aim.0 = -right.swing.aim.0;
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
                    // From the shoulder.
                    c.input.aim = (aim.0, aim.1 - 4);
                    let figure = layer(size, Layer::Hand, &c);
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
                        draw_bolt(image, &bolt(0, x + 9, y, (-900, 900)), i32::MAX);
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
        assert_eq!(at(20 + WIDTH, 20), [99, 99, 99, 255]);
        assert_eq!(at(20 + WIDTH, 20 + HEIGHT - 1), [33, 33, 33, 255]);
        for x in 0..60 {
            assert_eq!(at(x, 20 + HEIGHT), [99, 99, 99, 255]);
        }
    }

    #[test]
    fn bolts_and_flying_cells_have_their_own_looks() {
        for (gun, look) in GUN_LOOKS.iter().enumerate() {
            let pixels = canvas(40, 40, |image| {
                draw_bolt(image, &bolt(gun as u8, 20, 20, (1536, 0)), i32::MAX);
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
            draw(game, &Effects::default(), &mut after);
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

    /// Cells of a grey picture that changed, relative to the body corner.
    fn changed(paint: impl Fn(&mut Image)) -> Vec<(i32, i32)> {
        let pixels = canvas(60, 60, paint);
        let cells = (0..3600).filter(|&i| pixels[i as usize] != [99, 99, 99, 255]);
        cells.map(|i| (i % 60 - 20, i / 60 - 20)).collect()
    }

    #[test]
    fn the_sweep_marks_the_reach_on_the_aimed_side_and_mirrors() {
        let blade = &BLADES[0];
        let (first, end) = (
            blade.strike.windup,
            blade.strike.windup + blade.strike.active,
        );
        let reach = f32::from(blade.reach);
        for aim in [(9, 0), (0, 9), (0, -9), (9, 9), (9, -9)] {
            for age in 0..end + 9 {
                let mut c = standing();
                c.swing = swing(Action::Blade, age, aim);
                let arc = changed(|image| draw_sweep(image, &c));
                assert_eq!(
                    arc.is_empty(),
                    !(first..end + 4).contains(&age),
                    "age {age}"
                );
                let mut far = 0.0_f32;
                for &(x, y) in &arc {
                    let d = (x as f32 - 2.5, y as f32 - 2.0);
                    let length = d.0.hypot(d.1);
                    far = far.max(length);
                    let along = d.0 * f32::from(aim.0) + d.1 * f32::from(aim.1);
                    let aimed = f32::from(aim.0).hypot(aim.1.into());
                    assert!(length <= reach && along >= 0.499 * length * aimed);
                }
                assert!(arc.is_empty() || far > reach - 0.6);
                c.swing.aim.0 = -aim.0;
                c.facing_right = false;
                let mut left = changed(|image| draw_sweep(image, &c));
                left.iter_mut().for_each(|p| p.0 = WIDTH - 1 - p.0);
                left.sort_unstable();
                let mut right = arc;
                right.sort_unstable();
                assert_eq!(left, right, "{aim:?} age {age}");
            }
        }
    }

    #[test]
    fn the_aim_marker_sits_outside_the_blade_and_mirrors() {
        for (x, y) in [(9, 0), (100, -3), (7, 7), (1, -40), (0, 9), (0, -9), (0, 0)] {
            let mut c = standing();
            // From the shoulder, except for no aim at all.
            c.input.aim = if (x, y) == (0, 0) { (0, 0) } else { (x, y - 4) };
            let mut right = changed(|image| draw_aim(image, &c));
            for &(i, j) in &right {
                let d = (i as f32 - 2.5, j as f32 - 2.0);
                assert!(d.0.hypot(d.1) > f32::from(BLADES[0].reach), "{x} {y}");
                let ahead = if (x, y) == (0, 0) {
                    (1.0, 0.0)
                } else {
                    (x.into(), y.into())
                };
                assert!(d.0 * ahead.0 + d.1 * ahead.1 > 0.0);
            }
            c.input.aim.0 = -x;
            c.facing_right = false;
            let mut left = changed(|image| draw_aim(image, &c));
            left.iter_mut().for_each(|p| p.0 = WIDTH - 1 - p.0);
            left.sort_unstable();
            right.sort_unstable();
            assert!(right.len() > 6);
            assert_eq!(left, right, "{x} {y}");
            c.health = 0;
            assert!(changed(|image| draw_aim(image, &c)).is_empty());
        }
    }

    #[test]
    fn the_blade_is_visible_on_every_tick_of_a_swing() {
        let strike = &BLADES[0].strike;
        for age in 0..strike.windup + strike.active + strike.recovery {
            let mut c = standing();
            c.swing = swing(Action::Blade, age, (9, 0));
            let seen = changed(|image| draw_blade(image, &c));
            assert!(seen.len() > 20, "age {age}");
        }
    }

    #[test]
    fn running_away_from_the_aim_plays_the_run_backwards() {
        let strides = |facing_right: bool| -> Vec<_> {
            let stride = |i| {
                let mut c = standing();
                c.facing_right = facing_right;
                c.velocity.0 = 320;
                c.position.0 = (4 + i) * STRIDE;
                legs(&c, WIDTH)
            };
            (0..4).map(stride).collect()
        };
        assert_eq!(strides(true), [&RUN[0], &RUN[1], &RUN[2], &RUN[3]]);
        assert_eq!(strides(false), [&RUN[0], &RUN[3], &RUN[2], &RUN[1]]);
    }

    #[test]
    fn the_kick_marks_its_box_in_front() {
        let first = KICK.strike.windup;
        for (aim, columns) in [((1, 0), (6, 13)), ((-1, 0), (-8, -1))] {
            let mut c = standing();
            c.swing = swing(Action::Kick, first, aim);
            let marked = changed(|image| draw_kick(image, &c));
            assert_eq!(
                marked.len(),
                usize::from(KICK.width) * usize::from(KICK.height)
            );
            for (x, y) in marked {
                assert!((columns.0..=columns.1).contains(&x) && (2..12).contains(&y));
            }
            c.swing.age = first - 1;
            assert!(changed(|image| draw_kick(image, &c)).is_empty());
        }
    }

    #[test]
    fn hurt_keeps_the_figure_and_reddens_its_rim() {
        let healthy = standing();
        let mut c = healthy;
        c.health = FULL_HEALTH / 2;
        let show = |c| canvas(60, 60, |image| draw_characters(image, &[c], 0));
        let (before, after) = (show(healthy), show(c));
        for (x, y, _) in painted(&whole((WIDTH, HEIGHT), &healthy)) {
            let i = ((20 + y) * 60 + 20 + x) as usize;
            assert_eq!(before[i], after[i]);
        }
        assert!(after.contains(&[RED[0], RED[1], RED[2], 255]));
    }

    #[test]
    fn low_health_and_an_empty_battery_blink_and_full_ones_are_hidden() {
        let bars =
            |c: Character, player, tick| canvas(60, 60, |image| draw_bars(image, &c, player, tick));
        let blank = canvas(60, 60, |_| {});
        let c = standing();
        assert_eq!(bars(c, true, 0), blank);
        let mut worn = c;
        worn.health = FULL_HEALTH / 2;
        worn.energy = 100;
        assert_ne!(bars(worn, true, 0), blank);
        assert_ne!(
            bars(worn, true, 0),
            bars(worn, false, 0),
            "only the player's jet"
        );
        assert_eq!(bars(worn, true, 0), bars(worn, true, 8));
        let (mut low, mut empty) = (worn, worn);
        low.health = LOW_HEALTH;
        empty.energy = 1;
        assert!(battery_empty(&empty) && !battery_empty(&worn));
        for c in [low, empty] {
            assert_ne!(bars(c, true, 0), bars(c, true, 8));
        }
    }

    #[test]
    fn unknown_equipment_draws_the_body_without_panicking() {
        let id = 250;
        let mut c = standing();
        c.loadout = Loadout {
            ranged: id,
            melee: id,
            outfit: id,
            armour: id,
        };
        c.health = 100;
        for action in [Action::Idle, Action::Blade, Action::Kick] {
            c.swing = swing(action, 4, (1, 0));
            c.movement.jet = true;
            let seen = changed(|image| {
                draw_sweep(image, &c);
                draw_kick(image, &c);
                draw_characters(image, &[c], 0);
                draw_blade(image, &c);
                draw_flash(image, plain_muzzle(&c), c.loadout.ranged, 0);
                draw_bars(image, &c, true, 0);
                draw_death(image, &c, true, 5);
            });
            assert!(seen.len() > 40);
        }
        assert!(changed(|image| draw_bolt(image, &bolt(id, 30, 30, (900, 0)), 9)).is_empty());
        assert_eq!(weapon_colour(&c), WHITE);
    }

    /// Runs ticks through the real game and keeps the effects up to date.
    fn play(game: &mut Game, effects: &mut Effects, held: u16, aim: (i16, i16)) {
        effects.before(game);
        game.step(game::Input { held, aim });
        effects.after(game);
    }

    #[test]
    fn shots_flash_and_burst_where_they_stop_and_name_their_target() {
        use game::Input;
        let (mut game, mut effects) = (Game::arena(42), Effects::default());
        // Over the dust and the wall to the first dummy: a clear line.
        let mut wall = 0;
        for y in 130..154 {
            wall += 1;
            game.world_mut()
                .set(148, y, Cell::new(Material::Empty))
                .unwrap();
        }
        for x in 47..82 {
            for y in 136..154 {
                game.world_mut()
                    .set(x, y, Cell::new(Material::Empty))
                    .unwrap();
            }
        }
        assert_eq!(wall, 24);
        play(&mut game, &mut effects, Input::ATTACK, (30, -4));
        assert_eq!(effects.seen[0].shot, 0);
        assert!(effects.seen[1..].iter().all(|s| s.shot == FLASH_TICKS));
        let mut ticks = 0;
        while effects.active.is_empty() {
            play(&mut game, &mut effects, 0, (30, -4));
            ticks += 1;
            assert!(ticks < 40, "the shot never landed");
        }
        assert_eq!(effects.seen[0].shot, FLASH_TICKS);
        let hit = effects.active.iter().find_map(|e| match e.kind {
            Kind::Hit { target, points, .. } => Some((target, points)),
            _ => None,
        });
        assert_eq!(hit, Some((1, 20)));
        let impact = |effects: &Effects| {
            effects.active.iter().find_map(|e| match e.kind {
                Kind::Impact(_) => Some(e.at),
                _ => None,
            })
        };
        assert_eq!(impact(&effects), None, "the hit is shown instead");
        for _ in 0..NUMBER_TICKS {
            play(&mut game, &mut effects, 0, (30, -4));
        }
        assert!(effects.active.is_empty());
        // Into a post right in front.
        for y in 138..147 {
            let post = Cell::new(Material::Alloy);
            game.world_mut().set(31, y, post).unwrap();
        }
        play(&mut game, &mut effects, Input::ATTACK, (30, -4));
        assert!(game.bolts().iter().all(Option::is_none));
        let (x, y) = impact(&effects).expect("a shot that never showed as a bolt");
        assert!(
            (30..33).contains(&x) && (138..147).contains(&y),
            "({x}, {y})"
        );
        // Through the air to the ledge above.
        for _ in 0..20 {
            play(&mut game, &mut effects, 0, (0, -30));
        }
        play(&mut game, &mut effects, Input::ATTACK, (10, -30));
        assert_eq!(impact(&effects), None);
        let mut ticks = 0;
        while impact(&effects).is_none() {
            play(&mut game, &mut effects, 0, (0, -30));
            ticks += 1;
            assert!(ticks < 40);
        }
    }

    /// A floor and two characters who face each other. The second is a guard.
    fn duel(apart: i32, faces: bool) -> Game {
        let mut world = World::new(320, 180, 1).unwrap();
        for (x, y) in (100..110).flat_map(|y| (0..320).map(move |x| (x, y))) {
            world.set(x, y, Cell::new(Material::Alloy)).unwrap();
        }
        let body = |x: i32, loadout| {
            let mut c = Character::new((x * CELL, (100 - HEIGHT) * CELL), loadout);
            c.facing_right = x == 100 || !faces;
            c
        };
        let mut scene = game::scene::Description::new(world);
        scene.characters = vec![
            body(100, game::Loadout::default()),
            body(100 + apart, game::items::GUARD),
        ];
        Game::from_scene(scene)
    }

    /// From afar and point-blank. From behind it is a hit as before.
    #[test]
    fn a_chest_plate_shows_a_spark_and_no_hit() {
        for (apart, faces) in [(40, true), (9, true), (40, false)] {
            let (mut game, mut effects) = (duel(apart, faces), Effects::default());
            let mut sparks = vec![];
            let mut hits = 0;
            for tick in 0..20 {
                let held = if tick == 0 { game::Input::ATTACK } else { 0 };
                play(&mut game, &mut effects, held, (30, 0));
                hits += usize::from(hurt(&game.characters()[1]));
                for e in effects.active.iter().filter(|e| e.age == 0) {
                    match e.kind {
                        Kind::Plate(way) => sparks.push((way, e.at)),
                        Kind::Impact(_) => panic!("a ring at {:?}", e.at),
                        _ => hits += 1,
                    }
                }
            }
            if faces {
                let [(way, (x, y))] = sparks[..] else {
                    panic!("{sparks:?}")
                };
                assert_eq!((way, hits), (1, 0));
                assert!((x - 100 - apart).abs() <= 1 && (100 - HEIGHT..100).contains(&y));
            } else {
                assert!(sparks.is_empty() && hits > 0);
            }
        }
    }

    /// The ring of a shot at a wall two or four cells thick stays on its side.
    #[test]
    fn an_impact_does_not_show_behind_the_wall() {
        for thick in [2, 4] {
            let mut world = World::new(320, 180, 1).unwrap();
            for (x, y) in (0..180).flat_map(|y| (60..60 + thick).map(move |x| (x, y))) {
                world.set(x, y, Cell::new(Material::Alloy)).unwrap();
            }
            let game = Game::from_scene(game::scene::Description::new(world));
            for age in 0..IMPACT_TICKS {
                let mut pixels = vec![0; 320 * 180 * 4];
                let mut image = Image {
                    pixels: pixels.as_chunks_mut().0,
                    width: 320,
                    view: None,
                };
                let lit = |to| lights(game.world(), (59, 90), to);
                draw_burst(&mut image, (60, 90), age, RED, lit);
                let shown = |xs: std::ops::Range<usize>| {
                    let all = (0..180).flat_map(|y| xs.clone().map(move |x| y * 320 + x));
                    all.filter(|i| pixels[4 * i + 3] > 0).count()
                };
                assert!(shown(50..60) > 0, "{age}");
                assert_eq!(shown(60 + thick as usize..80), 0, "{age}");
            }
        }
    }

    #[test]
    fn a_shot_stopped_inside_the_shooters_own_body_shows_where() {
        let (mut game, mut effects) = (Game::arena(42), Effects::default());
        let (x, y) = cell(game.characters()[0].shoulder());
        for x in x - 4..x + 4 {
            for y in y - 7..154 {
                let dust = Cell::new(Material::Regolith);
                game.world_mut().set(x as u32, y as u32, dust).unwrap();
            }
        }
        play(&mut game, &mut effects, game::Input::ATTACK, (30, 0));
        let at = effects.active.iter().find_map(|e| match e.kind {
            Kind::Impact(_) => Some(e.at),
            _ => None,
        });
        let at = at.expect("a ring at the shooter");
        assert!((at.0 - x).abs() <= 4 && (at.1 - y).abs() <= 4, "{at:?}");
    }

    #[test]
    fn acid_shows_no_hits_but_the_death() {
        let (mut game, mut effects) = (Game::arena(42), Effects::default());
        for _ in 0..400 {
            let (x, y) = cell(game.characters()[2].position);
            for x in x..x + WIDTH {
                let _ = game
                    .world_mut()
                    .set(x as u32, y as u32, Cell::new(Material::Acid));
            }
            play(&mut game, &mut effects, 0, (0, 0));
            assert!(
                !effects
                    .active
                    .iter()
                    .any(|e| matches!(e.kind, Kind::Hit { .. }))
            );
            if effects
                .active
                .iter()
                .any(|e| matches!(e.kind, Kind::Death { .. }))
            {
                assert_eq!(game.characters()[2].health, 0);
                return;
            }
        }
        panic!("the dummy survived");
    }

    /// The same character, crouched on the same feet.
    fn crouched() -> Character {
        let mut c = standing();
        c.movement.low = true;
        c.position.1 += (HEIGHT - c.height()) * CELL;
        c
    }

    #[test]
    fn a_crouched_figure_keeps_its_feet_and_fits_its_body() {
        // Rows count from the top of the standing body. Its feet end before 12.
        let top = HEIGHT - game::LOW;
        let rows = |paint: &dyn Fn(&mut Image)| {
            let cells = changed(paint);
            let rows = cells.iter().map(|&(_, y)| y);
            (rows.clone().min().unwrap(), rows.max().unwrap())
        };
        let mut c = crouched();
        // The rim is one row above the head.
        let figure = rows(&|image| draw_characters(image, &[c], 0));
        assert_eq!(figure, (top - 1, HEIGHT - 1));
        // All of head, chest and legs are still there.
        let colours: std::collections::HashSet<_> = painted(&whole((WIDTH, c.height()), &c))
            .map(|(_, _, rgb)| rgb)
            .collect();
        for (letter, colour) in PLAYER.iter().filter(|(l, _)| b"hsv".contains(l)) {
            assert!(colours.contains(colour), "{}", *letter as char);
        }

        let hit = rows(&|image| draw_hit(image, cell(c.position), c.height(), 4));
        assert_eq!(hit, (top - 2, HEIGHT + 1));
        let death = rows(&|image| draw_death(image, &c, true, 0));
        assert_eq!(death, (top, HEIGHT - 1));

        c.swing = swing(Action::Kick, KICK.strike.windup, (1, 0));
        let kick = rows(&|image| draw_kick(image, &c));
        assert_eq!(kick, (top, HEIGHT - 1));
        // The blade starts at the shoulder of the low body, as in the game.
        c.swing = swing(Action::Blade, BLADES[0].strike.windup, (0, -1));
        let reach = i32::from(BLADES[0].reach);
        let sweep = rows(&|image| draw_sweep(image, &c));
        let shoulder = top + 2;
        assert_eq!(sweep.0, shoulder + 1 - reach);
        c.input.aim = (9, -1);
        let marker = rows(&|image| draw_aim(image, &c));
        assert_eq!(marker, (shoulder - 1, shoulder + 1));
    }

    /// A shot over a crouched character shows its spark on the wall behind. On
    /// a standing one the hit is shown instead.
    #[test]
    fn a_shot_over_a_crouched_figure_reaches_the_wall() {
        use game::Input;
        for low in [false, true] {
            let mut game = Game::arena(42);
            game.step(Input::default());
            if low {
                // Only the player takes input.
                game.step(Input {
                    held: Input::DOWN,
                    aim: (0, 0),
                });
            }
            let c = game.characters()[0];
            assert_eq!(c.movement.low, low);
            let (x, y) = cell(c.position);
            let head = y + c.height() - HEIGHT + 1;
            let wall = (x + WIDTH, head);
            game.world_mut()
                .set(wall.0 as u32, wall.1 as u32, Cell::new(Material::Alloy))
                .unwrap();
            let bolt = Bolt {
                owner: 1,
                remaining: 100 * CELL,
                ..bolt(0, x + 1, head, (6 * CELL, 0))
            };
            let spark = stop(&game, &bolt).map(|s| s.at);
            assert_eq!(spark, low.then_some(wall));
        }
    }

    /// Replays every attack and calls `check` after each tick.
    fn every_attack(mut check: impl FnMut(&Game, &Effects)) {
        let text = include_str!("../../game/tests/fixtures/attacks.rec");
        let recording = game::record::Recording::decode(text).unwrap();
        let (mut game, mut effects) = (Game::arena(42), Effects::default());
        for (n, input) in recording.runs {
            for _ in 0..n {
                effects.before(&game);
                game.step(input);
                effects.after(&game);
                check(&game, &effects);
            }
        }
    }

    fn over(below: [u8; 4], above: [u8; 4]) -> [u8; 4] {
        let a = u32::from(above[3]);
        let mix = |b, t| ((u32::from(b) * (255 - a) + u32::from(t) * a + 127) / 255) as u8;
        [0, 1, 2, 3].map(|i| if i == 3 { 255 } else { mix(below[i], above[i]) })
    }

    #[test]
    fn marks_over_the_world_and_its_figures_give_the_whole_picture() {
        let runner = crate::runner::tests::runner();
        let mut compared = 0;
        let mut marked = 0;
        every_attack(|game, effects| {
            // Swings and deaths lie behind the figures and tint their rims, and
            // a flash is where the baked gun ends.
            let behind = game
                .characters()
                .iter()
                .any(|c| c.swing.action != Action::Idle)
                || effects
                    .active
                    .iter()
                    .any(|e| matches!(e.kind, Kind::Death { .. }))
                || effects.seen.iter().any(|s| s.shot < FLASH_TICKS);
            if behind || game.world().tick() % 3 != 0 {
                return;
            }
            let size = game.world().cells().len() * 4;
            let (mut whole, mut parts, mut marks) = (vec![0; size], vec![0; size], vec![9; size]);
            crate::frame::rgba(game.world(), &mut whole).unwrap();
            parts.copy_from_slice(&whole);
            draw(game, effects, &mut whole);
            let mut image = Image {
                pixels: parts.as_chunks_mut().0,
                width: 320,
                view: None,
            };
            for flying in game.flying().iter().flatten() {
                draw_flying(&mut image, flying);
            }
            draw_characters(&mut image, game.characters(), game.world().tick());
            draw_marks(game, effects, &runner, None, &mut marks);
            let cells = |p: &[u8]| p.as_chunks::<4>().0.to_vec();
            for (i, ((want, below), mark)) in cells(&whole)
                .into_iter()
                .zip(cells(&parts))
                .zip(cells(&marks))
                .enumerate()
            {
                let got = over(below, mark);
                let far = want.iter().zip(got).any(|(a, b)| a.abs_diff(b) > 2);
                assert!(
                    !far,
                    "tick {} cell {i}: {want:?} {got:?}",
                    game.world().tick()
                );
                marked += usize::from(mark[3] != 0);
            }
            compared += 1;
        });
        assert!(compared > 100 && marked > 1000, "{compared} {marked}");
    }

    #[test]
    fn marks_behind_a_figure_do_not_cover_it() {
        let runner = crate::runner::tests::runner();
        let (mut covered, mut all) = (0, 0);
        every_attack(|game, effects| {
            let player = &game.characters()[0];
            // Hits and the aim cover figures, and are elsewhere here.
            if player.swing.action == Action::Idle || !effects.active.is_empty() {
                return;
            }
            let mut marks = vec![0; game.world().cells().len() * 4];
            draw_marks(game, effects, &runner, None, &mut marks);
            runner.cover(0, player, |x, y| {
                all += 1;
                covered += usize::from(marks[(y * 320 + x) as usize * 4 + 3] != 0);
            });
        });
        assert!(all > 1000 && covered * 50 < all, "{covered} of {all}");
    }

    #[test]
    fn marks_of_a_low_body_stay_with_it() {
        let mut c = crouched();
        let (_, top) = cell(c.position);
        c.swing = swing(Action::Kick, KICK.strike.windup, (1, 0));
        c.swing.wall_kicked = true;
        let dashes = canvas(100, 60, |image| draw_kick(image, &c));
        let rows = (0..60).filter(|y| {
            let row = &dashes[y * 100..(y + 1) * 100];
            row.contains(&[255, 255, 255, 255])
        });
        let rows: Vec<_> = rows.map(|y| y as i32 - top).collect();
        assert!(rows.len() == 3 && rows.iter().all(|y| (0..c.height()).contains(y)));

        // The flash begins right where the gun ends.
        c.swing = game::Swing::default();
        for right in [true, false] {
            c.facing_right = right;
            c.input.aim = (if right { 30 } else { -30 }, -1);
            let gun = changed(|image| draw_characters(image, &[c], 0));
            let flash = changed(|image| draw_flash(image, plain_muzzle(&c), 0, 0));
            let out = |cells: &[(i32, i32)], most: bool| {
                let xs = cells.iter().map(|c| if right { c.0 } else { -c.0 });
                if most { xs.max() } else { xs.min() }.unwrap()
            };
            // The rim of the figure is one cell wide.
            assert_eq!(out(&gun, true), out(&flash, false), "{right}");
        }
    }

    #[test]
    fn a_new_bolt_does_not_cover_the_gun() {
        let shown =
            |longest| changed(|image| draw_bolt(image, &bolt(0, 30, 30, (1536, 0)), longest));
        let tail = |cells: Vec<(i32, i32)>| cells.iter().map(|c| c.0).min().unwrap();
        let (new, old) = (tail(shown(0)), tail(shown(i32::MAX)));
        assert_eq!(new - old, GUN_LOOKS[0].tail);
    }

    /// A hurt guard below the floor on which the player stands, and one behind
    /// cover, with numbers that rise into view.
    #[test]
    fn nothing_marks_a_hidden_guard() {
        use game::scene::Description;
        use sim::{Cell, Material, World};
        let mut world = World::new(320, 180, 1).unwrap();
        for [left, top, right, bottom] in
            [[0, 100, 320, 102], [0, 120, 320, 180], [130, 80, 134, 100]]
        {
            for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
                world.set(x, y, Cell::new(Material::Alloy)).unwrap();
            }
        }
        let body = |x: i32, feet: i32| {
            let place = (x * CELL, (feet - HEIGHT) * CELL);
            Character::new(place, game::Loadout::default())
        };
        let mut scene = Description::new(world);
        scene.characters = vec![body(100, 100), body(100, 120), body(140, 100)];
        for c in &mut scene.characters[1..] {
            c.health = FULL_HEALTH / 2;
        }
        let game = Game::from_scene(scene);
        let mut sight = Sight::new(Mode::Round);
        sight.look(&game);
        let know = |i: usize| sight.marks()[i].know;
        assert_eq!([know(1), know(2)], [Know::Hidden; 2]);
        let hit = |target| Effect {
            kind: Kind::Hit {
                target,
                points: 20,
                line: 1,
            },
            at: (0, 0),
            from: (0, 0),
            age: 0,
        };
        let shot = |x, y| Effect {
            kind: Kind::Impact(RED),
            at: (x, y),
            from: (x, y),
            age: 0,
        };
        let mut effects = Effects {
            active: vec![hit(1), hit(2), shot(200, 110)],
            ..Effects::default()
        };
        let runner = crate::runner::tests::runner();
        let marks = |effects: &Effects, sight| {
            let mut pixels = vec![0; 320 * 180 * 4];
            draw_marks(&game, effects, &runner, sight, &mut pixels);
            pixels
        };
        let count = |pixels: &[u8]| {
            let pixels = pixels.as_chunks::<4>().0.iter();
            pixels.filter(|p| p[3] > 0).count()
        };
        let mut pixels = vec![0; 320 * 180 * 4];
        let mut image = Image {
            pixels: pixels.as_chunks_mut().0,
            width: 320,
            view: None,
        };
        draw_aim(&mut image, &game.characters()[0]);
        let aim = count(&pixels);
        assert_eq!(count(&marks(&effects, Some(&sight))), aim);
        assert!(count(&marks(&effects, None)) > aim + 100);
        // The player's own, and what hits a place in view.
        effects.active = vec![hit(0), shot(80, 80)];
        assert!(count(&marks(&effects, Some(&sight))) > aim + 40);
    }
}
