use crate::{Character, Vector};
use sim::World;

/// #28 no-op. Queue whole points as pending damage (60 units each) and
/// add push to velocity immediately. Callers exclude dead targets and self.
pub fn hit(_target: &mut Character, _points: u16, _push: Vector) {}

/// #28 no-op. Combine queued and contact damage before applying armour.
/// With plate, subtract total / 2 and retain total % 2 in pending_damage.
/// The carry alone is not a new hit. Update recovery and death timers,
/// then respawn via Character::new when due.
pub fn step(_world: &World, _character: &mut Character) {}
