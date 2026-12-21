use crate::{Cell, Material, World};

pub(crate) fn step(world: &mut World, i: usize) {
    if world.cells[i].life <= 1 {
        // Expiry leaves the site unlocked so another gas can rise into it this tick.
        world.cells[i] = Cell::default();
        return;
    }
    world.cells[i].life -= 1;
    let [first, second] = world.sides(i);
    for dx in [0, first, second] {
        if let Some(j) = world.neighbor(i, dx, -1)
            && world.cells[j].material == Material::Empty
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
    fn rises_once_per_tick_then_ages_at_top_and_expires() {
        for material in [Steam, Plasma] {
            let mut world = World::new(1, 3, 42).unwrap();
            let gas = Cell {
                life: 4,
                temperature: 350,
                ..Cell::new(material)
            };
            world.set(0, 2, gas).unwrap();
            for (row, life) in [(1, 3), (0, 2), (0, 1)] {
                world.step();
                assert_eq!(world.get(0, row), Some(Cell { life, ..gas }));
                assert_eq!(
                    world.cells().iter().filter(|c| c.material != Empty).count(),
                    1
                );
            }
            for _ in 0..2 {
                world.step();
                assert_eq!(world.cells(), [Cell::default(); 3]);
            }
        }
    }

    #[test]
    fn short_lived_gas_expires_before_motion() {
        for life in [0, 1] {
            let mut world = World::new(1, 2, 42).unwrap();
            world
                .set(
                    0,
                    1,
                    Cell {
                        life,
                        ..Cell::new(Plasma)
                    },
                )
                .unwrap();
            world.step();
            assert_eq!(world.cells(), [Cell::default(); 2]);
        }
    }

    #[test]
    fn prefers_vertical_then_seeded_diagonals_and_ages_when_trapped() {
        for blocked in 0..=3 {
            let mut world = World::new(3, 2, 42).unwrap();
            let [first, second] = world.sides(4);
            let order = [
                1,
                1usize.checked_add_signed(first).unwrap(),
                1usize.checked_add_signed(second).unwrap(),
                4,
            ];
            for &i in &order[..blocked] {
                world.cells[i] = Cell::new(Alloy);
            }
            let gas = Cell {
                life: 5,
                ..Cell::new(Steam)
            };
            world.cells[4] = gas;
            world.step();
            assert_eq!(world.cells()[order[blocked]], Cell { life: 4, ..gas });
        }
    }
}
