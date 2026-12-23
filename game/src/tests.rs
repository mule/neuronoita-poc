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

/// Run one way with the aim on the other side and attack. The attack goes to
/// the aim, and the character looks there before, during and after it.
#[test]
fn the_character_faces_the_aim_and_attacks_go_there() {
    for mirrored in [false, true] {
        let side = |x: i16| if mirrored { -x } else { x };
        let run = if mirrored { Input::LEFT } else { Input::RIGHT };
        for attack in [Input::BLADE, Input::KICK] {
            let mut game = Game::arena(42);
            // Open floor on both sides.
            game.characters[0].position = (190 * CELL, 142 * CELL);
            let mut step = |held, aim| {
                game.step(Input { held, aim });
                game.characters()[0]
            };
            for _ in 0..5 {
                step(run, (side(-20), 3));
            }
            let c = step(run | attack, (side(-20), 3));
            assert_eq!(c.swing.aim.0.signum(), side(-1));
            assert_eq!(c.velocity.0.signum(), i32::from(side(1)), "still runs away");
            assert_eq!(c.facing_right, mirrored, "looks at the aim");
            // The aim moves to the other side in the middle of the attack.
            let mut c = c;
            while c.swing.action != Action::Idle {
                assert_eq!(c.facing_right, mirrored, "flipped at age {}", c.swing.age);
                assert_eq!(c.swing.aim.0.signum(), side(-1));
                c = step(run, (side(20), 3));
            }
            assert_eq!(step(0, (side(20), 3)).facing_right, !mirrored);
            assert_eq!(
                step(run, (0, -20)).facing_right,
                !mirrored,
                "level keeps it"
            );
        }
    }
}

#[test]
fn the_character_turns_while_idle_jumping_and_flying() {
    let mut game = Game::arena(42);
    let mut flew = false;
    for tick in 0..60 {
        let held = if tick < 10 { 0 } else { Input::JUMP };
        let x = if tick / 3 % 2 == 0 { -9 } else { 9 };
        game.step(Input { held, aim: (x, 0) });
        let c = game.characters()[0];
        assert_eq!(c.facing_right, x > 0, "tick {tick}");
        flew |= c.movement.jet;
    }
    assert!(flew);
}
