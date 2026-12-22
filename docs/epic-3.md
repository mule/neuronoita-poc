# Epic 3 · Play a cyberpunk character in the falling-sand world

Numbers marked **start** are first guesses for tuning. Changing one needs an owner comment or a failing test, not a new design.

## Structure

- New crate `game`, depending only on `sim`. `viewer` depends on both. A separate crate keeps player code out of the material simulation, so it cannot break the Epic 1 replays.
- `game` uses the existing `World::get` and `World::set`. It has no window, clock, file access, floating point or unsafe code, and allocates nothing during a tick.
- In `viewer`, only `src/main.rs` may use macroquad.

```rust
pub struct Input { pub held: u16, pub aim: (i16, i16) } // aim in cells from the body centre
impl Game {
    pub fn arena(seed: u64) -> Self;
    pub fn without_player(world: World) -> Self;
    pub fn step(&mut self, input: Input);
    pub fn world(&self) -> &World;
    pub fn world_mut(&mut self) -> &mut World;   // painting, between ticks
    pub fn characters(&self) -> &[Character];    // the player is number 0 when present
    pub fn digest(&self) -> u64;
}
```

`held` has one bit each for left, right, jump, down, fire, blade, kick, next gun and next outfit. The game finds new presses by comparing with the previous tick.

## One tick

1. Read input. Dummies always get empty input. A future NPC would supply its own `Input` here.
2. Move each character.
3. Apply attacks, bolts, exhaust and splashes.
4. Move flying cells.
5. Run `World::step` once.
6. Apply contact damage, deaths and respawns.

Without characters, only step 5 runs.

## Digest and replay

- `sim::digest` does not change and does not know about characters.
- `Game::digest` starts from `sim::digest` and adds characters, bolts and flying cells in a fixed, documented order with the same FNV-1a method. With no characters it returns the `sim` digest unchanged.
- Any scatter uses a documented integer hash of seed, tick and position.
- A recording is a small text file with version, scene, seed and one line per run of identical inputs. It holds input, not world state.
- Painting is not recorded. The first paint stroke ends the recording, and the viewer says so.

## Characters and equipment

- `Character` holds position, speed, facing, health, energy, current action, spawn point and `Loadout`. The player and dummies use the same type.
- `Loadout` has four small IDs: `ranged`, `melee`, `outfit`, `armour`.
- Each ID selects a row in a plain table in `game/src/items.rs`. Movement and attack code reads the row and never checks for a specific item. Loading the tables from files belongs to the asset epic.
- The viewer draws body, outfit, armour and weapon as separate layers chosen by the same IDs.

| Slot | Items, **start** |
| --- | --- |
| Ranged | **Pulse pistol:** 20 damage, a shot every 12 ticks, range 160. **Scatter gun:** 5 pellets of 8 damage evenly spaced in a fixed 24° fan (±12° from aim, **start**), a shot every 30 ticks, range 45, recoil 0.75 cells per tick. |
| Melee | **Arc blade:** values under Attacks |
| Outfit | **Runner:** values under Movement. **Lift rig:** jet thrust 0.156, battery 140 ticks, run speed 0.94. |
| Armour | **None. Plate:** half damage, 85% run speed. One dummy wears it. |

The two outfits also let the owner compare two jetpack settings in one session.

## Movement and collision

Positions are whole numbers in 1/256 cell. A character moves one cell at a time, so it cannot pass through thin walls.

| Value, **start** | Setting |
| --- | --- |
| Body | 6 cells wide, 12 high |
| Run speed | 1.25 cells per tick (75 per second) |
| Acceleration | 0.094 on ground, 0.055 in air |
| Gravity | 0.0625 per tick, falling speed at most 2.5 |
| Jump | 1.41 cells per tick upward, about 15 cells high |
| Late and early jump | 6 ticks of allowance each |
| Jet | 0.125 thrust against gravity, rising at most 1.25 |
| Energy | A full battery gives 100 ticks of jet. It recharges by itself whenever the jet is off: 4 per tick on the ground, 0.5 in the air. |

- **Metal and world edges** always block.
- **Slopes and steps:** walk up steps of 4 cells or less. Dust piles settle at one cell per step, so you can run over them.
- **Standing on dust:** 2 or more dust cells under the feet hold you. A single grain does not.
- **Dust falling on you** passes through the body. When it reaches the feet row, you rise one row per tick until you stand on top.
- **Buried:** you climb out by yourself unless metal is above you. The kick clears the rest. Burial does no damage in this epic.
- **Liquid:** when a third of the body is in liquid, gravity halves, run speed is at most 0.75 and falling speed at most 0.75. Jump becomes a swim stroke. The jet still works.
- **Painted into metal:** move to the nearest free spot within 8 cells in a fixed search order. If there is none, respawn.
- Gases never block. Characters do not block each other.

## Damage and death

- Health is 100, stored as 6,000 units. Damage per second then equals units per tick.
- **Acid** does 20 per second and **plasma** 40 when 4 or more cells touch the body. Fewer cells do proportionally less. Both can apply at once, and armour reduces both.
- Coolant, steam, dust and falls do no damage yet.
- After 3 seconds without damage, health returns at 20 per second.
- At zero, the character disappears for 60 ticks and respawns at its start with full health and energy. The world stays as it is.
- The arena has no lasting plasma source because plasma burns out. Paint some to test it.

## Attacks

