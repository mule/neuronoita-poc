//! Picks the baked sprites that show a character's state and puts the figure
//! together. It reads the game and never changes it.
//!
//! What the game does not keep, such as steps, breath, hit reactions and falls,
//! is remembered here for each character. It counts ticks, so a pause stands
//! still and a replay looks the same. Nothing here is a rule: a dead figure
//! that lies on the floor is only a picture.
use crate::atlas::{Atlas, Canvas, PIXELS_PER_CELL, Palette, Point};
use crate::effects::Jet;
use crate::sprite::CONTACT_UNITS;
use game::items::{ARMOUR, BLADES, GUNS, KICK, OUTFITS, SWAP_TICKS, Strike};
use game::{Action, CELL, Character, Game, Hand, Input, Loadout, WIDTH};
use sim::Material;

/// Side of a figure's tile in cells.
const TILE: i32 = 32;
/// The cell of a tile where a body's left column and the ground meet.
const FOOT: (i32, i32) = (13, 26);
/// Figure pixels in an art pixel, of which a cell has two.
pub const SCALE: usize = PIXELS_PER_CELL as usize / 2;
/// Side of a figure's tile in figure pixels.
pub const SIDE: i32 = TILE * PIXELS_PER_CELL;
/// The corner of a tile's pixels between and below the feet.
pub const FEET: (i32, i32) = (
    FOOT.0 * PIXELS_PER_CELL + WIDTH * PIXELS_PER_CELL / 2,
    FOOT.1 * PIXELS_PER_CELL,
);

/// Units of the game in a figure pixel.
const UNITS: f32 = (CELL / PIXELS_PER_CELL) as f32;

/// Cells covered by one full cycle of steps.
const WALK_CYCLE: f32 = 11.0;
const RUN_CYCLE: f32 = 20.0;
const CROUCH_CYCLE: f32 = 17.0;
/// Speeds in cells per tick: slower stands still, and faster runs.
const STILL: f32 = 0.1;
const RUNS: f32 = 0.7;
/// Ticks down into a crouch and up again.
const DUCK: u8 = 5;
/// Ticks into the stance with the sword, and out of it.
const READY: u8 = 7;
/// Ticks without ground after which the figure leaves its stride.
const AIRBORNE: u16 = 3;
/// Ticks of recoil, and its length in figure pixels.
const RECOIL: u16 = 7;
const KICKBACK: f32 = 5.0;
/// Ticks of a hit reaction, and of one that somebody runs on through.
const HURT: u16 = 14;
const SHRUG: u16 = 8;
/// Ticks after which even a long slide or flight has nothing to do with a hit.
const REELS: u16 = 240;
/// Whoever is pushed faster than this reels until it slows down.
const SLIDES: f32 = 1.4;
/// Ticks between two frames of a fall.
const DYING: u16 = 3;
/// Fastest drop of a dead figure through air and liquid, in the game's units.
const FALLS_AT: i32 = 5 * CELL / 2;
const SINKS: i32 = 2 * CELL / 5;
/// Ticks after a shot in which a hit does not lower the gun.
const FIRES: u16 = 15;
/// Ticks after a shot in which the gun stays up without an aim.
const RAISED: u16 = 30;
/// Degrees below level at which a weapon without an aim hangs.
const LOWERED: f32 = -52.0;
/// The same in a crouch, where a long one would reach into the floor.
const LOWERED_LOW: f32 = -25.0;

const HURTS: [&str; 3] = ["hurt", "hurt1", "hurt2"];
const FALLS: [&str; 3] = ["dead1", "dead2", "dead3"];

/// What a figure remembers between ticks.
#[derive(Clone, Copy)]
struct Motion {
    /// Before this tick.
    last: Character,
    /// Share of a cycle of steps.
    step: f32,
    time: u32,
    air: u16,
    since_shot: u16,
    duck: u8,
    ready: u8,
    /// Attacks taken, so that not every reaction looks the same.
    hits: usize,
    /// Ticks since the last one, and those of them in the air.
    since_hit: u16,
    flew: u16,
    dead: u16,
    /// How far a dead figure has dropped below where the body died, and how
    /// fast it does, in the game's units.
    drop: i32,
    falling: i32,
}

impl Motion {
    fn new(c: &Character) -> Self {
        Self {
            last: *c,
            step: 0.0,
            time: 0,
            air: 0,
            since_shot: u16::MAX,
            duck: if c.movement.low { DUCK } else { 0 },
            ready: 0,
            hits: 0,
            since_hit: u16::MAX,
            flew: 0,
            dead: 0,
            drop: 0,
            falling: 0,
        }
    }

    fn tick(&mut self, game: &Game, c: &Character) {
        let last = std::mem::replace(&mut self.last, *c);
        if c.health != 0 && last.health == 0 {
            // Back at its start.
            *self = Self::new(c);
            return;
        }
        self.time = self.time.wrapping_add(1);
        if last.health.saturating_sub(c.health) > CONTACT_UNITS {
            self.hits += 1;
            (self.since_hit, self.flew) = (0, 0);
        } else {
            self.since_hit = self.since_hit.saturating_add(1);
        }
        if c.health == 0 {
            self.dead = self.dead.saturating_add(1);
            self.fall(game, c);
            return;
        }
        self.since_shot = if c.gun_cooldown > last.gun_cooldown {
            0
        } else {
            self.since_shot.saturating_add(1)
        };
        if c.movement.grounded {
            (self.air, self.flew) = (0, 0);
        } else {
            self.air = self.air.saturating_add(1);
            self.flew = self.flew.saturating_add(1);
        }
        let speed = cells(c.velocity.0);
        self.duck = match c.movement.low {
            // A shot leaves the gun where it will be, not where it was.
            true if self.since_shot == 0 => DUCK,
            true => (self.duck + 1).min(DUCK),
            false if self.since_shot == 0 || self.air > AIRBORNE || speed.abs() > RUNS => 0,
            false => self.duck.saturating_sub(1),
        };
        let ready = c.hand == Hand::Sword && c.movement.grounded && speed.abs() < STILL;
        self.ready = if c.swing.action != Action::Idle || self.duck > 0 {
            READY
        } else if ready {
            (self.ready + 1).min(READY)
        } else {
            self.ready.saturating_sub(1)
        };
        let cycle = if self.duck == DUCK {
            CROUCH_CYCLE
        } else if speed.abs() > RUNS {
            RUN_CYCLE
        } else {
            WALK_CYCLE
        };
        // Backwards when it runs away from the aim.
        let forward = if right(c) { speed } else { -speed };
        self.step = if c.movement.grounded && speed.abs() < STILL {
            0.0
        } else {
            (self.step + forward / cycle).rem_euclid(1.0)
        };
    }

