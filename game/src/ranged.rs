//! One volley per trigger interval. Positions and distances use 1/256 cell.
//!
//! Shots leave the shoulder and go to the aimed cell. The gun must be in hand,
//! and no swing, kick or swap may be running. The attack button repeats while
//! it is held. The second button gives one shot for each press and goes first.
use crate::{
    Action, Bolt, CELL, Character, Flying, Guard, Hand, Input, Lamp, Vector, WIDTH, debris, guard,
    health,
    items::{ARMOUR, GUNS, Gun},
    light,
};
use sim::{Material::*, World};

/// Fire before moving any bolts, then resolve impacts in slot order. Bit i of
/// the result is set if character i fired, which makes its gun flash. A guard's
/// bolts pass the other guards.
pub(crate) fn step(
    world: &mut World,
    characters: &mut [Character],
    bolts: &mut [Option<Bolt>],
    flying: &mut [Option<Flying>],
    lights: &mut light::State,
    guards: &mut [Guard],
) -> u8 {
    let mut fired = 0;
    for (owner, c) in characters.iter_mut().enumerate() {
        if c.health == 0 {
            continue;
        }
        c.gun_cooldown = c.gun_cooldown.saturating_sub(1);
        if c.gun_cooldown != 0
            || c.hand != Hand::Gun
            || c.swap_ticks != 0
            || c.swing.action != Action::Idle
        {
            continue;
        }
        let row = c.loadout.ranged;
        let second = GUNS.get(usize::from(row)).and_then(|g| g.second);
        let row = match second {
            Some(second) if c.wants(Input::SECOND) => second,
            _ if c.input.held & Input::ATTACK != 0 || c.wants(Input::ATTACK) => row,
            _ => continue,
        };
        if fire(c, owner as u8, row, world.tick(), bolts) {
            c.acted();
            fired |= 1 << owner;
        }
    }

    for slot in bolts {
        let Some(mut bolt) = slot.take() else {
            continue;
        };
        let Some(gun) = GUNS.get(usize::from(bolt.gun)) else {
            continue;
        };
        let owner = bolt.owner;
        let is_guard = |id: usize| guards.iter().any(|g| usize::from(g.character) == id);
        let passes = |id: usize| id == usize::from(owner) || is_guard(owner.into()) && is_guard(id);
        let Some((site, target)) = advance(world, characters, lights, &mut bolt, gun, passes)
        else {
            if bolt.remaining > 0 {
                *slot = Some(bolt);
            }
            continue;
        };
        match target {
            // Each pellet is one attack and is consumed on first contact.
            Target::Character(id) => {
                let c = &mut characters[id];
                let way = bolt.velocity.0;
                let front = way == 0 || (way < 0) == c.facing_right;
                let armour = &ARMOUR[usize::from(c.loadout.armour)];
                if !(armour.stops_front && front) {
                    health::hit(c, gun.damage, (0, 0));
                }
                if let Some(g) = guards.iter_mut().find(|g| usize::from(g.character) == id) {
                    g.shot(c, way);
                }
            }
            Target::Lamp(lamp) => {
                lights.break_lamp(lamp.id);
                let [x0, y0, x1, y1] = lamp.area.map(i32::from);
                let middle = ((x0 + x1).div_euclid(4), (y0 + y1).div_euclid(4));
                guard::startle(world, characters, guards, middle);
                continue;
            }
            Target::Terrain => {}
        }
        impact(world, flying, &bolt, gun, site);
    }
    fired
}

// Sine scaled by 32768 every six degrees. Interpolate between samples for
// other fan widths. Angles are in thousandths of a degree.
fn sine(angle: i64) -> i64 {
    const SIN: [i64; 16] = [
        0, 3425, 6813, 10126, 13328, 16384, 19261, 21926, 24351, 26510, 28378, 29935, 31164, 32052,
        32588, 32768,
    ];
    let a = angle.rem_euclid(360_000);
    let half = a % 180_000;
    let acute = half.min(180_000 - half);
    let i = (acute / 6000).min(14) as usize;
    let value = SIN[i] + (SIN[i + 1] - SIN[i]) * (acute - i as i64 * 6000) / 6000;
    if a >= 180_000 { -value } else { value }
}

