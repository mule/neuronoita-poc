use crate::{Character, Flying};
use sim::World;

/// #32 no-op. For each living actor read movement.jet and landing_speed,
/// passing grid coordinates and launch velocity to debris::lift.
pub fn step(_world: &mut World, _characters: &[Character], _flying: &mut [Option<Flying>]) {}
