# Epic 4 · Sneak through a neon city of light and shadow

[Epic 4 on GitHub](https://github.com/mule/neuronoita-poc/issues/47) has the scope, task order, decisions and trials. The Contract below is copied from it. The owner decides changes to it, and both copies change together. [Shared code from E4.1](#shared-code-from-e41) says how the first task turned it into code.

## Contract

E4.1 saves this section as `docs/epic-4.md`. Epic 3's contract stays valid where this one is silent. **Start** marks a first number for tuning.

### Rules that do not change

- `sim` has no dependencies and is not edited. `game` depends only on `sim`.
- `game` uses whole numbers only. It has no clock, files, window or unsafe code, and allocates nothing during a tick.
- The same seed and input give the same digest on Windows and Linux.
- The seed 42 chamber still gives `e21a9531ecc60cbd` at tick 600.
- **Guard sight is a rule.** It is worked out in `game` and never reads anything from the graphics card.
- **Player sight is not a rule.** It is worked out in `game/src/sight.rs` from a finished tick, in whole numbers. `Game` neither holds nor reads it, so no setting of it changes a digest.
- Picture settings, such as contrast, quality, view cones and player sight, never reach `Game`.
- **No raw Meshy file in the public repository**, in any commit of any branch.

### One lamp list

`game` owns the list. The viewer reads it and keeps no copy.

```rust
pub struct Lamp {              // fixed, part of the scene
    pub id: u8,                // lamps with the same id break together
    pub area: [i16; 4],        // half cells, the art's pixels
    pub colour: [u8; 3],
    pub power: u32,
    pub caged: bool,           // bolts pass it, only dust puts it out
}
pub struct Light {             // torch, gun flash, jet, blade: rebuilt each tick
    pub at: (i32, i32),
    pub power: u32,
    pub colour: [u8; 3],
    pub cone: Option<(i32, i32)>,
}
impl Game {
    pub fn lamps(&self) -> &[Lamp];
    pub fn lamp_broken(&self, id: u8) -> bool;
    pub fn lights(&self) -> &[Light];
    pub fn light_at(&self, x: i32, y: i32) -> u32;  // the rules' light
    pub fn visibility(&self, character: usize) -> u8;
}
```

- **The grid:** 160×90 tiles of 2×2 cells. Light falls as one over distance. Metal and dust block it: a metal wall one cell thick lets 4% through, a floor of three cells less than a thousandth (E4.9).
- **Light bar:** the light on a body, averaged, as 0 to 255. Below 50 is "hidden", above 130 is "lit".
- **Turns:** at most one fixed lamp is worked out per tick. Whose turn it is belongs to the state and the digest.
- **Not in the rules:** bounced light and figure shadows. A shadow shaped by an animation would make hiding depend on a leg moving.
- **Rooms lit by bounce:** if a room looks lit but the rules call it dark, it gets a small fixed amount of light in the rules. The arena has one such place, below the right half of the red ledge above the NEURO sign (E4.9). A light over the whole arena was tried and dropped: it lifted dark corners with a weak lamp nearby above "hidden".
- **Picture-only lights:** city windows, rain glints and glowing eyes stay in the viewer, and must be too weak to make a hidden place look lit.
- **Swinging lamps** hang still in Epic 4. In the light test only the picture swung them. A lamp that swings must swing in the rules, which would re-cast its light every tick.

**Agreement check.** The viewer compares the finished picture with the rules' grid, tile by tile. No tile may be "lit" in one and "hidden" in the other. The darkness test met this, with 3–9% of open tiles one band off, but it had **no bounced light**. This is the main unknown when the two are joined. The check runs with player sight off, because that darkens whatever is not in view.

**Exception at the edge of a torch beam (E4.9).** A tile that the side of a torch beam crosses, or that lies right beside such a tile, may be lit in one and hidden in the other if an open tile directly beside it has the picture's band in the rules, and if no more than three such tiles touch. Everywhere else, and always without a torch, the check stays strict.

### A door that lamps open

The dark level (E4.11) ends at a door with an eye. The numbers are those of the darkness test.

```rust
pub struct Door {              // part of the scene, at most one
    pub area: [i16; 4],        // half cells, like a lamp's
    pub eye: (i32, i32),       // half cells
    pub needs: u32,            // light on the scale of light_at
}
pub struct DoorState { pub charge: u8, pub open: u8 }  // both in the digest
impl Game {
    pub fn door(&self) -> Option<(Door, DoorState)>;
}
```

- The door opens after 60 ticks (1 s) in which its eye gets enough light. In the dark level that is 1,900. With less light it loses the ticks again, one by one.
- **Only lamps and room light count.** Torches, gun flashes, jets and blades do nothing. The viewer says so on the screen when the player lights the eye with a torch.
- It opens from below, one row of cells per tick, and never closes again. Until then it is ordinary metal, so it blocks light and sight and can be cut.
- It is the last step of a tick. A game without a door keeps its digest.
- Reaching the way out is not a rule. The viewer says "You got out" and the game goes on.

### Input and recording

`held` stays 16 bits.

| Bit | Epic 3 | Now |
| ---: | --- | --- |
| 0–3 | Left, right, jump, down | Same. Down also crouches |
| 4 | Fire | **Attack** with what is in hand |
| 5 | Blade | **Second:** parry with the sword, scatter shot with the gun |
| 6 | Kick | Same |
| 7 | Next gun | **Swap** sword and gun |
| 8 | Next outfit | Same, for testing |
| 9 | – | **Torch** (E4.1) |
| 10 | – | **Dodge** (E5.1) |
| 11–13 | – | Next armour, next gun, next blade, for testing (E5.1) |

- The recording format becomes version 2 in E4.1 and version 3 in E5.1. Older files are refused with a clear message.
- "Stay low" lives in the viewer. It holds Down, so it needs no bit.
- Both recordings in the repository were replayed. `movement.rec` holds Down for 27 ticks, never on land, and `attacks.rec` never does. Crouching alone therefore does not change their input's meaning.
- New state goes into the digest, so all digests with characters change. Each pull request explains its first difference with a small before and after example.

### Crouching

- The body is 6×7 cells, the feet stay on the same row, and it moves at 40% of running speed.
- It stands up when there is room. Only metal holds it down, not dust.
- A jump stands up first. With no room, neither jump nor jet works.
- You cannot start a crouch in the air. In liquid, Down sinks as before.
- Guards crouch only to look into a low gap and behind low cover between shots.

### Guards

The sight distances are the "long" setting of the second darkness test, **chosen by the owner**. So is crouching as it was in that test. The other values also come from that test and are **start** numbers.

| Value | Setting |
| --- | --- |
| Sure to notice you | 34 cells in full dark, rising evenly to 240 in full light |
| May grow suspicious | Twice that distance, at least 80 and at most 240 cells |
| View | About 26° up and down from level, and 5 cells on every side |
| Crouched body | Both distances shrink to 65%, before the cap of 240 on the suspicious distance. In full dark that is 22 and 52 cells. In full light the suspicious distance stays 240 |
| Torch | A curious or alert guard lights its torch |
| Death | A dead guard stays dead until the scene restarts. The player and the practice dummies respawn |
| Light behind you | Counts 60% |
| Suspicion | 0 to 1,000. Comes to look at 350, certain at 1,000. Middle zone and noises stop at 600 |
| Noises heard | Shot 55 cells, jet 40, landing 30, running 24, soft landing 12. Crouched steps none |
| Bolts | 20 damage, one every 45 ticks while it sees you |
| Aiming before a shot | 18 ticks (0.3 s) of sure sight without a break. Losing you starts it again |

- Metal and dust block sight. Standing still in the dark or dim gives nothing away in the middle zone.
- **Chest plate:** bolts from the front do nothing. From behind they do full damage.
- **Blade:** one cut kills a calm guard, or a curious one from behind. From the front, a curious or alert guard loses 20. An alert one loses 35 from behind.
- A guard who is alert aims at whatever part of you shows over cover.
- The player's death makes the guards forget.
- **What a guard tells the viewer.** Player sight needs it:

```rust
pub struct Guard {             // two more fields, both in the digest
    pub watching: bool,        // a clear line to some part of the player, within
                               // its view and range, so it could notice them now
    pub aiming: u8,            // ticks of sure sight without a break
}
pub enum NoiseKind { Walk, Run, Voice(Mood) }
pub struct Noise { pub character: u8, pub at: (i32, i32), pub kind: NoiseKind }
impl Game {
    pub fn noises(&self) -> &[Noise];  // rebuilt each tick, from guards only
}
```

- `at` is the guard's feet in cells. A step comes every 24 ticks walking and every 13 running, start. Standing and crouching guards make none. A voice comes when the mood rises to curious or alert.

### Player sight

The player sees what the character could see. The owner played four versions and chose **B, "remembered"**: places you have seen stay as a dim, frozen picture, places you have never seen are dark, and guards show only while you can see them.

```rust
// game/src/sight.rs. The viewer owns one Sight. Game does not contain it.
pub enum Mode { Off, Round, Aimed }     // Aimed is the default
pub enum Know { Hidden, Seen, Felt }    // Felt: not seen, but it could notice you
pub struct Mark {                       // one for each character
    pub know: Know,
    pub last: Option<Character>,        // as last seen
    pub age: u16,                       // ticks since then
    pub detail: u8,                     // 255 lit or near, 0 only an outline
}
pub struct Sound { pub at: (i32, i32), pub reach: i32, pub voice: Option<Mood> }
impl Sight {
    pub fn new(mode: Mode) -> Self;
    pub fn set(&mut self, mode: Mode);   // the viewer's setting
    pub fn look(&mut self, game: &Game); // once after each tick, allocates nothing
    pub fn round(&self) -> &[u8];        // clear view for each cell, 0 to 255
    pub fn view(&self) -> &[u8];         // the same, or favouring the aim
    pub fn marks(&self) -> &[Mark];
    pub fn sounds(&self) -> &[Sound];
    pub fn digest(&self) -> u64;         // for tests only, not in the game's digest
}
```

All numbers are **start** values from the test.

| Value | Setting |
| --- | --- |
| Shape | Favouring the aim, **chosen by the owner** in Trial 4: full to about 63° on each side, gone at 84°, and always full within 28 cells. All around is an option |
| Past corners | You also look from 6 cells to the side you aim at and from 4 cells higher, unless a wall is in the way |
| Metal | Blocks. A hole opens the view at once |
| Dust | Each grain lets about 55% through, so one grain dims and a heap blocks. Averaged over about 16 ticks |
| A guard shows | From 80 of 255 on its body, until below 40, and 10 ticks longer |
| Last seen | Fades over 480 ticks. Gone after 20 ticks of seeing the place empty |
| Heard | Walking 60 cells, running 85, voice 110. Walls do not stop it |
| Views in the picture | Open in about 4 ticks and close in about 20 |

- **Fairness:** a guard whose `watching` is true is always shown. If you cannot see it, it is `Felt`.
- **Hints:** an orange outline with its view cone for `Felt`. A fading blue outline where you last saw a guard. Small rings for steps. "?" or "!" for the voice of a hidden guard. The arrow at the screen edge from the test is not needed while the whole level fits the screen.
- **Sight and light are separate.** A lit guard far away is clear, an unlit one is only an outline. The torch does not extend your sight. Light from a room you cannot see into still falls through gaps.
- **Only in the viewer:** the memory, soft edges and fading. The memory is the scene drawn small, without characters, sparks and smoke.
- **Aim help**, if there is any, turns only towards guards that are not `Hidden`. Otherwise the stick gives them away.
- Guards never react to what you see.
- **Off** shows everything, as without this feature. `--plain`, the chamber and the stress scene are always off.

### Characters and gear

- `Loadout` keeps its four slots: `ranged`, `melee`, `outfit` and `armour`. The player and every NPC use the same type and tables.
- `Character` gains `hand`, sword or gun.
- A picture for an item is found by its ID. `game` never knows about pictures.
- **Drawing order:** far arm, body or outfit, jetpack, near arm, weapon. Armour gets its place in E5.4, when the first plates are baked.

**What exists and what does not.** The tests swap only colours, box-shaped weapons and the jetpack layer. The guards are the same runner in other colours. A second outfit shape, armour plates and a second body have never been baked. E5.4 therefore starts with one trial piece of each.

### Controls

Checked against the current viewer, the light test, the darkness test and the sword test's form A.

| Action | Keyboard and mouse | Controller | Change from today's game |
| --- | --- | --- | --- |
| Run | A, D | Left stick, D-pad left and right | None |
| Jump, hold for jet | W, Space | A, LT | None |
| **Crouch**, sink in liquid | Hold S | Left stick down, D-pad down | New on land |
| **Stay low** | X | Press left stick | New |
| Aim | Mouse | Right stick | None |
| Attack with what is in hand | Left button | RT, X | X was blade |
| **Second:** parry or scatter shot | Right button, E | RB | Was blade |
| **Swap** sword and gun | Q, wheel | Y | Was next gun |
| Kick | F | B | **LB no longer kicks** |
| **Dodge** (Epic 5) | Ctrl | LB | New |
| **Torch** | C | D-pad up | D-pad up was next outfit |
| Pause, restart | P, R | Start, Back | None |
| Step, next seed, quit | `.`, N, Esc | – | None |
| Painting on or off | B | – | None |
| Paint material and size | 0–6, wheel, left button | – | Only while painting |
| Contrast, help (picture only) | M, H | – | New |
| Player sight: all around, favouring the aim, off (picture only, E4.12) | K | – | New |
| View cones, light the rules see (test) | V, L | – | New |
| Next outfit (test) | T | – | Keyboard only |
| Next armour, gun, blade (test, Epic 5) | Y, G, U | – | New |

The right stick press is free.

**Clashes and how they are settled**

| Input | Meanings in the tests | Choice |
| --- | --- | --- |
| Y | Next gun (game), torch (darkness), swap (sword), shadows (light) | Swap |
| D-pad up | Next outfit (game), torch, button form (sword), next scene (light) | Torch |
| D-pad down | Sink (game), guard sight (darkness), next fight (sword) | Crouch and sink |
| LB | Kick (game), dodge (sword), contrast (light) | Dodge. B still kicks |
| RB | Blade (game, darkness), parry (sword), flashlight (light) | Second |
| X button | Blade (game, darkness, light), attack (sword) | Attack |
| Left stick press | Stay low (darkness), dummy's task (sword) | Stay low |
| Ctrl | Stay low (darkness), dodge (sword) | Dodge |
| C | Torch (darkness), dodge (sword) | Torch |
| Wheel | Brush size (game), swap (sword) | Brush size only while painting |
| N | Next seed (game), guard sight (darkness), next fight (sword) | Next seed |
| B key | Painting (game), lighter dark (darkness), next scene (light) | Painting |

**Three rules for the sticks and the down key**

- With the right stick at rest, a steep left stick **up** picks the upward strikes.
- Left stick **down** crouches and never aims at the floor.
- Down plus attack picks the low strike, also in the air, unless the aim is steeply up. It is one rule in `game`, for keyboard and controller.

While painting is on, the mouse and the controller do not attack, as today. X, Y, G, U, M, H, K, V, L, C and Ctrl are unused in the current viewer. The new letter keys sit in the same place on Finnish and US keyboards.

### Asset path

| Place | Content | Size |
| --- | --- | ---: |
| `assets/sprites/` | Baked PNG and text files the viewer builds in | About 2.5 MB for the full runner, crouch and sword sets |
| `assets/palettes.txt` | Colour sets for each outfit | 2 KB |
| `assets/gear.txt` | Which model part, boxes and colours make each item | Small |
| `assets/models.lock` | Name, SHA-256 and licence note of every source file | Small |
| `tools/bake/` | The Node scripts, joined into one | About 110 KB today |
| **Private repository `mule/neuronoita-assets`** | Raw Meshy models and clips, unchanged, with a list of Meshy task, action number and use | 257 MB of files, 13 MB in Git |

- **Sources today:** eight runner files and 43 clips, outside Git on the owner's PC. The coordinator gives the folders. Five are the same file twice, so 46 are different.
- **No stripping and no Git LFS.** The files repeat the same mesh and picture, and Git packs them to 13 MB. This was tried. Unchanged originals also keep Meshy's markers.
- **Rebuild:** `node tools/bake/bake.mjs <models folder>`. It needs only Node, no packages, and no path of anyone's PC as a default. The runner's basic pixel set took 13 s on four threads.
- **Guard against mistakes:** `.gitignore` and CI refuse GLB, glTF, FBX, OBJ, USDZ and Blender files, by ending and by their first bytes.
- **Check in CI, without models:** every sprite inside its picture, no missing frames, anchors or gear, known colours, and script and source checksums equal to those recorded at the last bake. CI also draws a contact sheet of combinations.
- **One light style:** the light test uses `flat.png`, which has no light painted in. Only the bake script on `mule/bounced-light-test` can make it. The crouch, old sword and new Meshy sets still have painted light and must be baked again flat.
- **Not carried over:** the smooth sets (3.1 MB) and the old hand-posed sword set (0.8 MB).
- **Growth:** a second outfit shape was estimated at 390 KB for the runner's basic moves. The new sword set alone is 1.7 MB, so expect several times that. An armour layer needs about 290 sprites for the basic moves.
- The viewer builds the sprites into the program, so it still runs as one file.

#### Clips that exist

Do not buy these again.

| For | Source | Used from |
| --- | --- | --- |
| Crouch down, low walk, rise | Crouch Walk Forward (524), and poses between | Epic 4 |
| Low slash and low kick | Hand poses on `mule/darkness-test` | Epic 4 |
| Stance with the sword | Combat Stance (89) | Epic 4 |
| Hits | Shot and Blown Back (182), Hit to Waist (171), Face Punch (174) | Epic 4 |
| Falling dead | Dying Backwards (189), 182 and Knock Down (187) | Epic 4 |
| Cut and kick | Slash (219), Spartan Kick (206) | Epic 4 |
| Getting up | Stand Up 1 (344) | Epic 5, with knockdowns |
| All 22 strikes, parry, block, roll | The table in `duel/bake/clips.mjs` on `mule/melee-test` | Epic 5 |

#### Licence notes

Read on 24 December 2026 in [Meshy's terms](https://www.meshy.ai/terms-of-use), last updated 4 December 2026. This is a reading, not legal advice.

- **Paid plan:** customers own their output, "to the extent possible under applicable law". **Free plan:** Meshy owns it and licenses it as CC BY 4.0, with credit.
- Record for each model that it was made on a paid plan, and set it to Private in Meshy.
- **Library animations and rigs** are "Service Assets". They may be distributed only "to the extent incorporated into and necessary for" using your output. The terms do not mention public source repositories.
- **So:** baked sprites in the repository look fine. Raw rigged and animated files in a public repository are unclear, so they stay private.
- Do not strip the AI markers from Meshy's own files.
- This repository is public and has no licence file, so others have no stated right to reuse the art or the code.

**Decided:** the source models live in the private repository. `models.lock` ties the two together. Anyone can build and play without the models. Only re-baking needs them.

### Carry over or rewrite

These are local branches on the owner's PC, not on GitHub. Without them, ask the coordinator.

| Source | Decision |
| --- | --- |
| Light test: `gfx`, `shaders`, `shadow`, `bounce`, `fx` | **Carry over** as the base renderer. It is the newest version. Remove the methods that lost |
| Darkness test: renderer copy | **Drop.** It is an older fork. Keep `hud` ideas: light bar, cones, suspicion marks |
| `main.rs` of each test | **Drop.** Wire the parts into the existing viewer, clock, recording and focus handling |
| `runner.rs` | **Carry over** the version on `mule/melee-test`, which has stance, crouch and new moves. Add aiming while low from `mule/darkness-test` |
| `rig.rs`, the old drawn figure | **Drop** |
| `step_low` in `look/game` | **Port by hand** into `game/src/body.rs`. The scratch copy is older than the merged body code and lacks turning to the aim |
| `dark/rules/light.rs` | **Carry over.** Replace the fixed lamp table with the scene's list |
| `dark/rules/guard.rs` | **Carry over** without the round 1 settings |
| `dark/rules/lib.rs` | **Rewrite.** Its attacks, bolts and three-person cast duplicate the real `game` |
| Test digests | **Rewrite.** They leave out state. The game's digest lists every field |
| `duel/rules/moves.rs` | **Carry over** the second move set. Drop the first and form B |
| `duel/rules/chain.rs`, `foe.rs` | **Carry over**, adjusted to any number of characters |
| `duel/rules/fight.rs` | **Rewrite around** `melee.rs`, `ranged.rs` and `health.rs` |
| `sight/rules/sight.rs` | **Carry over.** Read the guards' noises instead of working them out again |
| Player sight test: memory, soft edges and hints | **Port by hand** to the new renderer. The test sits on the darkness test's older copy |
| Scripted players | **Carry over** as tests and balance tools |
| Bake scripts | **Join.** `look/bake/bake.mjs`, `dark/bake/crouch.mjs`, and `figure.mjs` with `clips.mjs` in `duel/bake` repeat the same mesh and pixel code |

**Already known traps**

- The light shaders handle **three figures**. The arena has four characters, and `game` allows eight. E4.2 raises it to eight.
- They use all 12 textures macroquad allows in one shader.
- They expect 320×180 cells. The chamber (180×100) and stress scene (512×288) keep the plain drawing.
- Metal art is painted once at start. Painting and cutting must still look right.
- The rule "only `main.rs` uses macroquad" cannot hold. It becomes: only `main.rs` and `viewer/src/gpu/`.
- The full look has run only on Windows.

### Performance budget

Ryzen 5 3600 and RTX 3070, 1920×1080. A 60 fps frame has 16.7 ms. All values in ms, median with the 95th percentile in brackets, measured on a busy PC.

| Part | Measured | Source |
| --- | --- | --- |
| Rules with guards and light | 0.52 (0.88) | Darkness, round 2 |
| of it the light grid | 0.17 (0.52) | Darkness, round 1, dark way |
| Light grid if every lamp ran every tick | 1.44 (2.22) | Same |
| Rules with the sword fight | 0.6 (2.5) | Sword, round 2 |
| Drawing on the processor | 0.6 (2.7) | Sword, round 2 |
| Graphics card, neon rooms, bounce and shadows | 3.98 (7.59) / 3.75 (5.90) | Light, round 2, two runs |
| Graphics card, shadow hall | 4.45 (6.25) / 5.89 (6.88) | Same |
| Player sight, added on the processor | 0.6, median only | Player sight test |
| Player sight, added on the graphics card | 0.5, median only | Same, without bounced light |

Adding the slowest 95th percentiles gives about 12.8 ms. Player sight adds about 1.1 ms by its medians, so about 13.9 ms. It should fit, but **nobody has measured the parts together**.

| Target, arena and dark level | Value |
| --- | --- |
| `Game::step` with the world step, p95 | ≤ 2.5 ms |
| `Sight::look`, p95, start | ≤ 1.5 ms |
| Drawing on the processor, p95 | ≤ 3 ms |
| Graphics card, whole frame, p95 | ≤ 8 ms |
| Time between frames p95, frames over 25 ms, lost ticks | ≤ 18 ms, ≤ 1%, 0 |

- Epic 3 allowed `game` 0.5 ms without the world step. The light grid alone reaches that, so this target replaces it. The stress scene keeps its Epic 3 target.
- Timing never fails CI.

**Weak points**

- Late frames came and went with the PC's load: 156 of 900 in the last sword run, none or one in the last light runs. A quiet PC is needed for a verdict.
- **The graphics card itself varies:** the same sword test took 1.8 ms one day and 5.0 ms the next. Compare builds only in turns.
- Only one graphics card was tried. Low and High quality stay as options.
- **The graphics card target is tight.** The slowest light run plus player sight comes to about 8.1 ms, against 8.
- Light through a small hole is about 44% off in strength.
- Only eight sharp lamps at a time. The viewer picks the strongest near the action.
- The white jacket is hard to see in front of the big sign.
- The three latest reports had no test with a real controller, a stream or full screen. The dark may suffer from stream compression.

## Shared code from E4.1

These details are not in the Contract. E4.1 settled them so that later tasks can work side by side.

### Where things live

| File | Holds | Filled in by |
| --- | --- | --- |
| `game/src/state.rs` | `Hand`, `Input::TORCH`, `LOW`, `Movement::low`, and `hand`, `swap_ticks` and `torch` on `Character` | – |
| `game/src/light.rs` | `Lamp`, `Light`, `RoomLight`, the light state with its digest, and the `Game` functions that read it | E4.8 |
| `game/src/guard.rs` | `Guard`, `Mood`, the guard step and digest | E4.10 |
| `game/src/scene.rs` | `Description`, what a game starts from, the dark level (`hall`) and its `Door` | E4.8 lamps, E4.9 room light, E4.11 dark level |
| `game/src/sight.rs` | Not there yet. Will hold `Sight`, what the player can see | E4.12 |
| `viewer/src/atlas.rs` | Nothing yet | E4.3 |
| `viewer/src/runner.rs` | Nothing yet | E4.7 |
| `viewer/src/hud.rs` | Nothing yet | E4.12, then E4.11 |
| `tools/bake/check.mjs` | Nothing yet. CI runs it | E4.3 |
| `tools/raw-files.mjs` | The check that refuses raw 3D files | – |

### Building a game

```rust
pub struct Description {
    pub world: World,
    pub characters: Vec<Character>, // the player first, at most 8
    pub guards: Vec<Guard>,         // each names the character it controls
    pub lamps: Vec<Lamp>,
    pub rooms: Vec<RoomLight>,      // the small fixed light for rooms lit by bounce
    pub door: Option<Door>,         // opened by lamps
}
pub struct RoomLight { pub area: [i16; 4], pub light: u32 }
impl Game {
    pub fn from_scene(scene: scene::Description) -> Self;
    pub fn guards(&self) -> &[Guard];
}
```

- `Game::arena`, `Game::hall` and `Game::without_player` use `from_scene` too. The arena's lamps are listed in `game/src/arena.rs`.
- `from_scene` panics if there are more than 8 characters, or if a guard's character is missing, shared or the player.

### One tick

1. Read the player's input. The guard step then sets the input of everyone else. Dummies get none.
2. Change equipment and switch the torch, on new presses.
3. Move each character.
4. Apply melee, guns and exhaust, then move flying cells. `ranged::step` returns who fired, one bit for each character.
5. Run `World::step` once.
6. Apply contact damage, deaths and respawns. A dead guard stays dead until the scene starts again.
7. Work out the light. Whoever fired gets a gun flash. The guards read the light in the next tick.
8. Charge or open the door.

Without characters, only step 5 runs.

### Units and state

- `Light::at` and both numbers of `Game::light_at` are half cells, like `Lamp::area`. An area is left, top, right and bottom, with the last two outside.
- `Light::cone` is a direction with length 1024.
- `Lamp::power` and `Light::power` are the light at a distance of one half cell, on the scale of `light_at`. `light::power` works it out from a sign's lit pixels.
- `light_at` and `visibility` show the light of the last finished tick. Both are 0 in a game without characters.
- `Game::break_lamp` puts out all lamps with an id, unless one of them is caged. It shows after the next light step.
- A gun flash comes only from the bits of `ranged::step`, never from the cooldown or the bolts. Every kind of shot must set its bit, on the tick it is fired.
- `Character::height()` is this body's height. `HEIGHT` is only the standing height.
- `swap_ticks` counts down after a swap. No attack starts before it is 0.
- `early` is the bit of one press that came too early, and `early_ticks` counts down from 10 until it is forgotten. It acts as soon as it can, with the weapon that is in hand by then. A newer press replaces it, any attack or swap that starts clears it, and so does death. A waiting swap comes in the tick that ends the swing, before any attack. Second with the sword in hand and a swap during a swap are not kept.
- `Character::shoulder` is where shots and slashes start. `Character::aim` leads from there to the aimed cell. `Input::aim` still counts from the centre.
- `Gun::second` names the row of the shot on the second button. Both shots share `gun_cooldown`.
- Bit 9 switches `Character::torch`. A dead character gives no light, whatever is switched on.
- A new or respawned character stands, holds the gun and has the torch off.

### Digest

`Game::digest` adds `hand`, `swap_ticks`, `early`, `early_ticks` and `torch` after the loadout, and `low` after the landing speed. After the flying cells come the lamps with their broken flags, room light, moving lights, the lamp's turn, the gun flashes, the light grid, the guards and, only if there is one, the door. Each of these lists starts with its length, except the grid, which is folded into a few numbers. `light.rs`, `guard.rs` and `scene.rs` list their own fields, so a new field there needs no change in `digest.rs`.

### Raw 3D files

`node tools/raw-files.mjs` checks every file of every commit behind `HEAD`, and staged files. A file that a later commit deletes is still public, so it is refused too. Archives such as zip are refused because they could hold a model. Run it before pushing art. CI runs it on every pull request.
