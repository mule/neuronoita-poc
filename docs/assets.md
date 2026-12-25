# Sprites and their sources

The figures are Meshy models baked into flat pixel sprites. The sprites are in this repository and are built into the viewer, so anyone can build and play. The models are in the private repository `mule/neuronoita-assets`. Only a new bake needs them. The rules are in the [Epic 4 contract](epic-4.md#asset-path).

**Never commit a raw 3D file here**, not even for one commit. Keep the copy of the private repository outside this folder.

| File | Content |
| --- | --- |
| `assets/sprites/runner.png`, `.txt` | Basic moves, aiming arms and aimed weapons |
| `assets/sprites/moves.png`, `.txt` | Stance, crouch, cut, kick, hits and falls |
| `assets/sprites/bake.lock` | Checksums of everything that went into the last bake, and of its result |
| `assets/palettes.txt` | Colour sets |
| `assets/gear.txt` | The picture of each item: colours, model parts and boxes |
| `assets/models.lock` | Name, SHA-256 and licence note of every source file |
| `tools/bake/` | The scripts. They need only Node 18 or newer, no packages |
| `viewer/src/atlas.rs` | Reads all of this in the viewer |

## Check

```sh
node tools/bake/check.mjs             # what CI runs, needs no models
node tools/bake/check.mjs sheet.png   # the same, and saves the contact sheet
```

It looks for missing or unknown frames, joints and muzzles, sprites outside their picture, unknown colours, feet off the floor, a gun in the floor, a kick whose toe point is on the wrong foot, a crouch taller than its body, sources that are missing from `bake.lock`, and changes since the last bake. It draws every outfit, armour and weapon together. It then runs `check.test.mjs`, which has one broken file for each rule.

## Rebuild

```sh
git clone https://github.com/mule/neuronoita-assets ../neuronoita-assets   # needs access
node tools/bake/bake.mjs ../neuronoita-assets             # writes assets/sprites, about 30 s on four threads
node tools/bake/bake.mjs ../neuronoita-assets --compare   # writes nothing, only compares
```

The script refuses a model whose checksum is not in `models.lock`. Commit the pictures, their lists and `bake.lock` together. Any change to a script that decides what is in a picture needs a new bake, even if the result is the same.

**Same bytes?** Measured on 25 December 2026:

| System | Pixels and places | PNG file |
| --- | --- | --- |
| Windows 11, Node 26.11.1, again and with three threads | Same | Same |
| Ubuntu under WSL on the same PC, Node 18.19.1 | Same | Packed differently |

Node brings its own zlib, and another version packs the same pixels into other bytes. `--compare` says so and still succeeds. Another processor has not been tried.

## New colours

No bake and no models are needed.

1. Add eight lines with a new name to `assets/palettes.txt`, one for each material: `cloth`, `dark`, `pants`, `skin`, `glow`, `metal`, `coil` and `blade`. Each has its glow from 0 to 1 and five tones from dark to light.
2. Name them in `assets/gear.txt`. `outfit 2 guard body pack` gives row 2 of `OUTFITS` in `game/src/items.rs` the colours `guard`, with a jetpack. Leave out `pack` for none. An `armour` row puts its colours over those of the outfit.
3. Run the check.

The guards wear `guard`. `night` exists already and no item uses it yet. A new item without a row draws nothing, and a test in `atlas.rs` fails. IDs are whole numbers from 0 to 255.

## A new weapon

**With the picture of another:** write only its ID and that picture, below the weapon it looks like. `gun 2 pistol` makes row 2 of `GUNS` look like the pistol, held with as many hands. No bake and no models are needed.

**With its own picture:**

1. Add a `gun` or `blade` line to `assets/gear.txt`: its row in `items.rs`, the name of its pictures, how far its tip is ahead of and above the grip, and 1 or 2 hands for aiming.
2. Add its boxes under it. Lengths are in units of the model, where the body is about 0.93 high and 54 sprite pixels are 1. The file explains the columns.
3. Bake and look at the contact sheet.

A gun is baked at 25 angles and in the hand for every move with `any`. A blade is also baked in the strikes.

## A new move

1. **From Meshy:** look through the table in the private repository first, since many clips are there and unused. Put a new clip there unchanged, with a row for its task, action number, plan and use. Add its `sha256sum`, path and licence note to `assets/models.lock`.
2. Add the move to `CLIPS` in `tools/bake/moves.mjs`. `at` pairs moments of the rules with moments of clips: 0 to 1 is the wind-up, 1 to 2 the dangerous part and 2 to 3 the rest. The comments there explain the other words. Moves without arms, for an arm that aims, are in `BASIC` and `LEGS`.
3. A strike also needs the path of its blade in `KEYS` in `poses.mjs`. With `key: 1` the whole pose comes from there and no clip is needed.
4. Look at it before it goes in. Red marks the dangerous part, and the upper line is seven cells above the floor:

   ```sh
   node tools/bake/bake.mjs ../neuronoita-assets --try cut,rise,down out.png
   ```

5. Name it in `SETS` and bake. A new set becomes a new pair of files, which `SHEETS` in `atlas.rs` must also name.

All strikes, the parry, the block, the dodge and getting up for Epic 5 are in the tables. They have been tried with `--try` and only have to be named in `SETS`.

## What is in a sprite

- **Pixels:** red is the material times five plus the tone. Green and blue are the normal, right and down. Four sprite pixels are one cell.
- **No light is painted in.** A tone comes from the model's own picture only. The far arm and leg are one tone darker, and a limb in front of another has a dark line around it.
- **Lines in the lists:**

| Line | Meaning |
| --- | --- |
| `s layer/move/frame/tilt x y width height left top` | A sprite, and its corner from the point where it is drawn |
| `at move/frame/tilt` and nine points | Near and far shoulder, two nozzles, a point down the flame of the first, grip, blade's tip, head, toe. From the middle of the feet |
| `tip weapon/aim/angle x y` | Muzzle or end of the blade, from the near shoulder |
| `n move wind-up blow rest tilts` | Number of frames in each part, and of tilts |

- **Layers:** `body`, `pack` (jetpack), `off` (free arm, without tilt), `arm`, `brace` (free arm on a long gun) and the name of each weapon. `off` belongs at the far shoulder, and `arm`, `brace` and an aimed weapon at the near one.
- **Drawing order:** `off` or `brace`, `body`, `pack`, `arm`, weapon. The jetpack comes **after** the body: its sprite already lacks what the body hides. Drawn before the body, it loses up to 41 pixels where the back turns to the viewer, as in the cut and the third fall. Moves with their own arms have only `body`, `pack` and the weapon.
- **Which kind of move:** `has("off/run/0")` in `atlas.rs` is true for a move that carries an aiming arm.
- **Flame:** it points from the first nozzle to the point down the flame.
- **Grip and tip:** the right hand and the end of a blade in it, even while a gun is held. In moves that carry an aiming arm they belong to the hidden hand of the clip, so use the `tip` lines there.
- **Toe:** the foot that kicks in a kick, otherwise the left one.
- **Tilts:** five for legs that carry an aiming arm, from 60 degrees down to 60 up. Three for the cut, at 30 degrees down, level and 30 up. Aiming arms have 25 angles from straight down to straight up.

## Differences from the tests

- The crouch walk is lower than in the sword test, 24 to 31 pixels instead of 32 to 38. The body in the rules is 28 pixels high, and the old one would have stuck through the roof of a crawlway.
- Guns can be held during a kick, a hit and a fall. In the tests the hand was empty.
- One set of points for every move. The tests had three different ones.
- The old slash and kick, the hand-made crouch walk, the smooth sets and the old sword set are left out.
