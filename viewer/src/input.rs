//! #29 placeholder. The window supplies raw held and newly pressed bits
//! each frame, including taps that are already up. No macroquad here.
use crate::frame::Viewport;
use game::{Character, Input};
use sim::World;

#[derive(Default)]
pub struct Controls {
    pub held: u16,
    pub pending: u16,
}

impl Controls {
    /// No-op until #29. Accumulate presses until a tick, clear on focus loss.
    pub fn frame(&mut self, _held: u16, _pressed: u16, _focused: bool) {}
    /// Empty until #29. Consume pending presses once and project the screen
    /// pointer through the current viewport relative to the player centre.
    pub fn tick(
        &mut self,
        _viewport: Viewport,
        _pointer: (f32, f32),
        _world: &World,
        _player: &Character,
    ) -> Input {
        Input::default()
    }
}
