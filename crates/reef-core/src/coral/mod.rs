//! Corals: where they stand, what they are made of, and their records.
//!
//! Corals live on the fine grid (cells of 3 mm) on top of a layer's environment grid. The
//! environment grid never changes for them: a coral cell is a mark in `Occupancy`, and only
//! water can hold one. No coral cell has a slot.

pub mod species;

use serde::{Deserialize, Serialize};

use crate::config::{FINE, HEIGHT_FINE, Layer, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::inventory::{Elements, biomass_elements};
use crate::light::Opaque;
use crate::net::Net;
pub use species::{BodyPlan, SpeciesDef};

/// What a fine cell holds besides the water of its environment cell.
pub const FREE: u8 = 0;
/// Skeleton of a living stony coral, with tissue where it touches water.
pub const CORAL: u8 = 3;
/// A soft coral's stalk.
pub const SOFT: u8 = 4;
/// Skeleton of a dead stony coral.
pub const DEAD: u8 = 5;

/// What stands in the water of one layer, on fine cells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Occupancy {
    pub w: usize,
    pub h: usize,
    kind: Vec<u8>,
}

impl Occupancy {
    /// Nothing anywhere, on `w` by `h` fine cells.
    pub fn new(w: usize, h: usize) -> Occupancy {
        Occupancy { w, h, kind: vec![FREE; w * h] }
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.kind[y * self.w + x]
    }

    /// Marks the fine cell (x, y). `grid` is the layer's environment grid: coral stands in
    /// water only.
    pub fn set(&mut self, grid: &Grid, x: usize, y: usize, kind: u8) {
        assert!(grid.kind(x / FINE, y / FINE) == CellKind::Water, "coral stands in water only");
        self.kind[y * self.w + x] = kind;
    }

    /// Whether the environment cell (ex, ey) is filled: at least 2 of its 4 fine cells are
    /// taken.
    pub fn filled(&self, ex: usize, ey: usize) -> bool {
        let mut taken = 0;
        for dy in 0..FINE {
            for dx in 0..FINE {
                taken += usize::from(self.get(ex * FINE + dx, ey * FINE + dy) != FREE);
            }
        }
        taken >= 2
    }

    /// Whether no fine cell is taken.
    pub fn is_empty(&self) -> bool {
        self.kind.iter().all(|k| *k == FREE)
    }
}

/// A layer as corals see it: the environment grid and what stands in its water, on fine cells.
#[derive(Clone, Copy)]
pub struct Fine<'a> {
    pub grid: &'a Grid,
    pub occ: &'a Occupancy,
}

impl Fine<'_> {
    fn env(&self, x: usize, y: usize) -> CellKind {
        self.grid.kind(x / FINE, y / FINE)
    }

    /// Open water: the environment cell is water and nothing stands in the fine cell.
    pub fn is_water(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Water && self.occ.get(x, y) == FREE
    }

    pub fn is_rock(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Rock
    }

    pub fn is_sand(&self, x: usize, y: usize) -> bool {
        self.env(x, y) == CellKind::Sand
    }

    pub fn in_bounds(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.occ.w && (y as usize) < self.occ.h
    }
}

impl Opaque for Fine<'_> {
    fn w(&self) -> usize {
        self.occ.w
    }
    fn h(&self) -> usize {
        self.occ.h
    }
    fn solid(&self, x: usize, y: usize) -> bool {
        !self.is_water(x, y)
    }
}

/// One fine cell of a colony. Tissue in mol C; zero for a cell that touches no water.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoralCell {
    pub x: u16,
    pub y: u16,
    pub host_c: f64,
    pub sym_c: f64,
    /// How far the polyps are out, 0 to 1.
    pub ext: f32,
    /// What is left of the last touch, 0 to 1.
    pub touch: f32,
    pub stress: f32,
    /// The light of the last day or so, µmol photons per m² per s.
    pub light_mean: f32,
    pub pulse: f32,
}

/// The growing end of a branch. Position in fine cells; the angle in radians, 0 = straight up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tip {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub since_fork: f32,
    pub live: bool,
}

