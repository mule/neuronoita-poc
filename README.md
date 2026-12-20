# NeuroNoita POC

Can coding agents build a playable sci-fi falling-sand game that runs on a Galaxy S9, Steam Deck and Windows/Linux PCs? The experiment starts with a small, reproducible simulation. The longer-term goal is to cross a damaged orbital station by manipulating its materials, for example by cooling plasma or dissolving a bulkhead.

**Status** — Research and implementation plan. The native engine has yet to be built. To try the existing browser sketch, open [the interactive research report](research/neuronoita-initial-research.html) and select **Gameplay & Sandbox**. It loads external scripts and uses random updates.

## Start here

- [Epic 1 on GitHub](https://github.com/mule/neuronoita-poc/issues/1) tracks the headless prototype. [Bootstrap the workspace](https://github.com/mule/neuronoita-poc/issues/2) is the first task.
- [Simulation contract and work breakdown](docs/epic-1.md) defines the first reproducible chamber.
- [Agent guide](AGENTS.md) covers ownership, checks and handoffs.

## Research decisions

The [Aether-Sand paper](research/aether-sand-research-paper.md) recommends Rust, 32×32 chunks and a three-slot emitter. The [Project BREACH report](research/neuronoita-initial-research.html) proposes C++20, 64×64 chunks and a four-slot rig. Both favor a headless CPU grid and a separate GPU renderer.

Epic 1 follows the paper's Rust roadmap for a small Cargo build and uses the report's chamber as the behavior reference. Chunk size, renderer and player equipment remain open. The 60 FPS goal and optional Galaxy S7 support need device measurements.
