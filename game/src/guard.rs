//! Guards. They see by the rules' light, hear what the player does and press
//! the same buttons as the player. See docs/epic-4.md.
//!
//! A guard reads the game only through what `Game` shows to everyone, and what
//! it learns has to pass one of these: a clear line inside its view, a clear line
//! to a lamp that bursts, a noise near enough, or a blow. Nothing else may set `suspicion` or
//! `target`.
use crate::{
    CELL, Character, Game, HEIGHT, Input, LOW, MAX_CHARACTERS, WIDTH, digest::feed, light,
};
use sim::{Material::*, World};

/// Cells at which a standing body is noticed for sure, in full dark and light.
const NEAR: i32 = 34;
const FAR: i32 = 240;
/// Sight in the middle zone reaches twice as far, but at least this far.
const VAGUE: i32 = 80;
/// A crouching body is noticed at this percentage of the distance.
const LOW_SEEN: i32 = 65;
/// Light behind someone counts this much, in percent, as light on them.
const OUTLINE: i32 = 60;
/// Faster than this, in 1/256 cell, catches the eye.
const MOVING: i32 = 100;
/// A guard feels someone this close on any side, in cells.
const TOUCH: i32 = 5;

/// Suspicion that makes a guard come to look, and that makes it certain.
pub const CURIOUS: u16 = 350;
pub const FULL: u16 = 1000;
/// The middle zone and noises never give more than this.
const DOUBT: u16 = 600;
/// What a shot nearby, a bursting lamp or a blow gives at once.
const ALARM: u16 = 500;

/// Ticks of sure sight before a shot. Without them an alert guard shoots in the
/// very tick the player comes round a corner, and no hint could help.
pub const AIMS: u8 = 18;
/// Ticks until a calm guard turns to what startled it.
const STARTLED: u8 = 15;
/// Ticks without a hint before suspicion falls, and ticks at a goal before it
/// turns round.
const PATIENCE: u8 = 60;
const LOOKS: u8 = 80;
/// Ticks against an obstacle before a calm guard gives up its way, and how far
/// it then walks to the other side.
const STUCK: u8 = 60;
const STROLL: i32 = 40;

/// How far the player is heard, in cells, walls or not.
const SHOT: i32 = 55;
const JET: i32 = 40;
const LANDING: i32 = 30;
const STEPS: i32 = 24;
const SOFT_LANDING: i32 = 12;
/// Ticks between two steps, or two moments of the jet, that a guard notes.
const EVERY: u8 = 16;

/// The player's torch reaches this far for a guard who sees where it ends.
const BEAM: i32 = 90;
/// How far back along a bolt's way a guard looks for whoever shot it.
const LOOK_BACK: i32 = 40;

/// Ticks between two steps of a guard that walks or runs.
const WALK_STEP: u8 = 24;
const RUN_STEP: u8 = 13;

#[repr(u8)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm = 0,
    Curious = 1,
    Alert = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseKind {
    Walk,
    Run,
    /// The guard became curious or alert.
    Voice(Mood),
}

/// Something a guard did that can be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noise {
    pub character: u8,
    /// Its feet, in cells.
    pub at: (i32, i32),
    pub kind: NoiseKind,
}

/// What a guard knows and wants. Its body is an ordinary character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    /// Index of its body, never the player's 0.
    pub character: u8,
    /// Ends of the patrol, then how far it may chase, as left edges in cells.
    /// With equal ends it stays at its post. Both change if it cannot get back.
    pub patrol: (i32, i32),
    pub leash: (i32, i32),
    /// The side it looks to at first and at its post.
    pub looks_right: bool,
    pub mood: Mood,
    /// 0 to 1,000.
    pub suspicion: u16,
    /// Where it last noticed something, in cells.
    pub target: i32,
    /// A clear line to some part of the player, within its view and range, so
    /// it could notice them now.
    pub watching: bool,
    /// Ticks of sure sight without a break.
    pub aiming: u8,
    /// Ticks at its goal since it last noticed something.
    pub(crate) wait: u8,
    /// Ticks for which something has blocked its way.
    pub(crate) stuck: u8,
    /// Ticks without a hint of the player.
    pub(crate) unseen: u8,
    /// Ticks until it turns to what startled it.
    pub(crate) startled: u8,
    /// Ticks until it notes the player's next step.
    pub(crate) hush: u8,
    /// Ticks until its own next step is heard.
    pub(crate) stride: u8,
}

