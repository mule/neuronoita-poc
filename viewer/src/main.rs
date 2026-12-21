#![forbid(unsafe_code)]

mod cli;

use cli::Options;
use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::miniquad::{EventHandler, KeyMods};
use macroquad::prelude::*;
use sim::{Material, World, scene};
use std::time::{Duration, Instant};
use viewer::brush::paint;
use viewer::frame::{Viewport, rgba};
use viewer::session::{Control, Session};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let Some(options) = Options::parse(args.iter().map(|arg| arg.to_str().unwrap_or_default()))
    else {
        eprintln!(
            "Usage: viewer [--seed <u64>] [--scene chamber|stress] [--frames <positive integer>]"
        );
        std::process::exit(2);
    };
    let config = Conf {
        window_title: "NeuroNoita".into(),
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
    macroquad::Window::from_config(config, run(options));
}

fn update(
    session: &mut Session,
    seconds: f64,
    pressed: impl Fn(KeyCode) -> bool,
    cycle: bool,
) -> u64 {
    // The elapsed interval belongs to the state before this frame's input.
    let elapsed = if session.paused() { 0.0 } else { seconds };
    for (key, action) in [
        (KeyCode::R, Control::Reset),
        (KeyCode::N, Control::NextSeed),
        (KeyCode::Space, Control::TogglePause),
        (KeyCode::Period, Control::Step),
    ] {
        if pressed(key) {
            session.control(action);
        }
    }
    let ticks = session.advance(elapsed);
    if cycle && session.world().tick() >= 120 {
        // Preserve the clock fraction and carry any ticks past the boundary
        // into the new batch, even on a multi-tick frame.
        let mut fresh = scene::stress(session.world().seed());
        for _ in 120..session.world().tick() {
            fresh.step();
        }
        *session.world_mut() = fresh;
    }
    ticks.discarded
}

#[derive(Default)]
struct Timings {
    cpu: Vec<Duration>,
    intervals: Vec<Duration>,
    discarded: u64,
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
            samples[(95 * n).div_ceil(100) - 1].as_secs_f64() * 1000.0
        };
        println!("Frames: {frames} ({n} measured)");
        println!("Ticks + RGBA p95: {:.3} ms", p95(&mut self.cpu));
        println!("Frame interval p95: {:.3} ms", p95(&mut self.intervals));
        println!(
            "Frames >25 ms: {slow}/{n} ({:.3}%)",
            100.0 * slow as f64 / n as f64
        );
        println!("Discarded ticks: {}", self.discarded);
    }
}

const HEADER: f32 = 36.0;
const MATERIALS: [(KeyCode, Material, &str); 7] = [
    (KeyCode::Key0, Material::Empty, "Empty"),
    (KeyCode::Key1, Material::Alloy, "Hull Alloy"),
    (KeyCode::Key2, Material::Regolith, "Regolith"),
    (KeyCode::Key3, Material::Coolant, "Coolant"),
    (KeyCode::Key4, Material::Plasma, "Plasma"),
    (KeyCode::Key5, Material::Acid, "Nano-Acid"),
    (KeyCode::Key6, Material::Steam, "Steam"),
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
    world: &'a mut World,
    view: Viewport,
    dpi: f32,
    units: f32,
}

impl Painter<'_> {
    fn sample(&mut self, x: f32, y: f32) {
        let b = &mut self.brush;
        let cell = if b.down {
            self.view.cell(self.world, x, y)
        } else {
            None
        };
        if let Some(to) = cell {
            paint(self.world, b.last.unwrap_or(to), to, b.material, b.radius);
        }
        b.last = cell;
    }
}

impl EventHandler for Painter<'_> {
    fn update(&mut self) {}
    fn draw(&mut self) {}
    fn key_down_event(&mut self, key: KeyCode, _: KeyMods, repeat: bool) {
        if !repeat && let Some(&(_, material, _)) = MATERIALS.iter().find(|m| m.0 == key) {
            self.brush.material = material;
        }
    }
    // Some injected digit keys arrive as characters without a scan code.
    fn char_event(&mut self, ch: char, _: KeyMods, repeat: bool) {
        if !repeat && let '0'..='6' = ch {
            self.brush.material = MATERIALS[ch as usize - '0' as usize].1;
        }
    }

    fn mouse_wheel_event(&mut self, _: f32, y: f32) {
        self.brush.scroll(y, self.units);
    }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.sample(x / self.dpi, y / self.dpi);
    }
    fn mouse_button_down_event(&mut self, button: MouseButton, x: f32, y: f32) {
        if button == MouseButton::Left {
            self.brush.down = true;
            self.brush.last = None;
            self.mouse_motion_event(x, y);
        }
    }
    fn mouse_button_up_event(&mut self, button: MouseButton, _: f32, _: f32) {
        if button == MouseButton::Left {
            self.brush.down = false;
            self.brush.last = None;
        }
    }
}