    /// The body of the rules stays where it died. Its picture drops to whatever
    /// carries it.
    fn fall(&mut self, game: &Game, c: &Character) {
        let left = c.position.0.div_euclid(CELL);
        let feet = c.position.1.div_euclid(CELL) + c.height();
        let row = |y: i32| {
            (left..left + WIDTH).filter_map(move |x| {
                let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
                Some(game.world().get(x, y)?.material)
            })
        };
        // Below the world nothing carries, so stop there too.
        let carries = |y: i32| {
            y >= game.world().height() as i32
                || row(y).any(|m| matches!(m, Material::Alloy | Material::Regolith))
        };
        let wet = row(feet + self.drop / CELL - 1)
            .any(|m| matches!(m, Material::Coolant | Material::Acid));
        let most = if wet { SINKS } else { FALLS_AT };
        self.falling = (self.falling + game::GRAVITY).min(most);
        let mut left = self.falling;
        while left > 0 {
            if self.drop % CELL == 0 && carries(feet + self.drop / CELL) {
                self.falling = 0;
                break;
            }
            // To the next row at most.
            let part = left.min(CELL - self.drop % CELL);
            self.drop += part;
            left -= part;
        }
    }

    /// Does it reel from a hit? Not while it does something of its own.
    fn reels(&self, c: &Character) -> bool {
        let moves = c.input.held & (Input::LEFT | Input::RIGHT) != 0;
        let speed = cells(c.velocity.0).abs();
        let long = if moves { SHRUG } else { HURT };
        c.swing.action == Action::Idle
            && !c.movement.low
            && !c.movement.jet
            && self.since_shot > FIRES
            && self.since_hit < REELS
            && (self.since_hit < long || self.thrown(c) || !moves && speed > SLIDES)
    }
    fn thrown(&self, c: &Character) -> bool {
        self.flew > AIRBORNE
            && self.flew >= self.since_hit
            && !c.movement.submerged
            && c.input.held & (Input::LEFT | Input::RIGHT | Input::JUMP) == 0
    }

    /// Legs for whoever aims.
    fn legs(&self, c: &Character) -> (&'static str, usize) {
        let slow = |every: u32, n: usize| (self.time / every) as usize % n;
        // There and back again.
        let sway = |every| [0, 1, 2, 3, 4, 5, 4, 3, 2, 1][slow(every, 10)];
        let speed = cells(c.velocity.0).abs();
        let stride = (self.step * 12.0) as usize % 12;
        let part = |n: u8| usize::from((n - 1) / 2).min(2);
        if self.duck == DUCK {
            ("crouch", stride)
        } else if self.duck > 0 {
            ("duck", part(self.duck))
        } else if c.movement.jet {
            ("jet", sway(5))
        } else if c.movement.submerged && self.air > 2 {
            ("swim", slow(7, 8))
        } else if self.air > AIRBORNE {
            match cells(c.velocity.1) {
                up if up < -0.6 => ("jump", 0),
                up if up < 0.3 => ("jump", 1),
                _ => ("fall", slow(6, 8)),
            }
        } else if speed > RUNS {
            ("run", stride)
        } else if self.ready == READY && speed < STILL && c.hand == Hand::Sword {
            ("stance", slow(12, 8))
        } else if self.ready > 0 {
            ("ready", part(self.ready))
        } else if speed > STILL {
            ("walk", stride)
        } else {
            ("idle", sway(9))
        }
    }
}

/// Cells from the game's units.
fn cells(v: i32) -> f32 {
    v as f32 / CELL as f32
}

/// The frame of an attack: wind-up, blow and rest take as long as in the rules.
fn blow(age: u8, strike: &Strike, parts: [usize; 3]) -> usize {
    let lengths = [strike.windup, strike.active, strike.recovery].map(usize::from);
    let (mut at, mut first) = (usize::from(age), 0);
    for (length, frames) in lengths.into_iter().zip(parts) {
        if at < length {
            return first + at * frames / length;
        }
        at -= length;
        first += frames;
    }
    first - 1
}

/// The sprites of one figure.
struct Pose {
    /// Move, frame and tilt.
    key: String,
    /// The same without the tilt.
    legs: String,
    /// The arm that aims, as its angle in degrees and the nearest of the baked
    /// ones. None in a move with arms of its own.
    arm: Option<(f32, usize)>,
}

/// All that a figure's picture depends on.
#[derive(Clone, PartialEq)]
struct Look {
    key: String,
    legs: String,
    /// The baked angle of the arm that aims, and its shoulder.
    arm: Option<(usize, Point)>,
    left: bool,
    hand: Hand,
    loadout: Loadout,
    dummy: bool,
}

impl Look {
    /// The same pixels, perhaps in other colours?
    fn covers_as(&self, other: &Self) -> bool {
        let dummy = self.dummy;
        *self
            == Self {
                dummy,
                ..other.clone()
            }
    }
}

/// A figure that has been put together.
struct Drawn {
    look: Look,
    tile: Canvas,
    version: u32,
}

/// All figures of a game, one for each character.
pub struct Runner {
    atlas: Atlas,
    motions: Vec<Motion>,
    drawn: Vec<Drawn>,
}

impl Runner {
    pub fn new(atlas: Atlas) -> Self {
        Self {
            atlas,
            motions: Vec::new(),
            drawn: Vec::new(),
        }
    }

