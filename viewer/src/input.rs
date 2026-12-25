//! Turns window and controller input into one `Input` per tick. The window
//! supplies raw held and newly pressed bits each frame, including taps that are
//! already up. Controllers supply events. No macroquad or gilrs here.
use crate::frame::Viewport;
use game::{CELL, Character, Input};
use sim::World;

/// A key or button of the viewer: stay low, or stop that. It shares the way of
/// the game's bits, so taps, focus and pausing treat it alike, and never
/// reaches the game.
pub const STAY_LOW: u16 = 1 << 15;

#[derive(Default)]
pub struct Controls {
    /// Bits down at the last frame.
    pub held: u16,
    /// Presses that no tick has delivered yet.
    pub pending: u16,
    /// Aim from a controller, or `None` to aim at the pointer.
    pub stick: Option<(i16, i16)>,
    /// Crouching without a held key.
    low: bool,
    /// A controller switched it last, not a key.
    pad_low: bool,
    /// The same for a press that no tick has seen yet. It may never count.
    pad_asks: bool,
}

impl Controls {
    /// Call once per frame, even when no tick runs. Presses wait for the next
    /// tick. Losing focus releases everything, also staying low, and a key that
    /// still reads as held afterwards needs a fresh press.
    pub fn frame(&mut self, held: u16, pressed: u16, focused: bool) {
        if !focused {
            self.held = 0;
            self.pending = 0;
            self.low = false;
            return;
        }
        self.held = held & (self.held | pressed);
        self.pending |= pressed;
    }

    /// Note who asked to stay low. Call with the new presses of a frame.
    pub fn stay_low_from(&mut self, keys: u16, pads: u16) {
        if (keys | pads) & STAY_LOW != 0 {
            self.pad_asks = pads & STAY_LOW != 0;
        }
    }

    /// A controller is gone. If one asked to stay low, stop it, also when no
    /// tick has seen the press yet.
    pub fn stand(&mut self) {
        let asked = self.pad_low && self.low;
        if asked || self.pad_asks {
            self.pending &= !STAY_LOW;
        }
        self.low &= !asked;
    }

    /// Down is held for the player.
    pub fn staying_low(&self) -> bool {
        self.low
    }

    /// Input for one tick. `player` must be the state after the previous tick.
    /// The game compares ticks to find new presses, so a bit pressed again
    /// while the previous tick still had it is up for this tick and down in
    /// the next one.
    ///
    /// `aim` leads from the cell holding the player centre to the cell under
    /// the pointer. Outside the image the same grid continues. A stick gives a
    /// direction from the shoulder, so that level stays level.
    ///
    /// Staying low ends with a jump, in liquid and with death.
    pub fn tick(
        &mut self,
        viewport: Viewport,
        pointer: (f32, f32),
        world: &World,
        player: &Character,
    ) -> Input {
        let again = self.pending & player.input.held;
        let mut held = (self.held | self.pending) & !again & !STAY_LOW;
        if self.pending & STAY_LOW != 0 {
            self.low ^= true;
            self.pad_low = self.pad_asks;
        }
        self.low &= self.pending & !again & Input::JUMP == 0
            && !player.movement.submerged
            && player.health != 0;
        if self.low {
            held |= Input::DOWN;
        }
        self.pending = again;

        if let Some((x, y)) = self.stick {
            let aim = (x, y - player.shoulder_rows() as i16);
            return Input { held, aim };
        }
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

/// Named after the Xbox layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    LeftBumper,
    RightBumper,
    LeftTrigger,
    RightTrigger,
    Up,
    Down,
    Left,
    Right,
    Start,
    Back,
    /// The left stick pressed in.
    LeftStick,
}

impl PadButton {
    fn bit(self) -> u16 {
        match self {
            Self::Left => Input::LEFT,
            Self::Right => Input::RIGHT,
            Self::Down => Input::DOWN,
            Self::A | Self::LeftTrigger => Input::JUMP,
            Self::RightTrigger | Self::X => Input::ATTACK,
            Self::RightBumper => Input::SECOND,
            Self::B => Input::KICK,
            Self::Y => Input::SWAP,
            Self::Up => Input::TORCH,
            Self::LeftStick => STAY_LOW,
            // The left bumper is kept for the dodge of Epic 5.
            Self::LeftBumper | Self::Start | Self::Back => 0,
        }
    }
}

/// Sticks report -1 to 1 with right and up positive.
#[derive(Clone, Copy, Debug)]
pub enum PadAxis {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

#[derive(Clone, Copy, Debug)]
pub enum PadEvent {
    Button(PadButton, bool),
    Axis(PadAxis, f32),
    Unplugged,
}

/// How far the left stick must go to count as a key, and how far back it lets
/// go. The gap stops a stick held near the edge from chattering.
const RUN_ZONE: (f32, f32) = (0.4, 0.3);
/// Further for crouching and sinking, so that running slightly downwards does
/// neither.
const SINK_ZONE: (f32, f32) = (0.6, 0.5);
/// The right stick is at rest within this radius.
const AIM_ZONE: f32 = 0.35;
/// The left stick aims up beyond this radius, if it is steep.
const STEER_ZONE: f32 = 0.5;
/// Length of a stick aim in cells. Only its direction matters.
const AIM_LENGTH: f32 = 100.0;

/// Where a stick points in screen coordinates and how far it is pushed.
type Push = ((i16, i16), f32);

fn direction(x: f32, y: f32) -> (i16, i16) {
    let part = |v: f32| (v / x.hypot(y) * AIM_LENGTH).round() as i16;
    (part(x), part(-y))
}

#[derive(Clone, Copy, Default)]
struct Pad {
    /// One bit per `PadButton`, since two buttons may share an action.
    down: u16,
    axes: [f32; 4],
    /// Left stick as key bits.
    moving: u16,
    /// Has switched staying low.
    stays: bool,
}

impl Pad {
    fn held(&self) -> u16 {
        use PadButton::*;
        [
            A,
            B,
            X,
            Y,
            RightBumper,
            LeftTrigger,
            RightTrigger,
            Up,
            Down,
            Left,
            Right,
            LeftStick,
        ]
        .into_iter()
        .filter(|&b| self.down & (1 << b as u16) != 0)
        .fold(self.moving, |bits, b| bits | b.bit())
    }

