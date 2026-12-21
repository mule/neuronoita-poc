//! Loose cells pushed by jets and by bodies landing in liquid.
use crate::{
    CELL, Character, Flying, HEIGHT, WIDTH,
    debris::{cell, lift, scatter},
};
use sim::{Material::*, World};

/// Rows below the feet that the jet reaches.
const REACH: i32 = 10;
/// Sideways launch speed, plus less than JET_SCATTER.
const JET_OUT: i32 = 160;
/// Upward launch speed, plus less than JET_SCATTER. Steeper than 45 degrees,
/// because a grain must rise past its neighbours to leave the surface.
const JET_UP: i32 = 256;
const JET_SCATTER: u64 = 64;
/// From this sideways speed on, the whole jet blows backwards.
const TRAILING: i32 = CELL / 2;
/// 1.5 cells per tick.
const SPLASH_SPEED: i32 = 3 * CELL / 2;
/// The fastest fall, 2.5 cells per tick. A harder push throws no higher.
const SPLASH_MAX: i32 = 5 * CELL / 2;
/// Half of the 24 cells. Two rows from six columns, or deeper in a narrow pool.
const SPLASH_SIDE: i32 = 12;
const SPLASH_COLUMNS: i32 = 6;
const SPLASH_DEPTH: i32 = 4;

/// First row from `top` to before `bottom` that holds neither gas nor nothing.
fn surface(w: &World, x: i32, top: i32, bottom: i32) -> Option<i32> {
    (top..bottom).find(|&y| !matches!(cell(w, x, y).material, Empty | Steam | Plasma))
}

/// Highest upward speed at which a cell lifted from below the body gets past its
/// side before reaching its feet. A cell `covered` columns in must cross those
/// and half its own.
fn clearance(c: &Character, out: i32, (column, row): (i32, i32), covered: i32, across: i32) -> i32 {
    let ((px, py), (vx, vy)) = (c.position, c.velocity);
    let (x, y) = (column * CELL + CELL / 2, row * CELL + CELL / 2 - 1);
    // The rounded-down body jumps a whole cell at a time, so a moving side or
    // sole may be up to a cell ahead of where it is now.
    let sole = if vy > 0 {
        py
    } else {
        py.div_euclid(CELL) * CELL
    };
    let rise = y - sole - HEIGHT * CELL;
    // Positive when that side moves away. The cell moves once before it does.
    let ease = -out * vx;
    let side = if out < 0 {
        x - px + CELL
    } else {
        px + WIDTH * CELL - x
    };
    let way = side + ease.max(0);
    let mut up = rise * (across + ease) / way;
    if ease >= 0 {
        // A side at rest or moving away is at worst where it is now.
        up = up.max(rise * across / (covered * CELL + CELL / 2));
    }
    up - vy.max(0)
}

/// Blow away the top loose cell below each of the six foot columns. Cells leave
/// by the nearer side, or all behind a body moving sideways.
fn jet(w: &mut World, flying: &mut [Option<Flying>], owner: u8, c: &Character) {
    let (x, y) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
    let feet = y + HEIGHT;
    let flip = scatter(w, x as u32, y as u32, 4) & 1 != 0;
    for i in 0..WIDTH {
        // Pair the columns from the outside in, with the first side hashed.
        let mut out = if (i & 1 == 0) != flip { -1 } else { 1 };
        let mut inset = i / 2;
        if c.velocity.0.abs() >= TRAILING && c.velocity.0.signum() == out {
            out = -out;
            inset = WIDTH - 1 - inset;
        }
        let edge = if out < 0 { x } else { x + WIDTH - 1 };
        let mut column = edge - out * inset;
        let Some(mut row) = surface(w, column, feet, feet + REACH) else {
            continue;
        };
        if row == feet {
            // There is no way out from right under the sole. Push away what lies
            // beside the feet instead, unless it is covered or behind metal.
            let beside = edge + out * (inset + 1);
            let metal = |n| cell(w, edge + out * n, feet).material == Alloy;
            if cell(w, column, row).material == Alloy
                || (1..=inset + 1).any(metal)
                || surface(w, beside, feet - 1, feet).is_some()
            {
                continue;
            }
            let Some(next) = surface(w, beside, feet, feet + REACH) else {
                continue;
            };
            (column, row) = (beside, next);
        }
        let source = (column as u32, row as u32);
        let roll = scatter(w, source.0, source.1, 4);
        let across = JET_OUT + (roll % JET_SCATTER) as i32;
        let mut up = JET_UP + ((roll >> 32) % JET_SCATTER) as i32;
        let covered = (edge - column) * out;
        if covered >= 0 {
            up = up.min(clearance(c, out, (column, row), covered, across));
        }
        lift(w, flying, owner, source, (out * across, -up), false);
    }
}