    /// Forget everything, for a game that starts again.
    pub fn restart(&mut self) {
        self.motions.clear();
    }

    /// Call right after `Game::step`.
    pub fn tick(&mut self, game: &Game) {
        let characters = game.characters();
        if self.motions.len() != characters.len() {
            self.motions = characters.iter().map(Motion::new).collect();
            return;
        }
        for (motion, c) in self.motions.iter_mut().zip(characters) {
            motion.tick(game, c);
        }
    }

    fn motion(&self, i: usize, c: &Character) -> Motion {
        self.motions.get(i).copied().unwrap_or(Motion::new(c))
    }

    /// What this loadout holds that no picture is there for.
    pub fn missing(&self, c: &Character) -> Vec<&'static str> {
        let l = &c.loadout;
        let row = usize::from;
        let mut names = Vec::new();
        let mut name = |shown: bool, known: Option<&'static str>, other| {
            if !shown {
                names.push(known.unwrap_or(other));
            }
        };
        let gun = GUNS.get(row(l.ranged)).map(|g| g.name);
        name(self.atlas.gun(l.ranged).is_some(), gun, "Unknown gun");
        let blade = BLADES.get(row(l.melee)).map(|b| b.name);
        name(self.atlas.blade(l.melee).is_some(), blade, "Unknown blade");
        let outfit = OUTFITS.get(row(l.outfit)).map(|o| o.name);
        let shown = self.atlas.colours(l.outfit, 0).is_some();
        name(shown, outfit, "Unknown outfit");
        let armour = ARMOUR.get(row(l.armour)).map(|a| a.name);
        name(self.atlas.armoured(l.armour), armour, "Unknown armour");
        names
    }

    /// The sprites that show a character now.
    fn pose(&self, c: &Character, m: &Motion) -> Pose {
        let whole = |name: &str, frame: usize, tilt: usize| Pose {
            key: format!("{name}/{frame}/{tilt}"),
            legs: String::new(),
            arm: None,
        };
        let parts = |name| self.atlas.frames(name).map_or([0, 0, 1], |f| f.parts);
        if c.health == 0 {
            let name = FALLS[m.hits % FALLS.len()];
            // A low body is already half way down.
            let start = if c.movement.low { 3 } else { 0 };
            let frame = start + usize::from(m.dead / DYING);
            return whole(name, frame.min(parts(name)[2] - 1), 0);
        }
        let low = c.movement.low;
        match c.swing.action {
            Action::Kick => {
                let name = if low { "lowkick" } else { "kick" };
                return whole(name, blow(c.swing.age, &KICK.strike, parts(name)), 0);
            }
            Action::Blade => {
                let blade = BLADES.get(usize::from(c.loadout.melee));
                let strike = &blade.unwrap_or(&BLADES[0]).strike;
                let name = if low { "lowslash" } else { "cut" };
                let frame = blow(c.swing.age, strike, parts(name));
                let (x, y) = c.swing.aim;
                let up = f32::from(-y).atan2(f32::from(x).abs()).to_degrees();
                let tilt = if low { 0.0 } else { (up / 30.0).round() + 1.0 };
                return whole(name, frame, tilt.clamp(0.0, 2.0) as usize);
            }
            Action::Idle => {}
        }
        if m.reels(c) {
            if m.thrown(c) {
                let frame = usize::from(m.flew / 2).min(parts("flung")[2] - 1);
                return whole("flung", frame, 0);
            }
            let name = HURTS[m.hits % HURTS.len()];
            // It leans back for as long as it slides.
            let slides = cells(c.velocity.0).abs() > SLIDES;
            let frame = usize::from(m.since_hit / 2).min(if slides { 3 } else { 6 });
            return whole(name, frame, 0);
        }
        let angle = angle(c, m);
        let (name, frame) = m.legs(c);
        let tilt = ((angle / 30.0).round() + 2.0).clamp(0.0, 4.0) as usize;
        Pose {
            key: format!("{name}/{frame}/{tilt}"),
            legs: format!("{name}/{frame}"),
            arm: Some((angle, ((angle + 90.0) / 7.5).round() as usize)),
        }
    }

    /// The name of the weapon in hand, if there is a picture of it.
    fn weapon(&self, hand: Hand, loadout: &Loadout) -> Option<&'static str> {
        match hand {
            Hand::Gun => self.atlas.gun(loadout.ranged),
            Hand::Sword => self.atlas.blade(loadout.melee),
        }
    }

    /// Where the arm that aims is drawn. A gun is moved a little so that its
    /// barrel lies on the way of the bolts, which start at the same place in
    /// every pose. That also keeps it below the visor. A shot kicks it back.
    fn shoulder(&self, c: &Character, m: &Motion, pose: &Pose) -> Option<Point> {
        let (angle, nearest) = pose.arm?;
        let near = self.atlas.joints(&pose.key)?.near;
        let gun = self
            .weapon(c.hand, &c.loadout)
            .filter(|_| c.hand == Hand::Gun);
        let Some(tip) = gun.and_then(|g| self.atlas.muzzle(&format!("{g}/aim/{nearest}"))) else {
            return Some(near);
        };
        let start = start(c);
        let (up, ahead) = angle.to_radians().sin_cos();
        // The muzzle from where the bolts start: along their way and below it.
        let (x, y) = (near.0 + tip.0 - start.0, near.1 + tip.1 - start.1);
        let (along, below) = (x * ahead - y * up, x * up + y * ahead);
        // Upright a gun would cover the face, so it may stay a little beside.
        let beside = BESIDE * up.abs();
        let below = (below - below.clamp(-beside, beside)).clamp(-REACH, REACH);
        // A bolt is first seen one tick of flight away.
        let flight = FLIGHT * PIXELS_PER_CELL as f32;
        let along = if tip.0.hypot(tip.1) < flight + BESIDE {
            along - along.clamp(flight - BESIDE, flight + BESIDE)
        } else {
            // A long barrel ends further out.
            0.0
        };
        // Not in the tick of the shot, when the bolt is still at the muzzle.
        let back = match m.since_shot {
            since @ 1..RECOIL => KICKBACK * (1.0 - f32::from(since) / f32::from(RECOIL)),
            _ => 0.0,
        };
        let along = along + back;
        Some((
            near.0 - along * ahead - below * up,
            near.1 + along * up - below * ahead,
        ))
    }

    /// The muzzle of the gun in hand while it aims, and the way it points, in
    /// cells of the world.
    pub fn muzzle(&self, i: usize, c: &Character) -> Option<(Point, Point)> {
        if c.hand != Hand::Gun || c.health == 0 {
            return None;
        }
        let m = self.motion(i, c);
        let pose = self.pose(c, &m);
        let (angle, nearest) = pose.arm?;
        let tip = self.atlas.muzzle(&format!(
            "{}/aim/{nearest}",
            self.weapon(c.hand, &c.loadout)?
        ))?;
        let from = self.shoulder(c, &m, &pose)?;
        let (up, ahead) = angle.to_radians().sin_cos();
        let (x, y) = place(c, &m, (from.0 + tip.0, from.1 + tip.1));
        let side = if right(c) { 1.0 } else { -1.0 };
        let cell = |v: f32| v / PIXELS_PER_CELL as f32;
        Some(((cell(x), cell(y)), (ahead * side, -up)))
    }

    /// Where the two flames of a jetpack leave it and which way they go, in art
    /// pixels of the world. None without a jetpack, or while it is off.
    pub fn jet(&self, i: usize, c: &Character) -> Option<Jet> {
        if !c.movement.jet || c.health == 0 || !self.atlas.pack(c.loadout.outfit) {
            return None;
        }
        let m = self.motion(i, c);
        let joints = self.atlas.joints(&self.pose(c, &m).key)?;
        let [first, second] = joints.nozzles;
        let (x, y) = (joints.thrust.0 - first.0, joints.thrust.1 - first.1);
        let long = x.hypot(y).max(0.1);
        let side = if right(c) { 1.0 } else { -1.0 };
        let (x, y) = (x / long, y / long);
        // A little backwards, so that the fire does not cover the legs.
        let (sin, cos) = 0.35f32.sin_cos();
        let way = ((x * cos - y * sin) * side, x * sin + y * cos);
        Some([first, second].map(|at| {
            let (x, y) = place(c, &m, at);
            ((x / SCALE as f32, y / SCALE as f32), way)
        }))
    }

    /// The top left corner of a figure's tile in art pixels of the world.
    pub fn corner(&self, i: usize, c: &Character) -> (f32, f32) {
        let (x, y) = feet(c, &self.motion(i, c));
        let art = |v: f32, foot: i32| (v.round() - foot as f32) / SCALE as f32;
        (art(x, FEET.0), art(y, FEET.1))
    }

    /// Put the figures of all characters together. Call once per frame, before
    /// `tile`. A figure that looks the same as before is left as it is.
    pub fn compose(&mut self, game: &Game, dummy: impl Fn(usize) -> bool) {
        for (i, c) in game.characters().iter().enumerate() {
            let look = self.look(i, c, dummy(i));
            if self.drawn.get(i).is_some_and(|d| d.look == look) {
                continue;
            }
            if self.drawn.len() <= i {
                // Places are filled in order.
                self.drawn.push(Drawn {
                    look: look.clone(),
                    tile: Canvas::new(SIDE, SIDE),
                    version: 0,
                });
            }
            let mut tile = std::mem::replace(&mut self.drawn[i].tile, Canvas::new(0, 0));
            self.put_together(&look, &mut tile);
            let version = self.drawn[i].version + 1;
            self.drawn[i] = Drawn {
                look,
                tile,
                version,
            };
        }
    }

    /// The figure that `compose` put together, and a number that changes with
    /// it. The number is never 0.
    pub fn tile(&self, i: usize) -> (&Canvas, u32) {
        let drawn = &self.drawn[i];
        (&drawn.tile, drawn.version)
    }

    /// Visit the cells of the world that a figure covers by half or more.
    pub fn cover(&self, i: usize, c: &Character, mut visit: impl FnMut(i32, i32)) {
        // Colours do not matter here.
        let look = self.look(i, c, false);
        let ready = self.drawn.get(i).filter(|d| d.look.covers_as(&look));
        let mut own = None;
        let tile = match ready {
            Some(drawn) => &drawn.tile,
            None => {
                let tile = own.insert(Canvas::new(SIDE, SIDE));
                self.put_together(&look, tile);
                tile
            }
        };
        let (x, y) = feet(c, &self.motion(i, c));
        let (left, top) = (x.round() as i32 - FEET.0, y.round() as i32 - FEET.1);
        // The tile rarely starts at the edge of a cell, so it can touch one more.
        const ACROSS: usize = TILE as usize + 1;
        let (first_x, first_y) = (
            left.div_euclid(PIXELS_PER_CELL),
            top.div_euclid(PIXELS_PER_CELL),
        );
        let (in_x, in_y) = (
            left.rem_euclid(PIXELS_PER_CELL) as usize,
            top.rem_euclid(PIXELS_PER_CELL) as usize,
        );
        let side = PIXELS_PER_CELL as usize;
        let mut count = [[0u8; ACROSS]; ACROSS];
        for (y, line) in tile
            .colour
            .as_chunks::<{ SIDE as usize }>()
            .0
            .iter()
            .enumerate()
        {
            let row = &mut count[(y + in_y) / side];
            for (x, pixel) in line.iter().enumerate() {
                row[(x + in_x) / side] += u8::from(pixel[3] != 0);
            }
        }
        for (y, row) in (first_y..).zip(&count) {
            for (x, &n) in (first_x..).zip(row) {
                if usize::from(n) >= side * side / 2 {
                    visit(x, y);
                }
            }
        }
    }

    /// Draw a character with its feet at `FEET`. `dummy` gives it the colours
    /// of a practice target.
    pub fn draw(&self, i: usize, c: &Character, dummy: bool, to: &mut Canvas) {
        self.put_together(&self.look(i, c, dummy), to);
    }

    fn look(&self, i: usize, c: &Character, dummy: bool) -> Look {
        let m = self.motion(i, c);
        let pose = self.pose(c, &m);
        let near = self.shoulder(c, &m, &pose);
        let arm = pose
            .arm
            .zip(near)
            .map(|((_, nearest), near)| (nearest, near));
        Look {
            key: pose.key,
            legs: pose.legs,
            arm,
            left: !right(c),
            hand: c.hand,
            loadout: c.loadout,
            dummy,
        }
    }

    fn put_together(&self, look: &Look, to: &mut Canvas) {
        to.colour.fill([0; 4]);
        to.normal.fill([0; 4]);
        let l = &look.loadout;
        // Whoever wears something without a picture still shows.
        let own = self.atlas.colours(l.outfit, l.armour);
        let Some(own) = own.or_else(|| self.atlas.colours(0, 0)) else {
            return;
        };
        let plain = self.atlas.colours(l.outfit, 0);
        let palette = if look.dummy {
            &practice(own, plain.is_some_and(|p| std::ptr::eq(p, own)))
        } else {
            own
        };
        let feet = (to.width / 2, FEET.1 + (to.height - SIDE) / 2);
        let mut put = |key: &str, at: Point, edge: bool| {
            let found = self.atlas.put(to, key, feet, at, look.left, palette, edge);
            debug_assert!(found, "no sprite {key}");
        };
        let weapon = self.weapon(look.hand, l);
        let key = &look.key;
        let braced = look.hand == Hand::Gun && self.atlas.braced(l.ranged);
        // From back to front: far arm, body, jetpack, near arm, weapon.
        let far = self.atlas.joints(key).map(|j| j.far);
        if let (Some((nearest, near)), Some(far)) = (look.arm, far) {
            if braced {
                put(&format!("brace/aim/{nearest}"), near, false);
            } else {
                put(&format!("off/{}", look.legs), far, false);
            }
            put(&format!("body/{key}"), (0.0, 0.0), false);
            if self.atlas.pack(l.outfit) {
                put(&format!("pack/{key}"), (0.0, 0.0), false);
            }
            put(&format!("arm/aim/{nearest}"), near, true);
            if let Some(weapon) = weapon {
                put(&format!("{weapon}/aim/{nearest}"), near, true);
            }
        } else {
            put(&format!("body/{key}"), (0.0, 0.0), false);
            if self.atlas.pack(l.outfit) {
                put(&format!("pack/{key}"), (0.0, 0.0), false);
            }
            if let Some(weapon) = weapon {
                put(&format!("{weapon}/{key}"), (0.0, 0.0), false);
            }
        }
    }
}

