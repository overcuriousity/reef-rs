//! What the water carries, and how much water each part of the tank holds.
//!
//! All state is an amount in mol (alkalinity in equivalents). Concentrations are derived by
//! dividing by a water volume, which keeps conservation a matter of adding amounts.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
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

/// Amounts in the pore water of every porous slot, one vector per field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoreFields {
    pub f: [Vec<f64>; N_FIELDS],
}

impl PoreFields {
    pub fn new(n_porous: usize) -> PoreFields {
        PoreFields { f: std::array::from_fn(|_| vec![0.0; n_porous]) }
    }
}

/// Water volumes and contact areas, derived from the configuration and the layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Volumes {
    /// Volume one cell stands for.
    pub cell_m3: f64,
    /// Area of one cell face.
    pub face_m2: f64,
    /// Open water, which pumps keep mixed. Shrinks with evaporation.
    pub pool_m3: f64,
    /// Pore water per porous slot.
    pub pore_water_m3: Vec<f64>,
}

impl Volumes {
    /// `volume_factor` is the current water level relative to full (1.0).
    pub fn new(cfg: &WorldConfig, grid: &Grid, p: &Params, volume_factor: f64) -> Volumes {
        let cell_m3 = cfg.cell_m3();
        let pore_water_m3 = (0..grid.n_porous())
            .map(|slot| {
                let (x, y) = grid.slot_xy(slot);
                let porosity = match grid.kind(x, y) {
                    CellKind::Sand => p.physics.porosity_sand,
                    _ => p.physics.porosity_rock,
                };
                porosity * cell_m3
            })
            .collect();
        Volumes {
            cell_m3,
            face_m2: cfg.face_m2(),
            pool_m3: grid.n_water() as f64 * cell_m3 * volume_factor,
            pore_water_m3,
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
        assert!((v.cell_m3 - 5.85e-6).abs() < 1e-12);
        assert!((v.face_m2 - 0.00195).abs() < 1e-12);
        assert!((v.pool_m3 - g.n_water() as f64 * 5.85e-6).abs() < 1e-9);
        assert_eq!(v.pore_water_m3.len(), g.n_porous());
        for slot in 0..g.n_porous() {
            let (x, y) = g.slot_xy(slot);
            let porosity = if g.kind(x, y) == CellKind::Sand { p.physics.porosity_sand } else { p.physics.porosity_rock };
            assert!((v.pore_water_m3[slot] - porosity * 5.85e-6).abs() < 1e-15);
        }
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
}
