use crate::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Free,
    Locked,
    VacatedByFall,
}

/// A sealed rectangular grid. Coordinates start at the upper left.
///
/// ```
/// use sim::{World,Cell,Material};
/// let mut world = World::new(4, 3, 42).unwrap();
/// world.set(1, 2, Cell::new(Material::Alloy)).unwrap();
/// world.step();
/// assert_eq!(world.cells()[9].material, Material::Alloy);
/// ```
pub struct World {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) seed: u64,
    pub(crate) tick: u64,
    pub(crate) cells: Vec<Cell>,
    pub(crate) marks: Vec<Mark>,
}

impl World {
    /// Returns None for an empty grid, size overflow or failed reservation.
    pub fn new(width: u32, height: u32, seed: u64) -> Option<Self> {
        let len = (width as usize).checked_mul(height as usize)?;
        if len == 0 {
            return None;
        }
        let mut cells = Vec::new();
        let mut marks = Vec::new();
        cells.try_reserve_exact(len).ok()?;
        marks.try_reserve_exact(len).ok()?;
        cells.resize(len, Cell::default());
        marks.resize(len, Mark::Free);
        Some(Self {
            width,
            height,
            seed,
            tick: 0,
            cells,
            marks,
        })
    }
    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn seed(&self) -> u64 {
        self.seed
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    fn index(&self, x: u32, y: u32) -> Option<usize> {
        (x < self.width && y < self.height).then(|| y as usize * self.width as usize + x as usize)
    }
    pub fn get(&self, x: u32, y: u32) -> Option<Cell> {
        Some(self.cells[self.index(x, y)?])
    }
    /// Replace a cell and return its previous contents, or None outside the grid.
    pub fn set(&mut self, x: u32, y: u32, cell: Cell) -> Option<Cell> {
        let i = self.index(x, y)?;
        Some(std::mem::replace(&mut self.cells[i], cell))
    }
}

#[test]
fn sealed_grid() {
    use crate::Material;
    for (w, h) in [(0, 2), (1, 0), (u32::MAX, u32::MAX)] {
        assert!(World::new(w, h, 0).is_none());
    }
    for (w, h) in [(1, 1), (3, 2), (1, 7), (9, 1)] {
        let mut world = World::new(w, h, 3).unwrap();
        let wall = Cell::new(Material::Alloy);
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            world.set(x, y, wall).unwrap();
            assert_eq!(world.cells()[(y * w + x) as usize], wall);
        }
        assert_eq!(world.set(w, 0, wall), None);
        assert_eq!(world.get(0, h), None);
        world.step();
        assert_eq!(world.get(w - 1, h - 1), Some(wall));
        assert_eq!(world.tick(), 1);
    }
}
