//! What player sight adds to the picture: how strongly everyone shows, marks for
//! those the player only hears, feels or remembers, and a guess of what lies in
//! small gaps of the view. Also what the player should know to sneak: how lit
//! they are, how suspicious a guard is, and what V and L lay over the picture.
use crate::sprite::IN_VIEW;
use game::{
    CELL, Game, MAX_CHARACTERS, Mood, WIDTH,
    light::{HIDDEN, LIT, meter},
    sight::{self, FADE, Know, Mark, Sight, Sound},
};
use sim::{Material::*, World};

/// How much of a figure appears and vanishes in a tick.
const APPEAR: f32 = 0.34;
const VANISH: f32 = 0.14;
/// Ticks for which a sound stays on screen.
pub const HEARD: u32 = 54;
/// The view from which a cell is remembered.
const CLEAR: u8 = 105;
/// The longest gap that is filled in, in cells: in the open and through metal
/// and dust. Aslant they count for less, because those steps are longer.
const GAP: [u8; 2] = [14, 24];
const FAR: u8 = u8::MAX;

/// How to draw one character. Each number is from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Show {
    pub shown: f32,
    /// 0 is a mere outline.
    pub clear: f32,
    /// The mark of the last place, still and blue.
    pub ghost: f32,
    /// The warning of somebody who could notice the player.
    pub felt: f32,
    /// Where it is now may be drawn. Otherwise it stays as it was last drawn.
    pub live: bool,
}

/// Everything that lasts longer than a tick. A new game needs a new one.
#[derive(Default)]
pub struct Hints {
    shows: [Show; MAX_CHARACTERS],
    /// Nobody has to appear or vanish before the first look.
    started: bool,
    heard: Vec<(Sound, u32)>,
    /// Cells that the player has seen, and unseen ones in small gaps.
    known: Vec<bool>,
    guess: Vec<bool>,
    /// The next of eight steps in the search for gaps.
    turn: usize,
    kinds: Vec<Kind>,
    ahead: Vec<Reach>,
    back: Vec<Reach>,
    cells: Vec<u8>,
}

/// Cells until the first one of its kind in one direction.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reach {
    /// A known one, through the open.
    known: u8,
    /// A known or solid one, through the open.
    end: u8,
    /// A known one or a gap, through anything.
    through: u8,
}

const EDGE: Reach = Reach {
    known: FAR,
    end: 0,
    through: FAR,
};

