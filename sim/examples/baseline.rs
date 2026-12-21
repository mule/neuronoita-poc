//! Measure simulation only. Run with cargo run --release -p sim --example baseline.
use sim::{Cell, Material::*, World};
use std::{hint::black_box, time::Instant};

const STEPS: usize = 120;
const BATCHES: usize = 5;

fn scene(active: bool) -> World {
    let mut world = World::new(512, 288, 42).unwrap();
    let mut state = world.seed();
    for y in 0..world.height() {
        for x in 0..world.width() {
            let material = if y == 287 {
                Alloy
            } else if active {
                // Use the high four bits of a wrapping LCG for a repeatable mixture.
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                match state >> 60 {
                    0..=2 => Alloy,
                    3..=4 => Regolith,
                    5..=6 => Coolant,
                    7..=8 => Acid,
                    9 => Plasma,
                    10 => Steam,
                    _ => continue,
                }
            } else {
                match y {
                    0..=142 => continue,
                    143..=214 => Coolant,
                    _ => Regolith,
                }
            };
            let mut cell = Cell::new(material);
            if matches!(material, Steam | Plasma) {
                cell.life = 200;
            }
            world.set(x, y, cell).unwrap();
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
        assert!(active.cells().iter().any(|c| c.material == Steam));
    }
}
