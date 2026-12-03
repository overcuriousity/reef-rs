//! How dissolved and particulate matter moves: through pore water, across the surface of
//! rock and sand, and down onto it.
//!
//! Every function here first works out all movements from the state as it stands and only
//! then applies them, so the result never depends on the order cells are visited in. Each
//! movement is taken from one place and added to another, which conserves every field.

use crate::config::{CELL_M, DT_S};
use crate::fields::{Field, N_DISSOLVED, N_FIELDS, PoreFields, Volumes};
use crate::flow::Flow;
use crate::grid::{CellKind, Grid};
use crate::params::Params;

const DAY_S: f64 = 86400.0;

fn is_sand(grid: &Grid, slot: usize) -> bool {
    let (x, y) = grid.slot_xy(slot);
    grid.kind(x, y) == CellKind::Sand
}

/// Every pair of neighbouring porous cells with how much moves between them per step and
/// per unit of concentration difference. Depends only on the layout, so compute it once.
pub fn pore_pairs(grid: &Grid, vol: &Volumes, p: &Params) -> Vec<(u32, u32, f64)> {
    grid.porous_pairs()
        .into_iter()
        .map(|(a, b)| {
            let porosity = vol.pore_water_m3[a as usize].min(vol.pore_water_m3[b as usize]) / vol.cell_m3;
            // water moving through the pores mixes them faster than diffusion alone; between
            // rock and sand the slower of the two decides
            let flush = |slot: u32| if is_sand(grid, slot as usize) { p.physics.flush_sand } else { p.physics.flush_rock };
            let d_eff = p.physics.d_solute * porosity * porosity * flush(a).min(flush(b));
            (a, b, d_eff * vol.face_m2 / CELL_M * DT_S)
        })
        .collect()
}

/// Diffusion of dissolved matter between neighbouring porous cells, with `pore_pairs` in hand.
pub fn diffuse_with(pairs: &[(u32, u32, f64)], pore_water_m3: &[f64], pore: &mut PoreFields) {
    let n = pore_water_m3.len();
    let mut conc = vec![0.0f64; n];
    let mut delta = vec![0.0f64; n];
    for f in 0..N_DISSOLVED {
        for ((c, amount), water) in conc.iter_mut().zip(&pore.f[f]).zip(pore_water_m3) {
            *c = amount / water;
        }
        delta.fill(0.0);
        for &(a, b, conductance) in pairs {
            let flux = conductance * (conc[a as usize] - conc[b as usize]);
            delta[a as usize] -= flux;
            delta[b as usize] += flux;
        }
        for (amount, d) in pore.f[f].iter_mut().zip(&delta) {
            *amount += d;
        }
    }
}

/// Diffusion of dissolved matter between neighbouring porous cells.
pub fn diffuse_pores(grid: &Grid, vol: &Volumes, p: &Params, pore: &mut PoreFields) {
    diffuse_with(&pore_pairs(grid, vol, p), &vol.pore_water_m3, pore);
}

/// The porous cells that touch open water, each with how much it exchanges per step and per
/// unit of concentration difference. The boundary layer is thinner where the current is faster.
pub fn surface_contacts(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params) -> Vec<(u32, f64)> {
    let ph = &p.physics;
    let mut contacts = Vec::new();
    for slot in 0..grid.n_porous() {
        let faces = grid.water_faces(slot);
        if faces == 0 {
            continue;
        }
        let exposure = flow.exposure(grid, slot);
        let delta = if exposure > 0.0 {
            (ph.bl_delta0 * (0.1 / exposure).sqrt()).clamp(ph.bl_min, ph.bl_max)
        } else {
            ph.bl_max
        };
        // the true surface of rock and sand is rougher, so larger, than the cell faces
        let roughness = if is_sand(grid, slot) { ph.surface_sand } else { ph.surface_rock };
        let per_step = ph.d_solute / delta * vol.face_m2 * faces as f64 * roughness * DT_S;
        // a cell cannot hand over more than the difference to the open water: the exact
        // approach to it over one step, which equals `per_step` while that is small
        let water = vol.pore_water_m3[slot];
        contacts.push((slot as u32, water * (1.0 - (-per_step / water).exp())));
    }
    contacts
}

/// Exchange between open water and the porous cells touching it, with `surface_contacts` in hand.
pub fn exchange_with(contacts: &[(u32, f64)], vol: &Volumes, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    for f in 0..N_DISSOLVED {
        let c_pool = pool[f] / vol.pool_m3;
        let mut into_pool = 0.0;
        for &(slot, conductance) in contacts {
            let slot = slot as usize;
            let flux = conductance * (c_pool - pore.f[f][slot] / vol.pore_water_m3[slot]);
            pore.f[f][slot] += flux;
            into_pool -= flux;
        }
        pool[f] += into_pool;
    }
}