#[derive(Default)]
pub(crate) struct State {
    pub list: Box<[Guard]>,
    pub noises: Vec<Noise>,
}
impl State {
    pub fn new(list: Vec<Guard>) -> Self {
        Self {
            // A step and a voice each, so no tick allocates.
            noises: Vec::with_capacity(2 * list.len()),
            list: list.into_boxed_slice(),
        }
    }
}

/// Head, middle and shins of a body, in cells.
pub(crate) fn points(c: &Character) -> [(i32, i32); 3] {
    let x = c.position.0.div_euclid(CELL) + WIDTH / 2;
    let y = c.position.1.div_euclid(CELL);
    let h = c.height();
    [(x, y + 2), (x, y + h / 2), (x, y + h - 2)]
}
/// The eyes are at the shoulder, where shots start.
fn eye(c: &Character) -> (i32, i32) {
    points(c)[0]
}
fn feet(c: &Character) -> (i32, i32) {
    (eye(c).0, c.position.1.div_euclid(CELL) + c.height())
}
fn distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    ((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)).isqrt()
}
fn side(right: bool) -> i32 {
    if right { 1 } else { -1 }
}

/// Metal, dust and the end of the world.
fn opaque(w: &World, x: i32, y: i32) -> bool {
    w.get(x as u32, y as u32)
        .is_none_or(|c| matches!(c.material, Alloy | Regolith))
}
/// The last open cell on the straight way from `a` to `b`, or `b`. The ends are
/// not looked at.
fn walk(w: &World, a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut error, mut at) = (dx + dy, a);
    while at != b {
        let last = at;
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            at.0 += sx;
        }
        if twice <= dx {
            error += dx;
            at.1 += sy;
        }
        if at != b && opaque(w, at.0, at.1) {
            return last;
        }
    }
    b
}
fn clear(w: &World, a: (i32, i32), b: (i32, i32)) -> bool {
    walk(w, a, b) == b
}
/// Inside the view: about 26 degrees up and down from level.
fn ahead(right: bool, from: (i32, i32), to: (i32, i32)) -> bool {
    let along = (to.0 - from.0) * side(right);
    along > 0 && (to.1 - from.1).abs() * 2 <= along
}

/// Sure and vague sight in cells of a body this visible, 0 to 255.
fn reach(visible: u8, low: bool) -> (i32, i32) {
    let percent = if low { LOW_SEEN } else { 100 };
    let sure = (NEAR + (FAR - NEAR) * i32::from(visible) / 255) * percent / 100;
    let vague = (2 * sure).max(VAGUE * percent / 100).min(FAR);
    (sure, vague)
}

/// How visible the player is from `eye`: the light on the body, or the light
/// right behind it, against which a dark shape stands out.
fn seen(game: &Game, eye: (i32, i32)) -> u8 {
    let body = points(&game.characters[0])[1];
    let d = distance(eye, body).max(1);
    let behind = |far: i32| {
        let along = |body: i32, eye: i32| body + (body - eye) * far / d;
        (along(body.0, eye.0), along(body.1, eye.1))
    };
    let open = distance(body, walk(&game.world, body, behind(42)));
    let brightest = (6..=open)
        .step_by(4)
        .map(behind)
        .map(|(x, y)| light::meter(game.light_at(2 * x, 2 * y)))
        .max()
        .unwrap_or(0);
    let outline = i32::from(brightest) * OUTLINE / 100;
    game.visibility(0).max(outline as u8)
}

/// Where the beam of the player's torch meets a wall or dust, in cells.
fn beam_end(game: &Game) -> Option<(i32, i32)> {
    let you = &game.characters[0];
    if !you.torch || you.health == 0 {
        return None;
    }
    let (from, (x, y)) = (eye(you), you.aim());
    let long = distance((x, y), (0, 0)).max(1);
    let to = (from.0 + x * BEAM / long, from.1 + y * BEAM / long);
    let end = walk(&game.world, from, to);
    (end != to).then_some(end)
}