fn draw(session: &Session, texture: &Texture2D, view: Viewport, brush: &Brush, interactive: bool) {
    let world = session.world();
    clear_background(BLACK);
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
    let (mx, my) = mouse_position();
    if interactive && let Some((x, y)) = view.cell(world, mx, my) {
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
    let state = if session.paused() {
        "Paused"
    } else {
        "Running"
    };
    let status = format!(
        "{state}   Seed {}   Tick {}   {} FPS   {}   Radius {}",
        world.seed(),
        world.tick(),
        get_fps(),
        MATERIALS[brush.material as usize].2,
        brush.radius
    );
    let width = measure_text(&status, None, 24, 1.0).width;
    let scale = ((screen_width() - 24.0) / width).clamp(0.0, 1.0);
    if scale > 0.0 {
        draw_text_ex(
            &status,
            12.0,
            25.0,
            TextParams {
                font_size: 24,
                font_scale: scale,
                ..Default::default()
            },
        );
    }
}

async fn run(options: Options) {
    let scene = if options.stress {
        scene::stress
    } else {
        scene::chamber
    };
    let mut session = Session::new(scene, options.seed);
    let world = session.world();
    let mut image = Image::gen_image_color(world.width() as u16, world.height() as u16, BLACK);
    let texture = Texture2D::from_image(&image);
    texture.set_filter(FilterMode::Nearest);
    let mut timings = Timings::default();
    let mut brush = Brush::default();
    let subscriber = options.frames.is_none().then(register_input_subscriber);
    let units = wheel_units();
    let mut start = Instant::now();
    let mut elapsed = Duration::ZERO;
    for frame in 1.. {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        // Macroquad excludes OS auto-repeat from is_key_pressed.
        let cpu = Instant::now();
        let discarded = update(
            &mut session,
            elapsed.as_secs_f64(),
            is_key_pressed,
            options.stress && options.frames.is_some(),
        );
        let mut view = Viewport::fit(
            session.world(),
            screen_width(),
            (screen_height() - HEADER).max(0.0),
        );
        view.y += HEADER;
        if let Some(id) = subscriber {
            let mut painter = Painter {
                brush: &mut brush,
                world: session.world_mut(),
                view,
                dpi: macroquad::miniquad::window::dpi_scale(),
                units,
            };
            repeat_all_miniquad_input(&mut painter, id);
            // Also pour on stationary frames and honour window leave events.
            painter.brush.down = is_mouse_button_down(MouseButton::Left);
            let (x, y) = mouse_position();
            painter.sample(x, y);
        }
        rgba(session.world(), &mut image.bytes).expect("image matches scene dimensions");
        let cost = cpu.elapsed();
        texture.update(&image);
        draw(&session, &texture, view, &brush, subscriber.is_some());
        if options.frames == Some(frame) && std::env::var_os("VIEWER_CHECK_IMAGE").is_some() {
            // Read the actual framebuffer. Bars and status alone cannot pass.
            let screen = get_screen_data();
            let (pixels, _) = screen.bytes.as_chunks::<4>();
            assert!(
                pixels.iter().any(|p| p[2] > 200 && p[0] < 40) && pixels.iter().any(|p| p[2] < 50),
                "blank chamber"
            );
            println!("Chamber visible at frame {frame}");
        }
        next_frame().await;
        let now = Instant::now();
        elapsed = now - start;
        start = now;
        if let Some(limit) = options.frames {
            if limit <= 120 || frame > 120 {
                timings.cpu.push(cost);
                timings.intervals.push(elapsed);
                timings.discarded += discarded;
            }
            if frame == limit {
                timings.report(frame);
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let mut world = World::new(9, 3, 42).unwrap();
        let view = Viewport::fit(&world, 9.0, 5.0);
        let mut brush = Brush {
            radius: 0,
            ..Brush::default()
        };
        let mut p = Painter {
            world: &mut world,
            brush: &mut brush,
            view,
            dpi: 1.0,
            units: 1.0,
        };
        for (i, (key, _, _)) in MATERIALS.iter().enumerate() {
            p.key_down_event(*key, KeyMods::default(), false);
            assert_eq!(p.brush.material as usize, i);
        }
        p.char_event('2', KeyMods::default(), false);
        p.mouse_button_down_event(MouseButton::Left, 4.0, 0.0);
        assert!(
            p.world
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
                p.world.get(x, 0).unwrap().material == Material::Regolith,
                x % 4 == 0
            );
        }
        p.world.step();
        p.sample(8.0, 1.0);
        for y in 0..=1 {
            assert_eq!(p.world.get(8, y).unwrap().material, Material::Regolith);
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
        for key in [Some(KeyCode::Period), None, Some(KeyCode::Space)] {
            assert_eq!(update(&mut session, 1.0, |k| Some(k) == key, false), 0);
            assert_eq!(session.world().tick(), 1);
        }
        assert!(!session.paused());
        update(&mut session, 1.0 / 60.0, |_| false, false);
        assert_eq!(session.world().tick(), 2);
    }
}