/// Exchange of dissolved matter between the open water and the porous cells that touch it.
pub fn exchange_surface(
    grid: &Grid,
    flow: &Flow,
    vol: &Volumes,
    p: &Params,
    pore: &mut PoreFields,
    pool: &mut [f64; N_FIELDS],
) {
    exchange_with(&surface_contacts(grid, flow, vol, p), vol, pore, pool);
}

/// The upward-facing porous cells, each with the volume of water (m³) it clears of particles
/// per step. Particles settle faster where the water is still.
pub fn landing_sites(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params) -> Vec<(u32, f64)> {
    let mut sites = Vec::new();
    for slot in 0..grid.n_porous() {
        if !grid.open_above(slot) {
            continue;
        }
        let u = flow.exposure(grid, slot);
        sites.push((slot as u32, p.organic.v_settle / (1.0 + u / p.organic.u_settle) * vol.face_m2 * DT_S));
    }
    sites
}

/// Settling of particulate matter, with `landing_sites` in hand.
pub fn settle_with(sites: &[(u32, f64)], pool_m3: f64, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    for f in [Field::PomC as usize, Field::PomN as usize, Field::PomP as usize, Field::Opal as usize] {
        let per_m3 = pool[f] / pool_m3;
        let mut settled = 0.0;
        for &(slot, cleared_m3) in sites {
            let amount = per_m3 * cleared_m3;
            pore.f[f][slot as usize] += amount;
            settled += amount;
        }
        pool[f] -= settled;
    }
}

/// Particulate matter sinks out of the open water onto upward-facing rock and sand.
pub fn settle_pom(
    grid: &Grid,
    flow: &Flow,
    vol: &Volumes,
    p: &Params,
    pore: &mut PoreFields,
    pool: &mut [f64; N_FIELDS],
) {
    settle_with(&landing_sites(grid, flow, vol, p), vol.pool_m3, pore, pool);
}

/// Particulate and refractory organic matter slowly break down into labile dissolved matter,
/// and silica shells dissolve back to silicate.
pub fn hydrolyse(temp_c: f64, p: &Params, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    let warmth = p.microbe.q10.powf((temp_c - 25.0) / 10.0);
    let from_pom = p.organic.k_hyd_pom * warmth * DT_S / DAY_S;
    let from_refractory = p.organic.k_domr * warmth * DT_S / DAY_S;
    let from_opal = p.organic.k_opal * warmth * DT_S / DAY_S;
    let mut moves = vec![(Field::Opal as usize, Field::Si as usize, from_opal)];
    for element in 0..3 {
        let labile = Field::DomLC as usize + element;
        moves.push((Field::PomC as usize + element, labile, from_pom));
        moves.push((Field::DomRC as usize + element, labile, from_refractory));
    }
    {
        for (source, labile, rate) in moves {
            let moved = pool[source] * rate;
            pool[source] -= moved;
            pool[labile] += moved;
            let (src, dst) = two_fields(&mut pore.f, source, labile);
            for (s, d) in src.iter_mut().zip(dst.iter_mut()) {
                let moved = *s * rate;
                *s -= moved;
                *d += moved;
            }
        }
    }
}

