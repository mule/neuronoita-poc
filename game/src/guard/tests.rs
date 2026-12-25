use super::*;
use crate::{FULL_HEALTH, Hand, Lamp, Loadout, RoomLight, items, light::UNIT, scene};
use sim::{Cell, Material};

const FLOOR: i32 = 60;
const DARK: u32 = 0;
/// 253 of 255.
const BRIGHT: u32 = 1 << 20;
const LEVEL: (i16, i16) = (40, -4);

type Fill = (Material, [i32; 4]);

fn paint(w: &mut World, m: Material, [x0, y0, x1, y1]: [i32; 4]) {
    for y in y0..y1 {
        for x in x0..x1 {
            w.set(x as u32, y as u32, Cell::new(m)).unwrap();
        }
    }
}
fn body(x: i32, loadout: Loadout) -> Character {
    Character::new((x * CELL, (FLOOR - HEIGHT) * CELL), loadout)
}
/// A hall 320 cells wide with even light. The player's left edge is at `you`.
/// Each guard stands at its post and looks to the given side.
fn scene(light: u32, fill: &[Fill], you: i32, guards: &[(i32, bool)]) -> scene::Description {
    let mut world = World::new(320, 80, 42).unwrap();
    paint(&mut world, Alloy, [0, FLOOR, 320, 80]);
    for &(m, area) in fill {
        paint(&mut world, m, area);
    }
    let mut scene = scene::Description::new(world);
    scene.characters.push(body(you, Loadout::default()));
    for (i, &(x, looks_right)) in guards.iter().enumerate() {
        scene.characters.push(body(x, items::GUARD));
        scene.guards.push(Guard {
            looks_right,
            ..Guard::new(i as u8 + 1, (x, x), (x, x))
        });
    }
    if light > 0 {
        let area = [0, 0, 640, 160];
        scene.rooms.push(RoomLight { area, light });
    }
    scene
}
fn hall(light: u32, fill: &[Fill], you: i32, guards: &[(i32, bool)]) -> Game {
    Game::from_scene(scene(light, fill, you, guards))
}
fn duck(c: &mut Character) {
    c.movement.low = true;
    c.position.1 += (HEIGHT - LOW) * CELL;
}
/// The first guard after this many looks at a scene that does not move.
fn stare(game: &Game, looks: u32) -> Guard {
    let mut g = game.guards.list[0];
    for _ in 0..looks {
        g.think(game, None);
    }
    g
}
fn run(game: &mut Game, held: u16, ticks: u32) {
    for _ in 0..ticks {
        game.step(Input { held, aim: LEVEL });
    }
}
fn set_mood(game: &mut Game, i: usize, mood: Mood) {
    let g = &mut game.guards.list[i];
    (g.mood, g.suspicion) = (mood, [0, 500, 900][mood as usize]);
}
/// The guard in slot `i` has fired in the last tick.
fn fired(game: &Game, i: usize) -> bool {
    let tick = game.world().tick();
    let mut bolts = game.bolts().iter().flatten();
    bolts.any(|b| usize::from(b.owner) == i && b.fired_at + 1 == tick)
}

// ---- Sight ----

#[test]
fn sight_follows_the_table() {
    assert_eq!(reach(0, false), (34, 80));
    assert_eq!(reach(255, false), (240, 240));
    assert_eq!(reach(0, true), (22, 52));
    // Shrunk first, then capped at 240.
    assert_eq!(reach(255, true), (156, 240));
    assert_eq!(reach(128, false), (137, 240));
    for v in 1..=255 {
        for low in [false, true] {
            let (was, now) = (reach(v - 1, low), reach(v, low));
            assert!(now.0 >= was.0 && now.1 >= was.1 && now.0 <= now.1);
        }
    }
}

#[test]
fn sure_sight_ends_where_the_table_says_and_the_back_sees_nothing() {
    for (light, low, sure) in [(DARK, false, 34), (DARK, true, 22), (BRIGHT, false, 238)] {
        let look = |away: i32, right: bool| {
            let mut game = hall(light, &[], 290 - away, &[(290, right)]);
            if low {
                duck(&mut game.characters[0]);
            }
            stare(&game, 1)
        };
        let at = |away| look(away, false);
        assert_eq!((at(sure).aiming, at(sure).watching), (1, true), "{sure}");
        assert_eq!(at(sure + 1).aiming, 0, "{sure}");
        assert_eq!(look(20, true).aiming, 0);
        assert!(!look(20, true).watching);
    }
    // It feels someone within five cells on any side.
    let back = |away| stare(&hall(DARK, &[], 100 - away, &[(100, true)]), 1).watching;
    assert!(back(5) && !back(6));
    // Too steep: 30 cells up on 40.
    let mut game = hall(BRIGHT, &[], 100, &[(140, false)]);
    game.characters[0].position.1 -= 30 * CELL;
    assert!(!stare(&game, 1).watching);
    game.characters[0].position.1 += 12 * CELL;
    assert!(stare(&game, 1).watching);
}

