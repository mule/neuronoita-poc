//! #30 stubs. The viewer and replay example own file I/O.
use crate::Input;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Arena,
    Chamber,
    Stress,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    pub scene: Scene,
    pub seed: u64,
    /// Nonzero tick count and repeated input in chronological order.
    pub runs: Vec<(u64, Input)>,
}
impl Recording {
    /// No-op until #30. Called outside Game::step to append one tick.
    pub fn push(&mut self, _input: Input) {}
    /// No-op until #30. Produce versioned run-length text.
    pub fn encode(&self) -> String {
        String::new()
    }
    /// Always fails until #30. Reject malformed or unsupported recordings.
    pub fn decode(_text: &str) -> Result<Self, &'static str> {
        Err("recording unavailable")
    }
}
