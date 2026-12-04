//! The 2D slice: which cells are water, rock or sand, and the dense numbering of porous cells.
//!
//! `x` runs left to right, `y` from the water surface (0) down. A cell's index is `y * w + x`.
//! Rock and sand cells are "porous": they hold pore water and microbes, and each gets a slot
//! number in row-major order so per-cell state can live in dense arrays.

use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CellKind {
    Water = 0,
    Rock = 1,
    Sand = 2,
}

const NO_SLOT: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    kinds: Vec<u8>,
    slot_of_cell: Vec<u32>,
    cell_of_slot: Vec<u32>,
}

impl Grid {
    pub fn new(w: usize, h: usize, kinds: Vec<CellKind>) -> Grid {
        assert_eq!(kinds.len(), w * h, "grid needs exactly w * h cells");
        let mut slot_of_cell = vec![NO_SLOT; w * h];
        let mut cell_of_slot = Vec::new();
        for (cell, kind) in kinds.iter().enumerate() {
            if *kind != CellKind::Water {
                slot_of_cell[cell] = cell_of_slot.len() as u32;
                cell_of_slot.push(cell as u32);
            }
        }
        let kinds = kinds.into_iter().map(|k| k as u8).collect();
        Grid { w, h, kinds, slot_of_cell, cell_of_slot }
    }

    /// Checks a grid that was read from a file: `w * h` known kinds, and the slot numbering
    /// that `Grid::new` derives from them.
    pub(crate) fn check(&self) -> Result<(), String> {
        let cells = self.w.checked_mul(self.h).ok_or("the grid is impossibly large")?;
        if self.kinds.len() != cells {
            return Err(format!("the grid has {} cells for {} x {}", self.kinds.len(), self.w, self.h));
        }
        if let Some(cell) = self.kinds.iter().position(|k| *k > CellKind::Sand as u8) {
            return Err(format!("grid cell {cell} is of unknown kind {}", self.kinds[cell]));
        }
        let kinds = self.kinds.iter().map(|k| [CellKind::Water, CellKind::Rock, CellKind::Sand][*k as usize]).collect();
        let derived = Grid::new(self.w, self.h, kinds);
        if derived.slot_of_cell != self.slot_of_cell || derived.cell_of_slot != self.cell_of_slot {
            return Err("the grid's numbering of rock and sand cells does not match its cells".into());
        }
        Ok(())
    }

    pub fn kind(&self, x: usize, y: usize) -> CellKind {
        match self.kinds[y * self.w + x] {
            0 => CellKind::Water,
            1 => CellKind::Rock,
            _ => CellKind::Sand,
        }
    }

    /// One byte per cell, row-major: 0 water, 1 rock, 2 sand.
    pub fn kinds_bytes(&self) -> &[u8] {
        &self.kinds
    }

    pub fn n_porous(&self) -> usize {
        self.cell_of_slot.len()
    }

    pub fn n_water(&self) -> usize {
        self.w * self.h - self.n_porous()
    }

    /// The porous slot of a cell, or `None` for water.
    pub fn slot(&self, x: usize, y: usize) -> Option<usize> {
        match self.slot_of_cell[y * self.w + x] {
            NO_SLOT => None,
            s => Some(s as usize),
        }
    }

    pub fn slot_xy(&self, slot: usize) -> (usize, usize) {
        let cell = self.cell_of_slot[slot] as usize;
        (cell % self.w, cell / self.w)
    }

    /// The up to four neighbours of a cell that lie inside the tank.
    pub fn neighbours(&self, x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> {
        let (w, h) = (self.w, self.h);
        [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)].into_iter().filter_map(move |(dx, dy)| {
            let (nx, ny) = (x as i64 + dx, y as i64 + dy);
            (nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h).then_some((nx as usize, ny as usize))
        })
    }

    /// Every pair of adjacent porous slots, each once: (slot, its neighbour to the right or below).
    pub fn porous_pairs(&self) -> Vec<(u32, u32)> {
        let mut pairs = Vec::new();
        for a in 0..self.n_porous() {
            let (x, y) = self.slot_xy(a);
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if nx < self.w
                    && ny < self.h
                    && let Some(b) = self.slot(nx, ny)
                {
                    pairs.push((a as u32, b as u32));
                }
            }
        }
        pairs
    }

    /// How many of the slot's four neighbours are water.
    pub fn water_faces(&self, slot: usize) -> u8 {
        let (x, y) = self.slot_xy(slot);
        self.neighbours(x, y).filter(|&(nx, ny)| self.kind(nx, ny) == CellKind::Water).count() as u8
    }

    /// Whether the cell directly above the slot is water.
    pub fn open_above(&self, slot: usize) -> bool {
        let (x, y) = self.slot_xy(slot);
        y > 0 && self.kind(x, y - 1) == CellKind::Water
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_that_does_not_fit_together_is_found_out() {
        use CellKind::*;
        let good = Grid::new(3, 2, vec![Water, Water, Water, Rock, Sand, Rock]);
        good.check().unwrap();
        let mut unknown = good.clone();
        unknown.kinds[1] = 7;
        assert!(unknown.check().unwrap_err().contains("unknown kind 7"));
        let mut short = good.clone();
        short.kinds.pop();
        assert!(short.check().unwrap_err().contains("5 cells for 3 x 2"));
        let mut renumbered = good.clone();
        renumbered.kinds[0] = Rock as u8;
        assert!(renumbered.check().unwrap_err().contains("numbering"));
    }

    #[test]
    fn slots_are_row_major_and_faces_counted() {
        // 3 x 3: bottom row sand, centre rock, rest water
        use CellKind::*;
        let g = Grid::new(3, 3, vec![Water, Water, Water, Water, Rock, Water, Sand, Sand, Sand]);
        assert_eq!(g.n_porous(), 4);
        assert_eq!(g.n_water(), 5);
        assert_eq!(g.slot(1, 1), Some(0));
        assert_eq!(g.slot(0, 2), Some(1));
        assert_eq!(g.slot_xy(3), (2, 2));
        assert_eq!(g.water_faces(0), 3);
        assert!(g.open_above(0));
        assert_eq!(g.water_faces(2), 0);
        assert!(!g.open_above(2));
    }
}
