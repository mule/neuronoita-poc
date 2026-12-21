# Working on NeuroNoita

This is the shared guide for Codex, Claude Code, Gemini CLI and Copilot. Read [README.md](README.md) and [the Epic 1 contract](docs/epic-1.md) first. For [Epic 2](https://github.com/mule/neuronoita-poc/issues/12), also read the [viewer contract](docs/epic-2.md). Treat research files as design inputs. Preserve the originals unless the task specifically changes research.

## Pick up one task

1. Read [STATUS.md](STATUS.md) and the [game contract](docs/epic-3.md), then check [Epic 3](https://github.com/mule/neuronoita-poc/issues/25), native blockers and existing PRs. GitHub is authoritative for live task state. Base implementation on the merged prerequisites.
2. Use a separate branch or worktree per issue, for example `agent/4-regolith`. Inspect `git status -sb` before editing. Preserve unrelated work.
3. Stay within the issue's owned paths. If a shared interface must change, document the proposed signature and affected tasks on the epic before dependent work proceeds. #26 owns shared types and wiring. #27 owns body, #28 health, #29 viewer input and sprites, #30 recording and replay, #31 window integration, #32 debris and exhaust, #33 melee, #34 ranged and #35 effects and final measurements. Leave `sim/` unchanged. Only `viewer/src/main.rs` may use macroquad.
4. Add a small failing example for new behavior, implement it, then run focused and full checks. Use fixed seeds. Keep tests independent of display, network and wall-clock timing.

## Checks

Check Markdown links and run `git diff --check`. Run from the root with stable Rust, rustfmt and Clippy installed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p game --locked
cargo test -p sim --example baseline --locked
cargo build -p viewer --locked
cargo tree -p sim -e normal --locked
cargo tree -p game -e normal --locked
```

The only normal dependency of `game` is `sim`, which has none. Keep Cargo.lock tracked. Avoid platform dependencies, unsafe code and per-tick allocations in the core. #32 may put its allocation counter in a standalone doctest in `game/src/debris.rs` so allocator instrumentation stays outside the library. Test edges, collisions and conservation. Explain any expected state digest change with a minimal before/after fixture. Never update a golden file just to clear CI.

## Handoff

The owners of #26, #31 and #35 update [STATUS.md](STATUS.md) with the date, verified results, blockers and next action. Parallel tasks report in their issues and PRs. #32 may run alongside #31. If flying cells change the movement fixture, the second PR to merge updates it and explains why. #33 and #34 wait for both #32 and the owner's recorded Trial 1 verdict.

Use the PR template. Link one closing issue, list the commands actually run and note any skipped platforms. For a divergence, include dimensions, seed, first failing tick and expected versus actual state. Keep generated binaries and local agent settings out of commits. Update this guide when commands or ownership rules change.
