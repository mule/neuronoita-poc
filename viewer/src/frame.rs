//! E2.2 (#14) implements pixel conversion and window coordinates.
use sim::World;

/// Write row-major opaque RGBA8 pixels, returning the required byte count
/// as an error if the buffer length differs.
pub fn rgba(_world: &World, _pixels: &mut [u8]) -> Result<(), usize> {
    todo!("E2.2")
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
    pub fn fit(_world: &World, _width: f32, _height: f32) -> Self {
        todo!("E2.2")
    }

    /// Map a window point to a cell. The left and top edges are inside the
    /// image. The right and bottom edges are outside. Return `None` for
    /// points on the bars or anywhere outside the image.
    pub fn cell(&self, _world: &World, _x: f32, _y: f32) -> Option<(u32, u32)> {
        todo!("E2.2")
    }
}
