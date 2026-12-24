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

/// Every field added for Epic 4 changes the digest on its own.
#[test]
fn digest_covers_every_epic_4_field() {
    let lamp = Lamp {
        id: 3,
        area: [10, 20, 30, 40],
        colour: [255, 31, 140],
        power: 5000,
        caged: false,
    };
    let room = RoomLight {
        area: [50, 60, 70, 80],
        light: 90,
    };
    let light = Light {
        at: (5, 6),
        power: 7,
        colour: [8, 9, 10],
        cone: None,
    };
    let build = || {
        let mut scene = scene::arena(42);
        scene.lamps = vec![lamp];
        scene.rooms = vec![room];
        scene.guards = vec![Guard::new(1, (170, 180), (160, 190))];
        let mut game = Game::from_scene(scene);
        game.light.lights = vec![light];
        game
    };
    let plain = build().digest();
    assert_eq!(plain, build().digest());

    macro_rules! covers {
        ($($name:literal: |$g:ident| $change:expr;)+) => {
            let mut seen = vec![("nothing", plain)];
            $(
                let mut $g = build();
                $change;
                let digest = $g.digest();
                for (other, value) in &seen {
                    assert_ne!(digest, *value, "{} looks like {other}", $name);
                }
                seen.push(($name, digest));
            )+
        };
    }
    covers! {
        "low": |g| g.characters[1].movement.low = true;
        "hand": |g| g.characters[1].hand = Hand::Sword;
        "swap": |g| g.characters[1].swap_ticks = 1;
        "torch": |g| g.characters[1].torch = true;
        "no lamp": |g| (g.light.lamps, g.light.broken) = Default::default();
        "lamp id": |g| g.light.lamps[0].id = 4;
        "lamp left": |g| g.light.lamps[0].area[0] = 1;
        "lamp top": |g| g.light.lamps[0].area[1] = 1;
        "lamp right": |g| g.light.lamps[0].area[2] = 1;
        "lamp bottom": |g| g.light.lamps[0].area[3] = 1;
        "lamp red": |g| g.light.lamps[0].colour[0] = 1;
        "lamp green": |g| g.light.lamps[0].colour[1] = 1;
        "lamp blue": |g| g.light.lamps[0].colour[2] = 1;
        "lamp power": |g| g.light.lamps[0].power = 1;
        "caged": |g| g.light.lamps[0].caged = true;
        "broken": |g| g.light.broken[0] = true;
        "turn": |g| g.light.turn = 1;
        "no room": |g| g.light.rooms = Box::default();
        "room area": |g| g.light.rooms[0].area[3] = 1;
        "room light": |g| g.light.rooms[0].light = 1;
        "no light": |g| g.light.lights.clear();
        "light x": |g| g.light.lights[0].at.0 = 1;
        "light y": |g| g.light.lights[0].at.1 = 1;
        "light power": |g| g.light.lights[0].power = 1;
        "light colour": |g| g.light.lights[0].colour[2] = 1;
        "cone": |g| g.light.lights[0].cone = Some((0, 0));
        "cone x": |g| g.light.lights[0].cone = Some((1, 0));
        "cone y": |g| g.light.lights[0].cone = Some((0, 1));
        "no guard": |g| g.guards = Box::default();
        "guard character": |g| g.guards[0].character = 2;
        "patrol from": |g| g.guards[0].patrol.0 = 1;
        "patrol to": |g| g.guards[0].patrol.1 = 1;
        "leash from": |g| g.guards[0].leash.0 = 1;
        "leash to": |g| g.guards[0].leash.1 = 1;
        "mood": |g| g.guards[0].mood = Mood::Curious;
        "suspicion": |g| g.guards[0].suspicion = 1;
        "target": |g| g.guards[0].target = 1;
    }
}

#[test]
fn a_scene_description_builds_lamps_characters_and_guards() {
    let lamp = |id, caged| Lamp {
        id,
        area: [0, 0, 8, 2],
        colour: [255; 3],
        power: 100,
        caged,
    };
    let mut scene = scene::arena(42);
    scene.characters.truncate(3);
    scene.lamps = vec![lamp(7, true), lamp(7, false), lamp(9, false)];
    scene.guards = vec![Guard::new(2, (200, 220), (190, 230))];
    let mut game = Game::from_scene(scene);

    assert_eq!(game.characters().len(), 3);
    assert_eq!(game.lamps().len(), 3);
    assert!(game.lamps()[0].caged);
    assert_eq!(game.guards()[0].character, 2);
    assert_eq!(game.guards()[0].mood, Mood::Calm);
    game.light.broken[1] = true;
    assert!(game.lamp_broken(7), "lamps with one id break together");
    assert!(!game.lamp_broken(9));
    assert!(!game.lamp_broken(200), "no such lamp");
    for _ in 0..60 {
        game.step(Input::default());
    }
    assert_eq!(game.world().tick(), 60);
}

