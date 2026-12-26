use game::{
    Game, Input,
    record::{MAX_TICKS, Recording, Scene},
    sight::Mode,
};
use std::{
    fs::File,
    io::{self, Read, Write},
};

pub struct Options {
    pub seed: u64,
    pub scene: Scene,
    pub record: Option<String>,
    pub replay: Option<String>,
    pub frames: Option<usize>,
    /// Flat colours, as before the new look.
    pub plain: bool,
    /// What the player sees. Only the picture knows of it.
    pub sight: Mode,
}

impl Options {
    pub fn parse<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut options = Self {
            seed: 42,
            scene: Scene::Arena,
            record: None,
            replay: None,
            frames: None,
            plain: false,
            sight: Mode::default(),
        };
        let mut explicit = false;
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            if flag == "--plain" {
                options.plain = true;
                continue;
            }
            let value = args.next()?;
            if value.is_empty() || value.starts_with("--") {
                return None;
            }
            explicit |= matches!(flag, "--scene" | "--seed");
            match flag {
                "--record" if options.record.is_none() => options.record = Some(value.into()),
                "--replay" if options.replay.is_none() => options.replay = Some(value.into()),
                "--seed" => options.seed = value.parse().ok()?,
                "--scene" => {
                    options.scene = match value {
                        "arena" => Scene::Arena,
                        "hall" => Scene::Hall,
                        "chamber" => Scene::Chamber,
                        "stress" => Scene::Stress,
                        _ => return None,
                    }
                }
                "--sight" => {
                    options.sight = match value {
                        "round" => Mode::Round,
                        "aim" => Mode::Aimed,
                        "off" => Mode::Off,
                        _ => return None,
                    }
                }
                "--frames" => {
                    options.frames = Some(value.parse::<std::num::NonZeroUsize>().ok()?.get())
                }
                _ => return None,
            }
        }
        if options.replay.is_some() && (explicit || options.record.is_some())
            || options.frames.is_some() && options.record.is_some()
        {
            return None;
        }
        Some(options)
    }
}

#[derive(Default)]
pub struct Tape {
    recording: Option<(String, Recording)>,
    playback: Option<std::vec::IntoIter<Input>>,
    expected: Option<String>,
    pub status: String,
    pub failed: bool,
}

fn checkpoint(game: &Game) -> String {
    format!("tick={} digest={:016x}", game.world().tick(), game.digest())
}

fn read(path: &str) -> io::Result<String> {
    let mut text = String::new();
    File::open(path)?
        .take(8 * 1024 * 1024 + 1)
        .read_to_string(&mut text)?;
    Ok(text)
}

