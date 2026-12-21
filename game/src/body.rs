use crate::{
    CELL, Character, GRAVITY, HEIGHT, Input, WIDTH,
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
/// Battery units are half jet ticks, so air recharge is half a tick per tick.
const JET_COST: u16 = 2;
const GROUND_RECHARGE: u16 = 8;
const AIR_RECHARGE: u16 = 1;
/// Two loose grains carry the body and one does not.
const DUST_SUPPORT: usize = 2;
/// Liquid controls the body once it fills one third of it.
const SWIM_CELLS: i32 = WIDTH * HEIGHT / 3;

fn material(w: &World, x: i32, y: i32) -> Material {
    w.get(x as u32, y as u32).map_or(Alloy, |c| c.material)
}

fn blocked(w: &World, x: i32, y: i32) -> bool {
    (y..y + HEIGHT).any(|j| (x..x + WIDTH).any(|i| material(w, i, j) == Alloy))
}

fn dust(w: &World, x: i32, row: i32) -> bool {
    (x..x + WIDTH)
        .filter(|&i| material(w, i, row) == Regolith)
        .count()
        >= DUST_SUPPORT
}

fn supported(w: &World, x: i32, y: i32) -> bool {
    (x..x + WIDTH).any(|i| material(w, i, y + HEIGHT) == Alloy) || dust(w, x, y + HEIGHT)
}

fn liquid(w: &World, x: i32, y: i32) -> i32 {
    (y..y + HEIGHT)
        .map(|j| {
            (x..x + WIDTH)
                .filter(|&i| matches!(material(w, i, j), Acid | Coolant))
                .count() as i32
        })
        .sum()
}

// Only search after a paint overlap. Minimise squared distance, then row, then column.
fn escape(w: &World, x: i32, y: i32) -> Option<(i32, i32)> {
    let range = -ESCAPE_RADIUS..=ESCAPE_RADIUS;
    let mut best = ESCAPE_RADIUS * ESCAPE_RADIUS + 1;
    let mut spot = None;
    for dy in range.clone() {
        for dx in range.clone() {
            let d = dx * dx + dy * dy;
            if d < best && !blocked(w, x + dx, y + dy) {
                spot = Some((x + dx, y + dy));
                best = d;
            }
        }
    }
    spot
}

// Test headroom over the old footprint before moving across a riser.
fn traverse(w: &World, x: i32, y: i32, dir: i32, walking: bool) -> Option<i32> {
    let next = x + dir;
    for rise in 0..=if walking { STEP_HEIGHT } else { 0 } {
        let top = y - rise;
        if rise > 0 && (x..x + WIDTH).any(|i| material(w, i, top) == Alloy) {
            break;
        }
        if !(blocked(w, next, top) || walking && dust(w, next, top + HEIGHT - 1)) {
            return Some(top);
        }
    }
    None
}

fn horizontal(w: &World, c: &mut Character, walking: bool, buried: bool) {
    let target = c.position.0 + c.velocity.0;
    let dir = c.velocity.0.signum();
    let mut x = c.position.0 / CELL;
    // Probe fractional rightward contact too, but step up only on entering the column.
    while dir != 0 && (target - x * CELL).signum() == dir {
        let y = c.position.1 / CELL;
        let mut step = traverse(w, x, y, dir, walking && supported(w, x, y));
        // Shallow dust is a step. A deeply buried body wades through instead.
        if step.is_none() && buried {
            step = traverse(w, x, y, dir, false);
        }
        let Some(top) = step else {
            c.velocity.0 = 0;
            c.position.0 = x * CELL;
            return;
        };
        if x == target.div_euclid(CELL) {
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
    let mut y = c.position.1 / CELL;
    while y != target.div_euclid(CELL) {
        let hit = if dir > 0 {
            supported(w, x, y)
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

fn accelerate(c: &mut Character, ground: bool, swimming: bool) {
    let outfit = &OUTFITS[c.loadout.outfit as usize];
    let armour = &ARMOUR[c.loadout.armour as usize];
    let held = c.input.held;
    let dir = i32::from(held & Input::RIGHT != 0) - i32::from(held & Input::LEFT != 0);
    if dir != 0 {
        c.facing_right = dir > 0;
    }
    let speed = outfit.run * i32::from(armour.run_percent) / 100;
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

    let pressed = c.pressed & Input::JUMP != 0;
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
        // Landing with a dead battery restarts the hold, so the feet stay
        // planted while it recharges instead of spending every unit on a hop.
        if ground && !c.movement.jet && c.movement.jump_held >= JET_HOLD {
            c.movement.jump_held = 0;
        }
        c.movement.jump_held = if held & Input::JUMP != 0 {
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
    if blocked(w, x, y) {
        let Some(spot) = escape(w, x, y) else {
            *c = Character::new(c.spawn, c.loadout);
            return;
        };
        (x, y) = spot;
        c.position = (x * CELL, y * CELL);
        c.velocity = (0, 0);
    }
    let wet = liquid(w, x, y);
    let swimming = wet >= SWIM_CELLS;
    let ground = c.velocity.1 >= 0 && supported(w, x, y);
    accelerate(c, ground, swimming);

    // Dust passes through the torso. Lift at most one row when it reaches the soles.
    let buried = dust(w, x, y + HEIGHT - 1) && c.velocity.1 >= 0;
    if buried {
        c.velocity.1 = 0;
        if !blocked(w, x, y - 1) {
            c.position.1 = (y - 1) * CELL;
        }
    }
    horizontal(w, c, ground && c.velocity.1 >= 0, buried);
    let impact = c.velocity.1.max(0);
    vertical(w, c);
    x = c.position.0 / CELL;
    y = c.position.1 / CELL;
    let now = liquid(w, x, y);
    c.movement.landing_speed = if wet == 0 && now > 0 { impact } else { 0 };
    c.movement.submerged = now >= SWIM_CELLS;
    if c.movement.submerged {
        c.velocity.1 = c.velocity.1.min(SWIM_LIMIT);
        c.velocity.0 = c.velocity.0.clamp(-SWIM_LIMIT, SWIM_LIMIT);
    }
    c.movement.grounded = c.velocity.1 >= 0 && supported(w, x, y);
    if c.movement.grounded {
        c.position.1 = y * CELL;
        c.velocity.1 = 0;
        if c.movement.early_jump > 0 {
            launch(c);
        }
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
        assert_eq!(c.position, (7624, 48 * CELL));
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
                assert_eq!(c.position, (24 * CELL, 28 * CELL));
                tick(&w, &mut c, Input::LEFT);
                assert!(c.position.0 < 24 * CELL && !c.facing_right);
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
            assert_eq!(c.position, (x * CELL, ceiling * CELL));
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
                    assert_eq!((c.position, c.velocity), (c.spawn, (0, 0)));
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
                        assert_eq!(c.position, c.spawn);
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
        tick(&w, &mut c, 0);
        assert_eq!(c.position.0, 23 * CELL);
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
            assert_eq!(c.position, (end * CELL, 28 * CELL));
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

    #[test]
    fn deeply_buried_body_wades_sideways() {
        let mut w = World::new(60, 60, 42).unwrap();
        fill(&mut w, 0, 20, 60, 40, Regolith);
        let mut c = actor(10, 30);
        for i in 1..=8 {
            tick(&w, &mut c, Input::RIGHT);
            assert_eq!((c.velocity.0, c.position.1), (24 * i, (30 - i) * CELL));
        }
        assert_eq!(c.position.0, 10 * CELL + 24 * 36);
    }

    #[test]
    fn escape_reaches_eight_cells_and_no_further() {
        for (depth, freed) in [(8, true), (9, false)] {
            let mut w = World::new(60, 40, 42).unwrap();
            fill(&mut w, 0, 0, 20 + depth, 40, Alloy);
            let mut c = actor(50, 28);
            c.position.0 = 20 * CELL;
            tick(&w, &mut c, 0);
            assert_eq!(c.position.0, if freed { 28 } else { 50 } * CELL);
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
        // The dead hold restarts on contact and then follows the normal rule.
        for t in 1..=JET_HOLD {
            tick(&w, &mut c, Input::JUMP);
            assert_eq!(c.movement.jet, t == JET_HOLD, "tick {t}");
            assert_eq!(c.position.1 < c.spawn.1, t == JET_HOLD);
        }
        assert_eq!(c.energy, 9 * GROUND_RECHARGE - JET_COST);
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
}
