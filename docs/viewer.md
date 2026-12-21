# Desktop viewer

Run from the repository root with stable Rust, a native linker and a desktop display.

```sh
cargo run --release -p viewer --locked -- --seed 42
```

On Ubuntu, install the runtime libraries with `sudo apt-get install libgl1 libgl1-mesa-dri libxi6 libxkbcommon0`. The window tries X11 first and falls back to Wayland. Resize it to fit the chamber. The bars preserve square cells and the header shows run state, seed, tick and FPS.

| Input | Action |
| --- | --- |
| Space | Pause or resume without catching up |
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

The default scene is the 180×100 chamber. Use `--scene stress` for the busy 512×288 grid. The seed is an unsigned 64-bit integer and defaults to 42.

The viewer requests vsync and schedules 60 ticks per second. A frame within 0.5 ms of 1/60 second counts as exactly one tick. At steady rates between about 58 and 62 Hz the simulation therefore follows the display, at most about 3% off and 0.1% slow at 59.94 Hz. After a stall it runs at most four scheduled ticks and drops any remaining whole ticks.

## Measuring a run

```sh
cargo run --release -p viewer --locked -- --scene stress --frames 720
```

`--frames` disables the brush, takes a positive frame count and exits after reporting timings. Runs longer than 120 frames skip the first 120 samples. Shorter runs and the 120-frame smoke test report all samples. In a bounded stress run the viewer rebuilds the scene every 120 ticks with the same seed. A frame crossing that boundary replays the excess ticks on the fresh scene.

CPU timing covers controls, ticks, any rebuild and RGBA conversion. It stops before texture upload. Frame intervals include upload, drawing and the wait for the next frame. Both p95 values use nearest rank.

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

## Owner trial

On 2026-12-21 the owner tried painting on this Windows PC. Their full verdict was “feels ok, lets try adding a player next”.

The owner reported nothing wrong and gave no separate comments on falling dust, spreading liquid, coolant on plasma, acid on alloy or the Windows edge stop.

**Recommended next epic** — A player character. The owner wants a cyberpunk character distinct from Noita’s, with a jetpack and a weapon instead of a wand. They want both a melee weapon attack, such as a sword strike, and a kick, with more elaborate melee and interaction options than Noita offers.
