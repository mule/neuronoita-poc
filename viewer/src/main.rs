#![deny(unsafe_code)]

mod cli;
// Macroquad hands out the graphics context only through an unsafe function.
#[allow(unsafe_code)]
mod gpu;

use cli::{Options, Tape};
use game::{
    Character, Game, Hand, Input, items,
    record::{Recording, Scene},
    sight::{Know, Mode, Sight},
};
use gpu::{Agreement, Contrast, Figures, Gpu, Look, Quality, SLOTS, Slot, agree};
use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::miniquad::{EventHandler, KeyMods};
use macroquad::prelude::*;
use sim::{Material, scene};
use std::time::{Duration, Instant};
use viewer::atlas::{self, Atlas};
use viewer::brush::paint;
use viewer::effects::Dot;
use viewer::frame::{Viewport, rgba};
use viewer::hud::{self, Hints};
use viewer::input::{Aimer, Controls, PadAxis, PadButton, PadEvent, PadFrame, Pads, STAY_LOW};
use viewer::runner::{self, Runner};
use viewer::session::{Control, Session};
use viewer::sprite::{Effects, LOW_HEALTH, battery_empty, hurt, weapon_colour};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!(
            "viewer [--scene arena|hall|chamber|stress] [--seed N] [--record FILE | --replay FILE] [--frames N] [--sight aim|round|off] [--plain]\nThe arena starts by itself. --scene hall is the dark level.\nA/D run, Space/W jump or hold for jet, S crouch or sink, X stay low, C torch, M contrast, K sight (towards the aim, all around, off), V guards' view, L light as the guards see it.\nMouse aim, left button attack, right button or E scatter shot, Q or wheel swap sword and gun, F kick. T outfit.\nController: left stick or D-pad run and crouch, right stick aim, A or LT jump and jet, RT or X attack, RB scatter shot, Y swap, B kick, D-pad up torch, press left stick to stay low, Start pause, Back reset.\nP pause, . step, R reset, N next seed, Esc quit. B paint, 0-6 material, wheel radius, left drag.\n--plain draws flat colours instead of materials and light. The chamber and stress scenes always do."
        );
        return;
    }
    let Some(mut options) = Options::parse(args.iter().map(|arg| arg.to_str().unwrap_or_default()))
    else {
        eprintln!(
            "Usage: viewer [--scene arena|hall|chamber|stress] [--seed <u64>] [--record FILE | --replay FILE] [--frames <positive integer>] [--sight aim|round|off] [--plain]"
        );
        std::process::exit(2);
    };
    let tape = Tape::open(&mut options).unwrap_or_else(|err| {
        eprintln!("{err}");
        std::process::exit(2);
    });
    let config = Conf {
        window_title: match options.scene {
            Scene::Hall => "NeuroNoita: dark level".into(),
            _ => "NeuroNoita".into(),
        },
        window_width: 1080,
        window_height: 636,
        window_resizable: true,
        platform: Platform {
            swap_interval: Some(1),
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            ..Default::default()
        },
        ..Default::default()
    };
    macroquad::Window::from_config(config, run(options, tape));
}

#[derive(Default)]
struct Focus {
    away: bool,
    lost: bool,
    unknown: bool,
    taps: Vec<KeyCode>,
    /// Wheel movement that is not yet a whole notch.
    wheel: std::cell::Cell<f32>,
}
impl EventHandler for Focus {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    // Some injected Windows keys supply a character but no scan code.
    // Only fall back for unknown keys so layout-independent bindings win.
    fn key_down_event(&mut self, key: KeyCode, _: KeyMods, repeat: bool) {
        self.unknown = key == KeyCode::Unknown && !repeat;
    }
    fn char_event(&mut self, ch: char, _: KeyMods, repeat: bool) {
        if !std::mem::take(&mut self.unknown) || repeat {
            return;
        }
        self.taps.push(match ch.to_ascii_lowercase() {
            'a' => KeyCode::A,
            'd' => KeyCode::D,
            'w' => KeyCode::W,
            's' => KeyCode::S,
            ' ' => KeyCode::Space,
            'b' => KeyCode::B,
            'p' => KeyCode::P,
            '.' => KeyCode::Period,
            'q' => KeyCode::Q,
            't' => KeyCode::T,
            'r' => KeyCode::R,
            'n' => KeyCode::N,
            'e' => KeyCode::E,
            'f' => KeyCode::F,
            'x' => KeyCode::X,
            'c' => KeyCode::C,
            'm' => KeyCode::M,
            'k' => KeyCode::K,
            'v' => KeyCode::V,
            'l' => KeyCode::L,
            _ => return,
        });
    }
    fn mouse_wheel_event(&mut self, _: f32, y: f32) {
        *self.wheel.get_mut() += y;
    }
    fn window_minimized_event(&mut self) {
        self.away = true;
        self.lost = true;
    }
    fn window_restored_event(&mut self) {
        self.away = false;
    }
}
impl Focus {
    fn active(&mut self) -> bool {
        !std::mem::take(&mut self.lost) && !self.away
    }

    /// Has the wheel turned by a notch, either way? Several in one frame are one
    /// turn. While it does not count, nothing adds up.
    fn turned(&self, units: f32, counts: bool) -> bool {
        let turned = self.wheel.get().abs() >= units;
        if turned || !counts {
            self.wheel.set(0.0);
        }
        turned && counts
    }
}

fn keys(down: impl Fn(KeyCode) -> bool, mouse: impl Fn(MouseButton) -> bool) -> u16 {
    use KeyCode::*;
    let mut bits = 0;
    for (key, bit) in [
        (A, Input::LEFT),
        (D, Input::RIGHT),
        (W, Input::JUMP),
        (Space, Input::JUMP),
        (S, Input::DOWN),
        (E, Input::SECOND),
        (F, Input::KICK),
        (Q, Input::SWAP),
        (T, Input::NEXT_OUTFIT),
        (C, Input::TORCH),
        (X, STAY_LOW),
    ] {
        if down(key) {
            bits |= bit;
        }
    }
    if mouse(MouseButton::Left) {
        bits |= Input::ATTACK;
    }
    if mouse(MouseButton::Right) {
        bits |= Input::SECOND;
    }
    bits
}

/// Reads the controllers of this PC. Without support for them, for example
/// without udev on Linux, the game plays with keys and mouse as before.
struct Gamepads {
    gilrs: Option<gilrs::Gilrs>,
    pads: Pads,
}

impl Gamepads {
    fn new() -> Self {
        let gilrs = gilrs::GilrsBuilder::new()
            .with_default_filters(false)
            .set_axis_to_btn(0.3, 0.2)
            .build();
        Self {
            gilrs: gilrs
                .inspect_err(|e| eprintln!("No controller support: {e}"))
                .ok(),
            pads: Pads::default(),
        }
    }

    fn frame(&mut self) -> PadFrame {
        use gilrs::ev::filter::{Filter, axis_dpad_to_button};
        if let Some(gilrs) = &mut self.gilrs {
            // Some Linux drivers report the D-pad as an axis.
            while let Some(event) = gilrs.next_event().filter_ev(&axis_dpad_to_button, gilrs) {
                if let Some(e) = pad_event(event.event) {
                    self.pads.event(event.id.into(), e);
                }
            }
        }
        self.pads.frame()
    }
}

fn pad_event(event: gilrs::EventType) -> Option<PadEvent> {
    use gilrs::{Axis, Button, EventType::*};
    let button = |button| {
        Some(match button {
            Button::South => PadButton::A,
            Button::East => PadButton::B,
            Button::West => PadButton::X,
            Button::North => PadButton::Y,
            Button::LeftTrigger => PadButton::LeftBumper,
            Button::RightTrigger => PadButton::RightBumper,
            Button::LeftTrigger2 => PadButton::LeftTrigger,
            Button::RightTrigger2 => PadButton::RightTrigger,
            Button::DPadUp => PadButton::Up,
            Button::DPadDown => PadButton::Down,
            Button::DPadLeft => PadButton::Left,
            Button::DPadRight => PadButton::Right,
            Button::Start => PadButton::Start,
            Button::Select => PadButton::Back,
            Button::LeftThumb => PadButton::LeftStick,
            _ => return None,
        })
    };
    Some(match event {
        ButtonPressed(b, _) => PadEvent::Button(button(b)?, true),
        ButtonReleased(b, _) => PadEvent::Button(button(b)?, false),
        AxisChanged(axis, value, _) => {
            let axis = match axis {
                Axis::LeftStickX => PadAxis::LeftX,
                Axis::LeftStickY => PadAxis::LeftY,
                Axis::RightStickX => PadAxis::RightX,
                Axis::RightStickY => PadAxis::RightY,
                _ => return None,
            };
            PadEvent::Axis(axis, value)
        }
        Disconnected => PadEvent::Unplugged,
        _ => return None,
    })
}

struct Frame {
    view: Viewport,
    pointer: (f32, f32),
    /// Keyboard and mouse. The controllers are in `pad`.
    held: u16,
    pressed: u16,
    pad: PadFrame,
    focused: bool,
}

struct Play {
    controls: Controls,
    aimer: Aimer,
    tape: Tape,
    painting: bool,
    benchmark: bool,
    /// Input for each tick of an arena benchmark, repeated from its start.
    route: Vec<Input>,
    effects: Effects,
    particles: viewer::effects::Effects,
    /// The baked figures. None in the plain look.
    runner: Option<Runner>,
    cycle_stress: bool,
    /// Of the picture, for the header.
    contrast: Contrast,
    /// What the player sees, and what of it lasts. Only the full look uses it.
    sight: Sight,
    hints: Hints,
    /// Ticks since the last picture, and the time each look took.
    ticks: u64,
    looks: [Vec<Duration>; 2],
    /// V: the views of guards in view. L: the light that the rules see.
    views: bool,
    light: bool,
    /// The next picture is of another game.
    restarted: bool,
    /// Why the picture is not the usual one, for the header.
    note: &'static str,
}

impl Default for Play {
    fn default() -> Self {
        Self {
            controls: Default::default(),
            aimer: Default::default(),
            tape: Default::default(),
            painting: false,
            benchmark: false,
            route: vec![],
            effects: Default::default(),
            particles: Default::default(),
            runner: None,
            cycle_stress: false,
            contrast: Default::default(),
            sight: Sight::new(Mode::Off),
            hints: Default::default(),
            ticks: 0,
            looks: Default::default(),
            views: false,
            light: false,
            restarted: false,
            note: "",
        }
    }
}

/// The fixed recording with every attack, one input per tick.
fn attack_route() -> Vec<Input> {
    let text = include_str!("../../game/tests/fixtures/attacks.rec");
    let recording = Recording::decode(text).expect("valid fixture");
    let run = |(n, input)| std::iter::repeat_n(input, n as usize);
    recording.runs.into_iter().flat_map(run).collect()
}

const ATTACKS: u16 = Input::ATTACK | Input::SECOND | Input::KICK;

impl Play {
    /// Bring what the player sees up to date.
    fn look(&mut self, game: &Game) {
        self.ticks += 1;
        if self.runner.is_none() || self.sight.mode() == Mode::Off {
            return;
        }
        let start = Instant::now();
        self.sight.look(game);
        let seen = start.elapsed();
        self.hints.after(&self.sight, game);
        self.looks[0].push(seen);
        self.looks[1].push(start.elapsed() - seen);
    }

    /// What K does.
    fn next_sight(&mut self, session: &Session) {
        match self.sight.mode() {
            Mode::Aimed => self.sight.set(Mode::Round),
            Mode::Round => self.sight.set(Mode::Off),
            Mode::Off => {
                self.sight.set(Mode::Aimed);
                self.hints.resume();
            }
        }
        self.look_again(session);
    }

    /// Something other than a tick changed what the player sees.
    fn look_again(&mut self, session: &Session) {
        if !self.hides() {
            return;
        }
        // The same tick again, so what was heard and seen does not get older, and
        // nobody stays in view a little longer.
        self.sight.set(self.sight.mode());
        self.sight.look(session.game());
        self.hints.again(&self.sight, session.game());
        if session.paused() {
            // No ticks follow in which the view could open and close.
            self.ticks += 60;
        }
    }

    /// Does the picture hide what the player does not see? Not while painting,
    /// because paint may go anywhere.
    fn hides(&self) -> bool {
        self.runner.is_some() && self.sight.mode() != Mode::Off && !self.painting
    }

