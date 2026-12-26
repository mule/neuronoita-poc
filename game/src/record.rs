//! Versioned run-length input recordings. The viewer and replay example own file I/O.
//!
//! Format (UTF-8 with uniform `\n` or `\r\n` endings and a final newline):
//! ```text
//! version 2
//! scene <arena|chamber|stress|hall>
//! seed <u64>
//! <ticks> <held> <aim_x> <aim_y>
//! ```
//! Version 2 adds the torch, bit 9 of `held`. Epic 4 also changes what a tick does,
//! so version 1 is refused instead of replayed into a different game.
//! There is no end marker. A file cut exactly at a line end after the header
//! reads as a shorter recording. Compare with a digest log to detect that.
use crate::Input;
use std::fmt::Write;

const VERSION: u64 = 2;
const TOO_OLD: &str = "recording version 1 is too old, this build reads version 2: record it again";
/// Longest recording [`Recording::decode`] accepts: one hour at 60 Hz, so corrupt
/// counts cannot hang a replay. [`Recording::push`] does not enforce it. Callers
/// must stop recording after this many ticks, or the saved file cannot be read.
pub const MAX_TICKS: u64 = 60 * 60 * 60;
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Every button bit defined by [`Input`].
const KNOWN_HELD: u16 = Input::LEFT
    | Input::RIGHT
    | Input::JUMP
    | Input::DOWN
    | Input::ATTACK
    | Input::SECOND
    | Input::KICK
    | Input::SWAP
    | Input::NEXT_OUTFIT
    | Input::TORCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Arena,
    Chamber,
    Stress,
    Hall,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    pub scene: Scene,
    pub seed: u64,
    /// Nonzero tick count and repeated input in chronological order.
    pub runs: Vec<(u64, Input)>,
}
impl Recording {
    /// Called outside Game::step to append one tick, merging consecutive matches.
    /// Stop at [`MAX_TICKS`], which this does not check.
    pub fn push(&mut self, input: Input) {
        if let Some((ticks, last)) = self.runs.last_mut()
            && *ticks > 0
            && *last == input
            && let Some(next) = ticks.checked_add(1)
        {
            *ticks = next;
            return;
        }
        self.runs.push((1, input));
    }

    /// Produce canonical `\n`-terminated versioned run-length text.
    pub fn encode(&self) -> String {
        let scene = match self.scene {
            Scene::Arena => "arena",
            Scene::Chamber => "chamber",
            Scene::Stress => "stress",
            Scene::Hall => "hall",
        };
        let mut out = String::with_capacity(32 + self.runs.len().saturating_mul(12));
        let _ = writeln!(out, "version {VERSION}\nscene {scene}\nseed {}", self.seed);
        for &(ticks, input) in &self.runs {
            let _ = writeln!(
                out,
                "{ticks} {} {} {}",
                input.held, input.aim.0, input.aim.1
            );
        }
        out
    }

