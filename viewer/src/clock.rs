//! E2.3 (#15) implements fixed 60 Hz scheduling.

/// Whole ticks for one frame, excluding any retained fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticks {
    /// Steps to execute (0 through 4).
    pub run: u8,
    /// Excess whole ticks dropped in this frame.
    pub discarded: u64,
}

/// Fractional time carried between running frames. Default starts empty.
#[derive(Default)]
pub struct Clock {
    _private: (),
}

impl Clock {
    /// Accumulate one frame in seconds and return its capped tick budget.
    pub fn advance(&mut self, _seconds: f64) -> Ticks {
        todo!("E2.3")
    }
}
