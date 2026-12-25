use crate::{CELL, Character, FULL_HEALTH, Vector, WIDTH, items};
use sim::{Material, World};

const UNITS_PER_POINT: u16 = 60;
const MAX_CONTACT_CELLS: u32 = 4;
const ACID_UNITS_PER_CELL: u32 = 5;
const PLASMA_UNITS_PER_CELL: u32 = 10;
const RECOVERY_DELAY_TICKS: u16 = 180;
const RECOVERY_UNITS_PER_TICK: u16 = 20;
const RESPAWN_DELAY_TICKS: u8 = 60;

/// Queue whole points as pending damage (60 units each) and add push to
/// velocity immediately. Callers exclude dead targets and self; dead targets
/// are ignored here as well so a character cannot be hit again while dead.
pub fn hit(target: &mut Character, points: u16, push: Vector) {
    if target.health == 0 {
        return;
    }
    target.pending_damage = target
        .pending_damage
        .saturating_add(points.saturating_mul(UNITS_PER_POINT));
    target.velocity.0 = target.velocity.0.saturating_add(push.0);
    target.velocity.1 = target.velocity.1.saturating_add(push.1);
}

fn contact_damage(world: &World, character: &Character) -> u32 {
    let width = world.width() as i32;
    let height = world.height() as i32;
    let (px, py) = character.position;
    // The body is exactly WIDTH x height() cells from its rounded-down corner.
    let min_x = px.div_euclid(CELL).max(0);
    let max_x = (px.div_euclid(CELL) + WIDTH - 1).min(width - 1);
    let min_y = py.div_euclid(CELL).max(0);
    let max_y = (py.div_euclid(CELL) + character.height() - 1).min(height - 1);

    let mut acid = 0u32;
    let mut plasma = 0u32;
    'scan: for y in min_y..=max_y {
        for x in min_x..=max_x {
            let Some(cell) = world.get(x as u32, y as u32) else {
                continue;
            };
            match cell.material {
                Material::Acid if acid < MAX_CONTACT_CELLS => acid += 1,
                Material::Plasma if plasma < MAX_CONTACT_CELLS => plasma += 1,
                _ => {}
            }
            if acid == MAX_CONTACT_CELLS && plasma == MAX_CONTACT_CELLS {
                break 'scan;
            }
        }
    }
    acid * ACID_UNITS_PER_CELL + plasma * PLASMA_UNITS_PER_CELL
}

