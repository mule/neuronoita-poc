# NeuroNoita project status

Last checked 2026-12-20 · [Epic 1](https://github.com/mule/neuronoita-poc/issues/1) · [Setup PR #10](https://github.com/mule/neuronoita-poc/pull/10)

**Next up — [#2, bootstrap Rust and Cargo](https://github.com/mule/neuronoita-poc/issues/2).** Create the headless workspace and run a smoke test on Windows and Linux. No prerequisite issues are open for this task.

## Current state

- The [simulation contract](docs/epic-1.md) defines the first chamber, tick order and replay checks. Rust and Cargo are confirmed. Graphics come later.
- All eight implementation tasks are open. The only runnable prototype is the [browser sandbox](research/neuronoita-initial-research.html).
- The native build, CI results, replay checksums and CPU baseline are still pending.

## Handoff sequence

1. After #2, [#3](https://github.com/mule/neuronoita-poc/issues/3) defines the world API and publishes the rule signatures.
2. After #3, five agents can work independently on dust, liquids, gases, reactions and replay (#4–#8).
3. [#9](https://github.com/mule/neuronoita-poc/issues/9) integrates the results, checks cross-platform replay and records timings.

Use the [GitHub milestone](https://github.com/mule/neuronoita-poc/milestone/1) for live progress and check each issue's blockers before starting.
