//! What a game starts from. `Game::from_scene` builds one of these.
use crate::{
    CELL, Character, Guard, HEIGHT, Lamp, Loadout, RoomLight, arena, digest::feed, items,
    light::power,
};
use sim::{
    Cell,
    Material::{Alloy, Regolith},
    World,
};

pub struct Description {
    pub world: World,
    /// The player first, then dummies and guards. At most `MAX_CHARACTERS`.
    /// Without characters only the world runs, and there is no light.
    pub characters: Vec<Character>,
    /// Each names the character it controls. Other characters are dummies.
    pub guards: Vec<Guard>,
    /// The only lamp list. The viewer reads it through `Game::lamps`.
    pub lamps: Vec<Lamp>,
    pub rooms: Vec<RoomLight>,
    pub door: Option<Door>,
}

impl Description {
    /// A bare world to add to.
    pub fn new(world: World) -> Self {
        Self {
            world,
            characters: Vec::new(),
            guards: Vec::new(),
            lamps: Vec::new(),
            rooms: Vec::new(),
            door: None,
        }
    }
}

pub fn arena(seed: u64) -> Description {
    let (world, characters) = arena::build(seed);
    Description {
        characters: characters.into(),
        lamps: arena::lamps(),
        // Below the red ledge, which the sign under it lights by bounces only.
        rooms: vec![RoomLight {
            area: [208, 70, 284, 96],
            light: 600,
        }],
        ..Description::new(world)
    }
}

/// A door that lamps open. It is ordinary metal until then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Door {
    /// Left, top, right and bottom in half cells, like a lamp's.
    pub area: [i16; 4],
    /// Where its eye is, in half cells.
    pub eye: (i32, i32),
    /// The light that the eye needs from lamps and room light, on the scale of
    /// `Game::light_at`. Torches and flashes do not count.
    pub needs: u32,
}

/// How far a door is.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorState {
    /// Ticks of enough light, up to `CHARGED`.
    pub charge: u8,
    /// Rows of cells that are open, from below.
    pub open: u8,
}
/// Ticks of light after which a door opens. Less light takes them away again.
pub const CHARGED: u8 = 60;

impl Door {
    /// In cells.
    fn area(&self) -> [i32; 4] {
        self.area.map(|v| i32::from(v).div_euclid(2))
    }
    /// `DoorState::open` counts no further than 255, so the top of a higher door
    /// stays shut.
    fn rows(&self) -> i32 {
        let [_, top, _, bottom] = self.area();
        (bottom - top).min(u8::MAX.into())
    }
    pub(crate) fn digest(&self, state: &DoorState, to: &mut impl FnMut(&[u8])) {
        let Self { area, eye, needs } = self;
        let DoorState { charge, open } = state;
        feed!(to; area[0], area[1], area[2], area[3], eye.0, eye.1, needs, charge, open);
    }
    /// Last in the tick. One row a tick opens, and it never closes. Only metal
    /// goes. What came in through a cut stays.
    pub(crate) fn step(&self, state: &mut DoorState, world: &mut World, light: u32) {
        if state.charge < CHARGED {
            state.charge = if light >= self.needs {
                state.charge + 1
            } else {
                state.charge.saturating_sub(1)
            };
        } else if i32::from(state.open) < self.rows() {
            let [left, _, right, bottom] = self.area();
            // Outside the world there is no cell, also not at negative places.
            let y = (bottom - 1 - i32::from(state.open)) as u32;
            for x in (left..right).map(|x| x as u32) {
                if world.get(x, y).is_some_and(|c| c.material == Alloy) {
                    world.set(x, y, Cell::default());
                }
            }
            state.open += 1;
        }
    }
}

/// Left, top, right and bottom in half cells, always even. The last two are
/// outside.
type Area = [i32; 4];

/// The metal of the hall. See `hall`.
const HALL: &[Area] = &[
    // Around it, and the floor with a crawlway below the lamp hall: a hatch in
    // the shaft, a thin roof, and steps behind the second guard.
    [0, 0, 640, 16],
    [0, 16, 8, 328],
    [632, 16, 640, 328],
    [0, 328, 314, 360],
    [314, 352, 336, 360],
    // The roof has a slit below the second guard, to look up through.
    [336, 328, 508, 334],
    [516, 328, 556, 334],
    [336, 352, 556, 360],
    [556, 352, 572, 360],
    [572, 344, 580, 360],
    [580, 336, 588, 360],
    [588, 328, 640, 360],
    [8, 16, 372, 92],
    // The start, then the gallery with three slits that let light down.
    [8, 200, 84, 212],
    [112, 200, 160, 212],
    [166, 200, 250, 212],
    [256, 200, 296, 212],
    [302, 200, 322, 212],
    [112, 92, 120, 156],
    // Cover in the gallery. It hides only who crouches.
    [196, 180, 220, 200],
    // A crate in the basement.
    [178, 306, 202, 328],
    // Between the shaft and the lamp hall. The gap below is 8 cells high. Up in
    // the shaft is a niche with a panel of two cells, which a bolt or a cut opens.
    [360, 92, 372, 212],
    [368, 212, 372, 240],
    [360, 240, 372, 312],
    [372, 16, 572, 60],
    // The dust store over the lamp and its thin plug. `funnel` has its sides.
    [416, 60, 422, 100],
    [468, 60, 474, 100],
    [436, 124, 454, 126],
    // The way over the second guard. Too high to jump from the floor.
    [480, 280, 546, 286],
    [560, 60, 572, 276],
    // The light vault above the door, with a thin tray below its dust.
    // `funnel` narrows it to a chute hardly wider than the hole of a shot, so
    // that all of the dust runs out.
    [572, 16, 632, 124],
    [572, 192, 600, 222],
    [608, 192, 632, 222],
    [600, 220, 608, 222],
    // Above the door, and the door.
    [612, 256, 632, 264],
    DOOR,
];
const DOOR: Area = [612, 264, 618, 328];