impl Guard {
    pub fn new(character: u8, patrol: (i32, i32), leash: (i32, i32)) -> Self {
        Self {
            character,
            patrol,
            leash,
            looks_right: false,
            mood: Mood::Calm,
            suspicion: 0,
            target: patrol.0,
            watching: false,
            aiming: 0,
            wait: 0,
            stuck: 0,
            unseen: 0,
            startled: 0,
            hush: 0,
            stride: 0,
        }
    }

    /// Something was noticed at column `x`. Never lowers the suspicion.
    fn notice(&mut self, x: i32, gain: u16, limit: u16) {
        let more = (self.suspicion + gain).min(limit);
        self.suspicion = self.suspicion.max(more);
        self.target = x;
        self.unseen = 0;
    }
    /// A shot nearby, a bursting lamp or a blow. A calm guard starts before it
    /// turns.
    pub(crate) fn alarm(&mut self, x: i32) {
        if self.mood == Mood::Calm && self.startled == 0 {
            self.startled = STARTLED;
        }
        self.suspicion = self.suspicion.max(ALARM);
        self.notice(x, 0, 0);
    }
    /// Hit by a bolt that flew this way. It feels the side the bolt came from
    /// and not how far, unless it already looks for someone there.
    pub(crate) fn shot(&mut self, body: &Character, way: i32) {
        let x = eye(body).0;
        let known = self.suspicion > 0 && (self.target - x) * way < 0;
        self.alarm(if known {
            self.target
        } else {
            x - way.signum() * LOOK_BACK
        });
        // The next glimpse makes it certain.
        self.suspicion = self.suspicion.max(FULL - 1);
    }
    /// Points that a blade held at `from`, in 1/256 cell, takes from this guard.
    pub(crate) fn blade(&self, body: &Character, from: i32) -> u16 {
        let to = from - body.centre().0;
        let front = to == 0 || (to > 0) == body.facing_right;
        match self.mood {
            Mood::Curious | Mood::Alert if front => 20,
            Mood::Alert => 35,
            // Enough through any armour.
            Mood::Calm | Mood::Curious => 1000,
        }
    }
    /// Back to where a guard starts, except for its walk.
    fn forget(&mut self) {
        *self = Self {
            looks_right: self.looks_right,
            wait: self.wait,
            stride: self.stride,
            ..Self::new(self.character, self.patrol, self.leash)
        };
    }

    /// Look, decide and press keys.
    fn think(&mut self, game: &Game, beam: Option<(i32, i32)>) -> Input {
        let w = &game.world;
        let me = &game.characters[usize::from(self.character)];
        let right = me.facing_right;
        let eye = eye(me);
        if let Some(end) = beam
            && ahead(right, eye, end)
            && distance(eye, end) <= FAR
            && clear(w, eye, end)
        {
            self.notice(end.0, 8, DOUBT);
        }
        let part = self.watch(game, eye, right);
        self.mood = match self.mood {
            _ if self.suspicion == FULL => Mood::Alert,
            Mood::Alert if self.suspicion > DOUBT => Mood::Alert,
            Mood::Calm if self.suspicion < CURIOUS => Mood::Calm,
            _ if self.suspicion < 60 => Mood::Calm,
            _ => Mood::Curious,
        };

        let (right, mut held, there) = self.go(me);
        if self.ducks(w, me, right, there) {
            held |= Input::DOWN;
        }
        // Switch on a press, so let go of the button first.
        if me.torch != (self.mood != Mood::Calm) && me.input.held & Input::TORCH == 0 {
            held |= Input::TORCH;
        }
        let mut aim = (60 * side(right) as i16, 0);
        if self.mood == Mood::Alert
            && let Some(to) = part
        {
            aim = (
                (to.0 - eye.0) as i16,
                (to.1 - eye.1 - me.shoulder_rows()) as i16,
            );
            // The gun counts down once more before it fires.
            if self.aiming > AIMS && me.gun_cooldown <= 1 {
                held |= Input::ATTACK;
            }
        }
        Input { held, aim }
    }

