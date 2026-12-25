use crate::{
    Action, CELL, Character, GRAVITY, HEIGHT, Input, LOW, WIDTH,
    items::{ARMOUR, OUTFITS},
};
use sim::{
    Material::{self, *},
    World,
};

const STEP_HEIGHT: i32 = 4;
const MAX_FALL: i32 = 5 * CELL / 2;
const SWIM_LIMIT: i32 = 3 * CELL / 4;
const JUMP_WINDOW: u8 = 6;
const JET_HOLD: u16 = 10;
const ESCAPE_RADIUS: i32 = 8;
/// A body at rest sits here within its cell, equally far from both sides.
/// Moving bodies never stop on fraction 0, so mirroring f to CELL - f is exact
/// and 0 only marks a body that was just placed.
const MIDDLE: i32 = CELL / 2;
/// Battery units are half jet ticks, so air recharge is half a tick per tick.
const JET_COST: u16 = 2;
const GROUND_RECHARGE: u16 = 8;
const AIR_RECHARGE: u16 = 1;
/// Two loose grains carry the body and one does not.
const DUST_SUPPORT: usize = 2;
/// A crouching body moves at this percentage of its running speed.
const LOW_RUN: i32 = 40;
/// Liquid controls the body once it fills one third of a standing one. The same
/// four rows count for a crouching body, or it would stand up and duck in turns.
const SWIM_CELLS: i32 = WIDTH * HEIGHT / 3;

fn material(w: &World, x: i32, y: i32) -> Material {
    w.get(x as u32, y as u32).map_or(Alloy, |c| c.material)
}

fn blocked(w: &World, x: i32, y: i32, h: i32) -> bool {
    (y..y + h).any(|j| (x..x + WIDTH).any(|i| material(w, i, j) == Alloy))
}

fn dust(w: &World, x: i32, row: i32) -> bool {
    (x..x + WIDTH)
        .filter(|&i| material(w, i, row) == Regolith)
        .count()
        >= DUST_SUPPORT
}

fn supported(w: &World, x: i32, feet: i32) -> bool {
    (x..x + WIDTH).any(|i| material(w, i, feet) == Alloy) || dust(w, x, feet)
}

fn liquid(w: &World, x: i32, y: i32, h: i32) -> i32 {
    (y..y + h)
        .map(|j| {
            (x..x + WIDTH)
                .filter(|&i| matches!(material(w, i, j), Acid | Coolant))
                .count() as i32
        })
        .sum()
}

// Only search after a paint overlap. Minimise squared distance, then row, then column.
fn escape(w: &World, x: i32, y: i32, h: i32) -> Option<(i32, i32)> {
    let range = -ESCAPE_RADIUS..=ESCAPE_RADIUS;
    let mut best = ESCAPE_RADIUS * ESCAPE_RADIUS + 1;
    let mut spot = None;
    for dy in range.clone() {
        for dx in range.clone() {
            let d = dx * dx + dy * dy;
            if d < best && !blocked(w, x + dx, y + dy, h) {
                spot = Some((x + dx, y + dy));
                best = d;
            }
        }
    }
    spot
}

// Test headroom over the old footprint before moving across a riser.
fn traverse(w: &World, x: i32, y: i32, h: i32, dir: i32, walking: bool) -> Option<i32> {
    let next = x + dir;
    for rise in 0..=if walking { STEP_HEIGHT } else { 0 } {
        let top = y - rise;
        if rise > 0 && (x..x + WIDTH).any(|i| material(w, i, top) == Alloy) {
            break;
        }
        if !(blocked(w, next, top, h) || walking && dust(w, next, top + h - 1)) {
            return Some(top);
        }
    }
    None
}

fn horizontal(w: &World, c: &mut Character, walking: bool, buried: bool) {
    let dir = c.velocity.0.signum();
    if dir == 0 {
        return;
    }
    let mut target = c.position.0 + c.velocity.0;
    // A move that ends on a cell boundary crosses it, whichever way it goes.
    if target % CELL == 0 {
        target += dir;
    }
    let h = c.height();
    let goal = target.div_euclid(CELL);
    let mut x = c.position.0 / CELL;
    // Also probe the column after the goal, so pushing on a wall gives no speed.
    loop {
        let y = c.position.1 / CELL;
        let mut step = traverse(w, x, y, h, dir, walking && supported(w, x, y + h));
        // Shallow dust is a step. A deeply buried body wades through instead.
        if step.is_none() && buried {
            step = traverse(w, x, y, h, dir, false);
        }
        let Some(top) = step else {
            // Stopped in column x. The end of step centres it.
            c.velocity.0 = 0;
            c.position.0 = x * CELL;
            return;
        };
        if x == goal {
            break;
        }
        if top != y {
            c.position.1 = top * CELL;
        }
        x += dir;
    }
    c.position.0 = target;
}

fn vertical(w: &World, c: &mut Character) {
    let x = c.position.0 / CELL;
    let target = c.position.1 + c.velocity.1;
    let dir = c.velocity.1.signum();
    let h = c.height();
    let mut y = c.position.1 / CELL;
    while y != target.div_euclid(CELL) {
        let hit = if dir > 0 {
            supported(w, x, y + h)
        } else {
            (x..x + WIDTH).any(|i| material(w, i, y - 1) == Alloy)
        };
        if hit {
            c.position.1 = y * CELL;
            c.velocity.1 = 0;
            return;
        }
        y += dir;
    }
    c.position.1 = target;
}

fn launch(c: &mut Character) {
    c.velocity.1 = -OUTFITS[c.loadout.outfit as usize].jump;
    c.movement.late_jump = 0;
    c.movement.early_jump = 0;
    c.movement.jump_held = u16::from(c.input.held & Input::JUMP != 0);
    c.movement.grounded = false;
}

/// Crouch or stand up with the feet where they are. Down is held on land. A
/// jump stands up first, also one pressed just before landing. Only metal
/// overhead keeps a body low, and [`accelerate`] refuses it the jump and jet.
fn posture(w: &World, c: &mut Character, ground: bool, swimming: bool) {
    let tall = HEIGHT - LOW;
    let jump = c.input.held & Input::JUMP != 0 || c.movement.early_jump > 0;
    let wants = c.input.held & Input::DOWN != 0 && !swimming && !jump;
    if c.movement.low {
        let (x, y) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
        if !wants && !blocked(w, x, y - tall, tall) {
            c.movement.low = false;
            c.position.1 -= tall * CELL;
        }
    } else if wants && ground {
        c.movement.low = true;
        c.position.1 += tall * CELL;
    }
}

