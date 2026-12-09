//! What the water carries, and how much water each part of the tank holds.
//!
//! All state is an amount in mol (alkalinity in equivalents). Concentrations are derived by
//! dividing by a water volume, which keeps conservation a matter of adding amounts.

use serde::{Deserialize, Serialize};

use crate::config::{BACK_SHARE, FRONT_SHARE, Layer, ROCK_SHARE, WorldConfig};
use crate::grid::{CellKind, Grid};
use crate::params::Params;

/// Everything tracked in water. Organic matter is split into labile dissolved (`DomL`),
/// refractory dissolved (`DomR`) and particulate (`Pom`), each with its own C, N and P.
#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Field {
    O2,
    /// Dissolved inorganic carbon.
    Dic,
    /// Total alkalinity, in equivalents.
    Alk,
    Ca,
    Mg,
    /// Total ammonia (NH3 + NH4+).
    Tan,
    No2,
    No3,
    Po4,
    N2,
    /// Dissolved silicate, which diatoms build their shells from.
    Si,
    DomLC,
    DomLN,
    DomLP,
    DomRC,
    DomRN,
    DomRP,
    PomC,
    PomN,
    PomP,
    /// Silica shells of diatoms, as particles; dissolves back to silicate slowly.
    Opal,
}

pub const N_FIELDS: usize = 21;
/// Fields `0..N_DISSOLVED` move with water. Particulate matter does not.
pub const N_DISSOLVED: usize = 17;

impl Field {
    pub const ALL: [Field; N_FIELDS] = [
        Field::O2,
        Field::Dic,
        Field::Alk,
        Field::Ca,
        Field::Mg,
        Field::Tan,
        Field::No2,
        Field::No3,
        Field::Po4,
        Field::N2,
        Field::Si,
        Field::DomLC,
        Field::DomLN,
        Field::DomLP,
        Field::DomRC,
        Field::DomRN,
        Field::DomRP,
        Field::PomC,
        Field::PomN,
        Field::PomP,
        Field::Opal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Field::O2 => "O2",
            Field::Dic => "Dic",
            Field::Alk => "Alk",
            Field::Ca => "Ca",
            Field::Mg => "Mg",
            Field::Tan => "Tan",
            Field::No2 => "No2",
            Field::No3 => "No3",
            Field::Po4 => "Po4",
            Field::N2 => "N2",
            Field::Si => "Si",
            Field::DomLC => "DomLC",
            Field::DomLN => "DomLN",
            Field::DomLP => "DomLP",
            Field::DomRC => "DomRC",
            Field::DomRN => "DomRN",
            Field::DomRP => "DomRP",
            Field::PomC => "PomC",
            Field::PomN => "PomN",
            Field::PomP => "PomP",
            Field::Opal => "Opal",
        }
    }
}

/// Amounts in the pore water of every slot (porous cells, then rock insides), one vector per field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoreFields {
    pub f: [Vec<f64>; N_FIELDS],
}

impl PoreFields {
    pub fn new(n_slots: usize) -> PoreFields {
        PoreFields { f: std::array::from_fn(|_| vec![0.0; n_slots]) }
    }
}

/// Water volumes and contact areas, derived from the configuration and the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Volumes {
    /// Volume one cell of the rock layer stands for (of the front layer in `of_front`).
    pub cell_m3: f64,
    /// Area of one cell face in the rock layer (in the front layer in `of_front`).
    pub face_m2: f64,
    /// Open water of all three layers, which pumps keep mixed. Shrinks with evaporation.
    pub pool_m3: f64,
    /// Pore water per slot: the rock layer's slots, then the front layer's, then the glass's
    /// tiles (`with_front`). A
    /// rock cell's pore water is split between its surface (`rock_surface_share`) and its
    /// inside (the rest).
    pub pore_water_m3: Vec<f64>,
    /// Per slot, the water that crowding and the density a strain senses are counted against:
    /// for a rock cell's face the pore water of its area of outline (`φ · A_face / σ`), for its
    /// back the rest of the cell's pore water, for its inside the inside's own; for sand the
    /// cell's pore water.
    pub crowd_m3: Vec<f64>,
    /// Area of a rock cell's drawn face, `A_face = CELL_M² · face_relief`.
    pub face_m2_of_cell: f64,
}

