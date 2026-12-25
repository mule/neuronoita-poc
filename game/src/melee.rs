//! Blade slash and kick. Values come from the rows in `items`.
//!
//! The attack button swings the blade if the sword is in hand. A kick works with
//! either weapon. A press starts an action on the tick it arrives, if the
//! character is idle and not changing hands. That tick has age 0. Ages `windup..windup + active` strike and the action
//! ends after `windup + active + recovery` ticks, so the next press can start
//! a new one on the tick after the last recovery tick. `Character::early`
//! remembers a press during an action for a short time. With both buttons new on
//! the same tick, the blade wins.
//!
//! Both attacks work from the rounded-down box, 6 cells wide and 12 high, or 7
//! while crouching. The blade measures from the shoulder, on the middle line in
//! the middle of the third row, and uses cell centres, so a mirrored scene gives
//! a mirrored result. It goes to the aimed cell. An empty aim means straight
//! ahead. An aim with a horizontal part turns the character towards it.
use crate::{
    Action, CELL, Character, Flying, Guard, Hand, Input, Swing, Vector, WIDTH,
    debris::{cell, lift},
    health,
    items::{BLADES, Blade, KICK, Strike},
};
use sim::{Material::*, World};

/// `Swing::hits` has one bit per character. Later characters are never struck.
const TRACKED: usize = 8;

fn strike(c: &Character) -> Option<&'static Strike> {
    match c.swing.action {
        Action::Idle => None,
        Action::Blade => BLADES.get(usize::from(c.loadout.melee)).map(|b| &b.strike),
        Action::Kick => Some(&KICK.strike),
    }
}

fn striking(s: &Strike, age: u8) -> bool {
    let start = u16::from(s.windup);
    (start..start + u16::from(s.active)).contains(&u16::from(age))
}

fn ahead(c: &Character) -> i16 {
    if c.facing_right { 1 } else { -1 }
}

/// Will `advance` find nothing running, or end it?
pub(crate) fn over(c: &Character) -> bool {
    strike(c).is_none_or(|s| {
        u16::from(c.swing.age) + 1
            >= u16::from(s.windup) + u16::from(s.active) + u16::from(s.recovery)
    })
}

/// Age a running action, end it after its last tick, then start a new one on a
/// press. A blade press with an unknown melee ID does nothing.
fn advance(c: &mut Character) {
    if over(c) {
        c.swing = Swing::default();
    } else {
        c.swing.age += 1;
    }
    if c.swing.action != Action::Idle || c.swap_ticks != 0 {
        return;
    }
    let blade = c.hand == Hand::Sword && BLADES.get(usize::from(c.loadout.melee)).is_some();
    let action = if blade && c.wants(Input::ATTACK) {
        Action::Blade
    } else if c.wants(Input::KICK) {
        Action::Kick
    } else {
        return;
    };
    c.acted();
    let short = |v: i32| v.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
    let (x, y) = c.aim();
    let mut aim = (short(x), short(y));
    if action == Action::Kick {
        // Only the side matters. Straight up or down kicks ahead.
        aim = (if aim.0 == 0 { ahead(c) } else { aim.0.signum() }, 0);
    }
    if aim.0 != 0 {
        c.facing_right = aim.0 > 0;
    }
    c.swing = Swing {
        action,
        aim,
        ..Swing::default()
    };
}

/// Cosine of half the arc as numerator and denominator. Bhaskara I's rational
/// form, exact at 0°, 60° and 90° (arcs of 0°, 120° and 180°), within 0.002
/// elsewhere. Arcs from 360° take everything.
fn half_cosine(arc_degrees: u16) -> (i128, i128) {
    let a = i128::from(arc_degrees.min(360));
    let (b, sign) = if a <= 180 { (a, 1) } else { (360 - a, -1) };
    // cos(x) ≈ (32400 - 4x²) / (32400 + x²) with x = b / 2, times four.
    (sign * (129_600 - 4 * b * b), 129_600 + b * b)
}

/// Is offset `d` within `reach` and the arc around aim `a`? Units are free.
fn in_arc(d: (i64, i64), a: (i64, i64), reach: i64, arc_degrees: u16) -> bool {
    let (d, a) = (
        (i128::from(d.0), i128::from(d.1)),
        (i128::from(a.0), i128::from(a.1)),
    );
    let r2 = d.0 * d.0 + d.1 * d.1;
    if r2 > i128::from(reach) * i128::from(reach) {
        return false;
    }
    let (n, m) = half_cosine(arc_degrees);
    let dot = d.0 * a.0 + d.1 * a.1;
    let a2 = a.0 * a.0 + a.1 * a.1;
    // dot / (|d| |a|) >= n / m, squared with the signs kept apart.
    let (left, right) = (dot * dot * m * m, r2 * a2 * n * n);
    if n >= 0 {
        dot >= 0 && left >= right
    } else {
        dot >= 0 || left <= right
    }
}

/// `speed` in the direction of a non-zero aim.
fn along(a: (i64, i64), speed: i32) -> Vector {
    let length = ((a.0 * a.0 + a.1 * a.1) << 16).isqrt().max(1);
    let part = |v: i64| (v * i64::from(speed) * 256 / length) as i32;
    (part(a.0), part(a.1))
}

fn corner(c: &Character) -> (i32, i32) {
    (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL))
}

/// Strike every other living, untracked character that `touches` reports for
/// some cell of its box. What a blade does to a guard depends on what the guard
/// knows, and a guard that survives knows who struck it.
fn strike_targets(
    characters: &mut [Character],
    guards: &mut [Guard],
    attacker: usize,
    swing: &mut Swing,
    damage: u16,
    push: Vector,
    touches: impl Fn(i32, i32) -> bool,
) {
    let from = characters[attacker].centre().0;
    for (j, t) in characters.iter_mut().enumerate().take(TRACKED) {
        let bit = 1 << j;
        if j == attacker || t.health == 0 || swing.hits & bit != 0 {
            continue;
        }
        let (x, y) = corner(t);
        if (y..y + t.height()).any(|y| (x..x + WIDTH).any(|x| touches(x, y))) {
            let guard = guards.iter_mut().find(|g| usize::from(g.character) == j);
            let damage = match &guard {
                Some(g) if swing.action == Action::Blade => g.blade(t, from),
                _ => damage,
            };
            health::hit(t, damage, push);
            if let Some(g) = guard {
                g.alarm(from.div_euclid(CELL));
            }
            swing.hits |= bit;
        }
    }
}

/// `Flying::handled` bit for a character. Later characters have none and do
/// not turn flying cells, since nothing would stop a second turn.
fn handled_bit(attacker: usize) -> u8 {
    if attacker < TRACKED { 1 << attacker } else { 0 }
}

/// [`lift`], then mark the new flight with `bit`. Lift fills the first free
/// slot and every slot before `next` is taken, so moving `next` forward finds
/// the new flight. One tick scans the pool at most once this way.
#[allow(clippy::too_many_arguments)]
fn throw(
    world: &mut World,
    flying: &mut [Option<Flying>],
    next: &mut usize,
    owner: u8,
    source: (u32, u32),
    velocity: Vector,
    cut: bool,
    bit: u8,
) -> bool {
    while flying.get(*next).is_some_and(Option::is_some) {
        *next += 1;
    }
    let done = lift(world, flying, owner, source, velocity, cut);
    if done {
        if let Some(Some(f)) = flying.get_mut(*next) {
            f.handled |= bit;
        }
        *next += 1;
    }
    done
}