/// The slanted sides of the two dust stores.
fn funnel() -> impl Iterator<Item = Area> {
    let vault = (0..10).flat_map(|i| {
        let (y, in_) = (172 + i * 2, (i + 1) * 14 / 10);
        [[572, y, 586 + in_, y + 2], [622 - in_, y, 632, y + 2]]
    });
    let hall = (0..12).flat_map(|i| {
        let (y, in_) = (100 + i * 2, i * 20 / 12 / 2 * 2);
        [
            [416 + in_, y, 424 + in_, y + 2],
            [466 - in_, y, 474 - in_, y + 2],
        ]
    });
    vault.chain(hall)
}

/// Dust in the two stores and in heaps on the floor.
fn hall_dust(x: i32, y: i32) -> bool {
    let heap = |cx: i32, high: i32| y < 328 && y >= 328 - high + (x - cx).abs();
    let narrow = if y < 100 {
        0
    } else {
        (y - 100) / 2 * 20 / 12 / 2 * 2 + 2
    };
    (78..124).contains(&y) && (422 + narrow..468 - narrow).contains(&x)
        || (184..218).contains(&y) && (586..622).contains(&x)
        || heap(142, 22)
        || heap(268, 26)
        || heap(300, 16)
        || heap(486, 16)
}

/// The dark level. A lit gallery and a dark basement lead to a shaft, and from
/// there a hall with a lamp or the crawlway below it to a door that opens when
/// light falls on its eye.
pub fn hall(seed: u64) -> Description {
    let mut world = World::new(320, 180, seed).unwrap();
    let metal: Vec<_> = HALL.iter().copied().chain(funnel()).collect();
    for (x, y) in (0..180).flat_map(|y| (0..320).map(move |x| (x, y))) {
        let (ax, ay) = (2 * x, 2 * y);
        let inside = |r: &Area| (r[0]..r[2]).contains(&ax) && (r[1]..r[3]).contains(&ay);
        let material = if metal.iter().any(inside) {
            Alloy
        } else if hall_dust(ax, ay) {
            Regolith
        } else {
            continue;
        };
        world.set(x as u32, y as u32, Cell::new(material)).unwrap();
    }
    let body = |x: i32, feet: i32, loadout| {
        Character::new((x / 2 * CELL, (feet / 2 - HEIGHT) * CELL), loadout)
    };
    let guard = |character, patrol: [i32; 2], leash: [i32; 2]| {
        let half = |[a, b]: [i32; 2]| (a / 2, b / 2);
        Guard::new(character, half(patrol), half(leash))
    };
    Description {
        characters: vec![
            body(30, 200, Loadout::default()),
            body(290, 200, items::GUARD),
            body(528, 328, items::GUARD),
        ],
        guards: vec![
            // It walks away at first, so the leap into the gallery is free.
            Guard {
                looks_right: true,
                ..guard(1, [226, 306], [224, 308])
            },
            guard(2, [528, 528], [380, 546]),
        ],
        lamps: hall_lamps(),
        door: Some(Door {
            area: DOOR.map(|v| v as i16),
            eye: (604, 262),
            needs: 1900,
        }),
        ..Description::new(world)
    }
}

/// The lamps of the hall, by their numbers in `hall_lamps`.
pub const SIGN: u8 = 0;
pub const HALL_LAMP: u8 = 2;

fn hall_lamps() -> Vec<Lamp> {
    const PINK: [u8; 3] = [255, 31, 140];
    const CYAN: [u8; 3] = [26, 217, 255];
    const WARM: [u8; 3] = [255, 184, 107];
    const COLD: [u8; 3] = [200, 225, 255];
    const RED: [u8; 3] = [255, 40, 26];
    const VIOLET: [u8; 3] = [140, 64, 255];
    let lamp = |id, area, colour, pixels, gain| Lamp {
        id,
        area,
        colour,
        power: power(colour, pixels, gain),
        caged: false,
    };
    let caged = |lamp| Lamp {
        caged: true,
        ..lamp
    };
    vec![
        // NEURO in letters of two pixels per dot, and its frame.
        lamp(SIGN, [140, 116, 198, 130], PINK, 340, 17),
        lamp(SIGN, [135, 111, 203, 135], CYAN, 176, 28),
        // A tube over the gallery.
        lamp(1, [250, 94, 310, 96], CYAN, 120, 40),
        caged(lamp(HALL_LAMP, [440, 312, 450, 316], WARM, 60, 80)),
        // A hole below it throws a shaft of light at the eye of the door.
        caged(lamp(3, [602, 146, 606, 150], COLD, 60, 260)),
        lamp(4, [615, 250, 629, 251], RED, 14, 24),
        lamp(5, [14, 94, 44, 95], VIOLET, 30, 24),
    ]
}
