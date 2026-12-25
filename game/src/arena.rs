use crate::{CELL, Character, HEIGHT, Lamp, Loadout, items::PLATE, light::power};
use sim::{
    Cell,
    Material::{self, *},
    World,
};

const FLOOR: i32 = 154;
const POOLS: [(i32, i32, Material); 2] = [(94, 134, Coolant), (218, 258, Acid)];

pub fn build(seed: u64) -> (World, [Character; 4]) {
    let mut world = World::new(320, 180, seed).unwrap();
    // Half-open rectangles. Leave a long runway at the start and a clear
    // shot across the middle from the cut wall to the acid lip.
    let mut fill = |left: i32, top: i32, right: i32, bottom: i32, m| {
        for y in top..bottom {
            for x in left..right {
                world.set(x as u32, y as u32, Cell::new(m)).unwrap();
            }
        }
    };
    fill(0, FLOOR, 320, 180, Alloy);
    for (x, end, m) in POOLS {
        fill(x, FLOOR, end, 156, Empty);
        fill(x, 156, end, 173, m);
        fill(x, 173, end, 175, Regolith);
    }
    // A one-cell partition, jump staircase and low ceiling over the pool.
    fill(148, 130, 149, FLOOR, Alloy);
    fill(0, 141, 20, 144, Alloy);
    fill(32, 128, 45, 131, Alloy);
    fill(0, 115, 20, 118, Alloy);
    fill(77, 114, 127, 116, Alloy);
    // Staggered flight route with room to approach from either side.
    fill(37, 84, 86, 87, Alloy);
    fill(0, 52, 32, 55, Alloy);
    fill(92, 34, 142, 36, Alloy);
    fill(135, 76, 184, 77, Alloy);
    fill(182, 44, 220, 47, Alloy);
    fill(198, 107, 230, 110, Alloy);
    fill(240, 75, 276, 78, Alloy);
    fill(283, 45, 320, 48, Alloy);
    fill(261, 124, 320, 125, Alloy);
    for h in 0..18 {
        fill(47 + h, FLOOR - 1 - h, 82 - h, FLOOR - h, Regolith);
        fill(273 + h, 123 - h, 308 - h, 124 - h, Regolith);
    }
    let spawn = |x, armour| {
        Character::new(
            (x * CELL, (FLOOR - HEIGHT) * CELL),
            Loadout {
                armour,
                ..Loadout::default()
            },
        )
    };
    (
        world,
        [
            spawn(22, 0),
            spawn(174, 0),
            spawn(210, 0),
            spawn(287, PLATE),
        ],
    )
}

const PINK: [u8; 3] = [255, 31, 140];
const CYAN: [u8; 3] = [26, 217, 255];
const AMBER: [u8; 3] = [255, 140, 31];
const LIME: [u8; 3] = [140, 255, 38];
const WARM: [u8; 3] = [255, 184, 107];

/// The arena's signs and lamps. They hang free in front of the back wall, so
/// nobody bumps into them. A sign and its frame break together. The number of
/// lit pixels is that of the letters in the picture's 5x7 font.
pub fn lamps() -> Vec<Lamp> {
    let lamp = |id, area, colour, pixels, gain| Lamp {
        id,
        area,
        colour,
        power: power(colour, pixels, gain),
        caged: false,
    };
    vec![
        // NEURO in letters of three pixels per dot, and its frame.
        lamp(0, [306, 177, 393, 198], PINK, 765, 24),
        lamp(0, [300, 172, 398, 203], CYAN, 250, 40),
        // 135 in katakana, downwards, two pixels per dot.
        lamp(1, [22, 122, 32, 172], PINK, 156, 40),
        lamp(2, [588, 116, 617, 123], AMBER, 90, 40), // RAMEN
        lamp(3, [465, 262, 488, 269], LIME, 64, 40),  // ACID, over its pool
        // Tubes under two platforms.
        lamp(4, [162, 232, 246, 233], CYAN, 84, 40),
        lamp(5, [408, 220, 448, 221], AMBER, 40, 40),
        // A work lamp in a cage beside the start.
        Lamp {
            caged: true,
            ..lamp(6, [26, 290, 32, 294], WARM, 24, 100)
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Game, Input, WIDTH,
        light::{HIDDEN, meter},
    };

    #[test]
    fn clear_spawns_and_targets() {
        let g = Game::arena(42);
        let w = g.world();
        assert_eq!((w.width(), w.height()), (320, 180));
        assert_eq!(g.characters().len(), 4);
        for c in g.characters() {
            let (x, y) = c.spawn;
            for a in x / CELL..x / CELL + WIDTH {
                for b in y / CELL..y / CELL + HEIGHT {
                    assert_eq!(w.get(a as u32, b as u32).unwrap().material, Empty);
                }
                assert_eq!(w.get(a as u32, FLOOR as u32).unwrap().material, Alloy);
            }
        }
        assert_eq!(g.characters()[3].loadout.armour, PLATE);
        for (x, y, m) in [
            (64, 136, Regolith),
            (288, 123, Regolith),
            (288, 124, Alloy),
            (147, 145, Empty),
            (148, 145, Alloy),
            (149, 145, Empty),
        ] {
            assert_eq!(w.get(x, y).unwrap().material, m);
        }
    }

    #[test]
    fn lamps_hang_free_and_light_the_arena() {
        let mut g = Game::arena(42);
        assert_eq!(g.lamps(), lamps());
        for lamp in lamps() {
            let [x0, y0, x1, y1] = lamp.area.map(|v| v as u32);
            for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
                let cell = g.world().get(x / 2, y / 2).unwrap();
                assert_eq!(cell.material, Empty, "lamp {} at {x},{y}", lamp.id);
            }
            let middle = ((x0 + x1) / 2, (y0 + y1) / 2);
            assert!(g.light_at(middle.0 as i32, middle.1 as i32) > 1000);
        }
        // There are bright and dark places from the start.
        assert!(g.visibility(0) > HIDDEN, "{}", g.visibility(0));
        assert!(meter(g.light_at(616, 266)) < HIDDEN, "under the dust ledge");
        // Only the cage withstands a blow.
        for lamp in lamps() {
            g.break_lamp(lamp.id);
            assert_ne!(g.lamp_broken(lamp.id), lamp.caged);
        }
    }

    #[test]
    fn pools_remain_lined_and_full_for_one_minute() {
        let mut game = Game::arena(42);
        for tick in 0..=3600 {
            if tick > 0 {
                game.step(Input::default());
            }
            for (x, end, m) in POOLS {
                for y in 156..175 {
                    let start = (y * 320 + x) as usize;
                    let row = &game.world().cells()[start..start + (end - x) as usize];
                    let expected = if y < 173 { m } else { Regolith };
                    assert!(
                        row.iter().all(|c| c.material == expected),
                        "{m:?} row {y} tick {tick}"
                    );
                }
            }
        }
    }
}
