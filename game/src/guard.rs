//! Guards. They see by the rules' light and press the same buttons as the
//! player. They stand still until E4.10 fills in `step`. See docs/epic-4.md.
use crate::{Character, Game, Input, digest::feed, light};
use sim::World;

#[repr(u8)]
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm = 0,
    Curious = 1,
    Alert = 2,
}

/// What a guard knows and wants. Its body is an ordinary character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    /// Index of its body, never the player's 0.
    pub character: u8,
    /// Ends of the patrol, then how far it may chase, as left edges in cells.
    pub patrol: (i32, i32),
    pub leash: (i32, i32),
    pub mood: Mood,
    /// 0 to 1,000.
    pub suspicion: u16,
    /// Where it last noticed something, in cells.
    pub target: i32,
}
impl Guard {
    pub fn new(character: u8, patrol: (i32, i32), leash: (i32, i32)) -> Self {
        Self {
            character,
            patrol,
            leash,
            mood: Mood::Calm,
            suspicion: 0,
            target: patrol.0,
        }
    }
}

/// First in the tick. Choose the input of everyone but the player. Characters
/// without a guard are dummies and get none.
pub(crate) fn step(
    _world: &World,
    _light: &light::State,
    characters: &mut [Character],
    _guards: &mut [Guard],
) {
    for c in &mut characters[1..] {
        let input = Input::default();
        c.pressed = input.held & !c.input.held;
        c.input = input;
    }
}

pub(crate) fn digest(guards: &[Guard], to: &mut impl FnMut(&[u8])) {
    feed!(to; guards.len() as u16);
    for &guard in guards {
        let Guard {
            character,
            patrol,
            leash,
            mood,
            suspicion,
            target,
        } = guard;
        feed!(to; character, patrol.0, patrol.1, leash.0, leash.1);
        feed!(to; mood as u8, suspicion, target);
    }
}

impl Game {
    pub fn guards(&self) -> &[Guard] {
        &self.guards
    }
}