impl Reach {
    /// The same from one cell farther away, with a cell of this kind between.
    fn from(self, kind: Kind) -> Self {
        let more = |v: u8| v.saturating_add(1);
        match kind {
            Kind::Known => Self {
                known: 1,
                end: 1,
                through: 1,
            },
            Kind::Open | Kind::Gap => Self {
                known: more(self.known),
                end: more(self.end),
                through: if kind == Kind::Gap {
                    1
                } else {
                    more(self.through)
                },
            },
            Kind::Solid => Self {
                known: FAR,
                end: 1,
                through: more(self.through),
            },
            Kind::Wall => EDGE.from(Kind::Solid),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Open, and the player has seen it.
    Known,
    /// Open and filled in. Only what is solid may build on it, or a dark room
    /// would fill up from its edge.
    Gap,
    Open,
    Solid,
    /// The end of the world.
    Wall,
}

impl Hints {
    /// Call after each `Sight::look`.
    pub fn after(&mut self, sight: &Sight, game: &Game) {
        self.heard.iter_mut().for_each(|h| h.1 += 1);
        self.heard.retain(|h| h.1 < HEARD);
        self.heard.extend(sight.sounds().iter().map(|s| (*s, 0)));
        self.update(sight, game);
    }

    /// Call after a look at the same tick with another setting. All of the change
    /// shows at once, nothing gets older, and nothing is heard twice.
    pub fn again(&mut self, sight: &Sight, game: &Game) {
        self.started = false;
        self.update(sight, game);
    }

    fn update(&mut self, sight: &Sight, game: &Game) {
        let first = !std::mem::replace(&mut self.started, true);
        for (show, mark) in self.shows.iter_mut().zip(sight.marks()) {
            show.after(mark, first);
        }
        let world = game.world();
        let count = world.cells().len();
        self.known.resize(count, false);
        self.guess.resize(count, false);
        for (known, &view) in self.known.iter_mut().zip(sight.view()) {
            *known |= view >= CLEAR;
        }
        self.fill(world);
        self.cells.resize(4 * count, 0);
        let cells = self.cells.as_chunks_mut::<4>().0.iter_mut();
        let cells = cells.zip(world.cells()).zip(sight.view());
        let cells = cells.zip(self.known.iter().zip(&self.guess));
        for (((to, cell), &view), (&known, &guess)) in cells {
            let solid = matches!(cell.material, Alloy | Regolith);
            let flag = |on| if on { 255 } else { 0 };
            // A glimpse is too short for the picture's memory, which fades in.
            *to = [view, flag(known || guess), 0, flag(solid)];
        }
    }

    /// Player sight was off for a while. Only the memory of places is still good.
    pub fn resume(&mut self) {
        self.shows = Default::default();
        self.heard.clear();
        self.started = false;
    }

    /// Look for unseen gaps between known places. It takes eight ticks: one looks
    /// in one of four directions, and the next one back.
    fn fill(&mut self, world: &World) {
        let (w, h) = (world.width() as usize, world.height() as usize);
        let (turn, second) = (self.turn / 2, self.turn % 2 == 1);
        self.turn = (self.turn + 1) % 8;
        // One cell more on each side is the end of the world.
        let wide = w + 2;
        // The distance in memory to the next cell: along a row, down a column,
        // and both ways aslant.
        let step = [1, wide, wide + 1, wide - 1][turn];
        if !second {
            self.kinds.clear();
            self.kinds.resize(wide * (h + 2), Kind::Wall);
            self.ahead.resize(wide * (h + 2), EDGE);
            self.back.resize(wide * (h + 2), EDGE);
            for y in 0..h {
                let row = self.kinds[wide * (y + 1) + 1..][..w].iter_mut();
                let row = row.zip(&world.cells()[y * w..]);
                let row = row.zip(&self.known[y * w..]);
                for (((kind, cell), &known), &gap) in row.zip(&self.guess[y * w..]) {
                    *kind = match cell.material {
                        Alloy | Regolith => Kind::Solid,
                        _ if known => Kind::Known,
                        _ if gap => Kind::Gap,
                        _ => Kind::Open,
                    };
                }
            }
            for y in (1..=h).rev() {
                for i in (wide * y + 1..wide * y + 1 + w).rev() {
                    self.ahead[i] = self.ahead[i + step].from(self.kinds[i + step]);
                }
            }
            return;
        }
        let [open, solid] = GAP.map(|g| if turn < 2 { g } else { g * 5 / 7 });
        let near = |a: u8, b: u8, limit: u8| a.saturating_add(b) <= limit;
        for y in 1..=h {
            for i in wide * y + 1..wide * y + 1 + w {
                let back = self.back[i - step].from(self.kinds[i - step]);
                self.back[i] = back;
                let ahead = self.ahead[i];
                let small = match self.kinds[i] {
                    Kind::Solid => near(ahead.through, back.through, solid),
                    Kind::Open => {
                        near(ahead.known, back.end, open) || near(ahead.end, back.known, open)
                    }
                    _ => false,
                };
                self.guess[(y - 1) * w + i - wide * y - 1] |= small;
            }
        }
    }

    pub fn shows(&self) -> &[Show; MAX_CHARACTERS] {
        &self.shows
    }
    /// Steps and voices from out of sight, and their age in ticks.
    pub fn heard(&self) -> &[(Sound, u32)] {
        &self.heard
    }
    /// Four bytes for each cell, for the graphics card: the view, 255 for a
    /// place that was seen or is filled in, 0, and 255 for metal and dust.
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
}

impl Show {
    fn after(&mut self, mark: &Mark, first: bool) {
        let ease = |v: &mut f32, on: bool| {
            *v = match on {
                _ if first => f32::from(u8::from(on)),
                true => (*v + APPEAR).min(1.0),
                false => (*v - VANISH).max(0.0),
            }
        };
        ease(&mut self.shown, mark.know == Know::Seen);
        ease(&mut self.felt, mark.know == Know::Felt);
        self.live = mark.know != Know::Hidden;
        if mark.know == Know::Seen {
            self.clear = f32::from(mark.detail) / 255.0;
        }
        // It comes as the figure goes.
        self.ghost = match mark.last {
            Some(_) if !self.live => {
                let left = 1.0 - f32::from(mark.age) / f32::from(FADE);
                left.max(0.0) * (1.0 - self.shown.max(self.felt))
            }
            _ => 0.0,
        };
    }
}

/// The view of a guard, in cells: the eye, then for each ray the points up to
/// which it is sure to notice the player, may do so, and sees at all.
pub struct Cone {
    pub eye: (f32, f32),
    /// 1 to the right and -1 to the left.
    way: f32,
    pub rays: Vec<[(f32, f32); 3]>,
}

/// Guards see no farther in full light.
const SIGHT: i32 = 240;
const RAYS: i32 = 96;

/// The cone of the guard who moves this character. A wall cuts it.
pub fn cone(game: &Game, character: usize) -> Option<Cone> {
    let of = |g: &game::Guard| usize::from(g.character) == character;
    let i = game.guards().iter().position(of)?;
    let (sure, vague) = game.guard_sight(i);
    let (x, y) = sight::eye(&game.characters()[character]);
    let eye = (x as f32 + 0.5, y as f32 + 0.5);
    let way = if game.guards()[i].looks_right {
        1.0
    } else {
        -1.0
    };
    let world = game.world();
    let rays = (0..=RAYS).map(|n| {
        let slope = (n as f32 / RAYS as f32 - 0.5) * 0.999;
        let long = slope.hypot(1.0);
        let (dx, dy) = (way / long, slope / long);
        let at = |far: f32| (eye.0 + dx * far, eye.1 + dy * far);
        // In quarters of a cell, so that the end at a wall is straight.
        let free = |&far: &i32| {
            let (x, y) = at(far as f32 / 4.0);
            x >= 0.0
                && y >= 0.0
                && world
                    .get(x as u32, y as u32)
                    .is_some_and(|c| !matches!(c.material, Alloy | Regolith))
        };
        let free = (1..=4 * SIGHT).take_while(free).last().unwrap_or(0);
        [sure, vague, SIGHT].map(|reach| at((4 * reach).min(free) as f32 / 4.0))
    });
    Some(Cone {
        eye,
        way,
        rays: rays.collect(),
    })
}

impl Cone {
    /// Strength of this cone at a point in cells: 3 where the guard is sure to
    /// notice the player, 2 where it may, 1 where it sees at all, or 0.
    fn zone(&self, (x, y): (f32, f32)) -> usize {
        let (dx, dy) = ((x - self.eye.0) * self.way, y - self.eye.1);
        if dx <= 0.0 || 2.0 * dy.abs() > dx {
            return 0;
        }
        let n = ((dy / dx / 0.999 + 0.5) * RAYS as f32).round() as usize;
        let ray = self.rays[n.min(RAYS as usize)];
        let far = dx.hypot(dy);
        ray.iter()
            .filter(|end| far <= (end.0 - self.eye.0).hypot(end.1 - self.eye.1) + 0.5)
            .count()
    }
}

/// How lit the player is, in a word and a colour.
pub fn lit(visible: u8) -> (&'static str, [u8; 3]) {
    match visible {
        v if v < HIDDEN => ("Hidden", [76, 140, 255]),
        v if v <= LIT => ("Dim", [255, 173, 51]),
        _ => ("Lit", [255, 247, 178]),
    }
}

/// The colour of a guard's mood, and the mark over its head.
pub fn mood(guard: &game::Guard) -> (&'static str, [u8; 3]) {
    match guard.mood {
        Mood::Calm if guard.watching => ("...", [191, 230, 191]),
        Mood::Calm => ("", [191, 230, 191]),
        Mood::Curious => ("?", [255, 173, 51]),
        Mood::Alert => ("!", [255, 56, 64]),
    }
}

/// Lay the guards' views and the light that the rules see over the parts of a
/// marks picture that are still clear. With `sight` only over what the player
/// sees, and only the views of guards in view.
pub fn overlay(game: &Game, sight: Option<&Sight>, views: bool, light: bool, pixels: &mut [u8]) {
    let world = game.world();
    let known =
        |i: usize| sight.is_none_or(|s| s.marks().get(i).is_some_and(|m| m.know == Know::Seen));
    let guards = game.guards().iter().filter(|_| views);
    let cones: Vec<_> = guards
        .filter(|g| known(usize::from(g.character)))
        .filter(|g| game.characters()[usize::from(g.character)].health != 0)
        .filter_map(|g| Some((cone(game, g.character.into())?, mood(g).1)))
        .collect();
    let width = world.width() as usize;
    let cells = pixels.as_chunks_mut::<4>().0.iter_mut().zip(world.cells());
    for (i, (pixel, cell)) in cells.enumerate() {
        let solid = matches!(cell.material, Alloy | Regolith);
        let unseen = sight.is_some_and(|s| s.view().get(i).is_none_or(|v| *v < IN_VIEW));
        if pixel[3] != 0 || solid || unseen {
            continue;
        }
        let (x, y) = (i % width, i / width);
        if light {
            let v = meter(game.light_at(2 * x as i32 + 1, 2 * y as i32 + 1));
            let bright = 90 + u16::from(v) * 165 / 255;
            let [r, g, b] = lit(v).1.map(|c| (u16::from(c) * bright / 255) as u8);
            *pixel = [r, g, b, 130];
        }
        for (cone, colour) in &cones {
            let zone = cone.zone((x as f32 + 0.5, y as f32 + 0.5));
            if zone > 0 {
                let strong = [0.05, 0.13, 0.30][zone - 1];
                over(pixel, *colour, strong);
            }
        }
    }
}

/// Put a colour over a pixel that may be partly clear.
fn over(pixel: &mut [u8; 4], colour: [u8; 3], strong: f32) {
    let below = f32::from(pixel[3]) / 255.0 * (1.0 - strong);
    let all = strong + below;
    for (old, new) in pixel.iter_mut().zip(colour) {
        *old = ((f32::from(new) * strong + f32::from(*old) * below) / all) as u8;
    }
    pixel[3] = (all * 255.0) as u8;
}

/// Has the player got out? The door is open and most of the body is past it.
pub fn out(game: &Game) -> bool {
    let (Some((door, state)), Some(player)) = (game.door(), game.characters().first()) else {
        return false;
    };
    let middle = 2 * (player.position.0.div_euclid(CELL) + WIDTH / 2);
    state.open > 0 && player.health != 0 && middle > i32::from(door.area[2])
}

/// Two rings of a step on the ground: how wide each is in cells and how strong.
pub fn rings(age: u32) -> [(f32, f32); 2] {
    [0.0, 0.22].map(|late| {
        let t = (age as f32 / HEARD as f32 * 1.3 - late).clamp(0.0, 1.0);
        let strong = if t > 0.0 { 0.75 * (1.0 - t) } else { 0.0 };
        (1.3 + 8.5 * t.sqrt(), strong)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::{
        CELL, Character, Guard, HEIGHT, Input, Loadout, items, scene::Description, sight::Mode,
    };
    use sim::{Cell, Material};

    const FLOOR: i32 = 100;

    fn paint(w: &mut World, m: Material, [left, top, right, bottom]: [i32; 4]) {
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            w.set(x as u32, y as u32, Cell::new(m)).unwrap();
        }
    }
    fn body(x: i32, loadout: Loadout) -> Character {
        Character::new((x * CELL, (FLOOR - HEIGHT) * CELL), loadout)
    }
    /// A floor, some metal, the player and guards who all look to the left.
    fn game(metal: &[[i32; 4]], you: i32, guards: &[i32]) -> Game {
        let mut world = World::new(320, 180, 1).unwrap();
        paint(&mut world, Alloy, [0, FLOOR, 320, 180]);
        metal.iter().for_each(|r| paint(&mut world, Alloy, *r));
        let mut scene = Description::new(world);
        scene.characters.push(body(you, Loadout::default()));
        for (i, &x) in guards.iter().enumerate() {
            scene.characters.push(body(x, items::GUARD));
            scene.guards.push(Guard::new(i as u8 + 1, (x, x), (x, x)));
        }
        Game::from_scene(scene)
    }
    fn look(game: &Game, ticks: usize) -> (Sight, Hints) {
        let (mut sight, mut hints) = (Sight::new(Mode::Round), Hints::default());
        for _ in 0..ticks {
            sight.look(game);
            hints.after(&sight, game);
        }
        (sight, hints)
    }

    /// The wedge behind a crate and the middle of a thick one are filled in. A
    /// room behind a wall is not, however long the player looks.
    #[test]
    fn small_gaps_are_guessed_and_rooms_stay_dark() {
        let crates = [[120, 88, 140, FLOOR], [200, 20, 206, FLOOR]];
        let game = game(&crates, 80, &[]);
        let (sight, hints) = look(&game, 40);
        let of = |x: usize, y: usize| {
            let i = y * 320 + x;
            (sight.view()[i], hints.cells()[4 * i + 1])
        };
        assert_eq!(of(150, 97), (0, 255), "behind the crate");
        assert_eq!(of(130, 94), (0, 255), "inside it");
        assert_eq!(of(100, 90), (255, 255), "in view, so also seen");
        for (x, y) in (40..99).flat_map(|y| (222..320).map(move |x| (x, y))) {
            assert_eq!(of(x, y).1, 0, "{x} {y}");
        }
        assert_eq!(of(100, 150).1, 0, "deep in the ground");
        // The four bytes: view, seen or filled in, nothing, solid.
        assert_eq!(hints.cells()[4 * (94 * 320 + 130)..][..4], [0, 255, 0, 255]);
    }

    /// A gap is not made of gaps, or a dark room would fill up from its edge.
    #[test]
    fn a_guess_does_not_grow() {
        let game = game(&[[120, 88, 140, FLOOR], [200, 20, 206, FLOOR]], 80, &[]);
        assert!(look(&game, 24).1.guess == look(&game, 200).1.guess);
    }

    #[test]
    fn figures_come_fast_go_slowly_and_leave_a_mark() {
        let mut game = game(&[], 100, &[140]);
        let (mut sight, mut hints) = look(&game, 1);
        let whole = Show {
            shown: 1.0,
            clear: 1.0,
            live: true,
            ..Show::default()
        };
        // The first look shows everybody at once.
        assert_eq!(hints.shows()[..2], [whole; 2]);
        assert_eq!(hints.shows()[2], Show::default());
        paint(game.world_mut(), Alloy, [120, 0, 122, FLOOR]);
        let mut next = || {
            sight.look(&game);
            hints.after(&sight, &game);
            hints.shows()[1]
        };
        // It stays for ten ticks after the last clear look.
        for _ in 0..9 {
            assert_eq!(next(), whole);
        }
        let mut before = whole;
        for _ in 0..8 {
            let now = next();
            assert!(!now.live && now.shown < before.shown && now.ghost > before.ghost);
            before = now;
        }
        assert_eq!((before.shown, before.felt), (0.0, 0.0));
        assert!(before.ghost > 0.95);
        // The mark fades and is gone after eight seconds.
        for _ in 0..460 {
            let now = next();
            assert!(now.ghost < before.ghost);
            before = now;
        }
        for _ in 0..20 {
            before = next();
        }
        assert_eq!(before.ghost, 0.0);
        paint(game.world_mut(), Empty, [120, 0, 122, FLOOR]);
        let mut next = || {
            sight.look(&game);
            hints.after(&sight, &game);
            hints.shows()[1].shown
        };
        assert_eq!([next(), next(), next()], [0.34, 0.68, 1.0]);
    }

    #[test]
    fn a_wall_cuts_the_view_of_a_guard() {
        let game = game(&[[120, 0, 122, FLOOR]], 40, &[200]);
        assert!(cone(&game, 0).is_none(), "the player is no guard");
        let cone = cone(&game, 1).unwrap();
        assert_eq!(cone.eye, (203.5, 90.5));
        // Level and to the left, up to the wall.
        let level = cone.rays[cone.rays.len() / 2];
        assert!((level[2].0 - 122.0).abs() < 0.3, "{level:?}");
        for [sure, vague, all] in &cone.rays {
            assert!(sure.0 >= vague.0 && vague.0 >= all.0 && all.0 >= 121.9);
        }
        // The lowest ray ends on the floor.
        let low = cone.rays.last().unwrap()[2];
        assert!((low.1 - FLOOR as f32).abs() < 0.3, "{low:?}");
    }

    /// V shows a view only where the player sees, and none of a hidden guard. L
    /// shows no light out of view.
    #[test]
    fn overlays_tell_nothing_that_is_hidden() {
        let game = game(&[[120, 0, 122, FLOOR]], 40, &[80, 200]);
        let (sight, _) = look(&game, 3);
        assert_eq!(sight.marks()[1].know, Know::Seen);
        assert_eq!(sight.marks()[2].know, Know::Hidden);
        let draw = |sight, views, light| {
            let mut pixels = vec![0; 320 * 180 * 4];
            // A mark that was there before.
            pixels[4 * (90 * 320 + 60)..][..4].fill(255);
            overlay(&game, sight, views, light, &mut pixels);
            pixels.as_chunks::<4>().0.to_vec()
        };
        let at = |picture: &[[u8; 4]], x: usize, y: usize| picture[y * 320 + x][3];
        for light in [false, true] {
            let picture = draw(Some(&sight), true, light);
            for (i, p) in picture.iter().enumerate() {
                let mark = i == 90 * 320 + 60;
                assert!(p[3] == 0 || sight.view()[i] >= IN_VIEW || mark, "{i}");
            }
            assert_eq!(picture[90 * 320 + 60], [255; 4]);
            assert!(at(&picture, 65, 90) > 0, "in front of the first guard");
            assert_eq!(at(&picture, 100, 90) > 0, light, "behind it");
            assert_eq!(at(&picture, 180, 90), 0, "in front of the hidden one");
        }
        assert!(
            at(&draw(None, true, false), 180, 90) > 0,
            "without player sight"
        );
        assert!(draw(None, false, false).iter().filter(|p| p[3] > 0).count() == 1);
    }

    #[test]
    fn the_light_has_three_words() {
        let words = [0, HIDDEN - 1, HIDDEN, LIT, LIT + 1, 255].map(|v| lit(v).0);
        assert_eq!(words, ["Hidden", "Hidden", "Dim", "Dim", "Lit", "Lit"]);
    }

    /// The recording of the dark way ends past the open door.
    #[test]
    fn the_way_out_is_past_the_open_door() {
        let text = include_str!("../../game/tests/fixtures/hall-dark.rec");
        let recording = game::record::Recording::decode(text).unwrap();
        let mut game = Game::hall(42);
        let runs = recording.runs.iter();
        for input in runs.flat_map(|(n, input)| std::iter::repeat_n(*input, *n as usize)) {
            assert!(!out(&game));
            game.step(input);
        }
        assert!(out(&game));
        assert!(!out(&Game::arena(42)));
    }

    #[test]
    fn rings_grow_and_fade() {
        let [one, two] = rings(10);
        assert!(one.0 > two.0 && rings(20)[0].0 > one.0);
        assert!(rings(20)[0].1 < one.1);
        assert!(rings(HEARD).iter().all(|r| r.1 < 0.05));
    }

    /// A step from behind the wall stays on screen for a second or so.
    #[test]
    fn what_is_heard_stays_for_a_while() {
        let mut game = game(&[[120, 0, 122, FLOOR]], 100, &[140]);
        let (mut sight, mut hints) = (Sight::new(Mode::Round), Hints::default());
        let mut most = 0;
        // Shots make the guard come and look.
        for tick in 0..240 {
            game.step(Input {
                held: if tick == 40 { Input::ATTACK } else { 0 },
                aim: (-60, 0),
            });
            sight.look(&game);
            hints.after(&sight, &game);
            most = most.max(hints.heard().len());
            assert!(hints.heard().iter().all(|(_, age)| *age < HEARD));
        }
        assert!(most > 0);
    }

    /// K while the game is paused looks at the same tick again.
    #[test]
    fn another_setting_ages_no_sound() {
        let game = game(&[[120, 0, 122, FLOOR]], 100, &[140]);
        let (mut sight, mut hints) = look(&game, 3);
        let step = Sound {
            at: (140, FLOOR),
            reach: 60,
            voice: None,
        };
        hints.heard = vec![(step, 40)];
        for mode in [Mode::Aimed, Mode::Round].repeat(20) {
            sight.set(mode);
            sight.look(&game);
            hints.again(&sight, &game);
        }
        assert_eq!(hints.heard(), [(step, 40)]);
    }
}
