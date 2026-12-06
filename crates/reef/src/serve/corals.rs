//! What viewers are told of the corals and the ground they stand on, built from a world
//! without changing it.

use reef_core::World;
use reef_core::coral::species::{BodyPlan, HostPigment};
use serde::Serialize;

/// A coral species as `Hello` names it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SpeciesRow {
    pub name: String,
    pub latin: String,
    pub plan: BodyPlan,
    /// The host's full tissue, mol C per m² of tissue.
    pub host_c_m2: f64,
    /// The symbionts' full density, mol C per m² of tissue.
    pub sym_c_m2_max: f64,
    pub forms: Vec<FormRow>,
}

/// A colour form of a species: its name and the pigments of its host's tissue.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FormRow {
    pub name: String,
    pub pigments: Vec<HostPigment>,
}

/// The species of the tank, in the order the tank keeps them.
pub fn species(world: &World) -> Vec<SpeciesRow> {
    world
        .corals
        .species
        .iter()
        .map(|s| SpeciesRow {
            name: s.name.clone(),
            latin: s.latin.clone(),
            plan: s.plan,
            host_c_m2: s.body.host_c_m2,
            sym_c_m2_max: s.body.sym_c_m2_max,
            forms: s.forms.iter().map(|f| FormRow { name: f.name.clone(), pigments: f.pigments.clone() }).collect(),
        })
        .collect()
}

/// The kinds picture: one byte per cell of 6 mm (0 water, 1 rock, 2 sand), row-major from the
/// surface down, the rock layer's `w × h` cells, then the front layer's.
pub fn kinds(world: &World) -> Vec<u8> {
    let (rock, front) = (world.grid.kinds_bytes(), world.front.kinds_bytes());
    assert_eq!(rock.len(), front.len(), "the two layers have as many cells");
    [rock, front].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use reef_core::grid::CellKind;

    #[test]
    fn the_kinds_picture_holds_both_layers() {
        let w = crate::test_world::small(3, 0);
        let k = kinds(&w);
        let n = w.grid.w * w.grid.h;
        assert_eq!(k.len(), 2 * n);
        let cell = |g: &reef_core::grid::Grid, kind: CellKind| {
            (0..n).find(|i| g.kind(i % g.w, i / g.w) == kind).expect("the small tank has such a cell")
        };
        let rock = cell(&w.grid, CellKind::Rock);
        assert_eq!(k[rock], 1);
        let bed = cell(&w.front, CellKind::Sand);
        assert_eq!(k[n + bed], 2);
        assert_eq!(&k[..n], w.grid.kinds_bytes());
        assert_eq!(&k[n..], w.front.kinds_bytes());
    }
}