/// Combine queued and contact damage before applying armour.
/// With plate, subtract total / 2 and retain total % 2 in pending_damage.
/// The carry alone is not a new hit. Update recovery and death timers,
/// then respawn via Character::new when due.
pub fn step(world: &World, character: &mut Character) {
    if character.health == 0 {
        character.pending_damage = 0;
        character.respawn_ticks = character.respawn_ticks.saturating_sub(1);
        if character.respawn_ticks == 0 {
            *character = Character::new(character.spawn, character.loadout);
        }
        return;
    }

    let contact = contact_damage(world, character);
    let total = u32::from(character.pending_damage) + contact;
    let damage_percent = u32::from(items::ARMOUR[character.loadout.armour as usize].damage_percent);
    let (applied, carry) = if damage_percent == 0 {
        (0, 0)
    } else {
        let scaled = total * damage_percent;
        (scaled / 100, (scaled % 100) / damage_percent)
    };
    character.pending_damage = carry as u16;

    if applied > 0 {
        character.health = character
            .health
            .saturating_sub(applied.min(u32::from(u16::MAX)) as u16);
        character.ticks_since_damage = 0;
        if character.health == 0 {
            character.pending_damage = 0;
            character.respawn_ticks = RESPAWN_DELAY_TICKS;
        }
    } else {
        character.ticks_since_damage = character.ticks_since_damage.saturating_add(1);
        if character.ticks_since_damage >= RECOVERY_DELAY_TICKS {
            character.health = character
                .health
                .saturating_add(RECOVERY_UNITS_PER_TICK)
                .min(FULL_HEALTH);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Action, Game, HEIGHT, Input, LOW, Loadout, Movement, Swing, arena, items::PLATE};
    use sim::Cell;

    fn place_cells(world: &mut World, origin: (u32, u32), material: Material, count: usize) {
        let mut placed = 0;
        for dy in 0..HEIGHT as u32 {
            for dx in 0..WIDTH as u32 {
                if placed == count {
                    return;
                }
                world
                    .set(origin.0 + dx, origin.1 + dy, Cell::new(material))
                    .unwrap();
                placed += 1;
            }
        }
    }

    fn verify_contact_damage_for_character(template: Character) {
        let origin = (
            (template.position.0 / CELL) as u32,
            (template.position.1 / CELL) as u32,
        );
        // Acid: 1, 2, 3, 4 and many (24) cells -> 5, 10, 15, 20, 20 units/tick.
        for (count, per_tick) in [(1, 5u16), (2, 10), (3, 15), (4, 20), (24, 20)] {
            let mut world = World::new(320, 180, 42).unwrap();
            let mut c = template;
            place_cells(&mut world, origin, Material::Acid, count);
            step(&world, &mut c);
            assert_eq!(c.health, FULL_HEALTH - per_tick, "acid count={count}");
            assert_eq!(c.ticks_since_damage, 0);
            for _ in 1..60 {
                step(&world, &mut c);
            }
            assert_eq!(
                c.health,
                FULL_HEALTH - per_tick * 60,
                "acid 1s count={count}"
            );
        }

        // Plasma: 1, 2, 3, 4 and many (24) cells -> 10, 20, 30, 40, 40 units/tick.
        for (count, per_tick) in [(1, 10u16), (2, 20), (3, 30), (4, 40), (24, 40)] {
            let mut world = World::new(320, 180, 42).unwrap();
            let mut c = template;
            place_cells(&mut world, origin, Material::Plasma, count);
            step(&world, &mut c);
            assert_eq!(c.health, FULL_HEALTH - per_tick, "plasma count={count}");
            assert_eq!(c.ticks_since_damage, 0);
            for _ in 1..60 {
                step(&world, &mut c);
            }
            assert_eq!(
                c.health,
                FULL_HEALTH - per_tick * 60,
                "plasma 1s count={count}"
            );
        }

        // Acid and plasma together apply simultaneously and independently cap at 4 each.
        for (acid_n, plasma_n, per_tick) in [(1, 1, 15u16), (2, 3, 40), (4, 4, 60), (12, 12, 60)] {
            let mut world = World::new(320, 180, 42).unwrap();
            let mut c = template;
            place_cells(&mut world, origin, Material::Acid, acid_n);
            for i in 0..plasma_n {
                let dx = (i % WIDTH as usize) as u32;
                let dy = HEIGHT as u32 - 1 - (i / WIDTH as usize) as u32;
                world
                    .set(origin.0 + dx, origin.1 + dy, Cell::new(Material::Plasma))
                    .unwrap();
            }
            step(&world, &mut c);
            assert_eq!(
                c.health,
                FULL_HEALTH - per_tick,
                "acid={acid_n} plasma={plasma_n}"
            );
            assert_eq!(c.ticks_since_damage, 0);
        }
    }

    fn verify_plate_armour_for_character(mut template: Character) {
        template.loadout.armour = PLATE;
        let origin = (
            (template.position.0 / CELL) as u32,
            (template.position.1 / CELL) as u32,
        );

        // 1 cell of acid = 5 pre-armour units/tick -> alternates 2 and 3 with 1-unit carry.
        // Over 60 ticks (1s), exact half of 300 is 150 units.
        let mut world = World::new(320, 180, 42).unwrap();
        let mut c = template;
        place_cells(&mut world, origin, Material::Acid, 1);
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 2);
        assert_eq!(c.pending_damage, 1);
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 5);
        assert_eq!(c.pending_damage, 0);
        for _ in 2..60 {
            step(&world, &mut c);
        }
        assert_eq!(c.health, FULL_HEALTH - 150);
        assert_eq!(c.pending_damage, 0);

        // 1 cell of acid + 1 cell of plasma = 15 pre-armour -> 7 (carry 1), then 8 (carry 0).
        let mut world = World::new(320, 180, 42).unwrap();
        let mut c = template;
        world
            .set(origin.0, origin.1, Cell::new(Material::Acid))
            .unwrap();
        world
            .set(origin.0 + 1, origin.1, Cell::new(Material::Plasma))
            .unwrap();
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 7);
        assert_eq!(c.pending_damage, 1);
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 15);
        assert_eq!(c.pending_damage, 0);

        // 4 acid + 4 plasma = 60 pre-armour -> exact half = 30.
        let mut world = World::new(320, 180, 42).unwrap();
        let mut c = template;
        place_cells(&mut world, origin, Material::Acid, 4);
        for dx in 0..4u32 {
            world
                .set(
                    origin.0 + dx,
                    origin.1 + HEIGHT as u32 - 1,
                    Cell::new(Material::Plasma),
                )
                .unwrap();
        }
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 30);
        assert_eq!(c.pending_damage, 0);

        // Combine queued attack hit + contact damage + prior carry before applying plate.
        let mut world = World::new(320, 180, 42).unwrap();
        let mut c = template;
        world
            .set(origin.0, origin.1, Cell::new(Material::Acid))
            .unwrap();
        // Tick 1: 1 acid (5) -> applied 2, carry 1.
        step(&world, &mut c);
        assert_eq!((c.health, c.pending_damage), (FULL_HEALTH - 2, 1));
        // Tick 2: prior carry (1) + 1 acid (5) + 35-point blade (2100) = 2106 -> applied 1053, carry 0.
        hit(&mut c, 35, (384, -64));
        assert_eq!(c.velocity, (384, -64));
        assert_eq!(c.health, FULL_HEALTH - 2);
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH - 2 - 1053);
        assert_eq!(c.pending_damage, 0);
    }

    fn verify_recovery_for_character(template: Character) {
        let empty = World::new(320, 180, 42).unwrap();
        let mut c = template;
        hit(&mut c, 25, (100, -50));
        assert_eq!(c.velocity, (100, -50));
        assert_eq!(c.health, FULL_HEALTH);
        step(&empty, &mut c);
        let damaged_hp = FULL_HEALTH - 25 * 60;
        assert_eq!(c.health, damaged_hp);
        assert_eq!(c.ticks_since_damage, 0);

        // 179 ticks without damage: no recovery yet.
        for tick in 1..180u16 {
            step(&empty, &mut c);
            assert_eq!(c.health, damaged_hp, "unexpected early heal at tick {tick}");
            assert_eq!(c.ticks_since_damage, tick);
        }

        // Tick 180 (exactly 3 seconds after last damage): recovery starts at 20 units/tick.
        step(&empty, &mut c);
        assert_eq!(c.ticks_since_damage, 180);
        assert_eq!(c.health, damaged_hp + 20);

        // 59 more ticks = 60 recovery ticks total = +1200 units (+20 points).
        for _ in 1..60 {
            step(&empty, &mut c);
        }
        assert_eq!(c.health, damaged_hp + 1200);

        // New hit mid-recovery resets timer and delays recovery for another 3 seconds.
        hit(&mut c, 10, (0, 0));
        step(&empty, &mut c);
        let after_second_hit = damaged_hp + 1200 - 600;
        assert_eq!(c.health, after_second_hit);
        assert_eq!(c.ticks_since_damage, 0);
        for _ in 0..179 {
            step(&empty, &mut c);
            assert_eq!(c.health, after_second_hit);
        }
        step(&empty, &mut c);
        assert_eq!(c.health, after_second_hit + 20);

        // Recovers to full health and never exceeds FULL_HEALTH.
        for _ in 0..100 {
            step(&empty, &mut c);
        }
        assert_eq!(c.health, FULL_HEALTH);

        // With plate carry = 1 and no new hit, recovery still starts at tick 180.
        let mut plated = template;
        plated.loadout.armour = PLATE;
        let mut acid_world = World::new(320, 180, 42).unwrap();
        let origin = (
            (plated.position.0 / CELL) as u32,
            (plated.position.1 / CELL) as u32,
        );
        place_cells(&mut acid_world, origin, Material::Acid, 1);
        step(&acid_world, &mut plated);
        assert_eq!((plated.health, plated.pending_damage), (FULL_HEALTH - 2, 1));
        for tick in 1..180u16 {
            step(&empty, &mut plated);
            assert_eq!(
                plated.health,
                FULL_HEALTH - 2,
                "carry test early heal tick {tick}"
            );
            assert_eq!(plated.pending_damage, 1);
            assert_eq!(plated.ticks_since_damage, tick);
        }
        step(&empty, &mut plated);
        assert_eq!(plated.health, FULL_HEALTH);
        assert_eq!(plated.ticks_since_damage, 180);
    }

    fn verify_death_and_respawn_for_character(template: Character) {
        let mut world = World::new(320, 180, 42).unwrap();
        let mut c = template;
        // Move away from spawn, switch outfit, drain energy, set transient state.
        c.position = (50 * CELL, 50 * CELL);
        c.velocity = (128, -256);
        c.facing_right = false;
        c.loadout.ranged = 1;
        c.loadout.outfit = 1;
        c.energy = 0;
        c.gun_cooldown = 9;
        c.swing.action = Action::Blade;
        c.swing.age = 4;
        c.movement.jet = true;

        // Place acid and plasma on the displaced body so it stays in hazards while dead.
        place_cells(&mut world, (50, 50), Material::Acid, 4);
        place_cells(&mut world, (50, 56), Material::Plasma, 4);
        let world_before = sim::digest(&world);

        // Lethal hit + contact damage in the same tick (200 pts kills even through plate).
        hit(&mut c, 200, (500, 0));
        step(&world, &mut c);
        assert_eq!(c.health, 0);
        assert_eq!(c.respawn_ticks, 60);
        assert_eq!(c.pending_damage, 0);
        let dead_velocity = c.velocity;

        // Stay dead for 59 more ticks despite remaining in acid+plasma and receiving hits.
        for remaining in (1..=59u8).rev() {
            hit(&mut c, 50, (999, -999));
            assert_eq!(c.velocity, dead_velocity);
            assert_eq!(c.pending_damage, 0);
            step(&world, &mut c);
            assert_eq!(c.health, 0);
            assert_eq!(c.respawn_ticks, remaining);
        }

        // Tick 60: respawns at spawn with full health, full outfit energy and reset transient state.
        step(&world, &mut c);
        assert_eq!(c.position, template.spawn);
        assert_eq!(c.velocity, (0, 0));
        assert_eq!(c.health, FULL_HEALTH);
        assert_eq!(c.energy, items::OUTFITS[1].capacity);
        assert_eq!(c.respawn_ticks, 0);
        assert_eq!(c.ticks_since_damage, 0);
        assert_eq!(c.pending_damage, 0);
        assert!(c.facing_right);
        assert_eq!(c.gun_cooldown, 0);
        assert_eq!(c.swing.action, Action::Idle);
        assert!(!c.movement.jet);
        assert_eq!(c.loadout.ranged, 1);
        assert_eq!(c.loadout.outfit, 1);
        assert_eq!(c.loadout.armour, template.loadout.armour);
        assert_eq!(sim::digest(&world), world_before);

        // Exact-to-zero death with odd carry clears pending_damage and starts 60-tick timer.
        let mut exact = template;
        exact.loadout.armour = PLATE;
        exact.health = 2;
        let mut one_acid = World::new(320, 180, 42).unwrap();
        let origin = (
            (exact.position.0 / CELL) as u32,
            (exact.position.1 / CELL) as u32,
        );
        place_cells(&mut one_acid, origin, Material::Acid, 1);
        step(&one_acid, &mut exact);
        assert_eq!(exact.health, 0);
        assert_eq!(exact.pending_damage, 0);
        assert_eq!(exact.respawn_ticks, 60);
    }

    #[test]
    fn zero_point_push_and_multi_hit_same_tick() {
        let empty = World::new(32, 32, 42).unwrap();
        let mut c = Character::new((4 * CELL, 4 * CELL), Loadout::default());
        c.health = FULL_HEALTH - 600;
        c.ticks_since_damage = 179;

        // Zero-point hit pushes immediately without counting as damage or resetting recovery.
        hit(&mut c, 0, (256, -128));
        assert_eq!(c.velocity, (256, -128));
        step(&empty, &mut c);
        assert_eq!(c.ticks_since_damage, 180);
        assert_eq!(c.health, FULL_HEALTH - 580);

        // Multiple hits in the same tick combine with contact damage before armour.
        let mut plated = Character::new(
            (4 * CELL, 4 * CELL),
            Loadout {
                armour: PLATE,
                ..Loadout::default()
            },
        );
        let mut world = World::new(32, 32, 42).unwrap();
        world.set(4, 4, Cell::new(Material::Acid)).unwrap();
        hit(&mut plated, 8, (100, 0));
        hit(&mut plated, 8, (100, 0));
        assert_eq!(plated.velocity, (200, 0));
        // 2 * 480 + 5 = 965 pre-armour -> 482 applied, 1 carry.
        step(&world, &mut plated);
        assert_eq!(plated.health, FULL_HEALTH - 482);
        assert_eq!(plated.pending_damage, 1);
    }

    #[test]
    fn contact_damage_player_and_dummy() {
        let (_, characters) = arena::build(42);
        verify_contact_damage_for_character(characters[0]);
        verify_contact_damage_for_character(characters[1]);
    }

    #[test]
    fn plate_armour_player_and_dummy() {
        let (_, characters) = arena::build(42);
        verify_plate_armour_for_character(characters[0]);
        verify_plate_armour_for_character(characters[3]);
    }

    #[test]
    fn recovery_timing_player_and_dummy() {
        let (_, characters) = arena::build(42);
        verify_recovery_for_character(characters[0]);
        verify_recovery_for_character(characters[1]);
    }

    #[test]
    fn death_and_respawn_player_and_dummy() {
        let (_, characters) = arena::build(42);
        verify_death_and_respawn_for_character(characters[0]);
        verify_death_and_respawn_for_character(characters[1]);
        verify_death_and_respawn_for_character(characters[3]);
    }

    #[test]
    fn harmless_materials_and_body_boundaries() {
        let mut world = World::new(32, 32, 42).unwrap();
        let origin = (10u32, 10u32);
        let mut c = Character::new((10 * CELL, 10 * CELL), Loadout::default());

        // Fill body with all non-damaging materials.
        let harmless = [
            Material::Empty,
            Material::Alloy,
            Material::Regolith,
            Material::Coolant,
            Material::Steam,
        ];
        for (i, y) in (origin.1..origin.1 + HEIGHT as u32).enumerate() {
            for (j, x) in (origin.0..origin.0 + WIDTH as u32).enumerate() {
                world
                    .set(x, y, Cell::new(harmless[(i + j) % harmless.len()]))
                    .unwrap();
            }
        }
        // Surround the outside border of the aligned body with acid and plasma.
        for x in origin.0 - 1..=origin.0 + WIDTH as u32 {
            world
                .set(x, origin.1 - 1, Cell::new(Material::Acid))
                .unwrap();
            world
                .set(x, origin.1 + HEIGHT as u32, Cell::new(Material::Plasma))
                .unwrap();
        }
        for y in origin.1..origin.1 + HEIGHT as u32 {
            world
                .set(origin.0 - 1, y, Cell::new(Material::Acid))
                .unwrap();
            world
                .set(origin.0 + WIDTH as u32, y, Cell::new(Material::Plasma))
                .unwrap();
        }
        step(&world, &mut c);
        assert_eq!(c.health, FULL_HEALTH);

        // Fractions round down, so the borders stay outside until the next whole cell.
        for (offset, damage) in [
            ((1, 0), 0),
            ((0, 1), 0),
            ((CELL - 1, CELL - 1), 0),
            ((CELL, 0), 40),
            ((0, CELL), 40),
            ((-1, 0), 20),
            ((0, -1), 20),
        ] {
            let mut c = Character::new(
                (10 * CELL + offset.0, 10 * CELL + offset.1),
                Loadout::default(),
            );
            step(&world, &mut c);
            assert_eq!(c.health, FULL_HEALTH - damage, "offset {offset:?}");
        }

        // Out-of-bounds positions never panic and deal zero damage.
        for pos in [
            (-WIDTH * CELL, 0),
            (32 * CELL, 0),
            (i32::MIN, i32::MIN),
            (i32::MAX, i32::MAX),
        ] {
            let mut oob = Character::new(pos, Loadout::default());
            step(&world, &mut oob);
            assert_eq!(oob.health, FULL_HEALTH);
        }
    }

    #[test]
    fn contact_covers_the_rounded_down_body_at_fractions_and_world_edges() {
        // Body corners in whole cells: inside the world and partly outside each edge.
        for (left, top) in [(10, 10), (-3, 10), (10, -5), (-3, -5), (29, 10), (10, 25)] {
            for fraction in [(0, 0), (1, 1), (CELL - 1, CELL - 1)] {
                let position = (left * CELL + fraction.0, top * CELL + fraction.1);
                for y in (top - 1).max(0)..(top + HEIGHT + 1).min(32) {
                    for x in (left - 1).max(0)..(left + WIDTH + 1).min(32) {
                        let mut world = World::new(32, 32, 42).unwrap();
                        world
                            .set(x as u32, y as u32, Cell::new(Material::Acid))
                            .unwrap();
                        let mut c = Character::new(position, Loadout::default());
                        step(&world, &mut c);
                        let inside =
                            (left..left + WIDTH).contains(&x) && (top..top + HEIGHT).contains(&y);
                        assert_eq!(
                            c.health,
                            FULL_HEALTH - if inside { 5 } else { 0 },
                            "position {position:?} cell ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn respawn_resets_every_transient_field() {
        let world = World::new(32, 32, 42).unwrap();
        let spawn = (4 * CELL, 5 * CELL);
        let loadout = Loadout {
            ranged: 1,
            melee: 0,
            outfit: 1,
            armour: PLATE,
        };
        // Full literals make a new field fail to compile until it is covered here.
        let mut c = Character {
            position: (1, 2),
            velocity: (3, 4),
            spawn,
            facing_right: false,
            health: 0,
            pending_damage: 5,
            ticks_since_damage: 6,
            respawn_ticks: 1,
            energy: 7,
            loadout,
            hand: crate::Hand::Sword,
            swap_ticks: 23,
            early: Input::KICK,
            early_ticks: 7,
            torch: true,
            movement: Movement {
                grounded: true,
                submerged: true,
                jet: true,
                jump_held: 8,
                late_jump: 9,
                early_jump: 10,
                landing_speed: 11,
                low: true,
            },
            swing: Swing {
                action: Action::Kick,
                age: 12,
                aim: (13, 14),
                hits: 15,
                lifted: 16,
                cut: 17,
                wall_kicked: true,
            },
            gun_cooldown: 18,
            input: Input {
                held: 19,
                aim: (20, 21),
            },
            pressed: 22,
        };
        step(&world, &mut c);
        assert_eq!(
            format!("{c:?}"),
            format!("{:?}", Character::new(spawn, loadout))
        );
    }

    #[test]
    fn pushes_add_up_and_huge_values_saturate() {
        let world = World::new(32, 32, 42).unwrap();
        for armour in [0, PLATE] {
            let fresh = Character::new(
                (4 * CELL, 4 * CELL),
                Loadout {
                    armour,
                    ..Loadout::default()
                },
            );
            let mut c = fresh;
            hit(&mut c, 0, (100, -200));
            hit(&mut c, 0, (30, -40));
            assert_eq!(c.velocity, (130, -240));
            hit(&mut c, 0, (i32::MAX, i32::MIN));
            assert_eq!(c.velocity, (i32::MAX, i32::MIN));

            // 1093 points exceed u16 units alone, 1000 + 100 only when added.
            for points in [[1093, 0], [1000, 100], [u16::MAX, u16::MAX]] {
                let mut c = fresh;
                for p in points {
                    hit(&mut c, p, (0, 0));
                }
                assert_eq!(c.pending_damage, u16::MAX, "{points:?}");
                step(&world, &mut c);
                assert_eq!((c.health, c.respawn_ticks), (0, 60), "{points:?}");
            }
        }
    }

    #[test]
    fn arena_death_and_respawn_leave_world_unchanged_for_player_and_dummy() {
        let mut game = Game::arena(42);
        let (control_world, _) = arena::build(42);
        let mut control = Game::without_player(control_world);

        let targets = [0usize, 1, 3];
        let spawns: Vec<(u32, u32, bool)> = targets
            .iter()
            .map(|&idx| {
                let c = game.characters()[idx];
                (
                    (c.spawn.0 / CELL) as u32,
                    (c.spawn.1 / CELL) as u32,
                    c.loadout.armour == PLATE,
                )
            })
            .collect();

        // Build a regolith-lined acid basin at the feet and an alloy-capped plasma
        // pocket at the head so both hazards remain inside each body through World::step.
        let paint_hazards = |world: &mut World| {
            let plasma = Cell {
                life: 255,
                ..Cell::new(Material::Plasma)
            };
            for &(left, top, _) in &spawns {
                let bottom = top + HEIGHT as u32;
                for x in left..left + WIDTH as u32 {
                    world.set(x, bottom, Cell::new(Material::Regolith)).unwrap();
                    world.set(x, bottom - 1, Cell::new(Material::Acid)).unwrap();
                    world.set(x, top - 1, Cell::new(Material::Alloy)).unwrap();
                    world.set(x, top, plasma).unwrap();
                }
                for y in [top, bottom - 1] {
                    world.set(left - 1, y, Cell::new(Material::Alloy)).unwrap();
                    world
                        .set(left + WIDTH as u32, y, Cell::new(Material::Alloy))
                        .unwrap();
                }
            }
        };
        paint_hazards(game.world_mut());
        paint_hazards(control.world_mut());

        // Acid (20/tick) + plasma (40/tick) = 60/tick unarmoured (dies tick 100),
        // 30/tick with plate (dies tick 200).
        for tick in 1..=260u32 {
            game.step(Input::default());
            control.step(Input::default());
            assert_eq!(
                sim::digest(game.world()),
                sim::digest(control.world()),
                "world diverged at tick {tick}"
            );
            for (slot, &idx) in targets.iter().enumerate() {
                let death_tick = if spawns[slot].2 { 200 } else { 100 };
                let c = game.characters()[idx];
                if tick < death_tick {
                    assert!(c.health > 0, "char {idx} died early at tick {tick}");
                } else if tick < death_tick + 60 {
                    assert_eq!(c.health, 0, "char {idx} expected dead at tick {tick}");
                    assert_eq!(c.respawn_ticks, (death_tick + 60 - tick) as u8);
                } else if tick == death_tick + 60 {
                    assert_eq!(
                        c.health, FULL_HEALTH,
                        "char {idx} expected respawn at tick {tick}"
                    );
                    assert_eq!(c.respawn_ticks, 0);
                }
            }
        }
    }

    /// Fire over a crouching head does not burn, and all seven rows below do.
    #[test]
    fn contact_covers_only_the_low_body_while_crouching() {
        for low in [false, true] {
            // Feet on row 22 in both poses.
            let rows = if low { LOW } else { HEIGHT };
            for y in 8..24 {
                let mut world = World::new(32, 32, 42).unwrap();
                world
                    .set(12, y as u32, Cell::new(Material::Plasma))
                    .unwrap();
                let mut c = Character::new((10 * CELL + 9, (22 - rows) * CELL), Loadout::default());
                c.movement.low = low;
                step(&world, &mut c);
                let inside = (22 - rows..22).contains(&y);
                let expected = FULL_HEALTH - if inside { 10 } else { 0 };
                assert_eq!(c.health, expected, "low {low} row {y}");
            }
        }
    }
}