    /// Look for the player. Gives the part of the body in sure sight to aim at,
    /// the middle first.
    fn watch(&mut self, game: &Game, eye: (i32, i32), right: bool) -> Option<(i32, i32)> {
        let you = &game.characters[0];
        let low = you.movement.low;
        let visible = seen(game, eye);
        let (sure, vague) = reach(visible, low);
        let far = |&p: &(i32, i32)| distance(eye, p);
        let [head, middle, shins] = points(you);
        let parts = [middle, head, shins].map(|p| {
            let view = ahead(right, eye, p) || far(&p) <= TOUCH;
            (you.health > 0 && view && far(&p) <= vague && clear(&game.world, eye, p)).then_some(p)
        });
        let nearest = parts.iter().flatten().map(far).min();
        self.watching = nearest.is_some();
        if let Some(d) = nearest.filter(|&d| d <= sure) {
            // Slow at the edge of sight, a quarter of a second up close. Slower
            // than this and a sprint through full light ends in a quiet kill.
            self.notice(head.0, (10 + 60 * (sure - d) / sure) as u16, FULL);
            self.aiming = self.aiming.saturating_add(1);
            return parts.into_iter().flatten().find(|p| far(p) <= sure);
        }
        self.aiming = 0;
        // Further out only movement and full light catch the eye, and slowly.
        let moving = you.velocity.0.abs().max(you.velocity.1.abs()) > MOVING;
        let hint = u16::from(moving) * 4 + u16::from(visible >= light::LIT);
        let hint = if low { hint / 2 } else { hint };
        if self.watching && hint > 0 {
            self.notice(head.0, hint, DOUBT);
        } else {
            self.unseen = self.unseen.saturating_add(1);
            if self.unseen > PATIENCE {
                self.suspicion = self.suspicion.saturating_sub(3);
            }
        }
        None
    }

    /// Where to: the side it looks to, the keys for that and whether it is there.
    fn go(&mut self, me: &Character) -> (bool, u16, bool) {
        let right = me.facing_right;
        let sees = self.aiming > 0;
        let x = me.position.0.div_euclid(CELL);
        // A calm walk only. Whoever hunts pushes on until it gives up.
        self.stuck = if self.stuck > 0 && self.mood == Mood::Calm && me.velocity.0 == 0 {
            self.stuck
        } else {
            0
        };
        if self.stuck > STUCK {
            self.stuck = 0;
            self.settle(x, right);
            return (!right, 0, false);
        }
        let (goal, pace) = match self.mood {
            Mood::Calm if right => (self.patrol.1, 96),
            Mood::Calm => (self.patrol.0, 96),
            Mood::Curious => (self.target - WIDTH / 2, 150),
            // Close in, but keep a distance to shoot from.
            Mood::Alert if sees && (self.target - x).abs() < 35 => (x, 0),
            Mood::Alert => (self.target - WIDTH / 2, 230),
        };
        let goal = goal.clamp(self.leash.0, self.leash.1);
        let there = (goal - x).abs() <= 2;
        self.startled = self.startled.saturating_sub(1);
        if self.startled > 0 {
            self.wait = 0;
            return (right, 0, there);
        }
        // Noticed in this tick, or after its last look.
        if self.unseen <= 1 {
            self.wait = 0;
        }
        if !there {
            self.wait = 0;
            self.stuck += 1;
            let right = goal > x;
            let key = if right { Input::RIGHT } else { Input::LEFT };
            let slow = me.velocity.0.abs() < pace;
            return (right, if slow { key } else { 0 }, false);
        }
        if sees {
            return (self.target >= x + WIDTH / 2, 0, true);
        }
        if self.mood == Mood::Calm && self.patrol.0 == self.patrol.1 {
            return (self.looks_right, 0, true);
        }
        self.wait += 1;
        // First to what it noticed, which can be beyond its leash.
        let to = self.target - (x + WIDTH / 2);
        if self.wait == 1 && self.mood != Mood::Calm && to.abs() > WIDTH / 2 {
            return (to > 0, 0, true);
        }
        if self.wait >= LOOKS {
            self.wait = 1;
            return (!right, 0, true);
        }
        (right, 0, true)
    }

    /// Something blocks the way on this side of `x`, such as the ledge it
    /// dropped from. Patrol from here to the other side.
    fn settle(&mut self, x: i32, right: bool) {
        self.leash = (self.leash.0.min(x), self.leash.1.max(x));
        let (from, to) = self.patrol;
        self.patrol = if right {
            (if from < x { from } else { x - STROLL }, x)
        } else {
            (x, if to > x { to } else { x + STROLL })
        };
        let within = |x: i32| x.clamp(self.leash.0, self.leash.1);
        self.patrol = (within(self.patrol.0), within(self.patrol.1));
    }