| Value, **start** | Blade | Kick |
| --- | --- | --- |
| Wind-up, active, recovery | 3, 6, 9 ticks | 2, 4, 10 ticks |
| Reach | 14 cells, 120° arc towards the aim | Box 8 wide, 10 high in front |
| Damage | 35 | 10 |
| Push on a target | 1.5 cells per tick | 4 cells per tick |
| Loose cells moved | Up to 60 | Up to 80 |
| Metal | Up to 12 cells per swing, in a thin line along the aim | None |

- **Facing:** the character always faces the side of the aim, on the ground and in the air. With no sideways aim it keeps its side. Running away from the aim is running backwards at the same speed.
- **Direction:** the blade goes towards the aim and the kick to its side, both as they were at the press. Facing stays fixed until the attack ends.
- **Blade:** flying cells inside the arc turn towards the aim.
- **Wall kick:** a kick in the air with metal within 4 cells pushes you away at 1.75 and up at 0.75.
- **Bolts** move 6 cells per tick and check every cell on the way. They pass through gas and stop at metal, dust, liquid or a character. A hit throws loose cells within 2 cells for the pistol and 1 for a pellet. It breaks metal within 1 cell for the pistol and only the cell it hits for a pellet.
- One attack hits each target once. Attacks never hurt their owner.
- Bolts and blade turn metal into flying dust, so the total number of cells stays the same.

## Flying cells

- Attacks lift dust, coolant and acid out of the grid into a fixed pool of 1,024 flying cells. If the pool is full, the cell stays where it is.
- A flying cell follows gravity and lands in the last empty cell before an obstacle.
- If that cell has filled up meanwhile, it searches nearby in a fixed order and tries again next tick. The prototype needed this: without it, 46 of 512 cells never landed.
- A flying cell that reaches another character stops there, so kicked acid burns the target.
- Each flying cell keeps one bit per character index 0 to 7, set once that character's current slash has turned or thrown it, so one slash turns a cell at most once. A new flight starts with no bits, and a new slash clears its own bit. `Game::digest` hashes these bits after `stopped`.
- For each material, grid plus flying cells stays constant, apart from metal turned to dust and the Epic 1 reactions.
- **Exhaust** moves up to 6 loose cells per tick from the 10 rows below the feet. **Landing** in liquid at 1.5 cells per tick or faster throws up to 24.

## Targets

- The arena has three dummies: one on open floor, one beside the acid pool and one in plate armour below a dust ledge.
- They fall, get pushed, take damage, die and respawn like the player. Terrain covers the rest of the testing.
- Line both pools with 2 rows of dust. Acid attacks only metal directly below it, so the lining stops it from eating the floor.

## Controls

| Input | Action |
| --- | --- |
| A, D | Run |
| Space or W | Jump. Hold for 10 ticks or press again in the air for the jet. |
| S | Sink faster in liquid |
| Mouse | Aim |
| Left button | Shoot |
| Right button or E | Blade |
| F | Kick |
| Q, T | Next gun, next outfit (debug) |
| B | Switch painting on or off (debug). When on, the mouse, wheel and 0–6 work as in Epic 2. |
| P | Pause |
| `.`, R, N, Esc | As in Epic 2 |

- **Finnish layout:** all of these sit in the same place on Finnish and US keyboards, and the window library reads key positions. Avoid keys such as `<`, `§`, `'` and `-`.
- **Streaming:** the early and late jump allowance softens delay. E replaces the right button on a touchpad. Losing focus releases every key.
- **Fast displays:** some frames run no tick. A quick press stays stored until the next tick, so it is never lost.
- **Controller:** the viewer reads it with `gilrs` and turns it into the same `Input`, so `game` and recordings do not know about it. The right stick aims with length 100. At rest the aim is straight ahead, the way the player last ran. The device used last decides the aim. Unplugging releases everything. [Layout and dead zones](viewer.md#controller).

## Drawing

- A short mark 16–18 cells from the body centre shows the player's aim.
- Placeholder characters, bolts and flying cells are written into the same pixel image as the world. No image files.
- Proportions follow the body size constants, so the size can change without redrawing.
- The header adds health, energy, gun and outfit.
- Swings and kicks are drawn from the character state with the reach from `items`. Shots, impacts, hits and deaths come from comparing the game before and after each tick in the viewer. None of it feeds back into `game`. [How to read them](viewer.md#reading-an-attack).
- An equipment ID without a drawing is skipped and the header calls it unknown.

## Performance target

Same desktop as `docs/baseline.md`, release build, 60 Hz display, 600 measured frames.

| Measure | Target | Known so far |
| --- | ---: | --- |
| `Game::step` without `World::step`, p95 | ≤ 0.5 ms | Prototype: about 0.001 ms for movement and at most 0.045 ms for 512 flying cells |
| Ticks, drawing into the image and colour conversion in a busy arena, p95 | ≤ 4 ms | Prototype: 1.0–1.4 ms p95 for a busy 320×180 world step alone |
| The same in the 512×288 stress scene | ≤ 8.3 ms | Usually 3.0–3.5 ms, earlier 5.9 ms |
| Time between frames p95, frames over 25 ms, discarded ticks | ≤ 18 ms, ≤ 1%, 0 | One of 12 recent runs missed the first two |

The arena has 39% of the stress scene's cells, so chunking and threads can wait. Never fail CI on timing.
