use crate::{Cell, Material::*, World};

/// Return true when the pair reacted, suppressing the ordinary liquid turn.
pub(crate) fn react(world: &mut World, i: usize) -> bool {
    let Some(j) = world.neighbor(i, 0, 1) else {
        return false;
    };
    let product = match (world.cells[i].material, world.cells[j].material) {
        (Coolant, Plasma) => Cell {
            life: 80,
            ..Cell::new(Steam)
        },
        (Acid, Alloy) if world.choice(i, 2) % 100 < 4 => Cell::default(),
        _ => return false,
    };
    world.pair(i, j, product, product);
    true
}

#[cfg(test)]
mod tests {
    use super::react;
    use crate::{Cell, Material::*, World};

    #[test]
    fn coolant_quenches_before_motion_and_fresh_steam_waits() {
        let mut world = World::new(2, 2, 42).unwrap();
        world.set(0, 0, Cell::new(Coolant)).unwrap();
        world
            .set(
                0,
                1,
                Cell {
                    life: 12,
                    ..Cell::new(Plasma)
                },
            )
            .unwrap();
        world.step();
        let steam = Cell {
            life: 80,
            ..Cell::new(Steam)
        };
        assert_eq!(
            world.cells(),
            [steam, Cell::default(), steam, Cell::default()]
        );
        assert_eq!(world.locked, [true, false, true, false]);
    }

    #[test]
    fn corrosion_consumes_only_the_vertical_pair_below_four() {
        let mut world = World::new(2, 2, 12).unwrap();
        world.cells.copy_from_slice(&[
            Cell::new(Acid),
            Cell::new(Alloy),
            Cell::new(Alloy),
            Cell::new(Acid),
        ]);
        assert_eq!(world.choice(0, 2) % 100, 3);
        assert!(react(&mut world, 0));
        assert_eq!(
            world.cells(),
            [
                Cell::default(),
                Cell::new(Alloy),
                Cell::default(),
                Cell::new(Acid)
            ]
        );
        assert_eq!(world.locked, [true, false, true, false]);
    }

    #[test]
    fn roll_four_leaves_liquid_free_to_move() {
        let mut world = World::new(2, 2, 24).unwrap();
        world.cells[0] = Cell::new(Acid);
        world.cells[2] = Cell::new(Alloy);
        assert_eq!(world.choice(0, 2) % 100, 4);
        assert!(!react(&mut world, 0));
        assert_eq!(world.locked, [false; 4]);
        let side = world.neighbor(0, 1, 0).unwrap();
        world.swap(0, side);
        assert_eq!(world.cells()[1], Cell::new(Acid));
    }

    #[test]
    fn no_reaction_for_reversed_unrelated_locked_or_missing_contacts() {
        let mut world = World::new(1, 2, 12).unwrap();
        for (a, b) in [
            (Plasma, Coolant),
            (Alloy, Acid),
            (Acid, Plasma),
            (Coolant, Alloy),
        ] {
            let pair = [Cell::new(a), Cell::new(b)];
            world.cells.copy_from_slice(&pair);
            assert!(!react(&mut world, 0));
            assert_eq!(world.cells(), pair);
        }
        world
            .cells
            .copy_from_slice(&[Cell::new(Coolant), Cell::new(Plasma)]);
        world.locked[1] = true;
        assert!(!react(&mut world, 0));
        world.locked[1] = false;
        world.cells[1] = Cell::new(Coolant);
        assert!(!react(&mut world, 1));
    }
}
