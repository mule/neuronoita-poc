# NeuroNoita project status

Last updated 2026-12-21 · [Epic 2](https://github.com/mule/neuronoita-poc/issues/12) · [Viewer contract](docs/epic-2.md)

**Next up** — The owner recommends a cyberpunk player character for the next epic. See the [Windows trial and player ideas](docs/viewer.md#owner-trial). A human Linux desktop check and a physical 60 Hz measurement remain open.

## Implemented

- Epic 1 provides the deterministic headless chamber, replay fixtures and [CPU baseline](docs/baseline.md).
- E2.1–E2.4 (#13–#16) share scenes and digest, convert cells to pixels, schedule ticks and display either scene in a resizable window with keyboard controls.
- E2.5 (#17) adds mouse painting while running or paused, material keys, wheel sizing and a brush preview.

## Verification and limits

- On 2026-12-21 the owner tried painting on Windows and said “feels ok, lets try adding a player next”. They reported nothing wrong and gave no separate feedback on the materials or edge stop.
- Windows with Rust 1.95 passed formatting, Clippy, both viewer builds, 65 workspace tests and the separate baseline test. Seed 42 still gives `e21a9531ecc60cbd` at tick 600. The normal dependency tree contains only sim.
- On Windows, simulated drags poured regolith and scrolling changed the radius. Both scenes passed framebuffer checks. Timing still varies between runs on the [virtual display](docs/viewer.md#windows-measurements-2026-12-21). In the [PR 24 review](https://github.com/mule/neuronoita-poc/pull/24#pullrequestreview-6440286348), 11 of 12 plain stress runs met all four targets. The other missed both frame interval targets.
- Ubuntu under WSL drew 120 frames in Xvfb. The smoke step rejected an abort, a 60-second timeout and a blank framebuffer. See GitHub for hosted CI and merge status.
