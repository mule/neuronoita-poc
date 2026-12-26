//! Headless recording replay and two-run divergence checker.
#![forbid(unsafe_code)]

use game::{
    Game, Input,
    record::{MAX_TICKS, Recording, Scene},
};
use std::{
    ffi::OsString,
    fs::File,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage: game-replay [--all] <recording> | game-replay <recording> <other>";
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Replay { path: PathBuf, all: bool },
    Compare { expected: PathBuf, actual: PathBuf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Checkpoint {
    tick: u64,
    digest: u64,
}

enum Source {
    Recording(Recording),
    Log(Vec<Checkpoint>),
}

fn main() -> ExitCode {
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out = BufWriter::new(stdout.lock());
    let mut err = stderr.lock();
    ExitCode::from(execute(std::env::args_os().skip(1), &mut out, &mut err))
}

/// Exit code: 0 for success or a match, 1 for a divergence, 2 for bad input or
/// output that cannot be written.
pub fn execute<I, S>(args: I, out: &mut impl Write, err: &mut impl Write) -> u8
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let code = run(args, out, err);
    // Buffered output can fail only here, after the command itself succeeded.
    if let Err(message) = out.flush() {
        let _ = writeln!(err, "cannot write output: {message}");
        return 2;
    }
    code
}

fn run<I, S>(args: I, out: &mut impl Write, err: &mut impl Write) -> u8
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let command = match parse_args(args) {
        Ok(cmd) => cmd,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 2;
        }
    };
    match command {
        Command::Replay { path, all } => {
            let recording = match read_recording(&path) {
                Ok(rec) => rec,
                Err(message) => {
                    let _ = writeln!(err, "{message}");
                    return 2;
                }
            };
            if let Err(message) = replay_single(&recording, all, out) {
                let _ = writeln!(err, "{message}");
                return 2;
            }
            0
        }
        Command::Compare { expected, actual } => {
            let (exp_src, act_src) = match (read_source(&expected), read_source(&actual)) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(message), _) | (_, Err(message)) => {
                    let _ = writeln!(err, "{message}");
                    return 2;
                }
            };
            match compare_sources(&exp_src, &act_src, out) {
                Ok(true) => 0,
                Ok(false) => 1,
                Err(message) => {
                    let _ = writeln!(err, "{message}");
                    2
                }
            }
        }
    }
}

fn parse_args<I, S>(args: I) -> Result<Command, &'static str>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut all = false;
    let mut compare_flag = false;
    let mut paths = Vec::new();
    for raw in args {
        let arg: OsString = raw.into();
        match arg.to_str() {
            Some("--all") if !all => all = true,
            Some("--compare") if !compare_flag => compare_flag = true,
            Some(flag) if flag.starts_with('-') => return Err(USAGE),
            _ if !arg.is_empty() => paths.push(PathBuf::from(arg)),
            _ => return Err(USAGE),
        }
    }
    match (paths.len(), all, compare_flag) {
        (1, _, false) => Ok(Command::Replay {
            path: paths.remove(0),
            all,
        }),
        (2, false, _) => {
            let actual = paths.pop().unwrap();
            let expected = paths.pop().unwrap();
            Ok(Command::Compare { expected, actual })
        }
        _ => Err(USAGE),
    }
}

fn read_bounded(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "{}: file exceeds {MAX_FILE_BYTES} bytes",
            path.display()
        ));
    }
    String::from_utf8(bytes).map_err(|_| format!("{}: invalid UTF-8", path.display()))
}