/// Further out only movement and full light catch the eye, slowly, and never
/// for certain.
#[test]
fn the_middle_zone_is_slow_and_never_certain() {
    let look = |away: i32, light: u32, low: bool, speed: i32, looks: u32| {
        let mut game = hall(light, &[], 200 - away, &[(200, false)]);
        game.characters[0].velocity.0 = speed;
        if low {
            duck(&mut game.characters[0]);
        }
        stare(&game, looks)
    };
    let still = look(48, DARK, false, 0, 400);
    assert!(still.watching && still.aiming == 0 && still.suspicion == 0);
    let moving = look(48, DARK, false, 300, 60);
    assert_eq!((moving.mood, moving.suspicion), (Mood::Calm, 240));
    let long = look(48, DARK, false, 300, 2000);
    assert_eq!((long.mood, long.suspicion), (Mood::Curious, 600));
    assert_eq!(look(48, DARK, true, 300, 60).suspicion, 120);
    assert_eq!(look(81, DARK, false, 300, 60).suspicion, 0);
    // Lit, but beyond the 139 cells of sure sight.
    let lit = look(170, 7300, false, 0, 100);
    assert_eq!((lit.aiming, lit.suspicion), (0, 100));
    // Up close all of it is certain.
    assert_eq!(look(10, DARK, false, 0, 40).mood, Mood::Alert);
    assert_eq!(look(100, BRIGHT, false, 0, 60).mood, Mood::Alert);
}

#[test]
fn metal_and_dust_block_sight() {
    for m in [Alloy, Regolith] {
        let wall = [(m, [120, 20, 121, FLOOR])];
        let game = hall(BRIGHT, &wall, 100, &[(140, false)]);
        assert!(!stare(&game, 1).watching, "{m:?}");
    }
    let steam = [(Steam, [120, 20, 121, FLOOR])];
    assert!(stare(&hall(BRIGHT, &steam, 100, &[(140, false)]), 1).watching);
}

/// A small lamp behind someone in the dark gives them away.
#[test]
fn an_outline_counts_as_light() {
    let see = |fill: &[Fill]| {
        let mut scene = scene(DARK, fill, 150, &[(200, false)]);
        scene.lamps.push(Lamp {
            id: 0,
            area: [236, 98, 240, 102],
            colour: [255; 3],
            power: UNIT,
            caged: false,
        });
        let game = Game::from_scene(scene);
        let g = stare(&game, 1);
        (game.guard_sight(0).0, game.visibility(0), g.aiming)
    };
    let (sure, visible, aiming) = see(&[]);
    assert!(visible < light::HIDDEN && sure > 50, "{visible} {sure}");
    assert_eq!(aiming, 1);
    // A wall right behind hides the light.
    let (sure, _, aiming) = see(&[(Alloy, [140, 20, 146, FLOOR])]);
    assert!(sure < 40, "{sure}");
    assert_eq!(aiming, 0);
}

#[test]
fn the_lamp_decides_who_is_seen() {
    for broken in [false, true] {
        let mut scene = scene(DARK, &[], 100, &[(200, false)]);
        scene.lamps.push(Lamp {
            id: 0,
            area: [200, 60, 212, 64],
            colour: [255; 3],
            power: 6 * UNIT,
            caged: false,
        });
        let mut game = Game::from_scene(scene);
        if broken {
            game.break_lamp(0);
            run(&mut game, 0, 1);
        }
        run(&mut game, 0, 120);
        let g = game.guards()[0];
        assert_eq!(g.mood == Mood::Alert, !broken, "{g:?}");
        assert_eq!(g.suspicion == 0, broken, "{g:?}");
    }
}

/// Legs below a hanging wall are enough, and a shot goes at them.
#[test]
fn legs_in_a_low_gap_are_watched_and_shot_at() {
    let wall = [(Alloy, [106, 10, 109, FLOOR - 5])];
    let mut game = hall(BRIGHT, &wall, 98, &[(150, false)]);
    let (eye, [head, middle, shins]) = (eye(&game.characters[1]), points(&game.characters[0]));
    let w = game.world();
    assert!(!clear(w, eye, head) && !clear(w, eye, middle) && clear(w, eye, shins));
    run(&mut game, 0, 1);
    assert!(game.guards()[0].watching);
    let mut hurt = false;
    for _ in 0..120 {
        run(&mut game, 0, 1);
        hurt |= game.characters()[0].health < FULL_HEALTH;
    }
    assert!(hurt);
}