/// Epic 4's types change nothing in play yet: lamps, a guard and the torch
/// leave the same world and the same bodies behind.
#[test]
fn lamps_guards_and_the_torch_change_nothing_in_play_yet() {
    let mut scene = scene::arena(42);
    scene.lamps = vec![Lamp {
        id: 0,
        area: [100, 100, 140, 104],
        colour: [26, 217, 255],
        power: 9000,
        caged: false,
    }];
    scene.guards = vec![Guard::new(1, (170, 200), (160, 210))];
    let (mut plain, mut full) = (Game::arena(42), Game::from_scene(scene));
    for tick in 0..240 {
        let held = [Input::RIGHT, Input::FIRE, Input::JUMP, Input::BLADE][tick / 7 % 4];
        let aim = (20, -3);
        let torch = if tick % 9 == 0 { Input::TORCH } else { 0 };
        plain.step(Input { held, aim });
        full.step(Input {
            held: held | torch,
            aim,
        });
        assert_eq!(sim::digest(plain.world()), sim::digest(full.world()));
        for (a, b) in plain.characters().iter().zip(full.characters()) {
            assert_eq!(
                (a.position, a.velocity, a.health, a.energy),
                (b.position, b.velocity, b.health, b.energy),
                "tick {tick}"
            );
        }
    }
}

#[test]
fn bit_9_switches_the_torch_once_per_press() {
    let mut game = Game::arena(42);
    let mut step = |held| {
        game.step(Input { held, aim: (9, 0) });
        let torches: Vec<bool> = game.characters().iter().map(|c| c.torch).collect();
        assert!(!torches[1..].contains(&true), "only the player's");
        torches[0]
    };
    assert_eq!(Input::TORCH, 1 << 9);
    assert!(!step(0));
    assert!(step(Input::TORCH));
    assert!(step(Input::TORCH), "held");
    assert!(step(Input::RIGHT), "released");
    assert!(!step(Input::TORCH | Input::RIGHT));
}

#[test]
fn a_low_body_is_shorter_and_its_centre_follows() {
    let mut c = Character::new((10 * CELL, 20 * CELL), Loadout::default());
    assert_eq!((c.height(), c.centre()), (12, (13 * CELL, 26 * CELL)));
    c.movement.low = true;
    assert_eq!(c.height(), 7);
    assert_eq!(c.centre(), (13 * CELL, 23 * CELL + CELL / 2));
}

#[test]
fn a_scene_without_characters_is_the_bare_world() {
    let scene = scene::Description {
        lamps: vec![Lamp {
            id: 0,
            area: [0, 0, 2, 2],
            colour: [1; 3],
            power: 1,
            caged: false,
        }],
        ..scene::Description::new(sim::scene::chamber(42))
    };
    let mut game = Game::from_scene(scene);
    for _ in 0..600 {
        game.step(Input::default());
    }
    assert_eq!(game.digest(), 0xe21a9531ecc60cbd);
}

#[test]
fn a_scene_with_a_bad_cast_is_refused() {
    let refused = |change: fn(&mut scene::Description)| {
        let mut scene = scene::arena(42);
        change(&mut scene);
        std::panic::catch_unwind(|| Game::from_scene(scene)).is_err()
    };
    assert!(!refused(|_| ()));
    // Four and four more is the limit.
    assert!(!refused(|s| s.characters.extend_from_within(..)));
    assert!(refused(|s| s.characters = vec![s.characters[0]; 9]));
    assert!(refused(|s| s.guards = vec![Guard::new(0, (0, 9), (0, 9))]));
    assert!(refused(|s| s.guards = vec![Guard::new(4, (0, 9), (0, 9))]));
    assert!(refused(
        |s| s.guards = vec![Guard::new(1, (0, 9), (0, 9)); 2]
    ));
}