fn read_recording(path: &Path) -> Result<Recording, String> {
    let text = read_bounded(path)?;
    Recording::decode(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_source(path: &Path) -> Result<Source, String> {
    let text = read_bounded(path)?;
    if text.starts_with("tick=") {
        parse_digest_log(&text)
            .map(Source::Log)
            .map_err(|e| format!("{}: {e}", path.display()))
    } else {
        Recording::decode(&text)
            .map(Source::Recording)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn parse_digest_log(text: &str) -> Result<Vec<Checkpoint>, &'static str> {
    if text.is_empty() || !text.ends_with('\n') {
        return if text.contains('\r') {
            Err("invalid line ending")
        } else {
            Err("truncated digest log")
        };
    }
    let body = &text[..text.len() - 1];
    let crlf = body.ends_with('\r');
    let mut entries = Vec::new();
    let mut previous_tick: Option<u64> = None;
    for raw in body.split('\n') {
        let line = if crlf {
            raw.strip_suffix('\r').ok_or("inconsistent line endings")?
        } else {
            raw
        };
        if line.contains('\r') {
            return Err("invalid line ending");
        }
        let mut parts = line.split(' ');
        let (Some(tick_part), Some(digest_part), None) = (parts.next(), parts.next(), parts.next())
        else {
            return Err("invalid digest log line");
        };
        let tick_str = tick_part
            .strip_prefix("tick=")
            .ok_or("invalid digest log line")?;
        if tick_str.is_empty()
            || (tick_str.len() > 1 && tick_str.starts_with('0'))
            || !tick_str.bytes().all(|b| b.is_ascii_digit())
        {
            return Err("invalid tick in digest log");
        }
        let tick: u64 = tick_str.parse().map_err(|_| "invalid tick in digest log")?;
        if tick > MAX_TICKS || previous_tick.is_some_and(|prev| tick <= prev) {
            return Err("out-of-order or excessive tick in digest log");
        }
        let hex = digest_part
            .strip_prefix("digest=")
            .ok_or("invalid digest log line")?;
        if hex.len() != 16
            || !hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("invalid digest in digest log");
        }
        let digest = u64::from_str_radix(hex, 16).map_err(|_| "invalid digest in digest log")?;
        previous_tick = Some(tick);
        entries.push(Checkpoint { tick, digest });
    }
    if entries.is_empty() {
        return Err("empty digest log");
    }
    Ok(entries)
}

fn build_game(scene: Scene, seed: u64) -> Game {
    match scene {
        Scene::Arena => Game::arena(seed),
        Scene::Chamber => Game::without_player(sim::scene::chamber(seed)),
        Scene::Stress => Game::without_player(sim::scene::stress(seed)),
        Scene::Hall => Game::hall(seed),
    }
}

fn total_ticks(recording: &Recording) -> Result<u64, &'static str> {
    recording.runs.iter().try_fold(0u64, |acc, &(ticks, _)| {
        if ticks == 0 {
            return Err("zero tick count");
        }
        acc.checked_add(ticks)
            .filter(|&sum| sum <= MAX_TICKS)
            .ok_or("tick count exceeds limit")
    })
}

fn inputs(recording: &Recording) -> impl Iterator<Item = Input> + '_ {
    recording
        .runs
        .iter()
        .flat_map(|&(ticks, input)| (0..ticks).map(move |_| input))
}

pub fn checkpoints(last: u64) -> impl Iterator<Item = u64> {
    [0, 1, 60, 600]
        .into_iter()
        .filter(move |&tick| tick < last)
        .chain([last])
}

fn replay_single(recording: &Recording, all: bool, out: &mut impl Write) -> Result<(), String> {
    let last = total_ticks(recording).map_err(String::from)?;
    let mut game = build_game(recording.scene, recording.seed);
    if all {
        writeln!(out, "tick=0 digest={:016x}", game.digest()).map_err(|e| e.to_string())?;
        for input in inputs(recording) {
            game.step(input);
            writeln!(
                out,
                "tick={} digest={:016x}",
                game.world().tick(),
                game.digest()
            )
            .map_err(|e| e.to_string())?;
        }
    } else {
        let mut schedule = checkpoints(last).peekable();
        if schedule.peek() == Some(&0) {
            writeln!(out, "tick=0 digest={:016x}", game.digest()).map_err(|e| e.to_string())?;
            schedule.next();
        }
        for input in inputs(recording) {
            game.step(input);
            let tick = game.world().tick();
            if schedule.peek() == Some(&tick) {
                writeln!(out, "tick={tick} digest={:016x}", game.digest())
                    .map_err(|e| e.to_string())?;
                schedule.next();
            }
        }
    }
    Ok(())
}

