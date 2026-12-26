//! What a game starts from. `Game::from_scene` builds one of these.
use crate::{Character, Guard, Lamp, RoomLight, arena};
use sim::World;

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
