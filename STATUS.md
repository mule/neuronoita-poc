# NeuroNoita project status

Last updated 2026-12-21 · [Epic 2](https://github.com/mule/neuronoita-poc/issues/12) · [Viewer contract](docs/epic-2.md)

**Next up** — Once #13 merges, #14 (pixels and layout), #15 (timing and controls) and #18 (Epic 1 cleanup) can proceed independently. The working window (#16) needs #14 and #15. Painting (#17) follows #16.

## Implemented

- Epic 1 (#2–#9) provides the deterministic headless chamber, replay fixtures and [CPU baseline](docs/baseline.md).
- E2.1 (#13) shares both seeded scenes and the digest through `sim`, adds a macroquad viewer entry point and declares the four viewer interfaces. Their operations still panic until implemented.

## Verification and limits

- Windows with Rust 1.95 passed formatting, Clippy, the viewer build, 34 workspace tests and the separate baseline test. Both replay fixtures are unchanged. Seed 42 still gives `e21a9531ecc60cbd` at tick 600.
- The CI dependency check rejected a temporary normal dependency locally. See GitHub for Windows and Linux CI results and merge status.
- No desktop window trial or viewer timings yet. The [research sandbox](research/neuronoita-initial-research.html) remains a separate browser sketch.
