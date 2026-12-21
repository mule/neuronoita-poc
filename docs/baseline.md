# Headless simulation baseline

## Replay

Run from the workspace root.

```sh
cargo run --release -p sim --example replay -- --seed 42 --ticks 600
cargo run --release -p sim --example replay -- --seed 7 --ticks 600
```

The [seed 42](../sim/tests/fixtures/seed42.txt) and [seed 7](../sim/tests/fixtures/seed7.txt) fixtures check every tick through 600 on both CI platforms.

| Seed | Tick | Digest | Empty | Alloy | Dust | Coolant | Plasma | Acid | Steam |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 42 | 0 | 4619b13ad192ad3b | 16492 | 461 | 218 | 384 | 48 | 397 | 0 |
| 42 | 1 | fcfac6e486239b1a | 16492 | 461 | 218 | 384 | 48 | 397 | 0 |
| 42 | 60 | 6fa5f19772c8c163 | 16554 | 430 | 218 | 384 | 48 | 366 | 0 |
| 42 | 600 | e21a9531ecc60cbd | 16726 | 368 | 218 | 384 | 0 | 304 | 0 |
| 7 | 0 | 8af1d79951be90d0 | 16468 | 461 | 206 | 421 | 48 | 396 | 0 |
| 7 | 1 | d68784701ceaa671 | 16468 | 461 | 206 | 421 | 48 | 396 | 0 |
| 7 | 60 | f893c875221b8484 | 16536 | 427 | 206 | 420 | 47 | 362 | 2 |
| 7 | 600 | 59b2315ecd9262b5 | 16697 | 371 | 206 | 420 | 0 | 306 | 0 |

Seed 42 loses 93 acid/alloy pairs and 48 plasma cells. Seed 7 loses 90 pairs, quenches one plasma with one coolant and expires 47 plasma and two steam cells.

The [straight-fall rule](epic-1.md) changes seed 42 starting at tick 1. In a 1×3 shaft at seed 42, two dust cells above empty used to give dust/empty/dust after one step. Now the upper grain follows the lower one, giving empty/dust/dust. Tick 0 is unchanged.

Only regenerate after reviewing a deliberate rule change and passing focused tests. Inspect both diffs and account for the first changed tick before committing.

```sh
cargo test --locked --lib --test invariants -- --skip chamber_matches_every_tick
cargo test --release --locked --test invariants regenerate_fixtures -- --ignored --exact
git diff -- sim/tests/fixtures
cargo test --workspace --locked
```

## CPU timing

Run from the workspace root. The first command checks the workload outside the timed run.

```sh
cargo test --release --example baseline --locked
cargo run --release -p sim --example baseline
```

Measured on 2026-12-21 on an AMD Ryzen 5 3600, Windows 11 Pro Insider Preview, Rust 1.95.0 x86_64 MSVC, single simulation thread.

| 512×288 scene | Median | p95 |
| --- | ---: | ---: |
| Quiet | 1.532 ms | 2.181 ms |
| Active | 3.085 ms | 4.394 ms |

The [quiet scene](../sim/examples/baseline.rs) and [active scene](../sim/src/scene.rs) both use seed 42 and an alloy floor.

- Quiet has 72 full rows of coolant over 72 full rows of dust. All cells remain unchanged.
- Active fills the 287 rows above the floor in row order. Starting at 42, advance a wrapping u64 state by multiplying by 6364136223846793005 and adding 1 per cell. The high four bits select alloy (0–2), dust (3–4), coolant (5–6), acid (7–8), plasma (9), steam (10) or empty (11–15). Both gases start with life 200. Every step has blocked dust moving diagonally, acid consuming alloy and steam present.

Each scene warms up for 120 steps, then runs five fresh 120-step batches. The 600 individual step times use nearest-rank percentiles (sorted samples 300 and 570, counting from 1). Setup, workload checks, rendering and checksumming are excluded. Results vary with host load and do not predict mobile performance.
