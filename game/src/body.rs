use crate::Character;
use sim::World;

/// #27 no-op. Read input/pressed and equipment on a living character.
/// Write position, velocity, facing, energy and Movement (including jet and
/// pre-clamp liquid entry speed). Reset trapped bodies via Character::new.
pub fn step(_world: &World, _character: &mut Character) {}
