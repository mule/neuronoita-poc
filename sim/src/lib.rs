//! Headless cellular simulation.
#![forbid(unsafe_code)]
mod cell;
mod gas;
mod liquid;
mod powder;
mod reaction;
mod tick;
mod world;

pub use cell::{Cell, Material};
pub use world::World;