/// One active blade tick: strike, turn flying cells, then cut metal on the
/// line and lift loose cells in the arc, nearest first.
fn slash(
    world: &mut World,
    characters: &mut [Character],
    flying: &mut [Option<Flying>],
    guards: &mut [Guard],
    attacker: usize,
    blade: &Blade,
) {
    let c = characters[attacker];
    let mut swing = c.swing;
    // The middle line lies between two columns, the shoulder within a row.
    let origin = c.shoulder();
    let (ox, oy) = (origin.0.div_euclid(CELL), origin.1.div_euclid(CELL));
    let a = (i64::from(swing.aim.0), i64::from(swing.aim.1));
    let s = &blade.strike;
    let reach = i32::from(blade.reach);
    let arc = blade.arc_degrees;
    let push = along(a, s.push);
    // Cell centres in half cells from the origin.
    let half = |x: i32, y: i32| (i64::from(2 * (x - ox) + 1), i64::from(2 * (y - oy)));
    let inside = |x: i32, y: i32| in_arc(half(x, y), a, 2 * i64::from(reach), arc);
    strike_targets(
        characters, guards, attacker, &mut swing, s.damage, push, inside,
    );

    let owner = attacker as u8;
    // Turn every cell in the arc that this slash has not turned or thrown yet,
    // whoever owns it. A new flight, also in a reused slot, starts unmarked.
    let bit = handled_bit(attacker);
    for f in flying.iter_mut().flatten() {
        let d = (
            i64::from(f.position.0 - origin.0),
            i64::from(f.position.1 - origin.1),
        );
        if bit == 0
            || f.stopped
            || f.handled & bit != 0
            || !in_arc(d, a, i64::from(reach * CELL), arc)
        {
            continue;
        }
        let (vx, vy) = (i64::from(f.velocity.0), i64::from(f.velocity.1));
        let speed = (vx * vx + vy * vy).isqrt().min(i64::from(i32::MAX)) as i32;
        f.velocity = along(a, speed.max(s.push));
        f.owner = owner;
        f.handled |= bit;
    }

    // Rings of growing distance in half cells. Inside a ring, rows run top to
    // bottom and columns outwards in pairs, the side of the aim first. The
    // mirror image visits the mirrored cells in the same order.
    let side = match swing.aim.0.signum() {
        0 => ahead(&c),
        s => s,
    };
    let a2 = a.0 * a.0 + a.1 * a.1;
    let (cut_limit, loose_limit) = (blade.metal_limit, s.loose_limit);
    // Lifting only fills slots, so once none is free the search changes nothing.
    let mut free = flying.iter().filter(|f| f.is_none()).count();
    let mut next = 0;
    for ring in 0..2 * i64::from(reach) {
        for row in 1 - reach..reach {
            let dy = i64::from(2 * row);
            for column in 0..reach {
                let dx = i64::from(2 * column + 1);
                let r2 = dx * dx + dy * dy;
                if r2 >= (ring + 1) * (ring + 1) {
                    break;
                }
                if r2 < ring * ring {
                    continue;
                }
                for out in [side, -side] {
                    if free == 0 || swing.cut == cut_limit && swing.lifted == loose_limit {
                        characters[attacker].swing = swing;
                        return;
                    }
                    let cx = if out > 0 {
                        ox + column
                    } else {
                        ox - 1 - column
                    };
                    let cy = oy + row;
                    if !inside(cx, cy) {
                        continue;
                    }
                    let Some(found) = world.get(cx as u32, cy as u32) else {
                        continue;
                    };
                    let d = half(cx, cy);
                    // Within half a cell of the aim line: one cell wide, or
                    // both cells when the line runs along a cell edge.
                    let cross = d.0 * a.1 - d.1 * a.0;
                    let source = (cx as u32, cy as u32);
                    let metal = found.material == Alloy;
                    if metal && swing.cut < cut_limit && cross * cross <= a2 {
                        let done = throw(world, flying, &mut next, owner, source, push, true, bit);
                        swing.cut += u8::from(done);
                        free -= usize::from(done);
                    } else if !metal && swing.lifted < loose_limit {
                        // Lift refuses gas and empty cells.
                        let done = throw(world, flying, &mut next, owner, source, push, false, bit);
                        swing.lifted += u8::from(done);
                        free -= usize::from(done);
                    }
                }
            }
        }
    }
    characters[attacker].swing = swing;
}

/// One active kick tick: wall kick, strike, then throw loose cells in the box
/// in front, nearest column first and top down. Metal stays.
fn kick(
    world: &mut World,
    characters: &mut [Character],
    flying: &mut [Option<Flying>],
    guards: &mut [Guard],
    attacker: usize,
) {
    let mut c = characters[attacker];
    let mut swing = c.swing;
    let dir = i32::from(swing.aim.0.signum());
    let (x, y) = corner(&c);
    // Column `n` cells out from the front of the body.
    let column = |n: i32| if dir > 0 { x + WIDTH + n } else { x - 1 - n };
    let k = &KICK;
    if !c.movement.grounded
        && !swing.wall_kicked
        && (0..i32::from(k.wall_distance))
            .any(|n| (y..y + c.height()).any(|y| cell(world, column(n), y).material == Alloy))
    {
        c.velocity.0 = -dir * k.wall_push;
        c.velocity.1 = c.velocity.1.min(-k.wall_rise);
        swing.wall_kicked = true;
    }
    let s = &k.strike;
    // A crouching body kicks no higher than its own head, which may touch metal.
    let (width, height) = (i32::from(k.width), i32::from(k.height).min(c.height()));
    let top = y + c.height() - height;
    let front = (column(0).min(column(width - 1)), top);
    let touches = |x: i32, y: i32| {
        (0..width).contains(&(x - front.0)) && (0..height).contains(&(y - front.1))
    };
    strike_targets(
        characters,
        guards,
        attacker,
        &mut swing,
        s.damage,
        (dir * s.push, 0),
        touches,
    );

    let throw = (dir * s.push, -s.push / 4);
    let mut free = flying.iter().filter(|f| f.is_none()).count();
    'cells: for n in 0..width {
        for y in top..top + height {
            if free == 0 || swing.lifted == s.loose_limit {
                break 'cells;
            }
            let (cx, cy) = (column(n), y);
            if cx < 0 || cy < 0 {
                continue;
            }
            if lift(
                world,
                flying,
                attacker as u8,
                (cx as u32, cy as u32),
                throw,
                false,
            ) {
                swing.lifted += 1;
                free -= 1;
            }
        }
    }
    // Targets never include the attacker, so only these two fields changed.
    characters[attacker].velocity = c.velocity;
    characters[attacker].swing = swing;
}

