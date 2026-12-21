//! Measure simulation only. Run with cargo run --release -p sim --example baseline.
use sim::{Cell, Material::*, World};
use std::{hint::black_box, time::Instant};

const STEPS: usize = 120;
const BATCHES: usize = 5;

fn scene(active: bool) -> World {
    if active {
        return sim::scene::stress(42);
    }
    let mut world = World::new(512, 288, 42).unwrap();
    for y in 143..world.height() {
        let material = match y {
            143..=214 => Coolant,
            287 => Alloy,
            _ => Regolith,
        };
        for x in 0..world.width() {
            world.set(x, y, Cell::new(material)).unwrap();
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

#[test]
fn scenes_keep_their_workload_for_a_full_batch() {
    let mut quiet = scene(false);
    let initial = quiet.cells().to_vec();
    assert!(initial.iter().any(|c| c.material == Coolant));
    let mut active = scene(true);
    let alloy_count = |w: &World| w.cells().iter().filter(|c| c.material == Alloy).count();
    for tick in 1..=STEPS {
        quiet.step();
        assert!(quiet.cells() == initial);
        let before = alloy_count(&active);
        let previous = active.cells().to_vec();
        active.step();
        // New dust without dust directly above must have slid diagonally.
        let width = active.width() as usize;
        assert!(
            active
                .cells()
                .iter()
                .enumerate()
                .skip(width)
                .any(|(i, c)| c.material == Regolith
                    && previous[i].material == Empty
                    && previous[i - width].material != Regolith),
            "no diagonal on step {tick}"
        );
        assert!(alloy_count(&active) < before, "no corrosion on step {tick}");
        assert!(
            previous
                .iter()
                .zip(active.cells())
                .any(|(old, new)| old.material == Empty && new.material == Steam),
            "no steam moved into empty space on step {tick}"
        );
    }
    // Seed 42, tick 120, measured before extracting the shared scenes.
    assert_eq!(sim::digest(&quiet), 0x6c020e7e0bb807d6);
    assert_eq!(sim::digest(&active), 0x81e10fcc774480f1);
}
