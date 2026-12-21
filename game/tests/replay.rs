#[allow(dead_code)]
#[path = "../examples/replay.rs"]
mod replay_example;

use game::{
    Game, Input,
    record::{Recording, Scene},
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("neuronoita-e3-5-{}-{tag}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn build_game(scene: Scene, seed: u64) -> Game {
    match scene {
        Scene::Arena => Game::arena(seed),
        Scene::Chamber => Game::without_player(sim::scene::chamber(seed)),
        Scene::Stress => Game::without_player(sim::scene::stress(seed)),
    }
}

fn run_every_tick(recording: &Recording) -> Vec<u64> {
    let mut game = build_game(recording.scene, recording.seed);
    let mut digests = vec![game.digest()];
    for &(ticks, input) in &recording.runs {
        for _ in 0..ticks {
            game.step(input);
            digests.push(game.digest());
        }
    }
    digests
}

fn sample_inputs() -> Vec<Input> {
    let mut seq = Vec::new();
    seq.extend(std::iter::repeat_n(Input::default(), 4));
    seq.extend(std::iter::repeat_n(
        Input {
            held: Input::RIGHT,
            aim: (18, -4),
        },
        6,
    ));
    seq.push(Input {
        held: Input::RIGHT | Input::JUMP | Input::NEXT_GUN,
        aim: (18, -8),
    });
    seq.extend(std::iter::repeat_n(
        Input {
            held: Input::RIGHT | Input::JUMP,
            aim: (20, -10),
        },
        5,
    ));
    seq.push(Input {
        held: Input::LEFT | Input::FIRE | Input::NEXT_OUTFIT,
        aim: (-12, 3),
    });
    seq.extend(std::iter::repeat_n(
        Input {
            held: Input::BLADE | Input::KICK,
            aim: (-6, 0),
        },
        3,
    ));
    seq.extend(std::iter::repeat_n(Input::default(), 5));
    seq
}

#[test]
fn replaying_encoded_recording_twice_matches_every_tick_across_scenes() {
    let inputs = sample_inputs();
    for (scene, seed) in [(Scene::Arena, 42), (Scene::Chamber, 42), (Scene::Stress, 7)] {
        let mut recorded = Recording {
            scene,
            seed,
            runs: Vec::new(),
        };
        for &input in &inputs {
            recorded.push(input);
        }
        assert!(
            recorded.runs.len() < inputs.len(),
            "push must compress repeated runs"
        );

        let text = recorded.encode();
        let decoded_first = Recording::decode(&text).unwrap();
        let decoded_second = Recording::decode(&text.replace('\n', "\r\n")).unwrap();
        assert_eq!(decoded_first, recorded);
        assert_eq!(decoded_second, recorded);

        let first_digests = run_every_tick(&decoded_first);
        let second_digests = run_every_tick(&decoded_second);
        assert_eq!(first_digests.len(), inputs.len() + 1);
        assert_eq!(first_digests, second_digests);

        // Splitting runs differently must produce identical per-tick digests.
        let unmerged = Recording {
            scene,
            seed,
            runs: inputs.iter().map(|&i| (1, i)).collect(),
        };
        assert_eq!(run_every_tick(&unmerged), first_digests);
    }
}

#[test]
fn chamber_recording_matches_epic_1_digest_at_tick_600() {
    let rec = Recording {
        scene: Scene::Chamber,
        seed: 42,
        runs: vec![(
            600,
            Input {
                held: Input::LEFT | Input::FIRE,
                aim: (9, -9),
            },
        )],
    };
    let decoded = Recording::decode(&rec.encode()).unwrap();
    let mut game = build_game(decoded.scene, decoded.seed);
    for &(ticks, input) in &decoded.runs {
        for _ in 0..ticks {
            game.step(input);
        }
    }
    assert_eq!(game.world().tick(), 600);
    assert_eq!(game.digest(), 0xe21a9531ecc60cbd);
}

#[test]
fn example_prints_ticks_and_digests_and_reports_exact_first_diverging_tick() {
    let dir = ScratchDir::new("cli");

    let mut base = Recording {
        scene: Scene::Arena,
        seed: 42,
        runs: Vec::new(),
    };
    for &input in &sample_inputs() {
        base.push(input);
    }
    let base_path = dir.write("base.rec", base.encode());
    let copy_path = dir.write("copy.rec", base.encode());

    // Single-file default checkpoints (0, 1, last=25).
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = replay_example::execute([&base_path], &mut out, &mut err);
    assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&err));
    let checkpoint_out = String::from_utf8(out).unwrap();
    let checkpoint_lines: Vec<&str> = checkpoint_out.lines().collect();
    assert_eq!(checkpoint_lines.len(), 3);
    assert!(checkpoint_lines[0].starts_with("tick=0 digest="));
    assert!(checkpoint_lines[1].starts_with("tick=1 digest="));
    assert!(checkpoint_lines[2].starts_with("tick=25 digest="));

    // Single-file --all mode prints ticks 0..=25.
    let (mut all_out, mut all_err) = (Vec::new(), Vec::new());
    let code = replay_example::execute(
        [std::ffi::OsStr::new("--all"), base_path.as_os_str()],
        &mut all_out,
        &mut all_err,
    );
    assert_eq!(code, 0, "stderr: {}", String::from_utf8_lossy(&all_err));
    let all_log = String::from_utf8(all_out).unwrap();
    let expected_digests = run_every_tick(&base);
    for (tick, line) in all_log.lines().enumerate() {
        assert_eq!(
            line,
            format!("tick={tick} digest={:016x}", expected_digests[tick])
        );
    }

    // Comparing identical recordings succeeds with exit code 0.
    let (mut cmp_out, mut cmp_err) = (Vec::new(), Vec::new());
    let code = replay_example::execute([&base_path, &copy_path], &mut cmp_out, &mut cmp_err);
    assert_eq!(code, 0);
    assert_eq!(
        String::from_utf8(cmp_out).unwrap().trim(),
        format!("matched tick=25 digest={:016x}", expected_digests[25])
    );

    // Comparing recording against its saved --all log and checkpoint log both succeed.
    let all_log_path = dir.write("all.log", &all_log);
    let cp_log_path = dir.write("cp.log", &checkpoint_out);
    for (a, b) in [
        (&base_path, &all_log_path),
        (&all_log_path, &base_path),
        (&base_path, &cp_log_path),
    ] {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        assert_eq!(replay_example::execute([a, b], &mut o, &mut e), 0);
    }

    // Alter input on step 7 (tick=7): ticks 0..=6 match, first divergence is tick=7.
    let mut altered_inputs = sample_inputs();
    altered_inputs[6] = Input {
        held: Input::NEXT_OUTFIT | Input::KICK,
        aim: (-99, 77),
    };
    let mut altered = Recording {
        scene: Scene::Arena,
        seed: 42,
        runs: Vec::new(),
    };
    for input in altered_inputs {
        altered.push(input);
    }
    let altered_digests = run_every_tick(&altered);
    assert_eq!(expected_digests[..7], altered_digests[..7]);
    assert_ne!(expected_digests[7], altered_digests[7]);

    let altered_path = dir.write("altered.rec", altered.encode());
    for (second, label) in [
        (&altered_path, "rec-vs-rec"),
        (&all_log_path, "altered-vs-log"),
    ] {
        let (first, second, exp_d, act_d) = if label == "rec-vs-rec" {
            (&base_path, second, expected_digests[7], altered_digests[7])
        } else {
            (
                second,
                &altered_path,
                expected_digests[7],
                altered_digests[7],
            )
        };
        let (mut div_out, mut div_err) = (Vec::new(), Vec::new());
        let code = replay_example::execute([first, second], &mut div_out, &mut div_err);
        assert_eq!(code, 1, "{label}");
        assert!(div_err.is_empty());
        assert_eq!(
            String::from_utf8(div_out).unwrap().trim(),
            format!(
                "diverged tick=7 grid=320x180 seed=42 expected={exp_d:016x} actual={act_d:016x}"
            )
        );
    }

    // Different seed diverges immediately at tick=0.
    let seed43 = Recording {
        seed: 43,
        ..base.clone()
    };
    let seed43_path = dir.write("seed43.rec", seed43.encode());
    let (mut seed_out, mut seed_err) = (Vec::new(), Vec::new());
    assert_eq!(
        replay_example::execute([&base_path, &seed43_path], &mut seed_out, &mut seed_err),
        1
    );
    assert!(
        String::from_utf8(seed_out)
            .unwrap()
            .starts_with("diverged tick=0 grid=320x180 seed=42/43 ")
    );

    // Shorter vs longer recording diverges at first missing tick (tick=26).
    let mut longer = base.clone();
    longer.push(Input::default());
    let longer_path = dir.write("longer.rec", longer.encode());
    let (mut len_out, mut len_err) = (Vec::new(), Vec::new());
    assert_eq!(
        replay_example::execute([&base_path, &longer_path], &mut len_out, &mut len_err),
        1
    );
    assert!(
        String::from_utf8(len_out)
            .unwrap()
            .starts_with("diverged tick=26 grid=320x180 seed=42 expected=eof actual=")
    );
}

