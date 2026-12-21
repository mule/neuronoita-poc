# Desktop viewer

Run from the repository root with stable Rust, a native linker and a desktop display.

```sh
cargo run --release -p viewer --locked -- --seed 42
```

On Ubuntu, install the runtime libraries with `sudo apt-get install libgl1 libgl1-mesa-dri libxi6 libxkbcommon0`. The window tries X11 first and falls back to Wayland. Resize it to fit the scene. The bars preserve square cells and the header shows run state, seed, tick and FPS. In the arena it also shows health, jet energy in ticks, gun and outfit. You are the pink character on the left. Attacks are inactive in this build.

| Input | Action |
| --- | --- |
| A, D | Run left or right |
| Space or W | Jump or swim. Hold for ten ticks or press again in the air to fly |
| S | Sink faster in liquid |
| Mouse | Aim |
| Q, T | Switch gun, switch outfit |
| B | Toggle painting. The mouse, number keys and wheel control the brush while enabled |
| P | Pause or resume without catching up |
| Period (`.`) | Pause and advance one tick per press |
| R | Restart with the same seed, keeping the pause state |
| N | Restart with the next seed, keeping the pause state |
| 0–3 | Empty (erase), Hull Alloy, Regolith (default), Coolant |
| 4–6 | Plasma, Nano-Acid, Steam |
| Mouse wheel | Increase or decrease radius by one cell per notch, from 0 to 12 (default 3) |
| Left mouse button | Hold to pour or drag to paint, even while paused |
| Esc | Quit |

Use the number row or keypad to select a material. The header shows the selected material and radius. The circle previews the brush. Radius 0 paints one cell. Each stroke replaces everything under it, including alloy. Release the button or move outside the image to end a stroke. On Windows, reaching the outermost pixel of the window’s drawing area also ends the drag. Press again to resume painting.

To set up a reaction, pause, paint coolant just above plasma and press period to step.

The default 320×180 arena starts with painting off. Use `--scene chamber` for the 180×100 chamber or `--scene stress` for the busy 512×288 grid. Both start with painting on and have no characters. The seed is an unsigned 64-bit integer and defaults to 42.

The viewer requests vsync and schedules 60 ticks per second. A frame within 0.5 ms of 1/60 second counts as exactly one tick. At steady rates between about 58 and 62 Hz the simulation therefore follows the display, at most about 3% off and 0.1% slow at 59.94 Hz. After a stall it runs at most four scheduled ticks and drops any remaining whole ticks.

## Recording and replay

Choose a fresh filename for each run. The viewer records the input delivered to each tick, starting at tick 1. Esc, closing the window, R, N, the first in-world paint stroke or one hour (216,000 ticks) ends the recording. Switching the brush on alone keeps recording. A stop before the first tick writes nothing.

```sh
cargo run --release -p viewer --locked -- --record trial.rec
cargo run --release -p viewer --locked -- --replay trial.rec
cargo run --release --locked -p game --example game-replay -- trial.rec.digest trial.rec
```

The header reports recording, save or failure. On quit, check the terminal. The viewer creates the input file and then a separate `.digest` file with the last tick and checksum. It never replaces either file. A write failure can leave a partial pair. Replay takes its scene and seed from the file and accepts only P, period and quit. At the end it freezes and compares the final checksum to the last line of the sidecar. Without that file it reports an unchecked end. A mismatch or failed save exits with status 1.

CI replays [movement.rec](../game/tests/fixtures/movement.rec) on both systems. The seed 42 route runs through dust into coolant, swims, flies over the partition, changes equipment, swims in acid, dies and respawns. Check ticks 0, 1, 60, 600 and 737. If #32 changes the result, the second PR to merge must explain the first difference before regenerating the log. From the root in Bash or PowerShell 7.4+ use

```sh
cargo run --release --locked -p game --example game-replay -- game/tests/fixtures/movement.rec > game/tests/fixtures/movement.rec.digest
```

## Measuring a run

```sh
cargo run --release -p viewer --locked -- --frames 720
cargo run --release -p viewer --locked -- --scene stress --frames 720
```

`--frames` disables the brush, takes a positive frame count and exits after reporting timings. Runs longer than 120 frames skip the first 120 samples. Shorter runs and the 120-frame smoke test report all samples. In a bounded stress run the viewer rebuilds the scene every 120 ticks with the same seed. A frame crossing that boundary replays the excess ticks on the fresh scene.

In a bounded arena run the viewer repeats the movement route above. CPU timing covers controls, ticks, any rebuild, sprites and RGBA conversion. It stops before texture upload. Frame intervals include upload, drawing and the wait for the next frame. All p95 values use nearest rank. After the arena run, the viewer separately times paired scripted game steps and isolated world steps from the same seed, one pair per requested frame with the same warm-up count. It reports p95 of the differences floored at zero. This estimates game overhead and includes timing noise. Once gameplay modifies the grid, the baseline world may also diverge.

### Trial build timings, 2026-12-21

Windows on the virtual streaming display described below, seed 42, 1080×636 release window. Each run measured 600 frames after 120 warm-up frames. No display settings changed.