/// Mutable access to two different fields at once.
fn two_fields(f: &mut [Vec<f64>; N_FIELDS], a: usize, b: usize) -> (&mut Vec<f64>, &mut Vec<f64>) {
    assert_ne!(a, b);
    if a < b {
        let (lo, hi) = f.split_at_mut(b);
        (&mut lo[a], &mut hi[0])
    } else {
        let (lo, hi) = f.split_at_mut(a);
        (&mut hi[0], &mut lo[b])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{Field, N_DISSOLVED, N_FIELDS};
    use crate::testutil::{POCKET, fixture, random_state, totals, uniform_state};

    fn max_rel_diff(a: &[f64; N_FIELDS], b: &[f64; N_FIELDS]) -> f64 {
        (0..N_FIELDS).map(|f| (a[f] - b[f]).abs() / a[f].abs().max(1e-300)).fold(0.0, f64::max)
    }

    #[test]
    fn moving_matter_conserves_each_field() {
        let fx = fixture();
        let (mut pool, mut pore) = random_state(&fx, 5);
        let before = totals(&pool, &pore);
        diffuse_pores(&fx.grid, &fx.vol, &fx.p, &mut pore);
        assert!(max_rel_diff(&before, &totals(&pool, &pore)) < 1e-13, "diffusion");
        exchange_surface(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        assert!(max_rel_diff(&before, &totals(&pool, &pore)) < 1e-13, "exchange");
        settle_pom(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        assert!(max_rel_diff(&before, &totals(&pool, &pore)) < 1e-13, "settling");
    }

    #[test]
    fn hydrolysis_conserves_carbon_nitrogen_and_phosphorus() {
        let fx = fixture();
        let (mut pool, mut pore) = random_state(&fx, 6);
        let before = totals(&pool, &pore);
        hydrolyse(25.0, &fx.p, &mut pore, &mut pool);
        let after = totals(&pool, &pore);
        for element in 0..3 {
            // C, N, P of labile, refractory and particulate matter
            let sum = |t: &[f64; N_FIELDS]| {
                t[Field::DomLC as usize + element]
                    + t[Field::DomRC as usize + element]
                    + t[Field::PomC as usize + element]
            };
            assert!((sum(&before) - sum(&after)).abs() / sum(&before) < 1e-13);
        }
        assert!(after[Field::PomC as usize] < before[Field::PomC as usize]);
        assert!(after[Field::DomRC as usize] < before[Field::DomRC as usize]);
        assert!(after[Field::DomLC as usize] > before[Field::DomLC as usize]);
        for f in 0..Field::Si as usize {
            assert_eq!(after[f], before[f], "inorganic fields are untouched");
        }
        // shells dissolve to silicate, and nothing of them is lost
        assert!(after[Field::Opal as usize] < before[Field::Opal as usize]);
        let silica = |t: &[f64; N_FIELDS]| t[Field::Si as usize] + t[Field::Opal as usize];
        assert!((silica(&before) - silica(&after)).abs() / silica(&before) < 1e-13);
    }

    #[test]
    fn hydrolysis_removes_a_tenth_of_the_detritus_per_day() {
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.0);
        pool[Field::PomC as usize] = 1.0;
        for _ in 0..8640 {
            hydrolyse(25.0, &fx.p, &mut pore, &mut pool);
        }
        assert!((pool[Field::PomC as usize] - (-0.1f64).exp()).abs() < 1e-4);
    }

    #[test]
    fn uniform_concentration_stays_uniform() {
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.7);
        let (pool0, pore0) = (pool, pore.clone());
        diffuse_pores(&fx.grid, &fx.vol, &fx.p, &mut pore);
        exchange_surface(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        for f in 0..N_DISSOLVED {
            assert!((pool[f] / pool0[f] - 1.0).abs() < 1e-12);
            for slot in 0..fx.grid.n_porous() {
                assert!((pore.f[f][slot] / pore0.f[f][slot] - 1.0).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn oxygen_spike_spreads_to_neighbours_only() {
        let fx = fixture();
        let (_, mut pore) = uniform_state(&fx, 0.0);
        let centre = fx.grid.slot(30, 38).unwrap(); // sand, one row below the surface
        pore.f[Field::O2 as usize][centre] = 1e-6;
        diffuse_pores(&fx.grid, &fx.vol, &fx.p, &mut pore);
        for slot in 0..fx.grid.n_porous() {
            let (x, y) = fx.grid.slot_xy(slot);
            let near = (x as i64 - 30).abs() + (y as i64 - 38).abs() == 1;
            let amount = pore.f[Field::O2 as usize][slot];
            if slot == centre {
                assert!(amount < 1e-6 && amount > 0.9e-6);
            } else if near {
                assert!(amount > 0.0, "neighbour ({x}, {y}) got nothing");
            } else {
                assert_eq!(amount, 0.0, "({x}, {y}) is not a neighbour");
            }
        }
    }

    #[test]
    fn surface_exchange_reaches_only_slots_that_touch_water() {
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.0);
        pool[Field::No3 as usize] = 1.0;
        exchange_surface(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        for slot in 0..fx.grid.n_porous() {
            let got = pore.f[Field::No3 as usize][slot] > 0.0;
            assert_eq!(got, fx.grid.water_faces(slot) > 0);
        }
        assert!(pool[Field::No3 as usize] < 1.0);
        assert_eq!(pore.f[Field::PomC as usize].iter().sum::<f64>(), 0.0);
    }

    #[test]
    fn detritus_lands_on_upward_surfaces_and_prefers_still_water() {
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.0);
        pool[Field::PomC as usize] = 1.0;
        pool[Field::PomN as usize] = 0.2;
        settle_pom(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        for slot in 0..fx.grid.n_porous() {
            let got = pore.f[Field::PomC as usize][slot] > 0.0;
            assert_eq!(got, fx.grid.open_above(slot));
        }
        let sheltered = fx.grid.slot(POCKET.0, 30).unwrap(); // floor of the cup
        let exposed = fx.grid.slot(10, 37).unwrap(); // open sand
        assert!(pore.f[Field::PomC as usize][sheltered] > pore.f[Field::PomC as usize][exposed]);
        let ratio = pore.f[Field::PomN as usize][exposed] / pore.f[Field::PomC as usize][exposed];
        assert!((ratio - 0.2).abs() < 1e-12, "nitrogen settles with its carbon");
    }
}