fn compare_sources(
    expected: &Source,
    actual: &Source,
    out: &mut impl Write,
) -> Result<bool, String> {
    match (expected, actual) {
        (Source::Recording(exp), Source::Recording(act)) => compare_recordings(exp, act, out),
        (Source::Log(log), Source::Recording(rec)) => compare_with_log(rec, log, true, out),
        (Source::Recording(rec), Source::Log(log)) => compare_with_log(rec, log, false, out),
        (Source::Log(_), Source::Log(_)) => {
            Err("comparison requires at least one recording file".into())
        }
    }
}

#[derive(Clone, Copy)]
struct RunSide {
    grid: (u32, u32),
    seed: u64,
    digest: Option<u64>,
}

fn format_digest(digest: Option<u64>) -> String {
    match digest {
        Some(value) => format!("{value:016x}"),
        None => "eof".into(),
    }
}

fn write_divergence(
    out: &mut impl Write,
    tick: u64,
    expected: RunSide,
    actual: RunSide,
) -> Result<bool, String> {
    let grid = if expected.grid == actual.grid {
        format!("{}x{}", expected.grid.0, expected.grid.1)
    } else {
        format!(
            "{}x{}/{}x{}",
            expected.grid.0, expected.grid.1, actual.grid.0, actual.grid.1
        )
    };
    let seed = if expected.seed == actual.seed {
        format!("{}", expected.seed)
    } else {
        format!("{}/{}", expected.seed, actual.seed)
    };
    writeln!(
        out,
        "diverged tick={tick} grid={grid} seed={seed} expected={} actual={}",
        format_digest(expected.digest),
        format_digest(actual.digest)
    )
    .map_err(|e| e.to_string())?;
    Ok(false)
}

fn compare_recordings(
    expected: &Recording,
    actual: &Recording,
    out: &mut impl Write,
) -> Result<bool, String> {
    total_ticks(expected).map_err(String::from)?;
    total_ticks(actual).map_err(String::from)?;

    let mut exp_game = build_game(expected.scene, expected.seed);
    let mut act_game = build_game(actual.scene, actual.seed);
    let exp_grid = (exp_game.world().width(), exp_game.world().height());
    let act_grid = (act_game.world().width(), act_game.world().height());
    let side = |grid, seed, digest| RunSide { grid, seed, digest };

    let exp_d0 = exp_game.digest();
    let act_d0 = act_game.digest();
    if exp_d0 != act_d0 {
        return write_divergence(
            out,
            0,
            side(exp_grid, expected.seed, Some(exp_d0)),
            side(act_grid, actual.seed, Some(act_d0)),
        );
    }

    let mut exp_inputs = inputs(expected);
    let mut act_inputs = inputs(actual);
    let mut tick = 0u64;
    loop {
        match (exp_inputs.next(), act_inputs.next()) {
            (Some(exp_in), Some(act_in)) => {
                tick += 1;
                exp_game.step(exp_in);
                act_game.step(act_in);
                let exp_d = exp_game.digest();
                let act_d = act_game.digest();
                if exp_d != act_d {
                    return write_divergence(
                        out,
                        tick,
                        side(exp_grid, expected.seed, Some(exp_d)),
                        side(act_grid, actual.seed, Some(act_d)),
                    );
                }
            }
            (Some(exp_in), None) => {
                tick += 1;
                exp_game.step(exp_in);
                return write_divergence(
                    out,
                    tick,
                    side(exp_grid, expected.seed, Some(exp_game.digest())),
                    side(act_grid, actual.seed, None),
                );
            }
            (None, Some(act_in)) => {
                tick += 1;
                act_game.step(act_in);
                return write_divergence(
                    out,
                    tick,
                    side(exp_grid, expected.seed, None),
                    side(act_grid, actual.seed, Some(act_game.digest())),
                );
            }
            (None, None) => {
                writeln!(out, "matched tick={tick} digest={:016x}", act_game.digest())
                    .map_err(|e| e.to_string())?;
                return Ok(true);
            }
        }
    }
}