/// How far a gun may be moved to meet the bolts, in figure pixels. More only
/// happens for a moment, on the way into a crouch and out of it.
const REACH: f32 = 8.0;
/// How far its muzzle may stay from them.
const BESIDE: f32 = 2.5;
/// Cells that every bolt flies in its first tick.
const FLIGHT: f32 = 6.0;

/// Does the figure face right? The rules keep the side of an attack until the
/// next tick, but a shot right after it already goes the new way.
fn right(c: &Character) -> bool {
    match c.input.aim.0 {
        0 => c.facing_right,
        _ if c.swing.action != Action::Idle => c.facing_right,
        x => x > 0,
    }
}

/// Where bolts start, from the feet, in figure pixels for a figure that faces
/// right.
fn start(c: &Character) -> Point {
    let (x, y) = c.shoulder();
    let (feet_x, feet_y) = feet_units(c);
    let side = if right(c) { 1.0 } else { -1.0 };
    (
        side * (x - feet_x) as f32 / UNITS,
        (y - feet_y) as f32 / UNITS,
    )
}

/// The middle of the feet. On the ground they stand on whole cells.
fn feet_units(c: &Character) -> (i32, i32) {
    let bottom = c.position.1 + c.height() * CELL;
    let bottom = if c.movement.grounded || c.health == 0 {
        bottom.div_euclid(CELL) * CELL
    } else {
        bottom
    };
    (c.position.0 + WIDTH * CELL / 2, bottom)
}

