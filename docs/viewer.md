# Desktop viewer

Run from the repository root with stable Rust, a native linker and a desktop display.

```sh
cargo run --release -p viewer --locked -- --seed 42
cargo run --release -p viewer --locked -- --scene hall
```

The first line opens the **arena**, the default. The second opens the [**dark level**](#the-dark-level). The header and the window title name the dark level, and the header also says how to start each of the two.

On Ubuntu, install the runtime libraries with `sudo apt-get install libgl1 libgl1-mesa-dri libxi6 libxkbcommon0 libudev1`. Building also needs `libudev-dev` and `pkg-config` for controllers. The window tries X11 first and falls back to Wayland. Resize it to fit the scene. The bars preserve square cells and the header shows run state, seed, tick and FPS. In the arena it also shows health, jet energy in ticks, the weapon in hand and the outfit, and “Low” and “Torch” while those are on. Health turns red with “LOW” from 30 points down, and jet turns red with “EMPTY” below four ticks. You are the runner in the white jacket on the left. The other three figures have red lights and are practice dummies: two in yellow and, on the far right, one in blue-grey plate. They never aim, so their weapons hang. With `--plain` you are pink and they are yellow and white.

| Input | Action |
| --- | --- |
| A, D | Run left or right |
| Space or W | Jump or swim. Hold for ten ticks or press again in the air to fly |
| S | Crouch, or sink faster in liquid |
| X | Stay low, press again to stand up. A jump, liquid and death also end it |
| Mouse | Aim. The character turns to the side you aim at |
| Left mouse button | Attack with the weapon in hand, towards the aim. Hold to keep shooting the gun. Each swing of the sword needs its own press |
| Right mouse button or E | With the gun: the scatter shot, one per press. With the sword: nothing yet |
| Q or a notch of the wheel | Swap between sword and gun. It takes 8 ticks, and you cannot attack meanwhile |
| F | Kick, to the side you aim at. In the air next to metal it also pushes you off |
| C | Torch on or off |
| M | Contrast of the shadows: Clear, Dramatic, Soft. Only the picture changes. The header names it unless it is Clear |
| K | Player sight: Aim, Round, Off. The header names it unless it is Aim |
| V | What the guards see: the view of each guard you see or are warned of. A help for testing |
| L | The light that the rules see: blue is hidden, orange is dim, pale yellow is lit. A help for testing |
| T | Switch outfit |
| B | Toggle painting. The mouse, number keys and wheel control the brush while enabled |
| P | Pause or resume without catching up |
| Period (`.`) | Pause and advance one tick per press |
| R | Restart with the same seed, keeping the pause state |
| N | Restart with the next seed, keeping the pause state |
| 0–3 | Empty (erase), Hull Alloy, Regolith (default), Coolant |
| 4–6 | Plasma, Nano-Acid, Steam |
| Mouse wheel | Increase or decrease radius by one cell per notch, from 0 to 12 (default 3) |
| Left mouse button while painting | Hold to pour or drag to paint, even while paused |
| Esc | Quit |

Use the number row or keypad to select a material. The header shows the selected material and radius. The circle previews the brush. Radius 0 paints one cell. Each stroke replaces everything under it, including alloy. Release the button or move outside the image to end a stroke. On Windows, reaching the outermost pixel of the window’s drawing area also ends the drag. Press again to resume painting.

While painting is on, the mouse buttons do not attack and the wheel does not swap. E, F and Q still work. A controller can do everything but attack.

You hold one weapon at a time, so a shot and a swing never overlap. A press that cannot act at once is remembered for ten ticks and then acts with the weapon in hand at that time. Two presses are not kept: a swap during a swap, and the second button with the sword. Death clears whatever is remembered, and swapping clears a remembered scatter shot.

### The two looks

The arena has textured metal, dust, liquids and gas, with glow and soft light. The attacks, bars and header mean the same in both looks. The new look needs a graphics card that runs OpenGL 3.3 shaders. Without one the viewer prints a line that starts with “Plain look:”, shows a short note in the header and draws flat colours.

`--plain` always draws flat colours. The chamber and the stress scene have no new look. If a shader fails to build, the viewer names it, shows the card's message and exits with code 1. Start it with `--plain` until that is fixed.

### Player sight

You see only what the runner could see. Places you have seen stay dim, blue and frozen as they were. Places you have not seen are dark. A guard shows only in sight. [The contract](epic-4.md) has the rules. They live in `game/src/sight.rs`, read the game and change nothing in it.

- **Aim**, the default, sees a cone towards the mouse and a small circle around you. **Round** looks to all sides. **Off** shows everything. K steps through them in this order, and `--sight aim`, `--sight round` or `--sight off` starts with one.
- **Orange outline** with moving stripes and a view cone: a guard you cannot see who could notice you. It is always shown.
- **Blue outline**, still and broken: the place where you last saw a guard. It fades.
- **Rings** are steps you hear. **? and !** are voices.
- **Small gaps** between places you have seen are filled in from the still, so there are no black patches behind and inside crates. A gap is at most 14 cells in the open and 24 through metal and dust. The fill holds no characters. Rooms behind walls and deep ground stay dark.
- Everything shows while you paint. A restart or a new seed forgets what you saw.
- Light still falls through gaps from a place you cannot see, also from a hidden guard's torch, gun flash or jet. It shows only in places you see, because the rules count it on you too. If none of it falls straight on such a place, it is left out, so nothing tells that the guard is there.
- A hidden guard's body, shadow, health bar, damage numbers and dimmed sign do not show, and neither does the source of its light. Bolts and impacts show only in places you see.
- After Off or painting, the places you remember are still there, and the memory takes nothing from the time in between.
- `--plain`, the chamber, the stress scene and all checks of light run without it.

The arena has no guards. There it hides practice dummies behind walls.

### The dark level

`--scene hall` is a level to sneak through, from the upper left to the way out at the lower right. It fits the screen. You start above a lit gallery. Below it lies a dark basement with dust and a crate. A shaft leads on to a hall with a lamp, and under its floor runs a crawlway. A guard walks in the gallery and another stands in the hall. At the end is a door with an eye.

| Way | What you do | Length of the recording |
| --- | --- | ---: |
| Dark | Drop into the basement, shoot the plug of the dust store over the lamp, wait until the dust has buried it, and cross the dark hall over the guard | 18 s |
| Gallery | Hide behind the low block, kill the guard from behind, then bury the lamp from the shaft | 22 s |
| Crawlway | Go down the hatch in the shaft, crawl under the lit hall and come up behind the guard | 14 s |

**The door opens for lamp light only.** A closed store of dust above it holds back the light of a lamp. Shoot a hole in the thin tray below the store. When the dust has run out, the light falls on the eye. The eye turns from red to green, and after one second the door opens. A torch does nothing, and the level says so when you try. The door is ordinary metal, so you can also cut through it, slowly.

- **The bar over your head** shows how much light falls on you: blue is hidden, orange dim, pale yellow lit. The two white marks are the limits, 50 and 130 of 255. The header has the word. Only levels with guards show it.
- **The bar over a guard** is its suspicion. You see it only for a guard you see or are warned of. A calm guard has a pale bar, and "..." while it could notice you. At about a third it turns orange with "?" and comes to look. When it is full, it is red with "!" and the guard shoots.
- **White sparks that fly back** from a guard: its chest plate stopped your bolt. It is not hurt. Shoot it from behind.
- **Peek before you move.** From an edge, a low gap, the slit in the crawlway's roof and a hole in the thin panel in the shaft you can watch a guard for more than three seconds while it notices nothing.
- R brings back guards, lamps, dust and door, and forgets what you saw. Dying does not: you start again at the upper left, dead guards stay dead and buried lamps stay buried.
- "You got out" ends nothing. R starts again.

Known and left as it is: a guard that lost you gives up and goes back, and one at the end of its patrol waits there while you are dead.

In all three recordings the player kills the guard in the hall from behind. The shot at the tray is loud enough for that guard to hear, so leaving it alive makes the door harder. No recording shows a way out without a kill.

The tests play three recordings, one for each way, with the seeds 42, 1 and 7. In all nine runs the player gets out with no alarm, no shot and no death, and suspicion stays at most 106 of 1,000. Every guard who could notice the player is shown on the way, with sight towards the aim and all around. CI compares the digests of the recordings on both systems. Watch one with

```sh
cargo run --release -p viewer --locked -- --replay game/tests/fixtures/hall-dark.rec
```

The others are `hall-gallery.rec` and `hall-crawlway.rec`. After an intended change of the level, record them again with `cargo test --release -p game --test hall --locked -- --ignored record_the_ways` and explain why.

### Light and shadow

Neon bounces off walls and floors. Up to eight small lamps at a time throw sharp shadows, also those of figures. Signs, tubes and acid are large, so their shadows are soft. A torch has a beam with the same width and strength as in the rules.

- **All lamps come from the game**, through `Game::lamps` and `Game::lights`. If there are more than eight small ones, the strongest near the player are sharp. A lamp changes between sharp and soft over 12 ticks, and only for one that is at least 1.4 times as strong, so equal lamps do not take turns. Each newcomer costs at most one lamp its place. A torch is always sharp and takes a place at once. A gun flash takes only a free one, because it is over before a lamp has faded.
- **Contrast** (M) is a matter of taste. Clear is the default.
- **Quality** is `low`, `mid` (default) or `high` in the environment variable `VIEWER_QUALITY`. Low works out bounced light at every second pixel. High follows it in finer steps. They use 2, 4 and 8 rays for the edge of a sharp shadow.
- **The still** without characters has its own bounces and its own choice of lamps, and is always worked out in Low. It takes nine steps, one for each frame, because a whole one in a single frame costs too much. A figure with `shown` off leaves nothing in the picture either: no shadow and no dimmed sign behind it.

#### Does the picture agree with the rules?

Hiding depends on the rules' light, and the player judges by the picture. So no place may look lit and be hidden, or the other way round. The viewer compares both in every open tile of 2×2 cells. [The contract](epic-4.md) has the limits and one exception at the edge of a torch beam.

```sh
VIEWER_CHECK_LIGHT=1 cargo run --release -p viewer --locked
VIEWER_CHECK_LIGHT=1 cargo run --release -p viewer --locked -- --scene hall
```

The first plays 13 staged moments of the arena, 15 samples of attacks.rec and 480 poses with a torch. The second plays 10 staged moments of the dark level and the three ways through it, every two seconds. Both do so in all three contrasts, print the numbers and end. The first takes one to three minutes on a graphics card, the second half a minute. **Run both in all three qualities before merging a change to light.** The moments and the ways must have `0 wrong` and `0 bodies`, or it exits with code 1. The samples and poses are counted separately. With `VIEWER_CHECK_IMAGE` set, as in CI, the viewer stops with an error if one of them fails in Clear and Mid, if a still shows any trace of a character, or if player sight lets a hidden guard, or its torch behind a closed wall, change the picture by more than 1 of 255 levels. It also stops if the torch shows out of sight, or if the picture after a break from player sight has anything from before it but the memory. Software drawing gives the same numbers but needs about a second for each picture.

Results on 2026-12-26, RTX 3070:

| | Low | Mid | High |
| --- | ---: | ---: | ---: |
| 23 moments, 69 pictures with something wrong | 0 | 0 | 0 |
| Ways through the dark level, 78 pictures with something wrong | 0 | 0 | 0 |
| attacks.rec, 45 pictures with something wrong | 0 | 0 | 0 |
| 480 torch poses that are wrong in some contrast | 7 | 7 | 8 |
| of their 1,440 pictures, with a wrong place as large as a body | 4 | 4 | 4 |

- **Known limit.** Within a few cells of a corner the rules' tiles turn the shadow of a torch or gun flash, because a half-filled tile counts as closed. Mostly one or two tiles are wrong, at most 22, in a line one tile wide. Places as large as a body, which is what hiding counts, are wrong only while a gun flashes, for 6 ticks.
- **Glowing parts of figures**, such as the blade, the gun and the boots, throw only a faint light on what is near them, because the rules do not know it. With twice as much, one to three tiles beside the blade looked lit and were hidden. The parts themselves are as bright as before.
- **Falling dust.** The rules work out one lamp in each tick, so with the seven lamps of the dark level their light is up to 7 ticks (0.12 s) behind dust that falls through it. The picture is not. Looking every 20 ticks instead of every 120, that shows on the ways while dust falls from the two stores, in 7 of about 160 moments, now and then in a place as large as a body.
- **The picture is a little brighter.** At the start of the arena in Clear 25% of the tiles are one band off, nearly all of them dim in the picture and hidden in the rules, or lit and dim. The rules know no night sky and no bounces.
- **Metal** lets 48 of 256 through for each cell in the rules. It was 182, and half the light passed a wall of one cell.
- **Acid** gives a tenth of the light it used to, and still looks as bright. With more, the pool looked lit and was hidden.

### The figures

In the new look every character is put together from [baked sprites](assets.md): far arm, body in the colours of its outfit, jetpack, near arm and the weapon in hand. The arm turns to the aim in steps of 7.5 degrees. The gun is moved a little so that its muzzle lies on the way of the bolts. That also keeps it below the visor. Flames leave the two nozzles of the jetpack. An outfit without one in its picture has none.

- The figure is only a picture. `viewer/src/runner.rs` reads the game and remembers steps, hit reactions and falls. It never changes a rule or a digest.
- A dead figure falls in one of three ways, drops to the ground and lies there until it respawns. In the rules its body stays where it died.
- A character that is pushed hard leans back for as long as it slides, unless it does something of its own.
- Something in a loadout without a picture is named in the header, as “No picture:”. The rest of the figure still shows.
- Between running and jumping the legs change at once. That is known and left for Epic 5.

### Aiming

A short white mark near the character points at the aim. Shots and swings start at the shoulder and go to the exact cell under the pointer. The character always faces that side, so running away from the aim shows as running backwards. Aiming straight up or down keeps the current side. The blade and the kick take their direction when they start. They keep it to the end even if you move the aim, and the character turns only afterwards.

### Controller

The names follow the Xbox layout. You can plug a controller in at any time. Unplugging it releases everything it held, and so does leaving the window. The outfit has no button, use T.

| Controller | Action |
| --- | --- |
| Left stick or D-pad left and right | Run |
| Left stick or D-pad down | Crouch, or sink faster in liquid |
| Press the left stick | Stay low, press again to stand up |
| Right stick | Aim. At rest you aim straight ahead, the way you last ran. The left stick pushed steeply up aims up |
| RT or X | Attack with the weapon in hand |
| RB | With the gun: the scatter shot. With the sword: nothing yet |
| B | Kick |
| LB | Nothing yet, kept for the dodge |
| A or LT | Jump or swim. Hold or press again in the air to fly |
| Y | Swap between sword and gun |
| D-pad up | Torch on or off |
| Start | Pause or resume |
| Back | Restart with the same seed |

The device you used last decides the aim: moving the mouse by more than two pixels or pressing a key takes it, and so does pressing a controller button or moving the right stick. Small stick movements are ignored: 35% for aiming, 40% for running and 60% for sinking. If several controllers are plugged in, they all steer the same character. A recording stores the resulting input, so it replays without a controller.

On Windows the viewer reads XInput. That covers Xbox controllers and the virtual Xbox controller that Moonlight and Vibepollo create for a stream. It does not see a PlayStation controller or a virtual one of that type, so choose the Xbox type in the streaming host. Linux reads its normal gamepad devices. If controller support cannot start, the terminal says so and keys and mouse still work.

### Reading an attack

| You see | It means |
| --- | --- |
| Blade swinging through a pale arc | The arc’s outer edge is the exact reach. Everything inside is hit during the whole swing, except metal: that is cut only in a thin line along the aim, up to 12 cells per swing and one row high when you aim level. The blade stays visible while you recover, when it no longer hits |
| Stretched leg and a yellow box | The box is what the kick hits. White dashes mean you kicked off metal |
| Gun in hand | An attack shoots. The sword shows on the back only with `--plain` |
| Sword in hand | An attack swings |
| Cyan bolts | The gun's normal shot |
| Short pink bolts with yellow tips | The scatter shot |
| Ring | A bolt stopped in the terrain near here |
| White spark with rays and a number | A hit, on that character, for that many health points after armour |
| Red rim | Hurt within the last ten ticks, also by acid or plasma |
| Upper bar | Health, shown while it is not full. It blinks at 30 points or less |
| Lower cyan bar | Your battery, shown while it is not full. It blinks red when empty |
| Figure falling and lying still, or flying apart with `--plain` | Death. The character returns to its start after one second |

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

The header reports recording, save or failure. On quit, check the terminal. The viewer creates the input file and then a separate `.digest` file with the last tick and checksum. It never replaces either file. If one of the two already exists, the viewer says so and does not start. The same goes for a folder that is missing or cannot be written to. A write failure can leave a partial pair. Replay takes its scene and seed from the file and accepts only P, period, M, K, V, L and quit. At the end it freezes and compares the final checksum to the last line of the sidecar. Without that file it reports an unchecked end. A mismatch or failed save exits with status 1.

CI replays two recordings on both systems. The test `attack_recording_uses_every_attack_and_matches_its_digests` plays [attacks.rec](../game/tests/fixtures/attacks.rec). In 902 ticks it uses the sword, both shots, the kick and the swap, standing and crouched, with both outfits. It asks for a kick during a swing, turns flying dust with the blade, cuts and shoots through the wall, kicks off it, kills a dummy with sword and gun and kicks another. [Its log](../game/tests/fixtures/attacks.rec.digest) has a digest for every tick, so a failure names the first tick that differs. Watch it with

```sh
cargo run --release -p viewer --locked -- --replay game/tests/fixtures/attacks.rec
```

The other is [movement.rec](../game/tests/fixtures/movement.rec). The seed 42 route runs through dust into coolant, swims, flies over the partition, changes equipment, swims in acid, dies and respawns. Check ticks 0, 1, 60, 600 and 737. If a change alters either result, explain the first difference before regenerating the log. From the root in Bash or PowerShell 7.4+ use

```sh
cargo run --release --locked -p game --example game-replay -- game/tests/fixtures/movement.rec > game/tests/fixtures/movement.rec.digest
cargo run --release --locked -p game --example game-replay -- --all game/tests/fixtures/attacks.rec > game/tests/fixtures/attacks.rec.digest
```

## Measuring a run

```sh
cargo run --release -p viewer --locked -- --frames 720
cargo run --release -p viewer --locked -- --scene stress --frames 720
```

`--frames` disables the brush, takes a positive frame count and exits after reporting timings. Runs longer than 120 frames skip the first 120 samples. Shorter runs and the 120-frame smoke test report all samples. In a bounded stress run the viewer rebuilds the scene every 120 ticks with the same seed. A frame crossing that boundary replays the excess ticks on the fresh scene.

In a bounded arena run the viewer plays attacks.rec and repeats its input if the run is longer. CPU timing covers controls, ticks, any rebuild, sprites and RGBA conversion. It stops before texture upload. In the new look it covers sprites and the calls that draw the picture instead of RGBA conversion. The report then also has the drawing alone, player sight, its memory and marks, and the time the graphics card spent, read a few frames later. “Both” is the picture and the step of the still in the same frame. Frame intervals include upload, drawing and the wait for the next frame. All p95 values use nearest rank. After the arena run, the viewer separately times paired game steps from that recording and isolated world steps from the same seed, one pair per requested frame with the same warm-up count. It reports p95 of the differences floored at zero. This estimates game overhead and includes timing noise. Once gameplay modifies the grid, the baseline world may also diverge.

### Runner build timings, 2026-12-25

Same desktop and virtual display with an RTX 3070, seed 42, 1080×636 release window, new look. One run of a minute measured 3,480 frames after 120 warm-up frames. Other programs kept the processor 51–81% busy.

| Measure | Result | Target |
| --- | ---: | ---: |
| Ticks and drawing on the processor, p95 | 2.990 ms | — |
| Drawing on the processor, p95 | 1.913 ms | ≤ 3 ms |
| Graphics card, median (p95) | 1.527 (2.190) ms | p95 ≤ 8 ms |
| Frame interval, p95 | 16.911 ms | ≤ 18 ms |
| Frames over 25 ms | 3/3480 (0.086%) | ≤ 1% |
| Discarded ticks | 0 | 0 |

An earlier run beside heavier programs missed the interval target (p95 38.052 ms, 16% of frames over 25 ms, 44 ticks discarded). A physical 60 Hz display remains untested.

That build put every figure together and sent all of them to the graphics card in every frame. Now this happens only for a figure that looks different from the frame before. Sent whole, the picture of the figures also held up the drawing calls after it. Two runs each of 600 frames, on a processor that other programs kept about 60–80% busy:

| Drawing on the processor, p95 | Before | After |
| --- | ---: | ---: |
| Four figures | 1.824, 2.022 ms | 0.578, 0.712 ms |
| Eight figures | 2.116, 2.768 ms | 0.786, 0.868 ms |

The eight figures are the arena with four more dummies, from temporary code. In both cases 50 frames from a replay were the same pixel for pixel before and after, apart from the header.

### Dark level timings, 2026-12-26

RTX 3070, seed 42, picture of 1920×1080, player sight Round, 420 frames after 120 warm-up frames, two runs each. The scenes and qualities took turns on an invisible desktop, in a build whose only change was the size of the window. **The PC was not quiet:** the processor was 56–62% busy on average, with peaks of 94%, the viewer included. Both scenes play the input of attacks.rec, with shots and a torch. In the dark level that alarms the guards. The step was timed apart from the pictures.

| p95 in ms, first and second run | Target | Arena, Mid | Dark level, Mid |
| --- | ---: | ---: | ---: |
| `Game::step` with its world | ≤ 2.5 | 1.155, 1.173 | 0.634, 0.629 |
| `Sight::look` | ≤ 1.5 | 1.116, 1.113 | 0.783, 0.777 |
| Drawing on the processor | ≤ 3 | 0.650, 0.589 | 0.745, 0.518 |
| Graphics card, whole frame | ≤ 8 | 5.722, 5.361 | 5.207, 5.012 |
| Time between frames | ≤ 18 | 16.959, 16.947 | 17.005, 16.992 |
| Frames over 25 ms | ≤ 1% | 0, 0 | 0.24%, 0 |
| Lost ticks | 0 | 0, 0 | 0, 0 |

Mid, the default, met every target in these runs. The graphics card in the other qualities, p95:

| | Arena | Dark level |
| --- | ---: | ---: |
| Low | 4.790, 4.739 ms | 4.689, 3.622 ms |
| High | 7.564, **8.557** ms | 6.226, 6.746 ms |

High is over the target in one arena run. Everything else met its target in Low and High too.

The three recorded ways were also played in Mid, 960 frames each, the gallery three times. The slowest results were 1.107 ms for `Sight::look`, 5.038 ms for the graphics card and 17.992 ms between frames (all p95), with 0.63% of the frames over 25 ms. **One gallery run lost 4 ticks**, which misses that target. Two repeats lost none.

**With sight that favours the aim**, now the default, the dark level ran once for a minute in Mid: 3,480 frames, processor 47% busy on average with peaks of 100%. The p95 were 0.630 ms for the step, 1.011 ms for `Sight::look`, 0.616 ms for drawing, 4.632 ms for the graphics card and 16.893 ms between frames. 3 frames took over 25 ms (0.09%). **2 ticks were lost**, which misses that target.

### Player sight timings, 2026-12-26

RTX 3070, seed 42, Mid, picture of 1920×1080, 600 frames after 120 warm-up frames. Round and Off took turns, two runs each, on an invisible desktop. **The PC was not quiet:** other programs kept the processor 55–90% busy. The rooms are a small level with three guards. The worst case is the one of the light build below. Both come from temporary code.

| Graphics card, whole frame, median (p95) | Round | Off |
| --- | ---: | ---: |
| Arena | 4.41 (6.44), 4.29 (5.71) ms | 4.19 (5.59), 5.12 (6.47) ms |
| Rooms with guards | 3.87 (4.93), 4.20 (5.93) ms | 4.03 (4.99), 4.10 (5.68) ms |
| Worst case | 5.88 (7.54), 5.91 (7.85) ms | 5.57 (7.53), 5.43 (7.17) ms |

The arena and the rooms stay well below 8 ms, because the card skips places that are out of sight. **The worst case is at the limit.** Four runs an hour earlier, before the last fixes, gave 8.01–8.76 ms (p95) with Round and 7.26–7.46 ms with Off. The target covers the arena and the dark level, so this is accepted.

A step of the still took at most 0.59 ms (p95) in the arena and 1.23 ms in the worst case. `Sight::look` took at most 1.17 ms, where the target is 1.5 ms, though one of the earlier runs had 1.51 ms. Memory and marks took at most 0.55 ms, and all drawing 0.92 ms. With Round the frame interval was at most 17.45 ms, with at most 1 of 600 frames over 25 ms. High was not measured with player sight.

### Light build timings, 2026-12-26

RTX 3070, seed 42, picture of 1920×1080, 600 frames after 120 warm-up frames, two runs each. They ran on an invisible desktop to leave the owner's alone. Other programs kept the processor 65–76% busy, and the card changed its clock speed between runs. The worst case is the arena with nine more small lamps and eight figures that all have their torch on, from temporary code.

| Graphics card, median (p95) | First run | Second run |
| --- | ---: | ---: |
| Before bounces and sharp shadows | 2.630 (5.463) ms | 2.597 (5.325) ms |
| Low | 3.932 (6.184) ms | 3.672 (6.483) ms |
| **Mid** | 5.199 (6.583) ms | 5.258 (6.416) ms |
| High | 5.948 (7.139) ms | 6.444 (7.502) ms |
| Low, worst case | 5.217 (6.361) ms | 5.360 (6.537) ms |
| **Mid, worst case** | 5.634 (6.721) ms | 5.639 (6.627) ms |
| High, worst case | 8.940 (10.706) ms | 8.904 (10.691) ms |

Mid stays below 8 ms with 0.5 ms to spare for player sight. High does not in the worst case. Drawing on the processor took at most 1.038 ms (p95), and frame intervals at most 17.225 ms (p95).

In that build the whole still took 1.5–2.4 ms more (median, p95 1.5–3.2 ms) in a frame that drew it. Together with a picture in Mid that was about 6.3 ms, and close to 8 ms at p95. That is why it now takes nine steps.

### Attack build timings, 2026-12-22

Same desktop and virtual display, seed 42, 1080×636 release window. The bounded runs measured 600 frames after 120 warm-up frames. The two replays show attacks.rec to its end and measured 1,098. The PC was busy with other programs. Total CPU load was 48–78% in the two seconds before each run, averaged 54–72% during the runs and peaked at 92%. That includes the viewer.

| Run | Game overhead p95 (estimate) | CPU p95 | Interval p95 | Over 25 ms | Discarded ticks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Arena 1 | 0.070 ms | 0.549 ms | 16.945 ms | 0/600 | 0 |
| Arena 2 | 0.070 ms | 0.543 ms | 17.075 ms | 1/600 | 0 |
| Arena 3 | 0.043 ms | 0.523 ms | 17.029 ms | 0/600 | 0 |
| Full replay 1 | — | 0.472 ms | 16.896 ms | 0/1098 | 0 |
| Full replay 2 | — | 0.581 ms | 16.944 ms | 0/1098 | 0 |
| Stress 1 | — | 3.181 ms | 16.753 ms | 0/600 | 0 |
| Stress 2 | — | 3.336 ms | 16.802 ms | 1/600 | 0 |
| Stress 3 | — | 3.302 ms | 16.864 ms | 0/600 | 0 |

All eight runs met every [target](epic-3.md#performance-target). Earlier builds sometimes missed the interval targets on this display, so a single miss later would not be surprising. A physical 60 Hz display remains untested.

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

## Trial 2

Start the release build and play freely for ten minutes or so. R restarts the arena.

Things to try: cut through the thin wall and a ledge, kick the dust pile, slash acid at a dummy, kick a dummy into a pool, shoot the ledge above the white dummy, kick off a wall in the air and fire the scatter gun while flying.

### Trial questions

1. Do gun, blade and kick each have a clear use?
2. Which material trick was most fun, and which did nothing useful?
3. Is cutting metal too easy or too slow?
4. Are the attack keys comfortable, also when streaming? And the controller buttons?
5. Which poses and equipment need real art first?

Points left open while building the attacks:

6. **Scatter gun against pistol.** Close up, the scatter gun does 40 damage every 30 ticks (80 per second) and the pistol 20 every 12 (100 per second). The pistol also reaches 160 cells against 45. Is the scatter gun strong enough?
7. **Shots inside your own body.** A shot starts at the middle of your body. When you are deep in liquid, or a grain of dust falls through you, it stops right there. Does that feel broken?
8. **Blade through metal.** The blade hits a target behind a thin wall. Fair or not?
9. **Kick distance.** On flat ground a kicked character slides about 84 cells, a quarter of the arena. Too far?
10. **Dropped presses.** Blade and kick presses during a swing or kick do nothing. Should the last one be remembered?
11. **Shooting during a swing** is allowed. Keep it?
12. **Attack direction.** Is it now clear where the blade and the kick will go? The kick only goes left or right. Would a kick down or up be useful?

Left over from Trial 1:

13. Should jump and jet share a key?
14. Do very short taps left or right feel off?
15. The hurt flash is now only a red rim, so the figure stays visible. Is it clear enough?
16. Does hovering by tapping the jet in the Lift rig last too long?
17. Is the arena big enough?

### Owner verdict and final numbers

Recorded on 2026-12-23. The owner played the build with turning to the aim, the aim mark and the controller, and said: “controller works, I think the sword ought to be replacing the gun, so the character could not shoot and use the sword at the same time. Also we could try add some more ellaborate melee combos, maybe utilize the aim with it, and parrying and dodging”. Asked about turning to face the aim and choosing the blade and kick direction, they answered: “aiming worked fine”.

- **Confirmed:** the controller works.
- **Wanted:** one weapon in hand. The sword replaces the gun, so shooting and slashing cannot happen together. This answers question 11: do not keep it.
- **To try:** melee combos that may use the aim, parrying and dodging.
- **Not commented on, so not approved either:** balance, a downward kick and the other questions above.

No number changed. The values in [the contract](epic-3.md#attacks) stay as starting values.

**Next step** — The sword, combos, parry and dodge are follow-up work and not part of this build. They are being explored separately.

Since then, [E4.5](https://github.com/mule/neuronoita-poc/issues/52) put one weapon in hand, which settles question 11. Presses are remembered (question 10) and shots start at the shoulder (question 7). No person has tried these yet.

## Trial 3

The first build of Epic 4 to play: the city, soft light, the baked runner, crouching, one weapon in hand, swapping, the torch, the scatter shot as the second button, and the new controller buttons. Start the release build and play for ten minutes or so. R restarts the arena.

Things to try: stand in front of the big sign, crouch under a ledge and shoot from there, stay low with X or the left stick, swap in the middle of a fight, fire the scatter shot close up, fly with the jet, kick a dummy, and use the low cut and the low kick.

### Trial questions

1. Does the city look right, and do you always find yourself in it?
2. Does crouching feel as good here as in the darkness test?
3. Are the buttons right, above all dodge on LB instead of kick? LB does nothing yet.
4. Does swapping feel quick enough? Do you miss the scatter gun as its own weapon?

Two assumptions in [the contract](epic-4.md) are also settled here:

5. **Attack height.** Swings and shots start at the shoulder, so they sit lower when you crouch. Does that feel right?
6. **Scatter gun.** It is the gun's second shot instead of a weapon of its own.

### Owner verdict

Open. The owner has not played it yet.

## Trial 4

The dark level, and the last build of Epic 4. Start it with `--scene hall` and play for fifteen minutes or so. R starts again. The arena is still there without that option.

Things to try: each of the three ways, burying the lamp, a hole in the panel to peek through, crouching with the torch in the dark, a shot at a guard's chest and one at its back, a fight, and the three settings of player sight (K).

### Trial questions

1. With the long guard sight you chose, does sneaking still work and feel fair? Were you ever seen without knowing why?
2. Is "Clear" the right contrast, also over the stream? Did anything look dark but was not?
3. Was burying the lamp fun? Did you use crouch and torch?
4. Would you rather sneak or fight? Why?
5. Do hidden guards make the level better or only harder? Did you peek before you moved?
6. Were you ever shot without a fair chance? Is 0.3 seconds of warning enough, and did you understand the orange and blue outlines?
7. Did you always know where you could go? Did a black patch or an old memory mislead you? Did the brightness of the filled gaps behind crates bother you?
8. Sight all around, favouring the aim, or off: which would you keep?

### Owner verdict

The owner played the build on 2026-12-26. Player sight started all around then.

- **Confirmed:** sneaking works (question 1).
- **Chosen:** sight that favours the aim (question 8). It is now the default.
- **Wanted later:** better reactions of the guards. That is not part of this build.
- **Not needed:** a way out without a kill.
- **Not commented on, so not approved either:** the other questions above.