#[test]
fn low_cover_hides_a_low_body_and_the_head_above_it_is_shot_at() {
    let cover = [(Alloy, [108, FLOOR - 8, 112, FLOOR])];
    for low in [false, true] {
        let mut game = hall(BRIGHT, &cover, 100, &[(170, false)]);
        let held = if low { Input::DOWN } else { 0 };
        run(&mut game, held, 1);
        game.guards.list[0].suspicion = 0;
        let (mut hurt, mut watched) = (false, false);
        for _ in 0..150 {
            run(&mut game, held, 1);
            hurt |= game.characters()[0].health < FULL_HEALTH;
            watched |= game.guards()[0].watching;
        }
        assert_eq!((watched, hurt), (!low, !low));
    }
}

// ---- Hearing ----

#[test]
fn every_noise_is_heard_as_far_as_the_table_says() {
    type Act = fn(&mut Character);
    let table: [(&str, i32, i32, u8, u16, Act); 7] = [
        ("shot", 55, 0, 1, 500, |_| ()),
        ("jet", 40, 0, 0, 70, |c| c.movement.jet = true),
        ("landing", 30, 400, 0, 70, |c| c.movement.grounded = true),
        ("running", 24, 0, 0, 70, |c| {
            c.movement.grounded = true;
            c.velocity.0 = -300;
        }),
        ("soft landing", 12, 400, 0, 70, |c| {
            c.movement.grounded = true;
            duck(c);
        }),
        ("crouched steps", -1, 0, 0, 0, |c| {
            c.movement.grounded = true;
            c.velocity.0 = 300;
            duck(c);
        }),
        ("standing", -1, 0, 0, 0, |c| c.movement.grounded = true),
    ];
    for (name, radius, falling, shots, gain, act) in table {
        for away in 1..70 {
            // Behind its back and behind a wall.
            let wall = [(Alloy, [202, 0, 203, FLOOR])];
            let mut game = hall(DARK, &wall, 200 - away, &[(204, true)]);
            act(&mut game.characters[0]);
            let c = game.characters[0];
            let from = if shots > 0 { eye(&c) } else { feet(&c) };
            let near = distance(eye(&game.characters[1]), from) <= radius;
            hear(&mut game, falling, shots);
            let g = game.guards()[0];
            assert_eq!(g.suspicion, if near { gain } else { 0 }, "{name} {away}");
            if near {
                assert_eq!(g.target, eye(&c).0, "{name}");
            }
            for _ in 0..1000 {
                hear(&mut game, falling, shots);
            }
            assert!(game.guards()[0].suspicion <= 600, "{name}");
        }
    }
}

#[test]
fn running_behind_a_guard_is_heard_and_creeping_is_not() {
    for (held, loud) in [(0, true), (Input::DOWN, false)] {
        let mut game = hall(DARK, &[], 80, &[(100, true)]);
        run(&mut game, held, 2);
        for tick in 0..60 {
            let way = [Input::RIGHT, Input::LEFT][tick / 15 % 2];
            run(&mut game, held | way, 1);
        }
        assert_eq!(game.guards()[0].suspicion > 0, loud);
    }
}

/// The guard comes to look, finds nobody and goes back.
#[test]
fn a_noise_brings_a_guard_who_searches_and_returns() {
    // Its torch must not find the player.
    let wall = [(Alloy, [50, 0, 52, FLOOR])];
    let mut game = hall(DARK, &wall, 40, &[(150, true)]);
    game.guards.list[0].leash = (60, 200);
    game.guards.list[0].alarm(100);
    let (mut turned, mut nearest) = (0, 150);
    for tick in 1..900 {
        run(&mut game, 0, 1);
        let c = &game.characters()[1];
        if turned == 0 && !c.facing_right {
            turned = tick;
        }
        nearest = nearest.min(c.position.0 / CELL);
    }
    assert_eq!(turned, i32::from(STARTLED), "it starts first");
    assert!((95..=100).contains(&nearest), "{nearest}");
    let (g, c) = (game.guards()[0], game.characters()[1]);
    assert_eq!((g.mood, g.suspicion), (Mood::Calm, 0));
    assert!((c.position.0 / CELL - 150).abs() <= 2 && c.facing_right);
}

// ---- Lamps, blows and plates ----

fn lamp_scene(fill: &[Fill], guard: (i32, bool), caged: bool) -> Game {
    let mut scene = scene(DARK, fill, 60, &[guard]);
    scene.guards[0].leash = (0, 300);
    scene.lamps.push(Lamp {
        id: 4,
        area: [200, 98, 204, 102],
        colour: [255; 3],
        power: UNIT / 8,
        caged,
    });
    Game::from_scene(scene)
}

