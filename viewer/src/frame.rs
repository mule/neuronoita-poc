//! Pixel conversion and window coordinates.
use sim::World;

// Browser palette in sim::Material ID order. Empty space has no grain.
const COLOURS: [[[u8; 4]; 8]; 7] = [
    [[18, 20, 24, 255]; 8],
    shades([75, 85, 99]),    // Alloy
    shades([168, 162, 158]), // Regolith
    shades([14, 165, 233]),  // Coolant
    shades([249, 115, 22]),  // Plasma
    shades([132, 204, 22]),  // Acid
    shades([203, 213, 225]), // Steam
];

const fn shades([r, g, b]: [u8; 3]) -> [[u8; 4]; 8] {
    let mut colours = [[0; 4]; 8];
    let mut i = 0;
    while i < colours.len() {
        let offset = i as i8 - 4;
        colours[i] = [
            r.saturating_add_signed(offset),
            g.saturating_add_signed(offset),
            b.saturating_add_signed(offset),
            255,
        ];
        i += 1;
    }
    colours
}

/// Write row-major opaque RGBA8 pixels, returning the required byte count
/// as an error if the buffer length differs.
pub fn rgba(world: &World, pixels: &mut [u8]) -> Result<(), usize> {
    let required = world.cells().len() * 4;
    if pixels.len() != required {
        return Err(required);
    }

    let (pixels, _) = pixels.as_chunks_mut::<4>();
    for (i, (cell, pixel)) in world.cells().iter().zip(pixels).enumerate() {
        // Use the high three bits of a multiplicative hash for fixed grain (-4..=3).
        let shade = (i as u32).wrapping_mul(0x9e37_79b9) >> 29;
        *pixel = COLOURS[cell.material as usize][shade as usize];
    }
    Ok(())
}

/// Centred destination rectangle in window pixels, excluding bars.
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Viewport {
    /// Centre the largest image that fits the window without changing its shape.
    /// Use the same scale on both axes, `min(width / world_width, height / world_height)`,
    /// without rounding to whole pixels. Leave equal bars on opposite sides as needed.
    pub fn fit(world: &World, width: f32, height: f32) -> Self {
        let cols = f64::from(world.width());
        let rows = f64::from(world.height());
        let scale = (f64::from(width) / cols).min(f64::from(height) / rows);
        let image_width = (cols * scale) as f32;
        let image_height = (rows * scale) as f32;
        Self {
            x: (width - image_width) / 2.0,
            y: (height - image_height) / 2.0,
            width: image_width,
            height: image_height,
        }
    }

    /// Map a window point to a cell. The left and top edges are inside the
    /// image. The right and bottom edges are outside. Return `None` for
    /// points on the bars or anywhere outside the image.
    pub fn cell(&self, world: &World, x: f32, y: f32) -> Option<(u32, u32)> {
        if !(self.x..self.x + self.width).contains(&x)
            || !(self.y..self.y + self.height).contains(&y)
        {
            return None;
        }
        let index = |point: f32, start: f32, extent: f32, count: u32| {
            let offset = f64::from(point) - f64::from(start);
            (offset * f64::from(count) / f64::from(extent)) as u32
        };
        Some((
            index(x, self.x, self.width, world.width()),
            index(y, self.y, self.height, world.height()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::{Cell, Material::*, digest};

    #[test]
    fn opaque_sketch_colours_follow_rows_and_grain_stays_fixed() {
        let mut world = World::new(4, 2, 42).unwrap();
        let rows = [
            [Empty, Alloy, Regolith, Coolant],
            [Plasma, Acid, Steam, Plasma],
        ];
        for (y, row) in rows.into_iter().enumerate() {
            for (x, material) in row.into_iter().enumerate() {
                world.set(x as u32, y as u32, Cell::new(material)).unwrap();
            }
        }
        let before = digest(&world);
        let mut pixels = [0; 32];
        rgba(&world, &mut pixels).unwrap();
        let expected = [
            [18, 20, 24],
            [75, 85, 99],
            [168, 162, 158],
            [14, 165, 233],
            [249, 115, 22],
            [132, 204, 22],
            [203, 213, 225],
            [249, 115, 22],
        ];
        let (colours, _) = pixels.as_chunks::<4>();
        for (pixel, rgb) in colours.iter().zip(expected) {
            assert_eq!(pixel[3], 255);
            for (&channel, base) in pixel.iter().zip(rgb) {
                assert!(channel.abs_diff(base) <= 4);
            }
        }
        assert_ne!(pixels[16..20], pixels[28..32]);
        let first = pixels;
        pixels.fill(0);
        rgba(&world, &mut pixels).unwrap();
        assert_eq!(pixels, first);
        assert_eq!(digest(&world), before);
    }

    #[test]
    fn stationary_grain_survives_a_tick() {
        let mut world = World::new(4, 1, 42).unwrap();
        for x in 0..world.width() {
            world.set(x, 0, Cell::new(Alloy)).unwrap();
        }
        let mut before = [0; 16];
        let mut after = [0; 16];
        rgba(&world, &mut before).unwrap();
        world.step();
        rgba(&world, &mut after).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn wrong_length_leaves_buffer_untouched() {
        let world = World::new(4, 2, 42).unwrap();
        let mut pixels = [7; 33];
        for len in [31, 33] {
            assert_eq!(rgba(&world, &mut pixels[..len]), Err(32));
            assert_eq!(pixels, [7; 33]);
        }
    }

    #[test]
    fn centred_fractional_views_have_half_open_edges() {
        let world = World::new(4, 2, 42).unwrap();
        for (w, h, x, y, scale) in [
            (12., 5., 1., 0., 2.5),
            (13., 5., 1.5, 0., 2.5),
            (10., 8., 0., 1.5, 2.5),
            (1., 1., 0., 0.25, 0.25),
        ] {
            let view = Viewport::fit(&world, w, h);
            assert_eq!((view.x, view.y), (x, y));
            assert_eq!((view.width, view.height), (4. * scale, 2. * scale));
            let right = x + view.width;
            let bottom = y + view.height;
            let cell = |px, py| view.cell(&world, px, py);
            assert_eq!(cell(x, y), Some((0, 0)));
            assert_eq!(cell(right.next_down(), y), Some((3, 0)));
            assert_eq!(cell(x, bottom.next_down()), Some((0, 1)));
            assert_eq!(cell(right.next_down(), bottom.next_down()), Some((3, 1)));
            assert_eq!(cell(x + scale, y + scale), Some((1, 1)));
            assert_eq!(cell(x.next_down(), y), None);
            assert_eq!(cell(x, y.next_down()), None);
            assert_eq!(cell(right, y), None);
            assert_eq!(cell(x, bottom), None);
        }
    }
}
