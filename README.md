# NeuroNoita POC

Can coding agents build a playable sci-fi falling-sand game that runs on a Galaxy S9, Steam Deck and Windows/Linux PCs? The experiment starts with a small, reproducible simulation. The longer-term goal is to cross a damaged orbital station by manipulating its materials, for example by cooling plasma or dissolving a bulkhead.

See [STATUS.md](STATUS.md) for current progress and the next task. To try the browser sketch, open [the interactive research report](research/neuronoita-initial-research.html) and select **Gameplay & Sandbox**. It loads external scripts and uses random updates.

## Start here

- [Epic 4 contract](docs/epic-4.md) defines the neon city, light the rules can read, crouching, guards and the dark level.
- [Epic 3 contract](docs/epic-3.md) defines the player and arena. Run `cargo test -p game --locked` for the headless checks.
- [Desktop viewer](docs/viewer.md) opens the playable arena with `cargo run --release -p viewer --locked`. Append `-- --scene hall` for the [dark level](docs/viewer.md#the-dark-level), where you sneak past two guards. Run with A/D, jump or fly with Space, crouch with S, aim with the mouse, attack with the left button and kick with F. Q swaps sword and gun, C is the torch, P pauses. An Xbox [controller](docs/viewer.md#controller) works too. Press B to paint or append `-- --scene chamber` for the original sandbox.
- [Epic 1 on GitHub](https://github.com/mule/neuronoita-poc/issues/1) tracks the headless prototype.
- [Simulation contract and work breakdown](docs/epic-1.md) defines the first reproducible chamber.
- [Agent guide](AGENTS.md) covers ownership, checks and handoffs.

## Build and test

Install stable Rust with rustup and a native linker (MSVC Build Tools on Windows or a C toolchain on Linux). Run from the repository root. No display or GPU is required.

```sh
rustup default stable
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

With Node installed, `node tools/raw-files.mjs` checks that no raw 3D file is in any commit.

Replay the chamber and measure CPU step times with these commands.

```sh
cargo run --release -p sim --example replay -- --seed 42 --ticks 600
cargo run --release -p sim --example baseline
```

Compare results with the [reference checkpoints and desktop timings](docs/baseline.md).

## Research decisions

The [Aether-Sand paper](research/aether-sand-research-paper.md) recommends Rust, 32×32 chunks and a three-slot emitter. The [Project BREACH report](research/neuronoita-initial-research.html) proposes C++20, 64×64 chunks and a four-slot rig. Both favor a headless CPU grid and a separate GPU renderer.

Epic 1 follows the paper's Rust roadmap for a small Cargo build and uses the report's chamber as the behavior reference. Chunk size, renderer and player equipment remain open. The 60 FPS goal and optional Galaxy S7 support need device measurements.