/// Area of a rock cell's drawn face: `CELL_M² · face_relief`.
pub fn face_area_m2(p: &Params) -> f64 {
    crate::config::CELL_M * crate::config::CELL_M * p.physics.face_relief
}

/// The open water of the full tank (water level 1.0): the water cells of the slice as deep as
/// the rock layer, the front layer's cells but for the `front_sand` cells of its sand bed, and
/// every cell of the back layer.
pub fn full_pool_m3(cfg: &WorldConfig, grid: &Grid, front_sand: usize) -> f64 {
    let all = (grid.w * grid.h) as f64;
    let front = all - front_sand as f64;
    cfg.column_m3() * (ROCK_SHARE * grid.n_water() as f64 + FRONT_SHARE * front + BACK_SHARE * all)
}

/// Per slot of one layer's grid: the water crowding is counted against, and the pore water.
/// A rock cell's skin (`rock_surface_share` of its pore water, on the whole outline) is split
/// between its face, the outline of area `A_face`, and its back, the rest of it.
fn slot_waters(grid: &Grid, cell_m3: f64, p: &Params) -> (Vec<f64>, Vec<f64>) {
    let rock = p.physics.porosity_rock * cell_m3;
    let share = p.physics.rock_surface_share;
    let face_crowd = p.physics.porosity_rock * face_area_m2(p) / p.physics.rock_sigma;
    let crowd_m3: Vec<f64> = (0..grid.n_slots())
        .map(|slot| {
            let (x, y) = grid.cell_of(slot);
            if grid.is_inside(slot) {
                (1.0 - share) * rock
            } else if grid.is_face(slot) {
                face_crowd
            } else if grid.kind(x, y) == CellKind::Sand {
                p.physics.porosity_sand * cell_m3
            } else {
                rock - face_crowd
            }
        })
        .collect();
    let pore_water_m3 = (0..grid.n_slots())
        .map(|slot| {
            if grid.is_inside(slot) {
                crowd_m3[slot]
            } else if grid.is_face(slot) || grid.inside_of(slot).is_some() {
                share * crowd_m3[slot]
            } else {
                crowd_m3[slot]
            }
        })
        .collect();
    (crowd_m3, pore_water_m3)
}

/// Per glass tile: the water crowding is counted against and the pore water, as a rock face's
/// per area of its open part (a smooth face: `face_relief` is not applied). Corals standing at
/// the pane do not change them.
fn glass_waters(cfg: &WorldConfig, front: &Grid, p: &Params) -> (Vec<f64>, Vec<f64>) {
    let per_m2 = p.physics.porosity_rock / p.physics.rock_sigma;
    let area = crate::glass::tile_area_m2(cfg);
    let crowd_m3: Vec<f64> = (0..crate::glass::n_tiles(front.w, front.h))
        .map(|t| crate::glass::open_share(front, None, t) * area * per_m2)
        .collect();
    let pore_water_m3 = crowd_m3.iter().map(|c| p.physics.rock_surface_share * c).collect();
    (crowd_m3, pore_water_m3)
}

impl Volumes {
    /// The volumes of a tank whose front layer is all water: the slots of `grid` alone.
    /// `volume_factor` is the current water level relative to full (1.0).
    pub fn new(cfg: &WorldConfig, grid: &Grid, p: &Params, volume_factor: f64) -> Volumes {
        let cell_m3 = cfg.cell_m3_of(Layer::Rock);
        let (crowd_m3, pore_water_m3) = slot_waters(grid, cell_m3, p);
        Volumes {
            cell_m3,
            face_m2: cfg.face_m2_of(Layer::Rock),
            pool_m3: full_pool_m3(cfg, grid, 0) * volume_factor,
            pore_water_m3,
            crowd_m3,
            face_m2_of_cell: face_area_m2(p),
        }
    }

