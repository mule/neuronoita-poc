//! The light the rules read, worked out from the scene's lamps and whatever
//! shines this tick. It has no effect yet: E4.8 fills in `State::step`,
//! `Game::light_at` and `Game::visibility`. See docs/epic-4.md.
use crate::{Bolt, Character, Game, digest::feed};
use sim::World;

/// A lamp or sign, fixed and part of the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lamp {
    /// Lamps with the same id break together.
    pub id: u8,
    /// Left, top, right and bottom in half cells, the art's pixels. The right
    /// and bottom edges are outside.
    pub area: [i16; 4],
    pub colour: [u8; 3],
    pub power: u32,
    /// Bolts pass it, only dust puts it out.
    pub caged: bool,
}

/// Torch, gun flash, jet or blade. Rebuilt every tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    /// Half cells.
    pub at: (i32, i32),
    pub power: u32,
    pub colour: [u8; 3],
    /// Direction with length 1024, or None to shine all round.
    pub cone: Option<(i32, i32)>,
}

/// A small fixed amount of light for a room that bounced light brightens in
/// the picture. The rules do not follow bounces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomLight {
    /// As in `Lamp`.
    pub area: [i16; 4],
    /// Added to every tile inside, on the scale of `Game::light_at`.
    pub light: u32,
}

/// Everything about light that lasts from one tick to the next.
#[derive(Default)]
pub(crate) struct State {
    pub lamps: Box<[Lamp]>,
    pub rooms: Box<[RoomLight]>,
    /// One for each lamp.
    pub broken: Box<[bool]>,
    pub lights: Vec<Light>,
    /// Index of the lamp worked out this tick.
    pub turn: u8,
}

impl State {
    /// `world` is the scene at tick 0.
    pub fn new(_world: &World, lamps: Vec<Lamp>, rooms: Vec<RoomLight>) -> Self {
        Self {
            broken: vec![false; lamps.len()].into_boxed_slice(),
            lamps: lamps.into_boxed_slice(),
            rooms: rooms.into_boxed_slice(),
            lights: Vec::new(),
            turn: 0,
        }
    }

    /// Last in the tick, so the guards of the next one read finished light.
    pub fn step(&mut self, _world: &World, _characters: &[Character], _bolts: &[Option<Bolt>]) {}

    pub fn digest(&self, to: &mut impl FnMut(&[u8])) {
        let State {
            lamps,
            rooms,
            broken,
            lights,
            turn,
        } = self;
        feed!(to; lamps.len() as u16);
        for (&lamp, &broken) in lamps.iter().zip(broken) {
            let Lamp {
                id,
                area,
                colour,
                power,
                caged,
            } = lamp;
            feed!(to; id, area[0], area[1], area[2], area[3]);
            to(&colour);
            feed!(to; power, caged as u8, broken as u8);
        }
        feed!(to; rooms.len() as u16);
        for &RoomLight { area, light } in rooms {
            feed!(to; area[0], area[1], area[2], area[3], light);
        }
        feed!(to; lights.len() as u16);
        for &light in lights {
            let Light {
                at,
                power,
                colour,
                cone,
            } = light;
            feed!(to; at.0, at.1, power);
            to(&colour);
            feed!(to; cone.is_some() as u8);
            if let Some((x, y)) = cone {
                feed!(to; x, y);
            }
        }
        feed!(to; turn);
    }
}

impl Game {
    /// The scene's lamps, broken ones included.
    pub fn lamps(&self) -> &[Lamp] {
        &self.light.lamps
    }
    /// False for an id that no lamp has.
    pub fn lamp_broken(&self, id: u8) -> bool {
        let State { lamps, broken, .. } = &self.light;
        lamps.iter().zip(broken).any(|(l, &b)| b && l.id == id)
    }
    /// What shines besides the lamps this tick.
    pub fn lights(&self) -> &[Light] {
        &self.light.lights
    }
    /// The rules' light at a point in half cells. Always 0 until E4.8.
    pub fn light_at(&self, _x: i32, _y: i32) -> u32 {
        0
    }
    /// How well lit a character is, below 50 hidden and above 130 lit. Always
    /// 0 until E4.8.
    pub fn visibility(&self, _character: usize) -> u8 {
        0
    }
}
