#![forbid(unsafe_code)]

mod cli;

use cli::Options;
use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;
use sim::scene;
use std::time::{Duration, Instant};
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

fn draw(session: &Session, texture: &Texture2D) {
    const HEADER: f32 = 36.0;
    let world = session.world();
    let view = Viewport::fit(world, screen_width(), (screen_height() - HEADER).max(0.0));
    clear_background(BLACK);
    draw_texture_ex(
        texture,
        view.x,
        HEADER + view.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(view.width, view.height)),
            ..Default::default()
        },
    );
    let state = if session.paused() {
        "Paused"
    } else {
        "Running"
    };
    let status = format!(
        "{state}    Seed {}    Tick {}    {} FPS",
        world.seed(),
        world.tick(),
        get_fps()
    );
    draw_text(&status, 12.0, 25.0, 24.0, WHITE);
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
        rgba(session.world(), &mut image.bytes).expect("image matches scene dimensions");
        let cost = cpu.elapsed();
        texture.update(&image);
        draw(&session, &texture);
        if options.frames == Some(frame) && std::env::var_os("VIEWER_CHECK_IMAGE").is_some() {
            // Read the actual framebuffer. Bars and status alone cannot pass.
            let screen = get_screen_data();
            let pixels = screen.bytes.chunks_exact(4);
            assert!(
                pixels.clone().any(|p| p[2] > 200 && p[0] < 40)
                    && pixels.clone().any(|p| p[2] < 50),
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