| Scene | Game overhead p95 (estimate) | CPU p95 | Interval p95 | Over 25 ms | Discarded ticks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Arena 1 | 0.066 ms | 0.796 ms | 18.206 ms | 2/600 | 0 |
| Arena 2 | 0.134 ms | 0.747 ms | 17.994 ms | 5/600 | 0 |
| Stress 1 | — | 4.032 ms | 17.896 ms | 3/600 | 0 |
| Stress 2 | — | 4.572 ms | 17.405 ms | 1/600 | 0 |

The first arena run exceeded the [18 ms interval target](epic-3.md#performance-target). The other measured targets passed. Startup also varied. Separate 120-frame framebuffer checks included startup and dropped 21 arena ticks and 28 chamber ticks. A physical 60 Hz display remains untested.

### Windows measurements, 2026-12-21

[Reference desktop](baseline.md), Ryzen 5 3600, Windows 11 Pro Insider Preview, Rust 1.95.0 x86_64 MSVC. Windows reported 1920×1080 at **240 Hz** on the active Sunshine virtual display. The viewer used a 1080×636 window. Each release run above used seed 42 and measured 600 frames after warm-up.

| Measure | [60 Hz target](epic-2.md#performance-target) | Run 1 | Run 2 |
| --- | ---: | ---: | ---: |
| Ticks and colour conversion p95 | ≤ 8.3 ms | 5.854 ms | 5.856 ms |
| Frame interval p95 | ≤ 18 ms | 30.033 ms | 29.875 ms |
| Frames over 25 ms | ≤ 1% | 52/600 (8.667%) | 55/600 (9.167%) |
| Discarded ticks | 0 | 0 | 0 |

Both runs missed the frame interval and long-frame thresholds. The [PR 23 review](https://github.com/mule/neuronoita-poc/pull/23#pullrequestreview-6439831536) confirmed a 60 fps driver cap on the Sunshine virtual display. A minimal macroquad loop without viewer or simulation code also showed the earlier slow frames. The trigger was not isolated.

Later, the unchanged E2.4 build met all four targets in 10 of 10 runs on that display. Frame interval p95 ranged from 16.74 to 16.93 ms, CPU p95 from 3.0 to 3.5 ms, and 0–2 frames per run exceeded 25 ms. No ticks were discarded. No physical 60 Hz display has been measured.

On 2026-12-21 the owner opened the E2.4 window on this Windows PC, streamed through Vibepollo, and said it looked smooth.

## Epic 2 owner trial

On 2026-12-21 the owner tried painting on this Windows PC. Their full verdict was “feels ok, lets try adding a player next”.

The owner reported nothing wrong and gave no separate comments on falling dust, spreading liquid, coolant on plasma, acid on alloy or the Windows edge stop.

**Recommended next epic** — A player character. The owner wants a cyberpunk character distinct from Noita’s, with a jetpack and a weapon instead of a wand. They want both a melee weapon attack, such as a sword strike, and a kick, with more elaborate melee and interaction options than Noita offers.

## Trial 1

### Trial questions

1. Are run, jump and fall too slow, too fast or right?
2. Which outfit has the better jetpack, and does it recharge at the right speed? Should jump and jet share a key?
3. Does moving through dust and liquid feel fair?
4. Is the body the right size? Try 8×16 too. Is equipment easier to see?
5. Is the arena big enough?
6. Does S sink fast enough?
7. Do very short taps left or right feel off? Movement is in whole steps and the shortest taps do nothing.
8. Do you get stuck on dust in very low passages?
9. Does the hurt flash make the character hard to see?
10. Does hovering by tapping the jet in the Lift rig last too long?

### Owner verdict and final numbers

On 2026-12-21, after receiving the 6×12 build, the 8×16 build and a build with [PR #43’s exhaust and splashes](https://github.com/mule/neuronoita-poc/pull/43), the owner said “looks ok”. Asked whether to keep the current run and jump speeds, both jetpacks and the 6×12 body and merge [PR #42](https://github.com/mule/neuronoita-poc/pull/42), the owner said “yes, merge it”.

The settings stay unchanged. Both outfits use a 6×12-cell body and a jump speed of 361/256 (about 1.41) cells per tick upward before gravity. In air, gravity adds 0.0625 cells per tick to downward speed each tick, up to 2.5 cells per tick.

| Setting at 60 ticks per second | Runner | Lift rig |
| --- | ---: | ---: |
| Run speed (cells per tick) | 1.25 | 241/256 (about 0.94) |
| Jet thrust (cells per tick²) | 0.125 | 0.15625 |
| Maximum jet rise (cells per tick) | 1.25 | 1.25 |
| Full battery (jet ticks) | 100 | 140 |
| Recharge on ground with jet off (jet ticks per tick) | 4 | 4 |
| Recharge in air with jet off (jet ticks per tick) | 0.5 | 0.5 |

The owner did not answer the ten questions individually. Revisit the shared jump and jet key, short movement taps, hurt flash, Lift rig hover and arena size in Trial 2.