    fn mouse_attacks(&mut self, brush: &mut Brush, toggle: bool) -> bool {
        if toggle {
            self.painting = !self.painting;
            self.ticks += 1;
            brush.stop();
            self.controls.pending &= !ATTACKS;
            self.controls.held &= !ATTACKS;
        }
        !self.painting && !toggle
    }

    fn update(
        &mut self,
        session: &mut Session,
        seconds: f64,
        pressed: impl Fn(KeyCode) -> bool,
        mut frame: Frame,
    ) -> u64 {
        if self.painting {
            frame.pad.held &= !ATTACKS;
            frame.pad.pressed &= !ATTACKS;
        }
        let elapsed = if session.paused() { 0.0 } else { seconds };
        let live = !self.tape.replaying() && !self.benchmark;
        let reset = live && (pressed(KeyCode::R) || pressed(KeyCode::N));
        if reset {
            self.tape.stop(session.game(), "reset");
            self.effects = Effects::default();
            self.particles = Default::default();
            if let Some(runner) = &mut self.runner {
                runner.restart();
            }
            self.sight = Sight::new(self.sight.mode());
            self.hints = Hints::default();
            self.restarted = true;
            session.control(if pressed(KeyCode::N) {
                Control::NextSeed
            } else {
                Control::Reset
            });
            self.look(session.game());
        }
        let held = frame.held | frame.pad.held;
        self.controls.frame(
            held,
            frame.pressed | frame.pad.pressed,
            frame.focused && !reset,
        );
        self.controls
            .stay_low_from(frame.pressed, frame.pad.pressed);
        if frame.pad.stand {
            self.controls.stand();
        }
        if let (true, Some(player)) = (frame.focused, session.game().characters().first()) {
            self.controls.stick = self.aimer.aim(
                &frame.pad,
                frame.pressed,
                held,
                frame.pointer,
                player.facing_right,
            );
        }
        if pressed(KeyCode::P) {
            session.control(Control::TogglePause);
            if !session.paused() {
                self.controls.pending = 0;
            }
        }
        let ticks = session.schedule(elapsed, pressed(KeyCode::Period));
        for _ in 0..ticks.run {
            if self.tape.finished() {
                break;
            }
            let mut input = Input::default();
            if let Some(player) = session.game().characters().first() {
                input = self
                    .controls
                    .tick(frame.view, frame.pointer, session.world(), player);
                if self.benchmark {
                    input = self.route[session.world().tick() as usize % self.route.len()];
                }
            }
            self.effects.before(session.game());
            self.particles.before(session.game());
            session.step(self.tape.input(input));
            self.effects.after(session.game());
            if let Some(runner) = &mut self.runner {
                runner.tick(session.game());
            }
            let runner = self.runner.as_ref();
            self.particles
                .after(session.game(), |i, c| runner?.jet(i, c));
            self.tape.after_tick(session.game());
            if self.cycle_stress && session.world().tick() == 120 {
                *session.world_mut() = scene::stress(session.world().seed());
            }
            self.look(session.game());
        }
        ticks.discarded
    }
}
#[derive(Default)]
struct Timings {
    cpu: Vec<Duration>,
    intervals: Vec<Duration>,
    /// Preparing the new look and handing it over, part of `cpu`.
    drawing: Vec<Duration>,
    /// What the player sees and remembers, also part of `cpu`.
    looks: [Vec<Duration>; 2],
    /// Graphics card time of pictures, of stills and of both in one frame, in
    /// milliseconds.
    card: [Vec<f64>; 3],
    discarded: u64,
}

// Time the same seed and tick twice outside the frame loop. The core
// exposes no inner timer, so this paired difference includes timing noise.
fn estimate_overhead(build: fn(u64) -> Game, seed: u64, frames: usize, route: &[Input]) {
    let mut game = build(seed);
    let mut baseline = build(seed);
    let (mut steps, mut over) = (Vec::new(), Vec::new());
    for i in 0..frames {
        let input = route[i % route.len()];
        let start = Instant::now();
        game.step(input);
        let full = start.elapsed();
        let start = Instant::now();
        baseline.world_mut().step();
        let world = start.elapsed();
        if frames <= 120 || i >= 120 {
            steps.push(full);
            over.push(full.saturating_sub(world));
        }
    }
    std::hint::black_box((&game, &baseline));
    for (name, mut samples) in [
        ("Game step with its world", steps),
        ("Game minus world", over),
    ] {
        samples.sort_unstable();
        let p95 = samples[(95 * samples.len()).div_ceil(100) - 1];
        println!("{name} p95 (estimate): {:.3} ms", p95.as_secs_f64() * 1000.);
    }
}

impl Timings {
    fn report(mut self, frames: usize) {
        let n = self.cpu.len();
        let slow = self
            .intervals
            .iter()
            .filter(|&&t| t > Duration::from_millis(25))
            .count();
        let p95 = |samples: &mut [Duration]| {
            samples.sort_unstable();
            samples[(95 * samples.len()).div_ceil(100) - 1].as_secs_f64() * 1000.0
        };
        println!("Frames: {frames} ({n} measured)");
        if self.drawing.is_empty() {
            println!("Ticks + RGBA p95: {:.3} ms", p95(&mut self.cpu));
        } else {
            println!("Ticks + drawing p95: {:.3} ms", p95(&mut self.cpu));
            println!("Drawing p95: {:.3} ms", p95(&mut self.drawing));
        }
        for (name, looks) in ["Player sight", "Its memory and marks"]
            .into_iter()
            .zip(&mut self.looks)
        {
            if !looks.is_empty() {
                println!("{name} p95: {:.3} ms", p95(looks));
            }
        }
        let names = ["Graphics card", "Scene without characters", "Both"];
        for (name, mut ms) in names.into_iter().zip(self.card) {
            if !ms.is_empty() {
                ms.sort_unstable_by(f64::total_cmp);
                let at = |percent: usize| ms[(percent * ms.len()).div_ceil(100) - 1];
                println!("{name} median {:.3} ms, p95 {:.3} ms", at(50), at(95));
            }
        }
        println!("Frame interval p95: {:.3} ms", p95(&mut self.intervals));
        println!(
            "Frames >25 ms: {slow}/{n} ({:.3}%)",
            100.0 * slow as f64 / n as f64
        );
        println!("Discarded ticks: {}", self.discarded);
    }
}

const HEADER: f32 = 36.0;
const MATERIALS: [([KeyCode; 2], Material, &str); 7] = [
    ([KeyCode::Key0, KeyCode::Kp0], Material::Empty, "Empty"),
    ([KeyCode::Key1, KeyCode::Kp1], Material::Alloy, "Hull Alloy"),
    (
        [KeyCode::Key2, KeyCode::Kp2],
        Material::Regolith,
        "Regolith",
    ),
    ([KeyCode::Key3, KeyCode::Kp3], Material::Coolant, "Coolant"),
    ([KeyCode::Key4, KeyCode::Kp4], Material::Plasma, "Plasma"),
    ([KeyCode::Key5, KeyCode::Kp5], Material::Acid, "Nano-Acid"),
    ([KeyCode::Key6, KeyCode::Kp6], Material::Steam, "Steam"),
];

struct Brush {
    material: Material,
    radius: u8,
    remainder: f32,
    down: bool,
    last: Option<(u32, u32)>,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            material: Material::Regolith,
            radius: 3,
            remainder: 0.0,
            down: false,
            last: None,
        }
    }
}

impl Brush {
    fn stop(&mut self) {
        self.down = false;
        self.last = None;
    }

    fn scroll(&mut self, delta: f32, units: f32) {
        self.remainder += delta;
        let steps = (self.remainder / units).trunc();
        self.remainder %= units;
        self.radius = (f32::from(self.radius) + steps).clamp(0.0, 12.0) as u8;
    }
}

// Miniquad reports raw wheel units on Windows and individual clicks on X11.
// Native Wayland sends continuous axis distances (typically 10 per notch).
fn wheel_units() -> f32 {
    if cfg!(windows) {
        120.0
    } else if cfg!(target_os = "linux") && std::env::var_os("DISPLAY").is_none() {
        10.0
    } else {
        1.0
    }
}

// Replay every event in order. Frame polling alone loses quick clicks,
// intermediate trips onto a bar and all but the last wheel delta.
struct Painter<'a> {
    brush: &'a mut Brush,
    session: &'a mut Session,
    tape: &'a mut Tape,
    enabled: bool,
    view: Viewport,
    dpi: f32,
    units: f32,
    clip: Option<Vec2>,
}

impl Painter<'_> {
    fn sample(&mut self, x: f32, y: f32) {
        let b = &mut self.brush;
        let cell = if self.enabled && b.down {
            self.view.cell(self.session.world(), x, y)
        } else {
            None
        };
        if let Some(to) = cell {
            self.tape.stop(self.session.game(), "paint");
            paint(
                self.session.world_mut(),
                b.last.unwrap_or(to),
                to,
                b.material,
                b.radius,
            );
        }
        b.last = cell;
        // ClipCursor is queued. A press and an outside release can race
        // ahead of it. Finish at the clipped pixel, even if Windows never
        // sent button-up, and wait for a fresh press before painting again.
        if let Some(size) = self.clip
            && (x <= 0.0 || y <= 0.0 || x >= size.x - 1.0 || y >= size.y - 1.0)
        {
            b.stop();
        }
    }
}

impl EventHandler for Painter<'_> {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn key_down_event(&mut self, key: KeyCode, _: KeyMods, repeat: bool) {
        if self.enabled
            && !repeat
            && let Some(&(_, material, _)) = MATERIALS.iter().find(|m| m.0.contains(&key))
        {
            self.brush.material = material;
        }
    }
    // A numpad or injected digit may arrive only as a character. Selection
    // is idempotent when the same press also produced a scan code.
    fn char_event(&mut self, ch: char, _: KeyMods, repeat: bool) {
        if self.enabled
            && !repeat
            && let '0'..='6' = ch
        {
            let material = MATERIALS[ch as usize - '0' as usize].1;
            if self.brush.material != material {
                self.brush.material = material;
            }
        }
    }

    fn mouse_wheel_event(&mut self, _: f32, y: f32) {
        if self.enabled {
            self.brush.scroll(y, self.units);
        }
    }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.sample(x / self.dpi, y / self.dpi);
    }
    fn mouse_button_down_event(&mut self, button: MouseButton, x: f32, y: f32) {
        if self.enabled && button == MouseButton::Left {
            self.brush.down = true;
            self.brush.last = None;
            self.mouse_motion_event(x, y);
        }
    }
    fn window_minimized_event(&mut self) {
        // Windows also reports deactivation (including Alt+Tab) here.
        self.brush.stop();
    }
    fn mouse_button_up_event(&mut self, button: MouseButton, _: f32, _: f32) {
        if button == MouseButton::Left {
            self.brush.stop();
        }
    }
}

/// Health, jet, weapon in hand and outfit, with warnings in red.
fn equipment(p: &Character) -> Vec<(String, Color)> {
    let warn = |on, text: String, note| {
        if on {
            (text + note, Color::from_rgba(255, 90, 110, 255))
        } else {
            (text, WHITE)
        }
    };
    let outfit = items::OUTFITS.get(usize::from(p.loadout.outfit));
    let weapon = match p.hand {
        Hand::Gun => items::GUNS
            .get(usize::from(p.loadout.ranged))
            .map_or("Unknown gun", |g| g.name),
        Hand::Sword => items::BLADES
            .get(usize::from(p.loadout.melee))
            .map_or("Unknown blade", |b| b.name),
    };
    let [r, g, b] = weapon_colour(p);
    let health = format!("   HP {}", p.health.div_ceil(60));
    let jet = format!(
        "   Jet {}/{}",
        p.energy / 2,
        outfit.map_or(0, |o| o.capacity / 2)
    );
    vec![
        if p.health == 0 {
            warn(true, health, " DEAD")
        } else {
            warn(p.health <= LOW_HEALTH, health, " LOW")
        },
        warn(p.health != 0 && battery_empty(p), jet, " EMPTY"),
        (format!("   {weapon}"), Color::from_rgba(r, g, b, 255)),
        (
            format!("   {}", outfit.map_or("Unknown outfit", |o| o.name)),
            WHITE,
        ),
    ]
}

