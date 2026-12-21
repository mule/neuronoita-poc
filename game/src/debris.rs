use crate::{Character, Flying, Vector};
use sim::World;

/// #32 no-op. Transfer one loose cell (or alloy as dust if cut) into
/// the first free slot. Return false without changing the grid on failure.
/// Owner is a character index. Source is in cells, velocity in 1/256 cells/tick.
pub fn lift(
    _world: &mut World,
    _flying: &mut [Option<Flying>],
    _owner: u8,
    _source: (u32, u32),
    _velocity: Vector,
    _cut: bool,
) -> bool {
    false
}

/// #32 no-op. Integrate in slot order, collide with living non-owners,
/// retry blocked landings and free a slot only after successful deposition.
pub fn step(_world: &mut World, _characters: &[Character], _flying: &mut [Option<Flying>]) {}