    /// Parse versioned run-length text, rejecting malformed or oversized inputs.
    pub fn decode(text: &str) -> Result<Self, &'static str> {
        if text.is_empty() {
            return Err("truncated recording");
        }
        if text.len() > MAX_BYTES {
            return Err("recording too large");
        }
        if !text.ends_with('\n') {
            return if text.contains('\r') {
                Err("invalid line ending")
            } else {
                Err("truncated recording")
            };
        }
        let body = &text[..text.len() - 1];
        let crlf = body.ends_with('\r');
        let mut raw_lines = body.split('\n');
        let mut next_line = || -> Result<Option<&str>, &'static str> {
            let Some(raw) = raw_lines.next() else {
                return Ok(None);
            };
            let line = if crlf {
                raw.strip_suffix('\r').ok_or("inconsistent line endings")?
            } else {
                raw
            };
            if line.contains('\r') {
                return Err("invalid line ending");
            }
            Ok(Some(line))
        };

        let version_line = next_line()?.ok_or("truncated recording")?;
        let (key, ver_str) = pair(version_line).ok_or("invalid version header")?;
        if key != "version" {
            return Err("invalid version header");
        }
        let version = parse_unsigned(ver_str).ok_or("invalid recording version")?;
        if version < VERSION && version != 0 {
            return Err(TOO_OLD);
        }
        if version != VERSION {
            return Err("unsupported recording version");
        }

        let scene_line = next_line()?.ok_or("truncated recording")?;
        let (key, scene_str) = pair(scene_line).ok_or("invalid scene header")?;
        if key != "scene" {
            return Err("invalid scene header");
        }
        let scene = match scene_str {
            "arena" => Scene::Arena,
            "chamber" => Scene::Chamber,
            "stress" => Scene::Stress,
            "hall" => Scene::Hall,
            _ => return Err("unknown scene"),
        };

        let seed_line = next_line()?.ok_or("truncated recording")?;
        let (key, seed_str) = pair(seed_line).ok_or("invalid seed header")?;
        if key != "seed" {
            return Err("invalid seed header");
        }
        let seed = parse_unsigned(seed_str).ok_or("invalid seed")?;

        let mut runs = Vec::new();
        let mut total_ticks = 0u64;
        while let Some(line) = next_line()? {
            let mut parts = line.split(' ');
            let (Some(ticks), Some(held), Some(aim_x), Some(aim_y), None) = (
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
                parts.next(),
            ) else {
                return Err("invalid run line");
            };
            let ticks = parse_unsigned(ticks).ok_or("invalid tick count")?;
            if ticks == 0 {
                return Err("zero tick count");
            }
            total_ticks = total_ticks
                .checked_add(ticks)
                .filter(|&sum| sum <= MAX_TICKS)
                .ok_or("tick count exceeds limit")?;
            let held = parse_u16(held).ok_or("invalid held mask")?;
            if held & !KNOWN_HELD != 0 {
                return Err("unknown held bits");
            }
            let aim = (
                parse_i16(aim_x).ok_or("invalid aim x")?,
                parse_i16(aim_y).ok_or("invalid aim y")?,
            );
            runs.push((ticks, Input { held, aim }));
        }
        Ok(Self { scene, seed, runs })
    }
}

fn pair(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.split(' ');
    let first = parts.next()?;
    let second = parts.next()?;
    if parts.next().is_some() || first.is_empty() || second.is_empty() {
        return None;
    }
    Some((first, second))
}

fn parse_unsigned(token: &str) -> Option<u64> {
    if token.is_empty()
        || (token.len() > 1 && token.starts_with('0'))
        || !token.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    token.parse().ok()
}

fn parse_u16(token: &str) -> Option<u16> {
    u16::try_from(parse_unsigned(token)?).ok()
}

