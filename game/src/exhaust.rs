//! Loose cells pushed by jets and by bodies landing in liquid.
use crate::{
    CELL, Character, Flying, WIDTH,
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
    let rise = y - sole - c.height() * CELL;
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
    let feet = y + c.height();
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
            if (-inset..=inset + 1).any(metal) || surface(w, beside, feet - 1, feet).is_some() {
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
/// stays if it can, so that the body does not enter it a second time next tick.
fn splash(w: &mut World, flying: &mut [Option<Flying>], owner: u8, c: &Character) {
    let (x, y) = (c.position.0.div_euclid(CELL), c.position.1.div_euclid(CELL));
    let feet = y + c.height();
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
                let inner = SPLASH_COLUMNS - 1 - n;
                if throw(w, flying, owner, (column, row), out * (2 + inner), speed) {
                    thrown[side] += 1;
                }
            }
        }
    }
    if thrown == [0; 2] {
        splash_below(w, flying, owner, (x, y), feet, speed);
    }
}

/// Throw one splash cell. Inner cells go further out, which opens the crown.
fn throw(
    w: &mut World,
    flying: &mut [Option<Flying>],
    owner: u8,
    (x, y): (i32, i32),
    out: i32,
    speed: i32,
) -> bool {
    let source = (x as u32, y as u32);
    let roll = scatter(w, source.0, source.1, 5);
    let across = speed * out.abs() / 32 + (roll % 32) as i32;
    let up = 3 * speed / 8 + ((roll >> 32) % 128) as i32;
    lift(
        w,
        flying,
        owner,
        source,
        (out.signum() * across, -up),
        false,
    )
}