/// A soft coral's stalk: its left fine cell, the fine row it stands on, and its height in rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stalk {
    pub x: u16,
    pub base_y: u16,
    pub height: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colony {
    pub id: u32,
    /// Index into `Corals::species`.
    pub species: u16,
    /// Index into the species' colour forms.
    pub form: u8,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub layer: Layer,
    pub net: Net,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    /// How deep the colony reaches into its layer, m.
    pub depth_m: f64,
    /// Stored carbohydrate, mol C.
    pub reserve_c: f64,
    /// Skeleton, mol CaCO3.
    pub skeleton_mol: f64,
    pub alive: bool,
}

/// Every coral of a tank, and the species they are of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    /// Set when a shape changed and the flow has not followed yet.
    pub flow_stale: bool,
    /// What stands in each layer's water; the index is `Layer as usize`.
    pub occ: [Occupancy; 2],
}

impl Corals {
    /// The built-in species and no colony, for a tank of this size.
    pub fn new(cfg: &WorldConfig) -> Corals {
        let (w, h) = (cfg.length_cells * FINE, HEIGHT_FINE);
        Corals {
            species: species::built_in(),
            colonies: Vec::new(),
            next_id: 1,
            flow_stale: false,
            occ: [Occupancy::new(w, h), Occupancy::new(w, h)],
        }
    }

    /// The layer `layer` as corals see it.
    pub fn fine<'a>(&'a self, layer: Layer, grid: &'a Grid) -> Fine<'a> {
        Fine { grid, occ: &self.occ[layer as usize] }
    }

