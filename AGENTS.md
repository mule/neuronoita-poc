# Working on NeuroNoita

This is the shared guide for Codex, Claude Code, Gemini CLI and Copilot. Read [README.md](README.md) and [the Epic 1 contract](docs/epic-1.md) first. For [Epic 2](https://github.com/mule/neuronoita-poc/issues/12), also read the [viewer contract](docs/epic-2.md). Treat research files as design inputs. Preserve the originals unless the task specifically changes research.

## Pick up one task

1. Read [STATUS.md](STATUS.md) and the [viewer contract](docs/epic-2.md), then check [Epic 2](https://github.com/mule/neuronoita-poc/issues/12), native blockers and existing PRs. GitHub is authoritative for live task state. Base implementation on the merged prerequisites.
2. Use a separate branch or worktree per issue, for example `agent/4-regolith`. Inspect `git status -sb` before editing. Preserve unrelated work.
3. Stay within the issue's owned paths. If a shared interface must change, document the proposed signature and affected tasks on the epic before dependent work proceeds. Keep common module wiring with #3 for Epic 1. For Epic 2, #13 wires the viewer modules. #14 owns frame.rs, #15 owns clock.rs and session.rs, #16 connects the window and #17 adds brush.rs behavior and mouse input. Only viewer/src/main.rs may use macroquad.
4. Add a small failing example for new behavior, implement it, then run focused and full checks. Use fixed seeds. Keep tests independent of display, network and wall-clock timing.

## Checks

Check Markdown links and run `git diff --check`. Run from the root with stable Rust, rustfmt and Clippy installed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p sim --example baseline --locked
cargo build -p viewer --locked
cargo tree -p sim -e normal --locked
```

The normal dependency tree must contain only `sim`. Keep Cargo.lock tracked. Avoid platform dependencies, unsafe code and per-tick allocations in the core. Test edges, collisions and conservation. Explain any expected state digest change with a minimal before/after fixture. Never update a golden file just to clear CI.

## Handoff

At each phase change in [Epic 2](https://github.com/mule/neuronoita-poc/issues/12), the integrating agent updates [STATUS.md](STATUS.md) with the date, verified results against the [viewer contract](docs/epic-2.md), blockers and next action. The owners of #13, #16 and #17 handle these updates in their PRs. Parallel agents on #14, #15 and #18 report progress in their issues and PRs and leave STATUS.md unchanged.

Use the PR template. Link one closing issue, list the commands actually run and note any skipped platforms. For a divergence, include dimensions, seed, first failing tick and expected versus actual state. Keep generated binaries and local agent settings out of commits. Update this guide when commands or ownership rules change.
