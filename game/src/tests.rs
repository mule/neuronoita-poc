use super::*;
use sim::{Cell, Material};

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
        held: Input::NEXT_OUTFIT,
        aim: (9, -8),
    };
    for _ in 0..2 {
        game.step(input);
        let player = &game.characters()[0];
        assert_eq!((player.loadout.ranged, player.loadout.outfit), (0, 1));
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
        for attack in [Input::ATTACK, Input::KICK] {
            let mut game = Game::arena(42);
            game.characters[0].hand = Hand::Sword;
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
    let door = scene::Door {
        area: [90, 91, 92, 93],
        eye: (94, 95),
        needs: 96,
    };
    let build = || {
        let mut scene = scene::arena(42);
        scene.lamps = vec![lamp];
        scene.rooms = vec![room];
        scene.guards = vec![Guard::new(1, (170, 180), (160, 190))];
        scene.door = Some(door);
        let mut game = Game::from_scene(scene);
        game.light.lights = vec![light];
        game
    };
    let noise = |kind| Noise {
        character: 1,
        at: (9, 8),
        kind,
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
        "early": |g| g.characters[1].early = Input::KICK;
        "early ticks": |g| g.characters[1].early_ticks = 2;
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
        "no guard": |g| g.guards.list = Box::default();
        "guard character": |g| g.guards.list[0].character = 2;
        "patrol from": |g| g.guards.list[0].patrol.0 = 1;
        "patrol to": |g| g.guards.list[0].patrol.1 = 1;
        "leash from": |g| g.guards.list[0].leash.0 = 1;
        "leash to": |g| g.guards.list[0].leash.1 = 1;
        "mood": |g| g.guards.list[0].mood = Mood::Curious;
        "suspicion": |g| g.guards.list[0].suspicion = 1;
        "target": |g| g.guards.list[0].target = 1;
        "looks right": |g| g.guards.list[0].looks_right = true;
        "watching": |g| g.guards.list[0].watching = true;
        "aiming": |g| g.guards.list[0].aiming = 1;
        "wait": |g| g.guards.list[0].wait = 1;
        "stuck": |g| g.guards.list[0].stuck = 1;
        "unseen": |g| g.guards.list[0].unseen = 1;
        "startled": |g| g.guards.list[0].startled = 1;
        "hush": |g| g.guards.list[0].hush = 1;
        "stride": |g| g.guards.list[0].stride = 1;
        "no door": |g| g.door = None;
        "door left": |g| g.door.as_mut().unwrap().0.area[0] = 1;
        "door top": |g| g.door.as_mut().unwrap().0.area[1] = 1;
        "door right": |g| g.door.as_mut().unwrap().0.area[2] = 1;
        "door bottom": |g| g.door.as_mut().unwrap().0.area[3] = 1;
        "eye x": |g| g.door.as_mut().unwrap().0.eye.0 = 1;
        "eye y": |g| g.door.as_mut().unwrap().0.eye.1 = 1;
        "door needs": |g| g.door.as_mut().unwrap().0.needs = 1;
        "door charge": |g| g.door.as_mut().unwrap().1.charge = 1;
        "door open": |g| g.door.as_mut().unwrap().1.open = 1;
        "step": |g| g.guards.noises.push(noise(NoiseKind::Walk));
        "running step": |g| g.guards.noises.push(noise(NoiseKind::Run));
        "voice": |g| g.guards.noises.push(noise(NoiseKind::Voice(Mood::Curious)));
        "loud voice": |g| g.guards.noises.push(noise(NoiseKind::Voice(Mood::Alert)));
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

/// Lamps and the torch leave the same world and the same bodies behind.
#[test]
fn lamps_and_the_torch_change_nothing_in_play() {
    let mut scene = scene::arena(42);
    scene.lamps = vec![Lamp {
        id: 0,
        area: [100, 100, 140, 104],
        colour: [26, 217, 255],
        power: 9000,
        caged: false,
    }];
    let (mut plain, mut full) = (Game::arena(42), Game::from_scene(scene));
    for tick in 0..240 {
        let held = [Input::RIGHT, Input::ATTACK, Input::JUMP, Input::SECOND][tick / 7 % 4];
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

const LEVEL: (i16, i16) = (20, -4);

/// One tick with these buttons and a level aim to the right.
fn tick(game: &mut Game, held: u16) -> Character {
    game.step(Input { held, aim: LEVEL });
    game.characters()[0]
}
/// Bolts in flight that this tick fired.
fn shots(game: &Game) -> usize {
    let now = game.world().tick() - 1;
    let bolts = game.bolts().iter().flatten();
    bolts.filter(|b| b.owner == 0 && b.fired_at == now).count()
}

#[test]
fn a_swap_takes_eight_ticks_and_needs_a_new_press() {
    for (hand, attacks) in [(Hand::Sword, false), (Hand::Gun, true)] {
        let mut game = Game::arena(42);
        if hand == Hand::Gun {
            game.characters[0].hand = Hand::Sword;
        }
        // Held all the time. The gun repeats while held, the sword does not.
        let all = Input::SWAP | Input::ATTACK;
        for t in 0..8 {
            let c = tick(&mut game, all);
            assert_eq!((c.hand, c.swap_ticks), (hand, 8 - t), "tick {t}");
            assert_eq!((c.swing.action, shots(&game)), (Action::Idle, 0));
        }
        let c = tick(&mut game, all);
        assert_eq!((c.hand, c.swap_ticks), (hand, 0));
        assert_eq!(shots(&game) == 1, attacks);
        for _ in 0..30 {
            assert_eq!(tick(&mut game, Input::SWAP).hand, hand);
        }
    }
}

/// Random buttons for ten minutes of play, for every character at once.
#[test]
fn a_shot_a_swing_and_a_swap_never_share_a_tick() {
    let mut seed = 7_u64;
    let mut roll = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut world = World::new(200, 60, 1).unwrap();
    let mut cast: Vec<Character> = (0..4)
        .map(|i| Character::new(((20 + 40 * i) * CELL, 20 * CELL), Loadout::default()))
        .collect();
    let mut flying = vec![None; 64];
    let mut bolts = [None; MAX_BOLTS];
    let (mut seen, mut both) = ([0; 5], 0);
    for t in 0..36_000 {
        for c in &mut cast {
            let mut held = c.input.held;
            for bit in [Input::ATTACK, Input::SECOND, Input::KICK, Input::SWAP] {
                if roll(8) == 0 {
                    held ^= bit;
                }
            }
            c.pressed = held & !c.input.held;
            c.input.held = held;
            hands(c);
        }
        let before = cast.clone();
        melee::step(&mut world, &mut cast, &mut flying, &mut []);
        let fired = ranged::step(
            &mut world,
            &mut cast,
            &mut bolts,
            &mut flying,
            &mut Default::default(),
            &mut [],
        );
        for (i, (old, c)) in before.iter().zip(&cast).enumerate() {
            let shot = fired & 1 << i != 0;
            let marked = c.gun_cooldown > old.gun_cooldown.saturating_sub(1);
            assert_eq!(shot, marked, "every shot is reported");
            both += usize::from(shot && old.swing.action != Action::Idle);
            let swing = c.swing.action;
            if shot {
                assert_eq!((swing, c.hand), (Action::Idle, Hand::Gun), "tick {t}");
                seen[usize::from(c.gun_cooldown == items::GUNS[1].interval)] += 1;
            }
            if swing == Action::Blade {
                assert_eq!(c.hand, Hand::Sword, "tick {t}");
            }
            if c.swap_ticks != 0 {
                assert!(!shot && swing == Action::Idle, "tick {t}");
            }
            seen[2 + swing as usize] += 1;
        }
        world.step();
    }
    assert!(seen.iter().all(|&n| n > 500), "{seen:?}");
    assert!(both > 0, "a shot right after the last tick of a swing");
}

#[test]
fn each_button_does_its_part_with_the_weapon_in_hand() {
    use Input as I;
    for (hand, held, bolts, action) in [
        (Hand::Gun, I::ATTACK, 1, Action::Idle),
        (Hand::Gun, I::SECOND, 5, Action::Idle),
        (Hand::Gun, I::SECOND | I::ATTACK, 5, Action::Idle),
        (Hand::Gun, I::KICK, 0, Action::Kick),
        (Hand::Gun, I::KICK | I::SECOND | I::ATTACK, 0, Action::Kick),
        (Hand::Sword, I::ATTACK, 0, Action::Blade),
        (Hand::Sword, I::SECOND, 0, Action::Idle),
        (Hand::Sword, I::KICK, 0, Action::Kick),
        (Hand::Sword, I::KICK | I::ATTACK, 0, Action::Blade),
    ] {
        let mut game = Game::arena(42);
        game.characters[0].hand = hand;
        let c = tick(&mut game, held);
        assert_eq!(
            (shots(&game), c.swing.action),
            (bolts, action),
            "{hand:?} {held}"
        );
        assert_eq!(
            (c.hand, c.input.held),
            (hand, held),
            "held reaches the game"
        );
        // The scatter shot has a flash of its own.
        assert_eq!(game.lights().len(), usize::from(bolts > 0));
        // Held on, the second button gives no other shot and never swaps.
        for _ in 0..60 {
            let c = tick(&mut game, held & I::SECOND);
            assert_eq!((shots(&game), c.hand), (0, hand));
        }
    }
}

#[test]
fn an_early_press_is_kept_for_ten_ticks() {
    // How many ticks after a press the thing happened, if at all.
    let wait = |game: &mut Game, bit: u16, done: &dyn Fn(&Game, &Character) -> bool| {
        (0..40).find(|&t| {
            let c = tick(game, if t == 0 { bit } else { 0 });
            done(game, &c)
        })
    };
    let start = |hand, bit, ticks| {
        let mut game = Game::arena(42);
        game.characters[0].hand = hand;
        for t in 0..ticks {
            tick(&mut game, if t == 0 { bit } else { 0 });
        }
        game
    };
    let fan = |g: &Game, _: &Character| shots(g) == 5;
    let one = |g: &Game, _: &Character| shots(g) == 1;
    let swing = |_: &Game, c: &Character| c.swing.action == Action::Blade && c.swing.age == 0;
    let swap = |_: &Game, c: &Character| c.swap_ticks == items::SWAP_TICKS;

    // A swing starts at 0 and leaves the character free at tick 18.
    for (at, expected) in [(8, None), (9, Some(9)), (17, Some(1)), (18, Some(0))] {
        let mut game = start(Hand::Sword, Input::ATTACK, at);
        assert_eq!(wait(&mut game, Input::ATTACK, &swing), expected, "at {at}");
    }
    // So does a swap.
    for (at, expected) in [(8, None), (9, Some(9)), (17, Some(1)), (18, Some(0))] {
        let mut game = start(Hand::Sword, Input::ATTACK, at);
        assert_eq!(wait(&mut game, Input::SWAP, &swap), expected, "at {at}");
    }
    // The pistol is ready again after 12 ticks, also for the scatter shot.
    for (at, expected) in [(2, None), (3, Some(9)), (12, Some(0))] {
        let mut game = start(Hand::Gun, Input::ATTACK, at);
        assert_eq!(wait(&mut game, Input::ATTACK, &one), expected, "at {at}");
        let mut game = start(Hand::Gun, Input::ATTACK, at);
        assert_eq!(wait(&mut game, Input::SECOND, &fan), expected, "at {at}");
    }
    // Used once, and with the weapon that is in hand by then.
    let mut game = start(Hand::Gun, Input::SWAP, 1);
    assert_eq!(wait(&mut game, Input::ATTACK, &swing), Some(7));
    for _ in 0..40 {
        assert!(
            tick(&mut game, 0).swing.age > 0 || game.characters()[0].swing.action == Action::Idle
        );
    }
    let mut game = start(Hand::Sword, Input::SWAP, 1);
    assert_eq!(wait(&mut game, Input::ATTACK, &one), Some(7));
    assert_eq!(wait(&mut game, 0, &one), None);
}

/// A swap that waits for a swing or a kick comes in the tick that ends it,
/// before anything held or pressed there can attack.
#[test]
fn a_waiting_swap_lets_no_attack_in_first() {
    use Input as I;
    for (hand, first, end) in [
        (Hand::Gun, I::KICK, 16),
        (Hand::Sword, I::KICK, 16),
        (Hand::Sword, I::ATTACK, 18),
    ] {
        // Pressed before the last tick, and in it.
        for at in [end - 6, end] {
            for also in [0, I::ATTACK, I::SECOND, I::KICK] {
                for held in [0, I::ATTACK] {
                    let what = format!("{hand:?} {first} at {at} also {also} held {held}");
                    let mut game = Game::arena(42);
                    game.characters[0].hand = hand;
                    tick(&mut game, first);
                    for t in 1..=end {
                        let press = if t == at { I::SWAP | also } else { 0 };
                        // Held after the first press, which it could be part of.
                        let held = if t > 1 { held } else { 0 };
                        let c = tick(&mut game, press | held);
                        assert_eq!(shots(&game), 0, "{what}, tick {t}");
                        let swapped = c.hand != hand;
                        assert_eq!(swapped, t == end, "{what}, tick {t}");
                    }
                    let c = game.characters()[0];
                    assert_eq!(c.swing.action, Action::Idle, "{what}");
                    assert_eq!((c.swap_ticks, c.early), (items::SWAP_TICKS, 0), "{what}");
                }
            }
        }
    }
}

#[test]
fn an_attack_leaves_no_other_press_behind() {
    use Input as I;
    for hand in [Hand::Gun, Hand::Sword] {
        for held in [
            I::KICK | I::ATTACK,
            I::KICK | I::SECOND,
            I::ATTACK | I::SECOND,
            I::KICK | I::ATTACK | I::SECOND,
        ] {
            let mut game = Game::arena(42);
            game.characters[0].hand = hand;
            let now = tick(&mut game, held);
            assert_eq!((now.early, now.early_ticks), (0, 0), "{hand:?} {held}");
            // The same press during a kick gives the same attack after it.
            let mut game = Game::arena(42);
            game.characters[0].hand = hand;
            tick(&mut game, I::KICK);
            for _ in 1..10 {
                tick(&mut game, 0);
            }
            tick(&mut game, held);
            let later = (11..=16).map(|_| tick(&mut game, 0)).last().unwrap();
            assert_eq!(later.swing.action, now.swing.action, "{hand:?} {held}");
            assert_eq!(later.gun_cooldown, now.gun_cooldown, "{hand:?} {held}");
        }
    }
}

#[test]
fn some_early_presses_are_forgotten() {
    // A parry asked for with the sword never becomes a scatter shot.
    for held in [Input::SECOND, Input::SECOND | Input::SWAP] {
        let mut game = Game::arena(42);
        game.characters[0].hand = Hand::Sword;
        tick(&mut game, held);
        for _ in 0..40 {
            tick(
                &mut game,
                (Input::SWAP | Input::SECOND)
                    & if held & Input::SWAP == 0 {
                        !0
                    } else {
                        Input::SECOND
                    },
            );
            assert_eq!(shots(&game), 0);
        }
        assert_eq!(game.characters()[0].hand, Hand::Gun);
    }
    // A scatter shot that waits for the gun is gone once the sword comes out.
    let mut game = Game::arena(42);
    tick(&mut game, Input::ATTACK);
    tick(&mut game, Input::SECOND);
    assert_eq!(game.characters()[0].early, Input::SECOND);
    assert_eq!(tick(&mut game, Input::SWAP).early, 0);
    // Two turns of the wheel swap once.
    let mut game = Game::arena(42);
    for t in 0..40 {
        let c = tick(&mut game, if t % 2 == 0 && t < 8 { Input::SWAP } else { 0 });
        assert_eq!(c.hand, Hand::Sword);
    }
    // Death forgets, and a new life starts with the gun and no torch.
    let mut game = Game::arena(42);
    tick(&mut game, Input::SWAP | Input::TORCH);
    tick(&mut game, Input::KICK);
    game.characters[0].pending_damage = u16::MAX;
    for _ in 0..70 {
        let c = tick(&mut game, 0);
        assert_eq!(c.swing.action, Action::Idle);
        assert!(c.health == 0 || c.early == 0);
    }
    let c = game.characters()[0];
    assert_eq!((c.health, c.hand, c.torch), (FULL_HEALTH, Hand::Gun, false));
    assert_eq!((c.early, c.early_ticks, c.swap_ticks), (0, 0, 0));
}

/// Shots pass through the cell under the pointer and slashes cut it, from both
/// poses, at every height within a cell and in both directions.
#[test]
fn attacks_go_from_the_shoulder_to_the_pointed_cell() {
    for low in [false, true] {
        for part in [0, 100, 128, 200, 255] {
            for (dx, dy) in [
                (9, 0),
                (9, 5),
                (-10, 3),
                (7, -9),
                (-8, -8),
                (0, 9),
                (3, -11),
            ] {
                let mut c = Character::new((57 * CELL + 128, 50 * CELL + part), Loadout::default());
                c.movement.low = low;
                let (x, y) = c.shoulder();
                assert_eq!((x, y), (60 * CELL, 52 * CELL + 128));
                let target = (60 + dx, 52 + dy);
                let centre = c.centre();
                c.input.aim = (
                    (target.0 - centre.0.div_euclid(CELL)) as i16,
                    (target.1 - centre.1.div_euclid(CELL)) as i16,
                );
                assert_eq!(c.aim(), (dx, dy));
                let metal = || {
                    let mut world = World::new(120, 100, 1).unwrap();
                    // Mirrored bolts start one step to the left of the line.
                    for x in if dx < 0 {
                        target.0 - 1..=target.0
                    } else {
                        target.0..=target.0
                    } {
                        world.set(
                            x as u32,
                            target.1 as u32,
                            sim::Cell::new(sim::Material::Alloy),
                        );
                    }
                    world
                };
                let gone = |world: &World| {
                    world
                        .cells()
                        .iter()
                        .all(|c| c.material != sim::Material::Alloy)
                };

                let mut world = metal();
                let mut flying = vec![None; 64];
                let mut shooter = [Character {
                    pressed: Input::ATTACK,
                    ..c
                }];
                let mut bolts = [None];
                for _ in 0..6 {
                    ranged::step(
                        &mut world,
                        &mut shooter,
                        &mut bolts,
                        &mut flying,
                        &mut Default::default(),
                        &mut [],
                    );
                    shooter[0].pressed = 0;
                }
                assert!(gone(&world), "shot low {low} {part} {dx},{dy}");

                let mut world = metal();
                let mut fencer = [Character {
                    pressed: Input::ATTACK,
                    hand: Hand::Sword,
                    ..c
                }];
                for _ in 0..12 {
                    melee::step(&mut world, &mut fencer, &mut flying, &mut []);
                    fencer[0].pressed = 0;
                }
                let left = &world.get(target.0 as u32, target.1 as u32).unwrap();
                assert_eq!(
                    left.material,
                    sim::Material::Empty,
                    "slash low {low} {part} {dx},{dy}"
                );
            }
        }
    }
    // No aim, and an aim at the shoulder itself, go level to the front.
    for (facing_right, x) in [(true, 1), (false, -1)] {
        for aim in [(0, 0), (0, -4)] {
            let mut c = Character::new((0, 0), Loadout::default());
            (c.facing_right, c.input.aim) = (facing_right, aim);
            assert_eq!(c.aim(), (x, 0));
        }
    }
}

/// Level shots over metal of 8 and 10 cells height, both ways.
#[test]
fn standing_shots_clear_low_cover_and_crouched_ones_do_not() {
    for (low, cover, passes) in [
        (false, 8, true),
        (false, 9, true),
        (false, 10, false),
        (true, 4, true),
        (true, 8, false),
        (true, 10, false),
    ] {
        for side in [1, -1] {
            let mut world = World::new(121, 60, 1).unwrap();
            for y in 50 - cover..60 {
                for x in 58..63 {
                    world.set(x, y as u32, sim::Cell::new(sim::Material::Alloy));
                }
            }
            for (x, y) in (0..121).flat_map(|x| (50..60).map(move |y| (x, y))) {
                world.set(x, y, sim::Cell::new(sim::Material::Alloy));
            }
            let stand =
                |x: i32| Character::new((x * CELL + 128, (50 - HEIGHT) * CELL), Loadout::default());
            let mut shooter = stand(if side > 0 { 40 } else { 75 });
            shooter.movement.grounded = true;
            let target = stand(if side > 0 { 75 } else { 40 });
            let mut game = Game::from_scene(scene::Description {
                characters: vec![shooter, target],
                ..scene::Description::new(world)
            });
            let held = if low { Input::DOWN } else { 0 };
            for t in 0..20 {
                let rows = game.characters()[0].shoulder_rows() as i16;
                let shot = if t == 5 { Input::ATTACK } else { 0 };
                game.step(Input {
                    held: held | shot,
                    aim: (side * 30, -rows),
                });
                assert_eq!(game.characters()[0].movement.low, low);
            }
            let hit = game.characters()[1].health < FULL_HEALTH;
            assert_eq!(hit, passes, "low {low} cover {cover} side {side}");
        }
    }
}

/// A door of these half cells that is lit from the start, after enough ticks to
/// open it all.
fn opened(area: [i16; 4], world: &mut World) -> scene::DoorState {
    let door = scene::Door {
        area,
        eye: (0, 0),
        needs: 1,
    };
    let mut state = scene::DoorState::default();
    for _ in 0..usize::from(scene::CHARGED) + 300 {
        door.step(&mut state, world, 1);
    }
    state
}

#[test]
fn a_door_may_have_any_size_and_place() {
    let full = || {
        let mut world = World::new(20, 300, 1).unwrap();
        for (x, y) in (0..300).flat_map(|y| (0..20).map(move |x| (x, y))) {
            world.set(x, y, Cell::new(Material::Alloy)).unwrap();
        }
        world
    };
    let (low, high) = (i16::MIN, i16::MAX);
    // The rows that open, and how many cells of the world do.
    for (area, open, gone) in [
        ([4, 4, 10, 12], 4, 3 * 4),
        ([0, 0, 40, 20], 10, 20 * 10),
        ([-6, -6, 4, 6], 6, 2 * 3),
        ([-7, -7, 3, 5], 6, 2),
        ([36, 590, 50, 620], 15, 2 * 5),
        ([0, 0, 10, 600], 255, 5 * 255),
        ([low, low, high, high], 255, 0),
        ([0, low, 10, 20], 255, 5 * 10),
        ([10, 20, 4, 10], 0, 0),
    ] {
        let mut world = full();
        let state = opened(area, &mut world);
        let empty = |c: &&Cell| c.material == Material::Empty;
        let holes = world.cells().iter().filter(empty).count();
        assert_eq!((state.open, holes), (open, gone), "{area:?}");
    }
}

#[test]
fn a_door_keeps_what_came_in_through_a_cut() {
    use sim::Material::{Alloy, Coolant, Regolith};
    let mut world = World::new(20, 20, 1).unwrap();
    for (x, y) in (4..12).flat_map(|y| (4..7).map(move |x| (x, y))) {
        let material = match y {
            6 => Regolith,
            8 => Coolant,
            _ => Alloy,
        };
        world.set(x, y, Cell::new(material)).unwrap();
    }
    assert_eq!(opened([8, 8, 14, 24], &mut world).open, 8);
    let count = |m| world.cells().iter().filter(|c| c.material == m).count();
    assert_eq!([Alloy, Regolith, Coolant].map(count), [0, 3, 3]);
}
