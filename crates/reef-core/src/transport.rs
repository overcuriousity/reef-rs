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
use crate::plume::{N_PLUME, plume_index};

const DAY_S: f64 = 86400.0;

/// The fields that are particles rather than dissolved matter.
const PARTICLES: [Field; 4] = [Field::PomC, Field::PomN, Field::PomP, Field::Opal];

/// Whether a porous slot is sand. Not for insides, which are always rock.
fn is_sand(grid: &Grid, slot: usize) -> bool {
    let (x, y) = grid.slot_xy(slot);
    grid.kind(x, y) == CellKind::Sand
}

/// Every pair of slots that exchange dissolved matter, with how much moves between them per
/// step and per unit of concentration difference. Depends only on the layout, so compute it once.
///
/// First the pairs of neighbouring porous cells, in `Grid::porous_pairs` order, then one pair
/// (back, inside) per rock cell, in `Grid::inside_pairs` order, then one pair (face, inside)
/// per rock cell, in `Grid::face_inside_pairs` order. A face and its back share no pair.
pub fn pore_pairs(grid: &Grid, vol: &Volumes, p: &Params) -> Vec<(u32, u32, f64)> {
    pore_pairs_open(grid, &[], vol, p)
}

/// `pore_pairs` around corals: sand is flushed only where it touches open water
/// (`Grid::is_open`; `filled` marks the water cells corals fill, an empty slice none).
pub fn pore_pairs_open(grid: &Grid, filled: &[bool], vol: &Volumes, p: &Params) -> Vec<(u32, u32, f64)> {
    let ph = &p.physics;
    let porosity = |sand: bool| if sand { ph.porosity_sand } else { ph.porosity_rock };
    let mut pairs: Vec<(u32, u32, f64)> = grid
        .porous_pairs()
        .into_iter()
        .map(|(a, b)| {
            let (sand_a, sand_b) = (is_sand(grid, a as usize), is_sand(grid, b as usize));
            let phi = porosity(sand_a).min(porosity(sand_b));
            // water moving through the pores mixes them faster than diffusion alone, but in
            // sand only near the bed surface; between rock and sand the slower of the two decides
            let (flush, share) = match (sand_a, sand_b) {
                (true, true) => {
                    let faces = |slot: u32| grid.water_faces_open(slot as usize, filled);
                    let wet = faces(a) > 0 || faces(b) > 0;
                    (if wet { ph.flush_sand } else { 1.0 }, 1.0)
                }
                (false, false) => (ph.flush_rock, ph.rock_surface_share),
                _ => (ph.flush_rock.min(ph.flush_sand), 1.0),
            };
            // two rock surfaces meet only through their thin skins, which hold the share
            // `rock_surface_share` of the cells' pore water
            let d_eff = ph.d_solute * phi * phi * flush;
            (a, b, d_eff * vol.face_m2 / CELL_M * DT_S * share)
        })
        .collect();
    // A rock's inside exchanges with its skin by molecular diffusion through the porous rock
    // (Boudreau's tortuosity, no flushing) over the outline area of its real pieces,
    // 2·D_s·φ·σ·area over a depth of 1/(2σ): the back over the outline less the face
    // (σ·V − A_face), the face over its own area.
    let phi = ph.porosity_rock;
    let d_s = ph.d_solute / (1.0 - (phi * phi).ln());
    let per_m2 = 2.0 * d_s * phi * ph.rock_sigma * DT_S;
    let face_m2 = vol.face_m2_of_cell;
    let back = per_m2 * (ph.rock_sigma * vol.cell_m3 - face_m2);
    pairs.extend(grid.inside_pairs().into_iter().map(|(b, inside)| (b, inside, back)));
    pairs.extend(grid.face_inside_pairs().into_iter().map(|(f, inside)| (f, inside, per_m2 * face_m2)));
    pairs
}