fn accelerate(c: &mut Character, ground: bool, swimming: bool) {
    let outfit = &OUTFITS[c.loadout.outfit as usize];
    let armour = &ARMOUR[c.loadout.armour as usize];
    let held = c.input.held;
    let dir = i32::from(held & Input::RIGHT != 0) - i32::from(held & Input::LEFT != 0);
    // Look at the aim, also when running away from it. An attack keeps the side
    // it started on. An aim straight up, down or at the body changes nothing.
    if c.swing.action == Action::Idle && c.input.aim.0 != 0 {
        c.facing_right = c.input.aim.0 > 0;
    }
    let speed = outfit.run * i32::from(armour.run_percent) / 100;
    let speed = if c.movement.low {
        speed * LOW_RUN / 100
    } else {
        speed
    };
    let accel = if ground {
        outfit.ground_accel
    } else {
        outfit.air_accel
    };
    // Approach the target even after external impulses (kick, recoil).
    c.velocity.0 += (dir * speed - c.velocity.0).clamp(-accel, accel);
    if swimming {
        c.velocity.0 = c.velocity.0.clamp(-SWIM_LIMIT, SWIM_LIMIT);
    }

    // Holding jump stands up, so a body that is still low has no room for one.
    let jump = held & Input::JUMP != 0 && !c.movement.low;
    let pressed = jump && c.pressed & Input::JUMP != 0;
    if ground {
        c.movement.late_jump = JUMP_WINDOW;
    }
    if pressed && (ground || swimming || c.movement.late_jump > 0) {
        launch(c);
    } else if pressed {
        // A fresh air press arms the jet immediately, even while recharging.
        c.movement.jump_held = JET_HOLD;
        c.movement.early_jump = JUMP_WINDOW;
    } else {
        c.movement.jump_held = if jump {
            c.movement.jump_held.saturating_add(1)
        } else {
            0
        };
    }
    if !ground {
        c.movement.late_jump = c.movement.late_jump.saturating_sub(1);
    }
    let gravity = if swimming && held & Input::DOWN == 0 {
        GRAVITY / 2
    } else {
        GRAVITY
    };
    c.velocity.1 = (c.velocity.1 + gravity).min(if swimming { SWIM_LIMIT } else { MAX_FALL });
    c.movement.jet = c.movement.jump_held >= JET_HOLD && c.energy >= JET_COST;
    if c.movement.jet {
        c.velocity.1 = (c.velocity.1 - outfit.thrust).max(-outfit.max_rise);
        c.energy -= JET_COST;
    } else {
        let recharge = if ground {
            GROUND_RECHARGE
        } else {
            AIR_RECHARGE
        };
        c.energy = (c.energy + recharge).min(outfit.capacity);
    }
}