    fn axis(&mut self, axis: PadAxis, value: f32) {
        self.axes[axis as usize] = if value.is_finite() { value } else { 0.0 };
        let [x, y, ..] = self.axes;
        let mut moving = 0;
        for (value, (on, off), bit) in [
            (-x, RUN_ZONE, Input::LEFT),
            (x, RUN_ZONE, Input::RIGHT),
            (-y, SINK_ZONE, Input::DOWN),
        ] {
            if value > if self.moving & bit != 0 { off } else { on } {
                moving |= bit;
            }
        }
        self.moving = moving;
    }

    /// The right stick.
    fn aim(&self) -> Option<Push> {
        let [_, _, x, y] = self.axes;
        let length = x.hypot(y);
        (length > AIM_ZONE).then(|| (direction(x, y), length))
    }

    /// The left stick, only while it is pushed steeply up. Down crouches and
    /// must not aim at the floor.
    fn aim_up(&self) -> Option<Push> {
        let [x, y, ..] = self.axes;
        let length = x.hypot(y);
        (length > STEER_ZONE && y > x.abs()).then(|| (direction(x, y), length))
    }
}

/// Everything the controllers did since the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadFrame {
    pub held: u16,
    pub pressed: u16,
    pub pause: bool,
    pub restart: bool,
    /// The right stick, or else a left stick pushed steeply up.
    pub aim: Option<(i16, i16)>,
    /// A controller that has switched staying low is gone. See
    /// [`Controls::stand`].
    pub stand: bool,
}

/// All plugged-in controllers acting as one, so any of them can play.
#[derive(Default)]
pub struct Pads {
    pads: Vec<(usize, Pad)>,
    pressed: u16,
    pause: bool,
    restart: bool,
    stand: bool,
}

impl Pads {
    pub fn event(&mut self, id: usize, event: PadEvent) {
        let i = match self.pads.iter().position(|p| p.0 == id) {
            Some(i) => i,
            None => {
                self.pads.push((id, Pad::default()));
                self.pads.len() - 1
            }
        };
        let pad = &mut self.pads[i].1;
        match event {
            PadEvent::Button(button, true) => {
                pad.down |= 1 << button as u16;
                self.pressed |= button.bit();
                pad.stays |= button == PadButton::LeftStick;
                self.pause |= button == PadButton::Start;
                self.restart |= button == PadButton::Back;
            }
            PadEvent::Button(button, false) => pad.down &= !(1 << button as u16),
            PadEvent::Axis(axis, value) => {
                let before = pad.moving;
                pad.axis(axis, value);
                self.pressed |= pad.moving & !before;
            }
            PadEvent::Unplugged => {
                self.stand |= self.pads.swap_remove(i).1.stays;
            }
        }
    }

