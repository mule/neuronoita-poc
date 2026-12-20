use sim::{Cell, Material::*, World};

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

/// FNV-1a over the canonical little-endian replay format in docs/epic-1.md.
pub fn digest(world: &World) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    };
    feed(&world.width().to_le_bytes());
    feed(&world.height().to_le_bytes());
    feed(&world.seed().to_le_bytes());
    feed(&world.tick().to_le_bytes());
    for cell in world.cells() {
        let [lo, hi] = cell.temperature.to_le_bytes();
        feed(&[
            cell.material as u8,
            lo,
            hi,
            cell.life,
            cell.flags,
            cell.variation,
            cell.vx as u8,
            cell.vy as u8,
        ]);
    }
    hash
}
