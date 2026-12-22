use super::*;

#[test]
fn legacy_chamber_ignores_controls() {
    let mut game = Game::without_player(sim::scene::chamber(42));
    for _ in 0..600 {
        game.step(Input {
            held: u16::MAX,
            aim: (1, -1),
        });
    }
    assert!(game.characters().is_empty());
    assert_eq!(game.world().tick(), 600);
    assert_eq!(sim::digest(game.world()), 0xe21a9531ecc60cbd);
    assert_eq!(game.digest(), sim::digest(game.world()));
}
#[test]
fn equipment_changes_only_on_edges_and_dummies_receive_no_input() {
    let mut game = Game::arena(42);
    let input = Input {
        held: Input::NEXT_GUN | Input::NEXT_OUTFIT,
        aim: (9, -8),
    };
    for _ in 0..2 {
        game.step(input);
        let player = &game.characters()[0];
        assert_eq!((player.loadout.ranged, player.loadout.outfit), (1, 1));
        for dummy in &game.characters()[1..] {
            assert_eq!(dummy.input, Input::default());
            assert_eq!(dummy.pressed, 0);
        }
    }
    game.step(Input::default());
    game.characters[0].energy = items::OUTFITS[1].capacity;
    game.step(input);
    assert_eq!(game.characters()[0].loadout, Loadout::default());
    assert_eq!(game.characters()[0].energy, items::OUTFITS[0].capacity);
}

#[test]
fn digest_tracks_transient_state_and_slot_order() {
    let mut g = Game::arena(42);
    assert_eq!(g.digest(), Game::arena(42).digest());
    let mut last = g.digest();
    let mut changed = |g: &Game| {
        let next = g.digest();
        assert_ne!(last, next);
        last = next;
    };
    g.previous_held = Input::JUMP;
    changed(&g);
    g.characters[2].movement.early_jump = 3;
    changed(&g);
    g.characters[1].swing.hits = 4;
    changed(&g);
    g.characters[0].energy -= 1;
    changed(&g);
    g.bolts[0] = Some(Bolt {
        owner: 0,
        gun: 0,
        position: (1, 2),
        velocity: (10, 0),
        remaining: 400,
        fired_at: 0,
        hits: 0,
    });
    changed(&g);
    g.bolts.swap(0, 1);
    changed(&g);
    g.flying[0] = Some(Flying {
        owner: 1,
        cell: sim::Cell::new(sim::Material::Acid),
        position: (1, 2),
        velocity: (0, 0),
        landing: (0, 0),
        stopped: true,
        handled: 0,
    });
    changed(&g);
    g.flying[0].as_mut().unwrap().cell.temperature = -1;
    changed(&g);
    g.flying[0].as_mut().unwrap().handled = 0b100;
    changed(&g);
    g.flying.swap(0, 1);
    changed(&g);
}