/// With no liquid beside the body, as in a pool of its own width, throw up to
/// two rows from its own columns. They pass through their owner. The touched
/// column with the deepest unbroken liquid stays whole, which usually keeps the
/// body wet. If it still sinks into a gap, the body lands and splashes again.
fn splash_below(
    w: &mut World,
    flying: &mut [Option<Flying>],
    owner: u8,
    (x, y): (i32, i32),
    feet: i32,
    speed: i32,
) {
    let first = (scatter(w, x as u32, y as u32, 5) & 1) as usize;
    let sides = [first, 1 - first];
    let column = |side: usize, inset: i32| [x + inset, x + WIDTH - 1 - inset][side];
    let wet = |w: &World, x, y| matches!(cell(w, x, y).material, Coolant | Acid);
    let depth = |x: i32| {
        (y..feet)
            .find(|&y| wet(w, x, y))
            .map_or(0, |top| (top..).take_while(|&y| wet(w, x, y)).count())
    };
    // The last of equals wins, which is nearest the middle.
    let kept = (0..WIDTH / 2)
        .flat_map(|inset| [1 - first, first].map(|side| column(side, inset)))
        .max_by_key(|&x| depth(x));
    for _ in 0..2 {
        for inset in 0..WIDTH / 2 {
            for side in sides {
                let x = column(side, inset);
                if Some(x) == kept {
                    continue;
                }
                if let Some(row) = surface(w, x, y, feet + SPLASH_DEPTH)
                    && wet(w, x, row)
                {
                    let out = [-1, 1][side] * (2 + inset);
                    throw(w, flying, owner, (x, row), out, speed);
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
    use crate::{HEIGHT, Input, LOW, Loadout, Vector, body, debris};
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
    fn exhaust_does_not_reach_past_metal_under_the_body() {
        for (metal, dust, beside) in [(20..22, 22, 17), (24..26, 23, 28)] {
            let mut w = World::new(46, 40, 42).unwrap();
            fill(&mut w, dust, 24, 1, 1, Regolith);
            fill(&mut w, beside, 24, 1, 1, Regolith);
            let mut f = vec![None; 32];
            step(&mut w, &[hovering(20)], &mut f);
            assert_eq!(sources(&f), [(beside, 24)]);
            let mut w = World::new(46, 40, 42).unwrap();
            fill(&mut w, metal.start, 24, 2, 1, Alloy);
            fill(&mut w, dust, 24, 1, 1, Regolith);
            fill(&mut w, beside, 24, 1, 1, Regolith);
            let mut f = vec![None; 32];
            step(&mut w, &[hovering(20)], &mut f);
            assert_eq!(sources(&f), []);
        }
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
                        let (mut entries, mut speed, mut thrown, mut splashes) = (0, 0, 0, 0);
                        for _ in 0..150 {
                            body::step(&w, &mut c[0]);
                            let landing = c[0].movement.landing_speed;
                            speed = speed.max(landing);
                            entries += u32::from(landing >= SPLASH_SPEED);
                            let before = f.iter().flatten().count();
                            step(&mut w, &c, &mut f);
                            let now = f.iter().flatten().count() - before;
                            thrown += now;
                            splashes += u32::from(now > 0);
                            debris::step(&mut w, &c, &mut f);
                            w.step();
                        }
                        let fast = speed >= 384;
                        let at = format!("pool {pool} drop {drop} speed {speed}");
                        assert_eq!(entries, u32::from(fast), "{at}");
                        assert_eq!(thrown > 0, fast, "{at}");
                        assert_eq!(splashes, u32::from(fast), "{at}");
                        assert!(thrown <= 24);
                        assert_eq!(count(&w, Coolant), pool as usize * 40, "{at}");
                    }
                }
            }
        }
    }

    #[test]
    fn exhaust_splashes_once_in_a_pool_as_wide_as_the_body() {
        let (mut left, mut push) = (0, 0);
        for seed in 0..600 {
            for speed in [382, 383, 384, 640] {
                let mut w = World::new(40, 40, seed).unwrap();
                let m = if seed % 2 == 0 { Coolant } else { Acid };
                fill(&mut w, 0, 22, 40, 18, Alloy);
                // A flat surface, then uneven ones.
                for x in 17..23 {
                    let r = if seed < 100 {
                        0
                    } else {
                        scatter(&w, x, 0, 9) as u32 % 3
                    };
                    fill(&mut w, x, 22, 1, 18, Empty);
                    fill(&mut w, x, 22 + r, 1, 14 - r, m);
                    fill(&mut w, x, 36, 1, 4, Regolith);
                }
                let mut c = [Character::new(
                    (17 * CELL + CELL / 2, 10 * CELL),
                    Loadout::default(),
                )];
                c[0].velocity.1 = speed - crate::GRAVITY;
                let mut f = vec![None; 64];
                let (mut entries, mut splashes, mut fast) = (0, 0, false);
                for _ in 0..60 {
                    body::step(&w, &mut c[0]);
                    let landing = c[0].movement.landing_speed;
                    entries += u32::from(landing > 0);
                    fast |= landing >= SPLASH_SPEED;
                    let before = f.iter().flatten().count();
                    let total = count(&w, m) + before;
                    step(&mut w, &c, &mut f);
                    let thrown = f.iter().flatten().count() - before;
                    assert!(thrown <= 10);
                    if thrown > 0 {
                        splashes += 1;
                        for f in f.iter().flatten() {
                            left += i32::from(f.velocity.0 < 0);
                            push += f.velocity.0.signum();
                        }
                    }
                    debris::step(&mut w, &c, &mut f);
                    assert_eq!(count(&w, m) + f.iter().flatten().count(), total);
                    w.step();
                }
                let at = format!("seed {seed} speed {speed}");
                assert_eq!((entries, splashes), (1, u32::from(fast)), "{at}");
                if seed < 100 {
                    assert_eq!(fast, speed >= 384, "{at}");
                }
            }
        }
        assert!(push.abs() * 20 < left, "{left} {push}");
    }

    #[test]
    fn exhaust_splashes_from_a_crest_above_a_buried_gap() {
        for speed in [384, 512, 640] {
            for m in [Coolant, Acid] {
                for outfit in 0..2 {
                    let mut w = World::new(40, 40, 42).unwrap();
                    fill(&mut w, 0, 22, 40, 18, Alloy);
                    fill(&mut w, 17, 22, 6, 18, Empty);
                    fill(&mut w, 17, 24, 6, 13, m);
                    fill(&mut w, 17, 37, 6, 3, Regolith);
                    fill(&mut w, 19, 22, 1, 2, m);
                    fill(&mut w, 19, 30, 1, 1, Empty);
                    let loadout = Loadout {
                        outfit,
                        ..Loadout::default()
                    };
                    let mut c = [Character::new((17 * CELL + CELL / 2, 10 * CELL), loadout)];
                    c[0].velocity.1 = speed - crate::GRAVITY;
                    let mut f = vec![None; 128];
                    let mut throws = vec![];
                    for _ in 0..90 {
                        body::step(&w, &mut c[0]);
                        let before = f.iter().flatten().count();
                        let total = count(&w, m) + before;
                        step(&mut w, &c, &mut f);
                        let now = f.iter().flatten().count();
                        if now > before {
                            throws.push(now - before);
                        }
                        debris::step(&mut w, &c, &mut f);
                        assert_eq!(count(&w, m) + f.iter().flatten().count(), total);
                        w.step();
                    }
                    assert_eq!(throws, [10], "{m:?} {speed} {outfit}");
                }
            }
        }
    }

    #[test]
    fn exhaust_splash_below_keeps_the_touched_column_nearest_the_middle() {
        for (touched, kept) in [
            (&[20][..], 20),
            (&[20, 24], 24),
            (&[20, 22], 22),
            (&[23, 25], 23),
        ] {
            let mut w = World::new(46, 40, 42).unwrap();
            fill(&mut w, 0, 22, 46, 18, Alloy);
            fill(&mut w, 20, 22, 6, 2, Empty);
            fill(&mut w, 20, 24, 6, 16, Coolant);
            for &x in touched {
                fill(&mut w, x, 23, 1, 1, Coolant);
            }
            let mut f = vec![None; 32];
            step(&mut w, &[landing(640)], &mut f);
            assert_eq!(f.iter().flatten().count(), 10);
            assert!(sources(&f).iter().all(|&(x, _)| x != kept));
        }
        // A lone falling drop has nothing to throw.
        let mut w = World::new(46, 40, 42).unwrap();
        fill(&mut w, 22, 23, 1, 1, Coolant);
        let mut f = vec![None; 32];
        step(&mut w, &[landing(640)], &mut f);
        assert_eq!(sources(&f), []);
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

    /// The splash and the jet work from the feet, so a crouching body and a
    /// standing one on the same feet lift cells from the same rows. Which side
    /// goes first is hashed from the top of the body, so columns may differ.
    #[test]
    fn a_low_body_splashes_and_blows_from_its_own_feet() {
        for jet in [false, true] {
            for width in [46, 6] {
                let lifted = |low: bool| {
                    let mut w = World::new(46, 40, 42).unwrap();
                    fill(&mut w, 0, 23, 46, 17, Alloy);
                    let left = if width == 6 { 20 } else { 0 };
                    fill(
                        &mut w,
                        left,
                        23,
                        width,
                        17,
                        if jet { Empty } else { Coolant },
                    );
                    fill(&mut w, left, 26, width, 14, Coolant);
                    let mut c = if jet { hovering(20) } else { landing(600) };
                    if low {
                        c.movement.low = true;
                        c.position.1 += (HEIGHT - LOW) * CELL;
                    }
                    let mut f = vec![None; 64];
                    step(&mut w, &[c], &mut f);
                    let mut rows: Vec<_> = sources(&f).iter().map(|&(_, y)| y).collect();
                    rows.sort();
                    rows
                };
                let standing = lifted(false);
                assert!(!standing.is_empty(), "jet {jet} width {width}");
                assert_eq!(lifted(true), standing, "jet {jet} width {width}");
            }
        }
    }

    /// Crouched off a ledge into a pool: one splash, then a standing swimmer.
    #[test]
    fn a_crouching_fall_splashes_once_and_no_jet_blows_in_a_gap() {
        let mut w = World::new(80, 80, 42).unwrap();
        fill(&mut w, 0, 60, 80, 20, Coolant);
        let mut c = [Character::new((20 * CELL, 20 * CELL), Loadout::default())];
        c[0].movement.low = true;
        c[0].input.held = Input::DOWN;
        let mut f = vec![None; 64];
        let mut splashes = 0;
        for _ in 0..60 {
            body::step(&w, &mut c[0]);
            splashes += u32::from(c[0].movement.landing_speed >= SPLASH_SPEED);
            step(&mut w, &c, &mut f);
        }
        assert_eq!((splashes, f.iter().flatten().count()), (1, 24));
        assert!(c[0].movement.submerged && !c[0].movement.low);

        // Lying dust under a crouching body in a gap stays where it is.
        let mut w = World::new(80, 40, 42).unwrap();
        fill(&mut w, 0, 30, 80, 10, Regolith);
        fill(&mut w, 0, 20, 80, 2, Alloy);
        let mut c = [Character::new((20 * CELL, 23 * CELL), Loadout::default())];
        c[0].movement.low = true;
        let mut f = vec![None; 64];
        for t in 0..60 {
            c[0].pressed = if t == 0 { Input::JUMP } else { 0 };
            c[0].input.held = Input::JUMP;
            body::step(&w, &mut c[0]);
            step(&mut w, &c, &mut f);
        }
        assert!(c[0].movement.low && f.iter().all(Option::is_none));
        assert_eq!(count(&w, Regolith), 800);
    }
}
