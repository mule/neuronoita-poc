use crate::{Material::*, World};

pub(crate) fn step(world: &mut World, i: usize) {
    if let Some(j) = world.neighbor(i, 0, 1)
        && matches!(world.cells[j].material, Empty | Steam)
    {
        world.swap(i, j);
        return;
    }
    for dx in world.sides(i) {
        if let Some(j) = world.neighbor(i, dx, 0)
            && world.cells[j].material == Empty
        {
            world.swap(i, j);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cell, Material::*, World};

    #[test]
    fn shaft_fall_and_steam_swap_preserve_metadata() {
        for material in [Coolant, Acid] {
            let mut world = World::new(1, 3, 3).unwrap();
            let drop = Cell {
                temperature: 194,
                flags: 3,
                vy: 1,
                ..Cell::new(material)
            };
            let steam = Cell {
                life: 45,
                variation: 51,
                ..Cell::new(Steam)
            };
            world.set(0, 0, drop).unwrap();
            world.step();
            assert_eq!(world.cells(), [Cell::default(), drop, Cell::default()]);
            world.set(0, 2, steam).unwrap();
            world.step();
            assert_eq!(world.cells(), [Cell::default(), steam, drop]);
        }
    }

    #[test]
    fn walls_force_one_lateral_step_without_wrapping() {
        for material in [Coolant, Acid] {
            for (x, target) in [(0, 1), (4, 3)] {
                let mut world = World::new(5, 2, 42).unwrap();
                let drop = Cell::new(material);
                world.set(x, 1, drop).unwrap();
                world.step();
                assert_eq!(world.get(target, 1), Some(drop));
                assert_eq!(world.cells().iter().filter(|&&c| c == drop).count(), 1);
            }
        }
    }

    #[test]
    fn sealed_pocket_prevents_tunneling() {
        for material in [Coolant, Acid] {
            let mut world = World::new(5, 1, 7).unwrap();
            for x in [1, 3] {
                world.set(x, 0, Cell::new(Alloy)).unwrap();
            }
            let drop = Cell::new(material);
            world.set(2, 0, drop).unwrap();
            world.step();
            assert_eq!(world.get(2, 0), Some(drop));
        }
    }

    #[test]
    fn closed_basin_conserves_both_liquids() {
        let mut world = World::new(9, 5, 21).unwrap();
        for x in 0..7 {
            world
                .set(x, 0, Cell::new(if x % 2 == 0 { Coolant } else { Acid }))
                .unwrap();
        }
        for tick in 1..=100 {
            world.step();
            for (material, expected) in [(Coolant, 4), (Acid, 3), (Empty, 38)] {
                assert_eq!(
                    world
                        .cells()
                        .iter()
                        .filter(|c| c.material == material)
                        .count(),
                    expected,
                    "{material:?} at tick {tick}"
                );
            }
        }
    }
}