    /// Crouch where it helps: to look into a low gap right ahead of its goal, or
    /// behind low cover between two shots.
    fn ducks(&self, w: &World, me: &Character, right: bool, there: bool) -> bool {
        let (x, feet) = feet(me);
        // Is nothing in the way that far ahead of the eyes of a body this tall?
        let open = |tall: i32, far: i32| {
            let y = feet - tall + 2;
            clear(w, (x, y), (x + side(right) * far, y))
        };
        match self.mood {
            Mood::Calm => false,
            Mood::Curious => there && !open(HEIGHT, 16) && open(LOW, 30),
            Mood::Alert => me.gun_cooldown > 12 && !open(LOW, 10) && open(HEIGHT, 30),
        }
    }
}

/// First in the tick. Choose the input of everyone but the player. Characters
/// without a guard are dummies and get none. Bit i of the result is set if the
/// guard of character i became more suspicious in mood.
///
/// Nothing here allocates. This counts the heap calls of 600 ticks with seven
/// guards who see, hear, shoot, talk and die.
///
/// ```standalone_crate
/// use game::{Character, Game, Guard, Input, Lamp, items, scene};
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
/// scene.characters.truncate(1);
/// for i in 1..8 {
///     let x = 145 + 9 * i32::from(i);
///     let spawn = (x * 256, 142 * 256);
///     scene.characters.push(Character::new(spawn, items::GUARD));
///     scene.guards.push(Guard::new(i, (x - 5, x + 5), (150, 215)));
/// }
/// scene.characters[0].position = (152 * 256, 142 * 256);
/// scene.lamps.push(Lamp { id: 99, area: [340, 290, 344, 294], ..scene.lamps[0] });
/// let mut game = Game::from_scene(scene);
///
/// // The counter works.
/// CALLS.store(0, Relaxed);
/// drop(std::hint::black_box(vec![0u8; 9]));
/// assert_eq!(CALLS.swap(0, Relaxed), 2);
/// let (mut most, mut bolts, mut dead) = (0, 0, 0);
/// for tick in 0..600 {
///     let held = if tick < 4 { Input::TORCH } else { Input::ATTACK };
///     game.step(Input { held, aim: (30, -4) });
///     most = most.max(game.noises().len());
///     bolts += game.bolts().iter().flatten().filter(|b| b.owner > 0).count();
///     dead += game.characters().iter().filter(|c| c.health == 0).count();
/// }
/// assert_eq!(CALLS.load(Relaxed), 0);
/// assert!(most > 0 && bolts > 0 && dead > 0 && game.lamp_broken(99));
/// ```
pub(crate) fn step(game: &mut Game) -> u8 {
    let beam = beam_end(game);
    let mut inputs = [Input::default(); MAX_CHARACTERS];
    let mut rose = 0;
    for i in 0..game.guards.list.len() {
        let mut guard = game.guards.list[i];
        let id = usize::from(guard.character);
        if game.characters[id].health == 0 {
            continue;
        }
        let was = guard.mood;
        inputs[id] = guard.think(game, beam);
        rose |= u8::from(guard.mood as u8 > was as u8) << id;
        game.guards.list[i] = guard;
    }
    for (c, input) in game.characters.iter_mut().zip(inputs).skip(1) {
        c.pressed = input.held & !c.input.held;
        c.input = input;
        // A shot that found no room is not made up for once the player is gone.
        c.acted();
    }
    rose
}

/// After the shots. What the player did is heard through walls. `falling` is
/// its downward speed before it moved, 0 on the ground, and bit 0 of `fired`
/// marks its shot. Guards know the sound of their own guns.
pub(crate) fn hear(game: &mut Game, falling: i32, fired: u8) {
    let you = &game.characters[0];
    let (shoulder, feet, m) = (eye(you), feet(you), &you.movement);
    let landed = falling > 300 && m.grounded;
    let radius = if landed {
        if m.low { SOFT_LANDING } else { LANDING }
    } else if m.jet {
        JET
    } else if m.grounded && !m.low && you.velocity.0.abs() > 200 {
        STEPS
    } else {
        // Nobody is this near.
        -1
    };
    let alive = you.health > 0;
    for g in &mut game.guards.list {
        g.hush = g.hush.saturating_sub(1);
        let me = &game.characters[usize::from(g.character)];
        if !alive || me.health == 0 {
            continue;
        }
        if (landed || g.hush == 0) && distance(eye(me), feet) <= radius {
            g.hush = EVERY;
            g.notice(feet.0, 70, DOUBT);
        }
        if fired & 1 != 0 && distance(eye(me), shoulder) <= SHOT {
            g.alarm(shoulder.0);
        }
    }
}