    /// The matter in all colonies: tissue (host and symbionts) as biomass, the reserve as
    /// carbohydrate (CH2O), the skeleton as CaCO3. A dead colony's skeleton still counts.
    pub fn elements(&self) -> Elements {
        let mut e = Elements::default();
        for c in &self.colonies {
            let tissue: f64 = c.cells.iter().map(|cell| cell.host_c + cell.sym_c).sum();
            e.add(biomass_elements().scaled(tissue));
            e.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(c.reserve_c));
            e.add(Elements { c: 1.0, o: 3.0, ca: 1.0, ..Elements::default() }.scaled(c.skeleton_mol));
        }
        e
    }

    /// Checks the records against the layers (`grids[Layer as usize]`): every colony cell is
    /// marked in its layer as its body plan says (`CORAL` or `SOFT`; `DEAD` in a dead stony
    /// colony); every marked fine cell belongs to exactly one colony; none lies in rock or
    /// sand; species and forms exist; every amount is finite and not negative. Names the
    /// first fault.
    pub fn check(&self, grids: [&Grid; 2]) -> Result<(), String> {
        for def in &self.species {
            def.validate().map_err(|e| format!("coral species {}: {e}", def.name))?;
        }
        for (l, (occ, grid)) in self.occ.iter().zip(grids).enumerate() {
            if (occ.w, occ.h) != (grid.w * FINE, grid.h * FINE) || occ.kind.len() != occ.w * occ.h {
                return Err(format!("the coral cells of layer {l} do not fit its grid"));
            }
            for (i, kind) in occ.kind.iter().enumerate() {
                let (x, y) = (i % occ.w, i / occ.w);
                if ![FREE, CORAL, SOFT, DEAD].contains(kind) {
                    return Err(format!("fine cell ({x}, {y}) of layer {l} holds the unknown kind {kind}"));
                }
                if *kind != FREE && grid.kind(x / FINE, y / FINE) != CellKind::Water {
                    return Err(format!("a coral cell lies inside rock or sand at ({x}, {y}) of layer {l}"));
                }
            }
        }
        // how many colonies claim each fine cell
        let mut claims: [Vec<u8>; 2] = [vec![0; self.occ[0].kind.len()], vec![0; self.occ[1].kind.len()]];
        let mut ids = std::collections::HashSet::new();
        for c in &self.colonies {
            let id = c.id;
            if !ids.insert(id) || id >= self.next_id {
                return Err(format!("colony {id} has an id that is taken or was never given"));
            }
            let Some(def) = self.species.get(c.species as usize) else {
                return Err(format!("colony {id} is of species {} which does not exist", c.species));
            };
            if c.form as usize >= def.forms.len() {
                return Err(format!("colony {id} has colour form {} which {} does not have", c.form, def.name));
            }
            let amounts = [("depth", c.depth_m), ("reserve", c.reserve_c), ("skeleton", c.skeleton_mol)];
            if let Some((what, v)) = amounts.iter().find(|(_, v)| !v.is_finite() || *v < 0.0) {
                return Err(format!("colony {id}: its {what} is {v}"));
            }
            let want = match (def.plan, c.alive) {
                (BodyPlan::StonyBranching, true) => CORAL,
                (BodyPlan::StonyBranching, false) => DEAD,
                (BodyPlan::SoftStalked, _) => SOFT,
            };
            let occ = &self.occ[c.layer as usize];
            for cell in &c.cells {
                let (x, y) = (cell.x as usize, cell.y as usize);
                if x >= occ.w || y >= occ.h {
                    return Err(format!("colony {id} has a cell outside the tank at ({x}, {y})"));
                }
                if occ.get(x, y) != want {
                    return Err(format!(
                        "colony {id}'s cell ({x}, {y}) is marked {} in its layer, not {want}",
                        occ.get(x, y)
                    ));
                }
                let claim = &mut claims[c.layer as usize][y * occ.w + x];
                if *claim > 0 {
                    return Err(format!("the coral cell ({x}, {y}) is claimed twice (colony {id})"));
                }
                *claim = 1;
                let tissue = [cell.host_c, cell.sym_c];
                let state = [cell.ext, cell.touch, cell.stress, cell.light_mean, cell.pulse];
                if tissue.iter().any(|v| !v.is_finite() || *v < 0.0) || state.iter().any(|v| !v.is_finite()) {
                    return Err(format!("colony {id}'s cell ({x}, {y}) holds an amount that is not a quantity"));
                }
            }
            if c.tips.iter().any(|t| ![t.x, t.y, t.angle, t.since_fork].iter().all(|v| v.is_finite())) {
                return Err(format!("colony {id} has a tip that is not finite"));
            }
            let weights = c.net.w1.iter().flatten().chain(&c.net.b1).chain(c.net.w2.iter().flatten()).chain(&c.net.b2);
            if weights.into_iter().any(|v| !v.is_finite()) {
                return Err(format!("colony {id}'s network has a weight that is not finite"));
            }
        }
        for (l, occ) in self.occ.iter().enumerate() {
            if let Some(i) = (0..occ.kind.len()).find(|i| occ.kind[*i] != FREE && claims[l][*i] == 0) {
                return Err(format!("the coral cell ({}, {}) of layer {l} belongs to no colony", i % occ.w, i / occ.w));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;

    /// A colony of species 0 (stony) with no cells and no matter, for tests to fill.
    pub(crate) fn bare_colony(corals: &mut Corals, layer: Layer) -> Colony {
        let id = corals.next_id;
        corals.next_id += 1;
        Colony {
            id,
            species: 0,
            form: 0,
            parent: None,
            born_step: 0,
            layer,
            net: Net::flat([0.0; crate::net::N_OUT]),
            cells: Vec::new(),
            tips: Vec::new(),
            stalks: Vec::new(),
            depth_m: 0.03,
            reserve_c: 0.0,
            skeleton_mol: 0.0,
            alive: true,
        }
    }

    /// A cell at (x, y) with the given tissue and everything else at rest.
    pub(crate) fn cell(x: usize, y: usize, host_c: f64, sym_c: f64) -> CoralCell {
        CoralCell {
            x: x as u16,
            y: y as u16,
            host_c,
            sym_c,
            ext: 0.0,
            touch: 0.0,
            stress: 0.0,
            light_mean: 0.0,
            pulse: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::{bare_colony, cell};
    use super::*;
    use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
    use crate::testutil::small_world;

    /// The small test world's two grids and an empty set of corals, with a free water cell of
    /// the slice (in fine cells) that has rock or sand somewhere in the tank to test against.
    fn stage() -> (Grid, Grid, Corals) {
        let w = small_world(3);
        (w.grid.clone(), w.front.clone(), Corals::new(&w.cfg))
    }

    /// The first fine cell of the first environment cell of `kind`.
    fn first(grid: &Grid, kind: CellKind) -> (usize, usize) {
        let i = (0..grid.w * grid.h).find(|i| grid.kind(i % grid.w, i / grid.w) == kind).unwrap();
        (i % grid.w * FINE, i / grid.w * FINE)
    }

    #[test]
    fn no_colonies_hold_no_matter() {
        let (grid, front, corals) = stage();
        assert_eq!(corals.elements(), Elements::default());
        assert!(corals.colonies.is_empty());
        assert!(corals.occ.iter().all(Occupancy::is_empty));
        assert_eq!((corals.occ[0].w, corals.occ[0].h), (grid.w * FINE, HEIGHT_FINE));
        corals.check([&grid, &front]).unwrap();
    }

    #[test]
    fn tissue_reserve_and_skeleton_are_counted_as_what_they_are() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let mut c = bare_colony(&mut corals, Layer::Rock);
        c.cells.push(cell(x, y, 2.0, 0.5));
        c.reserve_c = 3.0;
        c.skeleton_mol = 7.0;
        corals.occ[0].set(&grid, x, y, CORAL);
        corals.colonies.push(c);
        corals.check([&grid, &front]).unwrap();
        let e = corals.elements();
        assert!((e.c - (2.5 + 3.0 + 7.0)).abs() < 1e-12);
        assert!((e.n - 2.5 * BIOMASS_N_PER_C).abs() < 1e-12);
        assert!((e.p - 2.5 * BIOMASS_P_PER_C).abs() < 1e-12);
        assert!((e.ca - 7.0).abs() < 1e-12);
        assert!((e.o - (2.5 * (1.0 + 4.0 * BIOMASS_P_PER_C) + 3.0 + 21.0)).abs() < 1e-12);
        assert_eq!(e.si, 0.0);
    }

    #[test]
    fn a_coral_cell_changes_no_slot() {
        let (grid, _, mut corals) = stage();
        let before = grid.clone();
        let (x, y) = first(&grid, CellKind::Water);
        corals.occ[0].set(&grid, x, y, CORAL);
        corals.occ[0].set(&grid, x + 1, y, SOFT);
        assert_eq!(grid, before, "the environment grid is untouched");
        assert_eq!(grid.slot(x / FINE, y / FINE), None, "water holds no slot, with or without coral");
        assert_eq!((grid.n_slots(), grid.n_porous()), (before.n_slots(), before.n_porous()));
        assert_eq!((corals.occ[0].get(x, y), corals.occ[0].get(x + 1, y)), (CORAL, SOFT));
        // the layer as corals see it: the two cells are no longer water, and block light
        let fine = corals.fine(Layer::Rock, &grid);
        assert!(!fine.is_water(x, y) && fine.solid(x, y));
        assert!(fine.is_water(x, y + 1) && !fine.solid(x, y + 1));
        let (rx, ry) = first(&grid, CellKind::Rock);
        assert!(fine.is_rock(rx, ry) && !fine.is_sand(rx, ry) && !fine.is_water(rx, ry) && fine.solid(rx, ry));
        let (sx, sy) = first(&grid, CellKind::Sand);
        assert!(fine.is_sand(sx, sy) && fine.solid(sx, sy));
        assert!(fine.in_bounds(0, 0) && fine.in_bounds(fine.w() as i64 - 1, fine.h() as i64 - 1));
        assert!(!fine.in_bounds(-1, 0) && !fine.in_bounds(0, fine.h() as i64) && !fine.in_bounds(fine.w() as i64, 0));
    }

    #[test]
    #[should_panic(expected = "coral stands in water only")]
    fn coral_in_rock_is_refused() {
        let (grid, _, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Rock);
        corals.occ[0].set(&grid, x, y, CORAL);
    }

    #[test]
    fn two_fine_cells_fill_an_environment_cell() {
        let (grid, _, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let (ex, ey) = (x / FINE, y / FINE);
        let occ = &mut corals.occ[0];
        assert!(!occ.filled(ex, ey));
        occ.set(&grid, x, y, CORAL);
        assert!(!occ.filled(ex, ey), "one of four is not enough");
        occ.set(&grid, x + 1, y + 1, DEAD);
        assert!(occ.filled(ex, ey));
        occ.set(&grid, x, y, FREE);
        assert!(!occ.filled(ex, ey));
    }

    #[test]
    fn check_names_a_coral_cell_without_a_colony() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&front, CellKind::Water);
        corals.occ[1].set(&front, x, y, CORAL);
        let err = corals.check([&grid, &front]).unwrap_err();
        assert_eq!(err, format!("the coral cell ({x}, {y}) of layer 1 belongs to no colony"));
    }

    #[test]
    fn check_names_a_cell_claimed_twice() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        corals.occ[0].set(&grid, x, y, CORAL);
        for _ in 0..2 {
            let mut c = bare_colony(&mut corals, Layer::Rock);
            c.cells.push(cell(x, y, 1.0, 0.1));
            corals.colonies.push(c);
        }
        let err = corals.check([&grid, &front]).unwrap_err();
        assert!(err.contains("is claimed twice"), "{err}");
    }

    #[test]
    fn check_names_a_coral_cell_inside_rock() {
        let (grid, front, mut corals) = stage();
        let (x, y) = first(&grid, CellKind::Rock);
        corals.occ[0].kind[y * corals.occ[0].w + x] = CORAL; // past `set`, as a damaged file would
        let err = corals.check([&grid, &front]).unwrap_err();
        assert_eq!(err, format!("a coral cell lies inside rock or sand at ({x}, {y}) of layer 0"));
    }

    #[test]
    fn check_names_wrong_marks_indices_and_amounts() {
        let (grid, front, corals) = stage();
        let (x, y) = first(&grid, CellKind::Water);
        let broken = |edit: &dyn Fn(&mut Corals)| {
            let mut c = corals.clone();
            let mut colony = bare_colony(&mut c, Layer::Rock);
            colony.cells.push(cell(x, y, 1.0, 0.1));
            c.occ[0].set(&grid, x, y, CORAL);
            c.colonies.push(colony);
            c.check([&grid, &front]).unwrap();
            edit(&mut c);
            c.check([&grid, &front]).unwrap_err()
        };
        assert!(broken(&|c| c.colonies[0].alive = false).contains("is marked 3 in its layer, not 5"));
        assert!(broken(&|c| c.colonies[0].species = 1).contains("is marked 3 in its layer, not 4"));
        assert!(broken(&|c| c.colonies[0].species = 9).contains("species 9 which does not exist"));
        assert!(broken(&|c| c.colonies[0].form = 7).contains("colour form 7"));
        assert!(broken(&|c| c.colonies[0].reserve_c = -1.0).contains("its reserve is -1"));
        assert!(broken(&|c| c.colonies[0].skeleton_mol = f64::NAN).contains("its skeleton is NaN"));
        assert!(broken(&|c| c.colonies[0].cells[0].host_c = f64::INFINITY).contains("not a quantity"));
        assert!(broken(&|c| c.colonies[0].cells[0].ext = f32::NAN).contains("not a quantity"));
        assert!(broken(&|c| c.colonies[0].net.b1[0] = f32::NAN).contains("network"));
        assert!(broken(&|c| c.colonies[0].cells[0].y = 60_000).contains("outside the tank"));
        assert!(broken(&|c| c.colonies[0].layer = Layer::Front).contains("is marked 0 in its layer"));
        assert!(broken(&|c| c.next_id = 1).contains("never given"));
        assert!(broken(&|c| c.occ[1] = Occupancy::new(4, 4)).contains("do not fit"));
        assert!(broken(&|c| c.occ[0].kind[0] = 9).contains("unknown kind 9"));
        assert!(broken(&|c| c.species[0].body.assim = 2.0).contains("body.assim"));
    }
}
