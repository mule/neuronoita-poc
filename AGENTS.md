# Working on NeuroNoita

This is the shared guide for Codex, Claude Code, Gemini CLI and Copilot. Read [README.md](README.md) and [the Epic 1 contract](docs/epic-1.md) first. For [Epic 2](https://github.com/mule/neuronoita-poc/issues/12), also read the [viewer contract](docs/epic-2.md). For [Epic 4](https://github.com/mule/neuronoita-poc/issues/47), read [its contract](docs/epic-4.md). The [Epic 3 contract](docs/epic-3.md) stays valid where that one is silent. Treat research files as design inputs. Preserve the originals unless the task specifically changes research.

## Pick up one task

1. Read [STATUS.md](STATUS.md) and the [Epic 4 contract](docs/epic-4.md), then check [Epic 4](https://github.com/mule/neuronoita-poc/issues/47), native blockers and existing PRs. GitHub is authoritative for live task state. Base implementation on the merged prerequisites.
2. Use a separate branch or worktree per issue, for example `agent/4-regolith`. Inspect `git status -sb` before editing. Preserve unrelated work.
3. Stay within the issue's owned paths. If a shared interface must change, document the proposed signature and affected tasks on the epic before dependent work proceeds. The table below shows who owns what. Leave `sim/` unchanged. Only `viewer/src/main.rs` and `viewer/src/gpu/` may use macroquad.
4. Add a small failing example for new behavior, implement it, then run focused and full checks. Use fixed seeds. Keep tests independent of display, network and wall-clock timing.

## Epic 4 owners

Each issue lists its exact files. No two open tasks share one, except the digests in `game/tests/fixtures/`: the second to merge updates them and explains why.

| Task | Owns |
| --- | --- |
| E4.1 (#48) | Contract, shared types and wiring, recording version 2, raw file check |
| E4.2 (#49) | `viewer/src/gpu/`, `viewer/src/{main,cli}.rs`, the workflow |
| E4.3 (#50) | `assets/`, `tools/bake/`, `viewer/src/atlas.rs`, `docs/assets.md` |
| E4.4 (#51) | `game/src/{body,health,debris,exhaust}.rs`, body height in `melee.rs` and `ranged.rs` |
| E4.5 (#52) | `game/src/{melee,ranged,items,lib,state}.rs`, `viewer/src/input.rs`, the key list in `viewer/src/main.rs`, `attacks.rec`, `docs/viewer.md` |
| E4.6 (#53) | `viewer/src/gpu/`, `viewer/src/{art,effects}.rs` |
| E4.7 (#54) | `viewer/src/{runner,sprite,main}.rs`, Trial 3 |
| E4.8 (#55) | `game/src/{light,arena}.rs`, lamps in `scene.rs` and `digest.rs` |
| E4.9 (#56) | `viewer/src/gpu/`, `viewer/src/main.rs`, room light in `scene.rs` |
| E4.10 (#57) | `game/src/{guard,melee,ranged}.rs`, NPCs in `lib.rs`, guard rows in `items.rs` |
| E4.11 (#58) | `game/src/scene.rs`, scene name in `record.rs`, `viewer/src/{hud,main,cli}.rs`, Trial 4 |
| E4.12 (#60), before E4.11 | `game/src/sight.rs` and its line in `lib.rs`, `viewer/src/gpu/`, `viewer/src/{hud,main,cli,input}.rs`, `docs/viewer.md` |

## Checks

Check Markdown links and run `git diff --check`. Run from the root with stable Rust, rustfmt, Clippy and Node installed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p game --locked
cargo test -p sim --example baseline --locked
cargo build -p viewer --locked
cargo tree -p sim -e normal --locked
cargo tree -p game -e normal --locked
node --test tools/raw-files.test.mjs
node tools/raw-files.mjs
node tools/bake/check.mjs
```

The only normal dependency of `game` is `sim`, which has none. Keep Cargo.lock tracked. **Never commit a raw 3D file** (GLB, glTF, FBX, OBJ, USDZ, Blender), not even for one commit. They belong in the private repository. Avoid platform dependencies, unsafe code and per-tick allocations in the core. #32 may put its allocation counter in a standalone doctest in `game/src/debris.rs` so allocator instrumentation stays outside the library. Test edges, collisions and conservation. Explain any expected state digest change with a minimal before/after fixture. Never update a golden file just to clear CI.

## Handoff

One pull request per task. Its worker owns it until it is ready to merge: CI, review answers, fixes and conflicts. A different model from the one that wrote it reviews it. The owner is asked before the merge.

The owners of #48, #54 and #58 update [STATUS.md](STATUS.md) with the date, verified results, blockers and next action. Other tasks report in their issues and PRs.

Use the PR template. Link one closing issue, list the commands actually run and note any skipped platforms. For a divergence, include dimensions, seed, first failing tick and expected versus actual state. Keep generated binaries and local agent settings out of commits. Update this guide when commands or ownership rules change.