/// Advance one living body against the grid before the material simulation.
pub fn step(w: &World, c: &mut Character) {
    let (mut x, mut y) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
    let mut h = c.height();
    if blocked(w, x, y, h) {
        let Some(spot) = escape(w, x, y, h) else {
            *c = Character::new(c.spawn, c.loadout);
            return;
        };
        (x, y) = spot;
        c.position = (x * CELL, y * CELL);
        c.velocity = (0, 0);
    }
    // Spawns and rescues place the body on the cell edge. Centre it before it moves.
    if c.position.0 % CELL == 0 {
        c.position.0 += MIDDLE;
    }
    let mut wet = liquid(w, x, y, h);
    let ground = c.velocity.1 >= 0 && supported(w, x, y + h);
    posture(w, c, ground, wet >= SWIM_CELLS);
    if c.height() != h {
        h = c.height();
        y = c.position.1.div_euclid(CELL);
        wet = liquid(w, x, y, h);
    }
    let swimming = wet >= SWIM_CELLS;
    accelerate(c, ground, swimming);
    let airborne = !c.movement.grounded;

    // Dust passes through the torso. Lift at most one row when it reaches the soles.
    let buried = dust(w, x, y + h - 1) && c.velocity.1 >= 0;
    if buried {
        c.velocity.1 = 0;
        if !blocked(w, x, y - 1, h) {
            c.position.1 = (y - 1) * CELL;
        }
    }
    horizontal(w, c, ground && c.velocity.1 >= 0, buried);
    let impact = c.velocity.1.max(0);
    vertical(w, c);
    x = c.position.0 / CELL;
    y = c.position.1 / CELL;
    let now = liquid(w, x, y, h);
    c.movement.landing_speed = if wet == 0 && now > 0 { impact } else { 0 };
    c.movement.submerged = now >= SWIM_CELLS;
    if c.movement.submerged {
        c.velocity.1 = c.velocity.1.min(SWIM_LIMIT);
        c.velocity.0 = c.velocity.0.clamp(-SWIM_LIMIT, SWIM_LIMIT);
    }
    c.movement.grounded = c.velocity.1 >= 0 && supported(w, x, y + h);
    if c.movement.grounded {
        c.position.1 = y * CELL;
        c.velocity.1 = 0;
        if c.movement.early_jump > 0 {
            launch(c);
        } else if !c.movement.jet && (airborne || c.movement.jump_held >= JET_HOLD) {
            // Landing restarts the hold unless the jet is carrying the body. So does
            // an empty battery, which must recharge before the feet leave the ground.
            c.movement.jump_held = 0;
        }
    }
    if c.velocity.0 == 0 {
        c.position.0 = x * CELL + MIDDLE;
    }
    // The press tick is free, then the stored jump lasts JUMP_WINDOW more ticks.
    if c.pressed & Input::JUMP == 0 {
        c.movement.early_jump = c.movement.early_jump.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Loadout;
    use sim::Cell;

    fn actor(x: i32, y: i32) -> Character {
        Character::new((x * CELL, y * CELL), Loadout::default())
    }
    /// Where a body at rest in column x keeps its left edge.
    fn mid(x: i32) -> i32 {
        x * CELL + MIDDLE
    }
    fn tick(w: &World, c: &mut Character, held: u16) {
        c.pressed = held & !c.input.held;
        c.input.held = held;
        step(w, c);
    }
    fn fill(w: &mut World, x: u32, y: u32, width: u32, height: u32, m: Material) {
        for j in y..y + height {
            for i in x..x + width {
                w.set(i, j, Cell::new(m)).unwrap();
            }
        }
    }

    #[test]
    fn flat_run_and_jump_arc() {
        let w = World::new(200, 60, 42).unwrap();
        let mut c = actor(0, 48);
        for i in 1..=30 {
            tick(&w, &mut c, Input::RIGHT);
            assert_eq!(c.velocity, ((24 * i).min(320), 0));
        }
        assert_eq!(c.position, (MIDDLE + 7624, 48 * CELL));
        tick(&w, &mut c, Input::JUMP);
        assert_eq!(c.velocity, (296, -345));
        let mut top = c.position.1;
        for _ in 0..50 {
            tick(&w, &mut c, 0);
            top = top.min(c.position.1);
        }
        assert_eq!(48 * CELL - top, 3894);
        assert!(c.movement.grounded);
    }

    #[test]
    fn steps_thin_wall_and_headroom() {
        for (height, roof, passes) in [
            (4, false, true),
            (5, false, false),
            (30, false, false),
            (4, true, false),
        ] {
            let mut w = World::new(80, 40, 42).unwrap();
            fill(&mut w, 30, 40 - height, 1, height, Alloy);
            if roof {
                fill(&mut w, 24, 25, 1, 1, Alloy);
            }
            let mut c = actor(0, 28);
            for _ in 0..30 {
                tick(&w, &mut c, Input::RIGHT);
            }
            if passes {
                assert!(c.position.0 > 24 * CELL);
                assert_eq!(c.position.1, 24 * CELL);
            } else {
                assert_eq!(c.position, (mid(24), 28 * CELL));
                for _ in 0..3 {
                    tick(&w, &mut c, Input::LEFT);
                }
                assert!(c.position.0 < 24 * CELL && c.facing_right, "no aim");
            }
        }
    }

    #[test]
    fn sealed_edges_ceiling_and_release() {
        let mut w = World::new(30, 24, 42).unwrap();
        fill(&mut w, 0, 5, 10, 1, Alloy);
        for (x, dir, ceiling) in [(0, Input::LEFT, 6), (24, Input::RIGHT, 0)] {
            let mut c = actor(x, 12);
            for _ in 0..30 {
                tick(&w, &mut c, dir | Input::JUMP);
            }
            assert_eq!(c.position, (mid(x), ceiling * CELL));
            assert_eq!(c.velocity, (0, 0));
            tick(&w, &mut c, 0);
            assert!(c.position.1 > ceiling * CELL);
        }
    }

    #[test]
    fn dust_support_and_running_over_pile() {
        let mut w = World::new(120, 48, 42).unwrap();
        for h in 0..12 {
            fill(&mut w, 38 + h, 47 - h, 23 - 2 * h, 1, Regolith);
        }
        let mut c = actor(0, 36);
        let mut top = c.position.1;
        for _ in 0..85 {
            tick(&w, &mut c, Input::RIGHT);
            top = top.min(c.position.1);
            w.step();
        }
        assert_eq!(top, 25 * CELL);
        assert!(c.position.0 > 80 * CELL && c.movement.grounded);
        for grains in [1, 2] {
            fill(&mut w, 10, 47, grains, 1, Regolith);
            let mut c = actor(10, 35);
            for _ in 0..300 {
                tick(&w, &mut c, 0);
                if grains == 2 {
                    assert_eq!((c.position, c.velocity), ((mid(10), 35 * CELL), (0, 0)));
                }
                w.step();
            }
            assert_eq!(c.position.1, (37 - grains as i32) * CELL);
        }
    }

    #[test]
    fn landing_on_a_slope_while_running_stays_on_top() {
        let mut w = World::new(140, 120, 42).unwrap();
        for h in 0..60 {
            fill(&mut w, 60 + h, 119 - h, 80 - h, 1, Regolith);
        }
        let mut c = actor(40, 108);
        for t in 0..60 {
            let held = if t == 10 { Input::JUMP } else { 0 };
            tick(&w, &mut c, Input::RIGHT | held);
            // One row of contact may last a tick. Running must never dig deeper.
            let sole = c.position.1 / CELL + HEIGHT - 1;
            assert!(!dust(&w, c.position.0 / CELL, sole - 1), "tick {t}");
            w.step();
        }
        assert!(c.movement.grounded && c.position.1 < 75 * CELL);
    }

    #[test]
    fn falling_slabs_in_open_and_in_shaft() {
        for thickness in [6, 12, 20, 30, 40] {
            for shaft in [false, true] {
                let mut w = World::new(44, 72, 42).unwrap();
                if shaft {
                    for x in [18, 25] {
                        fill(&mut w, x, 0, 1, 72, Alloy);
                    }
                }
                let (left, width) = if shaft { (19, 6) } else { (9, 26) };
                fill(&mut w, left, 2, width, thickness, Regolith);
                let mut c = actor(19, 60);
                for t in 0..160 {
                    let before = c.position.1;
                    tick(&w, &mut c, 0);
                    assert!(
                        if dust(&w, 19, before / CELL + HEIGHT - 1) {
                            c.position.1 == (before / CELL - 1) * CELL
                        } else {
                            c.position.1 / CELL >= before / CELL
                        },
                        "{thickness} {shaft} {t}"
                    );
                    if t < 70 - thickness {
                        assert_eq!(c.position, (mid(19), 60 * CELL));
                    }
                    w.step();
                }
                assert!(c.movement.grounded && c.position.1 < c.spawn.1);
                assert!(!dust(&w, 19, c.position.1 / CELL + HEIGHT - 1));
                if shaft {
                    assert_eq!(c.position.1, (60 - thickness as i32) * CELL);
                }
                assert_eq!(
                    w.cells().iter().filter(|v| v.material == Regolith).count(),
                    (width * thickness) as usize
                );
            }
        }
    }

    #[test]
    fn burial_stops_under_metal() {
        let mut w = World::new(30, 40, 42).unwrap();
        fill(&mut w, 0, 25, 30, 1, Alloy);
        fill(&mut w, 0, 30, 30, 10, Regolith);
        let mut c = actor(5, 28);
        for _ in 0..20 {
            tick(&w, &mut c, 0);
        }
        assert_eq!(c.position.1, 26 * CELL);
    }

    #[test]
    fn painted_metal_nearest_then_respawn() {
        let mut w = World::new(60, 60, 42).unwrap();
        let mut c = actor(0, 48);
        c.position = (20 * CELL, 20 * CELL);
        c.energy = 0;
        fill(&mut w, 22, 25, 1, 1, Alloy);
        c.velocity = (300, -300);
        tick(&w, &mut c, 0);
        assert_eq!(c.velocity, (0, GRAVITY));
        assert_eq!(c.position.0, mid(23));
        fill(&mut w, 15, 12, 22, 28, Alloy);
        tick(&w, &mut c, 0);
        assert_eq!((c.position, c.energy), (c.spawn, 200));
    }

    #[test]
    fn one_third_liquid_is_inclusive() {
        let mut w = World::new(40, 40, 42).unwrap();
        fill(&mut w, 0, 8, 6, 4, Coolant);
        for (m, expected) in [(Empty, false), (Acid, true)] {
            fill(&mut w, 0, 8, 1, 1, m);
            let mut c = actor(0, 0);
            tick(&w, &mut c, 0);
            assert_eq!(c.movement.submerged, expected);
            assert_eq!(c.velocity.1, if expected { 8 } else { 16 });
        }
    }

    #[test]
    fn liquid_entry_stroke_sink_and_jet() {
        let mut w = World::new(80, 80, 42).unwrap();
        fill(&mut w, 0, 30, 80, 50, Coolant);
        fill(&mut w, 0, 30, 3, 50, Acid);
        let mut c = actor(0, 17);
        c.velocity.1 = 500;
        tick(&w, &mut c, 0);
        assert_eq!(c.movement.landing_speed, 516);
        assert!(!c.movement.submerged);
        tick(&w, &mut c, 0);
        assert_eq!(c.movement.landing_speed, 0);
        assert!(!c.movement.submerged);
        tick(&w, &mut c, 0);
        assert!(c.movement.submerged);
        assert_eq!(c.velocity.1, 192);
        c.velocity = (320, 0);
        tick(&w, &mut c, Input::RIGHT);
        assert_eq!(c.velocity, (192, 8));
        tick(&w, &mut c, Input::DOWN);
        assert_eq!(c.velocity.1, 24);
        c.position.1 = 50 * CELL;
        for i in 1..=10 {
            tick(&w, &mut c, Input::JUMP);
            assert!(c.velocity.1 < 0);
            assert_eq!(c.movement.jet, i == 10);
        }
    }

    #[test]
    fn gas_is_passable_and_impulses_cannot_skip_a_wall() {
        let mut w = World::new(80, 40, 42).unwrap();
        fill(&mut w, 0, 0, 80, 40, Plasma);
        fill(&mut w, 0, 28, 80, 6, Steam);
        fill(&mut w, 30, 0, 1, 40, Alloy);
        for (start, vx, end) in [(23, 1024, 24), (33, -1024, 31)] {
            let mut c = actor(start, 28);
            c.velocity.0 = vx;
            tick(&w, &mut c, 0);
            assert_eq!(c.position, (mid(end), 28 * CELL));
            assert_eq!(c.velocity, (0, 0));
        }
    }

    #[test]
    fn late_jump_expires_and_cannot_repeat() {
        let mut w = World::new(80, 80, 42).unwrap();
        fill(&mut w, 0, 30, 6, 1, Alloy);
        for delay in [6, 7] {
            let mut c = actor(5, 18);
            c.velocity.0 = 320;
            tick(&w, &mut c, Input::RIGHT);
            assert!(!c.movement.grounded);
            for _ in 1..delay {
                tick(&w, &mut c, Input::RIGHT);
            }
            tick(&w, &mut c, Input::JUMP);
            assert_eq!(c.velocity.1 == -345, delay == 6);
            assert_eq!(c.movement.jet, delay == 7);
            tick(&w, &mut c, 0);
            tick(&w, &mut c, Input::JUMP);
            assert!(c.movement.jet);
        }
    }

    #[test]
    fn early_jump_consumed_once_and_restarts_hold() {
        let w = World::new(30, 60, 42).unwrap();
        for delay in [6, 7] {
            let mut c = actor(0, 48);
            // First press slows the fall by 16, then gravity adds 16 per tick.
            c.velocity.1 = 256;
            c.position.1 -= (0..=delay).map(|t| 240 + 16 * t).sum::<i32>();
            for t in 0..=delay {
                tick(&w, &mut c, if t == 0 { Input::JUMP } else { 0 });
            }
            assert_eq!(c.velocity.1, if delay == 6 { -361 } else { 0 });
            assert_eq!(c.movement.early_jump, 0);
            for _ in 0..60 {
                tick(&w, &mut c, 0);
            }
            assert!(c.movement.grounded);
        }
        let mut c = actor(0, 45);
        c.velocity.1 = 300;
        for t in 1..=12 {
            tick(&w, &mut c, Input::JUMP);
            if t == 3 {
                assert_eq!((c.velocity.1, c.movement.jump_held), (-361, 1));
            }
            if t > 3 {
                assert_eq!(c.movement.jet, t == 12);
            }
        }
    }

    #[test]
    fn a_used_jump_cannot_fire_twice() {
        let w = World::new(30, 60, 42).unwrap();
        let mut c = actor(0, 48);
        for (held, vy, jet) in [(Input::JUMP, -345, false), (0, -329, false)] {
            tick(&w, &mut c, held);
            assert_eq!((c.velocity.1, c.movement.jet), (vy, jet));
        }
        // Still inside the late window, but the jump is spent. This is the jet.
        tick(&w, &mut c, Input::JUMP);
        assert_eq!((c.velocity.1, c.movement.jet), (-320, true));

        // An exact-height room lands the body again at once after an early jump.
        let mut w = World::new(30, 60, 42).unwrap();
        fill(&mut w, 0, 47, 30, 1, Alloy);
        let mut c = actor(0, 48);
        c.velocity.1 = -16;
        tick(&w, &mut c, Input::JUMP);
        assert_eq!((c.velocity.1, c.movement.early_jump), (-361, 0));
        tick(&w, &mut c, 0);
        assert_eq!((c.velocity.1, c.movement.grounded), (0, true));
    }

    #[test]
    fn air_control_and_speed_caps() {
        let w = World::new(80, 400, 42).unwrap();
        let mut c = actor(10, 100);
        for i in 1..=60 {
            tick(&w, &mut c, Input::RIGHT);
            assert_eq!(c.velocity, ((14 * i).min(320), (16 * i).min(640)));
            c.position.0 = 10 * CELL;
        }
        for i in 1..=80 {
            tick(&w, &mut c, Input::JUMP);
            // The cap absorbs gravity on the first jet tick.
            assert_eq!(c.velocity.1, (624 - 16 * i).max(-320));
        }
    }

    /// The same body seen in a mirror. Column x becomes width - WIDTH - x and
    /// fraction f becomes CELL - f, so the middle maps to itself.
    fn mirrored(w: &World, c: &Character) -> ((i32, i32), (i32, i32)) {
        let edge = (w.width() as i32 - WIDTH + 1) * CELL;
        (
            (edge - c.position.0, c.position.1),
            (-c.velocity.0, c.velocity.1),
        )
    }
    fn flip(w: &World) -> World {
        let mut m = World::new(w.width(), w.height(), 42).unwrap();
        for y in 0..w.height() {
            for x in 0..w.width() {
                m.set(w.width() - 1 - x, y, w.get(x, y).unwrap()).unwrap();
            }
        }
        m
    }
    fn swap(held: u16) -> u16 {
        let sides = Input::LEFT | Input::RIGHT;
        held & !sides
            | if held & Input::LEFT != 0 {
                Input::RIGHT
            } else {
                0
            }
            | if held & Input::RIGHT != 0 {
                Input::LEFT
            } else {
                0
            }
    }
    /// Step a body and its mirror image together and compare them exactly.
    /// The material rules have their own left and right order, so the second
    /// grid is a fresh flip of the first one, not a second simulation.
    fn mirror_run(
        w: &mut World,
        mut c: Character,
        ticks: u32,
        sand: bool,
        mut script: impl FnMut(u32) -> (u16, i32),
    ) -> Character {
        let mut m = c;
        m.spawn.0 = (w.width() as i32 - WIDTH) * CELL - c.spawn.0;
        m.position = m.spawn;
        m.facing_right = !c.facing_right;
        let mut other = flip(w);
        for t in 0..ticks {
            let (held, push) = script(t);
            c.velocity.0 += push;
            m.velocity.0 -= push;
            c.input.aim = ([9, 0, -9][(t / 5 % 3) as usize], 2);
            m.input.aim = (-c.input.aim.0, 2);
            tick(w, &mut c, held);
            tick(&other, &mut m, swap(held));
            assert_eq!((m.position, m.velocity), mirrored(w, &c), "tick {t}");
            assert_eq!(
                m.position.0.div_euclid(CELL),
                w.width() as i32 - WIDTH - c.position.0.div_euclid(CELL),
                "drawn cell, tick {t}"
            );
            assert_eq!(m.facing_right, !c.facing_right);
            assert_eq!(m.energy, c.energy);
            assert_eq!(
                format!("{:?}", m.movement),
                format!("{:?}", c.movement),
                "tick {t}"
            );
            if sand {
                w.step();
                other = flip(w);
            }
        }
        c
    }

    #[test]
    fn every_scene_mirrors_exactly() {
        let mut seen = [false; 6];
        for scene in 0..7 {
            let sand = matches!(scene, 2 | 3);
            for seed in 0..if sand { 6 } else { 24_u32 } {
                let mut w = World::new(90, 70, 42).unwrap();
                match scene {
                    // Steps, a low ledge and a pillar between the world edges.
                    1 => {
                        fill(&mut w, 20, 67, 20, 3, Alloy);
                        fill(&mut w, 25, 63, 9, 4, Alloy);
                        fill(&mut w, 55, 48, 14, 1, Alloy);
                        fill(&mut w, 75, 40, 1, 30, Alloy);
                    }
                    // A settling dust pile, and dust falling on the body.
                    2 => fill(&mut w, 38, 45, 17, 25, Regolith),
                    3 => fill(&mut w, 0, 5, 90, 20, Regolith),
                    4 => fill(&mut w, 0, 40, 90, 30, Coolant),
                    // A tight shaft with walls on both sides.
                    5 => {
                        fill(&mut w, 38, 0, 1, 70, Alloy);
                        fill(&mut w, 47, 20, 1, 50, Alloy);
                    }
                    // A ceiling that only a crouching body fits under.
                    6 => fill(&mut w, 20, 50, 50, 11, Alloy),
                    _ => {}
                }
                let start = [40, 0, 84][seed as usize % 3];
                let mut c = actor(start, if seed % 2 == 0 { 58 } else { 30 });
                if matches!(scene, 1 | 6) && seed % 3 == 0 || scene == 2 {
                    c = actor(start, 10);
                }
                c.loadout.outfit = (seed / 2 % 2) as u8;
                c.loadout.armour = (seed / 4 % 2) as u8;
                let mut random = seed * 7919 + scene + 1;
                let mut held = 0;
                if scene == 6 && seed % 3 == 1 {
                    // Start low in the gap, which is nine rows high.
                    c = actor(45, 63);
                    c.movement.low = true;
                }
                let end = mirror_run(&mut w, c, 200, sand, |t| {
                    random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    if t % 7 == 0 {
                        held = (random >> 20) as u16
                            & (Input::LEFT | Input::RIGHT | Input::JUMP | Input::DOWN);
                    }
                    // Rare shoves, also before the very first step.
                    let push = (random >> 16) as i32 % 1200 - 600;
                    (held, if t % 53 == 0 { push } else { 0 })
                });
                seen[0] |= end.movement.grounded;
                seen[1] |= end.movement.submerged;
                seen[2] |= !end.movement.grounded && !end.movement.submerged;
                seen[3] |= end.position.0 == mid(0) || end.position.0 == mid(84);
                seen[4] |= dust(
                    &w,
                    end.position.0 / CELL,
                    end.position.1 / CELL + end.height(),
                );
                seen[5] |= end.movement.low;
            }
        }
        assert_eq!(seen, [true; 6]);
    }

    #[test]
    fn a_boundary_landing_crosses_both_ways() {
        // 128 units from the middle end exactly on the boundary.
        let w = World::new(60, 40, 42).unwrap();
        for (held, push, x) in [(Input::RIGHT, 104, 21), (Input::LEFT, -104, 19)] {
            let mut c = actor(20, 28);
            c.velocity.0 = push;
            tick(&w, &mut c, held);
            assert_eq!(c.position.0, 20 * CELL + if x > 20 { 257 } else { -1 });
            assert_eq!(c.position.0.div_euclid(CELL), x);
        }
    }

    #[test]
    fn both_sides_start_together_and_clear_the_same_ledge() {
        for held in [Input::LEFT, Input::RIGHT] {
            // A spawn, a rescue and a coast to a stop all start alike.
            let w = World::new(120, 80, 42).unwrap();
            for case in 0..3 {
                let mut c = actor(57, 68);
                match case {
                    1 => {
                        let mut painted = World::new(120, 80, 42).unwrap();
                        fill(&mut painted, 57, 79, 6, 1, Alloy);
                        tick(&painted, &mut c, 0);
                        assert_eq!(c.position, (mid(57), 67 * CELL));
                        c.position.1 = 68 * CELL;
                    }
                    2 => {
                        c.velocity.0 = 100;
                        for _ in 0..10 {
                            tick(&w, &mut c, 0);
                        }
                    }
                    _ => {}
                }
                let x = c.position.0.div_euclid(CELL);
                let first = (1..9).find(|_| {
                    tick(&w, &mut c, held);
                    c.position.0.div_euclid(CELL) != x
                });
                assert_eq!(first, Some(3), "case {case}");
            }
            for (rows, cleared) in [(16, true), (17, false)] {
                let mut w = World::new(120, 80, 42).unwrap();
                fill(&mut w, 0, 70, 120, 10, Alloy);
                let left = if held == Input::LEFT { 0 } else { 63 };
                fill(&mut w, left, 70 - rows, 57, rows, Alloy);
                let mut c = actor(57, 58);
                for t in 0..60 {
                    tick(&w, &mut c, held | if t == 0 { Input::JUMP } else { 0 });
                }
                let top = if cleared { 58 - rows as i32 } else { 58 };
                assert_eq!(c.position.1, top * CELL, "{rows}");
            }
        }
    }

    #[test]
    fn any_single_ceiling_column_stops_the_head() {
        for column in 0..6 {
            let mut w = World::new(40, 60, 42).unwrap();
            fill(&mut w, 10 + column, 44, 1, 1, Alloy);
            let mut c = actor(10, 48);
            for _ in 0..3 {
                tick(&w, &mut c, Input::JUMP);
            }
            assert_eq!((c.position.1, c.velocity.1), (45 * CELL, 0), "{column}");
        }
    }

    #[test]
    fn steps_need_ground_underfoot() {
        // Jumping at a step rises freely instead of being placed on top of it.
        let mut w = World::new(60, 40, 42).unwrap();
        fill(&mut w, 26, 36, 20, 4, Alloy);
        let mut c = actor(20, 28);
        c.velocity.0 = 320;
        tick(&w, &mut c, Input::RIGHT | Input::JUMP);
        assert_eq!(c.position, (mid(20), 28 * CELL - 345));
        // Shoved across a gap, the body meets the far side as a wall.
        let mut w = World::new(80, 60, 42).unwrap();
        fill(&mut w, 0, 40, 20, 1, Alloy);
        fill(&mut w, 40, 36, 40, 1, Alloy);
        let mut c = actor(10, 28);
        c.velocity.0 = 40 * CELL;
        tick(&w, &mut c, 0);
        assert_eq!(c.position.0, mid(34));
        assert!(!c.movement.grounded);
    }

    #[test]
    fn jumping_out_of_dust_is_not_held_back() {
        let mut w = World::new(60, 60, 42).unwrap();
        fill(&mut w, 0, 30, 60, 30, Regolith);
        let mut c = actor(10, 38);
        tick(&w, &mut c, Input::JUMP);
        assert_eq!((c.position.1, c.velocity.1), (38 * CELL - 345, -345));
        assert!(!c.movement.grounded);
        tick(&w, &mut c, 0);
        assert_eq!(c.velocity.1, -329);
    }

    #[test]
    fn swim_stroke_recharge_and_plate_in_air() {
        let mut w = World::new(40, 90, 42).unwrap();
        fill(&mut w, 0, 0, 40, 90, Coolant);
        let mut c = actor(10, 50);
        c.energy = 0;
        tick(&w, &mut c, Input::JUMP);
        assert_eq!((c.velocity.1, c.energy), (-353, AIR_RECHARGE));

        let w = World::new(90, 400, 42).unwrap();
        let mut c = actor(0, 20);
        c.loadout.armour = crate::items::PLATE;
        for _ in 0..40 {
            tick(&w, &mut c, Input::RIGHT);
        }
        assert_eq!((c.velocity.0, c.movement.grounded), (272, false));
    }

    #[test]
    fn rescue_order_radius_and_respawn_loadout() {
        // Separate free spots around the painted body, as offsets from it.
        for (spots, expected) in [
            (vec![(-7, 0), (7, 0), (0, -7), (0, 7)], Some((0, -7))),
            (vec![(-7, 0), (7, 0), (0, 7)], Some((-7, 0))),
            (vec![(7, 0), (0, 7)], Some((7, 0))),
            (vec![(0, 8)], Some((0, 8))),
            (vec![(1, 8)], None),
        ] {
            let mut w = World::new(80, 60, 42).unwrap();
            fill(&mut w, 0, 0, 50, 60, Alloy);
            for &(dx, dy) in &spots {
                let (x, y) = (20 + dx, 20 + dy);
                fill(&mut w, x as u32, y as u32, 6, 12, Empty);
            }
            let mut c = actor(60, 48);
            c.loadout.outfit = 1;
            c.loadout.armour = 1;
            let loadout = c.loadout;
            c.position = (20 * CELL + 77, 20 * CELL + 99);
            c.velocity = (300, -300);
            tick(&w, &mut c, 0);
            assert_eq!(c.loadout, loadout);
            match expected {
                Some((dx, dy)) => {
                    assert_eq!(c.position.0, mid(20 + dx), "{spots:?}");
                    assert_eq!(c.position.1 / CELL, 20 + dy, "{spots:?}");
                    assert_eq!(c.velocity.0, 0);
                    assert!(c.velocity.1 >= 0);
                }
                None => assert_eq!((c.position, c.energy), (c.spawn, 280)),
            }
        }
    }

    #[test]
    fn every_landing_restarts_the_hold_except_under_thrust() {
        // One row of headroom lands the body long before the tenth held tick.
        let mut w = World::new(30, 60, 42).unwrap();
        fill(&mut w, 0, 46, 30, 1, Alloy);
        let mut c = actor(0, 48);
        let mut landed = 0;
        for t in 1..=30 {
            tick(&w, &mut c, Input::JUMP);
            if c.movement.grounded && landed == 0 {
                assert!(t < 10);
                assert_eq!(c.movement.jump_held, 0);
                landed = t;
            }
            if c.movement.jet {
                assert_eq!(t, landed + 10);
                break;
            }
        }
        assert!(landed > 0 && c.movement.jet);

        // A jet that is still slowing the fall carries on through the landing.
        let w = World::new(30, 60, 42).unwrap();
        let mut c = actor(0, 47);
        c.velocity.1 = 400;
        c.movement.jump_held = JET_HOLD;
        c.input.held = Input::JUMP;
        tick(&w, &mut c, Input::JUMP);
        assert!(c.movement.grounded && c.movement.jet);
        tick(&w, &mut c, Input::JUMP);
        assert!(c.movement.jet && c.velocity.1 < 0);
    }

    #[test]
    fn deeply_buried_body_wades_sideways() {
        let mut w = World::new(60, 60, 42).unwrap();
        fill(&mut w, 0, 20, 60, 40, Regolith);
        let mut c = actor(10, 30);
        for i in 1..=8 {
            tick(&w, &mut c, Input::RIGHT);
            assert_eq!((c.velocity.0, c.position.1), (24 * i, (30 - i) * CELL));
        }
        assert_eq!(c.position.0, mid(10) + 24 * 36);
    }

    #[test]
    fn escape_reaches_eight_cells_and_no_further() {
        for (depth, freed) in [(8, true), (9, false)] {
            let mut w = World::new(60, 40, 42).unwrap();
            fill(&mut w, 0, 0, 20 + depth, 40, Alloy);
            let mut c = actor(50, 28);
            c.position.0 = 20 * CELL;
            tick(&w, &mut c, 0);
            assert_eq!(c.position.0, if freed { mid(28) } else { 50 * CELL });
        }
    }

    #[test]
    fn outfits_hold_recharge_and_empty_battery() {
        let w = World::new(200, 280, 42).unwrap();
        for (id, run, thrust, capacity) in [(0, 320, 32, 200), (1, 241, 40, 280)] {
            let mut c = actor(0, 268);
            c.loadout.outfit = id;
            c.energy = 0;
            tick(&w, &mut c, 0);
            assert_eq!(c.energy, 8);
            for _ in 0..40 {
                tick(&w, &mut c, Input::RIGHT);
            }
            assert_eq!((c.velocity.0, c.energy), (run, capacity));
            for t in 1..=9 + capacity / 2 {
                let vy = c.velocity.1;
                tick(&w, &mut c, Input::JUMP);
                assert_eq!(c.movement.jet, t >= 10);
                if t == 10 {
                    assert_eq!(c.velocity.1, vy + 16 - thrust);
                }
            }
            assert_eq!(c.energy, 0);
            for energy in [1, 2, 0] {
                tick(&w, &mut c, Input::JUMP);
                assert_eq!((c.energy, c.movement.jet), (energy, energy == 0));
            }
        }
        let mut c = actor(0, 268);
        c.loadout.armour = crate::items::PLATE;
        for _ in 0..30 {
            tick(&w, &mut c, Input::RIGHT);
        }
        assert_eq!(c.velocity.0, 272);
    }

    #[test]
    fn holding_jump_on_the_ground_recharges_before_flying_again() {
        let w = World::new(12, 60, 42).unwrap();
        let mut c = actor(0, 48);
        c.energy = 0;
        c.input.held = Input::JUMP;
        c.movement.jump_held = JET_HOLD;
        // The jet spent its last units on the landing tick, so the feet are down
        // with the hold still armed. It restarts now and then counts as usual.
        c.movement.grounded = true;
        tick(&w, &mut c, Input::JUMP);
        for t in 1..=JET_HOLD {
            tick(&w, &mut c, Input::JUMP);
            assert_eq!(c.movement.jet, t == JET_HOLD, "tick {t}");
            assert_eq!(c.position.1 < c.spawn.1, t == JET_HOLD);
        }
        assert_eq!(c.energy, JET_HOLD * GROUND_RECHARGE - JET_COST);
    }

    #[test]
    fn tapping_cannot_sustain_flight() {
        let w = World::new(12, 500, 42).unwrap();
        for id in 0..=1 {
            // The slowest drain is the lift rig at 2 on, 3 off: 1,400 ticks.
            for (on, off) in (0..25).map(|i| (1 + i / 5, 1 + i % 5)) {
                let mut c = actor(0, 250);
                c.loadout.outfit = id;
                c.energy = OUTFITS[id as usize].capacity;
                for t in 0..3000 {
                    tick(
                        &w,
                        &mut c,
                        if t % (on + off) < on { Input::JUMP } else { 0 },
                    );
                    if c.position.1 == 488 * CELL {
                        break;
                    }
                }
                assert_eq!(c.position.1, 488 * CELL, "{id} {on} {off}");
            }
        }
    }

    fn feet(c: &Character) -> i32 {
        c.position.1.div_euclid(CELL) + c.height()
    }
    fn column(c: &Character) -> i32 {
        c.position.0.div_euclid(CELL)
    }
    fn hold(w: &World, c: &mut Character, held: u16, ticks: u32) {
        for _ in 0..ticks {
            tick(w, c, held);
        }
    }
    /// 120×80 cells with a metal floor whose top row is 60.
    fn hall() -> World {
        let mut w = World::new(120, 80, 42).unwrap();
        fill(&mut w, 0, 60, 120, 20, Alloy);
        w
    }

    #[test]
    fn down_crouches_on_the_same_feet_and_walks_at_two_fifths() {
        let w = hall();
        let mut c = actor(20, 48);
        hold(&w, &mut c, 0, 2);
        tick(&w, &mut c, Input::DOWN);
        assert_eq!((c.movement.low, c.position.1), (true, 53 * CELL));
        assert!(c.movement.grounded);
        for (outfit, armour, run) in [(0, 0, 320), (0, 1, 272), (1, 0, 241), (1, 1, 204)] {
            for (dir, sign) in [(Input::RIGHT, 1), (Input::LEFT, -1)] {
                let mut c = actor(60, 48);
                c.loadout.outfit = outfit;
                c.loadout.armour = armour;
                hold(&w, &mut c, dir, 20);
                assert_eq!(c.velocity.0, sign * run);
                hold(&w, &mut c, dir | Input::DOWN, 20);
                assert_eq!(c.velocity.0, sign * (run * 2 / 5));
                assert_eq!(feet(&c), 60);
            }
        }
        // Letting go stands up at once.
        tick(&w, &mut c, 0);
        assert_eq!((c.movement.low, c.position.1), (false, 48 * CELL));
    }

    /// A gap of 7 to 11 cells stops a standing body and lets a crouching one
    /// through. In it nobody stands up, jumps or lights the jet.
    #[test]
    fn a_low_gap_keeps_the_body_low() {
        for (gap, fits) in [(6, false), (7, true), (9, true), (11, true)] {
            let mut w = hall();
            fill(&mut w, 40, 20, 30, 40 - gap, Alloy);
            let mut c = actor(20, 48);
            hold(&w, &mut c, Input::RIGHT, 90);
            assert_eq!(column(&c) + WIDTH, 40, "{gap}");
            hold(&w, &mut c, Input::RIGHT | Input::DOWN, 60);
            assert_eq!(column(&c) > 40, fits, "{gap}");
            if !fits {
                continue;
            }
            hold(&w, &mut c, 0, 5);
            assert!(c.movement.low);
            c.energy = 100;
            for t in 1..=30 {
                tick(&w, &mut c, Input::JUMP);
                assert!(c.movement.low && c.movement.grounded && !c.movement.jet);
                assert_eq!((c.velocity.1, c.movement.jump_held), (0, 0));
                assert_eq!((c.energy, feet(&c)), ((100 + 8 * t).min(200), 60));
                assert_eq!(c.input.held, Input::JUMP, "the input is left alone");
            }
            // It stands up by itself once its whole width is clear.
            while c.movement.low {
                tick(&w, &mut c, Input::RIGHT);
            }
            // The tick after its last column left the metal.
            assert_eq!((column(&c), feet(&c)), (71, 60));
            hold(&w, &mut c, Input::RIGHT, 20);
            assert_eq!(c.velocity.0, 320);
        }
    }

    #[test]
    fn a_jump_stands_up_first() {
        let w = hall();
        let mut c = actor(20, 48);
        hold(&w, &mut c, Input::DOWN, 5);
        // Down is still held. The jump is the standing one, from the same feet.
        tick(&w, &mut c, Input::DOWN | Input::JUMP);
        assert!(!c.movement.low);
        assert_eq!((c.position.1, c.velocity.1), (48 * CELL - 345, -345));
        // Down cannot crouch again before the landing.
        let mut air = 0;
        while !c.movement.grounded {
            assert!(!c.movement.low);
            tick(&w, &mut c, Input::DOWN);
            air += 1;
        }
        assert!(air > 40);
        tick(&w, &mut c, Input::DOWN);
        assert!(c.movement.low && feet(&c) == 60);
        // One row too few to stand: nothing happens.
        let mut w = hall();
        fill(&mut w, 20, 48, 6, 1, Alloy);
        let mut c = actor(20, 48);
        (c.position.1, c.movement.low) = (53 * CELL, true);
        hold(&w, &mut c, Input::JUMP, 20);
        assert_eq!((c.movement.low, c.position.1), (true, 53 * CELL));
    }

    /// A jump stored just before landing is not lost to a crouch, and a low
    /// body never holds one.
    #[test]
    fn an_early_jump_wins_over_a_crouch() {
        let w = hall();
        let mut c = actor(20, 48);
        c.position.1 -= 600;
        c.velocity.1 = 256;
        tick(&w, &mut c, Input::JUMP | Input::DOWN);
        assert!(c.movement.early_jump > 0);
        let mut launched = false;
        for _ in 0..5 {
            tick(&w, &mut c, Input::DOWN);
            assert!(!c.movement.low);
            launched |= c.velocity.1 < -300;
        }
        assert!(launched);
        // The ground comes to the feet instead, before the body lands.
        let mut c = actor(20, 48);
        c.movement.early_jump = 3;
        tick(&w, &mut c, Input::DOWN);
        assert!(!c.movement.low && c.velocity.1 < 0);
    }

    /// Dust from above is no ceiling: it runs past the body as it always did.
    #[test]
    fn dust_does_not_pin_a_crouching_body() {
        let mut w = hall();
        fill(&mut w, 30, 46, 30, 7, Regolith);
        let mut c = actor(40, 48);
        (c.position.1, c.movement.low) = (53 * CELL, true);
        hold(&w, &mut c, Input::DOWN, 3);
        assert!(c.movement.low);
        tick(&w, &mut c, 0);
        assert!(!c.movement.low && feet(&c) == 60);
        // The same place under metal holds it down.
        fill(&mut w, 30, 46, 30, 7, Alloy);
        (c.position.1, c.movement.low) = (53 * CELL, true);
        hold(&w, &mut c, 0, 3);
        assert!(c.movement.low);
    }

    #[test]
    fn dust_lifts_a_crouching_body_one_row_a_tick() {
        let mut w = hall();
        fill(&mut w, 0, 50, 120, 10, Regolith);
        let mut c = actor(20, 48);
        (c.position.1, c.movement.low) = (53 * CELL, true);
        for t in 1..=10 {
            tick(&w, &mut c, Input::DOWN);
            assert_eq!((c.movement.low, feet(&c)), (true, 60 - t));
        }
        hold(&w, &mut c, Input::DOWN, 5);
        assert_eq!(feet(&c), 50);
        // Under metal it stops against the ceiling.
        fill(&mut w, 0, 44, 120, 1, Alloy);
        fill(&mut w, 0, 45, 120, 15, Regolith);
        (c.position.1, c.movement.low) = (53 * CELL, true);
        hold(&w, &mut c, Input::DOWN, 20);
        assert_eq!(c.position.1, 45 * CELL);
    }

    #[test]
    fn steps_are_climbed_low_and_liquid_ends_it() {
        for (rows, climbs) in [(4, true), (5, false)] {
            let mut w = hall();
            fill(&mut w, 40, 60 - rows, 40, rows, Alloy);
            let mut c = actor(20, 48);
            hold(&w, &mut c, Input::RIGHT | Input::DOWN, 100);
            assert!(c.movement.low);
            assert_eq!(column(&c) > 40, climbs);
            assert_eq!(feet(&c), if climbs { 56 } else { 60 });
        }
        // In liquid the same key sinks and the body is a standing one.
        let mut w = hall();
        fill(&mut w, 0, 20, 120, 40, Coolant);
        let mut c = actor(20, 28);
        let mut free = c;
        hold(&w, &mut c, Input::DOWN, 20);
        hold(&w, &mut free, 0, 20);
        assert!(!c.movement.low && c.movement.submerged);
        assert!(feet(&c) > feet(&free), "Down sinks faster");
        // Also on the bottom of the pool.
        hold(&w, &mut c, Input::DOWN, 200);
        assert_eq!((c.movement.low, feet(&c)), (false, 60));
    }

    /// Four rows of liquid stand a crouching body up, three do not, and at no
    /// depth does it change its mind every tick.
    #[test]
    fn wading_does_not_flicker_between_poses() {
        for rows in 0..=14 {
            let mut w = hall();
            if rows > 0 {
                fill(&mut w, 0, 60 - rows, 120, rows, Coolant);
            }
            let mut c = actor(20, 48);
            let mut changes = 0;
            for _ in 0..60 {
                let before = c.movement.low;
                tick(&w, &mut c, Input::DOWN | Input::RIGHT);
                changes += u32::from(before != c.movement.low);
            }
            assert_eq!((c.movement.low, changes), (rows < 4, u32::from(rows < 4)));
            // A body that comes in low stands up, unless metal is in the way.
            for ceiling in [false, true] {
                if ceiling {
                    fill(&mut w, 0, 40, 120, 10, Alloy);
                }
                let mut c = actor(20, 48);
                (c.position.1, c.movement.low) = (53 * CELL, true);
                hold(&w, &mut c, Input::DOWN, 3);
                assert_eq!(c.movement.low, rows < 4 || ceiling, "{rows}");
            }
        }
    }

    /// Falling with the key held stands until the feet touch, and a crouching
    /// body that walks off an edge stays low.
    #[test]
    fn falling_keeps_the_pose_until_the_ground() {
        let w = hall();
        let mut c = actor(20, 18);
        while !c.movement.grounded {
            assert!(!c.movement.low);
            tick(&w, &mut c, Input::DOWN);
        }
        tick(&w, &mut c, Input::DOWN);
        assert!(c.movement.low && feet(&c) == 60);

        let mut w = hall();
        fill(&mut w, 0, 40, 30, 4, Alloy);
        let mut c = actor(22, 28);
        hold(&w, &mut c, Input::DOWN, 2);
        let mut air = 0;
        for _ in 0..90 {
            tick(&w, &mut c, Input::DOWN | Input::RIGHT);
            air += u32::from(!c.movement.grounded);
            assert!(c.movement.low);
        }
        assert!(air > 5 && feet(&c) == 60);
    }

    #[test]
    fn painted_metal_frees_a_crouching_body_by_its_own_height() {
        // The nearest gap is 7 rows high, one row up. A standing body does not
        // fit in it and starts over instead.
        for low in [true, false] {
            let mut w = World::new(80, 60, 42).unwrap();
            fill(&mut w, 0, 10, 50, 40, Alloy);
            fill(&mut w, 15, 29, 16, 7, Empty);
            let mut c = actor(60, 48);
            c.position = (20 * CELL, 30 * CELL);
            c.velocity = (300, -300);
            c.movement.low = low;
            tick(&w, &mut c, Input::DOWN);
            if low {
                assert_eq!(c.position, (mid(20), 29 * CELL));
                assert_eq!((c.movement.low, c.velocity), (true, (0, 0)));
            } else {
                assert_eq!((c.position, c.movement.low), (c.spawn, false));
            }
        }
        // Without any room it starts over, standing.
        let mut w = World::new(80, 60, 42).unwrap();
        fill(&mut w, 0, 0, 50, 60, Alloy);
        let mut c = actor(60, 48);
        (c.position, c.movement.low) = ((20 * CELL, 30 * CELL), true);
        tick(&w, &mut c, Input::DOWN);
        assert_eq!((c.position, c.movement.low), (c.spawn, false));
        // Metal painted over the crouching head only counts once it stands up.
        let mut w = hall();
        let mut c = actor(20, 48);
        hold(&w, &mut c, Input::DOWN, 2);
        let before = c.position;
        fill(&mut w, 20, 48, 6, 5, Alloy);
        hold(&w, &mut c, 0, 10);
        assert_eq!((c.position, c.movement.low), (before, true));
        fill(&mut w, 20, 48, 6, 5, Empty);
        tick(&w, &mut c, 0);
        assert!(!c.movement.low);
    }

    /// Random keys among ledges, gaps, dust and pools. Whatever happens, the
    /// feet stay put when the pose changes, no pose overlaps metal, and a low
    /// body neither flies nor stores a jump.
    #[test]
    fn crouching_holds_its_rules_under_random_input() {
        let (mut lows, mut stuck) = (0, 0);
        for seed in 0..12_u32 {
            let mut w = World::new(160, 80, 42).unwrap();
            fill(&mut w, 0, 70, 160, 10, Alloy);
            fill(&mut w, 60, 40, 30, 21, Alloy);
            fill(&mut w, 100, 66, 10, 4, Alloy);
            fill(&mut w, 120, 70, 20, 6, Coolant);
            fill(&mut w, 30, 20, 15, 20, Regolith);
            let mut c = actor([10, 50, 95][seed as usize % 3], 58);
            c.loadout.outfit = (seed % 2) as u8;
            if seed % 3 == 1 {
                // Start in the gap, which is nine rows high.
                c = actor(70, 63);
                c.movement.low = true;
            }
            let mut random = seed * 7919 + 1;
            let mut held = 0;
            for t in 0..600 {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if t % 9 == 0 {
                    held = (random >> 20) as u16 & 15;
                    if random >> 30 != 0 {
                        held |= Input::DOWN;
                    }
                }
                let (low, old) = (c.movement.low, c);
                tick(&w, &mut c, held);
                let m = c.movement;
                let (x, y) = (column(&c), c.position.1.div_euclid(CELL));
                assert!(!blocked(&w, x, y, c.height()), "{seed} {t}");
                if m.low {
                    lows += 1;
                    stuck += u32::from(held & Input::DOWN == 0);
                    assert!(!m.jet && m.early_jump == 0 && m.jump_held == 0);
                    assert!(low || old.velocity.1 >= 0, "started in the air");
                }
                if low != m.low {
                    // At most a climbed step and a row of dust up, a fall down.
                    let moved = feet(&c) - feet(&old);
                    assert!((-5..=3).contains(&moved), "{seed} {t} {moved}");
                }
                w.step();
            }
        }
        assert!(lows > 500 && stuck > 50, "{lows} {stuck}");
    }
}
