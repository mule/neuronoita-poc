//! Scene lifecycle and tick scheduling.
use crate::clock::{Clock, Ticks};
use game::{Game, Input};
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
    game: Game,
    build: Box<dyn Fn(u64) -> Game>,
    paused: bool,
    clock: Clock,
}

impl Session {
    /// Start running at tick zero using chamber or stress as the constructor.
    pub fn new(scene: fn(u64) -> World, seed: u64) -> Self {
        Self::of(move |seed| Game::without_player(scene(seed)), seed)
    }

    pub fn arena(seed: u64) -> Self {
        Self::of(Game::arena, seed)
    }

    /// The dark level.
    pub fn hall(seed: u64) -> Self {
        Self::of(Game::hall, seed)
    }

    /// Any scene. `build` makes it from a seed.
    pub fn of(build: impl Fn(u64) -> Game + 'static, seed: u64) -> Self {
        Self {
            game: build(seed),
            build: Box::new(build),
            paused: false,
            clock: Clock::default(),
        }
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn step(&mut self, input: Input) {
        self.game.step(input);
    }

    /// Read the current world for rendering and status.
    pub fn world(&self) -> &World {
        self.game.world()
    }

    /// Allow painting between ticks, even while paused.
    pub fn world_mut(&mut self) -> &mut World {
        self.game.world_mut()
    }

    /// Report whether automatic ticking is suspended.
    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Apply immediately. Step pauses and runs one tick here.
    pub fn control(&mut self, action: Control) {
        match action {
            Control::TogglePause => self.paused = !self.paused,
            Control::Step => {
                self.paused = true;
                self.step(Input::default());
            }
            Control::Reset | Control::NextSeed => {
                let mut seed = self.world().seed();
                if action == Control::NextSeed {
                    seed = seed.wrapping_add(1);
                }
                self.game = (self.build)(seed);
                self.clock = Clock::default();
            }
        }
    }

    /// Run scheduled ticks for elapsed seconds, ignoring paused time.
    /// Counts exclude manual steps already applied by control.
    pub fn advance(&mut self, seconds: f64) -> Ticks {
        let ticks = self.schedule(seconds, false);
        for _ in 0..ticks.run {
            self.step(Input::default());
        }
        ticks
    }

    /// Reserve ticks for the window to supply fresh input to each step.
    pub fn schedule(&mut self, seconds: f64, single: bool) -> Ticks {
        if single {
            self.paused = true;
        }
        if self.paused {
            Ticks {
                run: single.into(),
                discarded: 0,
            }
        } else {
            self.clock.advance(seconds)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{digest, scene};

    #[test]
    fn paused_frames_cannot_contribute_a_fraction_on_resume() {
        let mut session = Session::new(scene::chamber, 42);
        session.control(Control::TogglePause);
        session.advance(2.0 + 1.0 / 120.0);
        session.control(Control::TogglePause);
        assert_eq!(session.advance(1.0 / 120.0).run, 0);
    }

    #[test]
    fn step_preserves_the_running_fraction() {
        let mut session = Session::new(scene::chamber, 42);
        session.advance(1.0 / 120.0);
        session.control(Control::Step);
        session.control(Control::TogglePause);
        assert_eq!(session.advance(1.0 / 120.0).run, 1);
        assert_eq!(session.world().tick(), 2);
    }

    #[test]
    fn next_seed_clears_the_running_fraction() {
        let mut session = Session::new(scene::chamber, 42);
        session.advance(1.0 / 120.0);
        session.control(Control::NextSeed);
        assert_eq!(session.advance(1.0 / 120.0).run, 0);
    }

    #[test]
    fn running_strokes_replay_at_the_same_ticks_across_frame_rates() {
        fn replay(fps: u32) -> u64 {
            let mut session = Session::new(scene::chamber, 42);
            for (tick, material) in [(2, sim::Material::Alloy), (4, sim::Material::Regolith)] {
                for _ in 0..fps / 30 {
                    session.advance(1.0 / f64::from(fps));
                }
                assert_eq!(session.world().tick(), tick);
                let before = digest(session.world());
                for x in 80..85 {
                    session
                        .world_mut()
                        .set(x, 20, sim::Cell::new(material))
                        .unwrap();
                }
                assert_ne!(digest(session.world()), before);
            }
            session.advance(1.0 / 60.0);
            assert_eq!(session.world().tick(), 5);
            digest(session.world())
        }

        assert_eq!(replay(30), replay(120));
    }

    #[test]
    fn pause_ignores_elapsed_time_and_step_is_immediate() {
        let mut session = Session::new(scene::chamber, 42);
        assert!(!session.paused());
        session.advance(1.0 / 120.0);
        session.control(Control::TogglePause);
        assert_eq!(
            session.advance(2.0),
            Ticks {
                run: 0,
                discarded: 0
            }
        );
        assert_eq!(session.world().tick(), 0);
        session.control(Control::TogglePause);
        assert_eq!(session.advance(1.0 / 120.0).run, 1);
        for tick in [2, 3] {
            session.control(Control::Step);
            assert!(session.paused());
            assert_eq!(session.world().tick(), tick);
            assert_eq!(
                session.advance(2.0),
                Ticks {
                    run: 0,
                    discarded: 0
                }
            );
        }
        session.control(Control::TogglePause);
        assert_eq!(session.advance(0.0).run, 0);
        assert_eq!(session.world().tick(), 3);
    }

    #[test]
    fn rebuilds_restore_tick_zero_and_preserve_pause() {
        for paused in [false, true] {
            let mut session = Session::new(scene::chamber, u64::MAX);
            let initial = digest(session.world());
            session.advance(1.5 / 60.0);
            if paused {
                session.control(Control::TogglePause);
            }
            session.control(Control::Reset);
            assert_eq!(session.paused(), paused);
            assert_eq!(digest(session.world()), initial);
            if !paused {
                assert_eq!(session.advance(0.5 / 60.0).run, 0);
            }
            session.control(Control::NextSeed);
            assert_eq!(session.paused(), paused);
            assert_eq!(digest(session.world()), digest(&scene::chamber(0)));
        }
    }

    #[test]
    fn next_seed_rebuilds_the_selected_scene_after_paused_edits() {
        let mut session = Session::new(scene::stress, 42);
        session.control(Control::TogglePause);
        let cell = sim::Cell::new(sim::Material::Steam);
        session.world_mut().set(0, 0, cell).unwrap();
        assert_eq!(session.world().get(0, 0), Some(cell));
        session.control(Control::NextSeed);
        assert_eq!(digest(session.world()), digest(&scene::stress(43)));
    }

    /// R brings back the guards, the lamps, the dust and the door.
    #[test]
    fn a_restart_builds_the_dark_level_anew() {
        let mut session = Session::hall(42);
        let fresh = session.game().digest();
        for _ in 0..30 {
            session.step(Input {
                held: Input::ATTACK | Input::RIGHT,
                aim: (30, 0),
            });
        }
        let cell = sim::Cell::new(sim::Material::Steam);
        session.world_mut().set(20, 90, cell).unwrap();
        assert_ne!(session.game().digest(), fresh);
        session.control(Control::Reset);
        assert_eq!(session.game().digest(), fresh);
        session.control(Control::NextSeed);
        assert_eq!(session.game().digest(), Game::hall(43).digest());
    }

    #[test]
    fn chamber_matches_headless_replay() {
        for fps in [30, 144] {
            let mut session = Session::new(scene::chamber, 42);
            for _ in 0..10 * fps {
                session.advance(1.0 / f64::from(fps));
            }
            assert_eq!(session.world().tick(), 600);
            assert_eq!(digest(session.world()), 0xe21a9531ecc60cbd);
        }
    }
}
