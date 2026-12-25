//! IDs are zero-based row indices. Speeds use 256 units/cell, battery
//! capacity uses two units/jet tick and damage is in whole health points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loadout {
    pub ranged: u8,
    pub melee: u8,
    pub outfit: u8,
    pub armour: u8,
}

pub struct Outfit {
    pub name: &'static str,
    pub run: i32,
    pub ground_accel: i32,
    pub air_accel: i32,
    pub jump: i32,
    pub thrust: i32,
    pub max_rise: i32,
    pub capacity: u16,
}

const RUNNER: Outfit = Outfit {
    name: "Runner",
    run: 320,
    ground_accel: 24,
    air_accel: 14,
    jump: 361,
    thrust: 32,
    max_rise: 320,
    capacity: 200,
};
pub const OUTFITS: [Outfit; 3] = [
    RUNNER,
    Outfit {
        name: "Lift rig",
        run: 241,
        thrust: 40,
        capacity: 280,
        ..RUNNER
    },
    Outfit {
        name: "Guard",
        ..RUNNER
    },
];
/// The outfit key goes round the first rows, which are the player's.
pub const PLAYER_OUTFITS: usize = 2;

pub struct Armour {
    pub name: &'static str,
    pub damage_percent: u8,
    pub run_percent: u8,
    /// Bolts that come from the side the wearer looks to do nothing.
    pub stops_front: bool,
}
pub const PLATE: u8 = 1;
pub const ARMOUR: [Armour; 3] = [
    Armour {
        name: "None",
        damage_percent: 100,
        run_percent: 100,
        stops_front: false,
    },
    Armour {
        name: "Plate",
        damage_percent: 50,
        run_percent: 85,
        stops_front: false,
    },
    Armour {
        name: "Chest plate",
        damage_percent: 100,
        run_percent: 100,
        stops_front: true,
    },
];

/// What a guard wears and carries.
pub const GUARD: Loadout = Loadout {
    ranged: 2,
    melee: 0,
    outfit: 2,
    armour: 2,
};

/// Ticks from the press of a swap until the other weapon can be used.
pub const SWAP_TICKS: u8 = 8;
/// Ticks for which a press that came too early is remembered.
pub const EARLY_TICKS: u8 = 10;

pub struct Gun {
    pub name: &'static str,
    pub damage: u16,
    pub interval: u8,
    pub range: u16,
    pub pellets: u8,
    /// Full angle between the two outermost pellets, centred on the aim.
    pub fan_degrees: u16,
    pub recoil: i32,
    pub loose_radius: u8,
    pub metal_radius: u8,
    pub speed: i32,
    /// Row of the shot on the second button. Both shots share one cooldown.
    pub second: Option<u8>,
}
const PISTOL: Gun = Gun {
    name: "Pulse pistol",
    damage: 20,
    interval: 12,
    range: 160,
    pellets: 1,
    fan_degrees: 0,
    recoil: 0,
    loose_radius: 2,
    metal_radius: 1,
    speed: 6 * 256,
    second: Some(1),
};
pub const GUNS: [Gun; 3] = [
    PISTOL,
    Gun {
        name: "Scatter gun",
        damage: 8,
        interval: 30,
        range: 45,
        pellets: 5,
        fan_degrees: 24,
        recoil: 192,
        loose_radius: 1,
        metal_radius: 0,
        speed: 6 * 256,
        second: None,
    },
    Gun {
        name: "Guard pistol",
        interval: 45,
        second: None,
        ..PISTOL
    },
];

pub struct Strike {
    pub windup: u8,
    pub active: u8,
    pub recovery: u8,
    pub damage: u16,
    pub push: i32,
    pub loose_limit: u8,
}
pub struct Blade {
    pub name: &'static str,
    pub strike: Strike,
    pub reach: u8,
    pub arc_degrees: u16,
    pub metal_limit: u8,
}
pub const BLADES: [Blade; 1] = [Blade {
    name: "Arc blade",
    strike: Strike {
        windup: 3,
        active: 6,
        recovery: 9,
        damage: 35,
        push: 384,
        loose_limit: 60,
    },
    reach: 14,
    arc_degrees: 120,
    metal_limit: 12,
}];

pub struct Kick {
    pub strike: Strike,
    pub width: u8,
    pub height: u8,
    pub wall_distance: u8,
    pub wall_push: i32,
    pub wall_rise: i32,
}
pub const KICK: Kick = Kick {
    strike: Strike {
        windup: 2,
        active: 4,
        recovery: 10,
        damage: 10,
        push: 1024,
        loose_limit: 80,
    },
    width: 8,
    height: 10,
    wall_distance: 4,
    wall_push: 448,
    wall_rise: 192,
};
