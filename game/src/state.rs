use crate::{Loadout, items::OUTFITS};
use sim::Cell;

/// Coordinates increase right and down. Positions, speeds and impulses use
/// 1/256 cell and ticks. Character positions denote the top left corner.
pub type Vector = (i32, i32);
pub const CELL: i32 = 256;
pub const WIDTH: i32 = 6;
pub const HEIGHT: i32 = 12;
/// Height of a crouching body. The feet stay on the same row.
pub const LOW: i32 = 7;
pub const GRAVITY: i32 = 16;
pub const FULL_HEALTH: u16 = 6000;
/// Hit masks keep one bit per character.
pub const MAX_CHARACTERS: usize = 8;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Input {
    pub held: u16,
    /// Offset in whole cells from the character centre.
    pub aim: (i16, i16),
}
impl Input {
    pub const LEFT: u16 = 1;
    pub const RIGHT: u16 = 1 << 1;
    pub const JUMP: u16 = 1 << 2;
    pub const DOWN: u16 = 1 << 3;
    /// With what is in hand.
    pub const ATTACK: u16 = 1 << 4;
    /// Scatter shot with the gun. Kept for the parry with the sword, which
    /// needs to know how long it is held.
    pub const SECOND: u16 = 1 << 5;
    pub const KICK: u16 = 1 << 6;
    pub const SWAP: u16 = 1 << 7;
    pub const NEXT_OUTFIT: u16 = 1 << 8;
    pub const TORCH: u16 = 1 << 9;
}

#[repr(u8)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    #[default]
    Idle = 0,
    Blade = 1,
    Kick = 2,
}

/// The weapon in use. The other one of the loadout is put away.
#[repr(u8)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    #[default]
    Gun = 0,
    Sword = 1,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Movement {
    pub grounded: bool,
    pub submerged: bool,
    pub jet: bool,
    pub jump_held: u16,
    pub late_jump: u8,
    pub early_jump: u8,
    /// Downward speed before entering liquid this tick, otherwise zero.
    pub landing_speed: i32,
    /// Crouching. The body is `LOW` cells tall.
    pub low: bool,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Swing {
    pub action: Action,
    pub age: u8,
    /// From the shoulder, see `Character::aim`.
    pub aim: (i16, i16),
    /// Bit i marks character i already struck in this action.
    pub hits: u8,
    pub lifted: u8,
    pub cut: u8,
    pub wall_kicked: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Character {
    pub position: Vector,
    pub velocity: Vector,
    pub spawn: Vector,
    /// The side the aim is on. Fixed during a swing or kick.
    pub facing_right: bool,
    /// 60 units per point. Health resolves pending hits after the world step.
    pub health: u16,
    /// Pre-armour units, including any odd unit carried over by plate.
    pub pending_damage: u16,
    pub ticks_since_damage: u16,
    pub respawn_ticks: u8,
    /// Half jet ticks. Spend 2, recharge 8 grounded or 1 airborne.
    pub energy: u16,
    pub loadout: Loadout,
    pub hand: Hand,
    /// Ticks left of changing hands. No attack starts before it is 0.
    pub swap_ticks: u8,
    /// The bit of a press that came too early, or 0. It acts as soon as it can.
    pub early: u16,
    /// Ticks until that press is forgotten.
    pub early_ticks: u8,
    /// Switched on. The light it gives is worked out in `light`.
    pub torch: bool,
    pub movement: Movement,
    pub swing: Swing,
    pub gun_cooldown: u8,
    pub input: Input,
    pub pressed: u16,
}
impl Character {
    /// Also used to reset all transient state on respawn. Requires valid row IDs.
    pub fn new(spawn: Vector, loadout: Loadout) -> Self {
        Self {
            position: spawn,
            velocity: (0, 0),
            spawn,
            facing_right: true,
            health: FULL_HEALTH,
            pending_damage: 0,
            ticks_since_damage: 0,
            respawn_ticks: 0,
            energy: OUTFITS[loadout.outfit as usize].capacity,
            loadout,
            hand: Hand::default(),
            swap_ticks: 0,
            early: 0,
            early_ticks: 0,
            torch: false,
            movement: Movement::default(),
            swing: Swing::default(),
            gun_cooldown: 0,
            input: Input::default(),
            pressed: 0,
        }
    }
    /// Height of this body in cells, lower while crouching.
    pub fn height(&self) -> i32 {
        if self.movement.low { LOW } else { HEIGHT }
    }
    pub fn centre(&self) -> Vector {
        (
            self.position.0 + WIDTH * CELL / 2,
            self.position.1 + self.height() * CELL / 2,
        )
    }
    /// Where gun and sword are held: on the middle line of the body, in the
    /// middle of the third row of cells.
    pub fn shoulder(&self) -> Vector {
        (
            (self.position.0.div_euclid(CELL) + WIDTH / 2) * CELL,
            (self.position.1.div_euclid(CELL) + 2) * CELL + CELL / 2,
        )
    }
    /// Rows of cells from the shoulder down to the centre, where `Input::aim`
    /// starts.
    pub fn shoulder_rows(&self) -> i32 {
        self.centre().1.div_euclid(CELL) - self.shoulder().1.div_euclid(CELL)
    }
    /// Whole cells from the shoulder to the aimed cell. Level and ahead without
    /// an aim or with one at the shoulder itself, so never (0, 0).
    pub fn aim(&self) -> Vector {
        let (x, y) = (i32::from(self.input.aim.0), i32::from(self.input.aim.1));
        let way = (x, y + self.shoulder_rows());
        if (x, y) == (0, 0) || way == (0, 0) {
            (if self.facing_right { 1 } else { -1 }, 0)
        } else {
            way
        }
    }
    /// Does a new or remembered press ask for this?
    pub(crate) fn wants(&self, bit: u16) -> bool {
        (self.pressed | self.early) & bit != 0
    }
    /// Forget the remembered press once it is used.
    pub(crate) fn used(&mut self, bit: u16) {
        if self.early == bit {
            (self.early, self.early_ticks) = (0, 0);
        }
    }
}

/// Ranged owns bolt slots. Keep the firing gun even after equipment changes.
#[derive(Debug, Clone, Copy)]
pub struct Bolt {
    pub owner: u8,
    pub gun: u8,
    pub position: Vector,
    pub velocity: Vector,
    pub remaining: i32,
    pub fired_at: u64,
    pub hits: u8,
}

/// Debris owns transfers. Keep the entire cell until deposition succeeds.
#[derive(Debug, Clone, Copy)]
pub struct Flying {
    pub owner: u8,
    pub cell: Cell,
    pub position: Vector,
    pub velocity: Vector,
    /// Last empty grid coordinates for landing retries.
    pub landing: (u32, u32),
    pub stopped: bool,
    /// Bit i is set once character i's current slash has turned or thrown this
    /// cell, so that one slash turns it at most once. A new slash clears the
    /// bit again. A new flight starts at 0.
    pub handled: u8,
}
pub const MAX_FLYING: usize = 1024;
pub const MAX_BOLTS: usize = 64;
