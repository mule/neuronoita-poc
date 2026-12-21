use crate::{Character, Vector};
use sim::World;

/// #28 no-op. Queue whole points as pending damage (60 units each) and
/// add push to velocity immediately. Callers exclude dead targets and self.
pub fn hit(_target: &mut Character, _points: u16, _push: Vector) {}

/// #28 no-op. Resolve queued and contact damage with armour once, clear
/// pending damage, update recovery/death timers and respawn via Character::new.
pub fn step(_world: &World, _character: &mut Character) {}
