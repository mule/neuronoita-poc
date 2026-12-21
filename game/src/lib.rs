//! Headless 60 Hz arena. See docs/epic-3.md for the tick contract.
#![forbid(unsafe_code)]
mod arena;
pub mod body;
pub mod debris;
mod digest;
pub mod exhaust;
pub mod health;
pub mod items;
pub mod melee;
pub mod ranged;
pub mod record;
mod state;

pub use items::Loadout;
use sim::World;
pub use state::*;

pub struct Game {
    world: World,
    characters: Box<[Character]>,
    previous_held: u16,
    bolts: Box<[Option<Bolt>]>,
    flying: Box<[Option<Flying>]>,
}

impl Game {
    pub fn arena(seed: u64) -> Self {
        let (world, characters) = arena::build(seed);
        Self {
            world,
            characters: Box::new(characters),
            previous_held: 0,
            bolts: vec![None; MAX_BOLTS].into_boxed_slice(),
            flying: vec![None; MAX_FLYING].into_boxed_slice(),
        }
    }
    pub fn without_player(world: World) -> Self {
        Self {
            world,
            characters: Box::default(),
            previous_held: 0,
            bolts: Box::default(),
            flying: Box::default(),
        }
    }
    pub fn world(&self) -> &World {
        &self.world
    }
    /// For painting between ticks.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    /// Player first, then dummies in spawn order. Dead slots keep their IDs.
    pub fn characters(&self) -> &[Character] {
        &self.characters
    }
    pub fn bolts(&self) -> &[Option<Bolt>] {
        &self.bolts
    }
    pub fn flying(&self) -> &[Option<Flying>] {
        &self.flying
    }

    pub fn step(&mut self, input: Input) {
        if self.characters.is_empty() {
            self.world.step();
            return;
        }
        for (i, c) in self.characters.iter_mut().enumerate() {
            c.input = if i == 0 && c.health != 0 {
                input
            } else {
                Input::default()
            };
            c.pressed = c.input.held & !self.previous_held;
            if c.pressed & Input::NEXT_GUN != 0 {
                c.loadout.ranged = ((c.loadout.ranged as usize + 1) % items::GUNS.len()) as u8;
            }
            if c.pressed & Input::NEXT_OUTFIT != 0 {
                c.loadout.outfit = ((c.loadout.outfit as usize + 1) % items::OUTFITS.len()) as u8;
                c.energy = c
                    .energy
                    .min(items::OUTFITS[c.loadout.outfit as usize].capacity);
            }
        }
        self.previous_held = input.held;
        for c in &mut self.characters {
            if c.health != 0 {
                body::step(&self.world, c);
            }
        }
        melee::step(&mut self.world, &mut self.characters, &mut self.flying);
        ranged::step(
            &mut self.world,
            &mut self.characters,
            &mut self.bolts,
            &mut self.flying,
        );
        exhaust::step(&mut self.world, &self.characters, &mut self.flying);
        debris::step(&mut self.world, &self.characters, &mut self.flying);
        self.world.step();
        for c in &mut self.characters {
            health::step(&self.world, c);
        }
    }
}

#[cfg(test)]
mod tests;
