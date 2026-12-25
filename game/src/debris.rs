//! Loose cells in flight. Every cell is either in the grid or in one slot.
use crate::{CELL, Character, Flying, GRAVITY, Vector, WIDTH};
use sim::{Cell, Material::*, World};

/// Rows or columns a blocked landing may move per tick.
const SEARCH: i32 = 3;
/// Cells within SEARCH steps of a landing, itself included.
const NEARBY: usize = (2 * SEARCH * (SEARCH + 1) + 1) as usize;

/// The sim's SplitMix64 choice at site y * width + x for the current tick.
/// Sim uses streams 0 to 2. Stream 3 orders and moves blocked landings, 4
/// orders and scatters exhaust, 5 does so for splashes.
pub(crate) fn scatter(w: &World, x: u32, y: u32, stream: u64) -> u64 {
    let site = u64::from(y) * u64::from(w.width()) + u64::from(x);
    let mut h = w
        .seed()
        .wrapping_add(w.tick().wrapping_mul(0x9e3779b97f4a7c15))
        .wrapping_add(site.wrapping_mul(0xd1b54a32d192ed03))
        .wrapping_add(stream.wrapping_mul(0x94d049bb133111eb));
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
    h ^ (h >> 31)
}

/// Coordinates outside the grid behave like metal.
pub(crate) fn cell(w: &World, x: i32, y: i32) -> Cell {
    // A negative coordinate wraps to one beyond any grid.
    w.get(x as u32, y as u32).unwrap_or(Cell::new(Alloy))
}

/// Move one dust, coolant or acid cell from the grid into the first free slot.
/// With `cut`, metal is taken too and becomes dust. Everything else about the
/// cell is kept. Gas, empty space, a source outside the grid and a full pool
/// return false and change nothing.
///
/// The cell starts at the centre of its source and moves in the next [`step`].
/// It hits whatever is still in the grid by then, so lift a whole group before
/// stepping. Owner is a character index, source is in cells and velocity in
/// 1/256 cells per tick.
pub fn lift(
    world: &mut World,
    flying: &mut [Option<Flying>],
    owner: u8,
    source: (u32, u32),
    velocity: Vector,
    cut: bool,
) -> bool {
    let (x, y) = source;
    let Some(mut cell) = world.get(x, y) else {
        return false;
    };
    match cell.material {
        Regolith | Coolant | Acid => {}
        Alloy if cut => cell.material = Regolith,
        _ => return false,
    }
    let Some(slot) = flying.iter_mut().find(|slot| slot.is_none()) else {
        return false;
    };
    world.set(x, y, Cell::default());
    *slot = Some(Flying {
        owner,
        cell,
        position: centre(source),
        velocity,
        landing: source,
        stopped: false,
        handled: 0,
    });
    true
}

fn centre((x, y): (u32, u32)) -> Vector {
    (x as i32 * CELL + CELL / 2, y as i32 * CELL + CELL / 2)
}

/// True inside a living character other than the owner.
fn strikes(characters: &[Character], owner: u8, x: i32, y: i32) -> bool {
    characters.iter().enumerate().any(|(i, c)| {
        i != usize::from(owner)
            && c.health != 0
            && (0..WIDTH).contains(&(x - c.position.0.div_euclid(CELL)))
            && (0..c.height()).contains(&(y - c.position.1.div_euclid(CELL)))
    })
}

/// Move one tick along a straight line, checking every cell it crosses.
/// Sets `stopped` and the cell to land in when something is in the way.
fn fly(w: &World, characters: &[Character], f: &mut Flying) {
    let (mut x, mut y) = (f.position.0.div_euclid(CELL), f.position.1.div_euclid(CELL));
    if strikes(characters, f.owner, x, y) {
        // The character moved onto the cell.
        f.landing = (x as u32, y as u32);
        f.stopped = true;
        return;
    }
    if cell(w, x, y).material == Empty {
        f.landing = (x as u32, y as u32);
    }
    f.velocity.1 = f.velocity.1.saturating_add(GRAVITY);
    let (vx, vy) = f.velocity;
    let mut end = (
        f.position.0.saturating_add(vx),
        f.position.1.saturating_add(vy),
    );
    // Ending on a column boundary crosses it from either side, so that left
    // and right are mirror images.
    if end.0 % CELL == 0 {
        end.0 = end.0.saturating_add(vx.signum());
    }
    let mut columns = (end.0.div_euclid(CELL) - x).abs();
    let mut rows = (end.1.div_euclid(CELL) - y).abs();
    // Distances from the start to the next column and row boundary.
    let ahead = |at: i32, v: i32| {
        let inside = at.rem_euclid(CELL);
        i64::from(if v > 0 { CELL - inside } else { inside })
    };
    let mut to_column = ahead(f.position.0, vx);
    let mut to_row = ahead(f.position.1, vy);
    let (across, down) = (i64::from(vx).abs(), i64::from(vy).abs());
    while columns + rows > 0 {
        // Cross whichever boundary comes first, the row if both do.
        if columns > 0 && (rows == 0 || to_column * down < to_row * across) {
            x += vx.signum();
            columns -= 1;
            to_column += i64::from(CELL);
        } else {
            y += vy.signum();
            rows -= 1;
            to_row += i64::from(CELL);
        }
        let material = cell(w, x, y).material;
        if matches!(material, Alloy | Regolith | Coolant | Acid) {
            f.stopped = true;
            return;
        }
        let struck = strikes(characters, f.owner, x, y);
        // Gas lets a cell through but is no place to land.
        if material == Empty || struck {
            f.landing = (x as u32, y as u32);
        }
        if struck {
            f.stopped = true;
            return;
        }
    }
    f.position = end;
}