/// Advance every living character's action in ID order and apply the active
/// ticks. Targets take damage through [`health::hit`] once per action, and
/// never the attacker. Cells move through [`lift`]: the blade cuts metal into
/// flying dust and turns flying cells in its arc towards the aim, which then
/// belong to the attacker. A full pool leaves the cells where they are.
///
/// Nothing here allocates. This counts the heap calls of slashes and kicks into
/// dust and metal, with every slot taken and with a small pool, and of arena ticks.
///
/// ```standalone_crate
/// use sim::{Cell, Material::*, World};
/// use game::{Flying, Game, Hand, Input, MAX_FLYING, melee};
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
/// let mut game = Game::arena(42);
/// let mut world = World::new(320, 180, 42).unwrap();
/// for x in 0..320 {
///     for y in 100..180 {
///         let m = match (x, y) {
///             (50, _) | (_, 150..) => Alloy,
///             (51.., _) | (_, 120..) => Regolith,
///             _ => continue,
///         };
///         world.set(x, y, Cell::new(m));
///     }
/// }
/// game.step(Input { held: Input::SWAP, aim: (9, 0) });
/// (0..8).for_each(|_| game.step(Input::default()));
/// let mut characters = game.characters().to_vec();
/// assert_eq!((characters[0].hand, characters[0].swap_ticks), (Hand::Sword, 0));
/// let full = Flying {
///     owner: 1,
///     cell: Cell::new(Regolith),
///     position: (52 * 256, 112 * 256),
///     velocity: (-300, 0),
///     landing: (52, 112),
///     stopped: false,
///     handled: 0,
/// };
/// let mut flying = vec![Some(full); MAX_FLYING];
/// let mut few: Vec<Option<Flying>> = vec![None; 40];
/// characters[0].position = (40 * 256 + 128, 108 * 256);
///
/// // The counter works.
/// CALLS.store(0, Relaxed);
/// drop(std::hint::black_box(vec![0u8; 9]));
/// assert_eq!(CALLS.swap(0, Relaxed), 2);
/// for tick in 0..120 {
///     let held = [Input::ATTACK, Input::KICK, 0][tick % 3];
///     characters[0].input = Input { held, aim: (9, 2) };
///     characters[0].pressed = held;
///     melee::step(&mut world, &mut characters, &mut flying, &mut []);
///     melee::step(&mut world, &mut characters, &mut few, &mut []);
///     game.step(Input { held, aim: (-12, 3) });
/// }
/// assert_eq!(CALLS.load(Relaxed), 0);
/// ```
pub fn step(
    world: &mut World,
    characters: &mut [Character],
    flying: &mut [Option<Flying>],
    guards: &mut [Guard],
) {
    for i in 0..characters.len().min(usize::from(u8::MAX) + 1) {
        let c = &mut characters[i];
        if c.health == 0 {
            continue;
        }
        advance(c);
        if c.swing.action == Action::Blade && c.swing.age == 0 {
            // A new slash may turn every cell once more.
            let keep = !handled_bit(i);
            for f in flying.iter_mut().flatten() {
                f.handled &= keep;
            }
        }
        let Some(s) = strike(c) else { continue };
        if !striking(s, c.swing.age) {
            continue;
        }
        match c.swing.action {
            Action::Blade => {
                let blade = &BLADES[usize::from(c.loadout.melee)];
                slash(world, characters, flying, guards, i, blade);
            }
            Action::Kick => kick(world, characters, flying, guards, i),
            Action::Idle => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FULL_HEALTH, Game, HEIGHT, LOW, Loadout, MAX_FLYING, debris, items::PLATE};
    use sim::{Cell, Material};

    const EIGHT: [(i16, i16); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    /// Without guards. Their tests are in `guard`.
    fn step(w: &mut World, cs: &mut [Character], f: &mut [Option<Flying>]) {
        super::step(w, cs, f, &mut []);
    }
    const BLADE_HIT: u16 = 35 * 60;
    const KICK_HIT: u16 = 10 * 60;

    fn world(width: u32, height: u32) -> World {
        World::new(width, height, 42).unwrap()
    }
    fn fill(w: &mut World, x: i32, y: i32, width: i32, height: i32, m: Material) {
        for j in y..y + height {
            for i in x..x + width {
                w.set(i as u32, j as u32, Cell::new(m)).unwrap();
            }
        }
    }
    fn material(w: &World, x: i32, y: i32) -> Material {
        w.get(x as u32, y as u32).unwrap().material
    }
    fn count(w: &World, m: Material) -> usize {
        w.cells().iter().filter(|c| c.material == m).count()
    }
    /// Grid plus flying cells by material ID.
    fn totals(w: &World, flying: &[Option<Flying>]) -> [usize; 7] {
        let mut n = [0; 7];
        for c in w.cells() {
            n[c.material as usize] += 1;
        }
        for f in flying.iter().flatten() {
            n[f.cell.material as usize] += 1;
        }
        n[Empty as usize] = 0;
        n
    }
    /// A grounded body whose box starts at cell (x, y), mid-cell.
    fn actor(x: i32, y: i32) -> Character {
        let mut c = Character::new((x * CELL + CELL / 2, y * CELL), Loadout::default());
        c.movement.grounded = true;
        c.hand = Hand::Sword;
        c
    }
    /// The aim counts from the shoulder.
    fn press(c: &mut Character, held: u16, mut aim: (i16, i16)) {
        if aim != (0, 0) {
            aim.1 = aim.1.saturating_sub(c.shoulder_rows() as i16);
        }
        c.input = Input { held, aim };
        c.pressed = held;
    }
    /// The arena with the sword in the player's hand.
    fn armed() -> Game {
        let mut game = Game::arena(42);
        game.characters[0].hand = Hand::Sword;
        game
    }
    fn release(c: &mut Character) {
        c.input.held = 0;
        c.pressed = 0;
    }
    /// Press on the first tick, then run the rest of `ticks` with nothing held.
    fn swing(
        w: &mut World,
        cs: &mut [Character],
        f: &mut [Option<Flying>],
        held: u16,
        aim: (i16, i16),
        ticks: u32,
    ) {
        press(&mut cs[0], held, aim);
        for _ in 0..ticks {
            step(w, cs, f);
            release(&mut cs[0]);
        }
    }
    fn pool(slots: usize) -> Vec<Option<Flying>> {
        vec![None; slots]
    }

    #[test]
    fn phases_follow_the_rows_and_presses_need_an_idle_character() {
        for (held, s, damage) in [
            (Input::ATTACK, &BLADES[0].strike, BLADE_HIT),
            (Input::KICK, &KICK.strike, KICK_HIT),
        ] {
            let mut w = world(80, 60);
            let mut cs = [actor(20, 30), actor(30, 30)];
            let mut f = pool(8);
            let total = u32::from(s.windup + s.active + s.recovery);
            let mut hits = 0;
            for t in 0..2 * total + 4 {
                // A press while busy is ignored, one on the first free tick starts.
                if [0, 5, total].contains(&t) {
                    press(&mut cs[0], held, (1, 0));
                } else {
                    release(&mut cs[0]);
                }
                step(&mut w, &mut cs, &mut f);
                let age = t % total;
                if t < 2 * total {
                    assert_ne!(cs[0].swing.action, Action::Idle, "{held} tick {t}");
                    assert_eq!(u32::from(cs[0].swing.age), age, "{held} tick {t}");
                } else {
                    assert_eq!(cs[0].swing.action, Action::Idle, "{held} tick {t}");
                }
                if t < 2 * total && age == u32::from(s.windup) {
                    hits += 1;
                }
                assert_eq!(cs[1].pending_damage, hits * damage, "{held} tick {t}");
            }
            assert_eq!(hits, 2);
        }
    }

    #[test]
    fn blade_reaches_fourteen_cells_in_eight_directions_and_never_behind() {
        for (ax, ay) in EIGHT {
            let mut w = world(90, 90);
            // Box corners so that the box centre lies `n` cells along the aim
            // from the shoulder, which is in row 41.
            let at = |n: i32| actor(45 + i32::from(ax) * n - 3, 41 + i32::from(ay) * n - 6);
            let mut cs = [actor(42, 39), at(10), at(22), at(-10)];
            let aim = (ax * 7, ay * 7);
            swing(&mut w, &mut cs, &mut pool(4), Input::ATTACK, aim, 18);
            let damage: Vec<_> = cs.iter().map(|c| c.pending_damage).collect();
            assert_eq!(damage, [0, BLADE_HIT, 0, 0], "aim {aim:?}");
        }
    }

    #[test]
    fn reach_and_arc_edges_use_cell_centres() {
        // From the left edge of column 23 in the middle of row 32.
        let inside = [(13, 0), (0, 0), (2, -4), (2, 4), (9, -10)];
        let outside = [(14, 0), (1, -3), (1, 3), (10, -10), (-1, 0)];
        for (ax, mirror) in [(1i16, 1), (-1, -1)] {
            let mut w = world(60, 60);
            for (dx, dy) in inside.iter().chain(&outside) {
                let x = if mirror > 0 { 23 + dx } else { 22 - dx };
                fill(&mut w, x, 32 + dy, 1, 1, Regolith);
            }
            let mut cs = [actor(20, 30)];
            swing(
                &mut w,
                &mut cs,
                &mut pool(64),
                Input::ATTACK,
                (ax * 3, 0),
                18,
            );
            for (dx, dy) in inside {
                let x = if mirror > 0 { 23 + dx } else { 22 - dx };
                assert_eq!(material(&w, x, 32 + dy), Empty, "{dx},{dy} aim {ax}");
            }
            for (dx, dy) in outside {
                let x = if mirror > 0 { 23 + dx } else { 22 - dx };
                assert_eq!(material(&w, x, 32 + dy), Regolith, "{dx},{dy} aim {ax}");
            }
        }
        // 120° about the aim, inclusive. 180° is a half plane, 360° everything.
        assert!(in_arc((1, 0), (1, 0), 1, 0));
        assert!(!in_arc((1, 1), (1, 0), 2, 0));
        assert!(in_arc((0, 5), (1, 0), 5, 180));
        assert!(!in_arc((-1, 5), (1, 0), 6, 180));
        assert!(in_arc((-5, 1), (1, 0), 6, 360));
        assert!(!in_arc((-5, 1), (1, 0), 4, 360));
        assert!(in_arc((-5, 4), (1, 0), 7, 300));
        assert!(!in_arc((-5, 2), (1, 0), 7, 300));
        // tan 60° = 1.7321, so 173/100 lies just inside and 174/100 outside.
        assert!(in_arc((100, 173), (1, 0), 400, 120));
        assert!(!in_arc((100, 174), (1, 0), 400, 120));
        assert_eq!(half_cosine(120), (72_000, 144_000));
        assert_eq!(half_cosine(240), (-72_000, 144_000));
    }

    #[test]
    fn one_hit_per_target_with_damage_armour_and_push() {
        for (held, aim, push) in [
            (Input::ATTACK, (4_i16, -4_i16), (271, -271)),
            (Input::ATTACK, (-4, -4), (-271, -271)),
            (Input::ATTACK, (3, 0), (384, 0)),
            (Input::KICK, (9, -9), (1024, 0)),
            (Input::KICK, (-1, 5), (-1024, 0)),
        ] {
            let mut w = world(80, 60);
            let side = i32::from(aim.0.signum());
            let mut cs = [
                actor(37, 30),
                actor(37 + side * 7, 30),
                actor(37 + side * 7, 30),
            ];
            cs[2].loadout.armour = PLATE;
            cs[0].velocity = (5, -3);
            swing(&mut w, &mut cs, &mut pool(8), held, aim, 30);
            let damage = if held == Input::ATTACK {
                BLADE_HIT
            } else {
                KICK_HIT
            };
            assert_eq!((cs[0].pending_damage, cs[0].velocity), (0, (5, -3)));
            for t in &mut cs[1..] {
                assert_eq!((t.pending_damage, t.velocity), (damage, push), "{aim:?}");
                health::step(&w, t);
            }
            assert_eq!(cs[1].health, FULL_HEALTH - damage);
            assert_eq!(cs[2].health, FULL_HEALTH - damage / 2);
        }
    }

    #[test]
    fn dead_targets_and_late_slots_are_left_alone() {
        let mut w = world(80, 60);
        let mut cs = [actor(30, 30); 11];
        cs[0] = actor(20, 30);
        cs[3].health = 0;
        swing(&mut w, &mut cs, &mut pool(8), Input::ATTACK, (1, 0), 18);
        let hit: Vec<_> = cs.iter().map(|c| c.pending_damage == BLADE_HIT).collect();
        let mut expected = [true; 11];
        for i in [0, 3, 8, 9, 10] {
            expected[i] = false;
        }
        assert_eq!(hit, expected);
        assert_eq!(
            cs[0].swing.hits, 0b1111_0110,
            "bits 1 to 7 except the dead 3"
        );

        // A late slot still attacks.
        let mut cs = [actor(30, 30); 11];
        cs[10] = actor(20, 30);
        press(&mut cs[10], Input::KICK, (1, 0));
        for _ in 0..6 {
            step(&mut w, &mut cs, &mut pool(8));
            release(&mut cs[10]);
        }
        assert_eq!(cs[1].pending_damage, KICK_HIT);
        assert_eq!(cs[10].pending_damage, 0);
    }

    #[test]
    fn blade_cuts_a_thin_line_of_metal_within_the_limit() {
        // From the middle of row 32, so a level aim takes that row alone.
        let mut w = world(80, 60);
        fill(&mut w, 30, 20, 1, 30, Alloy);
        let mut f = pool(64);
        let before = totals(&w, &f);
        swing(
            &mut w,
            &mut [actor(20, 30)],
            &mut f,
            Input::ATTACK,
            (5, 0),
            18,
        );
        assert_eq!(count(&w, Alloy), 29);
        assert_eq!(material(&w, 30, 32), Empty);
        let thrown: Vec<_> = f
            .iter()
            .flatten()
            .map(|f| (f.cell.material, f.velocity))
            .collect();
        assert_eq!(thrown, [(Regolith, (384, 0))]);
        let after = totals(&w, &f);
        assert_eq!(
            after[Alloy as usize] + after[Regolith as usize],
            before[Alloy as usize]
        );

        // A thick wall loses one row as far as the blade reaches.
        let mut w = world(80, 60);
        fill(&mut w, 28, 20, 16, 30, Alloy);
        let mut cs = [actor(20, 30)];
        swing(&mut w, &mut cs, &mut pool(64), Input::ATTACK, (5, 0), 18);
        for x in 28..44 {
            for y in 20..50 {
                let cut = (28..37).contains(&x) && y == 32;
                assert_eq!(material(&w, x, y) == Empty, cut, "{x},{y}");
            }
        }

        // Straight up the line runs between the two middle columns and takes
        // both, up to the limit of 12 cells.
        let mut w = world(80, 60);
        fill(&mut w, 10, 10, 30, 19, Alloy);
        let mut cs = [actor(20, 30)];
        swing(&mut w, &mut cs, &mut pool(64), Input::ATTACK, (0, -5), 18);
        for x in 10..40 {
            for y in 10..29 {
                let cut = (22..24).contains(&x) && (23..29).contains(&y);
                assert_eq!(material(&w, x, y) == Empty, cut, "{x},{y}");
            }
        }

        // Diagonally from the middle of a row it takes two cells per column.
        for (aim, cells) in [
            (
                (3, 3),
                (28..33).flat_map(|x| [(x, x + 9), (x, x + 10)]).collect(),
            ),
            ((0, -2), vec![(22, 25), (23, 25)]),
        ] {
            let mut w = world(80, 60);
            fill(&mut w, 0, 25, 80, 1, Alloy);
            fill(&mut w, 28, 37, 20, 23, Alloy);
            let alloy = count(&w, Alloy);
            swing(
                &mut w,
                &mut [actor(20, 30)],
                &mut pool(64),
                Input::ATTACK,
                aim,
                18,
            );
            assert_eq!(count(&w, Alloy), alloy - cells.len(), "{aim:?}");
            for (x, y) in cells {
                assert_eq!(material(&w, x, y), Empty, "{aim:?} {x},{y}");
            }
        }
    }

    #[test]
    fn loose_limits_take_the_nearest_cells() {
        for aim in EIGHT {
            let mut w = world(80, 80);
            fill(&mut w, 0, 0, 80, 80, Coolant);
            fill(&mut w, 37, 34, 6, 12, Empty);
            let mut f = pool(MAX_FLYING);
            let mut cs = [actor(37, 34)];
            swing(&mut w, &mut cs, &mut f, Input::ATTACK, aim, 18);
            assert_eq!(f.iter().flatten().count(), 60, "{aim:?}");
            // Rings of whole half cells from the shoulder, as in `slash`.
            let far = |x: i32, y: i32| ((2 * (x - 40) + 1).pow(2) + (2 * (y - 36)).pow(2)).isqrt();
            let a = (i64::from(aim.0), i64::from(aim.1));
            let inside = |x: i32, y: i32| {
                let d = (2 * (x - 40) + 1, 2 * (y - 36));
                in_arc((i64::from(d.0), i64::from(d.1)), a, 28, 120)
            };
            let taken = f.iter().flatten().map(|f| {
                let (x, y) = (f.landing.0 as i32, f.landing.1 as i32);
                assert!(inside(x, y), "{aim:?} {x},{y}");
                far(x, y)
            });
            let furthest = taken.max().unwrap();
            for y in 0..80 {
                for x in 0..80 {
                    if inside(x, y) && far(x, y) < furthest {
                        assert_eq!(material(&w, x, y), Empty, "{aim:?} {x},{y}");
                    }
                }
            }
        }
        // The kick takes its whole 8×10 box, which holds exactly its limit.
        let mut w = world(80, 80);
        fill(&mut w, 0, 0, 80, 80, Coolant);
        fill(&mut w, 37, 34, 6, 12, Empty);
        let mut f = pool(MAX_FLYING);
        swing(
            &mut w,
            &mut [actor(37, 34)],
            &mut f,
            Input::KICK,
            (-1, 0),
            16,
        );
        assert_eq!(f.iter().flatten().count(), 80);
        for (x, y) in (29..37).flat_map(|x| (36..46).map(move |y| (x, y))) {
            assert_eq!(material(&w, x, y), Empty);
        }
    }

    /// Melee, flying cells and the grid, as in `Game::step`.
    fn full_tick(w: &mut World, cs: &mut [Character], f: &mut [Option<Flying>]) {
        step(w, cs, f);
        release(&mut cs[0]);
        debris::step(w, cs, f);
        w.step();
    }

    #[test]
    fn a_swing_turns_each_flying_cell_once_and_never_its_own_spray() {
        // Review case: a foreign cell enters just before the first active tick.
        let mut w = world(80, 60);
        let mut f = pool(8);
        let mut cs = [actor(20, 30)];
        press(&mut cs[0], Input::ATTACK, (1, 0));
        for age in 0..18 {
            if age == 3 {
                fill(&mut w, 27, 32, 1, 1, Acid);
                f[3] = None;
                assert!(debris::lift(&mut w, &mut f, 1, (27, 32), (-384, 0), false));
            }
            full_tick(&mut w, &mut cs, &mut f);
            if (3..9).contains(&age) {
                let cell = f.iter().flatten().next().unwrap();
                assert_eq!(f.iter().flatten().count(), 1);
                assert_eq!(cell.owner, 0);
                assert_eq!(cell.velocity, (384, 16 * (age - 2)), "age {age}");
            }
        }

        // Review case: the blade's own spray in the arena keeps its gravity.
        let mut game = armed();
        game.world_mut().set(29, 145, Cell::new(Coolant)).unwrap();
        game.step(Input {
            held: Input::ATTACK,
            aim: (1, -4),
        });
        let mut seen = 0;
        for tick in 1..30 {
            game.step(Input::default());
            let Some(cell) = game.flying().iter().flatten().next() else {
                continue;
            };
            if !cell.stopped {
                seen += 1;
                assert_eq!(cell.velocity, (384, 16 * seen), "tick {tick}");
            }
        }
        assert!(seen > 6, "{seen}");
    }

    #[test]
    fn late_arrivals_and_reused_slots_are_turned_once() {
        let mut w = world(80, 60);
        let mut f = pool(4);
        let mut cs = [actor(20, 30)];
        press(&mut cs[0], Input::ATTACK, (1, -1));
        let mut turned = 0;
        for age in 0..18 {
            // A foreign cell flies in from outside the arc at age 5, and at
            // age 7 a new foreign cell is born in the slot of the first one.
            if age == 5 {
                fill(&mut w, 40, 30, 1, 1, Regolith);
                assert!(debris::lift(&mut w, &mut f, 1, (40, 30), (-1000, 0), false));
            }
            if age == 7 {
                assert!(f[0].is_some());
                f[0] = None;
                fill(&mut w, 26, 29, 1, 1, Coolant);
                assert!(debris::lift(&mut w, &mut f, 1, (26, 29), (0, 300), false));
            }
            let before: Vec<_> = f.iter().map(|f| f.map(|f| (f.owner, f.velocity))).collect();
            step(&mut w, &mut cs, &mut f);
            release(&mut cs[0]);
            for (b, a) in before.iter().zip(&f) {
                if let (Some((owner, _)), Some(a)) = (b, a)
                    && *owner == 1
                    && a.owner == 0
                {
                    turned += 1;
                    // Up and to the right at the cell's own speed.
                    assert_eq!(a.velocity.0, -a.velocity.1, "age {age}");
                }
            }
            debris::step(&mut w, &cs, &mut f);
        }
        assert_eq!(turned, 2);
    }

    #[test]
    fn targets_entering_late_are_hit_until_the_last_active_tick() {
        for (held, s, damage) in [
            (Input::ATTACK, &BLADES[0].strike, BLADE_HIT),
            (Input::KICK, &KICK.strike, KICK_HIT),
        ] {
            let last = s.windup + s.active - 1;
            for (enter, hit) in [(last, true), (last + 1, false)] {
                let mut w = world(80, 60);
                // Out of reach of both attacks until it steps in.
                let mut cs = [actor(20, 30), actor(60, 30)];
                press(&mut cs[0], held, (1, 0));
                for age in 0..=last + 1 {
                    if age == enter {
                        cs[1].position.0 = 28 * CELL + CELL / 2;
                    }
                    step(&mut w, &mut cs, &mut pool(4));
                    release(&mut cs[0]);
                }
                let expected = if hit { damage } else { 0 };
                assert_eq!(cs[1].pending_damage, expected, "{held} enters at {enter}");
            }
        }
    }

    #[test]
    fn kick_limit_counts_cells_over_the_whole_kick() {
        // Box columns 26 to 33, rows 32 to 41. Half full, then refilled.
        let mut w = world(80, 60);
        fill(&mut w, 26, 32, 5, 10, Acid);
        let mut f = pool(MAX_FLYING);
        let mut cs = [actor(20, 30)];
        press(&mut cs[0], Input::KICK, (1, 0));
        let mut thrown = vec![];
        for age in 0..16 {
            if age > 2 {
                fill(&mut w, 26, 32, 8, 10, Acid);
            }
            step(&mut w, &mut cs, &mut f);
            release(&mut cs[0]);
            thrown.push(f.iter().flatten().count());
        }
        assert_eq!(thrown[..4], [0, 0, 50, 80]);
        assert!(thrown.iter().all(|&n| n <= 80));
        assert!(f.iter().flatten().all(|f| f.cell.material == Acid));
        assert_eq!(cs[0].swing.lifted, 80);
    }

    #[test]
    fn dead_attackers_do_nothing() {
        for held in [Input::ATTACK, Input::KICK] {
            let mut w = world(80, 60);
            fill(&mut w, 26, 30, 10, 12, Regolith);
            let grid = w.cells().to_vec();
            let mut cs = [actor(20, 30), actor(28, 30)];
            cs[0].health = 0;
            swing(&mut w, &mut cs, &mut pool(64), held, (1, 0), 20);
            assert_eq!(cs[0].swing.action, Action::Idle);
            assert_eq!(cs[1].pending_damage, 0);
            assert_eq!(w.cells(), grid);

            // Dying mid-swing stops the strike.
            let mut cs = [actor(20, 30), actor(60, 30)];
            press(&mut cs[0], held, (1, 0));
            step(&mut w, &mut cs, &mut pool(4));
            cs[0].health = 0;
            cs[1].position.0 = 28 * CELL + CELL / 2;
            swing(&mut w, &mut cs, &mut pool(4), 0, (1, 0), 10);
            assert_eq!(cs[1].pending_damage, 0);
        }
    }

    #[test]
    fn turned_cells_follow_the_aim_up_and_down() {
        // |(-700, 90)| = 705 and 705 / √2 = 498.
        for (aim, at, expected) in [
            ((0, -3), (23, 24), (0, -705)),
            ((2, 2), (30, 39), (498, 498)),
        ] {
            let mut f = [Some(Flying {
                owner: 1,
                cell: Cell::new(Regolith),
                position: (at.0 * CELL + 40, at.1 * CELL + 200),
                velocity: (-700, 90),
                landing: (at.0 as u32, at.1 as u32),
                stopped: false,
                handled: 0,
            })];
            swing(
                &mut world(80, 60),
                &mut [actor(20, 30)],
                &mut f,
                Input::ATTACK,
                aim,
                4,
            );
            assert_eq!(f[0].unwrap().velocity, expected, "{aim:?}");
        }
    }

    #[test]
    fn own_fresh_cells_are_turned_on_first_contact() {
        // Owner and direction say nothing about which slash handled a cell.
        let own = |x: i32, velocity: Vector| {
            Some(Flying {
                owner: 0,
                cell: Cell::new(Regolith),
                position: (x * CELL + 40, 31 * CELL + 200),
                velocity,
                landing: (x as u32, 31),
                stopped: false,
                handled: 0,
            })
        };
        let mut f = [own(30, (-500, 0)), own(32, (300, -50)), own(34, (0, 400))];
        let mut cs = [actor(20, 30)];
        swing(
            &mut world(80, 60),
            &mut cs,
            &mut f,
            Input::ATTACK,
            (1, 0),
            4,
        );
        let v: Vec<_> = f
            .iter()
            .flatten()
            .map(|f| (f.velocity, f.handled))
            .collect();
        assert_eq!(v, [((500, 0), 1), ((384, 0), 1), ((400, 0), 1)]);

        // Review case: the player's own fresh jet grain is batted down-right.
        let mut game = armed();
        game.world_mut().set(27, 153, Cell::new(Regolith)).unwrap();
        let mut grain = None;
        for (tick, held) in [Input::ATTACK | Input::JUMP, 0, Input::JUMP, 0]
            .into_iter()
            .enumerate()
        {
            game.step(Input { held, aim: (3, 0) });
            if tick == 2 {
                grain = game.flying().iter().position(|f| {
                    f.is_some_and(|f| f.position == (7263, 39045) && f.velocity == (223, -251))
                });
                // The feet are just out of reach from the shoulder.
                let grain = grain.expect("jet grain at tick 3");
                game.flying[grain].as_mut().unwrap().position.1 -= CELL;
            }
        }
        let grain = game.flying()[grain.unwrap()].unwrap();
        assert_eq!((grain.owner, grain.velocity), (0, (230, 323)));

        // Review case: a pistol fragment born in the arc mid-swing, as #44
        // throws it, is turned on the next tick.
        let mut game = armed();
        game.step(Input {
            held: Input::ATTACK,
            aim: (1, -4),
        });
        game.step(Input::default());
        game.step(Input::default());
        game.world_mut().set(29, 146, Cell::new(Regolith)).unwrap();
        assert!(debris::lift(
            &mut game.world,
            &mut game.flying,
            0,
            (29, 146),
            (192, -240),
            false
        ));
        game.step(Input::default());
        let fragment = game.flying().iter().flatten().next().unwrap();
        assert_eq!(fragment.velocity, (384, 16));
    }

    #[test]
    fn a_new_slash_turns_the_same_cell_again() {
        let mut w = world(80, 60);
        let mut f = [Some(Flying {
            owner: 1,
            cell: Cell::new(Acid),
            position: (30 * CELL + 40, 31 * CELL + 200),
            velocity: (-700, 90),
            landing: (30, 31),
            stopped: false,
            handled: 0,
        })];
        let mut cs = [actor(20, 30)];
        press(&mut cs[0], Input::ATTACK, (1, 0));
        for t in 0..40 {
            if [6, 20].contains(&t) {
                // Knocked back by something else: only a new slash answers.
                f[0].as_mut().unwrap().velocity = (-50, 300);
            }
            if t == 18 {
                press(&mut cs[0], Input::ATTACK, (1, 0));
            }
            if t == 18 || t == 19 {
                let expected = if t == 18 { 1 } else { 0 };
                assert_eq!(f[0].unwrap().handled, expected, "tick {t}");
            }
            step(&mut w, &mut cs, &mut f);
            release(&mut cs[0]);
            let v = f[0].unwrap().velocity;
            match t {
                3..6 => assert_eq!(v, (705, 0), "tick {t}"),
                6..21 => assert_eq!(v, (-50, 300), "tick {t}"),
                21.. => assert_eq!(v, (384, 0), "tick {t}"),
                _ => {}
            }
        }

        // Character 10 has no bit and leaves flying cells alone.
        let mut cs = [actor(60, 30); 11];
        cs[10] = actor(20, 30);
        f[0].as_mut().unwrap().velocity = (-50, 300);
        press(&mut cs[10], Input::ATTACK, (1, 0));
        for _ in 0..18 {
            step(&mut w, &mut cs, &mut f);
            release(&mut cs[10]);
        }
        assert_eq!(f[0].unwrap().velocity, (-50, 300));
    }

    #[test]
    fn two_slashes_each_turn_a_cell_once() {
        // Review case: blades facing each other share one stationary cell.
        let mut w = world(80, 60);
        let mut f = pool(4);
        let mut cs = [actor(20, 30), actor(35, 30)];
        press(&mut cs[0], Input::ATTACK, (1, 0));
        press(&mut cs[1], Input::ATTACK, (-1, 0));
        for age in 0..18 {
            if age == 3 {
                fill(&mut w, 31, 32, 1, 1, Acid);
                assert!(debris::lift(&mut w, &mut f, 2, (31, 32), (0, 0), false));
            }
            step(&mut w, &mut cs, &mut f);
            release(&mut cs[0]);
            release(&mut cs[1]);
            if (3..6).contains(&age)
                && let Some(cell) = f[0]
            {
                // Character 0 turns it right, then character 1 turns it left,
                // and neither turns it again.
                assert_eq!(cell.owner, 1, "age {age}");
                assert_eq!(cell.handled, 0b11, "age {age}");
                assert_eq!(cell.velocity, (-384, 16 * (age - 3)), "age {age}");
            }
            debris::step(&mut w, &cs, &mut f);
            w.step();
        }
    }
    #[test]
    fn blade_turns_flying_cells_towards_the_aim() {
        let mut w = world(80, 60);
        let cell = |x: i32, y: i32, velocity: Vector, stopped: bool| {
            Some(Flying {
                owner: 1,
                cell: Cell::new(Acid),
                position: (x * CELL + 40, y * CELL + 200),
                velocity,
                landing: (x as u32, y as u32),
                stopped,
                handled: 0,
            })
        };
        let mut f = [
            cell(30, 29, (-700, 90), false),
            cell(27, 34, (0, 10), false),
            cell(30, 30, (-700, 90), true),
            cell(10, 29, (900, 0), false),
            cell(40, 32, (-700, 90), false),
        ];
        let before = format!("{:?}", &f[2..]);
        let mut cs = [actor(20, 30), actor(40, 30)];
        swing(&mut w, &mut cs, &mut f, Input::ATTACK, (6, 0), 4);
        // |(-700, 90)| = 705. A slow cell leaves at the blade's own speed.
        let turned: Vec<_> = f[..2]
            .iter()
            .flatten()
            .map(|f| (f.owner, f.velocity))
            .collect();
        assert_eq!(turned, [(0, (705, 0)), (0, (384, 0))]);
        assert_eq!(format!("{:?}", &f[2..]), before);
    }

    #[test]
    fn kick_throws_a_pile_and_leaves_metal() {
        // Box columns 26 to 33, rows 35 to 44. The pile fills its lower 6 rows
        // around a metal post.
        let mut w = world(80, 50);
        fill(&mut w, 0, 45, 80, 5, Alloy);
        fill(&mut w, 26, 39, 8, 6, Regolith);
        fill(&mut w, 29, 41, 1, 4, Alloy);
        let metal = w
            .cells()
            .iter()
            .map(|c| c.material == Alloy)
            .collect::<Vec<_>>();
        let dust = |w: &World, columns: std::ops::Range<i32>| {
            let mut n = 0;
            for x in columns {
                n += (0..50).filter(|&y| material(w, x, y) == Regolith).count();
            }
            n
        };
        let before = totals(&w, &[]);
        let mut f = pool(MAX_FLYING);
        let mut cs = [actor(20, 33)];
        swing(&mut w, &mut cs, &mut f, Input::KICK, (2, 0), 16);
        assert_eq!(f.iter().flatten().count(), 8 * 6 - 4);
        assert!(f.iter().flatten().all(|f| f.velocity == (1024, -256)));
        for _ in 0..400 {
            debris::step(&mut w, &cs, &mut f);
            w.step();
        }
        assert!(f.iter().all(Option::is_none));
        let after = w
            .cells()
            .iter()
            .map(|c| c.material == Alloy)
            .collect::<Vec<_>>();
        assert_eq!(after, metal);
        assert_eq!(totals(&w, &f), before);
        // Most lands beyond the box. Only the 12 cells left of the post can stay.
        let spread = [dust(&w, 0..34), dust(&w, 34..40), dust(&w, 40..80)];
        assert!(spread[0] <= 12 && spread[2] >= 30, "{spread:?}");
    }

    #[test]
    fn wall_kick_needs_air_and_metal_within_four_cells() {
        for (wall, grounded, vy, expected) in [
            (29, false, 100, ((-448, -192), true)),
            (29, false, -300, ((-448, -300), true)),
            (30, false, 100, ((0, 100), false)),
            (29, true, 0, ((0, 0), false)),
        ] {
            for side in [1, -1] {
                let mut w = world(60, 60);
                let x = if side > 0 { wall } else { 59 - wall };
                fill(&mut w, x, 24, 1, 2, Alloy);
                let mut c = actor(20, 20);
                if side < 0 {
                    c.position.0 = (60 - 6 - 20) * CELL + CELL / 2;
                }
                c.movement.grounded = grounded;
                c.velocity = (0, vy);
                let mut cs = [c];
                press(&mut cs[0], Input::KICK, (side as i16, 0));
                for t in 0..16 {
                    step(&mut w, &mut cs, &mut pool(4));
                    release(&mut cs[0]);
                    if t == 2 {
                        let ((vx, vy), kicked) = expected;
                        assert_eq!(cs[0].velocity, (vx * side, vy), "{wall} {grounded} {side}");
                        assert_eq!(cs[0].swing.wall_kicked, kicked);
                        // Only once per kick.
                        cs[0].velocity = (7, 7);
                    }
                }
                assert_eq!(cs[0].velocity, (7, 7), "{wall} {grounded} {side}");
            }
        }
        // The world edge counts as metal.
        let mut cs = [actor(2, 20)];
        cs[0].movement.grounded = false;
        swing(
            &mut world(60, 60),
            &mut cs,
            &mut pool(4),
            Input::KICK,
            (-1, 0),
            3,
        );
        assert_eq!(cs[0].velocity, (448, -192));
    }

    #[test]
    fn kicked_dummy_lands_in_acid_and_burns() {
        let mut game = Game::arena(42);
        // Dummy 2 stands at columns 210 to 215, the acid starts at 218.
        game.characters[0].position = (202 * CELL + CELL / 2, 142 * CELL);
        game.step(Input {
            held: Input::KICK,
            aim: (8, -1),
        });
        let mut burned = false;
        for t in 0..240 {
            game.step(Input::default());
            let dummy = &game.characters()[2];
            if t == 1 {
                assert_eq!(dummy.health, FULL_HEALTH - KICK_HIT, "kick lands on tick 2");
                assert!(dummy.velocity.0 > 900);
            }
            let x = dummy.position.0 / CELL;
            if t > 1 && (218..258).contains(&x) && dummy.health < FULL_HEALTH - KICK_HIT {
                burned = true;
                break;
            }
        }
        assert!(burned, "{:?}", game.characters()[2]);
    }

    #[test]
    fn full_pool_unknown_blade_and_world_edges_are_safe() {
        // Every slot taken: hits land, the grid stays as it is.
        let mut w = world(80, 60);
        fill(&mut w, 26, 30, 14, 12, Regolith);
        fill(&mut w, 30, 20, 1, 30, Alloy);
        let grid = w.cells().to_vec();
        let parked = Flying {
            owner: 2,
            cell: Cell::new(Coolant),
            position: (5 * CELL, 5 * CELL),
            velocity: (0, 0),
            landing: (5, 5),
            stopped: false,
            handled: 0,
        };
        let mut f = vec![Some(parked); MAX_FLYING];
        let mut cs = [actor(20, 30), actor(28, 30)];
        swing(&mut w, &mut cs, &mut f, Input::ATTACK, (1, 0), 18);
        swing(&mut w, &mut cs, &mut f, Input::KICK, (1, 0), 16);
        assert_eq!(w.cells(), grid);
        assert_eq!(cs[1].pending_damage, BLADE_HIT + KICK_HIT);
        assert_eq!((cs[0].swing.lifted, cs[0].swing.cut), (0, 0));

        // An unknown blade does nothing, the kick still works, and a blade
        // that becomes unknown mid-swing ends it.
        let mut cs = [actor(20, 30), actor(28, 30)];
        cs[0].loadout.melee = 200;
        swing(&mut w, &mut cs, &mut pool(4), Input::ATTACK, (1, 0), 5);
        assert_eq!(
            (cs[0].swing.action, cs[1].pending_damage),
            (Action::Idle, 0)
        );
        swing(
            &mut w,
            &mut cs,
            &mut pool(4),
            Input::ATTACK | Input::KICK,
            (1, 0),
            5,
        );
        assert_eq!(
            (cs[0].swing.action, cs[1].pending_damage),
            (Action::Kick, KICK_HIT)
        );
        let mut cs = [actor(20, 30), actor(28, 30)];
        swing(&mut w, &mut cs, &mut pool(4), Input::ATTACK, (1, 0), 1);
        cs[0].loadout.melee = 7;
        step(&mut w, &mut cs, &mut pool(4));
        assert_eq!(cs[0].swing.action, Action::Idle);

        // Corners, extreme aims and dust up to every edge.
        for (x, y) in [(0, 0), (34, 0), (0, 28), (34, 28), (1, 1), (33, 27)] {
            for aim in EIGHT.iter().copied().chain([
                (i16::MIN, i16::MIN),
                (i16::MAX, i16::MIN),
                (0, i16::MAX),
            ]) {
                for held in [Input::ATTACK, Input::KICK] {
                    let mut w = world(40, 40);
                    fill(&mut w, 0, 0, 40, 40, Regolith);
                    fill(&mut w, 0, 0, 40, 1, Alloy);
                    fill(&mut w, 39, 0, 1, 40, Alloy);
                    let mut f = pool(600);
                    let before = totals(&w, &f);
                    let mut c = actor(x, y);
                    c.movement.grounded = false;
                    swing(&mut w, &mut [c], &mut f, held, aim, 18);
                    let after = totals(&w, &f);
                    assert_eq!(after[Coolant as usize], before[Coolant as usize]);
                    assert_eq!(
                        after[Alloy as usize] + after[Regolith as usize],
                        before[Alloy as usize] + before[Regolith as usize]
                    );
                }
            }
        }
    }

    #[test]
    fn material_counts_stay_exact_on_every_tick() {
        for slots in [MAX_FLYING, 7] {
            let mut w = world(100, 70);
            let mut seed = 0x2545f4914f6cdd1d_u64;
            let mut roll = |n: u64| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed % n
            };
            for i in 0..100 * 70 {
                let m = match roll(10) {
                    0..=2 => Regolith,
                    3 => Coolant,
                    4 => Alloy,
                    _ => continue,
                };
                w.set(i % 100, i / 100, Cell::new(m)).unwrap();
            }
            fill(&mut w, 20, 20, 30, 14, Empty);
            let mut f = pool(slots);
            let mut cs = [actor(30, 22), actor(38, 22), actor(24, 22)];
            let start = totals(&w, &f);
            let mut cut = 0;
            for t in 0..400 {
                let held = [Input::ATTACK, Input::KICK][(t / 20) % 2];
                let aim = EIGHT[t / 40 % 8];
                press(
                    &mut cs[0],
                    if t % 20 == 0 { held } else { 0 },
                    (aim.0 * 9, aim.1 * 9),
                );
                let before = cs[0].swing.cut;
                step(&mut w, &mut cs, &mut f);
                cut += usize::from(cs[0].swing.cut - if cs[0].swing.age == 0 { 0 } else { before });
                let now = totals(&w, &f);
                assert_eq!(now[Coolant as usize], start[Coolant as usize], "tick {t}");
                assert_eq!(now[Alloy as usize], start[Alloy as usize] - cut, "tick {t}");
                assert_eq!(
                    now[Regolith as usize],
                    start[Regolith as usize] + cut,
                    "tick {t}"
                );
                debris::step(&mut w, &cs, &mut f);
                assert_eq!(totals(&w, &f), now, "tick {t}");
                w.step();
                assert_eq!(totals(&w, &f), now, "tick {t}");
            }
            assert!(cut > 0);
        }
    }

    /// Mirror x for cells, flying positions (whole width) and body corners.
    fn flip(w: &World) -> World {
        let mut m = world(w.width(), w.height());
        for y in 0..w.height() {
            for x in 0..w.width() {
                m.set(w.width() - 1 - x, y, w.get(x, y).unwrap()).unwrap();
            }
        }
        m
    }
    fn mirror_character(width: i32, c: &Character) -> Character {
        let mut m = *c;
        // Fractions are never 0 here, so f maps to CELL - f inside the
        // mirrored box.
        m.position.0 = (width - WIDTH + 1) * CELL - c.position.0;
        m.velocity.0 = -c.velocity.0;
        m.facing_right = !c.facing_right;
        m.input.aim.0 = -c.input.aim.0;
        m.swing.aim.0 = -c.swing.aim.0;
        m
    }
    fn mirror_flying(width: i32, f: &Option<Flying>) -> Option<Flying> {
        f.map(|mut f| {
            f.position.0 = width * CELL - f.position.0;
            f.velocity.0 = -f.velocity.0;
            f.landing.0 = width as u32 - 1 - f.landing.0;
            f
        })
    }

    #[test]
    fn left_and_right_mirror_exactly() {
        let materials = [
            Empty, Empty, Empty, Regolith, Regolith, Coolant, Acid, Alloy,
        ];
        for scene in 0..120_u64 {
            let mut seed = scene.wrapping_mul(0x9e3779b97f4a7c15) | 1;
            let mut roll = |n: i32| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (seed % n as u64) as i32
            };
            let (width, height) = (50, 44);
            let mut w = world(width as u32, height as u32);
            for y in 0..height {
                for x in 0..width {
                    let m = materials[roll(8) as usize];
                    w.set(x as u32, y as u32, Cell::new(m)).unwrap();
                }
            }
            let place = |roll: &mut dyn FnMut(i32) -> i32| {
                let mut c = Character::new(
                    (
                        roll(width - WIDTH + 1) * CELL + 1 + roll(CELL - 1),
                        roll(height - HEIGHT + 1) * CELL + roll(CELL),
                    ),
                    Loadout::default(),
                );
                c.hand = Hand::Sword;
                c.facing_right = roll(2) == 0;
                c.movement.grounded = roll(2) == 0;
                c.velocity = (roll(400) - 200, roll(400) - 200);
                c
            };
            let mut cs: Vec<Character> = (0..4).map(|_| place(&mut roll)).collect();
            cs[2].loadout.armour = PLATE;
            let slots = [MAX_FLYING, 30, 3][roll(3) as usize];
            let mut f = pool(slots);
            for slot in f.iter_mut().take(roll(slots as i32 + 1) as usize) {
                let x = roll(width * CELL);
                let y = roll(height * CELL);
                *slot = Some(Flying {
                    owner: roll(4) as u8,
                    cell: Cell::new([Regolith, Coolant, Acid][roll(3) as usize]),
                    position: (x, y),
                    velocity: (roll(1200) - 600, roll(1200) - 600),
                    landing: ((x / CELL) as u32, (y / CELL) as u32),
                    stopped: roll(4) == 0,
                    handled: roll(256) as u8,
                });
            }
            let mut mw = flip(&w);
            let mut mcs: Vec<Character> = cs.iter().map(|c| mirror_character(width, c)).collect();
            let mut mf: Vec<_> = f.iter().map(|f| mirror_flying(width, f)).collect();
            let attacker = roll(4) as usize;
            let presses: Vec<(u32, u16, (i16, i16))> = (0..4)
                .map(|_| {
                    let held =
                        [Input::ATTACK, Input::KICK, Input::ATTACK | Input::KICK][roll(3) as usize];
                    let aim = match roll(3) {
                        0 => (0, 0),
                        1 => EIGHT[roll(8) as usize],
                        _ => (roll(61) as i16 - 30, roll(61) as i16 - 30),
                    };
                    (roll(60) as u32, held, aim)
                })
                .collect();
            for t in 0..60 {
                for c in cs.iter_mut().chain(mcs.iter_mut()) {
                    release(c);
                }
                for &(at, held, aim) in &presses {
                    if at == t {
                        press(&mut cs[attacker], held, aim);
                        press(&mut mcs[attacker], held, (-aim.0, aim.1));
                    }
                }
                step(&mut w, &mut cs, &mut f);
                step(&mut mw, &mut mcs, &mut mf);
                assert_eq!(flip(&w).cells(), mw.cells(), "scene {scene} tick {t}");
                for (c, m) in cs.iter().zip(&mcs) {
                    assert_eq!(
                        format!("{:?}", mirror_character(width, c)),
                        format!("{m:?}"),
                        "scene {scene} tick {t}"
                    );
                }
                for (a, b) in f.iter().zip(&mf) {
                    assert_eq!(
                        format!("{:?}", mirror_flying(width, a)),
                        format!("{b:?}"),
                        "scene {scene} tick {t}"
                    );
                }
            }
        }
    }

    /// The same place, crouched on the same feet.
    fn crouched(mut c: Character) -> Character {
        c.movement.low = true;
        c.position.1 += (HEIGHT - LOW) * CELL;
        c
    }

    #[test]
    fn a_high_swing_misses_a_crouching_body() {
        for side in [1, -1] {
            for (aim, ducks) in [((side, -3), true), ((side, 0), false)] {
                for low in [false, true] {
                    let mut w = world(80, 40);
                    let target = actor(30 + i32::from(side) * 10, 10);
                    let target = if low { crouched(target) } else { target };
                    let mut cs = [actor(30, 10), target];
                    swing(&mut w, &mut cs, &mut pool(8), Input::ATTACK, aim, 18);
                    let hit = if low && ducks { 0 } else { BLADE_HIT };
                    assert_eq!(cs[1].pending_damage, hit, "{aim:?} low {low}");
                }
            }
        }
    }

    #[test]
    fn a_low_swing_starts_lower() {
        // Straight up from the row of the shoulder: 13 more rows.
        for (low, shoulder) in [(false, 22), (true, 27)] {
            for (row, reached) in [(shoulder - 13, true), (shoulder - 14, false)] {
                let mut w = world(60, 60);
                fill(&mut w, 22, row, 1, 1, Regolith);
                let c = actor(20, 20);
                let mut cs = [if low { crouched(c) } else { c }];
                swing(&mut w, &mut cs, &mut pool(8), Input::ATTACK, (0, -1), 18);
                let moved = material(&w, 22, row) == Empty;
                assert_eq!(moved, reached, "low {low} row {row}");
            }
        }
    }

    /// Standing, the kick box is ten rows from the feet up. Crouching, it ends
    /// at the head, so nothing above a thin ceiling moves.
    #[test]
    fn a_crouching_kick_stays_below_its_own_head() {
        for low in [false, true] {
            let mut w = world(60, 40);
            fill(&mut w, 26, 10, 8, 12, Regolith);
            let c = actor(20, 10);
            let mut cs = [if low { crouched(c) } else { c }];
            let mut f = pool(200);
            swing(&mut w, &mut cs, &mut f, Input::KICK, (1, 0), 16);
            let first = 22 - if low { LOW } else { 10 };
            for y in 10..22 {
                let expected = if y < first { Regolith } else { Empty };
                assert_eq!(material(&w, 26, y), expected, "low {low} row {y}");
            }
        }
        // A kick from either pose reaches a crouching body.
        for low in [false, true] {
            let c = actor(20, 10);
            let mut cs = [if low { crouched(c) } else { c }, crouched(actor(28, 10))];
            swing(
                &mut world(60, 40),
                &mut cs,
                &mut pool(8),
                Input::KICK,
                (1, 0),
                16,
            );
            assert_eq!(cs[1].pending_damage, KICK_HIT);
        }
    }
}
