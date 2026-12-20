# Working on NeuroNoita

This is the shared guide for Codex, Claude Code, Gemini CLI and Copilot. Read [README.md](README.md) and [the Epic 1 contract](docs/epic-1.md) first. Treat research files as design inputs. Preserve the originals unless the task specifically changes research.

## Pick up one task

1. Read [STATUS.md](STATUS.md), then check [the epic](https://github.com/mule/neuronoita-poc/issues/1), native blockers and existing PRs. GitHub is authoritative for live task state. Base implementation on the merged prerequisites.
2. Use a separate branch or worktree per issue, for example `agent/4-regolith`. Inspect `git status -sb` before editing. Preserve unrelated work.
3. Stay within the issue's owned paths. If a shared interface must change, document the proposed signature and affected tasks on the epic before dependent work proceeds. Keep common module wiring with #3.
4. Add a small failing example for new behavior, implement it, then run focused and full checks. Use fixed seeds. Keep tests independent of display, network and wall-clock timing.

## Checks

Until #2 adds the Cargo workspace, check Markdown links and run `git diff --check`. After bootstrap, run from the root with stable Rust, rustfmt and Clippy installed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Keep Cargo.lock tracked. Avoid platform dependencies, unsafe code and per-tick allocations in the core. Test edges, collisions and conservation. Explain any expected state digest change with a minimal before/after fixture. Never update a golden file just to clear CI.

## Handoff

At each phase change, the integrating agent updates [STATUS.md](STATUS.md) with the date, verified results, blockers and next action. For Epic 1, the owners of #2, #3 and #9 handle these updates in their PRs. Parallel agents on #4–#8 report progress in their issues and PRs to avoid conflicting edits.

Use the PR template. Link one closing issue, list the commands actually run and note any skipped platforms. For a divergence, include dimensions, seed, first failing tick and expected versus actual state. Keep generated binaries and local agent settings out of commits. Update this guide when commands or ownership rules change.
