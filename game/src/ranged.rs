use crate::{Bolt, Character, Flying};
use sim::World;

/// #34 no-op. Update living actors' gun cooldown and recoil, fire and
/// advance bolts. Use health::hit and debris::lift on impact.
pub fn step(
    _world: &mut World,
    _characters: &mut [Character],
    _bolts: &mut [Option<Bolt>],
    _flying: &mut [Option<Flying>],
) {
}
