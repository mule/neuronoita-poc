#[path = "../examples/support/cli.rs"]
mod cli;
#[path = "../examples/support/mod.rs"]
mod support;

use sim::{Cell, Material::*, World};
use support::{chamber, digest};

#[test]
fn chamber_matches_browser_geometry() {
    let w = chamber(42);
    assert_eq!(
        (w.width(), w.height(), w.seed(), w.tick()),
        (180, 100, 42, 0)
    );
    assert_eq!(w.cells(), chamber(42).cells());
    assert_ne!(w.cells(), chamber(43).cells());
    for (x, y) in [
        (20, 52),
        (74, 52),
        (105, 42),
        (159, 42),
        (20, 87),
        (159, 52),
        (20, 88),
        (159, 89),
    ] {
        assert_eq!(w.get(x, y), Some(Cell::new(Alloy)));
    }
    for (x, y) in [
        (0, 0),
        (179, 99),
        (75, 52),
        (104, 42),
        (159, 51),
        (160, 88),
        (19, 89),
    ] {
        assert_eq!(w.get(x, y), Some(Cell::default()));
    }
    assert_eq!(w.get(180, 99), None);
    assert_eq!(w.get(179, 100), None);
    let counts = cli::counts(&w);
    assert_eq!(counts.iter().sum::<usize>(), 18000);
    assert_eq!(counts[Alloy as usize], 461);
    assert_eq!(counts[Plasma as usize], 48);
    for (i, c) in w.cells().iter().enumerate() {
        let (x, y) = (i % 180, i / 180);
        match c.material {
            Plasma => assert!((78..102).contains(&x) && (74..76).contains(&y) && c.life == 120),
            Coolant => assert!((24..70).contains(&x) && (40..51).contains(&y)),
            Acid => assert!((112..154).contains(&x) && (30..41).contains(&y)),
            Regolith => assert!((76..104).contains(&x) && (78..87).contains(&y)),
            Empty | Alloy => (),
            Steam => panic!("unexpected initial steam"),
        }
    }
}

#[test]
fn canonical_bytes_include_signed_fields_lifetime_position_and_tick() {
    let mut w = World::new(2, 1, 42).unwrap();
    let mut cell = Cell {
        material: Plasma,
        temperature: -2,
        life: 120,
        flags: 1,
        variation: 2,
        vx: -3,
        vy: 4,
    };
    w.set(0, 0, cell).unwrap();
    let original = digest(&w);
    assert_eq!(original, 0xbed6e931389fb2fb);
    w.set(0, 0, Cell::default()).unwrap();
    let empty = digest(&w);
    w.set(1, 0, cell).unwrap();
    assert_ne!(digest(&w), original);
    w.set(1, 0, Cell::default()).unwrap();
    cell.life -= 1;
    w.set(0, 0, cell).unwrap();
    assert_ne!(digest(&w), original);
    w.set(0, 0, Cell::default()).unwrap();
    w.step();
    assert_ne!(digest(&w), empty);
}

#[test]
fn cli_rejects_bad_or_missing_flags() {
    for bad in [
        "",
        "--ticks 1",
        "--seed 3 --ticks",
        "--seed 0 --ticks -1",
        "--seed 1 --ticks abc",
        "--seed 1 --ticks 0 --seed 2",
        "--seed 1 --bad 2",
        "--seed 18446744073709551616 --ticks 3",
    ] {
        assert!(cli::parse(bad.split_whitespace()).is_err(), "{bad}");
    }
    assert_eq!(cli::parse(["--ticks", "0", "--seed", "42"]), Ok((42, 0)));
}

#[test]
fn checkpoint_schedule_includes_final_tick_only_once() {
    for (last, want) in [
        (0, vec![0]),
        (1, vec![0, 1]),
        (17, vec![0, 1, 17]),
        (600, vec![0, 1, 60, 600]),
        (700, vec![0, 1, 60, 600, 700]),
    ] {
        assert_eq!(cli::checkpoints(last).collect::<Vec<_>>(), want);
    }
}
