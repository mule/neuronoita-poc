//! Seeded scenes shared by replay, benchmarks and the viewer.
use crate::{Cell, Material::*, World};

/// Reproduce seedDemoChamber in the browser's x-major fill order.
/// The fill-only 64-bit LCG uses the high word for integer percentages.
pub fn chamber(seed: u64) -> World {
    let mut world = World::new(180, 100, seed).expect("allocate demo chamber");
    let mut state = seed;
    for (xs, ys, material, percent) in [
        (20..160, 88..90, Alloy, 100),
        (20..75, 52..53, Alloy, 100),
        (105..160, 42..43, Alloy, 100),
        (20..21, 52..88, Alloy, 100),
        (159..160, 52..88, Alloy, 100),
        (24..70, 40..51, Coolant, 80),
        (112..154, 30..41, Acid, 85),
        (76..104, 78..87, Regolith, 85),
        (78..102, 74..76, Plasma, 100),
    ] {
        let mut cell = Cell::new(material);
        if material == Plasma {
            cell.life = 120;
        }
        for x in xs {
            for y in ys.clone() {
                if percent < 100 {
                    state = state
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407);
                    if (state >> 32) % 100 >= percent {
                        continue;
                    }
                }
                world.set(x, y, cell).expect("in-bounds chamber rectangle");
            }
        }
    }
    world
}

/// Build the active 512×288 benchmark mixture with a solid alloy floor.
pub fn stress(seed: u64) -> World {
    let mut world = World::new(512, 288, seed).unwrap();
    let mut state = world.seed();
    for y in 0..world.height() {
        for x in 0..world.width() {
            let material = if y == 287 {
                Alloy
            } else {
                // Use the high four bits of a wrapping LCG for a repeatable mixture.
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                match state >> 60 {
                    0..=2 => Alloy,
                    3..=4 => Regolith,
                    5..=6 => Coolant,
                    7..=8 => Acid,
                    9 => Plasma,
                    10 => Steam,
                    _ => continue,
                }
            };
            let mut cell = Cell::new(material);
            if matches!(material, Steam | Plasma) {
                cell.life = 200;
            }
            world.set(x, y, cell).unwrap();
        }
    }
    world
}
