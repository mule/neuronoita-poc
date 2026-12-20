//! Headless cellular simulation.
#![forbid(unsafe_code)]
mod cell;
mod gas;
mod liquid;
mod powder;
mod reaction;
#[allow(dead_code)] // Remove once all rule hooks are implemented.
mod tick;
mod world;

pub use cell::{Cell, Material};
pub use world::World;
