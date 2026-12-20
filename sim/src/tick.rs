use crate::{Cell, Material::*, World, gas, liquid, powder, reaction};

impl World {
    /// SplitMix64 finalizer on a wrapping u64 sum. Site i = y * width + x.
    /// Streams 0, 1 and 2 select row direction, side preference and corrosion.
    pub(crate) fn choice(&self, i: usize, stream: u64) -> u64 {
        let mut x = self
            .seed
            .wrapping_add(self.tick.wrapping_mul(0x9e3779b97f4a7c15))
            .wrapping_add((i as u64).wrapping_mul(0xd1b54a32d192ed03))
            .wrapping_add(stream.wrapping_mul(0x94d049bb133111eb));
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        x ^ (x >> 31)
    }

    pub(crate) fn sides(&self, i: usize) -> [isize; 2] {
        if self.choice(i, 1) & 1 == 0 {
            [-1, 1]
        } else {
            [1, -1]
        }
    }

    /// Only unlocked, in-bounds destinations are visible to rule hooks.
    pub(crate) fn neighbor(&self, i: usize, dx: isize, dy: isize) -> Option<usize> {
        let w = self.width as usize;
        let x = (i % w).checked_add_signed(dx)?;
        let y = (i / w).checked_add_signed(dy)?;
        if x >= w || y >= self.height as usize {
            return None;
        }
        let j = y * w + x;
        (!self.locked[j]).then_some(j)
    }

    pub(crate) fn pair(&mut self, i: usize, j: usize, a: Cell, b: Cell) {
        debug_assert!(!self.locked[i] && !self.locked[j] && i != j);
        self.cells[i] = a;
        self.cells[j] = b;
        self.locked[i] = true;
        self.locked[j] = true;
    }

    pub(crate) fn swap(&mut self, i: usize, j: usize) {
        self.pair(i, j, self.cells[j], self.cells[i]);
    }

    /// Advance one tick. Successful pairs lock both sites across both passes.
    /// Stationary liquids can still be displaced by powder above them.
    pub fn step(&mut self) {
        self.locked.fill(false);
        let w = self.width as usize;
        for rising in [false, true] {
            for row in 0..self.height {
                let y = if rising { row } else { self.height - 1 - row };
                let start = y as usize * w;
                let reverse = self.choice(start, 0) & 1 != 0;
                for x in 0..w {
                    let i = start + if reverse { w - 1 - x } else { x };
                    if self.locked[i] {
                        continue;
                    }
                    match (rising, self.cells[i].material) {
                        (false, Regolith) => powder::step(self, i),
                        (false, Coolant | Acid) if !reaction::react(self, i) => {
                            liquid::step(self, i)
                        }
                        (true, Steam | Plasma) => gas::step(self, i),
                        _ => {}
                    }
                }
            }
        }
        self.tick = self.tick.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vectors_and_bounds() {
        let mut w = World::new(3, 2, 42).unwrap();
        assert_eq!(w.choice(0, 1), 0x8dd26edf8a3c96e3);
        assert_eq!(w.neighbor(2, 1, 0), None);
        assert_eq!(w.neighbor(3, -1, 0), None);
        assert_eq!(w.neighbor(0, 0, -1), None);
        w.step();
        assert_eq!(w.choice(5, 2), 0x320485774562f5dd);
    }
    #[test]
    fn locked_pairs_reset() {
        let mut w = World::new(3, 1, 0).unwrap();
        w.swap(0, 1);
        assert_eq!(w.neighbor(2, -1, 0), None);
        assert_eq!(w.locked, [true, true, false]);
        w.step();
        assert_eq!(w.locked, [false; 3]);
        w.pair(1, 2, Cell::new(Alloy), Cell::new(Alloy));
        assert_eq!(w.locked, [false, true, true]);
        w.step();
        assert_eq!(w.locked, [false; 3]);
    }
}
