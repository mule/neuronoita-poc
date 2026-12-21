use sim::World;

pub fn parse<'a>(args: impl IntoIterator<Item = &'a str>) -> Result<(u64, u64), &'static str> {
    const USAGE: &str = "usage: replay --seed <u64> --ticks <u64>";
    let (mut seed, mut ticks) = (None, None);
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or(USAGE)?.parse().map_err(|_| USAGE)?;
        match flag {
            "--seed" if seed.is_none() => seed = Some(value),
            "--ticks" if ticks.is_none() => ticks = Some(value),
            _ => return Err(USAGE),
        }
    }
    seed.zip(ticks).ok_or(USAGE)
}

pub fn checkpoints(last: u64) -> impl Iterator<Item = u64> {
    [0, 1, 60, 600]
        .into_iter()
        .filter(move |&tick| tick < last)
        .chain([last])
}

pub fn counts(world: &World) -> [usize; 7] {
    let mut counts = [0; 7];
    for cell in world.cells() {
        counts[cell.material as usize] += 1;
    }
    counts
}