/// `layers` cover the view, the first at the back.
fn draw(session: &Session, layers: &[&Texture2D], view: Viewport, brush: &Brush, play: &Play) {
    let world = session.world();
    clear_background(BLACK);
    for texture in layers {
        draw_texture_ex(
            texture,
            view.x,
            view.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(view.width, view.height)),
                ..Default::default()
            },
        );
    }
    if play.hides() {
        draw_hints(session.game(), play, view);
    }
    if !play.painting {
        draw_sneaking(session.game(), play, view);
    }
    let (mx, my) = mouse_position();
    if play.painting
        && let Some((x, y)) = view.cell(world, mx, my)
    {
        let scale = view.width / world.width() as f32;
        draw_circle_lines(
            view.x + (x as f32 + 0.5) * scale,
            view.y + (y as f32 + 0.5) * scale,
            (f32::from(brush.radius) + 0.5) * scale,
            1.0,
            WHITE,
        );
    }
    draw_rectangle(0.0, 0.0, screen_width(), HEADER, BLACK);
    let state = if play.tape.finished() {
        "Stopped"
    } else if session.paused() {
        "Paused"
    } else {
        "Running"
    };
    // Says how to start each.
    let level = match (session.game().door(), session.game().characters()) {
        (Some(_), _) => "Dark level (--scene hall)   ",
        (_, [_, ..]) => "Arena (--scene arena)   ",
        _ => "",
    };
    let mut parts = vec![(
        format!(
            "{level}{state}   Seed {}   Tick {}   {} FPS",
            world.seed(),
            world.tick(),
            get_fps()
        ),
        WHITE,
    )];
    if let Some(p) = session.game().characters().first() {
        parts.extend(equipment(p));
        let missing = play.runner.as_ref().map(|r| r.missing(p));
        for name in missing.unwrap_or_default() {
            parts.push((format!("   No picture: {name}"), ORANGE));
        }
    }
    if !session.game().guards().is_empty() && !play.painting {
        let (word, [r, g, b]) = hud::lit(session.game().visibility(0));
        parts.push((format!("   {word}"), Color::from_rgba(r, g, b, 255)));
    }
    let mut status = String::new();
    if play.controls.staying_low() {
        status += "   Low";
    }
    if session.game().characters().first().is_some_and(|p| p.torch) {
        status += "   Torch";
    }
    if play.contrast != Contrast::default() {
        status += &format!("   {:?} shadows", play.contrast);
    }
    if play.runner.is_some() {
        status += match play.sight.mode() {
            _ if play.painting => "",
            Mode::Aimed => "",
            Mode::Round => "   Sight: round",
            Mode::Off => "   Sight: off",
        };
    }
    for (on, name) in [(play.views, "   Guards' view"), (play.light, "   Light")] {
        status += if on { name } else { "" };
    }
    if play.painting {
        status += &format!(
            "   {}   Radius {}",
            MATERIALS[brush.material as usize].2, brush.radius
        );
    } else if !play.tape.replaying() && !play.benchmark {
        status += "   B paint";
    }
    status += "   ";
    status += &play.tape.status;
    status += play.note;
    parts.push((status, WHITE));
    // The whole line scales down together to fit the window.
    let widths: Vec<_> = parts
        .iter()
        .map(|(text, _)| measure_text(text, None, 24, 1.0).width)
        .collect();
    let scale = ((screen_width() - 24.0) / widths.iter().sum::<f32>()).clamp(0.0, 1.0);
    if scale > 0.0 {
        let mut x = 12.0;
        for ((text, color), width) in parts.iter().zip(widths) {
            draw_text_ex(
                text,
                x,
                25.0,
                TextParams {
                    font_size: 24,
                    font_scale: scale,
                    color: *color,
                    ..Default::default()
                },
            );
            x += width * scale;
        }
    }
}

const WARNING: Color = Color::new(1.0, 0.42, 0.12, 1.0);
const PALE: Color = Color::new(1.0, 0.97, 0.70, 1.0);

/// The views of guards who could notice the player unseen, and sounds. The
/// outlines are part of the picture.
fn draw_hints(game: &Game, play: &Play, view: Viewport) {
    let scale = view.width / game.world().width() as f32;
    let at = |(x, y): (f32, f32)| vec2(view.x + x * scale, view.y + y * scale);
    let fade = |c: Color, a: f32| Color::new(c.r, c.g, c.b, a);
    for (i, show) in play.hints.shows().iter().enumerate() {
        if play
            .sight
            .marks()
            .get(i)
            .is_none_or(|m| m.know != Know::Felt)
        {
            continue;
        }
        let Some(cone) = hud::cone(game, i) else {
            continue;
        };
        // Weaker with distance, so that the end is no wall of its own.
        let eye = at(cone.eye);
        let corner = |p: Vec2, strong: f32| {
            let weak = 1.0 - 0.75 * (p.distance(eye) / view.width * 1.6).min(1.0);
            let c = fade(WARNING, strong * weak * show.felt);
            macroquad::models::Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, c)
        };
        for (zone, strong) in [0.15, 0.06, 0.03].into_iter().enumerate() {
            let ends = cone.rays.iter().map(|ray| corner(at(ray[zone]), strong));
            let vertices: Vec<_> = std::iter::once(corner(eye, strong)).chain(ends).collect();
            let sides = 1..cone.rays.len() as u16;
            draw_mesh(&Mesh {
                vertices,
                indices: sides.flat_map(|i| [0, i, i + 1]).collect(),
                texture: None,
            });
        }
        for ray in [&cone.rays[0], &cone.rays[cone.rays.len() - 1]] {
            let (a, b) = (at(cone.eye), at(ray[1]));
            draw_line(a.x, a.y, b.x, b.y, 1.5, fade(WARNING, 0.35 * show.felt));
        }
    }
    for (sound, age) in play.hints.heard() {
        let p = at((sound.at.0 as f32 + 0.5, sound.at.1 as f32 + 0.5));
        let Some(mood) = sound.voice else {
            for (wide, strong) in hud::rings(*age) {
                let (wide, c) = (wide * scale, fade(PALE, strong));
                draw_ellipse_lines(p.x, p.y, wide, wide * 0.42, 0.0, 0.5 * scale, c);
            }
            continue;
        };
        let t = *age as f32 / hud::HEARD as f32;
        let (mark, c) = match mood {
            game::Mood::Alert => ("!", Color::new(1.0, 0.22, 0.25, 1.0 - t * t)),
            _ => ("?", Color::new(1.0, 0.68, 0.20, 1.0 - t * t)),
        };
        // Whole on the screen, also at its edge.
        let round = 4.0 * scale;
        let p = p.clamp(
            vec2(view.x + round, view.y + round),
            vec2(view.x + view.width - round, view.y + view.height - round),
        );
        draw_circle(p.x, p.y, round, Color::new(0.0, 0.0, 0.0, 0.6 * (1.0 - t)));
        draw_circle_lines(p.x, p.y, round, 0.4 * scale, c);
        let params = TextParams {
            font_size: 48,
            font_scale: 7.3 * scale / 48.0,
            color: c,
            ..Default::default()
        };
        draw_text_ex(mark, p.x - 1.4 * scale, p.y + 2.2 * scale, params);
    }
}

/// How lit the player is, how suspicious each guard is whom the player knows of,
/// and what the door waits for. For levels with guards.
fn draw_sneaking(game: &Game, play: &Play, view: Viewport) {
    let scale = view.width / game.world().width() as f32;
    let at = |x: f32, y: f32| vec2(view.x + x * scale, view.y + y * scale);
    let colour = |[r, g, b]: [u8; 3], a: f32| {
        Color::new(r as f32 / 255., g as f32 / 255., b as f32 / 255., a)
    };
    let head = |c: &Character, up: f32| {
        let (x, y) = c.position;
        let cell = |v: i32| v as f32 / game::CELL as f32;
        at(cell(x) + game::WIDTH as f32 / 2., (cell(y) - up).max(4.0))
    };
    // A bar around `p`, this many cells wide.
    let bar = |p: Vec2, wide: f32, part: f32, c: Color| {
        let (w, h) = (wide * scale, 1.2 * scale);
        let edge = 0.3 * scale;
        let back = Color::new(0.10, 0.11, 0.16, 0.9 * c.a);
        draw_rectangle(
            p.x - w / 2. - edge,
            p.y - edge,
            w + 2. * edge,
            h + 2. * edge,
            back,
        );
        draw_rectangle(p.x - w / 2., p.y, w * part.clamp(0.04, 1.), h, c);
    };
    let words = |text: &str, p: Vec2, size: f32, c: Color| {
        let params = TextParams {
            font_size: 48,
            font_scale: size * scale / 48.,
            color: c,
            ..Default::default()
        };
        let wide = measure_text(text, None, 48, params.font_scale).width;
        let left = (p.x - wide / 2.)
            .min(view.x + view.width - wide - 2. * scale)
            .max(view.x + 2. * scale);
        let edge = size * scale;
        let back = Color::new(0.01, 0.01, 0.03, 0.72);
        if text.len() > 3 {
            draw_rectangle(
                left - edge * 0.4,
                p.y - edge * 0.8,
                wide + edge * 0.8,
                edge * 1.1,
                back,
            );
        }
        draw_text_ex(text, left, p.y, params);
    };
    let guards = game.guards();
    let characters = game.characters();
    for guard in guards {
        let i = usize::from(guard.character);
        let show = if play.hides() {
            let known = play.sight.marks()[i].know != Know::Hidden;
            let show = play.hints.shows()[i];
            if known {
                show.shown.max(show.felt)
            } else {
                0.0
            }
        } else {
            1.0
        };
        let (mark, c) = hud::mood(guard);
        if show == 0.0 || characters[i].health == 0 || mark.is_empty() && guard.suspicion == 0 {
            continue;
        }
        let part = f32::from(guard.suspicion) / f32::from(game::guard::FULL);
        bar(head(&characters[i], 10.0), 14.0, part, colour(c, show));
        words(mark, head(&characters[i], 11.5), 9.0, colour(c, show));
    }
    if let (Some(player), false) = (
        characters.first().filter(|p| p.health != 0),
        guards.is_empty(),
    ) {
        let visible = game.visibility(0);
        let p = head(player, 8.5);
        bar(
            p,
            12.0,
            f32::from(visible) / 255.,
            colour(hud::lit(visible).1, 1.0),
        );
        for limit in [game::light::HIDDEN, game::light::LIT] {
            let x = p.x + (f32::from(limit) / 255. - 0.5) * 12.0 * scale;
            draw_rectangle(x, p.y - 0.5 * scale, 0.4 * scale, 2.2 * scale, WHITE);
        }
    }
    let (Some((door, state)), Some(player)) = (game.door(), characters.first()) else {
        return;
    };
    let middle = at(160.0, 80.0);
    if hud::out(game) {
        words(
            "You got out. R starts again.",
            middle,
            12.0,
            colour([255, 247, 178], 1.0),
        );
        return;
    }
    let eye = (door.eye.0 as f32 / 2., door.eye.1 as f32 / 2.);
    let cell = eye.1 as usize * game.world().width() as usize + eye.0 as usize;
    if play.hides() && play.hints.cells().get(4 * cell + 1).is_none_or(|v| *v == 0) {
        return;
    }
    // Red until a lamp shines on it, then it fills up.
    let c = match state.charge {
        0 => [255, 56, 64],
        game::scene::CHARGED => [102, 255, 128],
        _ => [255, 247, 178],
    };
    let p = at(eye.0, eye.1);
    draw_circle(p.x, p.y, 0.8 * scale, colour(c, 1.0));
    let part = f32::from(state.charge) / f32::from(game::scene::CHARGED);
    draw_arc(
        p.x,
        p.y,
        40,
        2.4 * scale,
        -90.,
        0.7 * scale,
        360. * part,
        colour(c, 1.0),
    );
    let near = (player.position.0 / game::CELL - door.eye.0 / 2).abs() < 24;
    if near && state.charge == 0 && player.health != 0 && player.position.1 / game::CELL > 110 {
        let text = if player.torch {
            "Only a lamp opens it. A torch does nothing."
        } else {
            "The door opens when lamp light falls on its eye."
        };
        words(
            text,
            at(eye.0, eye.1 - 26.0),
            6.0,
            colour([255, 247, 178], 1.0),
        );
    }
}

/// The pictures that are built into the program.
fn baked() -> Atlas {
    Atlas::new(|png| {
        let image = Image::from_file_with_format(png, Some(ImageFormat::Png));
        let image = image.expect("a valid PNG file");
        atlas::Image {
            width: image.width.into(),
            rgba: image.bytes,
        }
    })
}

