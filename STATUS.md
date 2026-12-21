# NeuroNoita project status

Last updated 2026-12-21 · [Epic 2](https://github.com/mule/neuronoita-poc/issues/12) · [Viewer contract](docs/epic-2.md)

**Next up** — Review the [window measurements](docs/viewer.md), repeat on a 60 Hz display and agree on frame pacing before painting (#17). The owner’s Windows trial and a Linux desktop check are open.

## Implemented

- Epic 1 provides the deterministic headless chamber, replay fixtures and [CPU baseline](docs/baseline.md).
- E2.1–E2.4 (#13–#16) share scenes and digest, convert cells to pixels, schedule ticks and display either scene in a resizable window with keyboard controls. The brush remains a stub.

## Verification and limits

- Windows with Rust 1.95 passed formatting, Clippy, both viewer builds, 58 workspace tests and the separate baseline test. Seed 42 still gives `e21a9531ecc60cbd` at tick 600. The normal dependency tree contains only sim.
- Automated Windows runs displayed both scenes. On the active 240 Hz virtual display, CPU p95 and discarded ticks met the numerical thresholds. Frame interval p95 and the proportion over 25 ms exceeded them in both runs.
- Ubuntu under WSL drew 120 frames in Xvfb. The smoke step rejected an abort, a 60-second timeout and a blank framebuffer. See GitHub for hosted CI and merge status.
