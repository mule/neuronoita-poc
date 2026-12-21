//! Headless cellular simulation.
#![forbid(unsafe_code)]
mod cell;
mod digest;
mod gas;
mod liquid;
mod powder;
mod reaction;
pub mod scene;
mod tick;
mod world;

pub use cell::{Cell, Material};
pub use digest::digest;
pub use world::World;
