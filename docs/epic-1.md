# Epic 1 · Deterministic headless chamber

Given a seed and tick count, reproduce the same cellular world on Windows and Linux without opening a window. [GitHub epic](https://github.com/mule/neuronoita-poc/issues/1) owns live status. This document fixes the initial behavior so agents can work independently.

## Work order

| Issue | Owner's deliverable | Requires |
| --- | --- | --- |
| [#2](https://github.com/mule/neuronoita-poc/issues/2) | Bootstrap the Rust workspace and headless CI | None |
| [#3](https://github.com/mule/neuronoita-poc/issues/3) | Define the flat world and deterministic tick interfaces | #2 |
| [#4](https://github.com/mule/neuronoita-poc/issues/4) | Implement regolith settling and displacement | #3 |
| [#5](https://github.com/mule/neuronoita-poc/issues/5) | Implement coolant and acid flow | #3 |
| [#6](https://github.com/mule/neuronoita-poc/issues/6) | Implement plasma and steam rise and expiry | #3 |
| [#7](https://github.com/mule/neuronoita-poc/issues/7) | Implement quenching and hull corrosion | #3 |
| [#8](https://github.com/mule/neuronoita-poc/issues/8) | Build the seeded chamber and replay probe | #3 |
| [#9](https://github.com/mule/neuronoita-poc/issues/9) | Verify integrated replay and record a CPU baseline | #4, #5, #6, #7, #8 |

After #3 merges, #4 through #8 can proceed in separate worktrees. Each rule owns its module and inline tests. #8 uses only the public world API. #9 owns cross-module fixtures and timing. Keep intermediate tests valid while other hooks are still empty.

## Core contract for #3

- One Rust library named `sim`. Store a flat row-major array indexed by `y * width + x`. Origin is top left. Reject zero or overflowing dimensions. Outside is sealed. No row wrapping.
- Use explicit IDs in chamber order. Empty 0, Hull Alloy 1, Regolith 2, Coolant 3, Plasma 4, Nano-Acid 5, Steam 6. Keep cells at eight bytes with material, signed 16-bit temperature, lifetime, flags, color variation and two signed velocity bytes. Test size. Keep update marks separate from persistent state.
- Expose checked construction with a u64 seed, cell access and replacement, dimensions, row-major cells, tick number and a single-step operation. Tick 0 is the initial state. Publish exact Rust signatures in #3.
- Use a documented integer function of seed, tick, coordinates and decision kind for tie breaks and corrosion. During the step from tick N to N+1, `choice` uses N in both passes. Specify wrapping arithmetic, fixed-width inputs and test vectors. Keep chamber fill choices independent of movement.
- Scan bottom to top for powder and liquids, then top to bottom for gases, including boundary rows. Choose each row's horizontal direction deterministically. Skip already processed cells. A successful move, swap or reaction locks both sites for the rest of the tick with one exception. When dust, coolant or acid falls straight down into empty space, only dust, coolant or acid directly above its source may enter that vacancy by falling straight down in the same tick. This can repeat up a mixed column. Each destination stays locked and each actor moves at most once. Displacement, diagonal and sideways moves, gas moves and reactions leave no such vacancy. An unmoved actor finishes its turn once. Clear marks before the next tick.

## Rule order

These are simplified decisions for the first implementation. The [browser sandbox](../research/neuronoita-initial-research.html) demonstrates the interactions and uses different random and lifetime rules.

1. Empty and alloy have no active turn. Dust swaps downward with empty, coolant, acid or steam. Otherwise try both empty downward diagonals in seeded order.
2. Before liquid movement, inspect the unlocked cell immediately below. Coolant over plasma becomes two steam cells of life 80. Acid over alloy consumes both into empty cells when the seeded roll in 0..99 is below 4. No other contacts react.
3. If no reaction occurs, liquids fall into empty or swap down with steam. Otherwise try both empty horizontal neighbors in seeded order.
4. Eligible gas with life 0 or 1 expires into empty without locking the cell. Another gas can rise into it during the same tick. Otherwise decrement life once and try empty cells directly above, then both upward diagonals in seeded order. Blocked gas still ages. A displaced or newly created gas waits until the next tick.

Movement preserves whole cells. Verify material counts separately from conversions and expiry. Defer heat transport, pressure, chunking, parallel simulation, rendering, controls and packaging.

## Replay and evidence

After #8, run the following from the workspace root.

```sh
cargo run --release -p sim --example replay -- --seed 42 --ticks 600
```

Use the 180×100 geometry in `seedDemoChamber`, integer fill percentages of 80/85/85 for coolant, acid and dust respectively, and initial plasma life 120. Initialize unused fields to zero. Print tick, digest and counts in ID order at 0, 1, 60, 600 when reached and at the final tick, without duplicates.

Use 64-bit FNV-1a for a portable regression checksum. Feed width and height as little-endian u32, seed and tick as little-endian u64, then cells in row order. For each cell feed ID, little-endian i16 temperature, life, flags, variation, vx and vy as bytes. Exclude padding and scratch state.

#9 compares both CI platforms against one reviewed fixture. Measure quiet and active 512×288 scenes separately in release mode. Report median and p95 step time with reproduction details. Desktop measurements cannot establish mobile frame rates.
