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
pub mod sight;
mod state;

pub use guard::{Guard, Mood, Noise, NoiseKind};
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
    guards: guard::State,
    door: Option<(scene::Door, scene::DoorState)>,
}

impl Game {
    pub fn arena(seed: u64) -> Self {
        Self::from_scene(scene::arena(seed))
    }
    /// The dark level.
    pub fn hall(seed: u64) -> Self {
        Self::from_scene(scene::hall(seed))
    }
    pub fn without_player(world: World) -> Self {
        Self::from_scene(scene::Description::new(world))
    }
    /// Panics if there are too many characters, or a guard's character is
    /// missing, shared or the player.
    pub fn from_scene(scene: scene::Description) -> Self {
        let scene::Description {
            world,
            mut characters,
            guards,
            lamps,
            rooms,
            door,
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
            characters[body].facing_right = guard.looks_right;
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
            guards: guard::State::new(guards),
            door: door.map(|door| (door, scene::DoorState::default())),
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

    /// The scene's door and how far it is.
    pub fn door(&self) -> Option<(scene::Door, scene::DoorState)> {
        self.door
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
        let rose = guard::step(self);
        let player = &self.characters[0];
        let falling = if player.movement.grounded {
            0
        } else {
            player.velocity.1
        };
        for c in &mut self.characters {
            hands(c);
            if c.pressed & Input::NEXT_OUTFIT != 0 {
                c.loadout.outfit = ((c.loadout.outfit as usize + 1) % items::PLAYER_OUTFITS) as u8;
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
        melee::step(
            &mut self.world,
            &mut self.characters,
            &mut self.flying,
            &mut self.guards.list,
        );
        let fired = ranged::step(
            &mut self.world,
            &mut self.characters,
            &mut self.bolts,
            &mut self.flying,
            &mut self.light,
            &mut self.guards.list,
        );
        guard::hear(self, falling, fired);
        exhaust::step(&mut self.world, &self.characters, &mut self.flying);
        debris::step(&mut self.world, &self.characters, &mut self.flying);
        self.world.step();
        let guards = &self.guards.list;
        for (i, c) in self.characters.iter_mut().enumerate() {
            // A dead guard stays dead.
            if c.health != 0 || guards.iter().all(|g| usize::from(g.character) != i) {
                health::step(&self.world, c);
            }
        }
        guard::finish(self, rose);
        self.light.step(&self.world, &self.characters, fired);
        if let Some((door, state)) = &mut self.door {
            let light = self.light.fixed_at(door.eye.0, door.eye.1);
            door.step(state, &mut self.world, light);
        }
    }
}

/// Remember a new press for an attack or a swap, then swap if nothing is in the
/// way. The newest press replaces an older one. `melee` and `ranged` use up
/// the others.
fn hands(c: &mut Character) {
    if c.health == 0 {
        (c.early, c.early_ticks) = (0, 0);
        return;
    }
    c.swap_ticks = c.swap_ticks.saturating_sub(1);
    c.early_ticks = c.early_ticks.saturating_sub(1);
    if c.early_ticks == 0 {
        c.early = 0;
    }
    // Of several presses in one tick the last of these counts, as it does when
    // nothing has to wait.
    let order = match c.hand {
        Hand::Gun => [Input::ATTACK, Input::SECOND, Input::KICK, Input::SWAP],
        Hand::Sword => [Input::SECOND, Input::KICK, Input::ATTACK, Input::SWAP],
    };
    for bit in order {
        let kept = match bit {
            // A late parry would be no parry.
            Input::SECOND => c.hand == Hand::Gun,
            // Otherwise a turn of the wheel would swap back again.
            Input::SWAP => c.swap_ticks == 0,
            _ => true,
        };
        if kept && c.pressed & bit != 0 {
            (c.early, c.early_ticks) = (bit, items::EARLY_TICKS);
        }
    }
    // Also in the tick that ends a swing, or an attack would come first.
    if c.early == Input::SWAP && c.swap_ticks == 0 && melee::over(c) {
        c.acted();
        c.hand = match c.hand {
            Hand::Gun => Hand::Sword,
            Hand::Sword => Hand::Gun,
        };
        c.swap_ticks = items::SWAP_TICKS;
    }
}

#[cfg(test)]
mod tests;