/// A character without a guard to move it is a practice target.
fn is_dummy(game: &Game, i: usize) -> bool {
    i > 0 && game.guards().iter().all(|g| usize::from(g.character) != i)
}

/// Pictures until light stops changing, for the checks.
const SETTLE: usize = 8;

/// The new look, and the figures that stand in it.
struct Scenery {
    gpu: Gpu,
    figures: Figures,
}

impl Scenery {
    fn new(game: &Game, timed: bool) -> Self {
        let gpu = Gpu::new(game, timed).unwrap_or_else(|error| {
            eprintln!("{error}");
            std::process::exit(1);
        });
        Self {
            gpu,
            figures: Figures::new(runner::SCALE),
        }
    }

    /// Without `sight` everything is shown. With it, its number is the ticks
    /// since the last picture.
    fn draw(
        &mut self,
        game: &Game,
        runner: &Runner,
        dots: &[Dot],
        view: Viewport,
        sight: Option<(&Hints, u64)>,
    ) {
        let before = self.figures.slots;
        self.figures.clear();
        for (i, c) in game.characters().iter().enumerate().take(SLOTS) {
            let mut slot = Slot::whole(runner.corner(i, c), c.health != 0 && hurt(c));
            if let Some((hints, _)) = sight {
                let show = hints.shows()[i];
                slot = Slot {
                    shown: show.shown,
                    clear: show.clear,
                    ghost: show.ghost,
                    felt: show.felt,
                    ..slot
                };
                if !show.live {
                    // It fades, and is remembered, where and as it was drawn
                    // last. Nothing tells what it does now.
                    self.figures.slots[i] = Slot {
                        at: before[i].at,
                        hurt: before[i].hurt,
                        ..slot
                    };
                    continue;
                }
            }
            let (tile, version) = runner.tile(i);
            let (colour, surface) = (tile.colour.as_flattened(), tile.normal.as_flattened());
            self.figures.set(i, slot, version, colour, surface);
        }
        let dpi = macroquad::miniquad::window::dpi_scale();
        let size = gpu::picture_size(view.width * dpi, view.height * dpi, u32::MAX);
        let seen = sight.map(|(hints, ticks)| gpu::Seen {
            cells: hints.cells(),
            ticks,
        });
        self.gpu
            .draw(game, &mut self.figures, dots, size, seen.as_ref());
    }

    /// Stops if the picture lacks its materials, light or figures, or if the
    /// still has figures.
    fn check(&self, game: &Game, runner: &Runner) {
        let image = self.gpu.picture().get_texture_data();
        let light = |v: u8| (f32::from(v) / 255.0).powf(2.2);
        let pixels: Vec<_> = image.bytes.as_chunks::<4>().0.to_vec();
        let pixels: Vec<_> = pixels.iter().map(|p| p.map(light)).collect();
        let picture = Shown {
            pixels,
            width: usize::from(image.width),
        };
        let (width, pixels) = self.gpu.read_still();
        let problem = missing(game, runner, &picture, &Shown { pixels, width });
        assert!(problem.is_none(), "{}", problem.unwrap());
    }

    /// Play a moment and stand its figures up.
    fn stage(&mut self, runner: &mut Runner, game: &mut Game, inputs: &[Input]) {
        self.gpu.forget();
        runner.restart();
        for &input in inputs {
            game.step(input);
            runner.tick(game);
        }
        runner.compose(game, |i| is_dummy(game, i));
    }

    /// Draw until the bounces have settled. Each picture adds one.
    fn settle(&mut self, game: &Game, runner: &Runner) {
        let view = Viewport::fit(game.world(), 320.0, 180.0);
        (0..SETTLE).for_each(|_| self.draw(game, runner, &[], view, None));
    }

    /// Compare the picture's light with the rules' and print the numbers. Player
    /// sight has no part in it. Returns the moments in which a place looks lit
    /// and is hidden, or the other way round.
    fn disagreements(
        &mut self,
        runner: &mut Runner,
        moments: impl IntoIterator<Item = agree::Moment>,
        contrasts: &[Contrast],
    ) -> Vec<String> {
        let usual = self.gpu.contrast;
        let mut wrong = vec![];
        for (name, inputs, mut game) in moments {
            self.stage(runner, &mut game, &inputs);
            for &contrast in contrasts {
                self.gpu.contrast = contrast;
                // Nothing may be left of the bounces of the one before.
                self.gpu.forget();
                self.settle(&game, runner);
                let agreement = Agreement::new(&game, &self.gpu.read_light(false));
                let line = format!("{name}, {contrast:?}: {}", agreement.summary());
                println!("{line}");
                if !agreement.holds() {
                    wrong.push(line);
                }
            }
        }
        self.gpu.contrast = usual;
        wrong
    }

    /// The largest difference between two pictures in which only a guard whom the
    /// player cannot see stands somewhere else, with player sight and without.
    fn secrets(&mut self, runner: &mut Runner) -> [u8; 2] {
        let view = Viewport::fit(&sim::World::new(320, 180, 0).unwrap(), 640.0, 360.0);
        let [a, b] = agree::hidden_guards().map(|(_, inputs, mut game)| {
            self.stage(runner, &mut game, &inputs);
            self.draw(&game, runner, &[], view, None);
            let open = self.gpu.picture().get_texture_data().bytes;
            let (mut seen, sight, _) = self.sighted(runner, &game, view);
            let mut marks = vec![0; 320 * 180 * 4];
            let effects = Effects::default();
            viewer::sprite::draw_marks(&game, &effects, runner, Some(&sight), &mut marks);
            seen.extend(marks);
            (seen, open)
        });
        [apart(&a.0, &b.0), apart(&a.1, &b.1)]
    }

    /// A picture with player sight, once light and memory have settled.
    fn sighted(&mut self, runner: &Runner, game: &Game, view: Viewport) -> (Vec<u8>, Sight, Hints) {
        self.gpu.forget();
        let (mut sight, mut hints) = (Sight::new(Mode::Round), Hints::default());
        for i in 0..12 {
            sight.look(game);
            hints.after(&sight, game);
            self.draw(game, runner, &[], view, Some((&hints, 4)));
            // Gaps are filled in after some stills, and they may not tell either.
            if i == 0 {
                (0..SETTLE).for_each(|_| self.gpu.draw_still());
            }
        }
        let others = &sight.marks()[1..];
        assert!(others.iter().all(|m| m.know == Know::Hidden), "seen");
        (self.gpu.picture().get_texture_data().bytes, sight, hints)
    }

    /// What the torch of somebody hidden changes in the picture: behind a closed
    /// wall, then where it shines through a gap: in places out of sight, and in
    /// places in view.
    fn beams(&mut self, runner: &mut Runner) -> [u8; 3] {
        let view = Viewport::fit(&sim::World::new(320, 180, 0).unwrap(), 640.0, 360.0);
        let [closed, gap] = agree::hidden_torches().map(|pair| {
            let [off, on] = pair.map(|(_, inputs, mut game)| {
                self.stage(runner, &mut game, &inputs);
                assert!(game.lights().len() < 3);
                self.sighted(runner, &game, view)
            });
            (off.0, on.0, on.2)
        });
        let width = self.gpu.picture().width() as usize;
        let cells = gap.2.cells().as_chunks::<4>().0;
        // The glow of a bright place reaches a little beyond it.
        let near = |i: usize| {
            let (x, y) = (i / 4 % width * 320 / width, i / 4 / width * 320 / width);
            let across = x.saturating_sub(12)..(x + 13).min(320);
            let mut down = y.saturating_sub(12)..(y + 13).min(180);
            down.any(|y| across.clone().any(|x| cells[y * 320 + x][0] > 0))
        };
        let mut most = [apart(&closed.0, &closed.1), 0, 0];
        for (i, (a, b)) in gap.0.iter().zip(&gap.1).enumerate() {
            if a != b {
                let part = &mut most[1 + usize::from(near(i))];
                *part = (*part).max(a.abs_diff(*b));
            }
        }
        most
    }

    /// Player sight comes back after a break in which the player went to another
    /// room and a crate there vanished. How far is the picture from one of a
    /// player who only knows that room, in it and after leaving it again? And how
    /// far is the old room at once from the memory of it?
    fn returns(&mut self, runner: &mut Runner) -> [u8; 3] {
        let view = Viewport::fit(&sim::World::new(320, 180, 0).unwrap(), 640.0, 360.0);
        let moments = agree::away_and_back().map(|(_, inputs, mut game)| {
            inputs.iter().for_each(|&input| game.step(input));
            game
        });
        let [first, away, back] = &moments;
        let mut run = |old: bool| {
            let (mut sight, mut hints) = (Sight::new(Mode::Round), Hints::default());
            let mut show = |to: &mut Self, game: &Game, times: usize| {
                runner.restart();
                runner.tick(game);
                runner.compose(game, |_| true);
                for _ in 0..times {
                    sight.look(game);
                    hints.after(&sight, game);
                    to.draw(game, runner, &[], view, Some((&hints, 1)));
                }
                to.gpu.picture().get_texture_data().bytes
            };
            let mut still = Runner::new(baked());
            still.tick(away);
            still.compose(away, |_| true);
            self.gpu.forget();
            if old {
                show(self, first, 1);
                (0..SETTLE).for_each(|_| self.gpu.draw_still());
                // Leaves a still half done.
                show(self, first, 4);
            }
            // The break. The view is of the old room when it ends.
            (0..SETTLE).for_each(|_| self.draw(away, &still, &[], view, None));
            [(away, 1), (away, 4), (back, 20)].map(|(game, times)| show(self, game, times))
        };
        let (new, old) = (run(false), run(true));
        let width = self.gpu.picture().width() as usize * 4;
        let half = |bytes: &[u8], right: bool| -> Vec<u8> {
            // Away from the wall between them, where each glows into the other.
            let part = if right { 0.7..1.0 } else { 0.0..0.4 };
            let part = (width as f32 * part.start) as usize..(width as f32 * part.end) as usize;
            let rows = bytes.chunks_exact(width);
            rows.flat_map(|row| row[part.clone()].to_vec()).collect()
        };
        let right = |i: usize| apart(&half(&new[i], true), &half(&old[i], true));
        [
            right(0),
            right(2),
            apart(&half(&old[0], false), &half(&old[1], false)),
        ]
    }

    /// The largest difference between the stills of two moments that differ
    /// only in their characters, as light and as a picture.
    fn traces(&mut self, runner: &mut Runner) -> [f32; 2] {
        let [quiet, busy] = agree::quiet_and_busy().map(|(_, inputs, mut game)| {
            self.stage(runner, &mut game, &inputs);
            self.settle(&game, runner);
            (0..SETTLE).for_each(|_| self.gpu.draw_still());
            let picture = self.gpu.read_still().1.into_flattened();
            (game, self.gpu.read_light(true), picture)
        });
        assert!(quiet.0.world().cells() == busy.0.world().cells());
        [(quiet.1, busy.1), (quiet.2, busy.2)].map(|(a, b)| {
            let apart = a.iter().zip(&b).map(|(a, b)| (a - b).abs());
            apart.fold(0.0, f32::max)
        })
    }
}

