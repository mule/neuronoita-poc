# NeuroNoita project status

Last updated 2026-12-21 · [Epic 3](https://github.com/mule/neuronoita-poc/issues/25) · [Game contract](docs/epic-3.md)

**Next up** — On 2026-12-21 the owner [approved the Trial 1 settings and merging PR #42](docs/viewer.md#owner-verdict-and-final-numbers). #33 and #34 can start once [PR #43](https://github.com/mule/neuronoita-poc/pull/43) for #32 merges. [Hardware checks](https://github.com/mule/neuronoita-poc/issues/36) remain open.

## Implemented

- Epic 1 provides the deterministic headless chamber, replay fixtures and [CPU baseline](docs/baseline.md).
- E2.1–E2.4 (#13–#16) share scenes and digest, convert cells to pixels, schedule ticks and display either scene in a resizable window with keyboard controls.
- E2.5 (#17) adds mouse painting while running or paused, material keys, wheel sizing and a brush preview.
- E3.1 (#26) adds the headless arena, equipment tables, input edges, fixed pools and game digest.
- E3.2–E3.6 (#27–#31) add movement, health, controls, sprites and input replay. The viewer opens the arena with a playable 6×12 character.
- E3.7 (#32) adds flying cells, jet exhaust and landing splashes. Attacks remain inactive until #33 and #34.

## Verification and limits

- E3.7 changes the movement checkpoints at tick 600 (`1c222b404dbce135`) and 737 (`b11cd8559ba4ac6b`). The first difference is at tick 151, when the jet lifts six coolant cells. At 306 the acid landing throws 24. The character dies and respawns one tick earlier. The recorded input is unchanged.
- Before E3.7, on Windows the viewer and headless tool agreed on seed 42 at tick 737 (`cdc710a2fae3fb38`) and on a live recording ending at tick 535 (`719f8536eaaf2c9b`). Both body sizes passed a window check. One of two [arena runs](docs/viewer.md#trial-build-timings-2026-12-21) missed the frame interval target.

- E3.1 on Windows verified four clear spawns, both lined pools through 3,600 idle ticks and matching game and simulation digests of `e21a9531ecc60cbd` for the seed 42 chamber at tick 600. The CI dependency check rejected a temporary normal dependency on `glam`.
- On 2026-12-21 the owner tried painting on Windows and said “feels ok, lets try adding a player next”. They reported nothing wrong and gave no separate feedback on the materials or edge stop.
- Windows with Rust 1.95 passed formatting, Clippy, both viewer builds, 65 workspace tests and the separate baseline test. Seed 42 still gives `e21a9531ecc60cbd` at tick 600. The normal dependency tree contains only sim.
- On Windows, simulated drags poured regolith and scrolling changed the radius. Both scenes passed framebuffer checks. Timing still varies between runs on the [virtual display](docs/viewer.md#windows-measurements-2026-12-21). In the [PR 24 review](https://github.com/mule/neuronoita-poc/pull/24#pullrequestreview-6440286348), 11 of 12 plain stress runs met all four targets. The other missed both frame interval targets.
- Ubuntu under WSL drew 120 frames in Xvfb. The smoke step rejected an abort, a 60-second timeout and a blank framebuffer. See GitHub for hosted CI and merge status.
