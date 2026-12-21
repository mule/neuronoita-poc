pub struct Options {
    pub seed: u64,
    pub stress: bool,
    pub frames: Option<usize>,
}

impl Options {
    pub fn parse<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut options = Self {
            seed: 42,
            stress: false,
            frames: None,
        };
        let mut args = args.into_iter();
        while let Some(flag) = args.next() {
            let value = args.next()?;
            match flag {
                "--seed" => options.seed = value.parse().ok()?,
                "--scene" => {
                    options.stress = match value {
                        "chamber" => false,
                        "stress" => true,
                        _ => return None,
                    }
                }
                "--frames" => {
                    options.frames = Some(value.parse::<std::num::NonZeroUsize>().ok()?.get())
                }
                _ => return None,
            }
        }
        Some(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_overrides() {
        let defaults = Options::parse([]).unwrap();
        assert_eq!(
            (defaults.seed, defaults.stress, defaults.frames),
            (42, false, None)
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
            (options.seed, options.stress, options.frames),
            (u64::MAX, true, Some(720))
        );
        assert!(!Options::parse(["--scene", "chamber"]).unwrap().stress);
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
            &["--bad", "42"],
        ] {
            assert!(Options::parse(args.iter().copied()).is_none(), "{args:?}");
        }
    }
}
