//! The tank's water flow: a steady fluid solve, run once a tank day.
//!
//! The solve has its own grid (`grid`): environment cells along the tank and down (or every
//! second one, `Hydro::cell_merge`), and `Hydro::depth_cells` cells through each of the three
//! layers' depths. Rock, sand and glass are solid walls that the water does not slip along; the
//! surface is a lid it slides under; corals slow the water as a porous drag over their own
//! depth; the pumps are jets. The incompressible momentum equation, with a mixing-length eddy
//! viscosity for the turbulence, is stepped in pseudo time to rest (`ns`), each step projected
//! so that no water is made or lost (`pressure`). The result is written back onto the 8 slabs
//! of `current::Current`, the form every reader uses.

pub mod grid;
pub mod ns;
pub mod pressure;

pub use grid::{CoralBlock, FlowInput, Layer3, SolveGrid, build};
pub use ns::{jet_fits, Field, Report, solve_steady};

use crate::current::{Current, SLABS, is_solid, slab_shares};
use crate::params::Hydro;

/// The day's solve between its snapshot and the step its field applies at: what the solve
/// needs (until it is solved), and its result once solved.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingFlow {
    pub apply_at: u64,
    pub input: Option<FlowInput>,
    pub result: Option<(Current, Report)>,
}

/// The stored form of a pending solve: only a settled one is saved (`World::to_bytes` settles
/// it first), as the step it applies at, its field and its report; it loads settled, without
/// its input. An unsettled one would be stored as none.
pub mod pending_serde {
    use super::{PendingFlow, Report};
    use crate::current::Current;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(p: &Option<PendingFlow>, s: S) -> Result<S::Ok, S::Error> {
        let settled = p.as_ref().and_then(|p| p.result.as_ref().map(|(c, r)| (p.apply_at, c, r)));
        settled.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PendingFlow>, D::Error> {
        let settled: Option<(u64, Current, Report)> = Deserialize::deserialize(d)?;
        Ok(settled.map(|(apply_at, c, r)| PendingFlow { apply_at, input: None, result: Some((c, r)) }))
    }
}

/// The steady current of `input`: the solve's cell velocities averaged by volume onto the 8
/// slabs of every environment cell, 0 in rock and sand; with the solve's own field (for a warm
/// start tomorrow) and how the solve ended.
pub fn solve_flow(input: &FlowInput, p: &Hydro, start: Option<&Field>) -> (Current, Field, Report) {
    #[cfg(any(test, feature = "solve-memo"))]
    if start.is_none()
        && let Some(hit) = memo::get(input, p)
    {
        return hit;
    }
    let solved = solve_anew(input, p, start);
    #[cfg(any(test, feature = "solve-memo"))]
    if start.is_none() {
        memo::put(input, p, &solved);
    }
    solved
}

fn solve_anew(input: &FlowInput, p: &Hydro, start: Option<&Field>) -> (Current, Field, Report) {
    let g = build(input, p);
    let (field, report) = solve_steady(&g, &input.pumps, p, start);
    let centred = field.centred(&g);
    let nu_t: Vec<f64> = ns::viscosity(&g, &centred, &field, p).iter().map(|nu| (nu - p.nu).max(0.0)).collect();
    let current = to_slabs(&g, input, &centred, &nu_t);
    (current, field, report)
}

/// Tests only: the cold solves of this process, by input, so that the many tests that make
/// the same small tank solve its water once. A solve is deterministic: a hit is the same bits.
#[cfg(any(test, feature = "solve-memo"))]
mod memo {
    use super::{Current, Field, FlowInput, Report};
    use crate::params::Hydro;
    use std::sync::Mutex;

    type Solved = (Current, Field, Report);
    static SOLVES: Mutex<Vec<(FlowInput, Hydro, Solved)>> = Mutex::new(Vec::new());
    const KEPT: usize = 24;

    pub fn get(input: &FlowInput, p: &Hydro) -> Option<Solved> {
        let solves = SOLVES.lock().unwrap_or_else(|e| e.into_inner());
        solves.iter().find(|(i, h, _)| i == input && h == p).map(|(_, _, s)| s.clone())
    }