/// Find the nearest empty cell without passing through metal: the landing
/// itself, then breadth first with up, the two sides in hashed order and down.
/// If all are taken, return where to search next tick: half the time the first
/// cell found furthest away, which climbs, otherwise any of the furthest, which
/// finds a way round a ceiling. A landing painted over with metal may leave
/// through it.
fn settle(w: &World, landing: (u32, u32)) -> Result<(u32, u32), (u32, u32)> {
    if w.get(landing.0, landing.1)
        .is_some_and(|c| c.material == Empty)
    {
        return Ok(landing);
    }
    let (x, y) = (landing.0 as i32, landing.1 as i32);
    let roll = scatter(w, landing.0, landing.1, 3);
    let side = if roll & 1 == 0 { -1 } else { 1 };
    let inside_metal = cell(w, x, y).material == Alloy;
    // One bit for each cell of the square around the landing.
    let bit = |dx: i32, dy: i32| 1u128 << ((dy + SEARCH) * (2 * SEARCH + 1) + dx + SEARCH);
    let mut seen = bit(0, 0);
    let mut found = [(0, 0); NEARBY];
    let (mut ring, mut len) = (0, 1);
    for _ in 0..SEARCH {
        let end = len;
        for i in ring..end {
            let (cx, cy) = found[i];
            for (dx, dy) in [(0, -1), (side, 0), (-side, 0), (0, 1)] {
                let (dx, dy) = (cx + dx, cy + dy);
                if seen & bit(dx, dy) != 0 {
                    continue;
                }
                seen |= bit(dx, dy);
                let Some(cell) = w.get((x + dx) as u32, (y + dy) as u32) else {
                    continue;
                };
                match cell.material {
                    Empty => return Ok(((x + dx) as u32, (y + dy) as u32)),
                    Alloy if !inside_metal => {}
                    _ => {
                        found[len] = (dx, dy);
                        len += 1;
                    }
                }
            }
        }
        if len == end {
            break;
        }
        ring = end;
    }
    let pick = if roll & 2 == 0 {
        0
    } else {
        ((roll >> 2) % (len - ring) as u64) as usize
    };
    let (dx, dy) = found[ring + pick];
    Err(((x + dx) as u32, (y + dy) as u32))
}

