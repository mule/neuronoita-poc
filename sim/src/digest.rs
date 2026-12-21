use crate::World;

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