#[test]
fn a_bolt_breaks_a_lamp_and_whoever_could_see_it_comes() {
    let wall: [Fill; 1] = [(Alloy, [170, 0, 172, FLOOR])];
    for (fill, comes) in [(&[][..], true), (&wall[..], false)] {
        // Too far away to hear the shot or to see the player.
        let mut game = lamp_scene(fill, (220, false), false);
        run(&mut game, Input::ATTACK, 1);
        run(&mut game, 0, 30);
        assert!(game.lamp_broken(4));
        let g = game.guards()[0];
        assert_eq!(g.suspicion > 0, comes);
        if comes {
            assert_eq!((g.mood, g.target), (Mood::Curious, 101));
            run(&mut game, 0, 60);
            assert!(game.characters()[1].position.0 / CELL < 215);
        }
        // The next bolt meets nothing there.
        run(&mut game, Input::ATTACK, 1);
        run(&mut game, 0, 10);
        assert!(
            game.bolts()
                .iter()
                .flatten()
                .any(|b| b.position.0 / CELL > 110)
        );
    }
}

#[test]
fn a_bolt_passes_a_caged_lamp() {
    let mut game = lamp_scene(&[], (290, false), true);
    run(&mut game, Input::ATTACK, 1);
    run(&mut game, 0, 10);
    assert!(!game.lamp_broken(4));
    assert!(
        game.bolts()
            .iter()
            .flatten()
            .any(|b| b.position.0 / CELL > 110)
    );
    // It saw no more than the flash of the gun.
    assert!(game.guards()[0].suspicion <= 6);
}

/// Bolts from the front do nothing, from behind they do full damage.
#[test]
fn a_chest_plate_stops_bolts_from_the_front_only() {
    for (looks_right, you, loss) in [(false, 40, 0), (true, 40, 1200), (true, 10, 1200)] {
        let mut game = hall(DARK, &[], you, &[(100, looks_right)]);
        run(&mut game, Input::ATTACK, 1);
        run(&mut game, 0, 16);
        let c = &game.characters()[1];
        assert_eq!(FULL_HEALTH - c.health, loss, "{looks_right}");
        let g = game.guards()[0];
        assert!(g.suspicion >= FULL - 1);
        // From the front the gun's flash shows the player. Behind its back it
        // knows the side the bolt came from, not from how far.
        assert_eq!(g.target, if looks_right { 63 } else { 43 });
    }
}

#[test]
fn what_a_cut_does_depends_on_what_the_guard_knows() {
    use Mood::*;
    for (mood, front, loss) in [
        (Calm, true, 100),
        (Calm, false, 100),
        (Curious, true, 20),
        (Curious, false, 100),
        (Alert, true, 20),
        (Alert, false, 35),
    ] {
        for mirrored in [false, true] {
            let x = if mirrored { 90 } else { 110 };
            let mut game = hall(DARK, &[], 100, &[(x, front == mirrored)]);
            set_mood(&mut game, 0, mood);
            game.characters[0].hand = Hand::Sword;
            let aim = (if mirrored { -9 } else { 9 }, -4);
            let mut least = FULL_HEALTH;
            for tick in 0..12 {
                let held = if tick == 0 { Input::ATTACK } else { 0 };
                game.step(Input { held, aim });
                least = least.min(game.characters()[1].health);
            }
            assert_eq!(FULL_HEALTH - least, loss * 60, "{mood:?} {front}");
            // Whoever survives a cut knows of it.
            if least > 0 {
                assert_ne!(game.guards()[0].mood, Calm);
            }
        }
    }
}

#[test]
fn a_kick_hurts_a_little_and_wakes_the_guard() {
    let mut game = hall(DARK, &[], 100, &[(108, true)]);
    run(&mut game, Input::KICK, 1);
    run(&mut game, 0, 8);
    assert_eq!(FULL_HEALTH - game.characters()[1].health, 600);
    assert!(game.guards()[0].suspicion >= ALARM);
}

// ---- Shooting ----

#[test]
fn shots_need_eighteen_ticks_of_sure_sight_and_come_every_45() {
    let mut game = hall(BRIGHT, &[], 60, &[(160, false)]);
    set_mood(&mut game, 0, Mood::Alert);
    game.guards.list[0].suspicion = FULL;
    let mut shots = vec![];
    for tick in 1..=150 {
        let before = game.guards()[0].aiming;
        run(&mut game, 0, 1);
        if fired(&game, 1) {
            assert!(before >= AIMS);
            shots.push(tick);
        }
        // Keep the player standing.
        game.characters[0].health = FULL_HEALTH;
    }
    assert_eq!(shots, [19, 64, 109]);
    let bolt = items::GUNS[usize::from(items::GUARD.ranged)].damage;
    assert_eq!(bolt, 20);
}

