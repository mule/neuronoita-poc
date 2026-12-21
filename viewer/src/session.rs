//! E2.3 (#15) implements controls and world advancement.
use crate::clock::Ticks;
use sim::World;

/// One keyboard action, applied before frame advancement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    TogglePause,
    Step,
    /// R rebuilds with the same seed and keeps the paused state.
    Reset,
    /// N rebuilds with the next seed and keeps the paused state.
    NextSeed,
}

/// Owns the world, scene constructor, pause state and clock.
pub struct Session {
    _private: (),
}

impl Session {
    /// Start running at tick zero using chamber or stress as the constructor.
    pub fn new(_scene: fn(u64) -> World, _seed: u64) -> Self {
        todo!("E2.3")
    }

    /// Read the current world for rendering and status.
    pub fn world(&self) -> &World {
        todo!("E2.3")
    }

    /// Allow painting between ticks, even while paused.
    pub fn world_mut(&mut self) -> &mut World {
        todo!("E2.3")
    }

    /// Report whether automatic ticking is suspended.
    pub fn paused(&self) -> bool {
        todo!("E2.3")
    }

    /// Apply immediately. Step pauses and runs one tick here.
    pub fn control(&mut self, _action: Control) {
        todo!("E2.3")
    }

    /// Run scheduled ticks for elapsed seconds, ignoring paused time.
    /// Counts exclude manual steps already applied by control.
    pub fn advance(&mut self, _seconds: f64) -> Ticks {
        todo!("E2.3")
    }
}