/// Throw the surface beside the body up and outwards. Liquid touching the body
/// stays, so that the body does not enter it a second time next tick.
fn splash(w: &mut World, flying: &mut [Option<Flying>], owner: u8, c: &Character) {
    let (x, y) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
    let feet = y + HEIGHT;
    let wet = |x, y| matches!(cell(w, x, y).material, Coolant | Acid);
    let Some(line) = (y..feet).find(|&y| (x..x + WIDTH).any(|x| wet(x, y))) else {
        return;
    };
    let speed = c.movement.landing_speed.min(SPLASH_MAX);
    let first = (scatter(w, x as u32, y as u32, 5) & 1) as usize;
    let mut columns = [SPLASH_COLUMNS; 2];
    let mut thrown = [0; 2];
    for depth in 0..SPLASH_DEPTH {
        for n in 0..SPLASH_COLUMNS {
            for side in [first, 1 - first] {
                if n >= columns[side] || thrown[side] == SPLASH_SIDE {
                    continue;
                }
                let (out, column) = [(-1, x - 1 - n), (1, x + WIDTH + n)][side];
                // Lifting a cell uncovers the next one for the next round.
                let Some(row) = surface(w, column, line - 2, feet + SPLASH_DEPTH) else {
                    continue;
                };
                match cell(w, column, row).material {
                    Coolant | Acid => {}
                    Alloy if depth == 0 => {
                        // The rim of the pool. Leave what lies beyond it.
                        columns[side] = n;
                        continue;
                    }
                    _ => continue,
                }
                let source = (column as u32, row as u32);
                let roll = scatter(w, source.0, source.1, 5);
                // Inner cells go further out, which opens the crown.
                let inner = SPLASH_COLUMNS - 1 - n;
                let across = speed * (2 + inner) / 32 + (roll % 32) as i32;
                let up = 3 * speed / 8 + ((roll >> 32) % 128) as i32;
                if lift(w, flying, owner, source, (out * across, -up), false) {
                    thrown[side] += 1;
                }
            }
        }
    }
}

