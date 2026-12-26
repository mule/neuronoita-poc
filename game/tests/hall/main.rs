//! The dark level as a whole: the ways through, what the guards see and what the
//! player is told.
mod bot;
use bot::{Bot, Do, place};
use game::{
    CELL, Game, Input, Mood,
    record::{Recording, Scene},
    scene::{self, CHARGED, DoorState, HALL_LAMP},
    sight::{Know, Mode, Sight},
};
use sim::Material::{Alloy, Empty, Regolith};

struct Run {
    game: Game,
    inputs: Vec<Input>,
    /// Times a guard became certain, shots by guards, and deaths.
    alarms: u32,
    shots: u32,
    deaths: u32,
    /// The highest suspicion of each guard.
    most: [u16; 2],
    out: bool,
}

fn out(game: &Game) -> bool {
    place(game, 0).0 >= 614
}

const MODES: [Mode; 2] = [Mode::Aimed, Mode::Round];

/// Play until the player is out or the plan ends. On the way every guard who
/// could notice the player must be shown, and nobody may shoot whom the player
/// has not known of for 18 ticks. Both hold with sight all around and with sight
/// that favours the aim.
fn play(mut game: Game, plan: &[Do], limit: usize) -> Run {
    let mut bot = Bot::new(plan);
    let mut sights = MODES.map(Sight::new);
    let mut known = [[0; 2]; 2];
    let mut cooldown = [0; 2];
    let mut run = Run {
        inputs: vec![],
        alarms: 0,
        shots: 0,
        deaths: 0,
        most: [0; 2],
        out: false,
        game: Game::without_player(sim::World::new(1, 1, 0).unwrap()),
    };
    sights.iter_mut().for_each(|s| s.look(&game));
    while !out(&game) && !bot.done() && run.inputs.len() < limit {
        let was: Vec<_> = game.guards().iter().map(|g| g.mood).collect();
        let alive = game.characters()[0].health > 0;
        let input = bot.next(&game);
        run.inputs.push(input);
        game.step(input);
        let tick = run.inputs.len();
        for i in 0..game.guards().len() {
            // A bolt that hits at once never shows, so look at the gun.
            let now = game.characters()[i + 1].gun_cooldown;
            let fired = now > std::mem::replace(&mut cooldown[i], now);
            let warned = known.iter().all(|k| k[i] >= 18);
            assert!(!fired || warned, "guard {i}, tick {tick}, {known:?}");
            run.shots += u32::from(fired);
        }
        sights.iter_mut().for_each(|s| s.look(&game));
        for (i, g) in game.guards().iter().enumerate() {
            for (sight, known) in sights.iter().zip(&mut known) {
                let hidden = sight.marks()[i + 1].know == Know::Hidden;
                let mode = sight.mode();
                assert!(!(g.watching && hidden), "guard {i}, tick {tick}, {mode:?}");
                known[i] = if hidden { 0 } else { known[i] + 1 };
            }
            run.alarms += u32::from(g.mood == Mood::Alert && was[i] != Mood::Alert);
            run.most[i] = run.most[i].max(g.suspicion);
        }
        run.deaths += u32::from(alive && game.characters()[0].health == 0);
    }
    run.out = out(&game);
    run.game = game;
    run
}

fn leads_out_unseen(plan: &[Do], seed: u64) -> Run {
    let run = play(Game::hall(seed), plan, 4000);
    let ticks = run.inputs.len();
    println!("seed {seed}: {ticks} ticks, suspicion {:?}", run.most);
    assert!(run.out);
    assert_eq!((run.alarms, run.shots, run.deaths), (0, 0, 0));
    // No guard even came to look.
    let calm = run.most.iter().all(|m| *m < game::guard::CURIOUS);
    assert!(calm, "suspicion {:?}", run.most);
    run
}

