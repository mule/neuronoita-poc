//! Scripted players for the dark level. They show that each way through can be
//! finished, and their inputs are the recordings in `fixtures`.
use game::{CELL, Game, Input, Mood};
use sim::Material::Empty;

/// Positions are left edges and points in half cells, as in `scene::hall`.
#[derive(Clone, Copy)]
pub enum Do {
    Run(i32),
    /// Run, and jump once at the start.
    Leap(i32),
    /// Jump straight up and let go.
    Hop,
    Wait(u32),
    When(fn(&Game) -> bool),
    /// At a point, or ahead again at (0, 0).
    Aim(i32, i32),
    /// Press for one tick.
    Tap(u16),
    /// Crouch from here on, or stand up.
    Low(bool),
}
use Do::*;

pub struct Bot<'a> {
    plan: &'a [Do],
    pub at: usize,
    spent: u32,
    aim: (i32, i32),
    /// Where the mouse is. It eases to the mark like a hand.
    hand: (i32, i32),
    low: bool,
}

/// Left edge and feet of a character, in half cells.
pub fn place(game: &Game, i: usize) -> (i32, i32) {
    let c = &game.characters()[i];
    (
        c.position.0.div_euclid(CELL) * 2,
        (c.position.1.div_euclid(CELL) + c.height()) * 2,
    )
}

impl<'a> Bot<'a> {
    pub fn new(plan: &'a [Do]) -> Self {
        Self {
            plan,
            at: 0,
            spent: 0,
            aim: (0, 0),
            hand: (90, 0),
            low: false,
        }
    }
    pub fn done(&self) -> bool {
        self.at >= self.plan.len()
    }
    pub fn next(&mut self, game: &Game) -> Input {
        let (x, feet) = place(game, 0);
        let mut held = 0;
        while let Some(step) = self.plan.get(self.at) {
            self.spent += 1;
            let side = |to: i32| if to > x { Input::RIGHT } else { Input::LEFT };
            let near = |to: i32| (to - x).abs() <= 3;
            let busy = match *step {
                Run(to) => (!near(to)).then(|| side(to)),
                Leap(to) => {
                    (!near(to)).then(|| side(to) | if self.spent < 8 { Input::JUMP } else { 0 })
                }
                Hop => (self.spent < 8).then_some(Input::JUMP),
                Wait(n) => (self.spent <= n).then_some(0),
                When(ready) => (!ready(game)).then_some(0),
                Aim(x, y) => {
                    self.aim = (x, y);
                    None
                }
                Low(on) => {
                    self.low = on;
                    None
                }
                Tap(bit) => (self.spent == 1).then_some(bit),
            };
            if let Some(keys) = busy {
                held = keys;
                break;
            }
            self.at += 1;
            self.spent = 0;
        }
        let ahead = self.aim == (0, 0);
        let want = if !ahead {
            let tall = game.characters()[0].height();
            (self.aim.0 - x - 6, self.aim.1 - feet + tall)
        } else if held & Input::LEFT != 0 {
            (-90, -8)
        } else if held & Input::RIGHT != 0 {
            (90, -8)
        } else {
            (self.hand.0, -8)
        };
        held |= if self.low { Input::DOWN } else { 0 };
        self.hand.0 += (want.0 - self.hand.0) * 3 / 8;
        self.hand.1 += (want.1 - self.hand.1) * 3 / 8;
        Input {
            held,
            aim: ((self.hand.0 / 2) as i16, (self.hand.1 / 2) as i16),
        }
    }
}

/// Aim ahead again.
const AHEAD: Do = Aim(0, 0);
const CUT: Do = Tap(Input::ATTACK);
const SHOOT: Do = Tap(Input::ATTACK);
const SWAP: Do = Tap(Input::SWAP);

fn first_leaves(g: &Game) -> bool {
    g.characters()[1].facing_right && place(g, 1).0 > 246
}
fn first_away(g: &Game) -> bool {
    g.characters()[1].facing_right && g.guards()[0].mood == Mood::Calm
}
/// All the dust has come down, and the lamp is buried.
fn hall_dark(g: &Game) -> bool {
    let open = |i: u32| g.world().get(212 + i % 20, 66 + i / 20).unwrap().material == Empty;
    (0..600).all(open) && g.light_at(490, 306) < 1500
}
fn second_calm(g: &Game) -> bool {
    g.guards()[1].mood == Mood::Calm && !g.characters()[2].facing_right
}
fn second_home(g: &Game) -> bool {
    second_calm(g) && (place(g, 2).0 - 528).abs() <= 6
}
fn door_open(g: &Game) -> bool {
    g.door().is_some_and(|(_, state)| state.open >= 32)
}

/// Down the hatch, past the dust with the torch, over the hatch in the shaft.
const BASEMENT: &[Do] = &[
    Run(92),
    Wait(50),
    Tap(Input::TORCH),
    Wait(20),
    Run(160),
    Leap(182),
    Run(226),
    Tap(Input::TORCH),
    Run(292),
    Leap(342),
    Wait(20),
];
/// Behind the low crate until the guard turns, then up to its back.
const GALLERY: &[Do] = &[
    Run(70),
    When(first_away),
    Leap(108),
    Low(true),
    SWAP,
    Run(180),
    When(first_leaves),
    Low(false),
    Leap(222),
    Low(true),
    Run(262),
    CUT,
    Wait(30),
    SWAP,
    Low(false),
    Run(342),
    Wait(40),
];
/// Shoot the vault's tray, so that light falls on the eye, and leave.
const VAULT: &[Do] = &[
    AHEAD,
    Run(598),
    Aim(604, 220),
    Wait(25),
    SHOOT,
    Wait(14),
    SHOOT,
    Wait(14),
    AHEAD,
    Run(584),
    When(door_open),
    Run(620),
    Wait(60),
];
/// Under the wall, bury the lamp, climb over the second guard.
const HALL: &[Do] = &[
    Low(true),
    Run(376),
    Aim(445, 126),
    Wait(20),
    SHOOT,
    Wait(20),
    SHOOT,
    When(hall_dark),
    Wait(30),
    When(second_calm),
    AHEAD,
    SWAP,
    Run(436),
    Wait(10),
    Low(false),
    Leap(492),
    Low(true),
    Run(500),
    Wait(10),
    Run(548),
    Aim(500, 308),
    Wait(24),
    CUT,
    Wait(36),
    SWAP,
    Low(false),
    Wait(10),
];
/// Through the hatch and the crawlway below the lit hall, up behind the guard.
const UNDER: &[Do] = &[
    Low(true),
    SWAP,
    Run(320),
    Wait(20),
    Run(540),
    // It may have come to look at the shaft. Then wait below it.
    When(second_home),
    Run(559),
    Low(false),
    Aim(500, 300),
    Wait(24),
    Hop,
    CUT,
    Wait(50),
    SWAP,
    AHEAD,
    Leap(598),
];

pub fn dark_way() -> Vec<Do> {
    [BASEMENT, HALL, VAULT].concat()
}
pub fn gallery_way() -> Vec<Do> {
    [GALLERY, HALL, VAULT].concat()
}
pub fn crawlway() -> Vec<Do> {
    [BASEMENT, UNDER, VAULT].concat()
}
/// Walk upright into the hall. With its lamp on that goes as badly as it should.
pub const MISTAKE: &[Do] = &[Low(true), Run(378), Low(false), Run(424), Wait(150)];