fn directed((x, y): Vector, angle: i64, speed: i32) -> Vector {
    let (sin, cos) = (sine(angle), sine(90_000 + angle));
    let (x, y) = (i64::from(x), i64::from(y));
    let (x, y) = (x * cos - y * sin, x * sin + y * cos);
    let length = (x * x + y * y).isqrt();
    let scale = |v: i64| ((v * i64::from(speed) + v.signum() * length / 2) / length) as i32;
    (scale(x), scale(y))
}

/// False if there is no such gun or no room for the shot.
fn fire(c: &mut Character, owner: u8, row: u8, tick: u64, bolts: &mut [Option<Bolt>]) -> bool {
    let Some(gun) = GUNS.get(usize::from(row)) else {
        return false;
    };
    // Reserve a complete shot or retry on the next held tick.
    if gun.pellets == 0 || bolts.iter().filter(|b| b.is_none()).count() < usize::from(gun.pellets) {
        return false;
    }
    let aim = c.aim();
    let side = if aim.0 < 0 || (aim.0 == 0 && !c.facing_right) {
        -1
    } else {
        1
    };
    // Choose the subcell on the aimed side of the middle line.
    let (x, y) = c.shoulder();
    let position = (x - i32::from(side < 0), y);
    let gaps = i64::from(gun.pellets - 1);
    let mut free = bolts.iter_mut().filter(|b| b.is_none());
    for n in 0..=gaps {
        // Mirror slot order too, since earlier pellets can open a hole.
        let angle =
            (2 * n - gaps) * 500 * i64::from(gun.fan_degrees) * i64::from(side) / gaps.max(1);
        *free.next().unwrap() = Some(Bolt {
            owner,
            gun: row,
            position,
            velocity: directed(aim, angle, gun.speed),
            remaining: i32::from(gun.range) * CELL,
            fired_at: tick,
            hits: 0,
        });
    }
    let recoil = directed(aim, 0, gun.recoil);
    c.velocity.0 -= recoil.0;
    c.velocity.1 -= recoil.1;
    c.gun_cooldown = gun.interval;
    true
}

/// What stops a bolt.
enum Target {
    Terrain,
    Character(usize),
    Lamp(Lamp),
}

/// The lamp that a bolt in this cell breaks. A tube can be half a cell thin, so
/// one cell above and below it counts too. Caged and broken lamps are passed.
fn lamp_at(lights: &light::State, x: i32, y: i32) -> Option<Lamp> {
    let lamps = || lights.lamps.iter().zip(&lights.broken);
    let caged = |id: u8| lamps().any(|(l, _)| l.id == id && l.caged);
    let hit = |l: &Lamp| {
        let [x0, y0, x1, y1] = l.area.map(i32::from);
        2 * x + 2 > x0 && 2 * x < x1 && 2 * y + 4 > y0 && 2 * y - 2 < y1
    };
    lamps()
        .find(|&(l, &broken)| !broken && hit(l) && !caged(l.id))
        .map(|(l, _)| *l)
}

/// Visit the starting cell too, in case a target moved onto a bolt. The bolt
/// goes on past any character that `passes` accepts.
/// Compare boundary crossing times by cross multiplication. Distances
/// measured from subcell centres in half units reflect exactly.
fn advance(
    world: &World,
    characters: &[Character],
    lights: &light::State,
    bolt: &mut Bolt,
    gun: &Gun,
    passes: impl Fn(usize) -> bool,
) -> Option<(Vector, Target)> {
    let distance = bolt.remaining.min(gun.speed);
    bolt.remaining -= distance;
    let (px, py) = bolt.position;
    let delta = |v: i32| v * distance / gun.speed;
    let (vx, vy) = (delta(bolt.velocity.0), delta(bolt.velocity.1));
    bolt.position = (px + vx, py + vy);
    let (mut x, mut y) = (px.div_euclid(CELL), py.div_euclid(CELL));
    let (end_x, end_y) = (
        bolt.position.0.div_euclid(CELL),
        bolt.position.1.div_euclid(CELL),
    );
    let ahead = |p: i32, v: i32| {
        let offset = 2 * p.rem_euclid(CELL) + 1;
        if v > 0 { 2 * CELL - offset } else { offset }
    };
    let (mut across, mut down) = (ahead(px, vx), ahead(py, vy));
    loop {
        let Some(cell) = world.get(x as u32, y as u32) else {
            bolt.remaining = 0;
            return None;
        };
        if matches!(cell.material, Alloy | Regolith | Coolant | Acid) {
            return Some(((x, y), Target::Terrain));
        }
        for (id, c) in characters.iter().enumerate() {
            if c.health != 0
                && !passes(id)
                && (0..WIDTH).contains(&(x - c.position.0.div_euclid(CELL)))
                && (0..c.height()).contains(&(y - c.position.1.div_euclid(CELL)))
            {
                return Some(((x, y), Target::Character(id)));
            }
        }
        if let Some(lamp) = lamp_at(lights, x, y) {
            return Some(((x, y), Target::Lamp(lamp)));
        }
        if (x, y) == (end_x, end_y) {
            return None;
        }
        // At an exact corner check the row first, as flying cells do.
        if x != end_x && (y == end_y || across * vy.abs() < down * vx.abs()) {
            x += vx.signum();
            across += 2 * CELL;
        } else {
            y += vy.signum();
            down += 2 * CELL;
        }
    }
}

