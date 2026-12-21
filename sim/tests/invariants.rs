use sim::{Cell, Material::*, World};

fn replay(seed: u64) -> impl Iterator<Item = String> {
    let mut world = sim::scene::chamber(seed);
    (0..=600).map(move |tick| {
        if tick != 0 {
            world.step();
        }
        if seed == 7 && tick == 60 {
            assert_eq!(counts(&world)[Steam as usize], 2);
        }
        format!("{tick} {:016x}", sim::digest(&world))
    })
}

#[test]
fn chamber_matches_every_tick() {
    for (seed, fixture) in [
        (42, include_str!("fixtures/seed42.txt")),
        (7, include_str!("fixtures/seed7.txt")),
    ] {
        let mut expected = fixture.lines();
        for (tick, actual) in replay(seed).enumerate() {
            assert_eq!(
                Some(actual.as_str()),
                expected.next(),
                "first divergence at tick {tick}, seed {seed}"
            );
        }
        assert!(expected.next().is_none());
    }
}

#[test]
#[ignore = "rewrites reviewed replay fixtures"]
fn regenerate_fixtures() {
    for seed in [42, 7] {
        let lines = replay(seed).collect::<Vec<_>>().join("\n");
        std::fs::write(
            format!("tests/fixtures/seed{seed}.txt"),
            format!("{lines}\n"),
        )
        .unwrap();
    }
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
fn mixed_column_follows_a_straight_fall() {
    let mut w = World::new(1, 4, 42).unwrap();
    w.set(0, 0, Cell::new(Regolith)).unwrap();
    w.set(0, 1, Cell::new(Acid)).unwrap();
    w.set(0, 2, Cell::new(Coolant)).unwrap();

    w.step();
    assert_eq!(w.cells(), [Empty, Regolith, Acid, Coolant].map(Cell::new));
}

#[test]
fn dust_cannot_follow_a_displacement() {
    let mut w = World::new(1, 3, 42).unwrap();
    w.set(0, 0, Cell::new(Regolith)).unwrap();
    w.set(0, 1, Cell::new(Regolith)).unwrap();
    w.set(0, 2, Cell::new(Coolant)).unwrap();

    w.step();
    assert_eq!(w.cells(), [Regolith, Coolant, Regolith].map(Cell::new));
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

fn gas(material: sim::Material, life: u8) -> Cell {
    Cell {
        life,
        ..Cell::new(material)
    }
}

#[test]
fn contract_gas_scans_top_down() {
    let mut w = World::new(1, 2, 42).unwrap();
    w.set(0, 0, gas(Steam, 1)).unwrap();
    w.set(0, 1, gas(Steam, 9)).unwrap();
    w.step();
    assert_eq!(w.cells(), &[gas(Steam, 8), Cell::default()]);
}

#[test]
fn contract_plasma_cannot_trade_places_with_dust_or_acid() {
    for material in [Regolith, Acid] {
        let mut w = World::new(1, 2, 42).unwrap();
        w.set(0, 0, Cell::new(material)).unwrap();
        w.set(0, 1, gas(Plasma, 9)).unwrap();
        w.step();
        assert_eq!(w.cells(), &[Cell::new(material), gas(Plasma, 8)]);
    }
}

#[test]
fn contract_dust_diagonals_require_empty_space() {
    let mut w = World::new(3, 2, 42).unwrap();
    let cells = [Alloy, Regolith, Alloy, Coolant, Alloy, Coolant].map(Cell::new);
    for (i, c) in cells.iter().enumerate() {
        w.set(i as u32 % 3, i as u32 / 3, *c).unwrap();
    }
    w.step();
    assert_eq!(w.cells(), &cells);
}

#[test]
fn contract_liquid_cannot_push_steam_sideways() {
    let mut w = World::new(3, 3, 42).unwrap();
    for x in 0..3 {
        for y in [0, 2] {
            w.set(x, y, Cell::new(Alloy)).unwrap();
        }
    }
    w.set(0, 1, gas(Steam, 9)).unwrap();
    w.set(1, 1, Cell::new(Coolant)).unwrap();
    w.set(2, 1, gas(Steam, 9)).unwrap();
    w.step();
    assert_eq!(
        &w.cells()[3..6],
        &[gas(Steam, 8), Cell::new(Coolant), gas(Steam, 8)]
    );
}