#[test]
fn losing_the_player_starts_the_aiming_again() {
    let wall = [100, 10, 102, FLOOR];
    let mut game = hall(BRIGHT, &[], 60, &[(160, false)]);
    game.guards.list[0].suspicion = FULL;
    // Never 18 ticks at a time.
    for tick in 0..600 {
        let m = if tick % 20 < 18 { Empty } else { Alloy };
        paint(&mut game.world, m, wall);
        game.guards.list[0].suspicion = FULL;
        run(&mut game, 0, 1);
        assert!(!fired(&game, 1), "tick {tick}");
        assert!(game.guards()[0].aiming <= 18);
    }
    paint(&mut game.world, Empty, wall);
    let first = (1..60).find(|_| {
        run(&mut game, 0, 1);
        fired(&game, 1)
    });
    // The two last ticks of the loop were blind.
    assert_eq!(first, Some(19));
}

/// A press that found no free bolt is not kept for later.
#[test]
fn a_shot_without_room_is_forgotten() {
    let mut game = hall(BRIGHT, &[], 60, &[(160, false)]);
    game.guards.list[0].suspicion = FULL;
    let slow = crate::Bolt {
        owner: 0,
        gun: 0,
        position: (10 * CELL, 10 * CELL),
        velocity: (0, 0),
        remaining: i32::MAX,
        fired_at: 0,
        hits: 0,
    };
    game.bolts.fill(Some(slow));
    run(&mut game, 0, 25);
    assert!(game.guards()[0].aiming > AIMS);
    game.bolts.fill(None);
    paint(&mut game.world, Alloy, [100, 10, 102, FLOOR]);
    for _ in 0..20 {
        run(&mut game, 0, 1);
        assert!(!fired(&game, 1));
    }
}

#[test]
fn guards_crouch_only_where_it_helps() {
    let ducks = |mood: Mood, fill: &[Fill], cooldown: u8| {
        let mut game = hall(DARK, fill, 5, &[(160, false)]);
        set_mood(&mut game, 0, mood);
        game.guards.list[0].target = 160 + WIDTH / 2;
        game.characters[1].gun_cooldown = cooldown;
        let mut g = game.guards.list[0];
        g.think(&game, None).held & Input::DOWN != 0
    };
    let gap = [(Alloy, [140, 20, 154, FLOOR - 9])];
    let cover = [(Alloy, [154, FLOOR - 8, 158, FLOOR])];
    assert!(ducks(Mood::Curious, &gap, 0));
    assert!(!ducks(Mood::Curious, &[], 0) && !ducks(Mood::Calm, &gap, 0));
    assert!(ducks(Mood::Alert, &cover, 40));
    assert!(!ducks(Mood::Alert, &cover, 5) && !ducks(Mood::Alert, &[], 40));
}

/// It ducks and is blind again and again, but the fight goes on.
#[test]
fn a_guard_behind_cover_never_turns_its_back_in_a_fight() {
    let cover = [(Alloy, [150, FLOOR - 8, 154, FLOOR])];
    let mut game = hall(BRIGHT, &cover, 80, &[(158, false)]);
    let (mut shots, mut ducked) = (0, 0);
    for tick in 0..900 {
        run(&mut game, 0, 1);
        game.characters[0].health = FULL_HEALTH;
        shots += u32::from(fired(&game, 1));
        ducked += u32::from(game.characters()[1].movement.low);
        assert!(!game.characters()[1].facing_right, "tick {tick}");
    }
    assert!(shots > 10 && ducked > 200, "{shots} {ducked}");
}

/// Its leash keeps it from walking there, not from looking.
#[test]
fn a_posted_guard_faces_a_hit_and_a_noise_behind_it() {
    // A bolt from beyond hearing, with the time to start first.
    let mut game = hall(DARK, &[], 40, &[(100, true)]);
    run(&mut game, Input::ATTACK, 1);
    let mut ticks = [0, 0];
    for tick in 1..60 {
        run(&mut game, 0, 1);
        let c = game.characters()[1];
        if ticks[0] == 0 && c.health < FULL_HEALTH {
            ticks[0] = tick;
        }
        if ticks[1] == 0 && !c.facing_right {
            ticks[1] = tick;
        }
    }
    assert!(ticks[0] > 0 && ticks[1] - ticks[0] == 15, "{ticks:?}");

    // One that wonders already turns at once, and later looks round again.
    let wall = [(Alloy, [50, 0, 52, FLOOR])];
    let mut game = hall(DARK, &wall, 20, &[(100, true)]);
    set_mood(&mut game, 0, Mood::Curious);
    game.guards.list[0].target = 140;
    run(&mut game, 0, 10);
    assert!(game.characters()[1].facing_right);
    game.guards.list[0].notice(80, 70, DOUBT);
    run(&mut game, 0, 1);
    assert!(!game.characters()[1].facing_right);
    let turned = (1..100).find(|_| {
        run(&mut game, 0, 1);
        game.characters()[1].facing_right
    });
    assert_eq!(turned, Some(79));
}