/// A lamp burst at this cell. Whoever has a clear line to it notices, whichever
/// way it looks: the light around it goes out. A lamp that dust covers does so
/// slowly and is not noticed. An alert guard has something better to look for.
pub(crate) fn startle(
    world: &World,
    characters: &[Character],
    guards: &mut [Guard],
    at: (i32, i32),
) {
    for g in guards {
        let me = &characters[usize::from(g.character)];
        let eye = eye(me);
        if g.mood != Mood::Alert
            && me.health > 0
            && distance(eye, at) <= FAR
            && clear(world, eye, at)
        {
            g.alarm(at.0);
        }
    }
}

/// After deaths. Forget where one ends the hunt, then list the noises of this
/// tick. `rose` comes from [`step`].
pub(crate) fn finish(game: &mut Game, rose: u8) {
    let State { list, noises } = &mut game.guards;
    noises.clear();
    let hunted = game.characters[0].health > 0;
    for g in list {
        let bit = 1 << g.character;
        let me = &game.characters[usize::from(g.character)];
        if !hunted || me.health == 0 {
            g.forget();
        }
        if me.health == 0 {
            continue;
        }
        let mut say = |kind| {
            noises.push(Noise {
                character: g.character,
                at: feet(me),
                kind,
            });
        };
        g.stride = g.stride.saturating_sub(1);
        let speed = me.velocity.0.abs();
        if g.stride == 0 && me.movement.grounded && !me.movement.low && speed >= 40 {
            let (kind, pause) = if speed > 180 {
                (NoiseKind::Run, RUN_STEP)
            } else {
                (NoiseKind::Walk, WALK_STEP)
            };
            g.stride = pause;
            say(kind);
        }
        if rose & bit != 0 && g.mood != Mood::Calm {
            say(NoiseKind::Voice(g.mood));
        }
    }
}

/// Without guards only their number, so other games keep their digest.
pub(crate) fn digest(state: &State, to: &mut impl FnMut(&[u8])) {
    let State { list, noises } = state;
    feed!(to; list.len() as u16);
    if list.is_empty() {
        return;
    }
    for &guard in list {
        let Guard {
            character,
            patrol,
            leash,
            looks_right,
            mood,
            suspicion,
            target,
            watching,
            aiming,
            wait,
            stuck,
            unseen,
            startled,
            hush,
            stride,
        } = guard;
        feed!(to; character, patrol.0, patrol.1, leash.0, leash.1, looks_right as u8);
        feed!(to; mood as u8, suspicion, target, watching as u8, aiming);
        feed!(to; wait, stuck, unseen, startled, hush, stride);
    }
    feed!(to; noises.len() as u16);
    for &Noise {
        character,
        at,
        kind,
    } in noises
    {
        let kind = match kind {
            NoiseKind::Walk => 0,
            NoiseKind::Run => 1,
            NoiseKind::Voice(mood) => 2 + mood as u8,
        };
        feed!(to; character, at.0, at.1, kind);
    }
}

impl Game {
    pub fn guards(&self) -> &[Guard] {
        &self.guards.list
    }
    /// What can be heard of the guards in the last tick.
    pub fn noises(&self) -> &[Noise] {
        &self.guards.noises
    }
    /// How far this guard notices the player for sure and vaguely, in cells, in
    /// the light of the last tick. It says nothing about walls or the view.
    pub fn guard_sight(&self, guard: usize) -> (i32, i32) {
        let g = &self.guards.list[guard];
        let eye = eye(&self.characters[usize::from(g.character)]);
        reach(seen(self, eye), self.characters[0].movement.low)
    }
}

#[cfg(test)]
mod tests;