/// The largest difference between two pictures, from 0 to 255.
fn apart(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// A picture of the whole world in linear light, top row first.
struct Shown {
    pixels: Vec<[f32; 4]>,
    width: usize,
}

impl Shown {
    /// Mean colour of a cell.
    fn cell(&self, world: &sim::World, x: u32, y: u32) -> [f32; 3] {
        let height = self.pixels.len() / self.width;
        let span = |i: u32, cells: u32, size: usize| {
            let edge = |i: u32| i as usize * size / cells as usize;
            edge(i)..edge(i + 1).max(edge(i) + 1)
        };
        let mut sum = [0.0; 3];
        let mut count = 0.0;
        for row in span(y, world.height(), height) {
            for column in span(x, world.width(), self.width) {
                let pixel = self.pixels[row * self.width + column];
                (0..3).for_each(|i| sum[i] += pixel[i]);
                count += 1.0;
            }
        }
        sum.map(|v| v / count)
    }
}

/// What is wrong with a picture of a level and with its still, if anything.
fn missing(game: &Game, runner: &Runner, picture: &Shown, still: &Shown) -> Option<String> {
    let world = game.world();
    let mean = |shown: &Shown, cells: &[(u32, u32)]| {
        let mut sum = [0.0; 3];
        for &(x, y) in cells {
            let c = shown.cell(world, x, y);
            (0..3).for_each(|i| sum[i] += c[i] / cells.len() as f32);
        }
        sum
    };
    let all = |material: Material| -> Vec<_> {
        let cells = (0..world.height()).flat_map(|y| (0..world.width()).map(move |x| (x, y)));
        cells
            .filter(|&(x, y)| world.get(x, y).unwrap().material == material)
            .collect()
    };
    for (name, shown) in [("picture", picture), ("still", still)] {
        let (acid, coolant) = (all(Material::Acid), all(Material::Coolant));
        let [r, g, b] = mean(shown, &acid);
        if !acid.is_empty() && g < 0.05 || g < 1.5 * r || g < 2.0 * b {
            return Some(format!("the {name} has no glowing acid: {r} {g} {b}"));
        }
        let [r, _, b] = mean(shown, &coolant);
        if !coolant.is_empty() && (b < 0.01 || b < 1.5 * r) {
            return Some(format!("the {name} has no blue coolant: {r} {b}"));
        }
        for material in [Material::Alloy, Material::Regolith] {
            let light: Vec<_> = all(material)
                .into_iter()
                .map(|(x, y)| shown.cell(world, x, y).iter().sum::<f32>())
                .collect();
            let mean = light.iter().sum::<f32>() / light.len() as f32;
            let vary = light.iter().map(|v| (v - mean).abs()).sum::<f32>() / light.len() as f32;
            if mean < 0.003 || vary < 0.1 * mean {
                return Some(format!("the {name} has flat {material:?}: {mean} {vary}"));
            }
        }
    }
    for (i, c) in game.characters().iter().enumerate() {
        if c.health == 0 {
            continue;
        }
        let mut body = vec![];
        runner.cover(i, c, |x, y| {
            if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y))
                && world.get(x, y).is_some()
            {
                body.push((x, y));
            }
        });
        let [seen, gone] = [picture, still].map(|p| mean(p, &body).into_iter().sum::<f32>());
        if seen < 0.05 || gone > 0.5 * seen {
            return Some(format!(
                "character {i} shines {seen} in the picture and {gone} in the still"
            ));
        }
    }
    None
}