/// A guard that dropped off its ledge cannot climb back. It walks up and down
/// where it is, also when that is a narrow place.
#[test]
fn a_guard_that_cannot_get_back_patrols_where_it_is() {
    for (posted, wall, range) in [(true, 20, 30), (false, 20, 30), (false, 126, 12)] {
        let fill = [
            (Alloy, [150, FLOOR - 8, 170, FLOOR]),
            (Alloy, [wall, 0, wall + 2, FLOOR]),
        ];
        let mut scene = scene(DARK, &fill, 5, &[(156, false)]);
        scene.characters[1].position.1 -= 8 * CELL;
        scene.guards[0].leash = (60, 300);
        if !posted {
            scene.guards[0].patrol = (152, 162);
        }
        let mut game = Game::from_scene(scene);
        game.guards.list[0].alarm(100);
        run(&mut game, 0, 900);
        assert_eq!(game.guards()[0].mood, Mood::Calm);
        assert_eq!(feet(&game.characters()[1]).1, FLOOR, "it dropped");
        let (mut left, mut right, mut looks) = (320, 0, [0, 0]);
        for _ in 0..1200 {
            run(&mut game, 0, 1);
            let c = game.characters()[1];
            let x = c.position.0 / CELL;
            (left, right) = (x.min(left), x.max(right));
            looks[usize::from(c.facing_right)] += 1;
        }
        assert!(right - left >= range, "{posted} {left} to {right}");
        assert!(looks[0] > 200 && looks[1] > 200, "{looks:?}");
    }
}

#[test]
fn a_bursting_lamp_does_not_distract_an_alert_guard() {
    for (mood, target) in [(Mood::Calm, 250), (Mood::Curious, 250), (Mood::Alert, 63)] {
        let mut game = hall(DARK, &[], 5, &[(150, false)]);
        set_mood(&mut game, 0, mood);
        game.guards.list[0].target = 63;
        let guards = &mut game.guards.list;
        startle(&game.world, &game.characters, guards, (250, 40));
        assert_eq!(game.guards()[0].target, target, "{mood:?}");
    }
}

// ---- Torches ----

#[test]
fn a_guard_that_wonders_lights_its_torch() {
    let mut game = hall(DARK, &[], 20, &[(200, false)]);
    run(&mut game, 0, 5);
    assert!(!game.characters()[1].torch);
    game.guards.list[0].alarm(150);
    let mut lit = 0;
    for _ in 0..600 {
        run(&mut game, 0, 1);
        lit += u32::from(game.characters()[1].torch);
    }
    assert!(lit > 100 && !game.characters()[1].torch, "{lit}");
    assert_eq!(game.guards()[0].mood, Mood::Calm);
}

/// It sees where the beam ends, also when the player is behind it.
#[test]
fn the_end_of_the_players_beam_is_seen() {
    let wall = [(Alloy, [150, 0, 154, FLOOR])];
    let look = |fill: &[Fill], torch: bool, right: bool| {
        let mut game = hall(DARK, fill, 230, &[(190, right)]);
        game.characters[0].torch = torch;
        // Before it turns round to search.
        for _ in 0..100 {
            let aim = (-40, -4);
            game.step(Input { held: 0, aim });
        }
        game.guards()[0]
    };
    let g = look(&wall, true, false);
    assert_eq!((g.suspicion, g.target), (600, 154));
    assert_eq!(look(&wall, false, false).suspicion, 0);
    // In the open a beam ends nowhere.
    assert_eq!(look(&[], true, false).suspicion, 0);
}

// ---- Noises ----

#[test]
fn walking_and_running_guards_make_steps_and_standing_ones_none() {
    let mut game = hall(DARK, &[], 5, &[(150, true)]);
    run(&mut game, 0, 60);
    assert!(game.noises().is_empty());
    let steps = |game: &mut Game, ticks: u32| {
        let mut all = vec![];
        for tick in 0..ticks {
            run(game, 0, 1);
            for n in game.noises() {
                assert_eq!(n.character, 1);
                assert_eq!(n.at, feet(&game.characters()[1]));
                all.push((tick, n.kind));
            }
        }
        all
    };
    let gaps = |all: &[(u32, NoiseKind)]| -> Vec<u32> {
        all.windows(2).map(|w| w[1].0 - w[0].0).collect()
    };
    // On patrol.
    game.guards.list[0].patrol = (150, 240);
    game.guards.list[0].leash = (150, 240);
    let walk = steps(&mut game, 150);
    assert!(walk.len() >= 5 && walk.iter().all(|n| n.1 == NoiseKind::Walk));
    assert!(gaps(&walk).iter().all(|&g| g == 24), "{walk:?}");
    // Chasing.
    set_mood(&mut game, 0, Mood::Alert);
    (game.guards.list[0].suspicion, game.guards.list[0].target) = (999, 240);
    game.characters[1].position.0 = 150 * CELL;
    run(&mut game, 0, 30);
    let fast = steps(&mut game, 45);
    assert!(fast.len() >= 3 && fast.iter().all(|n| n.1 == NoiseKind::Run));
    assert!(gaps(&fast).iter().all(|&g| g == 13), "{fast:?}");
    // Crouched or in the air.
    for low in [true, false] {
        let mut game = hall(DARK, &[], 5, &[(150, true)]);
        let c = &mut game.characters[1];
        (c.velocity.0, c.movement.low, c.movement.grounded) = (128, low, low);
        finish(&mut game, 0);
        assert!(game.noises().is_empty());
        game.characters[1].movement.low = false;
        game.characters[1].movement.grounded = true;
        finish(&mut game, 0);
        assert_eq!(game.noises().len(), 1);
    }
}