/// The same in figure pixels of the world, with the drop of a dead figure.
fn feet(c: &Character, m: &Motion) -> Point {
    let (x, y) = feet_units(c);
    (x as f32 / UNITS, (y + m.drop) as f32 / UNITS)
}

/// A point of the figure, given from the feet, in figure pixels of the world.
fn place(c: &Character, m: &Motion, at: Point) -> Point {
    let (x, y) = feet(c, m);
    let x = if right(c) { x + at.0 } else { x - at.0 };
    (x, y + at.1)
}

/// Degrees up from level, towards the side the figure faces.
fn angle(c: &Character, m: &Motion) -> f32 {
    // The dummies never aim. Their weapons hang, which also tells them apart.
    if c.input.aim == (0, 0) && m.since_shot > RAISED {
        return if c.movement.low { LOWERED_LOW } else { LOWERED };
    }
    let (x, y) = c.aim();
    let ahead = if right(c) { x } else { -x };
    let angle = (-y as f32).atan2(ahead.max(0) as f32).to_degrees();
    // The other weapon comes up from the hip.
    let swap = f32::from(c.swap_ticks) / f32::from(SWAP_TICKS);
    (angle - 60.0 * swap).clamp(-90.0, 90.0)
}

/// Yellow and red, like a target. Armour keeps its own look.
const TARGET: [(usize, [[u8; 3]; 5], u8); 4] = [
    (
        CLOTH,
        [
            [96, 72, 12],
            [150, 116, 20],
            [206, 164, 34],
            [246, 208, 64],
            [255, 238, 140],
        ],
        0,
    ),
    (
        PANTS,
        [
            [44, 38, 30],
            [68, 58, 44],
            [94, 82, 60],
            [124, 108, 80],
            [156, 138, 104],
        ],
        0,
    ),
    (GLOW, RED, 204),
    (COIL, RED, 204),
];
const RED: [[u8; 3]; 5] = [
    [144, 26, 16],
    [208, 48, 24],
    [255, 80, 40],
    [255, 144, 96],
    [255, 208, 160],
];
/// Places of materials in a palette, in the order of `assets/palettes.txt`.
const CLOTH: usize = 0;
const PANTS: usize = 2;
const GLOW: usize = 4;
const COIL: usize = 6;

