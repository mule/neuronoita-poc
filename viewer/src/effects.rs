//! Sparks, smoke and rain. They read the game and never change it. E4.6 fills
//! this in.
use game::Game;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A lit square, for sparks and drops.
    Spark,
    /// A round spot that fades outwards, for flames.
    Glow,
    /// Shines on what is around it, but is not seen itself.
    Light,
    /// Lit by the room instead of shining. The number from 0 to 1 picks its
    /// shape.
    Smoke(f32),
}

/// One particle, in art pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub kind: Kind,
    pub at: (f32, f32),
    /// Half its width.
    pub half: f32,
    /// Red, green, blue and strength. Above 1 it also glows.
    pub colour: [f32; 4],
}

#[derive(Default)]
pub struct Effects {
    dots: Vec<Dot>,
}

impl Effects {
    /// Call right before `Game::step`.
    pub fn before(&mut self, _game: &Game) {}
    /// Call right after `Game::step`.
    pub fn after(&mut self, _game: &Game) {}
    pub fn dots(&self) -> &[Dot] {
        &self.dots
    }
}