fn parse_i16(token: &str) -> Option<i16> {
    if let Some(rest) = token.strip_prefix('-') {
        if rest.is_empty() || rest.starts_with('0') || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        token.parse().ok()
    } else {
        i16::try_from(parse_unsigned(token)?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expand(rec: &Recording) -> Vec<Input> {
        rec.runs
            .iter()
            .flat_map(|&(n, input)| (0..n).map(move |_| input))
            .collect()
    }

    #[test]
    fn push_coalesces_identical_ticks_and_round_trips_all_scenes_and_bounds() {
        let sequence = [
            Input::default(),
            Input::default(),
            Input {
                held: Input::LEFT | Input::JUMP,
                aim: (-32768, 32767),
            },
            Input {
                held: Input::LEFT | Input::JUMP,
                aim: (-32768, 32767),
            },
            Input {
                held: Input::LEFT | Input::JUMP,
                aim: (-32767, 32767),
            },
            Input {
                held: KNOWN_HELD,
                aim: (32767, -32768),
            },
            Input::default(),
        ];
        for (scene, seed) in [
            (Scene::Arena, 0),
            (Scene::Chamber, 42),
            (Scene::Stress, u64::MAX),
        ] {
            let mut rec = Recording {
                scene,
                seed,
                runs: Vec::new(),
            };
            let empty_text = rec.encode();
            assert_eq!(Recording::decode(&empty_text), Ok(rec.clone()));

            for input in sequence {
                rec.push(input);
            }
            assert_eq!(rec.runs.len(), 5);
            let encoded = rec.encode();
            let decoded = Recording::decode(&encoded).unwrap();
            assert_eq!(decoded, rec);
            assert_eq!(expand(&decoded), sequence);

            let crlf = encoded.replace('\n', "\r\n");
            assert_eq!(Recording::decode(&crlf), Ok(rec));
        }
    }

    #[test]
    fn push_splits_instead_of_overflowing_at_u64_max() {
        let input = Input {
            held: Input::RIGHT,
            aim: (4, -2),
        };
        let mut rec = Recording {
            scene: Scene::Arena,
            seed: 1,
            runs: vec![(u64::MAX, input)],
        };
        rec.push(input);
        assert_eq!(rec.runs, vec![(u64::MAX, input), (1, input)]);
    }

    #[test]
    fn decode_rejects_every_non_boundary_truncation() {
        let mut rec = Recording {
            scene: Scene::Arena,
            seed: 42,
            runs: Vec::new(),
        };
        rec.push(Input::default());
        rec.push(Input {
            held: Input::ATTACK,
            aim: (12, -34),
        });
        let encoded = rec.encode();
        let valid_boundaries: Vec<usize> = encoded
            .match_indices('\n')
            .skip(2)
            .map(|(idx, _)| idx + 1)
            .collect();
        assert_eq!(valid_boundaries.len(), 3);

        for cut in 0..encoded.len() {
            let prefix = &encoded[..cut];
            let result = Recording::decode(prefix);
            if valid_boundaries.contains(&cut) {
                assert!(result.is_ok(), "expected boundary {cut} to decode");
            } else {
                assert!(
                    result.is_err(),
                    "expected truncation at {cut} to fail: {prefix:?}"
                );
            }
        }
    }

    #[test]
    fn decode_rejects_wrong_versions_headers_and_scenes() {
        for bad in [
            "version 0\nscene arena\nseed 42\n",
            "version 3\nscene arena\nseed 42\n",
            "version 99\nscene arena\nseed 42\n",
            "version 18446744073709551616\nscene arena\nseed 42\n",
            "version -2\nscene arena\nseed 42\n",
            "version 02\nscene arena\nseed 42\n",
            "version +2\nscene arena\nseed 42\n",
            "version 2.0\nscene arena\nseed 42\n",
            "version one\nscene arena\nseed 42\n",
            "version 2 extra\nscene arena\nseed 42\n",
            "v 2\nscene arena\nseed 42\n",
            "scene arena\nversion 2\nseed 42\n",
            "version 2\nscene Arena\nseed 42\n",
            "version 2\nscene unknown\nseed 42\n",
            "version 2\nmap arena\nseed 42\n",
            "version 2\nscene arena\nrng 42\n",
        ] {
            assert!(Recording::decode(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn decode_names_the_old_version_it_refuses() {
        let old = "version 1\nscene arena\nseed 42\n1 0 0 0\n";
        for text in [old.to_string(), old.replace('\n', "\r\n")] {
            assert_eq!(Recording::decode(&text), Err(TOO_OLD));
        }
        assert!(TOO_OLD.contains("version 1 ") && TOO_OLD.contains(&format!("version {VERSION}")));
        assert_eq!(
            Recording::decode("version 3\nscene arena\nseed 42\n"),
            Err("unsupported recording version")
        );
    }

    #[test]
    fn decode_rejects_zero_and_huge_counts_and_oversized_inputs() {
        let exact = "version 2\nscene arena\nseed 7\n200000 0 0 0\n16000 1 0 0\n";
        assert_eq!(
            Recording::decode(exact).unwrap().runs.len(),
            2,
            "exact 1-hour limit must pass"
        );

        for bad in [
            "version 2\nscene arena\nseed 7\n0 0 0 0\n",
            "version 2\nscene arena\nseed 7\n216001 0 0 0\n",
            "version 2\nscene arena\nseed 7\n200000 0 0 0\n16001 1 0 0\n",
            "version 2\nscene arena\nseed 7\n4294967295 0 0 0\n",
            "version 2\nscene arena\nseed 7\n18446744073709551615 0 0 0\n",
            "version 2\nscene arena\nseed 7\n18446744073709551616 0 0 0\n",
            "version 2\nscene arena\nseed 7\n99999999999999999999999999999 0 0 0\n",
        ] {
            assert!(Recording::decode(bad).is_err(), "{bad:?}");
        }

        let oversized = "a".repeat(MAX_BYTES + 1);
        assert_eq!(Recording::decode(&oversized), Err("recording too large"));
    }

    #[test]
    fn decode_rejects_bad_numbers_and_malformed_whitespace() {
        for bad in [
            "version 2\nscene arena\nseed -1\n",
            "version 2\nscene arena\nseed +42\n",
            "version 2\nscene arena\nseed 042\n",
            "version 2\nscene arena\nseed 18446744073709551616\n",
            "version 2\nscene arena\nseed 0x2a\n",
            "version 2\nscene arena\nseed 42\n1 -1 0 0\n",
            "version 2\nscene arena\nseed 42\n1 65536 0 0\n",
            "version 2\nscene arena\nseed 42\n1 +1 0 0\n",
            "version 2\nscene arena\nseed 42\n1 01 0 0\n",
            "version 2\nscene arena\nseed 42\n1 0x1 0 0\n",
            "version 2\nscene arena\nseed 42\n1 0 32768 0\n",
            "version 2\nscene arena\nseed 42\n1 0 -32769 0\n",
            "version 2\nscene arena\nseed 42\n1 0 0 32768\n",
            "version 2\nscene arena\nseed 42\n1 0 0 -32769\n",
            "version 2\nscene arena\nseed 42\n1 0 -0 0\n",
            "version 2\nscene arena\nseed 42\n1 0 +0 0\n",
            "version 2\nscene arena\nseed 42\n1 0 +5 0\n",
            "version 2\nscene arena\nseed 42\n1 0 -05 0\n",
            "version 2\nscene arena\nseed 42\n1 0 - 0\n",
            "version 2\nscene arena\nseed 42\n1 0 1.5 0\n",
            "version 2\nscene arena\nseed 42\n1 0 0 0 0\n",
            "version 2\nscene arena\nseed 42\n1  0 0 0\n",
            "version 2\nscene arena\nseed 42\n 1 0 0 0\n",
            "version 2\nscene arena\nseed 42\n1 0 0 0 \n",
            "version 2\nscene arena\nseed 42\n1\t0\t0\t0\n",
            "version\t2\nscene arena\nseed 42\n",
            "version  2\nscene arena\nseed 42\n",
            "version 2\nscene arena\nseed 42\n\n",
            "version 2\nscene arena\nseed 42\n1 0 0 0\n\n",
            "version 2\nscene arena\nseed 42\n1 0\0 0 0\n",
        ] {
            assert!(Recording::decode(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn decode_accepts_each_button_and_rejects_every_unknown_held_bit() {
        for bit in 0..16 {
            let held = 1u16 << bit;
            for held in [held, held | Input::LEFT] {
                let text = format!("version 2\nscene arena\nseed 42\n1 {held} 0 0\n");
                let result = Recording::decode(&text);
                if bit < 10 {
                    assert_eq!(result.unwrap().runs[0].1.held, held);
                } else {
                    assert_eq!(result, Err("unknown held bits"), "{held}");
                }
            }
        }
        let all = "version 2\nscene arena\nseed 42\n1 65535 0 0\n";
        assert_eq!(Recording::decode(all), Err("unknown held bits"));
    }

    #[test]
    fn decode_rejects_wrong_or_mixed_line_endings() {
        for bad in [
            "version 2\rscene arena\rseed 42\r",
            "version 2\rscene arena\rseed 42\r1 0 0 0\r",
            "version 2\r\r\nscene arena\r\r\nseed 42\r\r\n",
            "version 2\n\rscene arena\n\rseed 42\n\r",
            "version 2\n\rscene arena\n\rseed 42\n",
            "version 2\r\nscene arena\nseed 42\n",
            "version 2\nscene arena\r\nseed 42\r\n",
            "version 2\nscene arena\nseed 42\n1 0 0 0\r\n",
            "version 2\r\nscene arena\r\nseed 42\r\n1 0 0 0\n",
            "version 2\nscene arena\nseed 42\n1 0\r 0 0\n",
        ] {
            assert!(Recording::decode(bad).is_err(), "{bad:?}");
        }
    }
}
