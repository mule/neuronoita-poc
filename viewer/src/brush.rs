//! E2.5 (#17) implements deterministic mouse strokes.
//! See the [painting contract](https://github.com/mule/neuronoita-poc/blob/main/docs/epic-2.md#painting).
use sim::{Material, World};

/// Paint a solid disc along the inclusive line between two in-world cells.
/// Use equal endpoints for a dab. Clip the disc at edges. The caller supplies
/// a radius of 0 through 12 and ends the stroke on release or leaving the image.
/// New plasma starts with life 120 and new steam with life 80.
pub fn paint(
    _world: &mut World,
    _from: (u32, u32),
    _to: (u32, u32),
    _material: Material,
    _radius: u8,
) {
    todo!("E2.5")
}
