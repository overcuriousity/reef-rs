//! The 2D slice: which cells are water, rock or sand, and the dense numbering of their slots.
//!
//! `x` runs left to right, `y` from the water surface (0) down. A cell's index is `y * w + x`.
//! Rock and sand cells are "porous": they hold pore water and microbes, and each gets a slot
//! number in row-major order so per-cell state can live in dense arrays. These slots
//! `0..n_porous` are the rock backs (the outline of the rock pieces behind and between them,
//! hidden from the viewer; called "surface" in older names) and the sand. Every rock cell has
//! two more slots: its hidden inside, and its face, the front face seen through the glass. The
//! insides follow as slots `n_porous..n_porous + n_inside`, the faces after them, each one per
//! rock cell in the order of their backs. Insides and faces have no cell face in the slice
//! (`is_hidden`): ask about their place only through `cell_of`, `is_inside`, `is_face`,
//! `inside_of`, `face_of` and `surface_of`.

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
    /// The porous (surface) slot of each inside, in order: inside `n_porous + i` belongs to
    /// slot `inside_cells[i]`.
    inside_cells: Vec<u32>,
}

/// The surface slots of the rock cells, in slot order: one inside each. Cells outside the
/// grid count as not rock, so a damaged numbering gives a wrong list, never a panic.
fn rock_slots(kinds: &[u8], cell_of_slot: &[u32]) -> Vec<u32> {
    (0..cell_of_slot.len() as u32)
        .filter(|&slot| kinds.get(cell_of_slot[slot as usize] as usize) == Some(&(CellKind::Rock as u8)))
        .collect()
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
        let kinds: Vec<u8> = kinds.into_iter().map(|k| k as u8).collect();
        let inside_cells = rock_slots(&kinds, &cell_of_slot);
        Grid { w, h, kinds, slot_of_cell, cell_of_slot, inside_cells }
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
        if derived.inside_cells != self.inside_cells {
            return Err("the grid's list of rock insides does not match its rock cells".into());
        }
        Ok(())
    }

    /// This grid with the water cells `cells` turned to rock, and for every slot of the new
    /// grid the slot of this grid it continues (`None` for a new one: the surfaces and insides
    /// of the new rock). Slots keep their order; those after a new one move up.
    pub fn with_rock_at(&self, cells: &[(usize, usize)]) -> (Grid, Vec<Option<u32>>) {
        let mut kinds: Vec<CellKind> = (0..self.w * self.h).map(|i| self.kind(i % self.w, i / self.w)).collect();
        for (x, y) in cells {
            assert!(self.kind(*x, *y) == CellKind::Water, "only water turns to rock");
            kinds[y * self.w + x] = CellKind::Rock;
        }
        let new = Grid::new(self.w, self.h, kinds);
        let map = (0..new.n_slots())
            .map(|slot| {
                let (x, y) = new.cell_of(slot);
                let old = self.slot(x, y)?;
                if new.is_inside(slot) {
                    self.inside_of(old).map(|i| i as u32)
                } else if new.is_face(slot) {
                    self.face_of(old).map(|i| i as u32)
                } else {
                    Some(old as u32)
                }
            })
            .collect();
        (new, map)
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

    /// Porous cells: the rock surface and sand slots `0..n_porous`.
    pub fn n_porous(&self) -> usize {
        self.cell_of_slot.len()
    }

    /// Rock insides, one per rock cell: slots `n_porous..n_slots`.
    pub fn n_inside(&self) -> usize {
        self.inside_cells.len()
    }

    /// Rock faces, one per rock cell: slots `n_porous + n_inside..n_slots`.
    pub fn n_face(&self) -> usize {
        self.inside_cells.len()
    }

    /// Every slot: porous cells, then rock insides, then rock faces.
    pub fn n_slots(&self) -> usize {
        self.n_porous() + self.n_inside() + self.n_face()
    }

    /// Whether a slot is a rock inside.
    pub fn is_inside(&self, slot: usize) -> bool {
        slot >= self.n_porous() && slot < self.n_porous() + self.n_inside()
    }

    /// Whether a slot is a rock face.
    pub fn is_face(&self, slot: usize) -> bool {
        slot >= self.n_porous() + self.n_inside()
    }

    /// Whether a slot has no cell face in the slice: an inside or a face.
    pub fn is_hidden(&self, slot: usize) -> bool {
        slot >= self.n_porous()
    }

    /// The cell a slot lies in; for an inside or a face, the cell of its rock back.
    pub fn cell_of(&self, slot: usize) -> (usize, usize) {
        let cell = self.cell_of_slot[self.surface_of(slot)] as usize;
        (cell % self.w, cell / self.w)
    }

    /// The inside of a rock surface slot; `None` for sand and for insides.
    pub fn inside_of(&self, slot: usize) -> Option<usize> {
        if self.is_hidden(slot) {
            return None;
        }
        self.inside_cells.binary_search(&(slot as u32)).ok().map(|i| self.n_porous() + i)
    }

    /// The face of a rock back; `None` for sand, insides and faces.
    pub fn face_of(&self, slot: usize) -> Option<usize> {
        if self.is_hidden(slot) {
            return None;
        }
        self.inside_cells.binary_search(&(slot as u32)).ok().map(|i| self.n_porous() + self.n_inside() + i)
    }

    /// The porous slot of the cell a slot lies in: itself for porous slots, the rock back for
    /// an inside or a face.
    pub fn surface_of(&self, slot: usize) -> usize {
        if self.is_face(slot) {
            self.inside_cells[slot - self.n_porous() - self.n_inside()] as usize
        } else if self.is_inside(slot) {
            self.inside_cells[slot - self.n_porous()] as usize
        } else {
            slot
        }
    }

    /// (surface, inside) of every rock cell, in slot order.
    pub fn inside_pairs(&self) -> Vec<(u32, u32)> {
        let n = self.n_porous() as u32;
        self.inside_cells.iter().enumerate().map(|(i, &surface)| (surface, n + i as u32)).collect()
    }

    /// (back, face) of every rock cell, in slot order.
    pub fn face_pairs(&self) -> Vec<(u32, u32)> {
        let n = (self.n_porous() + self.n_inside()) as u32;
        self.inside_cells.iter().enumerate().map(|(i, &back)| (back, n + i as u32)).collect()
    }

    /// (face, inside) of every rock cell, in slot order.
    pub fn face_inside_pairs(&self) -> Vec<(u32, u32)> {
        let (p, r) = (self.n_porous() as u32, self.n_inside() as u32);
        (0..r).map(|i| (p + r + i, p + i)).collect()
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

    /// The cell of a porous slot. An inside has no face of its own: this refuses it.
    pub fn slot_xy(&self, slot: usize) -> (usize, usize) {
        assert!(!self.is_hidden(slot), "slot {slot} is an inside or a face, with no cell face in the slice; use cell_of");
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

    /// Whether cell (x, y) is open water: water that no coral fills. `filled` marks, per
    /// cell, the water cells that corals fill (`coral::Occupancy::filled`); an empty slice
    /// means none. The grid itself knows no corals.
    pub fn is_open(&self, x: usize, y: usize, filled: &[bool]) -> bool {
        self.kind(x, y) == CellKind::Water && !filled.get(y * self.w + x).copied().unwrap_or(false)
    }

    /// How many of the slot's four neighbours are water; 0 for an inside or a face.
    pub fn water_faces(&self, slot: usize) -> u8 {
        self.water_faces_open(slot, &[])
    }

    /// How many of the slot's four neighbours are open water (`is_open`); 0 for an inside or a
    /// face.
    pub fn water_faces_open(&self, slot: usize, filled: &[bool]) -> u8 {
        if self.is_hidden(slot) {
            return 0;
        }
        let (x, y) = self.slot_xy(slot);
        self.neighbours(x, y).filter(|&(nx, ny)| self.is_open(nx, ny, filled)).count() as u8
    }

    /// Whether the cell directly above the slot is water; false for an inside.
    pub fn open_above(&self, slot: usize) -> bool {
        self.open_above_open(slot, &[])
    }

    /// Whether the cell directly above the slot is open water (`is_open`); false for an inside.
    pub fn open_above_open(&self, slot: usize, filled: &[bool]) -> bool {
        if self.is_hidden(slot) {
            return false;
        }
        let (x, y) = self.slot_xy(slot);
        y > 0 && self.is_open(x, y - 1, filled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_turned_to_rock_shifts_the_slots_after_it() {
        use CellKind::{Rock as R, Sand as S, Water as W};
        // W W W
        // W R W
        // S S S
        let g = Grid::new(3, 3, vec![W, W, W, W, R, W, S, S, S]);
        assert_eq!((g.n_porous(), g.n_inside()), (4, 1));
        // the cell before the rock and the one after it turn to rock
        let (new, map) = g.with_rock_at(&[(0, 1), (2, 1)]);
        assert_eq!(new.kind(0, 1), R);
        assert_eq!(new.kind(2, 1), R);
        assert_eq!((new.n_porous(), new.n_inside()), (6, 3));
        new.check().unwrap();
        // porous: new, old 0 (the rock), new, old 1 to 3 (the sand); insides: new, old 4, new;
        // faces: new, old 5, new
        assert_eq!(
            map,
            vec![None, Some(0), None, Some(1), Some(2), Some(3), None, Some(4), None, None, Some(5), None]
        );
        // every old slot is named once, in order
        let named: Vec<u32> = map.iter().flatten().copied().collect();
        assert_eq!(named, vec![0, 1, 2, 3, 4, 5]);
        // nothing to turn: the same grid, every slot its own
        let (same, map) = g.with_rock_at(&[]);
        assert_eq!(same, g);
        assert_eq!(map, (0..6).map(Some).collect::<Vec<_>>());
    }

    #[test]
    #[should_panic(expected = "only water turns to rock")]
    fn only_water_turns_to_rock() {
        use CellKind::{Sand as S, Water as W};
        Grid::new(2, 1, vec![W, S]).with_rock_at(&[(1, 0)]);
    }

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

    /// 4 x 3: water on top, rock at (1, 1) and (2, 1), sand at (3, 2).
    fn two_rocks_and_a_sand() -> Grid {
        use CellKind::*;
        #[rustfmt::skip]
        let kinds = vec![
            Water, Water, Water, Water,
            Water, Rock,  Rock,  Water,
            Water, Water, Water, Sand,
        ];
        Grid::new(4, 3, kinds)
    }

    #[test]
    fn insides_follow_the_porous_cells() {
        let g = two_rocks_and_a_sand();
        assert_eq!(g.n_porous(), 3);
        assert_eq!(g.n_inside(), 2);
        assert_eq!(g.n_slots(), 7, "porous, insides, faces");
        assert!(!g.is_inside(2) && g.is_inside(3) && g.is_inside(4) && !g.is_inside(5));
        assert_eq!(g.cell_of(3), g.cell_of(0));
        assert_eq!(g.cell_of(4), (2, 1));
        assert_eq!(g.cell_of(2), (3, 2));
        assert_eq!(g.inside_of(0), Some(3));
        assert_eq!(g.inside_of(1), Some(4));
        assert_eq!(g.inside_of(2), None, "sand has no inside");
        assert_eq!(g.inside_of(3), None, "an inside has no inside");
        assert_eq!(g.surface_of(4), 1);
        assert_eq!(g.surface_of(2), 2);
        assert_eq!(g.inside_pairs(), vec![(0, 3), (1, 4)]);
        g.check().unwrap();
    }

    #[test]
    fn an_inside_has_no_face() {
        let g = two_rocks_and_a_sand();
        assert_eq!(g.water_faces(0), 3);
        assert!(g.open_above(0));
        for inside in 3..5 {
            assert_eq!(g.water_faces(inside), 0);
            assert!(!g.open_above(inside));
        }
    }

    #[test]
    #[should_panic(expected = "use cell_of")]
    fn slot_xy_refuses_an_inside() {
        two_rocks_and_a_sand().slot_xy(3);
    }

    #[test]
    fn faces_follow_the_insides() {
        let g = two_rocks_and_a_sand();
        assert_eq!(g.n_face(), 2);
        assert!(g.is_face(5) && g.is_face(6) && !g.is_face(4) && !g.is_face(0));
        assert!(!g.is_hidden(2) && g.is_hidden(3) && g.is_hidden(5));
        assert_eq!(g.face_of(0), Some(5));
        assert_eq!(g.face_of(1), Some(6));
        assert_eq!(g.face_of(2), None, "sand has no face");
        assert_eq!(g.face_of(3), None, "an inside has no face of its own");
        assert_eq!(g.face_of(5), None, "a face has no face");
        assert_eq!(g.surface_of(5), 0);
        assert_eq!(g.surface_of(6), 1);
        assert_eq!(g.cell_of(6), (2, 1));
        assert_eq!(g.inside_of(5), None);
        assert_eq!(g.face_pairs(), vec![(0, 5), (1, 6)]);
        assert_eq!(g.face_inside_pairs(), vec![(5, 3), (6, 4)]);
        for face in 5..7 {
            assert_eq!(g.water_faces(face), 0, "a face has no neighbour in the slice");
            assert!(!g.open_above(face));
        }
    }

    #[test]
    #[should_panic(expected = "use cell_of")]
    fn slot_xy_refuses_a_face() {
        two_rocks_and_a_sand().slot_xy(5);
    }

    #[test]
    fn check_refuses_a_wrong_inside_list() {
        let good = two_rocks_and_a_sand();
        let mut short = good.clone();
        short.inside_cells.pop();
        assert!(short.check().unwrap_err().contains("insides"));
        let mut sand = good.clone();
        sand.inside_cells[1] = 2;
        assert!(sand.check().unwrap_err().contains("insides"));
    }
}