    /// Take the presses since the last call. Held buttons and sticks remain.
    pub fn frame(&mut self) -> PadFrame {
        let furthest = |stick: fn(&Pad) -> Option<Push>| {
            let aims = self.pads.iter().filter_map(|p| stick(&p.1));
            aims.max_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
        };
        PadFrame {
            held: self.pads.iter().fold(0, |bits, p| bits | p.1.held()),
            pressed: std::mem::take(&mut self.pressed),
            pause: std::mem::take(&mut self.pause),
            restart: std::mem::take(&mut self.restart),
            stand: std::mem::take(&mut self.stand),
            aim: furthest(Pad::aim).or_else(|| furthest(Pad::aim_up)),
        }
    }
}

/// Lets the device used last decide the aim.
#[derive(Default)]
pub struct Aimer {
    pad: bool,
    /// Where the pointer was when it last counted as moved.
    pointer: Option<(f32, f32)>,
    /// The way the player last ran.
    ran_right: Option<bool>,
}

/// Window pixels. Less is noise and does not take the aim from the stick.
const POINTER_MOVE: f32 = 2.0;

impl Aimer {
    /// Aim for this frame, or `None` to use the pointer. `keys` are new
    /// keyboard and mouse presses, `held` is everything held on any device.
    pub fn aim(
        &mut self,
        pad: &PadFrame,
        keys: u16,
        held: u16,
        pointer: (f32, f32),
        facing_right: bool,
    ) -> Option<(i16, i16)> {
        match held & (Input::LEFT | Input::RIGHT) {
            Input::LEFT => self.ran_right = Some(false),
            Input::RIGHT => self.ran_right = Some(true),
            _ => {}
        }
        let from = *self.pointer.get_or_insert(pointer);
        let moved = (pointer.0 - from.0).hypot(pointer.1 - from.1) > POINTER_MOVE;
        if moved {
            self.pointer = Some(pointer);
        }
        if pad.pressed != 0 {
            self.pad = true;
        } else if moved || keys != 0 {
            self.pad = false;
        } else if pad.aim.is_some() {
            self.pad = true;
        }
        let ahead = if self.ran_right.unwrap_or(facing_right) {
            AIM_LENGTH as i16
        } else {
            -AIM_LENGTH as i16
        };
        self.pad.then(|| pad.aim.unwrap_or((ahead, 0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{CELL, Game, HEIGHT, WIDTH};

    const FIRE: u16 = Input::ATTACK;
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

    use PadAxis::*;
    use PadButton::*;
    use PadEvent::{Axis, Button, Unplugged};

    fn after(events: &[PadEvent]) -> PadFrame {
        let mut pads = Pads::default();
        events.iter().for_each(|&e| pads.event(0, e));
        pads.frame()
    }

    #[test]
    fn every_pad_button_has_its_action() {
        for (button, bit) in [
            (A, Input::JUMP),
            (LeftTrigger, Input::JUMP),
            (RightTrigger, FIRE),
            (X, FIRE),
            (RightBumper, Input::SECOND),
            (LeftBumper, 0),
            (B, Input::KICK),
            (Y, Input::SWAP),
            (Up, Input::TORCH),
            (LeftStick, STAY_LOW),
            (Left, Input::LEFT),
            (Right, RIGHT),
            (Down, Input::DOWN),
            (Start, 0),
            (Back, 0),
        ] {
            let mut pads = Pads::default();
            pads.event(0, Button(button, true));
            let expected = PadFrame {
                held: bit,
                pressed: bit,
                pause: button == Start,
                restart: button == Back,
                ..PadFrame::default()
            };
            assert_eq!(pads.frame(), expected);
            let held = PadFrame {
                held: bit,
                ..PadFrame::default()
            };
            assert_eq!(pads.frame(), held, "one press");
            pads.event(0, Button(button, false));
            assert_eq!(pads.frame(), PadFrame::default());
            // Down and up between two frames is still a press.
            pads.event(0, Button(button, true));
            pads.event(0, Button(button, false));
            assert_eq!(
                pads.frame(),
                PadFrame {
                    held: 0,
                    ..expected
                }
            );
        }
    }

    #[test]
    fn two_buttons_with_one_action_release_separately() {
        let mut pads = Pads::default();
        for button in [A, LeftTrigger] {
            pads.event(0, Button(button, true));
        }
        pads.event(0, Button(A, false));
        assert_eq!(pads.frame().held, Input::JUMP);
        pads.event(0, Button(LeftTrigger, false));
        assert_eq!(pads.frame().held, 0);
    }

    #[test]
    fn sticks_have_dead_zones_and_mirror() {
        let left = |x, y| after(&[Axis(LeftX, x), Axis(LeftY, y)]).held;
        for (x, y) in [
            (0.0, 0.0),
            (0.39, 0.0),
            (-0.39, -0.59),
            (0.0, 1.0),
            (f32::NAN, 0.0),
        ] {
            assert_eq!(left(x, y), 0, "{x} {y}");
        }
        assert_eq!(left(0.5, 0.0), RIGHT);
        assert_eq!(left(-0.5, 0.0), Input::LEFT);
        assert_eq!(left(0.7, -0.7), RIGHT | Input::DOWN);
        let right = |x, y| after(&[Axis(RightX, x), Axis(RightY, y)]).aim;
        assert_eq!(right(0.2, 0.2), None);
        assert_eq!(right(0.5, 0.0), Some((100, 0)));
        assert_eq!(right(0.0, 1.0), Some((0, -100)), "up is negative on screen");
        assert_eq!(right(1.0, -1.0), Some((71, 71)));
        for i in 0..200 {
            let angle = i as f32 * 0.0314;
            let (x, y) = (angle.cos(), angle.sin());
            let mirror = right(-x, y).unwrap();
            assert_eq!(right(x, y), Some((-mirror.0, mirror.1)));
        }
    }

    #[test]
    fn a_stick_near_the_edge_does_not_chatter() {
        let mut pads = Pads::default();
        let mut presses = 0;
        for i in 0..20 {
            pads.event(0, Axis(LeftX, if i % 2 == 0 { 0.42 } else { 0.35 }));
            let frame = pads.frame();
            assert_eq!(frame.held, RIGHT);
            presses += u32::from(frame.pressed != 0);
        }
        assert_eq!(presses, 1);
        pads.event(0, Axis(LeftX, 0.2));
        assert_eq!(pads.frame().held, 0);
    }

    #[test]
    fn unplugging_releases_only_that_pad_and_plugging_in_again_works() {
        let mut rig = Rig::new();
        let mut pads = Pads::default();
        pads.event(3, Button(RightTrigger, true));
        pads.event(3, Axis(LeftX, 1.0));
        pads.event(3, Axis(RightX, -1.0));
        pads.event(1, Button(A, true));
        let mut tick = |pads: &mut Pads| {
            let frame = pads.frame();
            rig.controls.frame(frame.held, frame.pressed, true);
            (rig.tick().0, frame.aim)
        };
        assert_eq!(
            tick(&mut pads),
            (FIRE | RIGHT | Input::JUMP, Some((-100, 0)))
        );
        pads.event(3, Unplugged);
        assert_eq!(tick(&mut pads), (Input::JUMP, None));
        pads.event(1, Unplugged);
        assert_eq!(tick(&mut pads), (0, None));
        pads.event(3, Button(X, true));
        assert_eq!(tick(&mut pads), (FIRE, None));
        // An unplug event for a pad that never did anything.
        pads.event(9, Unplugged);
        assert_eq!(tick(&mut pads), (FIRE, None));
    }

    #[test]
    fn the_device_used_last_aims() {
        let mut aimer = Aimer::default();
        let rest = PadFrame::default();
        let up = PadFrame {
            aim: Some((0, -100)),
            ..rest
        };
        let shot = PadFrame {
            pressed: FIRE,
            ..rest
        };
        let mouse = (50.0, 50.0);
        let mut aim =
            |pad: &PadFrame, keys, held, pointer| aimer.aim(pad, keys, held, pointer, true);
        assert_eq!(aim(&rest, 0, 0, mouse), None, "the mouse aims at first");
        assert_eq!(aim(&up, 0, 0, mouse), up.aim);
        assert_eq!(aim(&up, 0, 0, (51.0, 50.0)), up.aim, "a trembling mouse");
        assert_eq!(aim(&rest, 0, 0, mouse), Some((100, 0)), "ahead at first");
        assert_eq!(aim(&rest, 0, Input::LEFT, mouse), Some((-100, 0)));
        assert_eq!(aim(&rest, 0, 0, mouse), Some((-100, 0)), "the last way run");
        assert_eq!(aim(&rest, 0, Input::LEFT | RIGHT, mouse), Some((-100, 0)));
        assert_eq!(aim(&rest, 0, 0, (90.0, 50.0)), None, "the mouse moved");
        assert_eq!(aim(&rest, 0, 0, (90.0, 50.0)), None);
        assert_eq!(aim(&shot, 0, 0, (90.0, 50.0)), Some((-100, 0)));
        assert_eq!(aim(&rest, FIRE, 0, (90.0, 50.0)), None, "a key or click");
    }

    #[test]
    fn focus_loss_keeps_the_stick_aim_but_no_buttons() {
        let mut rig = Rig::new();
        rig.controls.stick = Some((-100, 0));
        rig.controls.frame(RIGHT, RIGHT, true);
        rig.controls.frame(RIGHT, RIGHT, false);
        assert_eq!(rig.tick(), (0, 0));
        // Level from the shoulder, four rows above the centre.
        assert_eq!(rig.game.characters()[0].input.aim, (-100, -4));
        assert_eq!(rig.game.characters()[0].aim(), (-100, 0));
    }

    const DOWN: u16 = Input::DOWN;
    const JUMP: u16 = Input::JUMP;

    #[test]
    fn staying_low_holds_down_until_the_next_press_or_a_jump() {
        let mut rig = Rig::new();
        for _ in 0..5 {
            rig.tick();
        }
        // One frame gives several ticks and several frames one tick.
        rig.controls.frame(STAY_LOW, STAY_LOW, true);
        assert_eq!(rig.tick(), (DOWN, DOWN));
        assert_eq!(rig.tick(), (DOWN, 0));
        rig.controls.frame(RIGHT, RIGHT, true);
        rig.controls.frame(RIGHT, 0, true);
        assert_eq!(rig.tick(), (RIGHT | DOWN, RIGHT));
        assert!(rig.controls.staying_low());
        assert!(rig.game.characters()[0].movement.low);
        // A tap that is already up again.
        rig.controls.frame(0, STAY_LOW, true);
        assert_eq!(rig.tick(), (0, 0));
        // Down held besides stays held.
        rig.controls.frame(DOWN, DOWN | STAY_LOW, true);
        rig.tick();
        rig.controls.frame(DOWN, STAY_LOW, true);
        assert_eq!(rig.tick(), (DOWN, 0));
        assert!(!rig.controls.staying_low());

        rig.controls.frame(0, STAY_LOW, true);
        assert_eq!(rig.tick(), (DOWN, 0));
        rig.controls.frame(JUMP, JUMP, true);
        assert_eq!(rig.tick(), (JUMP, JUMP));
        rig.controls.frame(0, 0, true);
        assert_eq!(rig.tick(), (0, 0), "not again after the jump");
        // Both at once: the jump wins.
        rig.controls.frame(0, JUMP | STAY_LOW, true);
        assert_eq!(rig.tick(), (JUMP, JUMP));
        assert!(!rig.controls.staying_low());
    }

    #[test]
    fn liquid_death_and_lost_focus_end_staying_low() {
        let game = Game::arena(42);
        let view = Viewport::fit(game.world(), 320.0, 180.0);
        for end in ["liquid", "death", "focus", "stand"] {
            let mut player = game.characters()[0];
            let mut controls = Controls::default();
            controls.frame(0, STAY_LOW, true);
            controls.stay_low_from(0, STAY_LOW);
            let held = |controls: &mut Controls, player: &Character| {
                let input = controls.tick(view, (0.0, 0.0), game.world(), player);
                input.held
            };
            assert_eq!(held(&mut controls, &player), DOWN);
            match end {
                "liquid" => player.movement.submerged = true,
                "death" => player.health = 0,
                "focus" => controls.frame(0, 0, false),
                _ => controls.stand(),
            }
            assert_eq!(held(&mut controls, &player), 0, "{end}");
            // It does not come back, and a press there does nothing.
            if ["liquid", "death"].contains(&end) {
                controls.frame(0, STAY_LOW, true);
                assert_eq!(held(&mut controls, &player), 0, "{end}");
            }
            assert_eq!(held(&mut controls, &game.characters()[0]), 0, "{end}");
        }
    }

    #[test]
    fn only_a_controller_that_stayed_low_ends_it_when_unplugged() {
        for (button, stand) in [(LeftStick, true), (Y, false)] {
            let mut pads = Pads::default();
            pads.event(0, Button(button, true));
            pads.event(0, Button(button, false));
            assert!(!pads.frame().stand);
            pads.event(0, Unplugged);
            assert_eq!(pads.frame().stand, stand);
            assert_eq!(pads.frame(), PadFrame::default());
        }
    }

    /// Pressed and unplugged before any tick ran, as on a fast display.
    #[test]
    fn an_unplugged_controller_takes_a_waiting_stay_low_along() {
        let game = Game::arena(42);
        let view = Viewport::fit(game.world(), 320.0, 180.0);
        let mut player = game.characters()[0];
        let (mut pads, mut controls) = (Pads::default(), Controls::default());
        let mut frame = |event| {
            pads.event(0, event);
            let pad = pads.frame();
            controls.stay_low_from(0, pad.pressed);
            controls.frame(pad.held, pad.pressed, true);
            if pad.stand {
                controls.stand();
            }
        };
        frame(PadEvent::Button(PadButton::LeftStick, true));
        frame(PadEvent::Unplugged);
        for _ in 0..3 {
            player.input = controls.tick(view, (0.0, 0.0), game.world(), &player);
            assert_eq!(player.input.held, 0);
        }
    }

    /// Going on after a pause drops the presses of the pause. One of a
    /// controller must not make it the owner of what a key began.
    #[test]
    fn a_dropped_press_does_not_change_who_stays_low() {
        let game = Game::arena(42);
        let view = Viewport::fit(game.world(), 320.0, 180.0);
        let player = &game.characters()[0];
        for (first, second, stays) in [(false, true, true), (true, false, false)] {
            let mut controls = Controls::default();
            let press = |controls: &mut Controls, pad: bool| {
                let bits = |on| if on { STAY_LOW } else { 0 };
                controls.frame(0, STAY_LOW, true);
                controls.stay_low_from(bits(!pad), bits(pad));
            };
            press(&mut controls, first);
            controls.tick(view, (0.0, 0.0), game.world(), player);
            press(&mut controls, second);
            controls.pending = 0;
            controls.stand();
            assert_eq!(controls.staying_low(), stays);
        }
    }

    #[test]
    fn the_left_stick_aims_up_but_never_down() {
        let sticks = |x, y, right: (f32, f32)| {
            after(&[
                Axis(LeftX, x),
                Axis(LeftY, y),
                Axis(RightX, right.0),
                Axis(RightY, right.1),
            ])
        };
        let rest = (0.0, 0.0);
        let f = sticks(0.0, 1.0, rest);
        assert_eq!((f.held, f.aim), (0, Some((0, -100))));
        assert_eq!(sticks(0.3, 0.9, rest).aim, Some((32, -95)));
        assert_eq!(sticks(0.0, 0.4, rest).aim, None, "not far enough");
        assert_eq!(sticks(0.8, 0.6, rest).aim, None, "not steep enough");
        let f = sticks(0.0, -1.0, rest);
        assert_eq!((f.held, f.aim), (DOWN, None));
        let f = sticks(0.7, -0.7, rest);
        assert_eq!((f.held, f.aim), (RIGHT | DOWN, None));
        assert_eq!(sticks(0.9, -0.4, rest).held, RIGHT, "a run, not a crouch");
        // The right stick goes first, also when it is pushed less.
        assert_eq!(sticks(0.0, 1.0, (-0.5, 0.0)).aim, Some((-100, 0)));
    }

    #[test]
    fn a_level_stick_shoots_level_from_both_poses() {
        for low in [false, true] {
            for side in [100, -100] {
                let mut rig = Rig::new();
                rig.controls.stick = Some((side, 0));
                let down = if low { DOWN } else { 0 };
                rig.controls.frame(down, down, true);
                for _ in 0..10 {
                    rig.tick();
                }
                rig.controls.frame(down | FIRE, FIRE, true);
                rig.tick();
                let bolt = rig.game.bolts()[0].unwrap();
                assert_eq!(rig.game.characters()[0].movement.low, low);
                assert_eq!(bolt.velocity.1, 0, "low {low}");
            }
        }
    }

    #[test]
    fn the_second_button_stays_held_and_never_swaps() {
        let mut rig = Rig::new();
        let second = Input::SECOND;
        rig.controls.frame(second, second, true);
        assert_eq!(rig.tick(), (second, second));
        for _ in 0..40 {
            rig.controls.frame(second, 0, true);
            assert_eq!(rig.tick(), (second, 0));
            assert_eq!(rig.game.characters()[0].hand, game::Hand::Gun);
        }
    }
}