/// Diffusion of the given fields along `pairs` (conductances in m³ per step).
fn diffuse_fields(
    fields: impl Iterator<Item = usize>,
    pairs: &[(u32, u32, f64)],
    pore_water_m3: &[f64],
    pore: &mut PoreFields,
) {
    let n = pore_water_m3.len();
    let mut conc = vec![0.0f64; n];
    let mut delta = vec![0.0f64; n];
    for f in fields {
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

/// Diffusion of dissolved matter between neighbouring porous cells and between each rock's
/// surface and inside, with `pore_pairs` in hand.
pub fn diffuse_with(pairs: &[(u32, u32, f64)], pore_water_m3: &[f64], pore: &mut PoreFields) {
    diffuse_fields(0..N_DISSOLVED, pairs, pore_water_m3, pore);
}

/// Diffusion of dissolved matter between neighbouring porous cells and between each rock's
/// surface and inside.
pub fn diffuse_pores(grid: &Grid, vol: &Volumes, p: &Params, pore: &mut PoreFields) {
    diffuse_with(&pore_pairs(grid, vol, p), &vol.pore_water_m3, pore);
}

/// The thickness of the still layer of water on a surface the current sweeps at `speed_m_s`:
/// thinner where the current is faster, `bl_max` in still water.
pub fn boundary_layer_m(speed_m_s: f64, p: &Params) -> f64 {
    let ph = &p.physics;
    if speed_m_s > 0.0 { (ph.bl_delta0 * (0.1 / speed_m_s).sqrt()).clamp(ph.bl_min, ph.bl_max) } else { ph.bl_max }
}

/// The porous slots that exchange with the open water, each with how much it exchanges per
/// step and per unit of concentration difference.
///
/// A slot with water neighbours in the slice exchanges across those faces; the boundary layer
/// is thinner where the current is faster. Every rock back also faces the water in front of
/// and behind the rock, over the outline area of its real pieces (`rock_sigma` per m³ of
/// cell) less its face's, half of it to each side, so a rock cell with no water neighbour
/// still has a contact; every face meets the water in front of the rock over its area
/// (`Volumes::face_m2_of_cell`). With `beside` (the speeds of the water in front of and
/// behind every cell of the layer) each side's boundary layer follows the current there;
/// without it both sides have the set boundary layer `bl_front`. Insides have none. The
/// porous slots come first, in slot order, then the faces.
pub fn surface_contacts(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params) -> Vec<(u32, f64)> {
    surface_contacts_open(grid, &[], flow, None, vol, p)
}

/// A slot's contact with the open water from what it would exchange per step: a slot cannot
/// hand over more than the difference to the open water, so this is the exact approach to it
/// over one step, which equals `per_step` while that is small.
fn capped(vol: &Volumes, slot: usize, per_step: f64) -> (u32, f64) {
    let water = vol.pore_water_m3[slot];
    (slot as u32, water * (1.0 - (-per_step / water).exp()))
}

/// The glass tiles' contacts with the open water, numbered from `base` in the vectors of `vol`:
/// each open tile meets the water at the pane over its open area, through the boundary layer
/// of the current there (`at_pane`, the speeds of the front layer's slab at the glass, mean
/// over the tile's open cells). A tile with no open cell has none.
pub fn glass_contacts(
    cfg: &crate::config::WorldConfig,
    front: &Grid,
    filled_front: &[bool],
    at_pane: &Flow,
    base: usize,
    vol: &Volumes,
    p: &Params,
) -> Vec<(u32, f64)> {
    let filled = Some(filled_front);
    let area = crate::glass::tile_area_m2(cfg);
    (0..crate::glass::n_tiles(front.w, front.h))
        .filter_map(|t| {
            let share = crate::glass::open_share(front, filled, t);
            if share <= 0.0 || vol.pore_water_m3[base + t] <= 0.0 {
                return None;
            }
            let open: Vec<f64> = crate::glass::tile_cells(t, front.w, front.h)
                .filter(|&(x, y)| {
                    front.kind(x, y) == CellKind::Water
                        && !filled.is_some_and(|f| f.get(y * front.w + x) == Some(&true))
                })
                .map(|(x, y)| at_pane.speed[y * front.w + x] as f64)
                .collect();
            let speed = open.iter().sum::<f64>() / open.len() as f64;
            let per_step = p.physics.d_solute / boundary_layer_m(speed, p) * share * area * DT_S;
            Some(capped(vol, base + t, per_step))
        })
        .collect()
}

/// `surface_contacts` around corals: only faces to open water count (`Grid::is_open`;
/// `filled` marks the water cells corals fill, an empty slice none), so rock or sand beside
/// a coral exchanges less.
pub fn surface_contacts_open(
    grid: &Grid,
    filled: &[bool],
    flow: &Flow,
    beside: Option<(&Flow, &Flow)>,
    vol: &Volumes,
    p: &Params,
) -> Vec<(u32, f64)> {
    let ph = &p.physics;
    // the contact of a rock back with the water in front of and behind it, per metre of
    // boundary layer on each side
    let face_m2 = vol.face_m2_of_cell;
    let sides = ph.d_solute * (ph.rock_sigma * vol.cell_m3 - face_m2) * DT_S;
    let front_layer = |slot: usize| match beside {
        None => ph.bl_front,
        Some((before, _)) => {
            let (x, y) = grid.slot_xy(slot);
            boundary_layer_m(before.speed[y * grid.w + x] as f64, p)
        }
    };
    let capped = |slot: usize, per_step: f64| capped(vol, slot, per_step);
    let mut contacts = Vec::new();
    for slot in 0..grid.n_porous() {
        let faces = grid.water_faces_open(slot, filled);
        let sand = is_sand(grid, slot);
        let mut per_step = if sand {
            0.0
        } else {
            match beside {
                None => sides / ph.bl_front,
                Some((before, behind)) => {
                    let (x, y) = grid.slot_xy(slot);
                    let cell = y * grid.w + x;
                    let layer = |f: &Flow| boundary_layer_m(f.speed[cell] as f64, p);
                    0.5 * sides * (1.0 / layer(before) + 1.0 / layer(behind))
                }
            }
        };
        if faces > 0 {
            let exposure = flow.exposure_open(grid, slot, filled);
            let delta = boundary_layer_m(exposure, p);
            // the true surface of rock and sand is rougher, so larger, than the cell faces
            let roughness = if sand { ph.surface_sand } else { ph.surface_rock };
            per_step += ph.d_solute / delta * vol.face_m2 * faces as f64 * roughness * DT_S;
        }
        if per_step == 0.0 {
            continue;
        }
        contacts.push(capped(slot, per_step));
    }
    for (back, face) in grid.face_pairs() {
        let per_step = ph.d_solute / front_layer(back as usize) * face_m2 * DT_S;
        contacts.push(capped(face as usize, per_step));
    }
    contacts
}

/// Exchange between open water and the porous cells touching it, with `surface_contacts` in hand.
pub fn exchange_with(contacts: &[(u32, f64)], vol: &Volumes, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    exchange_with_plume(contacts, &[], vol, pore, pool);
}

/// `exchange_with` where the water at each contact holds the corals' plumes: `excess` gives,
/// in the order of `contacts`, what the plumes add to the open water there per plume field
/// (`plume::PLUME_FIELDS`), and the films meet the open water's concentration plus that,
/// never below 0. Empty `excess` means no plume. What moves is still taken from or added to
/// the open water.
pub fn exchange_with_plume(
    contacts: &[(u32, f64)],
    excess: &[[f64; N_PLUME]],
    vol: &Volumes,
    pore: &mut PoreFields,
    pool: &mut [f64; N_FIELDS],
) {
    assert!(excess.is_empty() || excess.len() == contacts.len(), "one excess per contact");
    for f in 0..N_DISSOLVED {
        let c_pool = pool[f] / vol.pool_m3;
        let k = if excess.is_empty() { None } else { plume_index(f) };
        let mut into_pool = 0.0;
        for (i, &(slot, conductance)) in contacts.iter().enumerate() {
            let slot = slot as usize;
            let c_water = match k {
                Some(k) => (c_pool + excess[i][k]).max(0.0),
                None => c_pool,
            };
            let flux = conductance * (c_water - pore.f[f][slot] / vol.pore_water_m3[slot]);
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

/// The height above the bed at which a layer's speed counts for the shear on the bed: half an
/// environment cell, the centre of the water cell above.
pub const BED_HEIGHT_M: f64 = crate::config::CELL_M / 2.0;

/// The shear of the water on an upward-facing slot, Pa: the wall law from the speed of the
/// open water cell above it at `BED_HEIGHT_M`.
fn bed_shear(grid: &Grid, slot: usize, flow: &Flow, p: &Params) -> f64 {
    let (x, y) = grid.slot_xy(slot);
    let u = flow.speed[(y - 1) * grid.w + x] as f64;
    crate::hydro::bed_shear_pa(u, BED_HEIGHT_M, &p.hydro, p.physics.rho_sw)
}

/// The upward-facing porous cells, each with the volume of water (m³) it clears of particles
/// per step. Particles settle where the shear on the bed is below `hydro.tau_settle_pa`, the
/// more the calmer the water (a share `1 − tau / tau_settle_pa` of `organic.v_settle`).
pub fn landing_sites(grid: &Grid, flow: &Flow, vol: &Volumes, p: &Params) -> Vec<(u32, f64)> {
    landing_sites_open(grid, &[], flow, vol, p)
}

/// `landing_sites` around corals: particles land only where the cell above is open water
/// (`Grid::is_open`; `filled` marks the water cells corals fill, an empty slice none).
pub fn landing_sites_open(grid: &Grid, filled: &[bool], flow: &Flow, vol: &Volumes, p: &Params) -> Vec<(u32, f64)> {
    let mut sites = Vec::new();
    for slot in 0..grid.n_porous() {
        if !grid.open_above_open(slot, filled) {
            continue;
        }
        let share = 1.0 - bed_shear(grid, slot, flow, p) / p.hydro.tau_settle_pa;
        if share > 0.0 {
            sites.push((slot as u32, p.organic.v_settle * share * vol.face_m2 * DT_S));
        }
    }
    sites
}

/// Where the water lifts settled particles: every upward-facing porous slot open to the water
/// above whose bed shear exceeds `hydro.tau_lift_pa`, and the drawn face of such a rock cell,
/// each with the share of its particles lifted per step, `lift_rate · (tau / tau_lift − 1)`
/// a day (Partheniades-Krone), at most all. Insides and sand below the top are never lifted.
pub fn lift_sites(grid: &Grid, filled: &[bool], flow: &Flow, p: &Params) -> Vec<(u32, f64)> {
    let mut sites = Vec::new();
    for slot in 0..grid.n_porous() {
        if !grid.open_above_open(slot, filled) {
            continue;
        }
        let tau = bed_shear(grid, slot, flow, p);
        if tau <= p.hydro.tau_lift_pa {
            continue;
        }
        let share = (p.hydro.lift_rate * (tau / p.hydro.tau_lift_pa - 1.0) * DT_S / 86400.0).min(1.0);
        sites.push((slot as u32, share));
        if let Some(face) = grid.face_of(slot) {
            sites.push((face as u32, share));
        }
    }
    sites
}

/// Lifting of settled particles into the open water, with `lift_sites` in hand: each site's
/// share of its particles moves to the pool.
pub fn lift_with(sites: &[(u32, f64)], pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    for f in PARTICLES.map(|f| f as usize) {
        let mut lifted = 0.0;
        for &(slot, share) in sites {
            let amount = pore.f[f][slot as usize] * share;
            pore.f[f][slot as usize] -= amount;
            lifted += amount;
        }
        pool[f] += lifted;
    }
}

/// Settling of particulate matter, with `landing_sites` in hand.
pub fn settle_with(sites: &[(u32, f64)], pool_m3: f64, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    for f in PARTICLES.map(|f| f as usize) {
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

/// Particles formed on a rock's skin work their way into the rock: the share `rate` of the
/// particles of every rock back and face moves to its inside. `rate = k_trap · DT_S / 86400`.
pub fn trap_with(grid: &Grid, rate: f64, pore: &mut PoreFields) {
    for (skin, inside) in grid.inside_pairs().into_iter().chain(grid.face_inside_pairs()) {
        let (skin, inside) = (skin as usize, inside as usize);
        for f in PARTICLES {
            let field = &mut pore.f[f as usize];
            let moved = field[skin] * rate;
            field[skin] -= moved;
            field[inside] += moved;
        }
    }
}

/// Every pair of neighbouring sand cells with how many particles move between them per step
/// and per unit of concentration difference: the bed is stirred by water moving through it and
/// by animals. Depends only on the layout, so compute it once.
pub fn sand_mix_pairs(grid: &Grid, vol: &Volumes, p: &Params) -> Vec<(u32, u32, f64)> {
    let conductance = p.organic.d_mix_sand * p.physics.porosity_sand * vol.face_m2 / CELL_M * DT_S;
    grid.porous_pairs()
        .into_iter()
        .filter(|&(a, b)| is_sand(grid, a as usize) && is_sand(grid, b as usize))
        .map(|(a, b)| (a, b, conductance))
        .collect()
}

/// Mixing of particles between neighbouring sand cells, with `sand_mix_pairs` in hand.
pub fn mix_particles_with(pairs: &[(u32, u32, f64)], pore_water_m3: &[f64], pore: &mut PoreFields) {
    diffuse_fields(PARTICLES.into_iter().map(|f| f as usize), pairs, pore_water_m3, pore);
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
    use crate::testutil::{POCKET, fixture, pocket_grid, random_state, totals, uniform_state};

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
        trap_with(&fx.grid, 0.3, &mut pore);
        assert!(max_rel_diff(&before, &totals(&pool, &pore)) < 1e-13, "trap");
        mix_particles_with(&sand_mix_pairs(&fx.grid, &fx.vol, &fx.p), &fx.vol.pore_water_m3, &mut pore);
        assert!(max_rel_diff(&before, &totals(&pool, &pore)) < 1e-13, "particle mixing");
    }

    /// The reference tank's layout with its volumes: it has rock on sand, which the pocket
    /// tank has not.
    fn reference_layout() -> (Grid, Volumes, Params) {
        let cfg = crate::config::WorldConfig::reference(7);
        let grid = crate::layout::generate_layout(&cfg);
        let p = Params::default_params();
        let vol = Volumes::new(&cfg, &grid, &p, 1.0);
        (grid, vol, p)
    }

    #[test]
    fn in_plane_conductances_use_kind_porosity() {
        let (grid, vol, p) = reference_layout();
        let ph = &p.physics;
        let pairs = pore_pairs(&grid, &vol, &p);
        let in_plane = grid.porous_pairs();
        assert_eq!(pairs.len(), in_plane.len() + grid.n_inside() + grid.n_face());
        let (mut rock_rock, mut rock_sand, mut sand_sand) = (0, 0, 0);
        for (&(a, b, conductance), &(pa, pb)) in pairs.iter().zip(&in_plane) {
            assert_eq!((a, b), (pa, pb));
            let (sa, sb) = (is_sand(&grid, a as usize), is_sand(&grid, b as usize));
            let expected = if !sa && !sb {
                rock_rock += 1;
                2e-9 * 0.16 * 3.0 * 0.20 * vol.face_m2 / CELL_M * DT_S
            } else {
                // the formula before plan 5, porosity by cell kind
                let phi = |sand: bool| if sand { ph.porosity_sand } else { ph.porosity_rock };
                let flush = |sand: bool| if sand { ph.flush_sand } else { ph.flush_rock };
                let porosity = phi(sa).min(phi(sb));
                let f = if sa && sb {
                    sand_sand += 1;
                    let wet = grid.water_faces(a as usize) > 0 || grid.water_faces(b as usize) > 0;
                    if wet { ph.flush_sand } else { 1.0 }
                } else {
                    rock_sand += 1;
                    flush(sa).min(flush(sb))
                };
                ph.d_solute * porosity * porosity * f * vol.face_m2 / CELL_M * DT_S
            };
            assert!((conductance / expected - 1.0).abs() < 1e-14, "pair ({a}, {b}): {conductance} vs {expected}");
        }
        assert!(rock_rock > 0 && rock_sand > 0 && sand_sand > 0, "{rock_rock} {rock_sand} {sand_sand}");
        // hand-computed from the default parameters, independently of the formula above
        let conductance_of = |want: &dyn Fn(bool, bool, bool) -> bool| {
            pairs
                .iter()
                .zip(&in_plane)
                .find(|&(_, &(a, b))| {
                    let (sa, sb) = (is_sand(&grid, a as usize), is_sand(&grid, b as usize));
                    let wet = grid.water_faces(a as usize) > 0 || grid.water_faces(b as usize) > 0;
                    want(sa, sb, wet)
                })
                .unwrap()
                .0
                .2
        };
        let rock_sand = conductance_of(&|sa, sb, _| sa != sb);
        let literal = 2e-9 * 0.16 * 3.0 * vol.face_m2 / CELL_M * DT_S;
        assert!((rock_sand / literal - 1.0).abs() < 1e-14, "rock-sand {rock_sand} vs {literal}");
        let wet_sand = conductance_of(&|sa, sb, wet| sa && sb && wet);
        let literal = 2e-9 * 0.1764 * 3.5 * vol.face_m2 / CELL_M * DT_S;
        assert!((wet_sand / literal - 1.0).abs() < 1e-14, "wet sand-sand {wet_sand} vs {literal}");
        let skins: Vec<(u32, u32)> = pairs[in_plane.len()..].iter().map(|&(a, b, _)| (a, b)).collect();
        let mut want = grid.inside_pairs();
        want.extend(grid.face_inside_pairs());
        assert_eq!(skins, want, "backs with their insides, then faces with theirs");
    }

    #[test]
    fn an_inside_exchanges_only_with_its_back_and_face() {
        let fx = fixture();
        let (_, mut pore) = uniform_state(&fx, 0.0);
        let surface = fx.grid.slot(25, 25).unwrap();
        let inside = fx.grid.inside_of(surface).unwrap();
        let face = fx.grid.face_of(surface).unwrap();
        pore.f[Field::O2 as usize][inside] = 1e-6;
        diffuse_pores(&fx.grid, &fx.vol, &fx.p, &mut pore);
        for slot in 0..fx.grid.n_slots() {
            let amount = pore.f[Field::O2 as usize][slot];
            if slot == inside {
                assert!(amount < 1e-6 && amount > 0.99e-6, "{amount}");
            } else if slot == surface || slot == face {
                assert!(amount > 0.0);
            } else {
                assert_eq!(amount, 0.0, "slot {slot}");
            }
        }
        assert!((pore.f[Field::O2 as usize].iter().sum::<f64>() / 1e-6 - 1.0).abs() < 1e-13);
    }

    #[test]
    fn the_inside_rate_is_the_derived_one() {
        let fx = fixture();
        let ph = &fx.p.physics;
        let pairs = pore_pairs(&fx.grid, &fx.vol, &fx.p);
        let (surface, inside, conductance) = *pairs.iter().find(|&&(_, b, _)| fx.grid.is_inside(b as usize)).unwrap();
        assert_eq!(fx.grid.inside_of(surface as usize), Some(inside as usize));
        let per_day = conductance / fx.vol.pore_water_m3[inside as usize] / DT_S * DAY_S;
        let phi = ph.porosity_rock;
        let d_s = ph.d_solute / (1.0 - (phi * phi).ln());
        // the back meets its inside over the outline less the face's area
        let outline = ph.rock_sigma * fx.vol.cell_m3;
        let back_share = 1.0 - fx.vol.face_m2_of_cell / outline;
        let derived = 2.0 * d_s * ph.rock_sigma * ph.rock_sigma / (1.0 - ph.rock_surface_share) * back_share * DAY_S;
        assert!((per_day / derived - 1.0).abs() < 1e-12, "{per_day} vs {derived}");
        // 3.43 per day over the whole outline, 8.9 % of which is the face in this 0.3 m tank
        assert!((per_day / (3.43 * back_share) - 1.0).abs() < 0.01, "{per_day} per day");
        // every rock cell's back has the same pair
        let backs = |&&(a, b, _): &&(u32, u32, f64)| fx.grid.is_inside(b as usize) && !fx.grid.is_face(a as usize);
        assert!(pairs.iter().filter(backs).all(|&(_, _, g)| g == conductance));
    }

    #[test]
    fn a_hidden_rock_cell_touches_the_pool_through_its_front() {
        let fx = fixture();
        let hidden = fx.grid.slot(25, 25).unwrap();
        assert_eq!(fx.grid.water_faces(hidden), 0);
        let contacts = surface_contacts(&fx.grid, &fx.flow, &fx.vol, &fx.p);
        let ph = &fx.p.physics;
        // the back's outline is the whole outline less its face's area
        let front = ph.d_solute / ph.bl_front * (ph.rock_sigma * fx.vol.cell_m3 - fx.vol.face_m2_of_cell) * DT_S;
        let water = fx.vol.pore_water_m3[hidden];
        let (_, got) = *contacts.iter().find(|&&(s, _)| s as usize == hidden).expect("the hidden cell has a contact");
        assert!((got / (water * (1.0 - (-front / water).exp())) - 1.0).abs() < 1e-14);
        // by hand: 2e-9 / 7.6e-4 · 150 · V · 10 s on the surface water 0.2 · 0.4 · V is 0.0493 per
        // step, the same on the back's share of both; after the exact-approach cap, 83 per day
        // of the back's crowding water
        assert!((front / water / 0.0493 - 1.0).abs() < 1e-3, "{} per step", front / water);
        let per_day = got / fx.vol.crowd_m3[hidden] / DT_S * DAY_S;
        assert!((per_day / 83.0 - 1.0).abs() < 5e-3, "{per_day} per day");
        let inside = fx.grid.inside_of(hidden).unwrap();
        assert!(contacts.iter().all(|&(s, _)| !fx.grid.is_inside(s as usize)), "insides get none");
        assert!(!contacts.iter().any(|&(s, _)| s as usize == inside));
        // an exposed rock cell gets both terms
        let exposed = fx.grid.slot(24, 25).unwrap();
        assert!(fx.grid.water_faces(exposed) > 0);
        let (_, both) = *contacts.iter().find(|&&(s, _)| s as usize == exposed).unwrap();
        assert!(both > got);
    }

    /// The explicit diffusion step overdraws a slot when the conductances of its pairs add up
    /// to its pore water or more. On the reference tank every slot stays far below that, for
    /// dissolved matter and for particles mixing in the sand.
    #[test]
    fn no_slot_can_be_overdrawn_by_diffusion() {
        let (grid, vol, p) = reference_layout();
        let worst = |pairs: &[(u32, u32, f64)]| {
            let mut sum = vec![0.0f64; grid.n_slots()];
            for &(a, b, conductance) in pairs {
                sum[a as usize] += conductance;
                sum[b as usize] += conductance;
            }
            sum.iter().zip(&vol.pore_water_m3).map(|(g, w)| g / w).fold(0.0, f64::max)
        };
        let dissolved = worst(&pore_pairs(&grid, &vol, &p));
        assert!(dissolved > 0.0 && dissolved < 0.5, "dissolved: {dissolved}");
        let particles = worst(&sand_mix_pairs(&grid, &vol, &p));
        assert!(particles > 0.0 && particles < 0.5, "particles: {particles}");
    }

    #[test]
    fn a_hidden_film_keeps_its_surface_oxic() {
        let fx = fixture();
        let o2 = Field::O2 as usize;
        let (mut pool, mut pore) = uniform_state(&fx, 0.212);
        let hidden = fx.grid.slot(25, 25).unwrap();
        let pairs = pore_pairs(&fx.grid, &fx.vol, &fx.p);
        let contacts = surface_contacts(&fx.grid, &fx.flow, &fx.vol, &fx.p);
        // today's lit-film oxygen use, on the whole cell's pore water
        let sink = 6.7 * fx.vol.crowd_m3[hidden] * DT_S / DAY_S;
        let conc = |pore: &PoreFields| pore.f[o2][hidden] / fx.vol.pore_water_m3[hidden];
        let mut last = conc(&pore);
        for step in 0..30_000 {
            pool[o2] = 0.212 * fx.vol.pool_m3;
            diffuse_with(&pairs, &fx.vol.pore_water_m3, &mut pore);
            exchange_with(&contacts, &fx.vol, &mut pore, &mut pool);
            pore.f[o2][hidden] = (pore.f[o2][hidden] - sink).max(0.0);
            if step % 1000 == 999 {
                let now = conc(&pore);
                if (now - last).abs() < 1e-9 {
                    break;
                }
                last = now;
            }
        }
        let now = conc(&pore);
        assert!((now - last).abs() < 1e-9, "not steady: {last} -> {now}");
        assert!(now > 0.10, "surface O2 {now}");
    }

    #[test]
    fn deep_sand_is_not_flushed() {
        let fx = fixture();
        let ph = &fx.p.physics;
        let pairs = pore_pairs(&fx.grid, &fx.vol, &fx.p);
        let find = |a: (usize, usize), b: (usize, usize)| {
            let (a, b) = (fx.grid.slot(a.0, a.1).unwrap() as u32, fx.grid.slot(b.0, b.1).unwrap() as u32);
            pairs.iter().find(|&&(pa, pb, _)| (pa, pb) == (a, b)).unwrap().2
        };
        let plain = ph.d_solute * ph.porosity_sand * ph.porosity_sand * fx.vol.face_m2 / CELL_M * DT_S;
        // the bed surface is row 37; rows 38 and 39 lie below it
        assert!((find((10, 38), (10, 39)) / plain - 1.0).abs() < 1e-14);
        assert!((find((10, 39), (11, 39)) / plain - 1.0).abs() < 1e-14);
        assert!((find((10, 37), (10, 38)) / (plain * ph.flush_sand) - 1.0).abs() < 1e-14);
    }

    #[test]
    fn a_face_exchanges_with_its_inside_and_the_open_water_only() {
        let fx = fixture();
        let ph = &fx.p.physics;
        let (_, mut pore) = uniform_state(&fx, 0.0);
        let back = fx.grid.slot(25, 25).unwrap();
        let (face, inside) = (fx.grid.face_of(back).unwrap(), fx.grid.inside_of(back).unwrap());
        pore.f[Field::O2 as usize][face] = 1e-9;
        diffuse_pores(&fx.grid, &fx.vol, &fx.p, &mut pore);
        for slot in 0..fx.grid.n_slots() {
            let amount = pore.f[Field::O2 as usize][slot];
            if slot == face {
                assert!(amount < 1e-9 && amount > 0.9e-9, "{amount}");
            } else if slot == inside {
                assert!(amount > 0.0);
            } else {
                assert_eq!(amount, 0.0, "slot {slot}");
            }
        }
        assert!((pore.f[Field::O2 as usize].iter().sum::<f64>() / 1e-9 - 1.0).abs() < 1e-13);
        // over the face's area, as the back over its outline
        let pairs = pore_pairs(&fx.grid, &fx.vol, &fx.p);
        let &(_, _, g) = pairs.iter().find(|&&(a, b, _)| a as usize == face && b as usize == inside).unwrap();
        let phi = ph.porosity_rock;
        let d_s = ph.d_solute / (1.0 - (phi * phi).ln());
        let want = 2.0 * d_s * phi * ph.rock_sigma * fx.vol.face_m2_of_cell * DT_S;
        assert!((g / want - 1.0).abs() < 1e-12, "{g} vs {want}");
        // and with the water in front of it, over its area, through the set boundary layer
        let contacts = surface_contacts(&fx.grid, &fx.flow, &fx.vol, &fx.p);
        let &(_, got) = contacts.iter().find(|&&(s, _)| s as usize == face).expect("the face has a contact");
        let per_step = ph.d_solute / ph.bl_front * fx.vol.face_m2_of_cell * DT_S;
        let water = fx.vol.pore_water_m3[face];
        assert!((got / (water * (1.0 - (-per_step / water).exp())) - 1.0).abs() < 1e-14);
        let faces = contacts.iter().filter(|&&(s, _)| fx.grid.is_face(s as usize)).count();
        assert_eq!(faces, fx.grid.n_face(), "every face meets the water in front of the rock");
    }

    #[test]
    fn faces_trap_particles_into_their_inside() {
        let fx = fixture();
        let (_, mut pore) = uniform_state(&fx, 0.0);
        let back = fx.grid.slot(25, 25).unwrap();
        let (face, inside) = (fx.grid.face_of(back).unwrap(), fx.grid.inside_of(back).unwrap());
        pore.f[Field::PomC as usize][face] = 1.0;
        let rate = fx.p.organic.k_trap * DT_S / DAY_S;
        for _ in 0..8640 {
            trap_with(&fx.grid, rate, &mut pore);
        }
        let held = |s: usize| pore.f[Field::PomC as usize][s];
        assert!((held(face) - (-0.02f64).exp()).abs() < 1e-4, "{}", held(face));
        assert!((held(face) + held(inside) - 1.0).abs() < 1e-13);
        assert_eq!(held(back), 0.0, "nothing goes to the back");
    }

    #[test]
    fn particles_move_inside_and_nothing_is_lost() {
        let fx = fixture();
        let (_, mut pore) = uniform_state(&fx, 0.0);
        let surface = fx.grid.slot(25, 25).unwrap();
        let inside = fx.grid.inside_of(surface).unwrap();
        let sand = fx.grid.slot(10, 37).unwrap();
        let fields = [Field::PomC, Field::PomN, Field::PomP, Field::Opal].map(|f| f as usize);
        for f in fields {
            pore.f[f][surface] = 1.0;
            pore.f[f][sand] = 1.0;
        }
        pore.f[Field::DomLC as usize][surface] = 1.0;
        let rate = fx.p.organic.k_trap * DT_S / DAY_S;
        for _ in 0..8640 {
            trap_with(&fx.grid, rate, &mut pore);
        }
        for f in fields {
            assert!((pore.f[f][surface] - (-0.02f64).exp()).abs() < 1e-4, "{}", pore.f[f][surface]);
            assert!((pore.f[f][surface] + pore.f[f][inside] - 1.0).abs() < 1e-13);
            assert_eq!(pore.f[f][sand], 1.0, "sand keeps its particles");
        }
        assert_eq!(pore.f[Field::DomLC as usize][surface], 1.0, "dissolved matter is not trapped");
    }

    #[test]
    fn particles_mix_into_the_bed() {
        // the pocket tank with one rock cell sitting on the sand
        let base = pocket_grid();
        let mut kinds: Vec<CellKind> = (0..base.w * base.h).map(|i| base.kind(i % base.w, i / base.w)).collect();
        kinds[36 * base.w + 10] = CellKind::Rock;
        let grid = Grid::new(base.w, base.h, kinds);
        let p = Params::default_params();
        let cfg = crate::config::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let vol = Volumes::new(&cfg, &grid, &p, 1.0);
        let pairs = sand_mix_pairs(&grid, &vol, &p);
        let ph = &p.physics;
        let expected = p.organic.d_mix_sand * ph.porosity_sand * vol.face_m2 / CELL_M * DT_S;
        assert!(pairs.iter().all(|&(a, b, g)| {
            is_sand(&grid, a as usize) && is_sand(&grid, b as usize) && (g / expected - 1.0).abs() < 1e-14
        }));
        let mut pore = PoreFields::new(grid.n_slots());
        let rock = grid.slot(10, 36).unwrap();
        for x in 0..grid.w {
            pore.f[Field::PomC as usize][grid.slot(x, 37).unwrap()] = 1.0;
        }
        pore.f[Field::PomC as usize][rock] = 1.0;
        mix_particles_with(&pairs, &vol.pore_water_m3, &mut pore);
        let pom = &pore.f[Field::PomC as usize];
        for x in 0..grid.w {
            assert!(pom[grid.slot(x, 38).unwrap()] > 0.0, "row 38 at {x}");
            assert_eq!(pom[grid.slot(x, 39).unwrap()], 0.0, "one step reaches one row");
        }
        assert_eq!(pom[rock], 1.0, "rock keeps its particles");
        assert_eq!(pom[grid.inside_of(rock).unwrap()], 0.0);
        assert!((pom.iter().sum::<f64>() - (grid.w + 1) as f64).abs() < 1e-12);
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
            for slot in 0..fx.grid.n_slots() {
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
    fn surface_exchange_reaches_only_slots_that_touch_water_and_rock_surfaces() {
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.0);
        pool[Field::No3 as usize] = 1.0;
        exchange_surface(&fx.grid, &fx.flow, &fx.vol, &fx.p, &mut pore, &mut pool);
        for slot in 0..fx.grid.n_slots() {
            let got = pore.f[Field::No3 as usize][slot] > 0.0;
            // rock backs meet the water in front of and behind the rock as well, and every face
            // the water in front of it
            let rock_skin = fx.grid.inside_of(slot).is_some() || fx.grid.is_face(slot);
            assert_eq!(got, fx.grid.water_faces(slot) > 0 || rock_skin, "slot {slot}");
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
        for slot in 0..fx.grid.n_slots() {
            let got = pore.f[Field::PomC as usize][slot] > 0.0;
            assert!(!got || fx.grid.open_above(slot), "slot {slot}");
        }
        let sheltered = fx.grid.slot(POCKET.0, 30).unwrap(); // floor of the cup
        let exposed = fx.grid.slot(10, 37).unwrap(); // open sand
        assert!(pore.f[Field::PomC as usize][sheltered] > 0.0, "the still cup catches detritus");
        assert!(pore.f[Field::PomC as usize][sheltered] > pore.f[Field::PomC as usize][exposed]);
        let ratio = pore.f[Field::PomN as usize][sheltered] / pore.f[Field::PomC as usize][sheltered];
        assert!((ratio - 0.2).abs() < 1e-12, "nitrogen settles with its carbon");
    }

    /// A film slot whose contact brings its pore water fully to the water outside in one step
    /// ends at the open water's concentration plus the plume there, never below 0; what it
    /// took is missing from the open water.
    #[test]
    fn films_meet_it() {
        use crate::plume::{N_PLUME, plume_index};
        let fx = fixture();
        let (mut pool, mut pore) = uniform_state(&fx, 0.5);
        let slot = 3usize;
        let contacts = [(slot as u32, fx.vol.pore_water_m3[slot])];
        let mut excess = [[0.0; N_PLUME]];
        let (o2, po4, no2) = (Field::O2 as usize, Field::Po4 as usize, Field::No2 as usize);
        excess[0][plume_index(o2).unwrap()] = 0.2;
        excess[0][plume_index(po4).unwrap()] = -0.9;
        let before = totals(&pool, &pore);
        exchange_with_plume(&contacts, &excess, &fx.vol, &mut pore, &mut pool);
        let conc = |f: usize| pore.f[f][slot] / fx.vol.pore_water_m3[slot];
        assert!((conc(o2) - 0.7).abs() < 1e-12, "{}", conc(o2));
        assert!(conc(po4).abs() < 1e-12, "never below 0: {}", conc(po4));
        assert!((conc(no2) - 0.5).abs() < 1e-12, "a field without a plume");
        let after = totals(&pool, &pore);
        for f in 0..N_FIELDS {
            assert!((after[f] - before[f]).abs() <= 1e-12 * before[f].abs().max(1e-30), "field {f}");
        }
        // without a plume it is the plain exchange
        let (mut pool_a, mut pore_a) = random_state(&fx, 9);
        let (mut pool_b, mut pore_b) = (pool_a, pore_a.clone());
        let contacts = surface_contacts(&fx.grid, &fx.flow, &fx.vol, &fx.p);
        exchange_with(&contacts, &fx.vol, &mut pore_a, &mut pool_a);
        let zero = vec![[0.0; N_PLUME]; contacts.len()];
        exchange_with_plume(&contacts, &zero, &fx.vol, &mut pore_b, &mut pool_b);
        assert_eq!(pool_a, pool_b);
        assert_eq!(pore_a.f, pore_b.f);
    }

    /// The speed at 3 mm above the bed that gives the bed shear `tau` (the wall law inverted).
    fn speed_for(tau: f64, p: &Params) -> f32 {
        let log = (BED_HEIGHT_M / p.hydro.z0_m).ln();
        ((tau / p.physics.rho_sw).sqrt() * log / p.hydro.kappa) as f32
    }

    fn even_flow(fx: &crate::testutil::Fixture, u: f32) -> Flow {
        Flow { speed: vec![u; fx.grid.w * fx.grid.h] }
    }

    #[test]
    fn still_water_settles_at_the_full_rate() {
        let fx = fixture();
        let sites = landing_sites_open(&fx.grid, &[], &even_flow(&fx, 0.0), &fx.vol, &fx.p);
        assert!(!sites.is_empty());
        let full = fx.p.organic.v_settle * fx.vol.face_m2 * DT_S;
        assert!(sites.iter().all(|(_, m3)| (m3 - full).abs() < 1e-18 * full.max(1.0)));
        // half the settling shear: half the rate
        let half = landing_sites_open(
            &fx.grid,
            &[],
            &even_flow(&fx, speed_for(0.5 * fx.p.hydro.tau_settle_pa, &fx.p)),
            &fx.vol,
            &fx.p,
        );
        assert!(half.iter().all(|(_, m3)| (m3 - 0.5 * full).abs() < 1e-6 * full));
    }

    #[test]
    fn nothing_settles_above_the_settling_shear() {
        let fx = fixture();
        let u = speed_for(1.01 * fx.p.hydro.tau_settle_pa, &fx.p);
        assert!(landing_sites_open(&fx.grid, &[], &even_flow(&fx, u), &fx.vol, &fx.p).is_empty());
    }

    #[test]
    fn lifting_needs_more_than_settling_stops() {
        let fx = fixture();
        let between = 0.5 * (fx.p.hydro.tau_settle_pa + fx.p.hydro.tau_lift_pa);
        let flow = even_flow(&fx, speed_for(between, &fx.p));
        assert!(landing_sites_open(&fx.grid, &[], &flow, &fx.vol, &fx.p).is_empty());
        assert!(lift_sites(&fx.grid, &[], &flow, &fx.p).is_empty());
    }

    #[test]
    fn strong_water_lifts_particles_back_into_the_open_water() {
        let fx = fixture();
        // twice the lifting shear: `lift_rate` a day
        let flow = even_flow(&fx, speed_for(2.0 * fx.p.hydro.tau_lift_pa, &fx.p));
        let sites = lift_sites(&fx.grid, &[], &flow, &fx.p);
        assert!(!sites.is_empty());
        let share = fx.p.hydro.lift_rate * DT_S / 86400.0;
        assert!(sites.iter().all(|(_, s)| (s - share).abs() < 1e-6 * share), "{:?}", &sites[..3]);
        // the upward-facing slots, and the drawn faces of upward-facing rock
        for &(slot, _) in &sites {
            let slot = slot as usize;
            assert!(!fx.grid.is_inside(slot));
            let surface = if fx.grid.is_face(slot) { fx.grid.surface_of(slot) } else { slot };
            assert!(fx.grid.open_above(surface), "slot {slot}");
        }
        let (mut pool, mut pore) = random_state(&fx, 3);
        let before = totals(&pool, &pore);
        let (pom_pool, pom_pore) = (pool[Field::PomC as usize], pore.f[Field::PomC as usize].clone());
        lift_with(&sites, &mut pore, &mut pool);
        let after = totals(&pool, &pore);
        for f in 0..N_FIELDS {
            assert!((after[f] - before[f]).abs() <= 1e-12 * before[f].abs().max(1e-30), "field {f}");
        }
        let (slot, s) = (sites[0].0 as usize, sites[0].1);
        assert!((pore.f[Field::PomC as usize][slot] - (1.0 - s) * pom_pore[slot]).abs() <= 1e-15 * pom_pore[slot]);
        assert!(pool[Field::PomC as usize] > pom_pool);
        // nothing dissolved moves
        assert_eq!(
            pool[Field::No3 as usize],
            before[Field::No3 as usize] - pore.f[Field::No3 as usize].iter().sum::<f64>()
        );
    }

    #[test]
    fn particles_inside_rock_are_never_lifted() {
        let (grid, vol, p) = reference_layout();
        let _ = vol;
        let flow = Flow { speed: vec![10.0; grid.w * grid.h] };
        let sites = lift_sites(&grid, &[], &flow, &p);
        assert!(!sites.is_empty());
        assert!(sites.iter().all(|(slot, s)| !grid.is_inside(*slot as usize) && *s <= 1.0));
        // nor sand below the top
        for &(slot, _) in &sites {
            let slot = slot as usize;
            let surface = if grid.is_face(slot) { grid.surface_of(slot) } else { slot };
            assert!(grid.open_above(surface));
        }
    }
}
