//! Deterministic mouse strokes.
use sim::{Cell, Material, World};

/// Paint a solid disc along the inclusive line between two in-world cells.
/// Use equal endpoints for a dab. Clip the disc at edges. The caller supplies
/// a radius of 0 through 12 and ends the stroke on release or leaving the image.
/// New plasma starts with life 120 and new steam with life 80.
pub fn paint(world: &mut World, from: (u32, u32), to: (u32, u32), material: Material, radius: u8) {
    let mut cell = Cell::new(material);
    cell.life = match material {
        Material::Plasma => 120,
        Material::Steam => 80,
        _ => 0,
    };
    let r = u32::from(radius);
    // One sample per cell on the longer axis. Round ties the same way
    // in both directions. A single dab has just the i = 0 sample.
    let steps = u64::from(from.0.abs_diff(to.0).max(from.1.abs_diff(to.1)));
    let n = steps.max(1);
    for i in 0..=steps {
        let lerp =
            |a: u32, b: u32| ((u64::from(a) * (n - i) + u64::from(b) * i + n / 2) / n) as u32;
        let cx = lerp(from.0, to.0);
        let cy = lerp(from.1, to.1);
        for y in cy.saturating_sub(r)..=cy.saturating_add(r).min(world.height() - 1) {
            for x in cx.saturating_sub(r)..=cx.saturating_add(r).min(world.width() - 1) {
                if x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2) <= r * r {
                    world.set(x, y, cell);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{Control, Session};
    use sim::{Cell, digest, scene};

    #[test]
    fn one_cell_replaces_all_fields_and_erases() {
        let mut world = World::new(3, 3, 42).unwrap();
        world.set(
            1,
            1,
            Cell {
                flags: 5,
                ..Cell::new(Material::Alloy)
            },
        );
        for (material, life) in [
            (Material::Plasma, 120),
            (Material::Steam, 80),
            (Material::Empty, 0),
        ] {
            paint(&mut world, (1, 1), (1, 1), material, 0);
            assert_eq!(
                world.get(1, 1),
                Some(Cell {
                    life,
                    ..Cell::new(material)
                })
            );
            assert_eq!(
                world
                    .cells()
                    .iter()
                    .filter(|c| **c != Cell::default())
                    .count(),
                usize::from(life != 0)
            );
        }
    }

    #[test]
    fn largest_disc_is_solid_and_clipped() {
        for center in [(0, 0), (13, 13), (26, 26)] {
            let mut world = World::new(27, 27, 42).unwrap();
            paint(&mut world, center, center, Material::Coolant, 12);
            for y in 0..27u32 {
                for x in 0..27u32 {
                    assert_eq!(
                        world.get(x, y).unwrap().material == Material::Coolant,
                        x.abs_diff(center.0).pow(2) + y.abs_diff(center.1).pow(2) <= 144
                    );
                }
            }
        }
    }

    #[test]
    fn fast_diagonal_covers_each_column_in_both_directions() {
        let mut world = World::new(101, 51, 42).unwrap();
        for (from, to, material) in [
            ((100, 0), (0, 50), Material::Alloy),
            ((0, 50), (100, 0), Material::Empty),
        ] {
            paint(&mut world, from, to, material, 0);
            for x in 0u32..=100 {
                assert!((0..=50).any(|y| (2 * y + x).abs_diff(100u32) <= 1
                    && world.get(x, y).unwrap().material == material));
            }
            if material == Material::Empty {
                assert!(world.cells().iter().all(|c| *c == Cell::default()));
            }
        }
    }

    #[test]
    fn paused_strokes_replay_at_the_same_ticks() {
        let replay = || {
            let mut session = Session::new(scene::chamber, 42);
            session.control(Control::TogglePause);
            for (tick, material) in [Material::Plasma, Material::Coolant]
                .into_iter()
                .enumerate()
            {
                let before = digest(session.world());
                paint(session.world_mut(), (10, 20), (25, 60), material, 3);
                session.advance(1.0);
                assert_eq!(session.world().tick(), tick as u64);
                assert_ne!(digest(session.world()), before);
                session.control(Control::Step);
            }
            digest(session.world())
        };
        assert_eq!(replay(), replay());
    }
}
