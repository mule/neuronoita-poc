# Epic 2 · Desktop viewer contract

This file defines the viewer behavior. [Epic 2](https://github.com/mule/neuronoita-poc/issues/12) tracks tasks and progress.

## Structure

- `sim` stays a library with no dependencies. The new `viewer` crate depends on `sim`, never the reverse.
- In `viewer`, only `src/main.rs` may use macroquad. `frame.rs`, `clock.rs`, `session.rs` and `brush.rs` are plain Rust with ordinary tests.
- E2.1 moves two helpers from the example code into the public `sim` API, so the viewer and tests share them:

```rust
pub mod scene {
    pub fn chamber(seed: u64) -> World; // 180×100, unchanged
    pub fn stress(seed: u64) -> World;  // 512×288, the "active" baseline scene
}
pub fn digest(world: &World) -> u64;    // unchanged
```

## Ticks and frames

- The simulation runs at a fixed **60 ticks per second**. The display draws at its own rate, with vsync requested.
- Each frame adds its elapsed time to a store, then runs one tick for every 1/60 second stored.
- A frame within 0.5 ms of 1/60 second counts as exactly one tick. Otherwise, tiny timing differences on a 60 Hz display would cause visible stutter.
- Run at most 4 ticks per frame and discard any whole ticks left over. After a stall the world slows down briefly instead of racing to catch up.
- Draw the latest world without blending between ticks.
- Elapsed time decides only *when* ticks run. It never enters `sim`, so the same seed and tick count give the same world at any frame rate.

## Controls

| Input | Action |
| --- | --- |
| Space | Run or pause |
| `.` | Pause if running, then advance exactly one tick |
| R | Rebuild the scene with the same seed. Keep the paused state. |
| N | Add 1 to the seed and rebuild. Keep the paused state. |
| 0–6 | Select a material by its ID. 0 erases. |
| Mouse wheel | Change brush radius from 0 to 12 cells, default 3 |
| Left mouse button | Paint |
| Esc | Quit |

Command line: `--seed <u64>` (default 42), `--scene chamber|stress` (default `chamber`) and `--frames <n>`, which exits after n frames and prints timings.

## Painting

- Paint only between ticks, through `World::set`. Painting also works while paused.
- The brush is a solid disc that replaces whatever is there, including alloy. It uses no randomness.
- New plasma has life 120 and new steam has life 80. Other fields are zero.
- Join mouse positions with a line so fast strokes leave no gaps. Ignore cells outside the world.
- The same seed with the same strokes at the same ticks gives the same digest.

## Checking without a display

1. Ordinary tests cover colours, layout, timing, controls and painting.
2. A digest test confirms that the viewer's session matches the headless replay.
3. CI compiles the window code on both systems. On Linux it also runs the program on a virtual display for 120 frames.
4. Feel, real vsync and Windows window behavior need a person. The pull request must say who checked and on what machine.

## Performance target

Use a release build, the 512×288 stress scene and a 60 Hz display. Rebuild the scene every 120 ticks so it stays busy, skip the first 120 frames, then measure 600.

| Measure | Target | Reason |
| --- | ---: | --- |
| Ticks run in the frame plus colour conversion, p95 | ≤ 8.3 ms | Half a frame. The documented step alone is 4.394 ms. |
| Time between frames, p95 | ≤ 18 ms | The test program reached 16.832 ms. |
| Frames longer than 25 ms | ≤ 1% | A frame this long usually means a missed refresh. |
| Discarded ticks | 0 | The simulation keeps up. |

These targets apply to the desktop in `docs/baseline.md`. Print the numbers elsewhere, but never fail CI on timing. They do not predict phone or Steam Deck speed.
