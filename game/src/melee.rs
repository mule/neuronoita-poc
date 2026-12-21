use crate::{Character, Flying};
use sim::World;

/// #33 no-op. Update living actors' swings and wall kick velocity. Use
/// health::hit once per target, debris::lift for cuts/throws and redirect
/// existing flying slots in place (including owner).
pub fn step(_world: &mut World, _characters: &mut [Character], _flying: &mut [Option<Flying>]) {}