    /// The volumes of a tank with the front layer `front`: the slots of `grid`, then those of
    /// `front`, whose cells are as deep as the front layer. The bed takes its room from the
    /// open water.
    pub fn with_front(cfg: &WorldConfig, grid: &Grid, front: &Grid, p: &Params, volume_factor: f64) -> Volumes {
        let mut vol = Volumes::new(cfg, grid, p, volume_factor);
        let (crowd_m3, pore_water_m3) = slot_waters(front, cfg.cell_m3_of(Layer::Front), p);
        vol.crowd_m3.extend(crowd_m3);
        vol.pore_water_m3.extend(pore_water_m3);
        let (crowd_m3, pore_water_m3) = glass_waters(cfg, front, p);
        vol.crowd_m3.extend(crowd_m3);
        vol.pore_water_m3.extend(pore_water_m3);
        vol.pool_m3 = full_pool_m3(cfg, grid, front.n_porous()) * volume_factor;
        vol
    }

    /// The front layer alone, numbered as its own grid numbers its slots, for building what
    /// depends on a layer's layout (pairs, contacts, landing sites). It has no open water of
    /// its own: `pool_m3` is not a number.
    pub fn of_front(cfg: &WorldConfig, front: &Grid, p: &Params) -> Volumes {
        let cell_m3 = cfg.cell_m3_of(Layer::Front);
        let (crowd_m3, pore_water_m3) = slot_waters(front, cell_m3, p);
        Volumes {
            cell_m3,
            face_m2: cfg.face_m2_of(Layer::Front),
            pool_m3: f64::NAN,
            pore_water_m3,
            crowd_m3,
            face_m2_of_cell: face_area_m2(p),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::WorldConfig;
    use crate::grid::CellKind;
    use crate::layout::generate_layout;
    use crate::params::Params;

    #[test]
    fn a_glass_tiles_water_follows_its_open_share() {
        let w = crate::testutil::small_world(7);
        let (vol, p, g) = (w.volumes(), &w.params, w.glass_base());
        let tiles = crate::glass::n_tiles(w.grid.w, w.grid.h);
        assert_eq!(vol.crowd_m3.len(), g + tiles);
        assert_eq!(vol.pore_water_m3.len(), g + tiles);
        let full = crate::glass::tile_area_m2(&w.cfg) * p.physics.porosity_rock / p.physics.rock_sigma;
        for t in 0..tiles {
            let share = crate::glass::open_share(&w.front, None, t);
            assert!((vol.crowd_m3[g + t] - share * full).abs() <= 1e-15 * full, "tile {t}");
            assert!(
                (vol.pore_water_m3[g + t] - p.physics.rock_surface_share * vol.crowd_m3[g + t]).abs() <= 1e-15 * full
            );
        }
        let shares: Vec<f64> = (0..tiles).map(|t| crate::glass::open_share(&w.front, None, t)).collect();
        assert!(shares.contains(&1.0) && shares.contains(&0.0), "open tiles above the bed, closed ones in it");
    }

    #[test]
    fn field_numbering() {
        assert_eq!(Field::ALL.len(), N_FIELDS);
        for (i, f) in Field::ALL.iter().enumerate() {
            assert_eq!(*f as usize, i);
        }
        assert_eq!(Field::DomLC as usize, 11);
        assert_eq!(Field::PomC as usize, N_DISSOLVED);
        assert_eq!(Field::No3.name(), "No3");
    }

    #[test]
    fn volumes_of_reference_tank() {
        let cfg = WorldConfig::reference(7);
        let g = generate_layout(&cfg);
        let p = Params::default_params();
        let v = Volumes::new(&cfg, &g, &p, 1.0);
        // a cell of 6 mm x 6 mm x 32.5 cm: the rock layer is half of the tank's 65 cm
        assert!((v.cell_m3 - 1.17e-5).abs() < 1e-12);
        assert!((v.face_m2 - 0.00195).abs() < 1e-12);
        assert_eq!(v.pore_water_m3.len(), g.n_slots());
        let share = p.physics.rock_surface_share;
        // a face's skin: 6 mm x 6 mm x face_relief of outline, as deep as share / rock_sigma
        let face = p.physics.porosity_rock * 0.006 * 0.006 * p.physics.face_relief * share / p.physics.rock_sigma;
        assert!((v.face_m2_of_cell - 0.006 * 0.006 * p.physics.face_relief).abs() < 1e-18);
        for slot in 0..g.n_slots() {
            let (x, y) = g.cell_of(slot);
            let water = if g.kind(x, y) == CellKind::Sand {
                p.physics.porosity_sand * 1.17e-5
            } else if g.is_inside(slot) {
                (1.0 - share) * p.physics.porosity_rock * 1.17e-5
            } else if g.is_face(slot) {
                face
            } else {
                share * p.physics.porosity_rock * 1.17e-5 - face
            };
            assert!((v.pore_water_m3[slot] - water).abs() < 1e-15, "slot {slot}");
        }
    }

    #[test]
    fn the_pool_holds_the_water_of_three_layers() {
        // 4 x 3 cells: one rock cell, two sand cells, nine water cells
        use CellKind::{Rock as R, Sand as S, Water as W};
        let g = Grid::new(4, 3, vec![W, W, W, W, W, R, W, W, S, S, W, W]);
        let cfg = WorldConfig { length_cells: 4, depth_m: 0.4, seed: 1 };
        let v = Volumes::new(&cfg, &g, &Params::default_params(), 1.0);
        // per cell 6 mm x 6 mm; 20 cm of rock layer, 12 cm in front, 8 cm behind
        let want = 0.006 * 0.006 * (9.0 * 0.20 + 12.0 * 0.12 + 12.0 * 0.08);
        assert!((v.pool_m3 - want).abs() < 1e-12 * want, "{} vs {want}", v.pool_m3);
        assert!((full_pool_m3(&cfg, &g, 0) - want).abs() < 1e-12 * want);
    }

    #[test]
    fn the_front_bed_takes_its_room_from_the_pool() {
        use CellKind::{Rock as R, Sand as S, Water as W};
        let g = Grid::new(2, 3, vec![W, W, R, W, S, S]);
        let front = Grid::new(2, 3, vec![W, W, W, W, S, S]);
        let cfg = WorldConfig { length_cells: 2, depth_m: 0.4, seed: 1 };
        let p = Params::default_params();
        let v = Volumes::with_front(&cfg, &g, &front, &p, 1.0);
        // 3 water cells of the slice at 20 cm, 4 of the front at 12 cm, 6 of the back at 8 cm
        let want = 0.006 * 0.006 * (3.0 * 0.20 + 4.0 * 0.12 + 6.0 * 0.08);
        assert!((v.pool_m3 - want).abs() < 1e-12 * want);
        // the slice's slots (rock, two sand, the rock's inside, its face), then the front's two
        // sand slots, then the glass's tiles
        assert_eq!(v.pore_water_m3.len(), 7 + crate::glass::n_tiles(g.w, g.h));
        let front_cell = 0.006 * 0.006 * 0.12;
        for slot in 5..7 {
            assert!((v.pore_water_m3[slot] - p.physics.porosity_sand * front_cell).abs() < 1e-18);
            assert_eq!(v.crowd_m3[slot], v.pore_water_m3[slot]);
        }
        assert_eq!(v.pore_water_m3[..5], Volumes::new(&cfg, &g, &p, 1.0).pore_water_m3[..]);
        let own = Volumes::of_front(&cfg, &front, &p);
        assert_eq!(own.pore_water_m3[..], v.pore_water_m3[5..7]);
        assert!((own.cell_m3 - front_cell).abs() < 1e-18 && (own.face_m2 - 0.006 * 0.12).abs() < 1e-18);
    }

    #[test]
    fn rock_pores_are_as_deep_as_the_rock_layer() {
        use CellKind::{Rock as R, Sand as S, Water as W};
        let g = Grid::new(2, 2, vec![W, W, R, S]);
        let cfg = WorldConfig { length_cells: 2, depth_m: 0.4, seed: 1 };
        let p = Params::default_params();
        let v = Volumes::new(&cfg, &g, &p, 1.0);
        let cell = 0.006 * 0.006 * 0.20;
        assert!((v.cell_m3 - cell).abs() < 1e-18);
        let rock = g.slot(0, 1).unwrap();
        let sand = g.slot(1, 1).unwrap();
        let face_crowd = p.physics.porosity_rock * v.face_m2_of_cell / p.physics.rock_sigma;
        assert!((v.crowd_m3[rock] + face_crowd - p.physics.porosity_rock * cell).abs() < 1e-18);
        assert!((v.pore_water_m3[sand] - p.physics.porosity_sand * cell).abs() < 1e-18);
    }

    #[test]
    fn gross_litres_are_unchanged() {
        // glass to glass: 130 cm x 54 cm x 65 cm less nothing
        assert!((WorldConfig::reference(7).gross_litres() - 454.896).abs() < 1e-6);
        // all water: the three layers together are the whole tank
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let g = Grid::new(75, crate::config::HEIGHT_CELLS, vec![CellKind::Water; 75 * crate::config::HEIGHT_CELLS]);
        assert!((full_pool_m3(&cfg, &g, 0) * 1000.0 - cfg.gross_litres()).abs() < 1e-9);
    }

    #[test]
    fn evaporation_shrinks_the_pool_only() {
        let cfg = WorldConfig::reference(7);
        let g = generate_layout(&cfg);
        let p = Params::default_params();
        let full = Volumes::new(&cfg, &g, &p, 1.0);
        let low = Volumes::new(&cfg, &g, &p, 0.99);
        assert!((low.pool_m3 / full.pool_m3 - 0.99).abs() < 1e-12);
        assert_eq!(low.pore_water_m3, full.pore_water_m3);
    }

    #[test]
    fn pore_fields_start_empty() {
        let pf = PoreFields::new(5);
        assert!(pf.f.iter().all(|v| v.len() == 5 && v.iter().all(|x| *x == 0.0)));
    }

    #[test]
    fn a_rock_cell_keeps_its_pore_water() {
        let cfg = WorldConfig::reference(7);
        let g = generate_layout(&cfg);
        let p = Params::default_params();
        let v = Volumes::new(&cfg, &g, &p, 1.0);
        assert_eq!(v.pore_water_m3.len(), g.n_slots());
        assert!(g.n_inside() > 1000);
        let whole = p.physics.porosity_rock * v.cell_m3;
        for (surface, inside) in g.inside_pairs() {
            let face = g.face_of(surface as usize).unwrap();
            let (s, i, f) =
                (v.pore_water_m3[surface as usize], v.pore_water_m3[inside as usize], v.pore_water_m3[face]);
            assert!((s + i + f - whole).abs() < 1e-18, "slot {surface}: {s} + {i} + {f} vs {whole}");
            assert!(((s + f) / whole - p.physics.rock_surface_share).abs() < 1e-12, "back and face are the skin");
            assert!(f > 0.0 && f < s, "the face's skin is a small part of the outline's");
        }
    }

    #[test]
    fn crowding_counts_the_whole_cell_for_a_back_less_its_face() {
        let cfg = WorldConfig::reference(7);
        let g = generate_layout(&cfg);
        let p = Params::default_params();
        let v = Volumes::new(&cfg, &g, &p, 1.0);
        assert_eq!(v.crowd_m3.len(), g.n_slots());
        for slot in 0..g.n_slots() {
            let (x, y) = g.cell_of(slot);
            let face_crowd = p.physics.porosity_rock * v.face_m2_of_cell / p.physics.rock_sigma;
            let want = if g.is_inside(slot) {
                v.pore_water_m3[slot]
            } else if g.kind(x, y) == CellKind::Sand {
                p.physics.porosity_sand * v.cell_m3
            } else if g.is_face(slot) {
                face_crowd
            } else {
                p.physics.porosity_rock * v.cell_m3 - face_crowd
            };
            assert!((v.crowd_m3[slot] - want).abs() < 1e-18, "slot {slot}");
        }
        assert_eq!(Volumes::new(&cfg, &g, &p, 0.99).crowd_m3, v.crowd_m3, "evaporation leaves the pores alone");
        // a face's water is its crowding water's share of the skin, as for a back
        for (back, face) in g.face_pairs() {
            let f = face as usize;
            let share = p.physics.rock_surface_share;
            assert!((v.pore_water_m3[f] - share * v.crowd_m3[f]).abs() < 1e-21, "face {face} of {back}");
        }
    }
}
