use sim::{Cell, Material::*, World};

#[path = "../examples/support/mod.rs"]
mod support;

#[test]
fn chamber_matches_every_tick() {
    let mut world = support::chamber(42);
    let mut expected = include_str!("fixtures/seed42.txt").lines();
    for tick in 0..=600 {
        if tick != 0 {
            world.step();
        }
        let line = expected.next().expect("missing replay tick");
        let actual = format!("{tick} {:016x}", support::digest(&world));
        assert_eq!(actual, line, "first divergence at tick {tick}, seed 42");
    }
    assert!(expected.next().is_none());
}

fn counts(w: &World) -> [usize; 7] {
    let mut totals = [0; 7];
    for cell in w.cells() {
        totals[cell.material as usize] += 1;
    }
    totals
}

#[test]
fn motion_conserves_materials() {
    for seed in [0, 1, 42, u64::MAX] {
        let mut w = World::new(27, 19, seed).unwrap();
        for y in 0..w.height() {
            for x in 0..w.width() {
                // No alloy or plasma. Steam outlives the test.
                let material = match (x * 7 + y * 13) % 11 {
                    0 | 1 => Regolith,
                    2 => Coolant,
                    3 => Acid,
                    4 => Steam,
                    _ => continue,
                };
                let mut cell = Cell::new(material);
                if material == Steam {
                    cell.life = 200;
                }
                w.set(x, y, cell).unwrap();
            }
        }
        let initial = counts(&w);
        for tick in 1..=150 {
            w.step();
            assert_eq!(counts(&w), initial, "seed {seed}, tick {tick}");
        }
    }
}

#[test]
fn quench_then_expire() {
    let mut w = World::new(1, 2, 42).unwrap();
    w.set(0, 0, Cell::new(Coolant)).unwrap();
    w.set(
        0,
        1,
        Cell {
            life: 1,
            ..Cell::new(Plasma)
        },
    )
    .unwrap();
    w.step();
    assert_eq!(counts(&w), [0, 0, 0, 0, 0, 0, 2]);
    for remaining in (1..=80).rev() {
        assert!(
            w.cells()
                .iter()
                .all(|c| c.material == Steam && c.life == remaining)
        );
        w.step();
    }
    assert_eq!(counts(&w), [2, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn corrosion_consumes_only_the_contact_pair() {
    let mut w = World::new(1, 3, 42).unwrap();
    w.set(0, 0, Cell::new(Acid)).unwrap();
    w.set(0, 1, Cell::new(Alloy)).unwrap();
    w.set(0, 2, Cell::new(Alloy)).unwrap();
    let before = counts(&w);
    for _ in 0..500 {
        w.step();
        if counts(&w) != before {
            break;
        }
    }
    assert_eq!(counts(&w), [2, 1, 0, 0, 0, 0, 0]);
    assert_eq!(w.get(0, 2), Some(Cell::new(Alloy)));
}

#[test]
fn columns_fall_one_row_per_actor_per_tick() {
    for material in [Regolith, Coolant, Acid] {
        let mut w = World::new(5, 14, 42).unwrap();
        for y in 0..8 {
            w.set(
                2,
                y,
                Cell {
                    variation: y as u8,
                    ..Cell::new(material)
                },
            )
            .unwrap();
        }
        let initial = w.cells().to_vec();
        for tick in 1..=5 {
            w.step();
            let mut expected = initial.clone();
            expected.rotate_right(5 * tick);
            assert_eq!(w.cells(), expected, "{material:?}, tick {tick}");
        }
    }
}

#[test]
fn a_fall_does_not_open_a_side_or_diagonal_target() {
    for material in [Coolant, Regolith] {
        let mut w = World::new(2, 3, 42).unwrap();
        w.set(1, 1, Cell::new(Acid)).unwrap();
        w.set(0, 2, Cell::new(Alloy)).unwrap();
        w.set(0, 1, Cell::new(Alloy)).unwrap();
        let y = if material == Coolant { 1 } else { 0 };
        w.set(0, y, Cell::new(material)).unwrap();
        w.step();
        assert_eq!(w.get(0, y), Some(Cell::new(material)));
        assert_eq!(w.get(1, 1), Some(Cell::default()));
    }
}
