# Headless simulation baseline

## Replay

Run `cargo run --release -p sim --example replay -- --seed 42 --ticks 600` from the workspace root. Counts follow material ID order. The [fixture](../sim/tests/fixtures/seed42.txt) records every tick so CI reports the first divergence.

| Tick | Digest | Empty | Alloy | Dust | Coolant | Plasma | Acid | Steam |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 4619b13ad192ad3b | 16492 | 461 | 218 | 384 | 48 | 397 | 0 |
| 1 | 8e7059e04d1ec4fa | 16492 | 461 | 218 | 384 | 48 | 397 | 0 |
| 60 | 632507b82ad7e287 | 16568 | 423 | 218 | 384 | 48 | 359 | 0 |
| 600 | 81e208e8e484129d | 16734 | 364 | 218 | 384 | 0 | 300 | 0 |

At tick 600, 97 pairs of acid and alloy have disappeared and all 48 plasma cells have expired. Empty cells increased by 242. The chamber does not exercise every reaction. The isolated quenching test verifies conversion to two steam cells and their full 80-tick lifetime.

## CPU timing

Run `cargo run --release -p sim --example baseline`. Results from one run on 2026-12-20 with an AMD Ryzen 5 3600, Windows 11 Pro Insider Preview, Rust 1.95.0 x86_64 MSVC, single simulation thread.

| 512×288 scene | Median | p95 |
| --- | ---: | ---: |
| Quiet | 0.509 ms | 0.792 ms |
| Active | 0.805 ms | 1.210 ms |

Both use seed 42 and an alloy floor. The active scene fills half the upper 144 rows with equal parts dust, coolant and acid. Each scene warms up for 120 steps, then runs five fresh 120-step batches to keep material moving. The 600 samples measure individual steps using nearest-rank percentiles. Scene setup, rendering and checksumming are excluded. Results vary with host load and do not predict mobile performance.
