#[path = "support/cli.rs"]
mod cli;

fn main() -> std::process::ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (seed, last) = match cli::parse(args.iter().map(String::as_str)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return std::process::ExitCode::from(2);
        }
    };
    let mut world = sim::scene::chamber(seed);
    for tick in cli::checkpoints(last) {
        while world.tick() < tick {
            world.step();
        }
        println!(
            "tick={tick} digest={:016x} counts={:?}",
            sim::digest(&world),
            cli::counts(&world)
        );
    }
    std::process::ExitCode::SUCCESS
}