#[test]
fn a_rising_mood_is_said_once() {
    let mut game = hall(BRIGHT, &[], 60, &[(160, false)]);
    let mut said = vec![];
    for _ in 0..100 {
        let was = game.guards()[0].mood;
        run(&mut game, 0, 1);
        let now = game.guards()[0].mood;
        for n in game.noises() {
            assert_eq!(n.kind, NoiseKind::Voice(now));
            assert_ne!(was, now);
            assert_eq!(n.at, feet(&game.characters()[1]));
            said.push(now);
        }
    }
    assert_eq!(said, [Mood::Curious, Mood::Alert]);
    // Growing calm is silent.
    paint(&mut game.world, Alloy, [100, 0, 102, FLOOR]);
    for _ in 0..800 {
        run(&mut game, 0, 1);
        assert!(game.noises().is_empty());
    }
    assert_eq!(game.guards()[0].mood, Mood::Calm);
}

// ---- Several guards, death and dummies ----

#[test]
fn a_guard_shoots_past_another() {
    let mut game = hall(BRIGHT, &[], 60, &[(100, false), (140, false)]);
    game.guards.list[1].suspicion = FULL;
    let mut shots = 0;
    let mut hurt = false;
    for _ in 0..60 {
        // The one in front does not know yet.
        game.guards.list[0].forget();
        run(&mut game, 0, 1);
        shots += u32::from(fired(&game, 2));
        assert_eq!(game.characters()[1].health, FULL_HEALTH);
        hurt |= game.characters()[0].health < FULL_HEALTH;
    }
    assert!(shots > 0 && hurt);
}

#[test]
fn two_guards_know_different_things() {
    let wall = [(Alloy, [150, 0, 152, FLOOR])];
    let mut game = hall(BRIGHT, &wall, 60, &[(120, false), (200, false)]);
    run(&mut game, 0, 60);
    let [a, b] = [game.guards()[0], game.guards()[1]];
    assert_eq!((a.mood, b.mood), (Mood::Alert, Mood::Calm));
    assert_eq!((b.suspicion, b.watching), (0, false));
}

/// Unlike the player and the dummies. Only a new game brings it back.
#[test]
fn a_dead_guard_stays_dead() {
    let build = || {
        let mut scene = scene(DARK, &[], 20, &[(200, false), (260, false)]);
        scene.characters.push(body(100, Loadout::default()));
        Game::from_scene(scene)
    };
    let mut game = build();
    set_mood(&mut game, 0, Mood::Alert);
    for i in [0, 1, 3] {
        game.characters[i].pending_damage = FULL_HEALTH;
    }
    for tick in 0..300 {
        run(&mut game, 0, 1);
        let alive: Vec<_> = game.characters().iter().map(|c| c.health > 0).collect();
        assert_eq!(alive, [tick >= 60, false, true, tick >= 60], "tick {tick}");
        let (g, c) = (game.guards()[0], game.characters()[1]);
        assert_eq!((g.mood, g.suspicion, g.aiming), (Mood::Calm, 0, 0));
        assert!(!g.watching && game.noises().is_empty());
        if tick > 0 {
            assert_eq!(c.input, Input::default());
        }
    }
    assert!(build().characters().iter().all(|c| c.health > 0));
}

#[test]
fn the_players_death_makes_guards_forget() {
    let mut game = hall(BRIGHT, &[], 100, &[(160, false), (220, false)]);
    run(&mut game, 0, 40);
    assert!(game.guards().iter().all(|g| g.mood == Mood::Alert));
    game.characters[0].pending_damage = FULL_HEALTH;
    for _ in 0..60 {
        run(&mut game, 0, 1);
        assert_eq!(game.characters()[0].health, 0);
        for g in game.guards() {
            assert_eq!((g.mood, g.suspicion, g.aiming), (Mood::Calm, 0, 0));
            assert!(!g.watching);
        }
    }
}