#[test]
fn example_rejects_broken_binary_missing_and_corrupt_log_files() {
    let dir = ScratchDir::new("broken");
    let valid = Recording {
        scene: Scene::Arena,
        seed: 1,
        runs: vec![(2, Input::default())],
    };
    let valid_path = dir.write("valid.rec", valid.encode());
    let missing_path = dir.0.join("missing.rec");
    let binary_path = dir.write("binary.rec", [0xff, 0xfe, 0x00, 0x80]);
    let truncated_path = dir.write("truncated.rec", "version 1\nscene arena\nseed 1");
    let huge_count_path = dir.write(
        "huge.rec",
        "version 1\nscene arena\nseed 1\n999999999 0 0 0\n",
    );
    let oversized_path = dir.write("oversized.rec", vec![b'a'; 8 * 1024 * 1024 + 1]);
    let bad_log_path = dir.write("bad.log", "tick=0 digest=zzzzzzzzzzzzzzzz\n");
    let unsorted_log_path = dir.write(
        "unsorted.log",
        "tick=1 digest=0000000000000000\ntick=1 digest=0000000000000000\n",
    );

    for args in [
        vec![&missing_path],
        vec![&binary_path],
        vec![&truncated_path],
        vec![&huge_count_path],
        vec![&oversized_path],
        vec![&valid_path, &bad_log_path],
        vec![&valid_path, &unsorted_log_path],
        vec![&bad_log_path, &bad_log_path],
    ] {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = replay_example::execute(args.clone(), &mut out, &mut err);
        assert_eq!(code, 2, "{args:?}");
        assert!(out.is_empty(), "{args:?}");
        assert!(!err.is_empty(), "{args:?}");
    }
}