/// Move every flying cell one tick, in slot order. A cell follows gravity,
/// passes through gas and its owner, and stops before metal, dust, liquid or
/// the edge. It stops inside any other living character it touches, including
/// one it was lifted from. A stopped cell goes back to the grid at its landing
/// or the nearest empty cell reachable without crossing metal. If there is
/// none, it keeps its slot, stays counted and tries again next tick.
///
/// Nothing here allocates. This counts the heap calls of whole ticks with
/// 1,024 cells in flight, blocked landings, a jet and a splash.
///
/// ```standalone_crate
/// use game::{debris, exhaust, Flying, Game, Input, CELL, MAX_FLYING};
/// use sim::{Cell, Material::*, World};
/// use std::alloc::{GlobalAlloc, Layout, System};
/// use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
///
/// struct Counter;
/// static CALLS: AtomicUsize = AtomicUsize::new(0);
/// unsafe impl GlobalAlloc for Counter {
///     unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
///         CALLS.fetch_add(1, Relaxed);
///         unsafe { System.alloc(layout) }
///     }
///     unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
///         CALLS.fetch_add(1, Relaxed);
///         unsafe { System.dealloc(block, layout) }
///     }
/// }
/// #[global_allocator]
/// static COUNTER: Counter = Counter;
///
/// let mut game = Game::arena(42);
/// let mut characters = game.characters().to_vec();
/// let mut world = World::new(320, 180, 42).unwrap();
/// for x in 0..320 {
///     for y in 100..180 {
///         world.set(x, y, Cell::new(if y < 140 { Coolant } else { Regolith }));
///     }
/// }
/// let mut flying: Vec<Option<Flying>> = vec![None; MAX_FLYING];
/// characters[0].position = (20 * CELL, 85 * CELL);
/// characters[0].movement.jet = true;
/// characters[1].position = (150 * CELL, 90 * CELL);
/// characters[1].movement.landing_speed = 600;
///
/// // The counter works.
/// CALLS.store(0, Relaxed);
/// drop(std::hint::black_box(vec![0u8; 9]));
/// assert_eq!(CALLS.swap(0, Relaxed), 2);
/// for i in 0..MAX_FLYING as u32 {
///     let source = (i % 320, 100 + i / 320);
///     let up = -100 - (i % 7) as i32 * 90;
///     assert!(debris::lift(&mut world, &mut flying, 0, source, (i as i32 % 200, up), false));
/// }
/// // Fill the holes, so that landings are blocked too.
/// for i in 0..320 * 4 {
///     world.set(i % 320, 100 + i / 320, Cell::new(Regolith));
/// }
/// assert_eq!(flying.iter().flatten().count(), MAX_FLYING);
/// for _ in 0..200 {
///     exhaust::step(&mut world, &characters, &mut flying);
///     debris::step(&mut world, &characters, &mut flying);
///     world.step();
///     game.step(Input { held: Input::JUMP, aim: (0, 0) });
/// }
/// assert_eq!(CALLS.load(Relaxed), 0);
/// ```
pub fn step(world: &mut World, characters: &[Character], flying: &mut [Option<Flying>]) {
    for slot in flying {
        let Some(f) = slot else { continue };
        if !f.stopped {
            fly(world, characters, f);
        }
        if !f.stopped {
            continue;
        }
        match settle(world, f.landing) {
            Ok((x, y)) => {
                world.set(x, y, f.cell);
                *slot = None;
            }
            Err(next) => {
                f.landing = next;
                f.position = centre(next);
                f.velocity = (0, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FULL_HEALTH, Game, HEIGHT, Input, LOW, Loadout, MAX_FLYING, body, exhaust, health,
    };
    use sim::Material;

    fn world(width: u32, height: u32, seed: u64) -> World {
        World::new(width, height, seed).unwrap()
    }
    fn fill(w: &mut World, x: u32, y: u32, width: u32, height: u32, m: Material) {
        for j in y..y + height {
            for i in x..x + width {
                w.set(i, j, Cell::new(m)).unwrap();
            }
        }
    }
    fn pool(slots: usize) -> Vec<Option<Flying>> {
        vec![None; slots]
    }
    fn actor(x: i32, y: i32) -> Character {
        Character::new((x * CELL, y * CELL), Loadout::default())
    }
    /// Throw a new cell of `m` from the source.
    fn throw(w: &mut World, f: &mut [Option<Flying>], m: Material, at: (u32, u32), v: Vector) {
        w.set(at.0, at.1, Cell::new(m)).unwrap();
        assert!(lift(w, f, 0, at, v, false));
    }
    /// Grid plus flying cells by material ID.
    fn totals(w: &World, flying: &[Option<Flying>]) -> [u32; 7] {
        let mut n = [0; 7];
        for c in w.cells() {
            n[c.material as usize] += 1;
        }
        n[Empty as usize] = 0;
        for f in flying.iter().flatten() {
            n[f.cell.material as usize] += 1;
        }
        n
    }
    fn only(w: &World, m: Material) -> (u32, u32) {
        let mut at = (0..w.cells().len()).filter(|&i| w.cells()[i].material == m);
        let i = at.next().unwrap() as u32;
        assert_eq!(at.next(), None);
        (i % w.width(), i / w.width())
    }
    /// Step only the flying cells until the pool is empty.
    fn land(w: &mut World, characters: &[Character], f: &mut [Option<Flying>]) -> usize {
        for ticks in 0..2000 {
            if f.iter().all(Option::is_none) {
                return ticks;
            }
            step(w, characters, f);
        }
        panic!("cells still flying: {:?}", f.iter().flatten().next());
    }

    /// Let the grid move too. The hashed search changes with its tick.
    fn land_in_time(w: &mut World, f: &mut [Option<Flying>]) {
        for _ in 0..2000 {
            if f.iter().all(Option::is_none) {
                return;
            }
            step(w, &[], f);
            w.step();
        }
        panic!("still flying: {:?}", f.iter().flatten().next());
    }

    #[test]
    fn lift_takes_exactly_one_loose_cell_or_nothing() {
        for m in [Empty, Alloy, Regolith, Coolant, Plasma, Acid, Steam] {
            for cut in [false, true] {
                for (full, at) in [
                    (false, (1, 1)),
                    (true, (1, 1)),
                    (false, (3, 1)),
                    (false, (1, 3)),
                ] {
                    let mut w = world(3, 3, 42);
                    let source = Cell {
                        temperature: 250,
                        life: 9,
                        flags: 1,
                        variation: 77,
                        vx: -3,
                        vy: 4,
                        ..Cell::new(m)
                    };
                    w.set(1, 1, source).unwrap();
                    let old = w.cells().to_vec();
                    let mut f = pool(3);
                    throw(&mut world(1, 1, 0), &mut f, Acid, (0, 0), (5, 6));
                    if full {
                        f[1] = f[0];
                        f[2] = f[0];
                    }
                    let before = format!("{f:?}");
                    let loose = matches!(m, Regolith | Coolant | Acid) || m == Alloy && cut;
                    let done = lift(&mut w, &mut f, 2, at, (-70, 80), cut);
                    assert_eq!(
                        done,
                        loose && !full && at == (1, 1),
                        "{m:?} {cut} {full} {at:?}"
                    );
                    if !done {
                        assert_eq!((w.cells(), format!("{f:?}")), (&old[..], before));
                        continue;
                    }
                    assert_eq!(w.get(1, 1), Some(Cell::default()));
                    assert_eq!(w.cells().iter().filter(|c| c.material != Empty).count(), 0);
                    let taken = f[1].unwrap();
                    let material = if m == Alloy { Regolith } else { m };
                    assert_eq!(taken.cell, Cell { material, ..source });
                    assert_eq!((taken.owner, taken.stopped), (2, false));
                    assert_eq!((taken.position, taken.velocity), ((384, 384), (-70, 80)));
                    assert!(f[0].is_some() && f[2].is_none());
                    assert!(!lift(&mut w, &mut f, 2, at, (0, 0), cut), "lifted twice");
                }
            }
        }
    }

    #[test]
    fn debris_falls_and_keeps_every_field() {
        let mut w = world(9, 40, 42);
        let drop = Cell {
            temperature: -9,
            variation: 200,
            vx: 7,
            ..Cell::new(Acid)
        };
        w.set(4, 0, drop).unwrap();
        let mut f = pool(1);
        assert!(lift(&mut w, &mut f, 0, (4, 0), (0, 0), false));
        let mut y = 128;
        for t in 1..=30 {
            step(&mut w, &[], &mut f);
            y += 16 * t;
            assert_eq!(f[0].unwrap().position, (4 * CELL + 128, y));
        }
        land(&mut w, &[], &mut f);
        assert_eq!(w.get(4, 39), Some(drop));
    }

    #[test]
    fn debris_stops_in_the_last_empty_cell_before_anything_solid() {
        for m in [Alloy, Regolith, Coolant, Acid] {
            for speed in [1500, 9000, i32::MAX] {
                for (v, wall, end) in [
                    ((speed, 0), (15, 0, 1, 20), (14, 10)),
                    ((-speed, 0), (5, 0, 1, 20), (6, 10)),
                    ((0, speed), (0, 15, 20, 1), (10, 14)),
                    ((0, -speed), (0, 5, 20, 1), (10, 6)),
                ] {
                    let mut w = world(20, 20, 42);
                    fill(&mut w, wall.0, wall.1, wall.2, wall.3, m);
                    let mut f = pool(1);
                    throw(&mut w, &mut f, Coolant, (10, 10), v);
                    step(&mut w, &[], &mut f);
                    assert!(f[0].is_none());
                    let landed = w.get(end.0, end.1).unwrap().material;
                    assert_eq!(landed, Coolant, "{m:?} {v:?}");
                }
            }
        }
    }

    #[test]
    fn debris_stops_at_all_four_edges_and_flies_through_gas() {
        for gas in [Empty, Steam, Plasma] {
            for (v, end) in [
                ((9000, 0), (19, 10)),
                ((-9000, 0), (0, 10)),
                ((0, 9000), (10, 19)),
                ((i32::MIN, i32::MIN), (0, 0)),
            ] {
                let mut w = world(20, 20, 42);
                fill(&mut w, 3, 3, 14, 14, gas);
                let mut f = pool(1);
                throw(&mut w, &mut f, Regolith, (10, 10), v);
                step(&mut w, &[], &mut f);
                assert_eq!(only(&w, Regolith), end, "{gas:?} {v:?}");
            }
        }
        // Gas is no place to land. Go back to the last empty cell above it.
        let mut w = world(20, 20, 42);
        fill(&mut w, 0, 12, 20, 8, Steam);
        let mut f = pool(1);
        throw(&mut w, &mut f, Regolith, (10, 5), (0, 9000));
        step(&mut w, &[], &mut f);
        assert_eq!(only(&w, Regolith), (10, 11));
        assert_eq!(totals(&w, &f)[Steam as usize], 160);
    }

    #[test]
    fn debris_cannot_leave_a_thin_metal_box() {
        for seed in 0..60 {
            let mut w = world(40, 40, seed);
            fill(&mut w, 10, 10, 20, 20, Alloy);
            fill(&mut w, 11, 11, 18, 18, Empty);
            // Corners that only touch diagonally, one to each side.
            for i in 0..5 {
                w.set(14 + i, 20 + i, Cell::new(Alloy)).unwrap();
                w.set(26 - i, 14 + i, Cell::new(Alloy)).unwrap();
            }
            let mut f = pool(200);
            for t in 0..400 {
                let roll = scatter(&w, 1, 1, 9);
                let at = (11 + (roll % 18) as u32, 11 + ((roll >> 8) % 18) as u32);
                if t < 250 && w.get(at.0, at.1).unwrap().material == Empty {
                    let v = |r: u64| (r % 4001) as i32 - 2000;
                    // Half of them exactly diagonal, through the corners.
                    let vx = v(roll >> 16);
                    let vy = if roll >> 63 == 0 {
                        vx - GRAVITY
                    } else {
                        v(roll >> 32)
                    };
                    throw(&mut w, &mut f, Regolith, at, (vx, vy));
                }
                step(&mut w, &[], &mut f);
                w.step();
            }
            assert!(f.iter().all(Option::is_none), "seed {seed}");
            let metal = w.cells().iter().filter(|c| c.material == Alloy).count();
            assert_eq!(metal, 86, "seed {seed}");
            for (i, c) in w.cells().iter().enumerate() {
                let (x, y) = (i % 40, i / 40);
                let inside = (10..30).contains(&x) && (10..30).contains(&y);
                assert!(
                    inside || c.material == Empty,
                    "seed {seed} escaped to {x},{y}"
                );
            }
        }
    }

    #[test]
    fn debris_does_not_squeeze_between_touching_corners() {
        for side in [-1i32, 1] {
            for down in [-1i32, 1] {
                let mut w = world(9, 9, 42);
                w.set((4 + side) as u32, 4, Cell::new(Alloy)).unwrap();
                w.set(4, (4 + down) as u32, Cell::new(Alloy)).unwrap();
                let mut f = pool(1);
                throw(
                    &mut w,
                    &mut f,
                    Regolith,
                    (4, 4),
                    (side * 600, down * 600 - GRAVITY),
                );
                step(&mut w, &[], &mut f);
                assert_eq!(only(&w, Regolith), (4, 4));
            }
            // With only its neighbour in the way, a 45 degree launch rises first.
            let mut w = world(9, 9, 42);
            w.set((4 + side) as u32, 4, Cell::new(Alloy)).unwrap();
            let mut f = pool(1);
            throw(
                &mut w,
                &mut f,
                Regolith,
                (4, 4),
                (side * 256, -256 - GRAVITY),
            );
            step(&mut w, &[], &mut f);
            assert_eq!(f[0].unwrap().landing, ((4 + side) as u32, 3));
        }
    }

    #[test]
    fn debris_with_a_taken_landing_searches_waits_and_lands() {
        // Straight up first, then a side, never through the floor.
        let mut w = world(9, 9, 42);
        fill(&mut w, 0, 5, 9, 1, Alloy);
        let mut f = pool(3);
        for _ in 0..3 {
            throw(&mut w, &mut f, Coolant, (4, 4), (0, 0));
        }
        w.set(4, 4, Cell::new(Regolith)).unwrap();
        step(&mut w, &[], &mut f);
        assert_eq!(f.iter().flatten().count(), 3);
        land(&mut w, &[], &mut f);
        assert_eq!(
            w.cells()[..45]
                .iter()
                .filter(|c| c.material == Coolant)
                .count(),
            3
        );
        assert_eq!(w.get(4, 3).unwrap().material, Coolant);

        // A full sealed box: wait and stay counted, then take the first gap.
        let mut w = world(9, 9, 42);
        fill(&mut w, 2, 2, 5, 5, Alloy);
        fill(&mut w, 3, 3, 3, 3, Regolith);
        let mut f = pool(1);
        assert!(lift(&mut w, &mut f, 0, (4, 4), (0, 0), false));
        fill(&mut w, 4, 4, 1, 1, Acid);
        for _ in 0..20 {
            step(&mut w, &[], &mut f);
        }
        for _ in 0..500 {
            step(&mut w, &[], &mut f);
            let waiting = f[0].unwrap();
            assert!(waiting.stopped && waiting.cell.material == Regolith);
            let (x, y) = waiting.landing;
            assert!((3..6).contains(&x) && (3..6).contains(&y));
        }
        w.set(5, 5, Cell::default()).unwrap();
        assert!(land(&mut w, &[], &mut f) < 60);
        assert_eq!(w.get(5, 5).unwrap().material, Regolith);
    }

    #[test]
    fn buried_debris_climbs_out_even_around_a_ceiling() {
        for seed in 0..20 {
            for ceiling in [false, true] {
                let mut w = world(60, 60, seed);
                fill(&mut w, 0, 8, 60, 52, Regolith);
                if ceiling {
                    fill(&mut w, 0, 8, 45, 1, Alloy);
                }
                let before = totals(&w, &[]);
                let mut f = pool(40);
                for i in 0..40 {
                    assert!(lift(
                        &mut w,
                        &mut f,
                        0,
                        (10 + i % 8, 50 + i / 8),
                        (0, 0),
                        false
                    ));
                }
                // Other dust has filled the holes meanwhile.
                fill(&mut w, 10, 50, 8, 5, Regolith);
                land_in_time(&mut w, &mut f);
                let after = totals(&w, &f);
                assert_eq!(after[Regolith as usize], before[Regolith as usize] + 40);
                assert_eq!(after[Alloy as usize], before[Alloy as usize]);
            }
        }
    }

    #[test]
    fn debris_painted_over_with_metal_gets_out() {
        for stopped in [false, true] {
            let mut w = world(40, 40, 42);
            let mut f = pool(1);
            throw(&mut w, &mut f, Regolith, (20, 20), (0, 0));
            f[0].as_mut().unwrap().stopped = stopped;
            fill(&mut w, 8, 8, 24, 24, Alloy);
            land_in_time(&mut w, &mut f);
            assert_eq!(totals(&w, &f)[Alloy as usize], 24 * 24);
            only(&w, Regolith);
        }
    }

    #[test]
    fn debris_stops_inside_others_and_acid_burns_them() {
        for v in [(700, -40), (-700, -40), (5000, 0), (0, 3000), (0, -3000)] {
            let mut c = [actor(0, 0), actor(30, 30), actor(30, 30)];
            // The rounded-down corner decides, up to the last 1/256.
            c[1].position = (31 * CELL - 1, 31 * CELL - 1);
            c[2].health = 0;
            let mut w = world(70, 70, 42);
            let mut f = pool(4);
            let start = match v {
                (0, y) => (32, if y > 0 { 25 } else { 50 }),
                (x, _) => (if x > 0 { 20 } else { 45 }, 35),
            };
            for _ in 0..4 {
                throw(&mut w, &mut f, Acid, start, v);
            }
            for _ in 0..40 {
                step(&mut w, &c, &mut f);
                if f.iter().all(Option::is_none) {
                    break;
                }
            }
            let on = |x, y| w.get(x, y).unwrap().material == Acid;
            assert!((30..42).any(|y| (30..36).any(|x| on(x, y))), "{v:?}");
            // What hits the soles from below falls off before contact counts.
            if v.1 >= -40 {
                w.step();
                health::step(&w, &mut c[1]);
                assert!(c[1].health < FULL_HEALTH && c[1].ticks_since_damage == 0);
            }

            // The owner and the dead let it pass.
            for (owner, health) in [(1, FULL_HEALTH), (0, 0)] {
                c[1].health = health;
                let mut w = world(70, 70, 42);
                let mut f = pool(1);
                throw(&mut w, &mut f, Acid, start, v);
                f[0].as_mut().unwrap().owner = owner;
                land(&mut w, &c, &mut f);
                let (x, y) = only(&w, Acid);
                assert!(!((30..36).contains(&x) && (30..42).contains(&y)), "{v:?}");
            }
        }
    }

    #[test]
    fn a_character_moving_onto_debris_catches_it() {
        let mut w = world(40, 40, 42);
        let mut f = pool(1);
        throw(&mut w, &mut f, Acid, (20, 10), (0, 0));
        step(&mut w, &[], &mut f);
        assert!(f[0].is_some());
        step(&mut w, &[actor(0, 0), actor(18, 5)], &mut f);
        assert_eq!(only(&w, Acid), (20, 10));
    }

    #[test]
    fn debris_flight_mirrors_exactly() {
        for i in 0..400u64 {
            let probe = world(64, 64, i);
            let roll = scatter(&probe, 0, 0, 9);
            let mut sides = [world(64, 64, i), world(64, 64, i)];
            for n in 0..40 {
                let r = scatter(&probe, n, 7, 9);
                let (x, y) = ((r % 64) as u32, (r >> 8) as u32 % 64);
                sides[0].set(x, y, Cell::new(Alloy)).unwrap();
                sides[1].set(63 - x, y, Cell::new(Alloy)).unwrap();
            }
            // Whole and half cells reach column boundaries exactly.
            let mut vx = (roll % 1200) as i32;
            if i % 2 == 0 {
                vx = vx / 128 * 128;
            }
            let vy = ((roll >> 20) % 1600) as i32 - 1200;
            let mut pools = [pool(1), pool(1)];
            throw(&mut sides[0], &mut pools[0], Acid, (20, 30), (vx, vy));
            throw(&mut sides[1], &mut pools[1], Acid, (43, 30), (-vx, vy));
            for _ in 0..200 {
                for (w, f) in sides.iter_mut().zip(&mut pools) {
                    step(w, &[], f);
                }
                let cell = |f: &Flying| (f.position.0.div_euclid(CELL), f.position.1);
                match (&pools[0][0], &pools[1][0]) {
                    (Some(a), Some(b)) => {
                        assert_eq!((63 - cell(a).0, cell(a).1), cell(b), "{i}");
                    }
                    (None, None) => break,
                    _ => panic!("one side landed early: {i}"),
                }
            }
            let (x, y) = only(&sides[0], Acid);
            assert_eq!(only(&sides[1], Acid), (63 - x, y), "{i} {vx} {vy}");
        }
    }

    #[test]
    fn blocked_debris_picks_both_sides_equally() {
        let mut left = 0;
        for seed in 0..1000 {
            let mut w = world(9, 9, seed);
            let mut f = pool(1);
            fill(&mut w, 0, 5, 9, 1, Alloy);
            throw(&mut w, &mut f, Acid, (4, 4), (0, 0));
            fill(&mut w, 4, 0, 1, 5, Regolith);
            f[0].as_mut().unwrap().velocity.1 = 200;
            step(&mut w, &[], &mut f);
            let (x, y) = only(&w, Acid);
            assert!((x == 3 || x == 5) && y == 4);
            left += u32::from(x == 3);
        }
        assert!((440..=560).contains(&left), "{left} of 1000 went left");
    }

    /// Play the arena with random controls, throws, cuts and sprayed cells.
    /// Compare every material before and after each phase of every tick.
    fn soak(seed: u64, ticks: u64) {
        let mut g = Game::arena(seed);
        if seed % 2 == 1 {
            // A small pool stays full for long.
            g.flying = pool(300).into_boxed_slice();
        }
        let mut input = Input::default();
        let mut stuck = vec![0; MAX_FLYING];
        let (mut most, mut cuts, mut splashes) = (0, 0, 0);
        for t in 0..ticks {
            let roll = |n, m: u64| scatter(&world(1, 1, seed ^ t.wrapping_mul(977)), n, 0, 9) % m;
            if t % 16 == 0 {
                input.held = roll(1, 32) as u16 & !(Input::ATTACK);
                if roll(2, 3) > 0 {
                    input.held |= Input::JUMP;
                }
                input.held &= Input::LEFT | Input::RIGHT | Input::JUMP | Input::DOWN;
            }
            if t % 600 == 300 {
                // Gas in the way, which reacts and expires in the grid.
                let (x, y) = (roll(3, 300) as u32, roll(4, 130) as u32);
                for (x, y) in (0..400).map(|i| (x + i % 20, y + i / 20)) {
                    if g.world.get(x, y).unwrap().material == Empty {
                        let life = 40;
                        let m = if roll(5, 2) == 0 { Steam } else { Plasma };
                        g.world
                            .set(
                                x,
                                y,
                                Cell {
                                    life,
                                    ..Cell::new(m)
                                },
                            )
                            .unwrap();
                    }
                }
            }
            if t % 250 == 200 {
                // Drop the player into a pool.
                let x = if roll(11, 2) == 0 { 100 } else { 242 };
                g.characters[0].position = (x * CELL, 135 * CELL);
                g.characters[0].velocity = (0, 500);
            }
            let mut before = totals(&g.world, &g.flying);
            if t % 40 < 16 {
                // A huge kick at the piles, ledges and pools: a box of 800 cells.
                let x = [47, 60, 80, 94, 200, 218, 240, 273][roll(6, 8) as usize];
                let y = [105, 136, 150, 156, 158][roll(7, 5) as usize];
                let v = (roll(8, 2400) as i32 - 1200, roll(9, 1400) as i32 - 1600);
                for i in 0..800 {
                    let at = (x + i % 40, y + i / 40);
                    let cut = i % 40 == 0;
                    let metal = g.world.get(at.0, at.1).is_some_and(|c| c.material == Alloy);
                    if lift(&mut g.world, &mut g.flying, roll(10, 4) as u8, at, v, cut) && metal {
                        assert!(cut);
                        cuts += 1;
                        before[Alloy as usize] -= 1;
                        before[Regolith as usize] += 1;
                    }
                }
                assert_eq!(
                    totals(&g.world, &g.flying),
                    before,
                    "lift, seed {seed} tick {t}"
                );
            }
            most = most.max(g.flying.iter().flatten().count());
            // The same phases as Game::step.
            for (i, c) in g.characters.iter_mut().enumerate() {
                if i == 0 && c.health != 0 {
                    c.pressed = input.held & !c.input.held;
                    c.input = input;
                }
                if c.health != 0 {
                    body::step(&g.world, c);
                    splashes += u32::from(c.movement.landing_speed >= 384);
                }
            }
            exhaust::step(&mut g.world, &g.characters, &mut g.flying);
            assert_eq!(
                totals(&g.world, &g.flying),
                before,
                "exhaust, seed {seed} tick {t}"
            );
            step(&mut g.world, &g.characters, &mut g.flying);
            assert_eq!(
                totals(&g.world, &g.flying),
                before,
                "debris, seed {seed} tick {t}"
            );
            for (f, age) in g.flying.iter().zip(&mut stuck) {
                *age = if f.is_some_and(|f| f.stopped) {
                    *age + 1
                } else {
                    0
                };
                assert!(*age < 120, "seed {seed} tick {t} {f:?}");
            }
            g.world.step();
            // Epic 1 lets acid eat metal in pairs, coolant quench plasma into
            // two steam cells and gas expire. Dust never changes.
            let after = totals(&g.world, &g.flying);
            let [_, metal, dust, coolant, plasma, acid, _] =
                [0, 1, 2, 3, 4, 5, 6].map(|m| before[m] as i32 - after[m] as i32);
            assert_eq!((dust, metal), (0, acid), "seed {seed} tick {t}");
            assert!(metal >= 0 && coolant >= 0 && plasma >= coolant);
            for c in &mut g.characters {
                health::step(&g.world, c);
            }
        }
        let enough = g.flying.len().min(800);
        assert!(
            most >= enough && cuts > 50 && splashes > 1,
            "{most} {cuts} {splashes}"
        );
        for _ in 0..600 {
            step(&mut g.world, &g.characters, &mut g.flying);
            g.world.step();
        }
        assert!(g.flying.iter().all(Option::is_none), "seed {seed}");
    }

    #[test]
    fn debris_keeps_every_material_each_tick_in_the_arena() {
        for seed in [42, 7] {
            soak(seed, 1000);
        }
    }

    /// cargo test --release -p game --locked debris -- --ignored
    #[test]
    #[ignore = "five minutes in a release build"]
    fn debris_soak() {
        for seed in 0..40 {
            soak(seed, 10_000);
        }
    }

    #[test]
    fn debris_in_game_step_repeats_and_keeps_every_material() {
        let run = || {
            let mut g = Game::arena(3);
            let start = totals(&g.world, &g.flying);
            let (mut thrown, mut digests) = (0, vec![]);
            for t in 0..500 {
                // Skim the pile, turn round and come back.
                let mut held = if t < 60 { Input::RIGHT } else { Input::LEFT };
                if t == 5 || t > 8 && g.characters[0].position.1 > 119 * CELL {
                    held |= Input::JUMP;
                }
                g.step(Input { held, aim: (9, 0) });
                let now = totals(&g.world, &g.flying);
                assert_eq!(now[2..4], start[2..4], "tick {t}");
                assert_eq!(start[1] - now[1], start[5] - now[5], "tick {t}");
                thrown += g.flying.iter().flatten().count();
                digests.push(g.digest());
            }
            assert!(thrown > 100, "{thrown}");
            digests
        };
        assert_eq!(run(), run());
    }

    /// Flying cells stop in the rows a body fills and pass over a lower one.
    #[test]
    fn flying_cells_pass_over_a_crouching_body() {
        for low in [false, true] {
            let rows = if low { LOW } else { HEIGHT };
            for row in 10..30_u32 {
                let mut w = world(80, 40, 42);
                let mut f = pool(1);
                let mut target = actor(30, 26 - rows);
                target.movement.low = low;
                let cast = [actor(0, 0), target];
                // Straight across: gravity adds less than half a row on the way.
                throw(&mut w, &mut f, Regolith, (20, row), (12 * CELL, -GRAVITY));
                step(&mut w, &cast, &mut f);
                step(&mut w, &cast, &mut f);
                let inside = (26 - rows..26).contains(&(row as i32));
                assert_eq!(f[0].is_none(), inside, "low {low} row {row}");
                assert_eq!(totals(&w, &f)[Regolith as usize], 1);
            }
        }
    }
}
