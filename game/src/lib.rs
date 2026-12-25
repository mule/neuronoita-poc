//! Headless 60 Hz arena. See docs/epic-3.md and docs/epic-4.md for the contract.
#![forbid(unsafe_code)]
mod arena;
pub mod body;
pub mod debris;
mod digest;
pub mod exhaust;
pub mod guard;
pub mod health;
pub mod items;
pub mod light;
pub mod melee;
pub mod ranged;
pub mod record;
pub mod scene;
mod state;

pub use guard::{Guard, Mood};
pub use items::Loadout;
pub use light::{Lamp, Light, RoomLight};
use sim::World;
pub use state::*;

pub struct Game {
    world: World,
    characters: Box<[Character]>,
    previous_held: u16,
    bolts: Box<[Option<Bolt>]>,
    flying: Box<[Option<Flying>]>,
    light: light::State,
    guards: Box<[Guard]>,
}

impl Game {
    pub fn arena(seed: u64) -> Self {
        Self::from_scene(scene::arena(seed))
    }
    pub fn without_player(world: World) -> Self {
        Self::from_scene(scene::Description::new(world))
    }
    /// Panics if there are too many characters, or a guard's character is
    /// missing, shared or the player.
    pub fn from_scene(scene: scene::Description) -> Self {
        let scene::Description {
            world,
            characters,
            guards,
            lamps,
            rooms,
        } = scene;
        assert!(characters.len() <= MAX_CHARACTERS, "too many characters");
        for (i, guard) in guards.iter().enumerate() {
            let body = usize::from(guard.character);
            assert!(
                (1..characters.len()).contains(&body),
                "guard {i} has no character of its own"
            );
            assert!(
                guards[..i].iter().all(|g| g.character != guard.character),
                "two guards share character {body}"
            );
        }
        let (bolts, flying) = if characters.is_empty() {
            (0, 0)
        } else {
            (MAX_BOLTS, MAX_FLYING)
        };
        Self {
            light: light::State::new(&world, &characters, lamps, rooms),
            world,
            characters: characters.into_boxed_slice(),
            previous_held: 0,
            bolts: vec![None; bolts].into_boxed_slice(),
            flying: vec![None; flying].into_boxed_slice(),
            guards: guards.into_boxed_slice(),
        }
    }
    pub fn world(&self) -> &World {
        &self.world
    }
    /// For painting between ticks.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }
    /// Player first, then dummies and guards in the scene's order. Dead slots
    /// keep their IDs.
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
        let player = &mut self.characters[0];
        player.input = if player.health != 0 {
            input
        } else {
            Input::default()
        };
        player.pressed = player.input.held & !self.previous_held;
        self.previous_held = input.held;
        guard::step(
            &self.world,
            &self.light,
            &mut self.characters,
            &mut self.guards,
        );
        for c in &mut self.characters {
            if c.pressed & Input::NEXT_GUN != 0 {
                c.loadout.ranged = ((c.loadout.ranged as usize + 1) % items::GUNS.len()) as u8;
            }
            if c.pressed & Input::NEXT_OUTFIT != 0 {
                c.loadout.outfit = ((c.loadout.outfit as usize + 1) % items::OUTFITS.len()) as u8;
                c.energy = c
                    .energy
                    .min(items::OUTFITS[c.loadout.outfit as usize].capacity);
            }
            c.torch ^= c.pressed & Input::TORCH != 0;
        }
        for c in &mut self.characters {
            if c.health != 0 {
                body::step(&self.world, c);
            }
        }
        melee::step(&mut self.world, &mut self.characters, &mut self.flying);
        let fired = ranged::step(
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
        self.light.step(&self.world, &self.characters, fired);
    }
}

#[cfg(test)]
mod tests;