impl Tape {
    pub fn open(options: &mut Options) -> Result<Self, String> {
        let mut tape = Self::default();
        if let Some(path) = &options.replay {
            let text = read(path).map_err(|e| format!("{path}: {e}"))?;
            let recording = Recording::decode(&text)?;
            options.scene = recording.scene;
            options.seed = recording.seed;
            tape.playback = Some(
                recording
                    .runs
                    .into_iter()
                    .flat_map(|(n, input)| std::iter::repeat_n(input, n as usize))
                    .collect::<Vec<_>>()
                    .into_iter(),
            );
            tape.expected = match read(&format!("{path}.digest")) {
                Ok(log) => Some(log.lines().last().unwrap_or_default().into()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(format!("{path}.digest: {e}")),
            };
            tape.status = "Replay".into();
        }
        if let Some(path) = &options.record {
            // Saving never replaces a file, so find out before the session.
            for path in [path.clone(), format!("{path}.digest")] {
                if std::fs::symlink_metadata(&path).is_ok() {
                    return Err(format!(
                        "{path} already exists. Choose another --record name."
                    ));
                }
                // The only sure test for a missing or read-only directory.
                File::create_new(&path)
                    .and_then(|_| std::fs::remove_file(&path))
                    .map_err(|e| format!("Cannot record to {path}: {e}"))?;
            }
            tape.recording = Some((
                path.clone(),
                Recording {
                    scene: options.scene,
                    seed: options.seed,
                    runs: vec![],
                },
            ));
            tape.status = "Record ready".into();
        }
        Ok(tape)
    }
    pub fn replaying(&self) -> bool {
        self.playback.is_some()
    }
    pub fn finished(&self) -> bool {
        self.playback.as_ref().is_some_and(|it| it.len() == 0)
    }

    pub fn input(&mut self, live: Input) -> Input {
        if let Some(inputs) = &mut self.playback {
            return inputs.next().expect("checked replay length");
        }
        if let Some((_, rec)) = &mut self.recording {
            if rec.runs.is_empty() {
                self.status = "Recording".into();
            }
            rec.push(live);
        }
        live
    }
    pub fn after_tick(&mut self, game: &Game) {
        if self.finished() {
            let actual = checkpoint(game);
            self.status = match &self.expected {
                Some(expected) if *expected != actual => {
                    self.failed = true;
                    eprintln!("Replay differs: expected {expected}, actual {actual}");
                    "Replay differs".into()
                }
                Some(_) => "Replay matched".into(),
                None => "Replay ended (unchecked)".into(),
            };
            println!("{} {actual}", self.status);
        }
        if game.world().tick() == MAX_TICKS {
            self.stop(game, "limit");
        }
    }
    pub fn stop(&mut self, game: &Game, reason: &str) {
        let Some((path, rec)) = self.recording.take() else {
            return;
        };
        if rec.runs.is_empty() {
            self.status = format!("No ticks ({reason})");
            return;
        }
        let last = checkpoint(game);
        let save = || -> io::Result<()> {
            let mut file = File::create_new(&path)?;
            file.write_all(rec.encode().as_bytes())?;
            file.sync_all()?;
            let mut log = File::create_new(format!("{path}.digest"))?;
            writeln!(log, "{last}")?;
            log.sync_all()
        };
        match save() {
            Ok(()) => {
                self.status = format!("Saved ({reason})");
                println!("{} {last}", self.status);
            }
            Err(e) => {
                self.failed = true;
                self.status = "Save failed".into();
                eprintln!("Save failed for {path} or its .digest: {e}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_exactly_at_decoder_limit() {
        let path = std::env::temp_dir().join(format!("viewer-{}-limit.rec", std::process::id()));
        let mut options = Options::parse(["--record", path.to_str().unwrap()]).unwrap();
        let mut tape = Tape::open(&mut options).unwrap();
        let mut game = Game::without_player(sim::World::new(1, 1, 42).unwrap());
        for _ in 0..=MAX_TICKS {
            game.step(tape.input(Input::default()));
            tape.after_tick(&game);
        }
        assert_eq!(tape.status, "Saved (limit)");
        let saved = Recording::decode(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.runs, [(MAX_TICKS, Input::default())]);
        std::fs::remove_file(path.with_extension("rec.digest")).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_taken_record_name_is_refused_before_the_session() {
        let path = std::env::temp_dir().join(format!("viewer-{}-taken.rec", std::process::id()));
        let digest = path.with_extension("rec.digest");
        let mut options = Options::parse(["--record", path.to_str().unwrap()]).unwrap();
        for taken in [&path, &digest] {
            assert!(Tape::open(&mut options).is_ok());
            std::fs::write(taken, "mine").unwrap();
            let error = Tape::open(&mut options).err().unwrap();
            assert!(error.contains(taken.to_str().unwrap()), "{error}");
            assert_eq!(std::fs::read_to_string(taken).unwrap(), "mine");
            std::fs::remove_file(taken).unwrap();
        }
    }

    #[test]
    fn a_missing_record_directory_is_refused_before_the_session() {
        let directory = std::env::temp_dir().join(format!("viewer-{}-none", std::process::id()));
        for path in [directory.join("a.rec"), std::env::temp_dir()] {
            let mut options = Options::parse(["--record", path.to_str().unwrap()]).unwrap();
            assert!(Tape::open(&mut options).is_err(), "{path:?}");
        }
        assert!(!directory.exists());
        // A good name leaves nothing behind until something is saved.
        let path = std::env::temp_dir().join(format!("viewer-{}-good.rec", std::process::id()));
        let mut options = Options::parse(["--record", path.to_str().unwrap()]).unwrap();
        assert!(Tape::open(&mut options).is_ok());
        assert!(!path.exists() && !path.with_extension("rec.digest").exists());
    }

    #[test]
    fn defaults_and_overrides() {
        let defaults = Options::parse([]).unwrap();
        assert_eq!(
            (defaults.seed, defaults.scene, defaults.frames),
            (42, Scene::Arena, None)
        );
        let options = Options::parse([
            "--scene",
            "stress",
            "--frames",
            "720",
            "--seed",
            "18446744073709551615",
        ])
        .unwrap();
        assert_eq!(
            (options.seed, options.scene, options.frames),
            (u64::MAX, Scene::Stress, Some(720))
        );
        assert_eq!(
            Options::parse(["--scene", "chamber"]).unwrap().scene,
            Scene::Chamber
        );
        assert_eq!(
            Options::parse(["--scene", "hall"]).unwrap().scene,
            Scene::Hall
        );
        assert!(!defaults.plain);
        assert_eq!(defaults.sight, Mode::Round);
        for (name, sight) in [
            ("round", Mode::Round),
            ("aim", Mode::Aimed),
            ("off", Mode::Off),
        ] {
            let args = ["--sight", name, "--frames", "3"];
            assert_eq!(Options::parse(args).unwrap().sight, sight);
            let args = ["--replay", "a.rec", "--sight", name];
            assert_eq!(Options::parse(args).unwrap().sight, sight);
        }
        for args in [
            &["--plain"][..],
            &["--plain", "--seed", "3"],
            &["--replay", "a.rec", "--plain"],
        ] {
            assert!(Options::parse(args.iter().copied()).unwrap().plain);
        }
    }

    #[test]
    fn invalid_arguments() {
        for args in [
            &["--seed"][..],
            &["--seed", "-1"],
            &["--seed", "18446744073709551616"],
            &["--scene", "unknown"],
            &["--frames", "0"],
            &["--frames", "1.5"],
            &["--record", "a", "--replay", "b"],
            &["--seed", "3", "--replay", "b"],
            &["--record", ""],
            &["--plain", "yes"],
            &["--sight"],
            &["--sight", "all"],
            &["--seed", "--plain"],
            &["--bad", "42"],
        ] {
            assert!(Options::parse(args.iter().copied()).is_none(), "{args:?}");
        }
    }
}