/// `bare` is without armour of its own colours.
fn practice(own: &Palette, bare: bool) -> Palette {
    let mut palette = *own;
    for (material, tones, glow) in TARGET {
        if material == CLOTH && !bare {
            continue;
        }
        for (tone, colour) in tones.into_iter().enumerate() {
            palette[material * tones.len() + tone] = (colour, glow);
        }
    }
    palette
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::atlas::Image;
    use game::{Bolt, record::Recording, scene::Description};
    use sim::{Cell, World};
    use std::collections::BTreeSet;

    /// The real places, filled with colour. `main.rs` looks at the real pixels.
    pub(crate) fn runner() -> Runner {
        Runner::new(Atlas::new(|png| {
            let at = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap()) as usize;
            let (width, height) = (at(16), at(20));
            let pixel = |i: usize| [(i % 40) as u8, 128, 128, 255];
            let rgba = (0..width * height).flat_map(pixel).collect();
            Image { width, rgba }
        }))
    }

    fn standing() -> Character {
        let mut c = Character::new((20 * CELL, 20 * CELL), Loadout::default());
        c.movement.grounded = true;
        c.input.aim = (30, -4);
        c
    }

    fn picture(r: &Runner, c: &Character) -> Canvas {
        let mut to = Canvas::new(SIDE, SIDE);
        r.draw(0, c, false, &mut to);
        to
    }

    fn rows(to: &Canvas) -> (i32, i32) {
        let solid = |i: &usize| to.colour[*i][3] != 0;
        let all = 0..to.colour.len();
        let row = |i: usize| i as i32 / to.width;
        (
            row(all.clone().find(solid).unwrap()),
            row(all.rev().find(solid).unwrap()),
        )
    }

    const ATTACKS: &str = include_str!("../../game/tests/fixtures/attacks.rec");
    const MOVEMENT: &str = include_str!("../../game/tests/fixtures/movement.rec");

    /// Plays recordings and then random buttons, and shows every tick.
    fn play(gun: u8, recordings: &[&str], mut check: impl FnMut(&Game, &mut Runner)) {
        let mut inputs = vec![];
        for text in recordings {
            for (n, input) in Recording::decode(text).unwrap().runs {
                inputs.extend(std::iter::repeat_n(input, n as usize));
            }
        }
        let mut random = 7u32;
        let mut next = move |n: u32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 16) % n
        };
        for _ in 0..120 {
            // All buttons but the next outfit and those without a rule.
            let held = next(1 << 8) as u16 & next(1 << 8) as u16;
            let aim = (next(121) as i16 - 60, next(121) as i16 - 60);
            inputs.extend(std::iter::repeat_n(
                Input { held, aim },
                1 + next(24) as usize,
            ));
        }
        let mut game = arena(gun);
        let mut r = runner();
        for input in inputs {
            game.step(input);
            r.tick(&game);
            check(&game, &mut r);
        }
    }

    /// The arena, with this gun for everybody.
    fn arena(gun: u8) -> Game {
        let arena = Game::arena(42);
        let mut world = World::new(320, 180, 42).unwrap();
        for (i, cell) in (0..).zip(arena.world().cells()) {
            world.set(i % 320, i / 320, *cell).unwrap();
        }
        let characters = arena.characters().iter().map(|c| {
            let ranged = gun;
            Character::new(
                c.spawn,
                Loadout {
                    ranged,
                    ..c.loadout
                },
            )
        });
        Game::from_scene(Description {
            characters: characters.collect(),
            ..Description::new(world)
        })
    }

    /// This material from row 80 down, on metal from row 100 down.
    fn over(material: Material) -> Game {
        let mut world = World::new(320, 180, 42).unwrap();
        for (x, y) in (80..180).flat_map(|y| (0..320).map(move |x| (x, y))) {
            let material = if y < 100 { material } else { Material::Alloy };
            world.set(x, y, Cell::new(material)).unwrap();
        }
        Game::without_player(world)
    }

    /// Plays with this gun, draws every new combination of sprites and gives
    /// the moves that were shown.
    fn moves(gun: u8, recordings: &[&str]) -> BTreeSet<String> {
        let (mut names, mut looks) = (BTreeSet::new(), BTreeSet::new());
        let mut large = Canvas::new(3 * SIDE, 3 * SIDE);
        let mut small = Canvas::new(SIDE, SIDE);
        play(gun, recordings, |game, r| {
            let tick = game.world().tick();
            for (i, c) in game.characters().iter().enumerate() {
                let Pose { key, arm, .. } = r.pose(c, &r.motion(i, c));
                names.insert(key.split('/').next().unwrap().to_string());
                if !looks.insert((key.clone(), arm.map(|a| a.1), c.hand == Hand::Gun)) {
                    continue;
                }
                // Drawing stops the test at a missing sprite.
                r.draw(i, c, i > 0, &mut small);
                r.draw(i, c, i > 0, &mut large);
                let solid = |c: &Canvas| c.colour.iter().filter(|p| p[3] != 0).count();
                // A blade that points far back may lose its very end.
                let lost = solid(&large) - solid(&small);
                assert!(lost < 9, "{key} at tick {tick} loses {lost}");
            }
        });
        names
    }

    #[test]
    fn every_action_finds_a_frame_that_fits_its_tile() {
        let mut names = BTreeSet::new();
        // Both guns at once. The moves are the same with each of them.
        std::thread::scope(|s| {
            let runs: Vec<_> = (0..GUNS.len() as u8)
                .map(|gun| {
                    let recordings: &[&str] = if gun == 0 { &[ATTACKS, MOVEMENT] } else { &[] };
                    s.spawn(move || moves(gun, recordings))
                })
                .collect();
            for run in runs {
                names.extend(run.join().unwrap());
            }
        });
        // Nothing in the recordings throws anybody into the air.
        let r = runner();
        let mut c = standing();
        c.movement.grounded = false;
        let mut m = Motion::new(&c);
        for ticks in AIRBORNE + 1..60 {
            (m.since_hit, m.flew) = (ticks, ticks);
            let key = r.pose(&c, &m).key;
            assert!(r.atlas.has(&format!("body/{key}")), "{key}");
            names.insert(key.split('/').next().unwrap().to_string());
        }
        let all = [
            "crouch", "cut", "dead1", "dead2", "dead3", "duck", "fall", "flung", "hurt", "hurt1",
            "hurt2", "idle", "jet", "jump", "kick", "lowkick", "lowslash", "ready", "run",
            "stance", "swim", "walk",
        ];
        let missed: Vec<_> = all.iter().filter(|n| !names.contains(**n)).collect();
        assert!(missed.is_empty(), "never shown: {missed:?}");
    }

    #[test]
    fn a_kept_figure_is_the_same_as_a_new_one() {
        let mut fresh = Canvas::new(SIDE, SIDE);
        let (mut frames, mut kept) = (0, 0);
        play(0, &[ATTACKS], |game, r| {
            let tick = game.world().tick();
            let old: Vec<_> = r.drawn.iter().map(|d| d.version).collect();
            r.compose(game, |i| i > 0);
            for (i, c) in game.characters().iter().enumerate() {
                let (tile, version) = r.tile(i);
                frames += 1;
                kept += usize::from(old.get(i) == Some(&version));
                if !(tick + i as u64).is_multiple_of(5) {
                    continue;
                }
                r.draw(i, c, i > 0, &mut fresh);
                assert!(tile.colour == fresh.colour, "{i} at tick {tick}");
                assert!(tile.normal == fresh.normal, "{i} at tick {tick}");
                // Count its pixels in each cell of the world the slow way.
                let (x, y) = feet(c, &r.motion(i, c));
                let (left, top) = (x.round() as i32 - FEET.0, y.round() as i32 - FEET.1);
                let mut count = std::collections::BTreeMap::new();
                for (at, _) in fresh.colour.iter().enumerate().filter(|(_, p)| p[3] != 0) {
                    let (x, y) = (left + at as i32 % SIDE, top + at as i32 / SIDE);
                    let cell = |v: i32| v.div_euclid(PIXELS_PER_CELL);
                    *count.entry((cell(y), cell(x))).or_insert(0) += 1;
                }
                let want: Vec<_> = count.iter().filter(|c| *c.1 >= 8).map(|c| *c.0).collect();
                let mut seen = vec![];
                r.cover(i, c, |x, y| seen.push((y, x)));
                assert_eq!(seen, want, "{i} at tick {tick}");
            }
        });
        assert!(kept * 2 > frames, "{kept} of {frames} kept");
    }

    #[test]
    fn figure_and_body_share_the_row_of_the_feet() {
        let r = runner();
        for low in [false, true] {
            for hand in [Hand::Gun, Hand::Sword] {
                let mut c = standing();
                (c.movement.low, c.hand) = (low, hand);
                assert_eq!(rows(&picture(&r, &c)).1, FEET.1 - 1, "low {low} {hand:?}");
                let (x, y) = r.corner(0, &c);
                let cells = (20.0 + 3.0, (20 + c.height()) as f32);
                let foot = (
                    x + (FEET.0 / SCALE as i32) as f32,
                    y + (FEET.1 / SCALE as i32) as f32,
                );
                assert_eq!(foot, (2.0 * cells.0, 2.0 * cells.1));
            }
        }
        // While it moves it may lift its feet, but never sinks into the floor.
        play(0, &[MOVEMENT], |game, r| {
            let c = &game.characters()[0];
            if c.movement.grounded && c.health != 0 && game.world().tick() % 5 == 0 {
                let lowest = rows(&picture(r, c)).1;
                let key = r.pose(c, &r.motion(0, c)).key;
                // The tip of a blade or a hanging arm may, and a gun that
                // points at the floor.
                let arm = r.pose(c, &r.motion(0, c)).arm.map(|(angle, _)| angle);
                let steep = if c.movement.low { -45.0 } else { LOWERED };
                if c.hand == Hand::Gun && arm.is_some_and(|a| a >= steep) {
                    assert!((FEET.1 - 6..=FEET.1).contains(&lowest), "{key} {lowest}");
                }
            }
        });
    }

    /// The place where a bolt is first seen, after one tick of flight.
    fn new_bolts(game: &Game) -> impl Iterator<Item = &Bolt> {
        let tick = game.world().tick();
        let bolts = game.bolts().iter().flatten();
        bolts.filter(move |b| b.owner == 0 && b.fired_at + 1 == tick)
    }

    #[test]
    fn the_muzzle_meets_the_start_of_the_bolt() {
        let mut shots = BTreeSet::new();
        let mut count = 0;
        play(0, &[ATTACKS, MOVEMENT], |game, r| {
            let c = &game.characters()[0];
            // The middle one of a fan flies along the aim. Skip a volley that
            // has already hit something.
            let bolts: Vec<_> = new_bolts(game).collect();
            let Some(bolt) = bolts.get(bolts.len() / 2) else {
                return;
            };
            let pellets = usize::from(GUNS[usize::from(bolt.gun)].pellets);
            if bolts.len() != pellets || pellets % 2 == 0 || c.health == 0 {
                return;
            }
            let ((x, y), _) = r.muzzle(0, c).expect("a gun that fires aims");
            let off = (x - cells(bolt.position.0)).hypot(y - cells(bolt.position.1));
            let key = r.pose(c, &r.motion(0, c)).key;
            assert!(off <= 1.0, "{key} at {}: {off}", game.world().tick());
            shots.insert(key.split('/').next().unwrap().to_string());
            count += 1;
        });
        assert!(count >= 15 && shots.len() >= 5, "{count} {shots:?}");
    }

    #[test]
    fn the_flash_stays_at_the_gun_while_it_kicks_back() {
        let mut r = runner();
        let mut c = standing();
        c.input.aim = (60, -c.shoulder_rows() as i16);
        r.motions = vec![Motion::new(&c)];
        let mut tips = BTreeSet::new();
        for since in 0..=RECOIL {
            r.motions[0].since_shot = since;
            let tile = picture(&r, &c);
            let solid = tile.colour.iter().enumerate().filter(|(_, p)| p[3] != 0);
            let tip = solid.map(|(i, _)| i as i32 % SIDE + 1).max().unwrap();
            let ((x, _), _) = r.muzzle(0, &c).unwrap();
            let muzzle = x * PIXELS_PER_CELL as f32 - feet(&c, &r.motions[0]).0;
            let off = (tip - FEET.0) as f32 - muzzle;
            assert!(off.abs() <= 1.5, "{off} after {since} ticks");
            tips.insert(tip);
        }
        assert!(tips.len() > 3, "it kicks back: {tips:?}");
    }

    #[test]
    fn the_gun_is_held_below_the_visor() {
        let r = runner();
        for low in [false, true] {
            let mut c = standing();
            c.movement.low = low;
            c.input.aim = (60, -c.shoulder_rows() as i16);
            let key = r.pose(&c, &r.motion(0, &c)).key;
            let head = r.atlas.joints(&key).unwrap().head.1 / PIXELS_PER_CELL as f32;
            let ((_, y), way) = r.muzzle(0, &c).unwrap();
            let feet = (20 + c.height()) as f32;
            assert_eq!(way, (1.0, 0.0));
            assert!(y - feet > head + 0.5, "low {low}: {} {head}", y - feet);
        }
    }

    #[test]
    fn left_is_the_mirror_image() {
        let r = runner();
        for action in [Action::Idle, Action::Blade, Action::Kick] {
            let mut c = standing();
            c.hand = if action == Action::Blade {
                Hand::Sword
            } else {
                Hand::Gun
            };
            c.swing.action = action;
            c.swing.aim = (30, -4);
            let one = picture(&r, &c);
            (c.facing_right, c.input.aim.0, c.swing.aim.0) = (false, -30, -30);
            let two = picture(&r, &c);
            for (a, b) in one
                .colour
                .chunks(SIDE as usize)
                .zip(two.colour.chunks(SIDE as usize))
            {
                assert!(a.iter().eq(b.iter().rev()), "{action:?}");
            }
        }
    }

    #[test]
    fn a_dead_figure_drops_and_lies_until_it_respawns() {
        let r = runner();
        for (material, floor) in [(Material::Regolith, 80), (Material::Coolant, 100)] {
            let game = over(material);
            let mut c = Character::new((150 * CELL, 50 * CELL), Loadout::default());
            let mut m = Motion::new(&c);
            (c.health, c.movement.grounded) = (0, false);
            let mut last = 62.0;
            for tick in 1..60 {
                m.tick(&game, &c);
                let feet = feet(&c, &m).1 / PIXELS_PER_CELL as f32;
                assert!((last..=floor as f32).contains(&feet), "{material:?} {tick}");
                last = feet;
                let fall = r.pose(&c, &m).key;
                assert!(fall.starts_with("dead"), "{fall}");
            }
            // It sinks slowly, and is still on its way.
            if material == Material::Regolith {
                assert_eq!(last, floor as f32);
            } else {
                assert!((82.0..100.0).contains(&last), "{last}");
            }
            let lying = r.pose(&c, &m).key;
            m.tick(&game, &c);
            assert_eq!(lying, r.pose(&c, &m).key, "it lies still");
            c.health = game::FULL_HEALTH;
            m.tick(&game, &c);
            assert_eq!((m.drop, m.dead, m.hits), (0, 0, 0));
            assert!(!r.pose(&c, &m).key.starts_with("dead"));
        }
    }

    #[test]
    fn a_missing_picture_is_named_and_leaves_the_rest() {
        let r = runner();
        let mut c = standing();
        assert!(r.missing(&c).is_empty());
        c.loadout = Loadout {
            ranged: 200,
            melee: 201,
            outfit: 202,
            armour: 203,
        };
        let unknown = [
            "Unknown gun",
            "Unknown blade",
            "Unknown outfit",
            "Unknown armour",
        ];
        assert_eq!(r.missing(&c), unknown);
        for hand in [Hand::Gun, Hand::Sword] {
            c.hand = hand;
            for action in [Action::Idle, Action::Blade, Action::Kick] {
                c.swing.action = action;
                let solid = picture(&r, &c).colour.iter().filter(|p| p[3] != 0).count();
                assert!(solid > 400, "{hand:?} {action:?}");
            }
            c.swing.action = Action::Idle;
            assert!(r.muzzle(0, &c).is_none());
        }
    }

    #[test]
    fn only_a_jetpack_that_burns_has_flames() {
        let r = runner();
        let mut c = standing();
        assert!(r.jet(0, &c).is_none());
        c.movement.jet = true;
        for right in [true, false] {
            (c.facing_right, c.input.aim.0) = (right, if right { 30 } else { -30 });
            let [one, two] = r.jet(0, &c).unwrap();
            for ((x, y), way) in [one, two] {
                // On the back, above the legs, and away from them.
                let from = (x - 46.0) * if right { 1.0 } else { -1.0 };
                assert!((-6.0..2.0).contains(&from), "{from}");
                assert!((44.0..52.0).contains(&y), "{y}");
                assert!(way.1 > 0.7 && (way.0 < 0.0) == right, "{way:?}");
            }
        }
        // An outfit without a jetpack in its picture.
        c.loadout.outfit = 200;
        assert!(r.jet(0, &c).is_none());
    }

    #[test]
    fn a_dummy_differs_in_colour_and_in_how_it_holds_its_gun() {
        let r = runner();
        let mut c = standing();
        let mut to = Canvas::new(SIDE, SIDE);
        r.draw(0, &c, true, &mut to);
        assert_ne!(to.colour, picture(&r, &c).colour);
        let way = |c: &Character| r.muzzle(0, c).unwrap().1;
        assert!(way(&c).1.abs() < 0.2);
        c.input.aim = (0, 0);
        assert!(way(&c).1 > 0.7);
    }
}
