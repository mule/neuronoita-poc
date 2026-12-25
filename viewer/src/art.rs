//! City art and neon signs. E4.6 fills this in.
use game::{Lamp, light};

/// Art pixels in a row.
const WIDTH: usize = 640;
/// Lamps no thicker than this are filled.
const THIN: i32 = 4;

/// Paint the lamps that shine over a clear picture of 640×360 art pixels. Red,
/// green and blue are the colour of the tube. Any alpha above 0 makes it shine,
/// and 255 gives off all of that colour's light.
///
/// Until E4.6 brings the letters, large signs are plain frames. Either way a
/// lamp gives off as much light as in the rules.
pub fn signs(lamps: &[Lamp], picture: &mut [[u8; 4]]) {
    let height = picture.len() / WIDTH;
    for lamp in lamps {
        let [left, top, right, bottom] = lamp.area.map(i32::from);
        let thin = (right - left).min(bottom - top) <= THIN;
        let tube: Vec<_> = (top..bottom)
            .flat_map(|y| (left..right).map(move |x| (x, y)))
            .filter(|&(x, y)| thin || x == left || x == right - 1 || y == top || y == bottom - 1)
            .filter(|&(x, y)| (0..WIDTH as i32).contains(&x) && (0..height as i32).contains(&y))
            .collect();
        if lamp.power == 0 {
            continue;
        }
        let whole = light::power(lamp.colour, tube.len() as u32, 100).max(1);
        let alpha = (f64::from(lamp.power) / f64::from(whole) * 255.0).round();
        let [r, g, b] = lamp.colour;
        for (x, y) in tube {
            picture[y as usize * WIDTH + x as usize] = [r, g, b, alpha.clamp(1.0, 255.0) as u8];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game::Game;

    fn painted(lamps: &[Lamp]) -> Vec<[u8; 4]> {
        let mut picture = vec![[0; 4]; WIDTH * 360];
        signs(lamps, &mut picture);
        picture
    }

    #[test]
    fn every_lamp_of_the_arena_gives_the_light_that_the_rules_say() {
        for lamp in Game::arena(42).lamps() {
            let picture = painted(&[*lamp]);
            let [left, top, right, bottom] = lamp.area.map(|v| v as usize);
            let mut light = 0.0;
            for (i, [r, g, b, a]) in picture.into_iter().enumerate() {
                if a != 0 {
                    let (x, y) = (i % WIDTH, i / WIDTH);
                    assert!((left..right).contains(&x) && (top..bottom).contains(&y));
                    assert_eq!([r, g, b], lamp.colour);
                    light += f64::from(light::power(lamp.colour, 1000, 100)) / 1000.0
                        * f64::from(a)
                        / 255.0;
                }
            }
            let want = f64::from(lamp.power);
            assert!((light - want).abs() < 0.02 * want, "{lamp:?} {light}");
        }
    }

    #[test]
    fn large_lamps_are_frames_and_odd_ones_do_not_panic() {
        let lamp = |area, power| Lamp {
            id: 0,
            area,
            colour: [255, 0, 0],
            power,
            caged: false,
        };
        let count = |lamp| painted(&[lamp]).iter().filter(|p| p[3] != 0).count();
        assert_eq!(count(lamp([10, 10, 30, 20], 1 << 20)), 56);
        assert_eq!(count(lamp([10, 10, 30, 12], 1 << 20)), 40);
        assert_eq!(count(lamp([630, 350, 700, 351], u32::MAX)), 10);
        assert_eq!(count(lamp([-5, -5, 1, 1], 1 << 20)), 1);
        assert_eq!(count(lamp([9, 9, 9, 9], 1)), 0);
        assert_eq!(count(lamp([10, 10, 30, 20], 0)), 0);
        assert!(painted(&[]).iter().all(|p| *p == [0; 4]));
    }
}
