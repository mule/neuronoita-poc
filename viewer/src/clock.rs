//! E2.3 (#15) implements fixed 60 Hz scheduling.
//! See the [timing contract](https://github.com/mule/neuronoita-poc/blob/main/docs/epic-2.md#ticks-and-frames).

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
    fraction: f64,
}

impl Clock {
    /// Accumulate one frame in seconds and return its capped tick budget.
    /// Treat a frame within 0.5 ms of 1/60 second as exactly one tick.
    pub fn advance(&mut self, seconds: f64) -> Ticks {
        const STEP: f64 = 1.0 / 60.0;
        const TOLERANCE: f64 = 0.0005;

        // Snap only the incoming frame. Two shorter frames can also sum to
        // nearly a tick, but must keep their actual elapsed time.
        if (STEP - TOLERANCE..=STEP + TOLERANCE).contains(&seconds) {
            return Ticks {
                run: 1,
                discarded: 0,
            };
        }

        // Bound the frame before taking its fraction so overflow cannot
        // leave NaN in the clock.
        let frame = (seconds.max(0.0) * 60.0).min(u64::MAX as f64);
        let mut ticks = self.fraction + frame;
        // Remove floating-point noise at whole ticks (e.g. 12 frames at 144 Hz).
        if (ticks - ticks.round()).abs() < 1e-12 {
            ticks = ticks.round();
        }
        self.fraction = ticks.fract();
        let whole = ticks as u64;
        Ticks {
            run: whole.min(4) as u8,
            discarded: whole.saturating_sub(4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonpositive_and_nan_frames_leave_the_fraction_alone() {
        for seconds in [-1.0 / 120.0, 0.0, f64::NAN] {
            let mut clock = Clock::default();
            assert_eq!(clock.advance(1.0 / 120.0).run, 0);
            assert_eq!(clock.advance(seconds).run, 0);
            assert_eq!(clock.advance(1.0 / 120.0).run, 1);
        }
    }

    #[test]
    fn clock_recovers_after_infinite_or_huge_frames() {
        for seconds in [f64::INFINITY, f64::MAX] {
            let mut clock = Clock::default();
            assert_eq!(clock.advance(seconds).run, 4);
            // Use an unsnapped frame so the clock must read its stored fraction.
            assert_eq!(clock.advance(1.0 / 30.0).run, 2);
        }
    }

    #[test]
    fn snapped_frame_preserves_the_fraction() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(1.0 / 120.0).run, 0);
        assert_eq!(clock.advance(1.0 / 60.0 + 0.0003).run, 1);
        assert_eq!(clock.advance(1.0 / 120.0).run, 1);
    }

    #[test]
    fn refresh_rates_keep_sixty_ticks_each_second() {
        for fps in [30, 60, 75, 120, 144, 165, 240] {
            let mut clock = Clock::default();
            for second in 1..=600 {
                let mut total = 0;
                for _ in 0..fps {
                    let ticks = clock.advance(1.0 / f64::from(fps));
                    assert_eq!(ticks.discarded, 0);
                    total += u32::from(ticks.run);
                }
                assert_eq!(total, 60, "{fps} FPS at second {second}");
            }
        }
    }

    #[test]
    fn tolerance_applies_to_individual_frames_only() {
        let mut clock = Clock::default();
        let step = 1.0 / 60.0;
        for offset in [-0.0005, -0.0002, 0.0003, 0.0005] {
            for _ in 0..100 {
                assert_eq!(clock.advance(step + offset).run, 1);
            }
        }
        assert_eq!(clock.advance(step - 0.00051).run, 0);
        assert_eq!(clock.advance(step + 0.00051).run, 2);

        // At 121 Hz two frames are just under one tick.
        assert_eq!(clock.advance(1.0 / 121.0).run, 0);
        assert_eq!(clock.advance(1.0 / 121.0).run, 0);
        assert_eq!(clock.advance(1.0 / 121.0).run, 1);
    }

    #[test]
    fn stall_drops_only_whole_excess_ticks() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(1.0 / 120.0).run, 0);
        assert_eq!(
            clock.advance(2.0),
            Ticks {
                run: 4,
                discarded: 116
            }
        );
        assert_eq!(
            clock.advance(0.0),
            Ticks {
                run: 0,
                discarded: 0
            }
        );
        assert_eq!(clock.advance(1.0 / 120.0).run, 1);
    }
}