/// Lift the direct hit first, then its circular neighbourhood. Give
/// fragments a forward impulse, an upward kick and radial separation.
fn impact(
    world: &mut World,
    flying: &mut [Option<Flying>],
    bolt: &Bolt,
    gun: &Gun,
    (x, y): Vector,
) {
    let loose = i32::from(gun.loose_radius);
    let metal = i32::from(gun.metal_radius);
    let radius = loose.max(metal);
    let (vx, vy) = bolt.velocity;
    let side = if vx < 0 || (vx == 0 && bolt.position.0.rem_euclid(CELL) >= CELL / 2) {
        -1
    } else {
        1
    };
    for ring in 0..=radius {
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                let dx = dx * side;
                let d2 = dx * dx + dy * dy;
                let source = ((x + dx) as u32, (y + dy) as u32);
                let cut = debris::cell(world, x + dx, y + dy).material == Alloy;
                let reach = if cut { metal } else { loose };
                if d2 > reach * reach {
                    continue;
                }
                let velocity = (vx / 8 + dx * CELL / 2, vy / 8 + dy * CELL / 2 - CELL);
                debris::lift(world, flying, bolt.owner, source, velocity, cut);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Without lamps and guards. Their tests are in `guard`.
    fn step(
        world: &mut World,
        characters: &mut [Character],
        bolts: &mut [Option<Bolt>],
        flying: &mut [Option<Flying>],
    ) -> u8 {
        let mut lights = light::State::default();
        super::step(world, characters, bolts, flying, &mut lights, &mut [])
    }
    use crate::{FULL_HEALTH, Game, LOW, Loadout};
    use sim::Cell;

    /// The shoulder is in row 20, right of the left edge of column 20. The aim
    /// counts from the shoulder.
    fn shooter(gun: u8, aim: (i16, i16)) -> Character {
        let mut c = Character::new((17 * CELL, 18 * CELL), Loadout::default());
        let aim = if aim == (0, 0) {
            aim
        } else {
            (aim.0, aim.1.saturating_sub(4))
        };
        c.loadout.ranged = gun;
        c.input = Input {
            held: Input::ATTACK,
            aim,
        };
        c
    }

    #[test]
    fn held_fire_uses_the_row_interval_and_recoils_once_per_shot() {
        for (gun, interval, count, recoil) in [(0, 12, 1, 0), (1, 30, 5, 192)] {
            let mut world = World::new(200, 40, 42).unwrap();
            let mut actors = [shooter(gun, (1, 0))];
            let mut bolts = [None; 5];
            for t in 0..=2 * interval {
                bolts.fill(None);
                step(&mut world, &mut actors, &mut bolts, &mut []);
                let fired = t % interval == 0;
                assert_eq!(
                    bolts.iter().flatten().count(),
                    if fired { count } else { 0 }
                );
                assert_eq!(actors[0].velocity, (-recoil * (1 + t / interval), 0));
            }
        }
    }
    #[test]
    fn the_result_marks_who_fired() {
        let mut world = World::new(200, 40, 42).unwrap();
        let idle = Character::new((90 * CELL, 14 * CELL), Loadout::default());
        let mut actors = [idle, shooter(0, (1, 0)), shooter(1, (-1, 0))];
        let mut bolts = [None; 6];
        let mut marks = [0; 14];
        for mark in &mut marks {
            *mark = step(&mut world, &mut actors, &mut bolts, &mut []);
        }
        // The pistol again after 12 ticks.
        assert_eq!(marks, [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0]);
        // No room for the shot, and the dead do not fire.
        let mut actors = [shooter(1, (1, 0)), shooter(0, (1, 0))];
        actors[1].health = 0;
        assert_eq!(step(&mut world, &mut actors, &mut [None; 4], &mut []), 0);
    }
    #[test]
    fn fan_is_even_and_mirrors_in_slot_order() {
        let mut world = World::new(40, 40, 42).unwrap();
        for aim in [(1, 0), (3, -4), (0, 1), (0, 0), (32767, i16::MIN)] {
            let mut right = [shooter(1, aim)];
            let mut left = [shooter(1, (-aim.0, aim.1))];
            right[0].position.0 += 51;
            left[0].position.0 += CELL - 51;
            left[0].facing_right = false;
            let (mut a, mut b) = ([None; 5], [None; 5]);
            step(&mut world, &mut right, &mut a, &mut []);
            step(&mut world, &mut left, &mut b, &mut []);
            if aim == (1, 0) || aim == (0, 0) {
                // Six cells at -12, -6, 0, 6 and 12 degrees.
                assert_eq!(
                    a.map(|p| p.unwrap().velocity),
                    [
                        (1502, -319),
                        (1528, -161),
                        (1536, 0),
                        (1528, 161),
                        (1502, 319)
                    ]
                );
            }
            if aim == (3, -4) {
                assert_eq!(right[0].velocity, (-115, 154));
                assert_eq!(a[2].unwrap().velocity, (922, -1229));
            }
            let (rx, ry) = right[0].velocity;
            assert_eq!(left[0].velocity, (-rx, ry));
            for (p, q) in a.into_iter().zip(b) {
                let (p, q) = (p.unwrap(), q.unwrap());
                assert_eq!(q.velocity, (-p.velocity.0, p.velocity.1));
                assert_eq!(q.position, (40 * CELL - 1 - p.position.0, p.position.1));
            }
        }
    }

    #[test]
    fn last_partial_tick_hits_at_range_and_never_beyond_even_after_switching() {
        for (gun, range, ticks) in [(0, 160, 27), (1, 45, 8)] {
            for extra in 0..=1 {
                let mut world = World::new(200, 40, 42).unwrap();
                let x = 20 + range + extra;
                world.set(x, 20, Cell::new(Alloy));
                let mut actors = [shooter(gun, (1, 0))];
                let mut bolts = [None; 5];
                let mut flying = [None; 5];
                for tick in 1..=ticks {
                    step(&mut world, &mut actors, &mut bolts, &mut flying);
                    actors[0].input.held = 0;
                    actors[0].loadout.ranged = 1 - gun;
                    if tick < ticks {
                        let b = bolts[usize::from(gun) * 2].unwrap();
                        assert_eq!(b.gun, gun);
                        assert_eq!(b.remaining, (range as i32 - 6 * tick) * CELL);
                        assert_eq!(b.position.0, (20 + 6 * tick) * CELL);
                    }
                }
                assert!(bolts.iter().all(Option::is_none));
                assert_eq!(flying.iter().flatten().count(), usize::from(extra == 0));
            }
        }
    }

    #[test]
    fn gas_passes_but_every_crossed_cell_can_stop_a_bolt_in_both_directions() {
        for side in [-1, 1] {
            let column = |x: i32| if side == 1 { x as u32 } else { (39 - x) as u32 };
            for material in [Alloy, Regolith, Coolant, Acid] {
                for x in 20..=26 {
                    let mut world = World::new(40, 40, 42).unwrap();
                    world.set(column(x), 20, Cell::new(material));
                    let mut bolts = [None];
                    step(
                        &mut world,
                        &mut [shooter(0, (side, 0))],
                        &mut bolts,
                        &mut [],
                    );
                    assert!(bolts[0].is_none());
                    assert_eq!(world.get(column(x), 20).unwrap().material, material);
                }
            }
            // A 5:1 ray clips (22,20) before entering (22,21).
            let mut world = World::new(40, 40, 42).unwrap();
            world.set(column(20), 20, Cell::new(Plasma));
            world.set(column(21), 20, Cell::new(Steam));
            world.set(column(22), 20, Cell::new(Alloy));
            let mut bolts = [None];
            let mut flying = [None];
            step(
                &mut world,
                &mut [shooter(0, (5 * side, 1))],
                &mut bolts,
                &mut flying,
            );
            assert!(bolts[0].is_none());
            let f = flying[0].unwrap();
            assert_eq!(f.landing, (column(22), 20));
            assert_eq!(f.cell.material, Regolith);
            assert_eq!(f.velocity, (i32::from(side) * 188, -219));
            assert_eq!(world.get(column(20), 20).unwrap().material, Plasma);
            assert_eq!(world.get(column(21), 20).unwrap().material, Steam);
        }
    }

    #[test]
    fn pellets_arriving_on_different_ticks_all_count_before_armour() {
        // The centre arrives a tick before the four angled pellets.
        let mut world = World::new(80, 40, 42).unwrap();
        let mut dead = Character::new((22 * CELL, 14 * CELL), Loadout::default());
        dead.health = 0;
        let mut target = Character::new((32 * CELL + 255, 14 * CELL + 255), Loadout::default());
        target.loadout.armour = crate::items::PLATE;
        let mut actors = [shooter(1, (1, 0)), dead, target];
        let mut bolts = [None; 5];
        for count in [5, 4, 0] {
            step(&mut world, &mut actors, &mut bolts, &mut []);
            assert_eq!(bolts.iter().flatten().count(), count);
            world.step();
        }
        assert_eq!(actors.map(|c| c.pending_damage), [0, 0, 40 * 60]);
        health::step(&world, &mut actors[2]);
        assert_eq!(actors[2].health, crate::FULL_HEALTH - 20 * 60);
    }

    #[test]
    fn level_scatter_damage_falls_with_distance_without_pushing_the_target() {
        // Gap counts empty columns between the two 6x12 bodies.
        for (gap, damage) in [(0, 40), (20, 40), (30, 24), (40, 24), (42, 8), (43, 0)] {
            let mut world = World::new(80, 40, 42).unwrap();
            let mut actors = [
                shooter(1, (1, 0)),
                Character::new(((23 + gap) * CELL, 14 * CELL), Loadout::default()),
            ];
            actors[1].velocity = (17, -9);
            let mut bolts = [None; 5];
            for _ in 0..8 {
                step(&mut world, &mut actors, &mut bolts, &mut []);
                actors[0].input.held = 0;
                world.step();
            }
            assert_eq!(actors[1].pending_damage, damage * 60, "gap {gap}");
            assert_eq!(actors[1].velocity, (17, -9));
        }
    }

    #[test]
    fn one_pellet_stops_on_first_contact_and_cannot_hit_again() {
        let mut world = World::new(80, 40, 42).unwrap();
        let mut actors = [
            shooter(1, (1, 0)),
            Character::new((26 * CELL, 14 * CELL), Loadout::default()),
        ];
        let mut bolts = [None; 5];
        fire(&mut actors[0], 0, 1, 0, &mut bolts);
        let mut centre = [bolts[2]];
        actors[0].input.held = 0;
        for _ in 0..3 {
            step(&mut world, &mut actors, &mut centre, &mut []);
            assert!(centre[0].is_none());
            assert_eq!(actors[1].pending_damage, 8 * 60);
            world.step();
        }
    }

    #[test]
    fn a_volley_can_hit_two_different_targets() {
        let mut world = World::new(80, 40, 42).unwrap();
        let mut actors = [
            shooter(1, (1, 0)),
            Character::new((32 * CELL, 8 * CELL), Loadout::default()),
            Character::new((32 * CELL, 20 * CELL), Loadout::default()),
        ];
        let mut bolts = [None; 5];
        for _ in 0..3 {
            step(&mut world, &mut actors, &mut bolts, &mut []);
            world.step();
        }
        assert_eq!(actors.map(|c| c.pending_damage), [0, 16 * 60, 24 * 60]);
    }

    #[test]
    fn pistol_checks_the_rounded_body_even_when_it_moves_onto_the_bolt() {
        let mut world = World::new(80, 40, 42).unwrap();
        let mut actors = [
            shooter(0, (1, 0)),
            Character::new((21 * CELL, 8 * CELL + 255), Loadout::default()),
        ];
        let mut bolts = [None];
        step(&mut world, &mut actors, &mut bolts, &mut []);
        assert!(bolts[0].is_some());
        actors[1].position.1 += 1;
        step(&mut world, &mut actors, &mut bolts, &mut []);
        assert!(bolts[0].is_none());
        assert_eq!(actors[1].pending_damage, 20 * 60);
        assert_eq!(actors[1].velocity, (0, 0));
    }

    #[test]
    fn dead_unknown_and_short_pools_cannot_fire_or_recoil() {
        let mut world = World::new(40, 40, 42).unwrap();
        let mut actors = [shooter(1, (1, 0)), shooter(255, (1, 0)), shooter(0, (1, 0))];
        actors[2].health = 0;
        let mut bolts = [None; 4];
        step(&mut world, &mut actors, &mut bolts, &mut []);
        assert!(bolts.iter().all(Option::is_none));
        assert!(
            actors
                .iter()
                .all(|c| c.gun_cooldown == 0 && c.velocity == (0, 0))
        );
        step(&mut world, &mut actors, &mut [], &mut []);
        actors[0].loadout.ranged = 0;
        actors[1].position.0 = 32 * CELL;
        step(&mut world, &mut actors, &mut bolts, &mut []);
        bolts[0].as_mut().unwrap().gun = 255;
        step(&mut world, &mut [], &mut bolts, &mut []);
        assert!(bolts[0].is_none());
    }

    #[test]
    fn vertical_reach_matches_above_the_head_and_below_the_feet() {
        for (direction, last) in [(-1, 16), (1, 336)] {
            for extra in 0..=1 {
                let mut world = World::new(40, 360, 42).unwrap();
                let mut actors = [shooter(0, (0, direction))];
                actors[0].position.1 = 174 * CELL;
                let row = (last + extra * i32::from(direction)) as u32;
                world.set(20, row, Cell::new(Alloy));
                let mut bolts = [None];
                let mut flying = [None];
                for _ in 0..27 {
                    step(&mut world, &mut actors, &mut bolts, &mut flying);
                    actors[0].input.held = 0;
                }
                assert_eq!(flying[0].is_some(), extra == 0, "direction {direction}");
            }
        }
    }

    #[test]
    fn exact_corner_enters_the_row_before_the_column() {
        for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
            let mut world = World::new(40, 40, 42).unwrap();
            let mut bolts = [None];
            fire(&mut shooter(0, (dx, dy)), 0, 0, 0, &mut bolts);
            let offset = |d| 20 * CELL + if d > 0 { 127 } else { 128 };
            bolts[0].as_mut().unwrap().position = (offset(dx), offset(dy));
            let row = (20 + i32::from(dy)) as u32;
            world.set(20, row, Cell::new(Alloy));
            world.set((20 + i32::from(dx)) as u32, 20, Cell::new(Alloy));
            let mut flying = [None];
            step(&mut world, &mut [], &mut bolts, &mut flying);
            assert_eq!(flying[0].unwrap().landing, (20, row));
        }
    }

    #[test]
    fn last_free_slot_goes_to_the_mirrored_neighbour() {
        for (side, x, near, far) in [(1, 25, 24, 26), (-1, 14, 15, 13)] {
            let mut world = World::new(40, 40, 42).unwrap();
            world.set(x, 20, Cell::new(Alloy));
            world.set(near, 19, Cell::new(Coolant));
            world.set(far, 19, Cell::new(Acid));
            let mut flying = [None; crate::MAX_FLYING];
            world.set(0, 0, Cell::new(Regolith));
            assert!(debris::lift(
                &mut world,
                &mut flying,
                0,
                (0, 0),
                (0, 0),
                false
            ));
            let occupied = flying[0];
            flying[3..].fill(occupied);
            step(
                &mut world,
                &mut [shooter(0, (side, 0))],
                &mut [None],
                &mut flying,
            );
            assert_eq!(flying[1].unwrap().landing, (x, 20));
            assert_eq!(flying[2].unwrap().landing, (near, 19));
            assert_eq!(world.get(far, 19).unwrap().material, Acid);
            assert_eq!(world.get(near, 19).unwrap().material, Empty);
        }
    }

    #[test]
    fn leaving_any_edge_expires_without_chipping_nearby_metal() {
        for (aim, edge, metal, liquid) in [
            ((1, 0), (5, 6), (5, 5), (5, 7)),
            ((-1, 0), (0, 6), (0, 5), (0, 7)),
            ((0, 1), (3, 11), (2, 11), (4, 11)),
            ((0, -1), (3, 0), (2, 0), (4, 0)),
        ] {
            let mut world = World::new(6, 12, 42).unwrap();
            let mut actors = [shooter(0, aim)];
            actors[0].position = (0, 0);
            let mut bolts = [None];
            let mut flying = [None];
            world.set(metal.0, metal.1, Cell::new(Alloy));
            // Loose material also catches a false impact one cell outside.
            world.set(liquid.0, liquid.1, Cell::new(Coolant));
            let before = sim::digest(&world);
            for _ in 0..2 {
                step(&mut world, &mut actors, &mut bolts, &mut flying);
            }
            assert!(bolts[0].is_none() && flying[0].is_none());
            assert_eq!(sim::digest(&world), before);

            // Put a bolt just outside, with alloy directly adjacent to it.
            // An in-flight bolt would have hit that alloy before leaving.
            world.set(edge.0, edge.1, Cell::new(Alloy));
            fire(&mut actors[0], 0, 0, 0, &mut bolts);
            bolts[0].as_mut().unwrap().position = (
                (edge.0 as i32 + i32::from(aim.0)) * CELL,
                (edge.1 as i32 + i32::from(aim.1)) * CELL,
            );
            step(&mut world, &mut [], &mut bolts, &mut flying);
            assert!(bolts[0].is_none() && flying[0].is_none());
            assert_eq!(world.get(edge.0, edge.1).unwrap().material, Alloy);
        }
    }

    #[test]
    fn impact_radii_preserve_whole_cells_and_respect_full_pool() {
        for (gun, loose, metal) in [(0, 2, 1), (1, 1, 0)] {
            for material in [Alloy, Regolith, Coolant, Acid] {
                let mut world = World::new(40, 40, 42).unwrap();
                for y in 18..=22 {
                    for x in 23..=27 {
                        let mut cell = Cell::new(material);
                        cell.temperature = (y * 40 + x) as i16;
                        world.set(x, y, cell);
                    }
                }
                let mut flying = [None; crate::MAX_FLYING];
                let mut bolts = [None; 5];
                fire(&mut shooter(gun, (1, 0)), 0, gun, 0, &mut bolts);
                let mut bolt = bolts[gun as usize * 2].unwrap();
                bolt.position.0 = 25 * CELL;
                step(&mut world, &mut [], &mut [Some(bolt)], &mut flying);
                let radius = if material == Alloy { metal } else { loose };
                let mut count = 0;
                for dy in -2..=2 {
                    for dx in -2..=2 {
                        let (x, y) = ((25 + dx) as u32, (20 + dy) as u32);
                        let cell = world.get(x, y).unwrap();
                        if dx * dx + dy * dy <= radius * radius {
                            count += 1;
                            assert_eq!(cell.material, Empty);
                            let f = flying
                                .iter()
                                .flatten()
                                .find(|f| f.landing == (x, y))
                                .unwrap();
                            assert_eq!(f.cell.temperature, (y * 40 + x) as i16);
                            assert_eq!(
                                f.cell.material,
                                if material == Alloy {
                                    Regolith
                                } else {
                                    material
                                }
                            );
                        } else {
                            assert_eq!(cell.material, material);
                        }
                    }
                }
                assert_eq!(flying.iter().flatten().count(), count);
                let filled = flying[0];
                flying.fill(filled);
                world.set(25, 20, Cell::new(material));
                let before = sim::digest(&world);
                let mut shot = [Some(bolt)];
                step(&mut world, &mut [], &mut shot, &mut flying);
                assert!(shot[0].is_none());
                assert_eq!(sim::digest(&world), before);
                assert!(
                    flying
                        .iter()
                        .flatten()
                        .all(|f| f.cell == filled.unwrap().cell)
                );
            }
        }
    }

    #[test]
    fn grid_plus_flight_conserves_each_material_every_tick() {
        for gun in [0, 1] {
            let mut world = World::new(80, 40, 42).unwrap();
            let mut actors = [shooter(gun, (1, 0))];
            let mut flying = [None; 32];
            let mut bolts = [None; 5];
            // Keep acid away from alloy to exclude corrosion.
            for x in 25..=50 {
                for y in 18..=22 {
                    world.set(
                        x,
                        y,
                        Cell::new(if x < 30 {
                            Alloy
                        } else if x < 40 {
                            Regolith
                        } else {
                            Coolant
                        }),
                    );
                }
            }
            for x in 60..70 {
                world.set(x, 39, Cell::new(Acid));
            }
            for t in 0..90 {
                step(&mut world, &mut actors, &mut bolts, &mut flying);
                debris::step(&mut world, &actors, &mut flying);
                world.step();
                let mut totals = [0; 7];
                for c in world
                    .cells()
                    .iter()
                    .chain(flying.iter().flatten().map(|f| &f.cell))
                {
                    totals[c.material as usize] += 1;
                }
                assert_eq!(
                    totals[Alloy as usize] + totals[Regolith as usize],
                    75,
                    "{t}"
                );
                assert!(totals[Alloy as usize] < 25);
                assert_eq!(totals[Coolant as usize], 55);
                assert_eq!(totals[Acid as usize], 10);
            }
        }
    }

    /// A bolt at each row against a body with its feet on row 26.
    #[test]
    fn bolts_pass_over_a_crouching_body() {
        for low in [false, true] {
            for row in 10..30 {
                let mut world = World::new(80, 40, 42).unwrap();
                let mut shooter = shooter(0, (1, 0));
                // The shoulder is in the third row.
                shooter.position.1 = (row - 2) * CELL;
                let mut target = Character::new((40 * CELL, 14 * CELL), Loadout::default());
                if low {
                    target.movement.low = true;
                    target.position.1 = (26 - LOW) * CELL;
                }
                let mut actors = [shooter, target];
                let mut bolts = [None; 5];
                for _ in 0..8 {
                    step(&mut world, &mut actors, &mut bolts, &mut []);
                    actors[0].input.held = 0;
                }
                let top = if low { 19 } else { 14 };
                assert_eq!(
                    actors[1].pending_damage != 0,
                    (top..26).contains(&row),
                    "low {low} row {row}"
                );
            }
        }
    }

    /// The whole game: the shot that wounds a standing player misses one who
    /// ducks after it was fired.
    #[test]
    fn a_player_ducks_under_a_shot_in_flight() {
        let play = |held: u16| {
            let mut game = Game::arena(42);
            for _ in 0..10 {
                game.step(Input::default());
            }
            // From the second character's side, at the player's head.
            let (x, y) = game.characters()[0].position;
            game.bolts[0] = Some(Bolt {
                owner: 1,
                gun: 0,
                position: (x + 30 * CELL, y + 2 * CELL),
                velocity: (-6 * CELL, 0),
                remaining: 60 * CELL,
                fired_at: 0,
                hits: 0,
            });
            for _ in 0..12 {
                game.step(Input { held, aim: (9, 0) });
            }
            let c = game.characters()[0];
            (c.movement.low, c.health)
        };
        assert_eq!(play(0), (false, FULL_HEALTH - 20 * 60));
        assert_eq!(play(Input::DOWN), (true, FULL_HEALTH));
    }

    #[test]
    fn a_crouching_body_fires_from_its_own_shoulder() {
        for aim in [(1, 0), (0, 1), (0, -1)] {
            let mut world = World::new(60, 40, 42).unwrap();
            let mut c = shooter(0, aim);
            c.movement.low = true;
            c.position.1 = 19 * CELL;
            let mut bolts = [None];
            let mut actors = [c];
            fire(&mut actors[0], 0, 0, world.tick(), &mut bolts);
            assert_eq!(bolts[0].unwrap().position.1.div_euclid(CELL), 21);
            // It leaves the shooter alone.
            step(&mut world, &mut actors, &mut bolts, &mut []);
            assert_eq!(actors[0].pending_damage, 0);
        }
    }
}