/// A log with gaps shows only the first differing checkpoint.
fn note_checkpoint(out: &mut impl Write, tick: u64, skipped_ticks: bool) -> Result<bool, String> {
    if skipped_ticks {
        writeln!(
            out,
            "note: tick {tick} is the first differing checkpoint, not the exact tick; compare with a log made with --all to find it"
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(false)
}

fn compare_with_log(
    recording: &Recording,
    log: &[Checkpoint],
    log_is_expected: bool,
    out: &mut impl Write,
) -> Result<bool, String> {
    let last = total_ticks(recording).map_err(String::from)?;
    let mut game = build_game(recording.scene, recording.seed);
    let grid = (game.world().width(), game.world().height());
    let mut entries = log.iter().copied().peekable();
    let emit_mismatch =
        |out: &mut _, tick: u64, rec_digest: Option<u64>, log_digest: Option<u64>| {
            let (exp, act) = if log_is_expected {
                (log_digest, rec_digest)
            } else {
                (rec_digest, log_digest)
            };
            write_divergence(
                out,
                tick,
                RunSide {
                    grid,
                    seed: recording.seed,
                    digest: exp,
                },
                RunSide {
                    grid,
                    seed: recording.seed,
                    digest: act,
                },
            )
        };

    let mut last_checked = None;
    if let Some(entry) = entries.peek().copied()
        && entry.tick == 0
    {
        let d0 = game.digest();
        if d0 != entry.digest {
            return emit_mismatch(out, 0, Some(d0), Some(entry.digest));
        }
        last_checked = Some(0);
        entries.next();
    }

    let mut rec_inputs = inputs(recording);
    let mut tick = 0u64;
    while let Some(entry) = entries.peek().copied() {
        // Without the previous tick in the log, an earlier difference is unseen.
        let skipped_ticks = last_checked.is_none_or(|checked| entry.tick > checked + 1);
        if entry.tick > last {
            emit_mismatch(out, entry.tick, None, Some(entry.digest))?;
            return note_checkpoint(out, entry.tick, skipped_ticks);
        }
        while tick < entry.tick {
            let input = rec_inputs.next().expect("entry.tick <= last");
            tick += 1;
            game.step(input);
        }
        let digest = game.digest();
        if digest != entry.digest {
            emit_mismatch(out, tick, Some(digest), Some(entry.digest))?;
            return note_checkpoint(out, tick, skipped_ticks);
        }
        last_checked = Some(tick);
        entries.next();
    }

    if let Some(extra_input) = rec_inputs.next() {
        tick += 1;
        game.step(extra_input);
        return emit_mismatch(out, tick, Some(game.digest()), None);
    }

    writeln!(out, "matched tick={tick} digest={:016x}", game.digest())
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_single_all_and_compare_modes() {
        assert_eq!(
            parse_args(["run.rec"]),
            Ok(Command::Replay {
                path: PathBuf::from("run.rec"),
                all: false
            })
        );
        assert_eq!(
            parse_args(["--all", "run.rec"]),
            Ok(Command::Replay {
                path: PathBuf::from("run.rec"),
                all: true
            })
        );
        assert_eq!(
            parse_args(["a.rec", "b.rec"]),
            Ok(Command::Compare {
                expected: PathBuf::from("a.rec"),
                actual: PathBuf::from("b.rec")
            })
        );
        assert_eq!(
            parse_args(["a.rec", "--compare", "b.rec"]),
            Ok(Command::Compare {
                expected: PathBuf::from("a.rec"),
                actual: PathBuf::from("b.rec")
            })
        );
        for bad in [
            &[][..],
            &["--all"],
            &["--bad", "a.rec"],
            &["--all", "a.rec", "b.rec"],
            &["--compare", "a.rec"],
            &["a.rec", "b.rec", "c.rec"],
        ] {
            assert!(parse_args(bad.iter().copied()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn checkpoints_skip_duplicates() {
        assert_eq!(checkpoints(0).collect::<Vec<_>>(), vec![0]);
        assert_eq!(checkpoints(1).collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(checkpoints(60).collect::<Vec<_>>(), vec![0, 1, 60]);
        assert_eq!(checkpoints(600).collect::<Vec<_>>(), vec![0, 1, 60, 600]);
        assert_eq!(
            checkpoints(605).collect::<Vec<_>>(),
            vec![0, 1, 60, 600, 605]
        );
    }
}
