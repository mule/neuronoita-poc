//! Measure simulation only. Run with cargo run --release -p sim --example baseline.
use sim::{Cell, Material::*, World};
use std::{hint::black_box, time::Instant};

const STEPS: usize = 120;
const BATCHES: usize = 5;

fn scene(active: bool) -> World {
    let mut world = World::new(512, 288, 42).unwrap();
    for x in 0..world.width() {
        world.set(x, 287, Cell::new(Alloy)).unwrap();
        if active {
            for y in 0..144 {
                let material = match (x + 3 * y) % 6 {
                    0 => Regolith,
                    1 => Coolant,
                    2 => Acid,
                    _ => continue,
                };
                world.set(x, y, Cell::new(material)).unwrap();
            }
        }
    }
    world
}

fn main() {
    for (name, active) in [("quiet", false), ("active", true)] {
        let mut samples = Vec::with_capacity(STEPS * BATCHES);
        // Reset between batches so the active scene never fully settles.
        for batch in 0..=BATCHES {
            let mut world = scene(active);
            for _ in 0..STEPS {
                let start = Instant::now();
                world.step();
                let elapsed = start.elapsed();
                black_box(world.cells());
                if batch != 0 {
                    samples.push(elapsed);
                }
            }
        }
        samples.sort_unstable();
        let ms = |percent: usize| {
            samples[(samples.len() * percent).div_ceil(100) - 1].as_secs_f64() * 1000.
        };
        println!(
            "{name} n={} median={:.3} ms p95={:.3} ms",
            samples.len(),
            ms(50),
            ms(95)
        );
    }
}