/// Every way with three seeds, each a test of its own so that they run side by
/// side.
macro_rules! ways {
    ($($way:ident: $plan:ident, $file:literal;)+) => { $(mod $way {
        use super::*;
        #[test]
        fn seed_42_as_recorded() {
            let run = leads_out_unseen(&bot::$plan(), 42);
            check_recording(
                run,
                include_str!(concat!("../fixtures/", $file, ".rec")),
                include_str!(concat!("../fixtures/", $file, ".rec.digest")),
            );
        }
        #[test]
        fn seed_1() {
            leads_out_unseen(&bot::$plan(), 1);
        }
        #[test]
        fn seed_7() {
            leads_out_unseen(&bot::$plan(), 7);
        }
    })+
        /// Writes the recordings after a change that was meant to change them.
        #[test]
        #[ignore = "overwrites the fixtures"]
        fn record_the_ways() {
            $(record(&bot::$plan(), $file);)+
        }
    };
}
ways! {
    dark_way: dark_way, "hall-dark";
    gallery: gallery_way, "hall-gallery";
    crawlway: crawlway, "hall-crawlway";
}

fn recording(inputs: &[Input]) -> Recording {
    let mut recording = Recording {
        scene: Scene::Hall,
        seed: 42,
        runs: vec![],
    };
    inputs.iter().for_each(|&i| recording.push(i));
    recording
}
/// Digests at the start, every second and at the end.
fn log(inputs: &[Input]) -> String {
    let mut game = Game::hall(42);
    let mut log = format!("tick=0 digest={:016x}\n", game.digest());
    for (tick, &input) in (1..).zip(inputs) {
        game.step(input);
        if tick % 60 == 0 || tick == inputs.len() {
            log += &format!("tick={tick} digest={:016x}\n", game.digest());
        }
    }
    log
}
/// The script still plays what was recorded, and it comes to the same on every
/// system.
fn check_recording(run: Run, rec: &str, digests: &str) {
    let same = Recording::decode(rec).unwrap() == recording(&run.inputs);
    assert!(same, "the script no longer plays what was recorded");
    assert_eq!(log(&run.inputs), digests.replace("\r\n", "\n"));
    let last = format!("digest={:016x}", run.game.digest());
    assert!(digests.trim_end().ends_with(&last));
}
fn record(plan: &[Do], file: &str) {
    let run = leads_out_unseen(plan, 42);
    let path = format!("{}/tests/fixtures/{file}.rec", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(&path, recording(&run.inputs).encode()).unwrap();
    std::fs::write(path + ".digest", log(&run.inputs)).unwrap();
}

/// The level with the player somewhere else, by left edge and feet.
fn from(x: i32, feet: i32) -> scene::Description {
    let mut scene = scene::hall(42);
    let at = (x / 2 * CELL, (feet / 2 - game::HEIGHT) * CELL);
    scene.characters[0] = game::Character::new(at, Default::default());
    scene
}

/// The same walk into the hall, with its lamp and without.
#[test]
fn the_lamp_decides_who_gets_seen() {
    let lit = play(Game::from_scene(from(342, 328)), bot::MISTAKE, 400);
    assert!(lit.alarms > 0 && lit.shots > 0);
    let mut dark = from(342, 328);
    dark.lamps.retain(|l| l.id != HALL_LAMP);
    let dark = play(Game::from_scene(dark), bot::MISTAKE, 400);
    assert_eq!((dark.alarms, dark.shots), (0, 0));
    assert!(
        dark.most[1] < game::guard::CURIOUS,
        "suspicion {:?}",
        dark.most
    );
}

/// From each of these the player learns where a guard is, for three seconds and
/// without making it certain, in both modes of sight.
#[test]
fn every_peeking_place_shows_a_guard_who_is_not_sure() {
    use Do::*;
    for (name, (x, feet), guard, plan) in [
        ("edge", (536, 280), 1, vec![Low(true), Aim(580, 330)]),
        ("low gap", (346, 328), 1, vec![Low(true), Aim(500, 318)]),
        ("slit", (506, 352), 1, vec![Low(true), Aim(530, 320)]),
        (
            "panel",
            (356, 240),
            1,
            vec![
                Low(true),
                Tap(Input::SWAP),
                Wait(10),
                Aim(420, 236),
                Wait(20),
                Tap(Input::ATTACK),
                Wait(20),
                Aim(420, 226),
                Wait(20),
                Tap(Input::ATTACK),
                Wait(20),
                Aim(528, 310),
            ],
        ),
    ] {
        let mut game = Game::from_scene(from(x, feet));
        let mut plan = plan;
        plan.push(Wait(200));
        let mut bot = Bot::new(&plan);
        let mut sights = MODES.map(Sight::new);
        let (mut most, mut seen) = (0, [0; 2]);
        while !bot.done() {
            let input = bot.next(&game);
            game.step(input);
            most = most.max(game.guards()[guard].suspicion);
            for (sight, seen) in sights.iter_mut().zip(&mut seen) {
                sight.look(&game);
                *seen += u32::from(sight.marks()[guard + 1].know == Know::Seen);
            }
        }
        println!("{name}: seen {seen:?} ticks, suspicion {most}");
        assert!(seen.iter().all(|s| *s >= 180), "{name}: seen for {seen:?}");
        assert!(most < 1000, "{name}: suspicion {most}");
    }
}

/// Steps the level with nobody moving, and returns its door's state.
fn door_after(game: &mut Game, ticks: u32, input: Input) -> DoorState {
    (0..ticks).for_each(|_| game.step(input));
    game.door().unwrap().1
}
/// The dust is gone from under the vault's lamp, and so is the tray.
fn without_tray(mut scene: scene::Description) -> scene::Description {
    for (x, y) in (82..111).flat_map(|y| (293..311).map(move |x| (x, y))) {
        let tray = (300..304).contains(&x) && y >= 109;
        if tray || scene.world.get(x, y).unwrap().material == Regolith {
            scene.world.set(x, y, sim::Cell::default()).unwrap();
        }
    }
    scene
}

#[test]
fn only_a_lamp_opens_the_door() {
    let shut = DoorState::default();
    // The player shines the torch right at the eye.
    let mut torch = Game::from_scene(from(584, 328));
    let at_eye = |held| Input {
        held,
        aim: (7, -21),
    };
    torch.step(at_eye(Input::TORCH));
    assert_eq!(door_after(&mut torch, 120, at_eye(0)), shut);
    assert!(
        torch.light_at(604, 262) >= 1900,
        "bright enough if it counted"
    );
    assert!(torch.light_at(604, 262) > 0);

    // The lamp takes a second, then opens a row a tick from below.
    let mut lit = Game::from_scene(without_tray(scene::hall(42)));
    let still = Input::default();
    let half = door_after(&mut lit, 30, still);
    assert_eq!((half.charge, half.open), (30, 0));
    assert_eq!(door_after(&mut lit, 30, still).charge, CHARGED);
    let metal = |g: &Game, y| g.world().get(307, y).unwrap().material == Alloy;
    assert!((132..164).all(|y| metal(&lit, y)));
    assert_eq!(door_after(&mut lit, 1, still).open, 1);
    assert!(metal(&lit, 162) && !metal(&lit, 163));
    assert_eq!(door_after(&mut lit, 60, still).open, 32);
    assert!((132..164).all(|y| !metal(&lit, y)));
}

/// Dust that covers the eye again takes the charge away.
#[test]
fn a_door_forgets_light_that_stops() {
    let mut game = Game::from_scene(without_tray(scene::hall(42)));
    assert_eq!(door_after(&mut game, 40, Input::default()).charge, 40);
    for x in 296..308 {
        let cell = sim::Cell::new(Alloy);
        game.world_mut().set(x, 100, cell).unwrap();
    }
    let state = door_after(&mut game, 30, Input::default());
    assert!(state.charge < 30 && state.open == 0, "{state:?}");
}

/// Every lamp hangs in the open, so it burns from the start.
#[test]
fn every_lamp_of_the_hall_burns() {
    let game = Game::hall(42);
    for lamp in game.lamps() {
        assert!(!game.lamp_broken(lamp.id), "{lamp:?}");
        let [left, top, right, bottom] = lamp.area.map(|v| v as u32);
        let cells = (top / 2..bottom.div_ceil(2))
            .flat_map(|y| (left / 2..right.div_ceil(2)).map(move |x| (x, y)));
        for (x, y) in cells {
            let there = game.world().get(x, y).unwrap().material;
            assert!(there == Empty, "{lamp:?} at {x}, {y}");
        }
    }
}
