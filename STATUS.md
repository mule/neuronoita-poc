# NeuroNoita project status

Last updated 2026-12-21 · [Epic 1](https://github.com/mule/neuronoita-poc/issues/1) · [Live milestone](https://github.com/mule/neuronoita-poc/milestone/1)

**Next up — review the headless simulation and its Windows/Linux CI results.** Check the [baseline](docs/baseline.md) before changing any material rule.

## Implemented

- Rust workspace, eight-byte cells, deterministic two-pass grid and headless CI (#2–#3).
- Dust, liquid and gas movement, quenching, corrosion and expiry (#4–#7).
- Seeded chamber, replay CLI, per-tick regression fixture and CPU benchmarks (#8–#9).

## Verification and limits

- Windows desktop passed formatting, Clippy and 34 tests including seeds 42 and 7 through tick 600. The separate benchmark test verified both workloads across all 120 steps. See the [README](README.md) for commands.
- Use GitHub for live PR checks and merge status. No mobile measurements yet.
- The Rust prototype has no window. The [research sandbox](research/neuronoita-initial-research.html) is a separate browser sketch. Rendering, chunking and gameplay remain future work.
