# NeuroNoita project status

Last checked 2026-12-20 · [Epic 1](https://github.com/mule/neuronoita-poc/issues/1) · [Setup PR #10](https://github.com/mule/neuronoita-poc/pull/10)

**Next up — #3, shared world and rule interfaces.**

## Current state

- The [simulation contract](docs/epic-1.md) defines the first chamber, tick order and replay checks. Rust and Cargo are confirmed. Graphics come later.
- Added the Cargo workspace and Windows/Linux CI workflow.
- Windows formatting, Clippy and smoke test passed. Hosted CI pending.

## Handoff sequence

1. After #2, [#3](https://github.com/mule/neuronoita-poc/issues/3) defines the world API and publishes the rule signatures.
2. After #3, five agents can work independently on dust, liquids, gases, reactions and replay (#4–#8).
3. [#9](https://github.com/mule/neuronoita-poc/issues/9) integrates the results, checks cross-platform replay and records timings.

Use the [GitHub milestone](https://github.com/mule/neuronoita-poc/milestone/1) for live progress and check each issue's blockers before starting.