    pub fn put(input: &FlowInput, p: &Hydro, solved: &Solved) {
        let mut solves = SOLVES.lock().unwrap_or_else(|e| e.into_inner());
        if solves.len() >= KEPT {
            solves.remove(0);
        }
        solves.push((input.clone(), p.clone(), solved.clone()));
    }
}

/// The cell-centred velocities of the solve on the slabs: each environment cell takes the
/// vector of the solve cell it lies in, its slab the volume mean of the depth cells it
/// overlaps. An environment cell of water whose solve cell is solid (most of the merged cell is
/// rock) takes the mean of the fluid solve cells beside it in its depth cell. Rock and sand of
/// the slab's layer are still. The turbulent eddy viscosity `nu_t` of the solve cells is
/// carried onto the slabs the same way.
fn to_slabs(g: &SolveGrid, input: &FlowInput, centred: &[[f64; 3]], nu_t: &[f64]) -> Current {
    let (w, h) = (input.rock.w, input.rock.h);
    let mut current = Current::still(w, h);
    let m = g.merge;
    // each slab's overlap with each depth cell, as shares of the slab
    let shares = slab_shares();
    let mut weights = vec![Vec::new(); SLABS];
    let mut from = 0.0;
    for s in 0..SLABS {
        let to = from + shares[s];
        for z in 0..g.nz {
            let overlap = (to.min(g.z_from[z + 1]) - from.max(g.z_from[z])).max(0.0);
            if overlap > 0.0 {
                weights[s].push((z, overlap / shares[s]));
            }
        }
        from = to;
    }
    // the vector and turbulent viscosity of a solve cell, or of its fluid neighbours in its
    // depth cell if it is solid
    let of = |i: usize| -> [f64; 4] {
        let [a, b, c] = centred[i];
        [a, b, c, nu_t[i]]
    };
    let vector = |cx: usize, cy: usize, z: usize| -> [f64; 4] {
        let i = g.idx(cx, cy, z);
        if !g.solid[i] {
            return of(i);
        }
        let mut sum = [0.0; 4];
        let mut n = 0.0;
        let around = [(cx.wrapping_sub(1), cy), (cx + 1, cy), (cx, cy.wrapping_sub(1)), (cx, cy + 1)];
        for (ox, oy) in around {
            if ox < g.nx && oy < g.ny && !g.solid[g.idx(ox, oy, z)] {
                let v = of(g.idx(ox, oy, z));
                for k in 0..4 {
                    sum[k] += v[k];
                }
                n += 1.0;
            }
        }
        if n > 0.0 { sum.map(|v| v / n) } else { [0.0; 4] }
    };
    for s in 0..SLABS {
        for y in 0..h {
            for x in 0..w {
                if is_solid(&input.rock, &input.front, s, x, y) {
                    continue;
                }
                let mut v = [0.0; 4];
                for &(z, share) in &weights[s] {
                    let c = vector(x / m, y / m, z);
                    for k in 0..4 {
                        v[k] += share * c[k];
                    }
                }
                current.v[(s * h + y) * w + x] = [v[0] as f32, v[1] as f32, v[2] as f32];
                current.nu_t[(s * h + y) * w + x] = v[3].max(0.0) as f32;
            }
        }
    }
    current
}

/// The shear stress of the water on the bed, Pa, from the speed `speed_m_s` at `height_m`
/// above it: the logarithmic wall law, `rho (kappa u / ln(height / z0))²`. Below a height of
/// e·z0 the logarithm is held at 1.
pub fn bed_shear_pa(speed_m_s: f64, height_m: f64, p: &Hydro, rho: f64) -> f64 {
    let log = (height_m / p.z0_m).ln().max(1.0);
    let u_star = p.kappa * speed_m_s / log;
    rho * u_star * u_star
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{CELL_M, FRONT_SHARE, ROCK_SHARE};
    use crate::current::{SLABS, slab_shares};
    use crate::grid::{CellKind, Grid};
    use crate::params::Params;

    fn input(w: usize, h: usize) -> FlowInput {
        let mut rock = vec![CellKind::Water; w * h];
        rock[(h - 1) * w + 1] = CellKind::Rock;
        FlowInput {
            rock: Grid::new(w, h, rock),
            front: Grid::new(w, h, vec![CellKind::Water; w * h]),
            depth_m: 0.3,
            height_m: h as f64 * CELL_M,
            corals: Vec::new(),
            pumps: Vec::new(),
        }
    }

    #[test]
    fn the_slabs_hold_the_volume_mean() {
        let mut p = Params::default_params().hydro;
        p.cell_merge = 1;
        p.depth_cells = [8, 12, 5];
        let inp = input(4, 3);
        let g = build(&inp, &p);
        // a field that is the depth cell's index along x, constant per depth cell
        let centred: Vec<[f64; 3]> =
            (0..g.n()).map(|i| if g.solid[i] { [0.0; 3] } else { [(i / (g.nx * g.ny)) as f64, 1.0, 0.0] }).collect();
        let c = to_slabs(&g, &inp, &centred, &vec![0.0; g.n()]);
        // the slabs' bounds as shares of the depth
        let shares = slab_shares();
        let mut from = 0.0;
        for s in 0..SLABS {
            let to = from + shares[s];
            let mut sum = 0.0;
            for z in 0..g.nz {
                let overlap = (to.min(g.z_from[z + 1]) - from.max(g.z_from[z])).max(0.0);
                sum += overlap * z as f64;
            }
            let want = sum / shares[s];
            let got = c.at(s, 2, 1);
            assert!((got[0] as f64 - want).abs() < 1e-5, "slab {s}: {} against {want}", got[0]);
            assert!((got[1] - 1.0).abs() < 1e-6);
            from = to;
        }
        // the rock cell is still in the rock layer's slabs, moving in the others
        for s in 0..SLABS {
            let v = c.at(s, 1, 2);
            assert_eq!(v == [0.0; 3], (3..6).contains(&s), "slab {s}");
        }
        assert!(FRONT_SHARE + ROCK_SHARE < 1.0);
    }

    #[test]
    fn a_merged_cell_gives_its_vector_to_its_cells_and_solids_take_their_neighbours() {
        let mut p = Params::default_params().hydro;
        p.cell_merge = 2;
        p.depth_cells = [3, 3, 2];
        // a 4 x 4 slice whose bottom-left merged cell is mostly rock in the rock layer
        let mut kinds = vec![CellKind::Water; 16];
        for i in [8, 12, 13] {
            kinds[i] = CellKind::Rock;
        }
        let inp = FlowInput {
            rock: Grid::new(4, 4, kinds),
            front: Grid::new(4, 4, vec![CellKind::Water; 16]),
            depth_m: 0.3,
            height_m: 4.0 * CELL_M,
            corals: Vec::new(),
            pumps: Vec::new(),
        };
        let g = build(&inp, &p);
        assert!(g.solid[g.idx(0, 1, 4)]);
        let centred: Vec<[f64; 3]> =
            (0..g.n()).map(|i| if g.solid[i] { [0.0; 3] } else { [1.0 + (i % g.nx) as f64, 0.0, 0.0] }).collect();
        let c = to_slabs(&g, &inp, &centred, &vec![0.0; g.n()]);
        // the water cell (1, 2) in the solid merged cell takes the mean of the fluid merged
        // cells beside it: (1, 1) with 2 and (0, 0) with 1
        let v = c.at(4, 1, 2)[0];
        assert!((v - 1.5).abs() < 1e-6, "{v}");
        // the rock cells are still
        assert_eq!(c.at(4, 0, 3), [0.0; 3]);
        // the cells of a fluid merged cell share its vector
        assert_eq!(c.at(4, 2, 0), c.at(4, 3, 1));
    }

    #[test]
    fn bed_shear_rises_with_the_square_of_speed() {
        let p = Params::default_params().hydro;
        let a = bed_shear_pa(0.05, 0.003, &p, 1025.0);
        let b = bed_shear_pa(0.10, 0.003, &p, 1025.0);
        assert!((b / a - 4.0).abs() < 1e-12);
        // the wall law: rho (kappa u / ln(z / z0))^2
        let want = 1025.0 * (p.kappa * 0.1 / (0.003f64 / p.z0_m).ln()).powi(2);
        assert!((b - want).abs() < 1e-15);
        assert_eq!(bed_shear_pa(0.0, 0.003, &p, 1025.0), 0.0);
        // a height below the roughness does not blow up
        assert!(bed_shear_pa(0.1, 1e-6, &p, 1025.0).is_finite());
    }

    #[test]
    fn a_tank_with_its_pumps_has_a_current() {
        let mut p = Params::default_params().hydro;
        p.depth_cells = [3, 4, 2];
        let (w, h) = (40, 30);
        let mut inp = input(w, h);
        let cfg = crate::config::WorldConfig { length_cells: w, depth_m: 0.3, seed: 1 };
        inp.pumps = crate::flow::default_pumps(&inp.rock, &inp.front, &cfg, &p);
        let (c, _, report) = solve_flow(&inp, &p, None);
        assert!(report.iterations > 0);
        assert!(c.fits(w, h));
        // the upper turbine drives the rock layer's water right at its height, the low one the
        // front layer's left along the bottom
        let upper = &inp.pumps[3];
        let top: f32 = crate::current::ROCK_SLABS.map(|s| c.at(s, w / 2, upper.y)[0]).sum();
        let bottom: f32 = (0..3).map(|s| c.at(s, w / 2, h - 3)[0]).sum();
        assert!(top > 0.0 && bottom < 0.0, "top {top}, bottom {bottom}");
    }

    #[test]
    fn a_solved_current_has_eddy_viscosity_in_its_jets() {
        let w = crate::testutil::small_world(3);
        let input = w.flow_input();
        let (c, _, _) = solve_flow(&input, &w.params.hydro, None);
        assert_eq!(c.nu_t.len(), c.v.len());
        let (cw, ch) = (c.w, c.h);
        let mut most = 0.0f32;
        for s in 0..SLABS {
            for y in 0..ch {
                for x in 0..cw {
                    let nu = c.nu_t[(s * ch + y) * cw + x];
                    if is_solid(&input.rock, &input.front, s, x, y) {
                        assert_eq!(nu, 0.0, "solid slab {s} cell ({x}, {y})");
                    } else {
                        assert!(nu >= 0.0 && nu.is_finite(), "slab {s} cell ({x}, {y}): {nu}");
                        most = most.max(nu);
                    }
                }
            }
        }
        assert!(most > 1e-6, "the jets' turbulence: most {most}");
    }
}
