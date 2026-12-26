# NeuroNoita project status

Last updated 2026-12-26 · [Epic 4](https://github.com/mule/neuronoita-poc/issues/47) · [Epic 4 contract](docs/epic-4.md)

**Next up** — The owner has played [Trial 4](docs/viewer.md#trial-4), the dark level of E4.11 (#58), and agreed to the merge once the review has nothing left to fix. Player sight now favours the aim by default, as they chose. Better guard reactions come later. The questions of [Trial 3](docs/viewer.md#trial-3) are still open. Epic 3 still has the [hardware checks](https://github.com/mule/neuronoita-poc/issues/36) open.

## Implemented

- Epic 1 provides the deterministic headless chamber, replay fixtures and [CPU baseline](docs/baseline.md).
- E2.1–E2.4 (#13–#16) share scenes and digest, convert cells to pixels, schedule ticks and display either scene in a resizable window with keyboard controls.
- E2.5 (#17) adds mouse painting while running or paused, material keys, wheel sizing and a brush preview.
- E3.1 (#26) adds the headless arena, equipment tables, input edges, fixed pools and game digest.
- E3.2–E3.6 (#27–#31) add movement, health, controls, sprites and input replay. The viewer opens the arena with a playable 6×12 character.
- E3.7 (#32) adds flying cells, jet exhaust and landing splashes.
- E3.8 and E3.9 (#33, #34) add the blade, the kick and two guns.
- E3.10 (#35) draws the attacks, hits, deaths and warnings, adds a second fixed recording with every attack and prepares Trial 2. After the owner's first try the character turns to the aim, a mark shows the aim, attacks keep their direction and a controller works.
- E4.1 (#48) adds the Epic 4 contract, types for lamps, lights, crouching, the weapon in hand and guards, games built from a scene description, recording version 2 with the torch button, and a check that refuses raw 3D files. Nothing changes in play yet.
- E4.2–E4.6 and E4.8 (#49–#53, #55) add the new look with materials and soft light, baked sprites, crouching, one weapon in hand with the new controls, the city, and light the rules can read.
- E4.7 (#54) draws the player and the dummies from the baked sprites, with a pose for every action, a jetpack, the weapon in hand, hit reactions and falls. It prepares Trial 3.
- E4.9, E4.10 and E4.12 (#56, #57, #60) add bounced light and sharp shadows that agree with the rules, guards, and player sight with a memory.
- E4.11 (#58) adds the [dark level](docs/viewer.md#the-dark-level) with two guards, a lamp to bury and a door that opens for lamp light, bars for light and suspicion, and views of what guards and rules see. It prepares Trial 4.

## Verification and limits

- **E4.11 changes no digest of the arena, the chamber or the older recordings.** The door is hashed only where there is one. On Windows on 2026-12-26 three scripted ways lead out of the dark level with the seeds 42, 1 and 7, with no alarm, shot or death, and every guard who could notice the player is shown. Picture and rules agree in all 23 staged moments and on the three ways in every contrast and quality. Mid met the [speed targets](docs/viewer.md#dark-level-timings-2026-12-26) in both scenes on a busy PC, except that one of three replays of the gallery lost 4 ticks. High missed the graphics card target once in the arena. The owner has played the level. Whether with a controller or over a stream is not recorded. A window on Linux is untested.
- **E4.7 changes no rule and no digest.** On Windows on 2026-12-25 formatting, Clippy 1.95 and all workspace tests passed, and so did the checks of the raw files and the baked sprites. Both looks passed the 120-frame picture check. Tests play both recordings and random input with each gun: every move finds its sprites, standing feet are on the ground row, and the muzzle is within one cell of the bolt. A one-minute run met every [target](docs/viewer.md#runner-build-timings-2026-12-25) on a busy PC. Nobody has played it by hand or with a controller, and a window on Linux and a physical 60 Hz display are untested.
- **E4.1 changes every digest of a game with characters**, because the new state is hashed from tick 0. The world, bodies and attacks are the same: hashing only the old fields gave the old digest at all 738 ticks of `movement.rec` and all 1,219 of `attacks.rec` on Windows on 2026-12-24. The final digests are now `04acbf7eb0bf1f81` at tick 737 and `f42a71daf7a05e09` at tick 1218. Digests in the older entries below use the old fields. The chamber still gives `e21a9531ecc60cbd`.
- Recordings saved before E4.1 are version 1 and no longer play.
- On 2026-12-22 on Windows the attack recording gave `edda6599a41ab2df` at tick 1218 in the window and headless. `cargo test` checks every tick of it on both CI systems. Turning to the aim changed 139 of the 1,219 per-tick digests of `attacks.rec` (ticks 201–240, 713–722, 741 and 885–972), where the route runs one way and aims the other. The first is tick 201, where the player runs left and aims right: facing was left and is now right. Facing is the only state that differs. The five earlier checkpoints (0, 1, 60, 600 and 1218) and all of `movement.rec` are unchanged. All eight timed runs, in the arena, the full replay and the stress scene, met every target on a busy PC. [Details](docs/viewer.md#attack-build-timings-2026-12-22).
- Posted key and mouse messages in the real window reached the game for all attack controls, and painting ended a recording without firing. The owner confirmed that the controller works in Trial 2, without saying which one or whether it went through a stream. Tests cover it with simulated events. Unplugging a real controller, controllers on Linux and a physical 60 Hz display remain untested.
- E3.7 changes the movement checkpoints at tick 600 (`1c222b404dbce135`) and 737 (`b11cd8559ba4ac6b`). The first difference is at tick 151, when the jet lifts six coolant cells. At 306 the acid landing throws 24. The character dies and respawns one tick earlier. The recorded input is unchanged.
- Before E3.7, on Windows the viewer and headless tool agreed on seed 42 at tick 737 (`cdc710a2fae3fb38`) and on a live recording ending at tick 535 (`719f8536eaaf2c9b`). Both body sizes passed a window check. One of two [arena runs](docs/viewer.md#trial-build-timings-2026-12-21) missed the frame interval target.

- E3.1 on Windows verified four clear spawns, both lined pools through 3,600 idle ticks and matching game and simulation digests of `e21a9531ecc60cbd` for the seed 42 chamber at tick 600. The CI dependency check rejected a temporary normal dependency on `glam`.
- On 2026-12-21 the owner tried painting on Windows and said “feels ok, lets try adding a player next”. They reported nothing wrong and gave no separate feedback on the materials or edge stop.
- Windows with Rust 1.95 passed formatting, Clippy, both viewer builds, 65 workspace tests and the separate baseline test. Seed 42 still gives `e21a9531ecc60cbd` at tick 600. The normal dependency tree contains only sim.
- On Windows, simulated drags poured regolith and scrolling changed the radius. Both scenes passed framebuffer checks. Timing still varies between runs on the [virtual display](docs/viewer.md#windows-measurements-2026-12-21). In the [PR 24 review](https://github.com/mule/neuronoita-poc/pull/24#pullrequestreview-6440286348), 11 of 12 plain stress runs met all four targets. The other missed both frame interval targets.
- Ubuntu under WSL drew 120 frames in Xvfb. The smoke step rejected an abort, a 60-second timeout and a blank framebuffer. See GitHub for hosted CI and merge status.
