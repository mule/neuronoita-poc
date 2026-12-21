//! Turns window input into one `Input` per tick. The window supplies raw held
//! and newly pressed bits each frame, including taps that are already up.
//! No macroquad here.
use crate::frame::Viewport;
use game::{CELL, Character, Input};
use sim::World;

#[derive(Default)]
pub struct Controls {
    /// Bits down at the last frame.
    pub held: u16,
    /// Presses that no tick has delivered yet.
    pub pending: u16,
}

impl Controls {
    /// Call once per frame, even when no tick runs. Presses wait for the next
    /// tick. Losing focus releases everything, and a key that still reads as
    /// held afterwards needs a fresh press.
    pub fn frame(&mut self, held: u16, pressed: u16, focused: bool) {
        if !focused {
            *self = Self::default();
            return;
        }
        self.held = held & (self.held | pressed);
        self.pending |= pressed;
    }

    /// Input for one tick. `player` must be the state after the previous tick.
    /// The game compares ticks to find new presses, so a bit pressed again
    /// while the previous tick still had it is up for this tick and down in
    /// the next one.
    ///
    /// `aim` leads from the cell holding the player centre to the cell under
    /// the pointer. Outside the image the same grid continues.
    pub fn tick(
        &mut self,
        viewport: Viewport,
        pointer: (f32, f32),
        world: &World,
        player: &Character,
    ) -> Input {
        let again = self.pending & player.input.held;
        let held = (self.held | self.pending) & !again;
        self.pending = again;

        // A minimised window has no image to point at.
        let aim = if viewport.width > 0.0 && viewport.height > 0.0 {
            let offset = |point: f32, start: f32, extent: f32, count: u32, centre: i32| {
                let offset = f64::from(point) - f64::from(start);
                let cell = (offset * f64::from(count) / f64::from(extent)).floor();
                (cell - f64::from(centre.div_euclid(CELL))) as i16
            };
            let (x, y) = player.centre();
            (
                offset(pointer.0, viewport.x, viewport.width, world.width(), x),
                offset(pointer.1, viewport.y, viewport.height, world.height(), y),
            )
        } else {
            player.input.aim
        };
        Input { held, aim }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{CELL, Game, HEIGHT, WIDTH};

    const FIRE: u16 = Input::FIRE;
    const RIGHT: u16 = Input::RIGHT;

    /// Runs ticks through the real game, which decides what a new press is.
    struct Rig {
        game: Game,
        controls: Controls,
    }

    impl Rig {
        fn new() -> Self {
            Self {
                game: Game::arena(42),
                controls: Controls::default(),
            }
        }

        /// The bits held and the bits the game saw as new presses.
        fn tick(&mut self) -> (u16, u16) {
            let world = self.game.world();
            let view = Viewport::fit(world, 320.0, 180.0);
            let player = &self.game.characters()[0];
            let input = self.controls.tick(view, (0.0, 0.0), world, player);
            self.game.step(input);
            (input.held, self.game.characters()[0].pressed)
        }
    }

    #[test]
    fn a_tap_between_ticks_reaches_exactly_one_tick() {
        let mut rig = Rig::new();
        rig.controls.frame(FIRE, FIRE, true);
        rig.controls.frame(0, 0, true);
        rig.controls.frame(0, 0, true);
        assert_eq!(rig.tick(), (FIRE, FIRE));
        assert_eq!(rig.tick(), (0, 0));
        // Down and up within a single frame.
        rig.controls.frame(0, FIRE | RIGHT, true);
        assert_eq!(rig.tick(), (FIRE | RIGHT, FIRE | RIGHT));
        assert_eq!(rig.tick(), (0, 0));
    }

    #[test]
    fn several_ticks_in_one_frame_give_one_new_press() {
        let mut rig = Rig::new();
        rig.controls.frame(RIGHT, RIGHT, true);
        assert_eq!(rig.tick(), (RIGHT, RIGHT));
        assert_eq!(rig.tick(), (RIGHT, 0));
        rig.controls.frame(RIGHT, 0, true);
        assert_eq!(rig.tick(), (RIGHT, 0));
        rig.controls.frame(0, 0, true);
        assert_eq!(rig.tick(), (0, 0));
    }

    #[test]
    fn pressing_again_between_ticks_is_a_second_press() {
        let mut rig = Rig::new();
        rig.controls.frame(FIRE | RIGHT, FIRE | RIGHT, true);
        rig.tick();
        // Fire goes up and down again before the next tick.
        rig.controls.frame(FIRE | RIGHT, FIRE, true);
        assert_eq!(rig.tick(), (RIGHT, 0));
        assert_eq!(rig.tick(), (FIRE | RIGHT, FIRE));
        assert_eq!(rig.tick(), (FIRE | RIGHT, 0));
        // The same when the second press is already up.
        rig.controls.frame(0, FIRE, true);
        assert_eq!(rig.tick(), (0, 0));
        assert_eq!(rig.tick(), (FIRE, FIRE));
        assert_eq!(rig.tick(), (0, 0));
    }

    #[test]
    fn losing_focus_releases_everything_until_a_fresh_press() {
        let mut rig = Rig::new();
        rig.controls.frame(RIGHT, RIGHT | FIRE, true);
        rig.controls.frame(RIGHT, FIRE, false);
        assert_eq!(rig.tick(), (0, 0));
        // The window may still report a key that was let go elsewhere.
        rig.controls.frame(RIGHT, 0, true);
        assert_eq!(rig.tick(), (0, 0));
        rig.controls.frame(RIGHT, RIGHT, true);
        assert_eq!(rig.tick(), (RIGHT, RIGHT));
    }

    fn aim(view: Viewport, pointer: (f32, f32), world: &World, player: &Character) -> (i16, i16) {
        Controls::default().tick(view, pointer, world, player).aim
    }

    #[test]
    fn aim_reaches_the_cell_under_the_pointer_with_bars_and_resizing() {
        let game = Game::arena(42);
        let world = game.world();
        let mut player = game.characters()[0];
        for (width, height, header) in [
            (320.0, 180.0, 0.0),
            (1080.0, 636.0, 36.0),
            (900.0, 1000.0, 36.0),
            (1701.0, 333.0, 0.0),
            (200.0, 90.0, 0.0),
        ] {
            let mut view = Viewport::fit(world, width, height - header);
            view.y += header;
            let scale = view.width / 320.0;
            for position in [player.spawn, (100 * CELL + 77, 60 * CELL + 255)] {
                player.position = position;
                let centre = player.centre();
                for (x, y) in [(0, 0), (319, 179), (160, 90), (24, 148), (25, 149)] {
                    let pointer = (
                        view.x + (x as f32 + 0.5) * scale,
                        view.y + (y as f32 + 0.5) * scale,
                    );
                    assert_eq!(view.cell(world, pointer.0, pointer.1), Some((x, y)));
                    let aim = aim(view, pointer, world, &player);
                    let target = (
                        (centre.0 + i32::from(aim.0) * CELL) / CELL,
                        (centre.1 + i32::from(aim.1) * CELL) / CELL,
                    );
                    assert_eq!(target, (x as i32, y as i32));
                }
            }
        }
    }

    #[test]
    fn aim_keeps_its_direction_outside_the_image() {
        let game = Game::arena(42);
        let world = game.world();
        let mut player = game.characters()[0];
        player.position = ((160 - WIDTH / 2) * CELL, (90 - HEIGHT / 2) * CELL);
        // Three pixels per cell, with bars of 60 above and below.
        let view = Viewport::fit(world, 960.0, 660.0);
        for (pointer, expected) in [
            ((480.0, 0.0), (0, -110)),
            ((480.0, 659.0), (0, 109)),
            ((-0.5, 330.0), (-161, 0)),
            ((-30.0, -30.0), (-170, -120)),
            ((1260.0, 630.0), (260, 100)),
            ((1e30, -1e30), (i16::MAX, i16::MIN)),
        ] {
            assert_eq!(aim(view, pointer, world, &player), expected, "{pointer:?}");
        }
    }

    #[test]
    fn aim_holds_while_the_window_has_no_size() {
        let game = Game::arena(42);
        let mut player = game.characters()[0];
        player.input.aim = (-7, 9);
        let view = Viewport::fit(game.world(), 0.0, 0.0);
        assert_eq!(aim(view, (5.0, 5.0), game.world(), &player), (-7, 9));
    }
}