async fn run(options: Options, tape: Tape) {
    let mut session = match options.scene {
        Scene::Arena => Session::arena(options.seed),
        Scene::Chamber => Session::new(scene::chamber, options.seed),
        Scene::Stress => Session::new(scene::stress, options.seed),
        Scene::Hall => Session::hall(options.seed),
    };
    let benchmark = options.frames.is_some() && !tape.replaying();
    let interactive = !benchmark && !tape.replaying();
    let mut play = Play {
        tape,
        benchmark,
        route: attack_route(),
        cycle_stress: benchmark && options.scene == Scene::Stress,
        painting: interactive && matches!(options.scene, Scene::Chamber | Scene::Stress),
        ..Play::default()
    };
    if play.tape.finished() {
        play.tape.after_tick(session.game());
    }
    let mut focus = Focus::default();
    let events = (!benchmark).then(register_input_subscriber);
    let mut gamepads = (!benchmark).then(Gamepads::new);
    let world = session.world();
    let size = (world.width(), world.height());
    let (look, why) = gpu::pick(options.plain, size, gpu::able);
    if let Some(why) = why {
        println!("Plain look: this graphics card cannot draw the new one, {why}.");
        play.note = "   Plain look: old graphics card";
    }
    let mut scenery =
        (look == Look::Full).then(|| Scenery::new(session.game(), options.frames.is_some()));
    play.runner = scenery.is_some().then(|| Runner::new(baked()));
    let checking = std::env::var_os("VIEWER_CHECK_IMAGE").is_some();
    // The checks compare pictures of everything.
    play.sight = Sight::new(if checking { Mode::Off } else { options.sight });
    play.look(session.game());
    if let Some(scenery) = &mut scenery
        && let Ok(name) = std::env::var("VIEWER_QUALITY")
    {
        scenery.gpu.quality = Quality::named(&name).unwrap_or_else(|| {
            eprintln!("VIEWER_QUALITY is low, mid or high, not {name}");
            std::process::exit(2);
        });
    }
    if std::env::var_os("VIEWER_CHECK_LIGHT").is_some() {
        let (Some(scenery), Some(runner)) = (&mut scenery, &mut play.runner) else {
            panic!("only the new look has light to check");
        };
        // Cuts, shots and flying dust, from the recording with every attack.
        let fight = (1..=15).map(|i| {
            let name = format!("attacks.rec at tick {}", 60 * i);
            (name, play.route[..60 * i].to_vec(), Game::arena(42))
        });
        let all = &Contrast::ALL;
        // The pictures of walls and metal belong to the scene it started with.
        let hall = options.scene == Scene::Hall;
        let moments = if hall {
            agree::hall_moments()
        } else {
            agree::moments()
        };
        let wrong = scenery.disagreements(runner, moments, all);
        let more = (!hall).then(|| {
            let fight = scenery.disagreements(runner, fight, all);
            (fight, scenery.disagreements(runner, agree::poses(), all))
        });
        println!("Pictures in which light and rules disagree:");
        println!("Moments, which must agree: {}", wrong.len());
        if let Some((fight, poses)) = more {
            println!("attacks.rec: {}", fight.len());
            println!("Torch poses, a few are known: {}", poses.len());
        }
        if !wrong.is_empty() {
            eprintln!("looks lit and is hidden, or the other way round: {wrong:#?}");
            std::process::exit(1);
        }
        return;
    }
    let mut image = Image::gen_image_color(world.width() as u16, world.height() as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    let mut timings = Timings::default();
    let mut brush = Brush::default();
    let subscriber = interactive.then(register_input_subscriber);
    let units = wheel_units();
    // Handle close ourselves, so that the backend can process the final unclip
    // and `Gpu` is dropped while OpenGL still runs.
    prevent_quit();
    let mut start = Instant::now();
    let mut elapsed = Duration::ZERO;
    for frame in 1.. {
        if is_key_pressed(KeyCode::Escape) || is_quit_requested() {
            #[cfg(windows)]
            if brush.down {
                macroquad::miniquad::window::set_cursor_grab(false);
                // Miniquad drains requests at the start of the next frame.
                next_frame().await;
            }
            break;
        }
        // Macroquad excludes OS auto-repeat from is_key_pressed.
        let cpu = Instant::now();
        let mut view = Viewport::fit(
            session.world(),
            screen_width(),
            (screen_height() - HEADER).max(0.0),
        );
        view.y += HEADER;
        if let Some(id) = events {
            focus.taps.clear();
            repeat_all_miniquad_input(&mut focus, id);
        }
        let focused = focus.active();
        // Also drains the events of an unfocused window, which count for nothing.
        let pad = gamepads
            .as_mut()
            .map_or_else(PadFrame::default, Gamepads::frame);
        let pressed = |key| {
            !benchmark
                && focused
                && (is_key_pressed(key)
                    || focus.taps.contains(&key)
                    || key == KeyCode::P && pad.pause
                    || key == KeyCode::R && pad.restart)
        };
        if let Some(scenery) = &mut scenery
            && pressed(KeyCode::M)
        {
            scenery.gpu.contrast = scenery.gpu.contrast.next();
            play.contrast = scenery.gpu.contrast;
        }
        if scenery.is_some() && pressed(KeyCode::K) {
            play.next_sight(&session);
        }
        play.views ^= scenery.is_some() && pressed(KeyCode::V);
        play.light ^= scenery.is_some() && pressed(KeyCode::L);
        let toggle = interactive && pressed(KeyCode::B);
        let mouse = interactive && play.mouse_attacks(&mut brush, toggle);
        if toggle {
            // Paint may have opened or closed the view, also while paused.
            play.look_again(&session);
        }
        let swap = if focus.turned(units, mouse && focused) {
            Input::SWAP
        } else {
            0
        };
        let frame_input = Frame {
            view,
            pointer: mouse_position(),
            focused,
            held: keys(is_key_down, |b| mouse && is_mouse_button_down(b)),
            pressed: keys(pressed, |b| mouse && is_mouse_button_pressed(b)) | swap,
            pad,
        };
        let discarded = play.update(&mut session, elapsed.as_secs_f64(), pressed, frame_input);
        if let Some(id) = subscriber {
            if pressed(KeyCode::R) || pressed(KeyCode::N) {
                brush.stop();
            }
            let mut painter = Painter {
                brush: &mut brush,
                session: &mut session,
                tape: &mut play.tape,
                enabled: play.painting && focused,
                view,
                dpi: macroquad::miniquad::window::dpi_scale(),
                units,
                clip: cfg!(windows).then(|| vec2(screen_width(), screen_height())),
            };
            repeat_all_miniquad_input(&mut painter, id);
            // Never revive a cancelled stroke from a stale held flag.
            painter.brush.down &= is_mouse_button_down(MouseButton::Left);
            let (x, y) = mouse_position();
            painter.sample(x, y);
            #[cfg(windows)]
            macroquad::miniquad::window::set_cursor_grab(brush.down);
        }
        let measured = options
            .frames
            .is_some_and(|limit| limit <= 120 || frame > 120);
        let drawing = Instant::now();
        if let Some(scenery) = &mut scenery {
            let [picture, still] = scenery.gpu.times();
            let both = picture.map(|ms| ms + still.unwrap_or(0.0));
            let times = [picture, still, both];
            let looks = std::mem::take(&mut play.looks);
            if measured {
                for (all, new) in timings.looks.iter_mut().zip(looks) {
                    all.extend(new);
                }
                for (all, ms) in timings.card.iter_mut().zip(times) {
                    all.extend(ms);
                }
            }
            let hides = play.hides();
            if let Some(runner) = &mut play.runner {
                let game = session.game();
                runner.compose(game, |i| is_dummy(game, i));
                let sight = hides.then_some(&play.sight);
                let marks = &mut image.bytes;
                viewer::sprite::draw_marks(game, &play.effects, runner, sight, marks);
                if (play.views || play.light) && !play.painting {
                    hud::overlay(game, sight, play.views, play.light, marks);
                }
                let ticks = std::mem::take(&mut play.ticks);
                let sight = hides.then_some((&play.hints, ticks));
                if std::mem::take(&mut play.restarted) {
                    scenery.gpu.forget();
                }
                scenery.draw(game, runner, play.particles.dots(), view, sight);
            }
            // As the memory of player sight, but all of it at once.
            if checking && (frame % 2 == 0 || options.frames == Some(frame)) {
                scenery.gpu.draw_still();
            }
            if measured {
                timings.drawing.push(drawing.elapsed());
            }
        } else {
            rgba(session.world(), &mut image.bytes).expect("image matches scene dimensions");
            viewer::sprite::draw(session.game(), &play.effects, &mut image.bytes);
        }
        let cost = cpu.elapsed();
        texture.update(&image);
        match &scenery {
            Some(s) => draw(&session, &[s.gpu.picture(), &texture], view, &brush, &play),
            None => draw(&session, &[&texture], view, &brush, &play),
        }
        if options.frames == Some(frame) && checking {
            // Read the actual framebuffer. Bars and status alone cannot pass.
            let screen = get_screen_data();
            let (pixels, _) = screen.bytes.as_chunks::<4>();
            // The rows start at the bottom. The header has bright letters of its own.
            let header = (HEADER * screen_dpi_scale()) as usize * usize::from(screen.width);
            let pixels = &pixels[..pixels.len() - header];
            if let Some(scenery) = &mut scenery {
                // The arena has glowing acid.
                let hall = options.scene == Scene::Hall;
                let bright = |p: &[u8; 4]| p[1] > 150 && (hall || p[2] < 100);
                assert!(
                    pixels.iter().any(bright) && pixels.iter().any(|p| p[1] < 50),
                    "blank window"
                );
                if let Some(runner) = &mut play.runner {
                    scenery.check(session.game(), runner);
                    // The rest is slow without a card. See `VIEWER_CHECK_LIGHT`.
                    let usual = [Contrast::default()];
                    let moments = if hall {
                        agree::hall_moments()
                    } else {
                        agree::moments()
                    };
                    let wrong = scenery.disagreements(runner, moments, &usual);
                    assert!(wrong.is_empty(), "looks lit and is hidden: {wrong:#?}");
                }
                // These bring their own rooms, so once is enough.
                if let (Some(runner), false) = (&mut play.runner, hall) {
                    let traces = scenery.traces(runner);
                    println!("Traces of characters in the still: {traces:?}");
                    assert!(traces.iter().all(|t| *t < 0.001), "{traces:?}");
                    let secrets = scenery.secrets(runner);
                    println!("Traces of a hidden guard, and of one in view: {secrets:?}");
                    assert!(secrets[0] <= 1 && secrets[1] > 40, "{secrets:?}");
                    let beams = scenery.beams(runner);
                    println!("Traces of a hidden torch: closed, out of sight, in view: {beams:?}");
                    assert!(beams[0] <= 1 && beams[1] <= 1 && beams[2] > 20, "{beams:?}");
                    let returns = scenery.returns(runner);
                    println!("Traces of the time before a break: {returns:?}");
                    assert!(returns.iter().all(|r| *r <= 2), "{returns:?}");
                }
            } else {
                assert!(
                    // Coolant, and in the dark level, which has none, dust.
                    pixels.iter().any(|p| match options.scene {
                        Scene::Hall => p[0] > 100 && p[2] < p[0],
                        _ => p[2] > 200 && p[0] < 40,
                    }) && pixels.iter().any(|p| p[2] < 50),
                    "blank scene"
                );
            }
            if scenery.is_none() && options.scene == Scene::Arena && benchmark && frame == 120 {
                assert!(
                    pixels.iter().any(|p| p[..3] == [255, 45, 175]),
                    "missing player"
                );
            }
            println!("{:?} visible at frame {frame}", options.scene);
        }
        next_frame().await;
        let now = Instant::now();
        let interval = now - start;
        start = now;
        // A slow machine must check the same moment as a fast one.
        elapsed = if checking {
            Duration::from_secs(1) / 60
        } else {
            interval
        };
        if let Some(limit) = options.frames {
            if measured {
                timings.cpu.push(cost);
                timings.intervals.push(interval);
                timings.discarded += discarded;
            }
            if frame == limit {
                timings.report(frame);
                let build: Option<fn(u64) -> Game> = match options.scene {
                    Scene::Arena => Some(Game::arena),
                    Scene::Hall => Some(Game::hall),
                    _ => None,
                };
                if let Some(build) = build.filter(|_| benchmark) {
                    estimate_overhead(build, options.seed, frame, &play.route);
                }
                break;
            }
        }
    }
    play.tape.stop(session.game(), "quit");
    if play.tape.failed {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::World;
    fn update(
        session: &mut Session,
        seconds: f64,
        key: impl Fn(KeyCode) -> bool,
        cycle_stress: bool,
    ) -> u64 {
        let view = Viewport::fit(session.world(), 320., 180.);
        Play {
            cycle_stress,
            ..Play::default()
        }
        .update(
            session,
            seconds,
            key,
            Frame {
                view,
                held: 0,
                pressed: 0,
                pad: PadFrame::default(),
                pointer: (0., 0.),
                focused: true,
            },
        )
    }

    /// The arena one pixel per cell, in light that a good picture could have.
    fn good_picture(game: &Game, figures: bool) -> Shown {
        let world = game.world();
        let mut pixels: Vec<_> = (0..world.height())
            .flat_map(|y| (0..world.width()).map(move |x| (x, y)))
            .map(|(x, y)| {
                let grain = 1.0 + ((x + y) % 2) as f32;
                match world.get(x, y).unwrap().material {
                    Material::Acid => [0.1, 0.5, 0.0, 1.0],
                    Material::Coolant => [0.0, 0.02, 0.1, 1.0],
                    Material::Alloy | Material::Regolith => [0.01 * grain; 4],
                    _ => [0.0; 4],
                }
            })
            .collect();
        for c in game.characters().iter().filter(|_| figures) {
            let (left, top) = (c.position.0 / game::CELL, c.position.1 / game::CELL);
            for y in top - 8..top + c.height() {
                for x in left - 8..left + 16 {
                    pixels[(y * 320 + x) as usize] = [0.5; 4];
                }
            }
        }
        Shown { pixels, width: 320 }
    }

    #[test]
    fn the_picture_check_wants_materials_and_figures_but_none_in_the_still() {
        let game = Game::arena(42);
        let runner = Runner::new(baked());
        let [full, still] = [true, false].map(|figures| good_picture(&game, figures));
        assert_eq!(missing(&game, &runner, &full, &still), None);
        let problem =
            |picture: &Shown, still: &Shown| missing(&game, &runner, picture, still).unwrap();
        for grey in [0.0, 0.5, 1.0] {
            let flat = Shown {
                pixels: vec![[grey; 4]; 640 * 360],
                width: 640,
            };
            assert!(problem(&flat, &still).contains("the picture has no"));
            assert!(problem(&full, &flat).contains("the still has no"));
        }
        assert!(problem(&still, &still).contains("character 0 shines"));
        assert!(problem(&full, &full).contains("in the still"));
        let mut smooth = good_picture(&game, true);
        for (pixel, cell) in smooth.pixels.iter_mut().zip(game.world().cells()) {
            if cell.material == Material::Alloy {
                *pixel = [0.01; 4];
            }
        }
        assert!(problem(&smooth, &still).contains("flat Alloy"));
    }

    #[test]
    fn the_real_figure_stands_on_the_ground_and_dummies_look_different() {
        let runner = Runner::new(baked());
        let mut c = Game::arena(42).characters()[0];
        c.movement.grounded = true;
        c.input.aim = (30, -4);
        let mut tile = atlas::Canvas::new(runner::SIDE, runner::SIDE);
        for low in [false, true] {
            c.movement.low = low;
            runner.draw(0, &c, false, &mut tile);
            let own = tile.colour.clone();
            let solid = own.iter().filter(|p| p[3] != 0).count();
            assert!(solid > 400, "low {low}: {solid}");
            let last = own.iter().rposition(|p| p[3] != 0).unwrap() as i32;
            assert_eq!(last / runner::SIDE, runner::FEET.1 - 1, "low {low}");
            runner.draw(0, &c, true, &mut tile);
            assert_ne!(own, tile.colour);
        }
    }

    #[test]
    fn focus_loss_or_clipped_edge_cancels_drag_until_a_new_press() {
        let world = World::new(9, 3, 42).unwrap();
        let view = Viewport::fit(&world, 9.0, 3.0);
        let mut brush = Brush::default();
        let mut p = Painter {
            session: &mut Session::new(|_| World::new(9, 3, 42).unwrap(), 42),
            tape: &mut Tape::default(),
            enabled: true,
            brush: &mut brush,
            view,
            dpi: 1.0,
            units: 120.0,
            clip: None,
        };
        p.mouse_button_down_event(MouseButton::Left, 0.0, 1.0);
        p.window_minimized_event();
        p.window_restored_event();
        p.mouse_motion_event(8.0, 1.0);
        assert!(!p.brush.down);
        assert_eq!(p.brush.last, None);
        assert_eq!(
            p.session.world().get(8, 1).unwrap().material,
            Material::Empty
        );

        p.clip = Some(vec2(9.0, 3.0));
        p.mouse_button_down_event(MouseButton::Left, 1.0, 1.0);
        p.mouse_motion_event(0.0, 1.0);
        // No release event. Moving back across the window must not draw.
        p.mouse_motion_event(8.0, 1.0);
        assert!(!p.brush.down);
        assert_eq!(
            p.session.world().get(8, 1).unwrap().material,
            Material::Empty
        );
        p.mouse_button_down_event(MouseButton::Left, 7.0, 1.0);
        assert_eq!(
            p.session.world().get(8, 1).unwrap().material,
            Material::Regolith
        );
    }

    #[test]
    fn wheel_accumulates_partial_and_multiple_notches() {
        for units in [1.0, 10.0, 120.0] {
            let mut brush = Brush::default();
            brush.scroll(units * 0.25, units);
            assert_eq!(brush.radius, 3);
            brush.scroll(units * 2.75, units);
            assert_eq!(brush.radius, 6);
            brush.scroll(-units * 8.0, units);
            assert_eq!(brush.radius, 0);
            brush.scroll(units * 18.0, units);
            assert_eq!(brush.radius, 12);
            brush.scroll(-units, units);
            assert_eq!(brush.radius, 11);
        }
    }

    #[test]
    fn bars_and_release_break_strokes_and_holding_pours() {
        let world = World::new(9, 3, 42).unwrap();
        let view = Viewport::fit(&world, 9.0, 5.0);
        let mut brush = Brush {
            radius: 0,
            ..Brush::default()
        };
        let mut p = Painter {
            session: &mut Session::new(|_| World::new(9, 3, 42).unwrap(), 42),
            tape: &mut Tape::default(),
            enabled: true,
            brush: &mut brush,
            view,
            dpi: 1.0,
            units: 1.0,
            clip: None,
        };
        for (i, ([key, _], _, _)) in MATERIALS.iter().enumerate() {
            p.key_down_event(*key, KeyMods::default(), false);
            assert_eq!(p.brush.material as usize, i);
        }
        for (i, key) in [
            KeyCode::Kp0,
            KeyCode::Kp1,
            KeyCode::Kp2,
            KeyCode::Kp3,
            KeyCode::Kp4,
            KeyCode::Kp5,
            KeyCode::Kp6,
        ]
        .into_iter()
        .enumerate()
        {
            p.key_down_event(key, KeyMods::default(), false);
            assert_eq!(p.brush.material as usize, i);
        }
        p.char_event('2', KeyMods::default(), false);
        p.mouse_button_down_event(MouseButton::Left, 4.0, 0.0);
        assert!(
            p.session
                .world()
                .cells()
                .iter()
                .all(|c| c.material == Material::Empty)
        );
        p.mouse_motion_event(0.0, 1.0);
        p.mouse_motion_event(2.0, 4.0);
        p.mouse_motion_event(4.0, 1.0);
        p.mouse_button_up_event(MouseButton::Left, 4.0, 1.0);
        p.mouse_button_down_event(MouseButton::Left, 8.0, 1.0);
        for x in 0..9 {
            assert_eq!(
                p.session.world().get(x, 0).unwrap().material == Material::Regolith,
                x % 4 == 0
            );
        }
        p.session.world_mut().step();
        p.sample(8.0, 1.0);
        for y in 0..=1 {
            assert_eq!(
                p.session.world().get(8, y).unwrap().material,
                Material::Regolith
            );
        }
    }

    #[test]
    fn stress_cycle_keeps_excess_ticks_and_fraction() {
        let mut session = Session::new(scene::stress, 42);
        for _ in 0..119 {
            session.world_mut().step();
        }
        update(&mut session, 2.5 / 60.0, |_| false, true);
        let mut expected = scene::stress(42);
        expected.step();
        assert_eq!(sim::digest(session.world()), sim::digest(&expected));
        update(&mut session, 0.5 / 60.0, |_| false, true);
        assert_eq!(session.world().tick(), 2);
    }

    #[test]
    fn step_pauses_and_resume_ignores_stall() {
        let mut session = Session::new(scene::chamber, 42);
        for key in [Some(KeyCode::Period), None, Some(KeyCode::P)] {
            assert_eq!(update(&mut session, 1.0, |k| Some(k) == key, false), 0);
            assert_eq!(session.world().tick(), 1);
        }
        assert!(!session.paused());
        update(&mut session, 1.0 / 60.0, |_| false, false);
        assert_eq!(session.world().tick(), 2);
    }
    /// K goes round and keeps the memory. A restart forgets it, but not the
    /// setting. None of it changes the game.
    #[test]
    fn sight_has_three_settings_and_a_restart_forgets_the_memory() {
        let mut session = Session::arena(42);
        let mut play = Play {
            runner: Some(Runner::new(baked())),
            sight: Sight::new(Mode::Aimed),
            ..Play::default()
        };
        let known = |play: &Play| {
            let cells = play.hints.cells().as_chunks::<4>().0;
            cells.iter().filter(|c| c[0] > 0).count()
        };
        play.look(session.game());
        let digest = session.game().digest();
        assert!(play.hides() && known(&play) > 1000);
        let mut seen = vec![];
        for _ in 0..3 {
            play.next_sight(&session);
            seen.push((play.sight.mode(), play.hides()));
        }
        assert_eq!(
            seen,
            [(Mode::Round, true), (Mode::Off, false), (Mode::Aimed, true)]
        );
        assert_eq!(session.game().digest(), digest);
        play.next_sight(&session);
        for key in [KeyCode::R, KeyCode::N] {
            play.restarted = false;
            let f = frame(&session, 0, 0);
            play.update(&mut session, 0.0, |k| k == key, f);
            assert!(play.restarted && play.sight.mode() == Mode::Round);
            assert!(play.hints.shows()[1..].iter().all(|s| s.ghost == 0.0));
        }
        // Paint may go anywhere, so everything shows.
        play.mouse_attacks(&mut Brush::default(), true);
        assert!(!play.hides());
        play.mouse_attacks(&mut Brush::default(), true);
        assert!(play.hides());
    }

    /// A wall painted while paused hides who is behind it at once, and marks do
    /// not get older however often painting is switched.
    #[test]
    fn a_painted_wall_hides_at_once_while_paused() {
        let two = |_| {
            let body = |x| Character::new((x * game::CELL, 60 * game::CELL), Default::default());
            let mut scene = game::scene::Description::new(World::new(320, 180, 42).unwrap());
            scene.characters = vec![body(100), body(160)];
            Game::from_scene(scene)
        };
        let mut session = Session::of(two, 42);
        let mut play = Play {
            runner: Some(Runner::new(baked())),
            sight: Sight::new(Mode::Round),
            ..Play::default()
        };
        play.look(session.game());
        session.control(Control::TogglePause);
        let seen = |play: &Play| play.sight.marks()[1].know == Know::Seen;
        assert!(seen(&play));
        let mut brush = Brush::default();
        let mut toggle = |play: &mut Play, session: &Session| {
            play.mouse_attacks(&mut brush, true);
            play.look_again(session);
        };
        toggle(&mut play, &session);
        for (x, y) in (0..180).flat_map(|y| (150..153).map(move |x| (x, y))) {
            let alloy = sim::Cell::new(sim::Material::Alloy);
            session.world_mut().set(x, y, alloy).unwrap();
        }
        for _ in 0..30 {
            toggle(&mut play, &session);
            assert!(play.hides() && !seen(&play));
            assert_eq!(play.hints.shows()[1].shown, 0.0);
            let mark = play.sight.marks()[1];
            assert!(mark.last.is_some() && mark.age == 0, "{}", mark.age);
            toggle(&mut play, &session);
        }
    }

    fn frame(session: &Session, held: u16, pressed: u16) -> Frame {
        Frame {
            view: Viewport::fit(session.world(), 320., 180.),
            pointer: (200., 100.),
            held,
            pressed,
            pad: PadFrame::default(),
            focused: true,
        }
    }

    #[test]
    fn injected_taps_do_not_duplicate_or_remap_physical_keys() {
        let mut focus = Focus::default();
        for (code, repeat) in [
            (KeyCode::A, false),
            (KeyCode::Unknown, true),
            (KeyCode::Unknown, false),
        ] {
            focus.key_down_event(code, KeyMods::default(), repeat);
            focus.char_event('P', KeyMods::default(), repeat);
        }
        assert_eq!(focus.taps, [KeyCode::P]);
        assert_eq!(keys(|k| k == KeyCode::Space, |_| false), Input::JUMP);
    }

    #[test]
    fn paused_taps_step_but_only_held_keys_resume() {
        let mut s = Session::arena(42);
        let mut play = Play::default();
        for (key, held, pressed) in [
            (Some(KeyCode::P), 0, 0),
            (None, 0, Input::SWAP),
            (Some(KeyCode::Period), 0, 0),
            (None, Input::RIGHT, Input::RIGHT | Input::NEXT_OUTFIT),
            (Some(KeyCode::P), Input::RIGHT, 0),
            (None, Input::RIGHT, 0),
        ] {
            let f = frame(&s, held, pressed);
            play.update(&mut s, 1. / 60., |k| Some(k) == key, f);
        }
        assert_eq!(s.world().tick(), 2);
        let p = s.game().characters()[0];
        assert_eq!(
            (p.hand, p.loadout.outfit, p.input.held),
            (Hand::Sword, 0, Input::RIGHT)
        );
    }

    #[test]
    fn multi_tick_frame_reaims_and_consumes_taps_once() {
        let mut s = Session::arena(42);
        let mut play = Play::default();
        let f = frame(&s, Input::JUMP, Input::JUMP);
        play.update(&mut s, 0., |_| false, f);
        let f = frame(&s, 0, 0);
        play.update(&mut s, 3. / 60., |_| false, f);
        let mut expected = game::Game::arena(42);
        for held in [Input::JUMP, 0, 0] {
            let (x, y) = expected.characters()[0].centre();
            expected.step(Input {
                held,
                aim: ((200 - x / game::CELL) as i16, (100 - y / game::CELL) as i16),
            });
        }
        assert_eq!(s.game().digest(), expected.digest());
    }

    #[test]
    fn loss_and_return_between_frames_and_resets_release_controls() {
        let mut focus = Focus::default();
        focus.window_minimized_event();
        focus.window_restored_event();
        for key in [None, Some(KeyCode::R), Some(KeyCode::N)] {
            let mut s = Session::arena(42);
            let mut play = Play::default();
            play.controls
                .frame(Input::RIGHT, Input::JUMP | Input::RIGHT, true);
            let mut f = frame(&s, Input::RIGHT, 0);
            f.focused = focus.active();
            play.update(&mut s, 0., |k| Some(k) == key, f);
            assert_eq!((play.controls.pending, play.controls.held), (0, 0));
            assert_eq!(
                s.world().seed(),
                if key == Some(KeyCode::N) { 43 } else { 42 }
            );
        }
    }

    #[test]
    fn paint_toggle_cancels_both_mouse_actions_and_drag() {
        let mut play = Play::default();
        let mut brush = Brush::default();
        let buttons = keys(|_| false, |_| true);
        assert_eq!(buttons, Input::ATTACK | Input::SECOND);
        play.controls.frame(buttons, buttons, true);
        assert!(!play.mouse_attacks(&mut brush, true));
        assert!(!play.mouse_attacks(&mut brush, false));
        assert_eq!((play.controls.pending, play.controls.held), (0, 0));
        brush.down = true;
        brush.last = Some((1, 1));
        assert!(!play.mouse_attacks(&mut brush, true));
        assert!(!brush.down && brush.last.is_none());
        assert!(play.mouse_attacks(&mut brush, false));
    }

    #[test]
    fn a_controller_moves_but_does_not_attack_while_painting() {
        let mut s = Session::arena(42);
        let mut play = Play::default();
        let mut brush = Brush::default();
        let mut pads = Pads::default();
        let attacks = [
            PadButton::RightTrigger,
            PadButton::RightBumper,
            PadButton::X,
            PadButton::B,
        ];
        pads.event(0, PadEvent::Axis(PadAxis::LeftX, 1.0));
        // Painting off, on, on, off with the buttons still down, then a new press.
        for (toggle, press, held) in [
            (false, true, ATTACKS | Input::RIGHT),
            (true, false, Input::RIGHT),
            (false, true, Input::RIGHT),
            (true, false, Input::RIGHT),
            (false, true, ATTACKS | Input::RIGHT),
        ] {
            play.mouse_attacks(&mut brush, toggle);
            if press {
                for button in attacks {
                    pads.event(0, PadEvent::Button(button, false));
                    pads.event(0, PadEvent::Button(button, true));
                }
            }
            let mut f = frame(&s, 0, 0);
            f.pad = pads.frame();
            play.update(&mut s, 1. / 60., |_| false, f);
            assert_eq!(s.game().characters()[0].input.held, held);
        }
    }

    /// The controls table of docs/epic-4.md, through the whole viewer. What the
    /// mouse and the controller cannot do while painting is marked.
    #[test]
    fn every_row_of_the_controls_table_works_on_both_devices() {
        use KeyCode as K;
        use PadButton as P;
        let low = Input::DOWN;
        type Row = (
            &'static [K],
            &'static [MouseButton],
            &'static [P],
            u16,
            bool,
        );
        let rows: [Row; 12] = [
            (&[K::A], &[], &[P::Left], Input::LEFT, false),
            (&[K::D], &[], &[P::Right], Input::RIGHT, false),
            (
                &[K::W, K::Space],
                &[],
                &[P::A, P::LeftTrigger],
                Input::JUMP,
                false,
            ),
            (&[K::S], &[], &[P::Down], low, false),
            (&[K::X], &[], &[P::LeftStick], low, false),
            (
                &[],
                &[MouseButton::Left],
                &[P::RightTrigger, P::X],
                Input::ATTACK,
                true,
            ),
            (
                &[K::E],
                &[MouseButton::Right],
                &[P::RightBumper],
                Input::SECOND,
                true,
            ),
            (&[K::Q], &[], &[P::Y], Input::SWAP, false),
            (&[K::F], &[], &[P::B], Input::KICK, true),
            (&[K::C], &[], &[P::Up], Input::TORCH, false),
            (&[K::T], &[], &[], Input::NEXT_OUTFIT, false),
            // Nothing in the game: the dodge, gear and picture keys. M and K are
            // the viewer's own.
            (
                &[
                    K::LeftControl,
                    K::RightControl,
                    K::Y,
                    K::G,
                    K::U,
                    K::M,
                    K::H,
                    K::K,
                    K::V,
                    K::L,
                ],
                &[],
                &[P::LeftBumper],
                0,
                false,
            ),
        ];
        // Presses and holds one thing for a tick and returns what the game got.
        let play = |painting: bool, down: &dyn Fn(&mut Frame, bool)| {
            let mut s = Session::arena(42);
            let mut play = Play {
                painting,
                ..Play::default()
            };
            let mut f = frame(&s, 0, 0);
            down(&mut f, play.mouse_attacks(&mut Brush::default(), false));
            play.update(&mut s, 1. / 60., |_| false, f);
            let c = s.game().characters()[0];
            assert_eq!(c.input.held, c.pressed);
            c.input.held
        };
        for (on_keys, on_mouse, on_pad, bit, attack) in rows {
            for painting in [false, true] {
                for key in on_keys {
                    let got = play(painting, &|f, _| {
                        f.held = keys(|k| k == *key, |_| false);
                        f.pressed = f.held;
                    });
                    assert_eq!(got, bit, "{key:?}, painting {painting}");
                }
                let bit = if painting && attack { 0 } else { bit };
                for button in on_mouse {
                    let got = play(painting, &|f, mouse| {
                        f.held = keys(|_| false, |b| mouse && b == *button);
                        f.pressed = f.held;
                    });
                    assert_eq!(got, bit, "{button:?}, painting {painting}");
                }
                for &button in on_pad {
                    let got = play(painting, &|f, _| {
                        let mut pads = Pads::default();
                        pads.event(0, PadEvent::Button(button, true));
                        f.pad = pads.frame();
                    });
                    assert_eq!(got, bit, "{button:?}, painting {painting}");
                }
            }
        }
    }

    #[test]
    fn a_notch_of_the_wheel_swaps_once_and_only_while_not_painting() {
        for units in [1.0, 10.0, 120.0] {
            let mut focus = Focus::default();
            let mut turn = |by: f32, counts| {
                focus.mouse_wheel_event(0.0, by * units);
                focus.turned(units, counts)
            };
            assert!(turn(1.0, true) && !turn(0.0, true));
            assert!(turn(-1.0, true));
            assert!(turn(5.0, true) && !turn(0.0, true), "one frame, one swap");
            // A fine wheel or a touchpad.
            assert!(!turn(0.5, true) && turn(0.5, true));
            assert!(!turn(3.0, false) && !turn(0.0, true), "sized the brush");
            assert!(!turn(0.9, false) && !turn(0.9, true));
        }
    }

    #[test]
    fn unplugging_ends_staying_low_only_when_the_controller_asked_for_it() {
        for by_key in [false, true] {
            let (mut s, mut play) = (Session::arena(42), Play::default());
            let mut pads = Pads::default();
            // No tick runs in a frame without time.
            let mut tick = |pads: &mut Pads, key, seconds| {
                let mut f = frame(&s, 0, 0);
                (f.pad, f.pressed) = (pads.frame(), key);
                play.update(&mut s, seconds, |_| false, f);
                s.game().characters()[0].input.held
            };
            let press = |pads: &mut Pads| {
                pads.event(0, PadEvent::Button(PadButton::LeftStick, true));
                pads.event(0, PadEvent::Button(PadButton::LeftStick, false));
            };
            if by_key {
                // The controller stays low and stands up, then the key.
                for _ in 0..2 {
                    press(&mut pads);
                    tick(&mut pads, 0, 1. / 60.);
                }
                assert_eq!(tick(&mut pads, STAY_LOW, 1. / 60.), Input::DOWN);
            } else {
                press(&mut pads);
                assert_eq!(tick(&mut pads, 0, 0.), 0);
            }
            pads.event(0, PadEvent::Unplugged);
            let expected = if by_key { Input::DOWN } else { 0 };
            for _ in 0..3 {
                assert_eq!(tick(&mut pads, 0, 1. / 60.), expected);
            }
        }
    }

    #[test]
    fn unplugging_and_lost_focus_release_everything() {
        for lost_focus in [false, true] {
            let (mut s, mut play) = (Session::arena(42), Play::default());
            let mut pads = Pads::default();
            let buttons = [
                PadButton::LeftStick,
                PadButton::Right,
                PadButton::RightTrigger,
                PadButton::RightBumper,
            ];
            for button in buttons {
                pads.event(0, PadEvent::Button(button, true));
            }
            let mut tick = |pads: &mut Pads, focused| {
                let mut f = frame(&s, 0, 0);
                (f.pad, f.focused) = (pads.frame(), focused);
                play.update(&mut s, 1. / 60., |_| false, f);
                s.game().characters()[0].input.held
            };
            let all = Input::DOWN | Input::RIGHT | Input::ATTACK | Input::SECOND;
            assert_eq!(tick(&mut pads, true), all);
            if !lost_focus {
                pads.event(0, PadEvent::Unplugged);
            }
            assert_eq!(tick(&mut pads, !lost_focus), 0);
            assert_eq!(tick(&mut pads, true), 0, "nothing comes back");
        }
    }

    #[test]
    fn recording_stops_before_paint_and_replay_ignores_live_input() {
        let path = std::env::temp_dir().join(format!("viewer-{}-paint.rec", std::process::id()));
        let path = path.to_str().unwrap();
        let mut options = Options::parse(["--record", path]).unwrap();
        let mut play = Play {
            tape: Tape::open(&mut options).unwrap(),
            ..Play::default()
        };
        let mut s = Session::arena(42);
        let f = frame(&s, Input::RIGHT, Input::RIGHT);
        play.update(&mut s, 2. / 60., |_| false, f);
        let digest = s.game().digest();
        let view = frame(&s, 0, 0).view;
        let mut painter = Painter {
            session: &mut s,
            tape: &mut play.tape,
            brush: &mut Brush::default(),
            enabled: true,
            view,
            dpi: 1.,
            units: 1.,
            clip: None,
        };
        painter.mouse_button_down_event(MouseButton::Left, 40., 50.);
        assert_ne!(s.game().digest(), digest);
        assert_eq!(play.tape.status, "Saved (paint)");
        assert!(Tape::open(&mut options).is_err(), "the name is taken");
        let mut options = Options::parse(["--replay", path]).unwrap();
        for mismatch in [false, true] {
            if mismatch {
                std::fs::write(format!("{path}.digest"), "tick=2 digest=0000000000000000\n")
                    .unwrap();
            }
            let mut replay = Play {
                tape: Tape::open(&mut options).unwrap(),
                ..Play::default()
            };
            let mut s = Session::arena(42);
            for key in [KeyCode::Period, KeyCode::P, KeyCode::N, KeyCode::R] {
                let f = frame(&s, Input::LEFT, Input::LEFT);
                replay.update(&mut s, 4. / 60., |k| k == key, f);
                if key == KeyCode::Period {
                    assert_eq!(s.world().tick(), 1);
                }
            }
            assert!(replay.tape.finished());
            assert_eq!(replay.tape.failed, mismatch);
            assert_eq!(s.game().digest(), digest);
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(format!("{path}.digest")).unwrap();
    }

    /// CI runs this on Windows and Linux.
    #[test]
    fn attack_recording_uses_every_attack_and_matches_its_digests() {
        use game::Action::{Blade, Kick};
        use sim::Material::Alloy;
        let log = include_str!("../../game/tests/fixtures/attacks.rec.digest");
        let mut expected = log.lines();
        let mut game = game::Game::arena(42);
        // One line per tick, so the first one that differs is reported.
        let mut check = |game: &game::Game| {
            let now = format!("tick={} digest={:016x}", game.world().tick(), game.digest());
            assert_eq!(expected.next(), Some(now.as_str()));
        };
        check(&game);
        let route = attack_route();
        // Standing and crouched.
        let (mut pistol, mut scatter, mut blade, mut kick) = ([0; 2], [0; 2], [0; 2], [0; 2]);
        let (mut outfits, mut swaps) = ([0; 2], [0; 2]);
        let (mut cut, mut turned, mut wall_kicks, mut deaths) = (0, 0, 0, 0);
        for input in route {
            let old = game.characters().to_vec();
            let flying = game.flying().to_vec();
            game.step(input);
            check(&game);
            let (was, now) = (old[0], game.characters()[0]);
            let low = usize::from(now.movement.low);
            if now.gun_cooldown > was.gun_cooldown {
                let first = now.gun_cooldown == items::GUNS[0].interval;
                (if first { &mut pistol } else { &mut scatter })[low] += 1;
            }
            swaps[now.hand as usize] += usize::from(now.hand != was.hand);
            outfits[usize::from(now.loadout.outfit)] += 1;
            if now.swing.age == 0 {
                blade[low] += usize::from(now.swing.action == Blade);
                kick[low] += usize::from(now.swing.action == Kick);
            }
            cut += usize::from(now.swing.cut.saturating_sub(was.swing.cut));
            wall_kicks += usize::from(now.swing.wall_kicked && !was.swing.wall_kicked);
            turned += flying
                .iter()
                .zip(game.flying())
                .filter(|(was, now)| {
                    matches!((was, now), (Some(a), Some(b))
                        if a.handled & 1 == 0
                            && b.handled & 1 == 1
                            && a.cell == b.cell
                            && (a.position.0 - b.position.0).abs() < 6 * game::CELL)
                })
                .count();
            deaths += old
                .iter()
                .zip(game.characters())
                .filter(|(was, now)| was.health != 0 && now.health == 0)
                .count();
        }
        assert_eq!((game.world().tick(), expected.next()), (902, None));
        // The player walked through the wall it cut, 6 cells wide and 12 high.
        let wall = (130..154).filter(|&y| game.world().get(148, y).unwrap().material == Alloy);
        assert!(wall.count() <= 12, "the wall still stands");
        for (what, count) in [
            ("pistol", pistol[0]),
            ("low pistol", pistol[1]),
            ("scatter shot", scatter[0]),
            ("low scatter shot", scatter[1]),
            ("swap to the gun", swaps[0]),
            ("swap to the sword", swaps[1]),
            ("Runner", outfits[0]),
            ("Lift rig", outfits[1]),
            ("blade", blade[0]),
            ("low blade", blade[1]),
            ("kick", kick[0]),
            ("low kick", kick[1]),
            ("metal cut", cut),
            ("turned cell", turned),
            ("wall kick", wall_kicks),
            ("death", deaths),
        ] {
            assert!(count > 0, "no {what}");
        }
    }

    #[test]
    fn controller_events_reach_the_game_and_replay_exactly() {
        use gilrs::{Axis, Button, EventType};
        // Codes are opaque and unused. Any real one will do.
        let code: gilrs::ev::Code = Button::South.to_nec().unwrap();
        let down = |b| EventType::ButtonPressed(b, code);
        let up = |b| EventType::ButtonReleased(b, code);
        let axis = |a, v| EventType::AxisChanged(a, v, code);
        let mut script: Vec<(u64, EventType)> = vec![
            (1, axis(Axis::LeftStickX, 1.0)),
            (2, down(Button::LeftThumb)),
            (2, up(Button::LeftThumb)),
            (5, down(Button::LeftThumb)),
            (5, up(Button::LeftThumb)),
            (5, axis(Axis::RightStickX, -0.8)),
            (5, axis(Axis::RightStickY, 0.6)),
            (8, down(Button::RightTrigger2)),
            (12, up(Button::RightTrigger2)),
            (22, down(Button::RightTrigger)),
            (23, up(Button::RightTrigger)),
            (24, down(Button::North)),
            (24, up(Button::North)),
            // During the swap, so the game keeps it.
            (26, down(Button::West)),
            (26, up(Button::West)),
            (51, down(Button::LeftTrigger)),
            (51, up(Button::LeftTrigger)),
            (52, down(Button::East)),
            (52, up(Button::East)),
            (53, down(Button::DPadUp)),
            (53, up(Button::DPadUp)),
            (55, axis(Axis::RightStickX, 0.1)),
            (55, axis(Axis::RightStickY, 0.0)),
            (60, down(Button::LeftTrigger2)),
            (90, EventType::Disconnected),
        ];
        script.reverse();
        let (mut s, mut play) = (Session::arena(42), Play::default());
        let mut pads = Pads::default();
        let mut inputs = vec![];
        let (mut swings, mut shots, mut cooldown) = (vec![], vec![], 0);
        for tick in 1..=100 {
            while script.last().is_some_and(|e| e.0 == tick) {
                pads.event(0, pad_event(script.pop().unwrap().1).unwrap());
            }
            let mut f = frame(&s, 0, 0);
            f.pad = pads.frame();
            play.update(&mut s, 1. / 60., |_| false, f);
            let c = s.game().characters()[0];
            inputs.push(c.input);
            if c.gun_cooldown > cooldown {
                shots.push((tick, c.gun_cooldown));
            }
            cooldown = c.gun_cooldown;
            if c.swing.action != game::Action::Idle && c.swing.age == 0 {
                swings.push((c.swing.action, c.swing.aim));
            }
            match tick {
                // Staying low, then up again with a second press.
                4 => assert!(c.movement.low && c.input.held == Input::RIGHT | Input::DOWN),
                7 => assert!(!c.movement.low && c.input.aim == (-80, -64)),
                20 => assert!(!c.facing_right && c.velocity.0 > 0, "runs backwards"),
                59 => assert!(c.torch),
                80 => assert!(c.movement.jet && c.facing_right && c.aim() == (100, 0)),
                95 => assert_eq!(c.input.held, 0, "unplugged"),
                _ => {}
            }
        }
        assert_eq!(shots, [(8, 12), (22, 30)]);
        assert_eq!(
            swings,
            [
                (game::Action::Blade, (-80, -60)),
                (game::Action::Kick, (-1, 0))
            ]
        );
        let c = s.game().characters()[0];
        assert_eq!((c.hand, c.loadout), (Hand::Sword, Default::default()));
        let mut replay = game::Game::arena(42);
        inputs.iter().for_each(|&input| replay.step(input));
        assert_eq!(replay.digest(), s.game().digest());
    }

    #[test]
    fn a_pad_needs_focus_and_a_still_mouse_does_not_fight_it() {
        let mut s = Session::arena(42);
        let mut play = Play::default();
        let mut pads = Pads::default();
        pads.event(0, PadEvent::Axis(PadAxis::RightX, -1.0));
        pads.event(0, PadEvent::Button(PadButton::RightTrigger, true));
        for (focused, pointer, aim, held) in [
            (false, (200., 100.), (175, -48), 0),
            (true, (200., 100.), (-100, -4), 0),
            (true, (201., 100.), (-100, -4), 0),
            (true, (210., 100.), (185, -48), 0),
            (true, (210., 100.), (-100, -4), 0),
        ] {
            let mut f = frame(&s, 0, 0);
            f.pad = pads.frame();
            (f.focused, f.pointer) = (focused, pointer);
            play.update(&mut s, 1. / 60., |_| false, f);
            let input = s.game().characters()[0].input;
            assert_eq!(
                (input.aim, input.held),
                (aim, held),
                "{focused} {pointer:?}"
            );
        }
    }

    #[test]
    fn unknown_equipment_has_a_header_and_warnings_have_words() {
        let mut player = game::Game::arena(42).characters()[0];
        let text =
            |p: &Character| -> String { equipment(p).into_iter().map(|part| part.0).collect() };
        assert_eq!(
            text(&player),
            "   HP 100   Jet 100/100   Pulse pistol   Runner"
        );
        player.hand = Hand::Sword;
        assert!(text(&player).contains("   Arc blade   Runner"));
        player.loadout.melee = 200;
        assert!(text(&player).contains("   Unknown blade   Runner"));
        player.hand = Hand::Gun;
        player.health = LOW_HEALTH;
        player.energy = 0;
        player.loadout.ranged = 200;
        player.loadout.outfit = 200;
        assert_eq!(
            text(&player),
            "   HP 30 LOW   Jet 0/0 EMPTY   Unknown gun   Unknown outfit"
        );
        player.health = 0;
        assert!(text(&player).contains("HP 0 DEAD"));
    }
}