#[test]
fn dummies_stand_still_beside_guards() {
    let mut scene = scene(BRIGHT, &[], 60, &[(160, false)]);
    scene.characters.push(body(190, Loadout::default()));
    let mut game = Game::from_scene(scene);
    run(&mut game, 0, 100);
    assert_eq!(game.guards()[0].mood, Mood::Alert);
    let dummy = game.characters()[2];
    assert_eq!(dummy.input, Input::default());
    assert_eq!(dummy.position.0 / CELL, 190);
}

// ---- Nothing it could not know ----

fn random(n: &mut u32) -> u32 {
    *n ^= *n << 13;
    *n ^= *n >> 17;
    *n ^= *n << 5;
    *n
}

/// Whatever the player does out of sight and hearing, the guards do the same.
#[test]
fn guards_know_nothing_of_what_they_can_neither_see_nor_hear() {
    let wall: [Fill; 1] = [(Alloy, [100, 0, 110, FLOOR])];
    // Behind a wall, far enough for every noise but a shot, and behind the back
    // of a guard at its post, where only creeping is silent.
    for (fill, you, patrol, silent) in [
        (&wall[..], 30, (180, 260), false),
        (&[][..], 120, (180, 180), true),
    ] {
        for seed in 1..4u32 {
            let build = || {
                let mut scene = scene(3000, fill, you, &[(180, true), (230, true)]);
                scene.guards[0].patrol = patrol;
                scene.guards[0].leash = patrol;
                Game::from_scene(scene)
            };
            let (mut still, mut busy) = (build(), build());
            let base = if silent { Input::DOWN } else { 0 };
            run(&mut still, base, 1);
            run(&mut busy, base, 1);
            let mut n = seed.wrapping_mul(0x9e37_79b1) | 1;
            let (mut held, mut aim) = (0, LEVEL);
            for tick in 0..300 {
                if tick % 12 == 0 {
                    let bits = random(&mut n);
                    let x = busy.characters()[0].position.0 / CELL;
                    // Stay near the start.
                    let way = if x < you { Input::RIGHT } else { Input::LEFT };
                    let more = if silent {
                        Input::KICK
                    } else {
                        Input::JUMP | Input::DOWN | Input::KICK | Input::TORCH
                    };
                    held = way | bits as u16 & more;
                    aim = (-20 - (bits >> 20 & 15) as i16, (bits >> 25) as i16 - 60);
                }
                run(&mut still, base, 1);
                busy.step(Input {
                    held: base | held,
                    aim,
                });
                assert_eq!(still.guards(), busy.guards(), "seed {seed} tick {tick}");
                assert_eq!(still.noises(), busy.noises());
                for (a, b) in still.characters()[1..].iter().zip(&busy.characters()[1..]) {
                    assert_eq!(
                        (a.position, a.velocity, a.input, a.torch, a.health),
                        (b.position, b.velocity, b.input, b.torch, b.health),
                        "seed {seed} tick {tick}"
                    );
                }
            }
            let (a, b) = (still.characters()[0], busy.characters()[0]);
            assert_ne!(a.position, b.position);
        }
    }
}

/// Careless players in a hall with cover. No shot comes without its warning,
/// and the same input gives the same game.
#[test]
fn careless_games_replay_and_every_shot_is_announced() {
    let fill = [
        (Alloy, [90, FLOOR - 8, 94, FLOOR]),
        (Regolith, [130, FLOOR - 9, 150, FLOOR]),
        (Alloy, [200, 10, 204, FLOOR - 9]),
    ];
    let mut shots = 0;
    for seed in 1..5u32 {
        let play = |shots: &mut u32| {
            let guards = [(160, false), (230, false), (280, true)];
            let mut scene = scene(6000, &fill, 40, &guards);
            for g in &mut scene.guards {
                g.patrol.1 += 20;
                g.leash = (20, 300);
            }
            let mut game = Game::from_scene(scene);
            let mut n = seed.wrapping_mul(0x9e37_79b1) | 1;
            let mut held = 0;
            for tick in 0..500 {
                if tick % 18 == 0 {
                    let keys = [Input::RIGHT, Input::RIGHT | Input::JUMP, 0, Input::DOWN];
                    held = keys[random(&mut n) as usize >> 8 & 3];
                    held |= if n & 7 == 0 { Input::ATTACK } else { 0 };
                }
                let before: Vec<_> = game.guards().to_vec();
                run(&mut game, held, 1);
                for (g, was) in game.guards().iter().zip(before) {
                    let i = usize::from(g.character);
                    if fired(&game, i) {
                        assert!(was.aiming >= AIMS && was.watching, "seed {seed} {tick}");
                        *shots += 1;
                    }
                    assert!(g.aiming == 0 || g.watching);
                    assert!(g.suspicion <= FULL);
                }
            }
            game.digest()
        };
        let (a, b) = (play(&mut shots), play(&mut 0));
        assert_eq!(a, b);
    }
    assert!(shots > 10, "{shots}");
}
