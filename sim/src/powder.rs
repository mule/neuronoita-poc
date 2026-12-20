use crate::{Material::*, World};

pub(crate) fn step(world: &mut World, i: usize) {
    if let Some(j) = world.neighbor(i, 0, 1)
        && matches!(world.cells[j].material, Empty | Coolant | Acid | Steam)
    {
        world.swap(i, j);
        return;
    }
    for dx in world.sides(i) {
        if let Some(j) = world.neighbor(i, dx, 1)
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
    fn falls_straight_one_row_per_tick() {
        let mut world = World::new(3, 3, 42).unwrap();
        let grain = Cell::new(Regolith);
        world.set(1, 0, grain).unwrap();
        for y in 1..=2 {
            world.step();
            assert_eq!(world.get(1, y), Some(grain));
            assert_eq!(world.get(1, y - 1), Some(Cell::default()));
        }
    }

    #[test]
    fn displacement_preserves_both_cells_without_aging_steam() {
        for material in [Coolant, Acid, Steam] {
            let mut world = World::new(1, 2, 7).unwrap();
            let grain = Cell {
                variation: 32,
                ..Cell::new(Regolith)
            };
            let displaced = Cell {
                life: 8,
                temperature: 155,
                vx: -2,
                ..Cell::new(material)
            };
            world.set(0, 0, grain).unwrap();
            world.set(0, 1, displaced).unwrap();
            world.step();
            assert_eq!(world.cells(), [displaced, grain]);
        }
    }

    #[test]
    fn both_diagonals_are_tried_in_seeded_order() {
        let grain = Cell::new(Regolith);
        for (seed, preferred) in [(42, 2), (43, 0)] {
            for blocked in [None, Some(0), Some(2)] {
                let mut world = World::new(3, 2, seed).unwrap();
                world.set(1, 0, grain).unwrap();
                world.set(1, 1, Cell::new(Alloy)).unwrap();
                let expected = if let Some(x) = blocked {
                    world.set(x, 1, Cell::new(Alloy)).unwrap();
                    2 - x
                } else {
                    preferred
                };
                world.step();
                assert_eq!(world.get(expected, 1), Some(grain));
            }
        }
    }

    #[test]
    fn pile_at_bottom_stays_put() {
        let mut world = World::new(3, 2, 7).unwrap();
        for (x, y) in [(0, 1), (1, 1), (2, 1), (1, 0)] {
            world.set(x, y, Cell::new(Regolith)).unwrap();
        }
        let before = world.cells().to_vec();
        world.step();
        assert_eq!(world.cells(), before);
    }
}