/// Apply the jet and the landing of every living character, in ID order. Only
/// dust, coolant and acid move.
pub fn step(world: &mut World, characters: &[Character], flying: &mut [Option<Flying>]) {
    for (owner, c) in characters.iter().enumerate() {
        if c.health == 0 {
            continue;
        }
        if c.movement.jet {
            jet(world, flying, owner as u8, c);
        }
        if c.movement.landing_speed >= SPLASH_SPEED {
            splash(world, flying, owner as u8, c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Loadout, Vector, body, debris};
    use sim::{Cell, Material};

    fn fill(w: &mut World, x: u32, y: u32, width: u32, height: u32, m: Material) {
        for j in y..y + height {
            for i in x..x + width {
                w.set(i, j, Cell::new(m)).unwrap();
            }
        }
    }
    fn count(w: &World, m: Material) -> usize {
        w.cells().iter().filter(|c| c.material == m).count()
    }
    /// A jet at rest with its feet at row 24.
    fn hovering(x: i32) -> Character {
        let mut c = Character::new((x * CELL, 12 * CELL), Loadout::default());
        c.movement.jet = true;
        c
    }
    fn landing(speed: i32) -> Character {
        let mut c = hovering(20);
        c.movement.jet = false;
        c.movement.landing_speed = speed;
        c
    }
    fn sources(f: &[Option<Flying>]) -> Vec<(u32, u32)> {
        let mut all: Vec<_> = f.iter().flatten().map(|f| f.landing).collect();
        all.sort();
        all
    }

    #[test]
    fn exhaust_takes_the_top_loose_cell_of_six_columns_within_ten_rows() {
        for m in [Regolith, Coolant, Acid] {
            for (top, lifted) in [(25, 6), (33, 6), (34, 0)] {
                let mut w = World::new(46, 40, 42).unwrap();
                fill(&mut w, 0, top, 46, 40 - top, m);
                let mut f = vec![None; 32];
                step(&mut w, &[hovering(20)], &mut f);
                let expected: Vec<_> = (20..20 + lifted).map(|x| (x, top)).collect();
                assert_eq!(sources(&f), expected, "{m:?} {top}");
                for f in f.iter().flatten() {
                    assert_eq!(f.velocity.0 < 0, f.landing.0 < 23);
                }
                // No jet, no life, no room: nothing moves.
                let before = w.cells().to_vec();
                let (mut off, mut dead) = (hovering(20), hovering(20));
                off.movement.jet = false;
                dead.health = 0;
                dead.movement.landing_speed = 640;
                step(&mut w, &[off, dead], &mut f);
                step(&mut w, &[hovering(20)], &mut []);
                assert_eq!(w.cells(), before);
            }
        }
    }

    #[test]
    fn exhaust_never_moves_or_passes_metal() {
        let mut w = World::new(46, 40, 42).unwrap();
        fill(&mut w, 0, 28, 46, 1, Alloy);
        fill(&mut w, 0, 29, 46, 11, Regolith);
        let before = w.cells().to_vec();
        let mut f = vec![None; 32];
        for _ in 0..50 {
            step(&mut w, &[hovering(20)], &mut f);
            assert!(f.iter().all(Option::is_none));
        }
        assert_eq!(w.cells(), before);
        // Standing on dust in a shaft, with more behind the thin walls.
        fill(&mut w, 19, 10, 1, 18, Alloy);
        fill(&mut w, 26, 10, 1, 18, Alloy);
        fill(&mut w, 0, 24, 19, 4, Regolith);
        fill(&mut w, 27, 24, 19, 4, Regolith);
        fill(&mut w, 20, 24, 6, 4, Regolith);
        step(&mut w, &[hovering(20)], &mut f);
        assert!(f.iter().all(Option::is_none));
    }

    #[test]
    fn exhaust_at_the_soles_pushes_open_cells_beside_the_feet() {
        let mut w = World::new(46, 40, 42).unwrap();
        fill(&mut w, 0, 24, 46, 16, Regolith);
        let mut f = vec![None; 32];
        step(&mut w, &[hovering(20)], &mut f);
        assert_eq!(sources(&f), [17, 18, 19, 26, 27, 28].map(|x| (x, 24)));
        // Deep in dust there is nowhere to push it.
        let mut w = World::new(46, 40, 42).unwrap();
        fill(&mut w, 0, 20, 46, 20, Regolith);
        let mut f = vec![None; 32];
        step(&mut w, &[hovering(20)], &mut f);
        assert_eq!(sources(&f), []);
    }

    /// Fly at a fixed velocity over a bed and return what was dug out of it.
    fn fly_over(m: Material, gap: u32, v: Vector, seed: u64) -> usize {
        let mut w = World::new(200, 60, seed).unwrap();
        let top = 24 + gap;
        fill(&mut w, 0, top, 200, 56 - top, m);
        fill(&mut w, 0, 56, 200, 4, Alloy);
        let total = count(&w, m);
        let mut c = [hovering(100)];
        c[0].velocity = v;
        let mut f = vec![None; 1024];
        let mut dug = 0;
        for t in 0..60 {
            let old = c[0].position;
            c[0].position = (old.0 + v.0, old.1 + v.1);
            let before = f.iter().flatten().count();
            step(&mut w, &c, &mut f);
            assert!(f.iter().flatten().count() - before <= 6);
            debris::step(&mut w, &c, &mut f);
            let (x, y) = (
                c[0].position.0.div_euclid(CELL),
                c[0].position.1.div_euclid(CELL),
            );
            for f in f.iter().flatten() {
                let (fx, fy) = (f.position.0.div_euclid(CELL), f.position.1.div_euclid(CELL));
                let inside = (x..x + WIDTH).contains(&fx) && (y..y + HEIGHT).contains(&fy);
                assert!(!inside, "{m:?} gap {gap} {v:?} tick {t} {fx},{fy}");
            }
            assert_eq!(count(&w, m) + f.iter().flatten().count(), total);
            assert_eq!(count(&w, Alloy), 800);
            w.step();
            dug = dug.max(
                (top..56)
                    .flat_map(|y| (0..200).map(move |x| (x, y)))
                    .filter(|&(x, y)| w.get(x, y).unwrap().material == Empty)
                    .count(),
            );
        }
        dug
    }

    #[test]
    fn exhaust_clears_loose_cells_without_hitting_its_owner() {
        for m in [Regolith, Coolant] {
            for gap in [1, 2, 3, 5, 9] {
                for vx in [0, 60, -60, 127, 200, -320, 320] {
                    let dug = fly_over(m, gap, (vx, 0), 42);
                    let enough = if gap == 9 { 6 } else { 40 };
                    assert!(dug >= enough, "{m:?} {gap} {vx} {dug}");
                }
            }
            // Coming down fast onto the bed.
            for seed in 0..10 {
                fly_over(m, 9, (0, 30), seed);
            }
        }
    }

    #[test]
    fn exhaust_and_splash_favour_neither_side() {
        // With one free slot, order decides which side loses a cell.
        let mut left = [0; 2];
        let mut push = [0; 2];
        for seed in 0..1000 {
            for (i, c) in [hovering(20), landing(600)].into_iter().enumerate() {
                let mut w = World::new(46, 40, seed).unwrap();
                fill(&mut w, 0, 23 + 3 * (1 - i as u32), 46, 10, Coolant);
                let mut f = vec![None; 1];
                step(&mut w, &[c], &mut f);
                left[i] += u32::from(f[0].unwrap().velocity.0 < 0);
                let mut f = vec![None; 32];
                fill(&mut w, 0, 23 + 3 * (1 - i as u32), 46, 10, Coolant);
                step(&mut w, &[c], &mut f);
                push[i] += f.iter().flatten().map(|f| f.velocity.0).sum::<i32>();
            }
        }
        for i in 0..2 {
            assert!((440..=560).contains(&left[i]), "{left:?}");
            assert!(push[i].abs() < 1000 * 24, "{push:?}");
        }
    }

    #[test]
    fn exhaust_splash_needs_speed_and_takes_24_beside_the_body() {
        for (speed, thrown) in [(0, 0), (383, 0), (384, 24), (640, 24), (4000, 24)] {
            for m in [Coolant, Acid] {
                let mut w = World::new(46, 40, 42).unwrap();
                fill(&mut w, 0, 22, 46, 18, m);
                let mut f = vec![None; 64];
                step(&mut w, &[landing(speed)], &mut f);
                assert_eq!(f.iter().flatten().count(), thrown);
                for f in f.iter().flatten() {
                    let (x, y) = f.landing;
                    assert!((22..24).contains(&y));
                    assert!(
                        (14..20).contains(&x) && f.velocity.0 < 0
                            || (26..32).contains(&x) && f.velocity.0 > 0
                    );
                    assert!((-640..0).contains(&f.velocity.1));
                }
            }
        }
        // Dust makes no splash. A rim ends it, and a full pool of slots is safe.
        let mut w = World::new(46, 40, 42).unwrap();
        fill(&mut w, 0, 22, 46, 18, Coolant);
        fill(&mut w, 17, 18, 1, 22, Alloy);
        fill(&mut w, 26, 22, 20, 1, Regolith);
        let mut f = vec![None; 64];
        step(&mut w, &[landing(640)], &mut f);
        assert!(!f.is_empty() && sources(&f).iter().all(|&(x, _)| x == 18 || x == 19));
        let mut f = vec![None; 5];
        step(&mut w, &[landing(640)], &mut f);
        assert!(f.iter().flatten().count() <= 5);
    }

    #[test]
    fn exhaust_splashes_once_per_fast_entry() {
        for seed in 0..2 {
            for pool in [6, 8, 60] {
                for drop in [1, 9, 14, 20, 60] {
                    for shift in 0..2 {
                        let mut w = World::new(80, 140, seed).unwrap();
                        fill(&mut w, 0, 90, 80, 50, Alloy);
                        let left = 40 - pool / 2;
                        fill(&mut w, left, 90, pool, 5, Empty);
                        fill(&mut w, left, 95, pool, 40, Coolant);
                        let start = (37 * CELL, (95 - drop - HEIGHT) * CELL + shift * 77);
                        let mut c = [Character::new(start, Loadout::default())];
                        let mut f = vec![None; 256];
                        let (mut entries, mut speed, mut thrown) = (0, 0, 0);
                        for _ in 0..150 {
                            body::step(&w, &mut c[0]);
                            let landing = c[0].movement.landing_speed;
                            speed = speed.max(landing);
                            entries += u32::from(landing >= SPLASH_SPEED);
                            let before = f.iter().flatten().count();
                            step(&mut w, &c, &mut f);
                            thrown += f.iter().flatten().count() - before;
                            debris::step(&mut w, &c, &mut f);
                            w.step();
                        }
                        let fast = speed >= 384;
                        let at = format!("pool {pool} drop {drop} speed {speed}");
                        assert_eq!(entries, u32::from(fast), "{at}");
                        assert_eq!(thrown > 0, fast && pool > 6, "{at}");
                        assert!(thrown <= 24);
                        assert_eq!(count(&w, Coolant), pool as usize * 40, "{at}");
                    }
                }
            }
        }
    }

    #[test]
    fn exhaust_reaches_the_pile_through_the_controls() {
        let mut g = crate::Game::arena(42);
        let pile = |g: &crate::Game| {
            let w = g.world();
            (47..82)
                .map(|x| {
                    (130..154)
                        .filter(|&y| w.get(x, y).unwrap().material == Regolith)
                        .count()
                })
                .sum::<usize>()
        };
        let before = pile(&g);
        for t in 0..90 {
            let up = t == 5 || t > 8 && g.characters()[0].position.1 > 119 * CELL;
            let held = Input::RIGHT | if up { Input::JUMP } else { 0 };
            g.step(Input { held, aim: (9, 0) });
        }
        assert!(pile(&g) + 40 < before, "{before} {}", pile(&g));
    }
}
