//! A stony coral's skeleton: how fast it is laid down, and how the branches grow.
//!
//! Calcification is part of the body's budget (`body::budget` calls `calcify_rate`): it moves
//! calcium and carbonate from the open water into `Colony::skeleton_mol`. Growth spends
//! nothing: a tip advances by one fine cell when the skeleton laid down so far fills the
//! cells the colony would then have.

use std::collections::HashSet;

use crate::config::{FINE, FINE_M, WorldConfig};
use crate::coral::species::{SpeciesDef, Stony};
use crate::coral::{CACO3_G_PER_MOL, CORAL, Colony, CoralCell, FREE, Fine, Occupancy, Tip, touches_water};
use crate::grid::{CellKind, Grid};
use crate::light::LightField;
use crate::rng::{hash64, unit};

/// Tips are tried, and at most one advances, on every `GROW_EVERY`th step (an hour).
pub const GROW_EVERY: u64 = 360;

/// Calcification in mol CaCO3 per m² of tissue per day, from the aragonite saturation of the
/// open water and the light on the tissue (µmol photons per m² per s): none at or below
/// saturation 1, otherwise `calc_k × (omega − 1)^calc_n`, of which the share `calc_dark`
/// runs in the dark and the rest rises with the light to its full value.
pub fn calcify_rate(omega: f64, par: f64, st: &Stony) -> f64 {
    if omega <= 1.0 {
        return 0.0;
    }
    let lit = par.max(0.0) / (par.max(0.0) + st.calc_light_half);
    st.calc_k * (omega - 1.0).powf(st.calc_n) * (st.calc_dark + (1.0 - st.calc_dark) * lit)
}

/// The CaCO3 that fills one fine cell of a colony `depth_m` deep, mol.
pub fn cell_mol(depth_m: f64, st: &Stony) -> f64 {
    FINE_M * FINE_M * depth_m * st.skel_fill * st.skel_density / CACO3_G_PER_MOL
}

/// The direction of an angle (radians, 0 = straight up, positive to the right) in fine cells.
fn dir(angle: f32) -> (f32, f32) {
    (angle.sin(), -angle.cos())
}

/// The fine cells of the disc of radius `r` around (cx, cy).
fn disc(cx: i64, cy: i64, r: f64) -> Vec<(i64, i64)> {
    let reach = r.ceil() as i64;
    let mut cells = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            if (dx * dx + dy * dy) as f64 <= r * r {
                cells.push((cx + dx, cy + dy));
            }
        }
    }
    cells
}

/// The light (PAR) of the fine cell at (x, y), 0 outside the tank.
fn par_at(light: &LightField, w: usize, h: usize, x: f32, y: f32) -> f64 {
    let (x, y) = (x.round() as i64, y.round() as i64);
    if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
        return 0.0;
    }
    LightField::par(&light.cell[y as usize * w + x as usize])
}

/// A tip's next place and the fine cells it would newly take.
type Claim = ((f32, f32), Vec<(usize, usize)>);

/// The new cells a tip would claim by moving one cell along `angle`, with its next place, or
/// `None` if the disc there may not be built: it would touch rock, sand, the tank's edge or
/// the surface row, come within one cell of another colony, or add nothing.
fn claim(tip: &Tip, angle: f32, r: f64, occ: &Occupancy, grid: &Grid, own: &HashSet<(usize, usize)>) -> Option<Claim> {
    let (dx, dy) = dir(angle);
    let next = (tip.x + dx, tip.y + dy);
    let mut new = Vec::new();
    for (x, y) in disc(next.0.round() as i64, next.1.round() as i64, r) {
        if !buildable(x, y, occ, grid, own) {
            return None;
        }
        if !own.contains(&(x as usize, y as usize)) {
            new.push((x as usize, y as usize));
        }
    }
    (!new.is_empty()).then_some((next, new))
}

/// Whether a colony may take the fine cell (x, y): not the tank's edge or the surface row, in
/// water, and nothing of another colony in it or beside it.
fn buildable(x: i64, y: i64, occ: &Occupancy, grid: &Grid, own: &HashSet<(usize, usize)>) -> bool {
    let (w, h) = (occ.w as i64, occ.h as i64);
    if x <= 0 || x >= w - 1 || y <= 0 || y >= h - 1 {
        return false;
    }
    if grid.kind(x as usize / FINE, y as usize / FINE) != CellKind::Water {
        return false;
    }
    for ny in y - 1..=y + 1 {
        for nx in x - 1..=x + 1 {
            let n = (nx as usize, ny as usize);
            if occ.get(n.0, n.1) != FREE && !own.contains(&n) {
                return false;
            }
        }
    }
    true
}

/// As `claim`, for a plate one cell thick: the tip moves one cell along `angle`, or two where
/// one would leave it in its own cell, and claims the cells from where it stands to there as
/// an unbroken strip (along the row first, then the column), so the plate has no gaps and no
/// cells that touch only at a corner.
fn claim_plate(tip: &Tip, angle: f32, occ: &Occupancy, grid: &Grid, own: &HashSet<(usize, usize)>) -> Option<Claim> {
    let (dx, dy) = dir(angle);
    let from = (tip.x.round() as i64, tip.y.round() as i64);
    let to = |far: f32| (tip.x + far * dx, tip.y + far * dy);
    let cell = |p: (f32, f32)| (p.0.round() as i64, p.1.round() as i64);
    let next = if cell(to(1.0)) != from { to(1.0) } else { to(2.0) };
    let (x1, y1) = cell(next);
    let mut path = Vec::new();
    let (mut x, mut y) = from;
    while x != x1 {
        x += (x1 - x).signum();
        path.push((x, y));
    }
    while y != y1 {
        y += (y1 - y).signum();
        path.push((x, y));
    }
    let mut new = Vec::new();
    for (x, y) in path {
        if !buildable(x, y, occ, grid, own) {
            return None;
        }
        if !own.contains(&(x as usize, y as usize)) {
            new.push((x as usize, y as usize));
        }
    }
    (!new.is_empty()).then_some((next, new))
}

/// Lets at most one tip of a living stony colony advance by one fine cell. Tips are tried
/// from the brightest (by the light three cells ahead); a plating coral's in an order drawn
/// with chances in proportion to that light, so its lower tiers grow too. A tip first turns by up to
/// `phototropism_deg` towards the brighter of two probes three cells away at 45° to either
/// side, then tries its angle and, if the disc there may not be built, 30° and 60° to
/// either side; a tip that finds no way is no longer live. The cells are claimed only if
/// the skeleton laid down fills all cells the colony would then have, and if no more than
/// `room` cells are claimed (the tank's limit on patches); otherwise nothing happens. New
/// cells carry no tissue yet; tissue of cells that no longer touch water moves to the new
/// cell nearest to it. After `fork_every_cells` (give or take 30%, by the seed) a tip
/// becomes two. Returns the cells claimed; the caller tells the world.
#[allow(clippy::too_many_arguments)]
pub fn grow(
    colony: &mut Colony,
    occ: &mut Occupancy,
    grid: &Grid,
    cfg: &WorldConfig,
    light: &LightField,
    sp: &SpeciesDef,
    seed: u64,
    step: u64,
    room: usize,
) -> Vec<(usize, usize)> {
    let Some(st) = &sp.stony else { return Vec::new() };
    if !colony.alive {
        return Vec::new();
    }
    // A juvenile recruit starts at depth FINE_M (3 mm) and deepens toward `full_depth` as it
    // lays down aragonite before it extends branches.
    let full_depth = colony.full_depth(cfg, sp);
    if colony.depth_m + 1e-12 < full_depth {
        let n = colony.cells.len().max(1) as f64;
        let per_m = n * cell_mol(1.0, st);
        if per_m > 0.0 {
            let supported = colony.skeleton_mol / per_m;
            colony.depth_m = colony.depth_m.max(supported).min(full_depth);
        }
        if colony.depth_m + 1e-12 < full_depth {
            return Vec::new();
        }
        colony.depth_m = full_depth;
    }
    let (w, h) = (occ.w, occ.h);
    let own: HashSet<(usize, usize)> = colony.cells.iter().map(|c| (c.x as usize, c.y as usize)).collect();
    let ahead = |tip: &Tip, angle: f32, far: f32| {
        let (dx, dy) = dir(angle);
        par_at(light, w, h, tip.x + far * dx, tip.y + far * dy)
    };
    let mut order: Vec<usize> = (0..colony.tips.len()).filter(|i| colony.tips[*i].live).collect();
    let bright: Vec<f64> = colony.tips.iter().map(|t| ahead(t, t.angle, 3.0)).collect();
    if st.level_deg > 0.0 {
        // A plate's margins all grow, the brighter faster: the tip tried first is drawn with a
        // chance in proportion to its light (a race of exponential waits, seeded).
        let wait: Vec<f64> = (0..colony.tips.len())
            .map(|i| {
                let u = unit(hash64(seed, colony.id as u64, i as u64, step ^ 0x51ab)).max(1e-12);
                -u.ln() / bright[i].max(1e-9)
            })
            .collect();
        order.sort_by(|a, b| wait[*a].total_cmp(&wait[*b]).then(a.cmp(b)));
    } else {
        order.sort_by(|a, b| bright[*b].total_cmp(&bright[*a]).then(a.cmp(b)));
    }
    for i in order {
        let tip = colony.tips[i].clone();
        // towards the light
        let side = std::f32::consts::FRAC_PI_4;
        let (left, right) = (ahead(&tip, tip.angle - side, 3.0), ahead(&tip, tip.angle + side, 3.0));
        let turn = (st.phototropism_deg as f32).to_radians();
        let angle = tip.angle
            + if right > left {
                turn
            } else if left > right {
                -turn
            } else {
                0.0
            };
        let angle = level(angle, st);
        let found = [0.0f32, 30.0, -30.0, 60.0, -60.0]
            .iter()
            .map(|d| angle + d.to_radians())
            .find_map(|a| {
                if st.level_deg > 0.0 {
                    claim_plate(&tip, a, occ, grid, &own)
                } else {
                    claim(&tip, a, st.branch_radius_cells, occ, grid, &own)
                }
                .map(|c| (a, c))
            });
        let Some((angle, (next, new))) = found else {
            colony.tips[i].live = false;
            continue;
        };
        // can the skeleton laid down fill the colony it would be?
        let mut wider = colony.clone();
        wider.cells.extend(new.iter().map(|(x, y)| blank_cell(*x, *y)));
        wider.set_depth(cfg, sp);
        let needed = cell_mol(wider.depth_m, st) * wider.cells.len() as f64;
        if colony.skeleton_mol < needed || new.len() > room {
            return Vec::new();
        }
        for (x, y) in &new {
            occ.set(grid, *x, *y, CORAL);
            colony.cells.push(blank_cell(*x, *y));
        }
        colony.set_depth(cfg, sp);
        let area = colony.patch_area_m2(sp);
        let full_host = sp.body.host_c_m2 * area;
        let full_sym = sp.body.sym_c_m2_max * area;
        // Tissue that is now inside the skeleton moves out to water-touching surface cells,
        // preferring the nearest new rim cells and capping each recipient at `full_host` /
        // `full_sym` so tissue never piles above species capacity.
        let fine = Fine { grid, occ };
        let first_new = colony.cells.len() - new.len();
        let surface_new: Vec<usize> = (first_new..colony.cells.len())
            .filter(|&n| touches_water(&fine, colony.cells[n].x as usize, colony.cells[n].y as usize))
            .collect();
        let surface_old: Vec<usize> = (0..first_new)
            .filter(|&n| touches_water(&fine, colony.cells[n].x as usize, colony.cells[n].y as usize))
            .collect();
        for k in 0..first_new {
            let (x, y) = (colony.cells[k].x as usize, colony.cells[k].y as usize);
            if !touches_water(&fine, x, y) {
                colony.cells[k].ext = 0.0;
                let mut host = colony.cells[k].host_c;
                let mut sym = colony.cells[k].sym_c;
                if host + sym <= 0.0 {
                    continue;
                }
                colony.cells[k].host_c = 0.0;
                colony.cells[k].sym_c = 0.0;
                let dist_key = |n: usize| {
                    let c = &colony.cells[n];
                    let (dx, dy) = (c.x as i64 - x as i64, c.y as i64 - y as i64);
                    (dx * dx + dy * dy, n)
                };
                let mut targets: Vec<usize> = surface_new.clone();
                targets.sort_by_key(|&n| dist_key(n));
                let mut old_targets: Vec<usize> = surface_old.clone();
                old_targets.sort_by_key(|&n| dist_key(n));
                targets.extend(old_targets);
                for &n in &targets {
                    if host > 0.0 {
                        let room = (full_host - colony.cells[n].host_c).max(0.0);
                        let take = host.min(room);
                        colony.cells[n].host_c += take;
                        host -= take;
                    }
                    if sym > 0.0 {
                        let room = (full_sym - colony.cells[n].sym_c).max(0.0);
                        let take = sym.min(room);
                        colony.cells[n].sym_c += take;
                        sym -= take;
                    }
                    if host <= 0.0 && sym <= 0.0 {
                        break;
                    }
                }
                // Conserve any overflow if every surface cell in the colony was already full.
                if (host > 0.0 || sym > 0.0) && !targets.is_empty() {
                    let n = targets[0];
                    colony.cells[n].host_c += host;
                    colony.cells[n].sym_c += sym;
                }
            }
        }
        // New surface cells that received no buried tissue get a starter host seed before
        // taking symbionts from neighbouring tissue, so no cell holds hostless symbionts.
        colony.seed_host(first_new, full_host, |c| touches_water(&fine, c.x as usize, c.y as usize));
        colony.seed_symbionts(first_new, |c| touches_water(&fine, c.x as usize, c.y as usize));
        let t = &mut colony.tips[i];
        (t.x, t.y, t.angle) = (next.0, next.1, angle);
        t.since_fork += 1.0;
        let length = if is_stem(angle, st) {
            1.0
        } else {
            st.fork_every_cells * (0.7 + 0.6 * unit(hash64(seed, colony.id as u64, i as u64, step)))
        };
        if t.since_fork as f64 >= length {
            let (on, other) = fork_angles(angle, st);
            let twin = Tip { angle: other, since_fork: 0.0, ..t.clone() };
            t.angle = on;
            t.since_fork = 0.0;
            colony.tips.push(twin);
        }
        return new;
    }
    Vec::new()
}

/// Whether a plating coral's tip at `angle` is a stem: within half a fork's angle of upright.
/// A stem does not level out and forks after one cell, so plates go out to both sides of it.
/// A branching coral has no stems.
pub fn is_stem(angle: f32, st: &Stony) -> bool {
    st.level_deg > 0.0 && angle.abs() <= (st.fork_half_angle_deg as f32 / 2.0).to_radians()
}

/// The angles of the two tips a fork of a tip at `angle` makes. A branch or a stem splits by
/// `fork_half_angle_deg` to either side. A plating coral's plate goes on at its plate's angle
/// (`plate_rise_deg` above the horizontal on its side) and puts up a new stem straight up,
/// which opens a tier of its own to both sides.
pub fn fork_angles(angle: f32, st: &Stony) -> (f32, f32) {
    if st.level_deg <= 0.0 || is_stem(angle, st) {
        let half = (st.fork_half_angle_deg as f32).to_radians();
        return (angle - half, angle + half);
    }
    (angle.signum() * (90.0 - st.plate_rise_deg as f32).to_radians(), 0.0)
}

/// A plating coral's tip `angle` turned by at most `level_deg` towards its plate's angle:
/// `plate_rise_deg` above the horizontal on the side the tip points to. A stem (`is_stem`,
/// which every tip near upright is) and a branching coral's tip (`level_deg` 0) are left as
/// they are.
pub fn level(angle: f32, st: &Stony) -> f32 {
    if st.level_deg <= 0.0 || is_stem(angle, st) {
        return angle;
    }
    let side = angle.signum();
    let target = side * (90.0 - st.plate_rise_deg as f32).to_radians();
    let most = (st.level_deg as f32).to_radians();
    angle + (target - angle).clamp(-most, most)
}

fn blank_cell(x: usize, y: usize) -> CoralCell {
    CoralCell {
        x: x as u16,
        y: y as u16,
        host_c: 0.0,
        sym_c: 0.0,
        ext: 0.0,
        touch: 0.0,
        stress: 0.0,
        light_mean: 0.0,
        pulse: 0.0,
        pigment: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layer;
    use crate::coral::species::built_in;
    use crate::coral::{Corals, DEAD};
    use crate::inventory::Ledger;
    use crate::light::N_BANDS;
    use crate::net::Net;

    fn stony() -> Stony {
        thick(built_in()).remove(0).stony.unwrap()
    }

    /// The built-in species with Pocillopora's branches as they were before 2026-12-08
    /// (radius 2, forking every 8 cells): the geometry the growth tests below count with
    /// (13 cells to a frag, rims of 5). How a tip grows does not depend on the values.
    fn thick(mut species: Vec<crate::coral::species::SpeciesDef>) -> Vec<crate::coral::species::SpeciesDef> {
        let st = species[0].stony.as_mut().unwrap();
        st.branch_radius_cells = 2.0;
        st.fork_every_cells = 8.0;
        species
    }

    fn plate() -> Stony {
        Stony { level_deg: 15.0, plate_rise_deg: 10.0, ..stony() }
    }

    #[test]
    fn a_branching_tip_is_not_levelled() {
        let st = stony();
        assert_eq!(st.level_deg, 0.0);
        for a in [0.0f32, 0.3, -1.2, 2.0] {
            assert_eq!(level(a, &st), a);
        }
    }

    #[test]
    fn a_plate_tip_turns_towards_its_side_by_at_most_level_deg() {
        let st = plate();
        let target = 80.0f32.to_radians();
        let step = 15.0f32.to_radians();
        // a plate's fork goes on at the plate's angle and puts up a stem; a stem and a branch
        // split to either side
        let (on, up) = fork_angles(0.6, &st);
        assert!((on - target).abs() < 1e-6 && up == 0.0);
        assert!((fork_angles(-2.0, &st).0 + target).abs() < 1e-6);
        let half = (st.fork_half_angle_deg as f32).to_radians();
        assert_eq!(fork_angles(0.1, &st), (0.1 - half, 0.1 + half));
        let half = (stony().fork_half_angle_deg as f32).to_radians();
        assert_eq!(fork_angles(0.6, &stony()), (0.6 - half, 0.6 + half));
        // a stem (within half a fork's angle of upright) is not levelled
        assert!(is_stem(0.1, &st) && !is_stem(0.5, &st) && !is_stem(0.1, &stony()));
        assert_eq!(level(0.1, &st), 0.1);
        // a tip up and to the right turns right by the most
        assert!((level(0.5, &st) - (0.5 + step)).abs() < 1e-6);
        // up and to the left turns left
        assert!((level(-0.5, &st) - (-0.5 - step)).abs() < 1e-6);
        // near its angle it settles on it, from above and below
        assert!((level(target - 0.05, &st) - target).abs() < 1e-6);
        assert!((level(target + 0.05, &st) - target).abs() < 1e-6);
        assert!((level(-target - 0.05, &st) + target).abs() < 1e-6);
        // a tip pointing down to the right rises back to its plate
        assert!((level(2.0, &st) - (2.0 - step)).abs() < 1e-6);
    }

    #[test]
    fn a_plate_grows_out_to_the_side_and_stays_thin() {
        let mut species = built_in();
        let mont = species.iter().position(|s| s.plan == crate::coral::species::BodyPlan::StonyPlating).unwrap();
        species.swap(0, mont);
        let mut s = stage_with(species, 55);
        let mut c = s.corals.colonies.remove(0);
        c.skeleton_mol = 1e3;
                let sp = s.corals.species[0].clone();
        // light falling off with depth, as under a lamp
        let fw = W * FINE;
        for (i, c) in s.light.cell.iter_mut().enumerate() {
            *c = [100.0 - (i / fw) as f32; N_BANDS];
        }
        for step in 0..150 {
            let mut occ = s.corals.occ[0].clone();
            grow(&mut c, &mut occ, &s.grid, &s.cfg, &s.light, &sp, 7, step * GROW_EVERY, usize::MAX);
            s.corals.occ[0] = occ;
        }
        let xs: Vec<u16> = c.cells.iter().map(|c| c.x).collect();
        let ys: Vec<u16> = c.cells.iter().map(|c| c.y).collect();
        let wide = xs.iter().max().unwrap() - xs.iter().min().unwrap();
        let tall = ys.iter().max().unwrap() - ys.iter().min().unwrap();
        assert!(c.cells.len() > 30, "it grew: {} cells", c.cells.len());
        assert!(wide > 2 * tall, "a plate is wider than tall: {wide} x {tall}");
        // a plate is one unbroken strip: every cell beside another along a row or a column
        for k in &c.cells {
            let beside = |dx: i32, dy: i32| c.cells.iter().any(|o| o.x as i32 == k.x as i32 + dx && o.y as i32 == k.y as i32 + dy);
            assert!(beside(1, 0) || beside(-1, 0) || beside(0, 1) || beside(0, -1), "cell {},{} hangs by a corner", k.x, k.y);
        }
    }

    #[test]
    fn calcification_follows_the_rate_law() {
        let st = stony();
        assert_eq!(calcify_rate(1.0, 500.0, &st), 0.0);
        assert_eq!(calcify_rate(0.6, 500.0, &st), 0.0);
        // in saturating light at omega 2 the rate is calc_k
        let bright = 1e12;
        assert!((calcify_rate(2.0, bright, &st) / st.calc_k - 1.0).abs() < 1e-9);
        // twice as far above saturation: 2^calc_n times the rate, far less than twice
        assert_eq!(st.calc_n, 0.3);
        assert!((calcify_rate(3.0, 200.0, &st) / calcify_rate(2.0, 200.0, &st) - 2f64.powf(0.3)).abs() < 1e-12);
        let first = Stony { calc_n: 1.0, ..st.clone() };
        assert!((calcify_rate(3.0, 200.0, &first) / calcify_rate(2.0, 200.0, &first) - 2.0).abs() < 1e-12);
        let steep = Stony { calc_n: 1.7, ..st.clone() };
        assert!((calcify_rate(3.0, 200.0, &steep) / calcify_rate(2.0, 200.0, &steep) - 2f64.powf(1.7)).abs() < 1e-12);
        // at the half-saturating light: the dark share and half the rest
        let half = calcify_rate(2.0, st.calc_light_half, &st);
        assert!((half / (st.calc_k * (st.calc_dark + 0.5 * (1.0 - st.calc_dark))) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn dark_calcification_is_the_dark_share() {
        let st = stony();
        let dark = calcify_rate(3.5, 0.0, &st);
        let lit = calcify_rate(3.5, 1e12, &st);
        assert!((dark / lit - st.calc_dark).abs() < 1e-9);
        assert_eq!(calcify_rate(3.5, -5.0, &st), dark, "no light below none");
    }

    #[test]
    fn a_cell_of_skeleton_by_hand() {
        // 3 mm x 3 mm x 3 cm, filled to 0.17, 2 g per cm3: 0.092 g = 0.92 mmol
        let mol = cell_mol(0.03, &stony());
        assert!((mol - 9e-6 * 0.03 * 0.17 * 2.0e6 / 100.0869).abs() < 1e-18);
        assert!((mol - 0.9172e-3).abs() < 1e-6);
    }

    /// A tank of 40 x 30 cells (240 x 180 mm) of water over a floor of rock 2 cells thick,
    /// with a Pocillopora frag standing on the floor in the middle, lit evenly from above.
    struct Stage {
        grid: Grid,
        cfg: WorldConfig,
        corals: Corals,
        light: LightField,
    }

    const W: usize = 40;
    const H: usize = 30;

    fn stage() -> Stage {
        stage_with(thick(built_in()), 53)
    }

    /// The stage with `species`, its Pocillopora frag's foot at fine row `foot`.
    fn stage_with(species: Vec<crate::coral::species::SpeciesDef>, foot: usize) -> Stage {
        let mut kinds = vec![CellKind::Water; W * H];
        for y in H - 2..H {
            for x in 0..W {
                kinds[y * W + x] = CellKind::Rock;
            }
        }
        let grid = Grid::new(W, H, kinds);
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 1 };
        let (fw, fh) = (W * FINE, H * FINE);
        let mut corals = Corals {
            species,
            colonies: Vec::new(),
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(fw, fh), Occupancy::new(fw, fh)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        };
        // the floor's top is fine row 56: a disc of radius 2 around row 53 stands on it
        add(&mut corals, &grid, &cfg, 40, foot);
        let light = LightField { cell: vec![[10.0; N_BANDS]; fw * fh] };
        Stage { grid, cfg, corals, light }
    }

    fn add(corals: &mut Corals, grid: &Grid, cfg: &WorldConfig, x: usize, y: usize) {
        let mut ledger = Ledger::default();
        corals
            .add_frag(
                cfg,
                [grid, grid],
                &mut ledger,
                0,
                0,
                Net::flat([0.0; crate::net::N_OUT]),
                Layer::Rock,
                x,
                y,
                0,
                &crate::params::Params::default_params(),
            )
            .unwrap();
    }

    impl Stage {
        /// One call of `grow` for colony `i` with plenty of room.
        fn grow(&mut self, i: usize, step: u64) -> Vec<(usize, usize)> {
            let Corals { colonies, occ, species, .. } = &mut self.corals;
            grow(&mut colonies[i], &mut occ[0], &self.grid, &self.cfg, &self.light, &species[0], 7, step, 1000)
        }
        fn check(&self) {
            let front = Grid::new(W, H, vec![CellKind::Water; W * H]);
            self.corals.check([&self.grid, &front]).unwrap();
        }
    }

    #[test]
    fn a_tip_advances_when_the_skeleton_affords_it() {
        let mut s = stage();
        let st = stony();
        let before = s.corals.colonies[0].cells.len();
        assert_eq!(before, 13);
        // the frag's skeleton fills exactly its 13 cells: nothing to grow with
        assert!((s.corals.colonies[0].skeleton_mol / (13.0 * cell_mol(0.03, &st)) - 1.0).abs() < 1e-12);
        assert!(s.grow(0, 2).is_empty());
        assert_eq!(s.corals.colonies[0].cells.len(), before);
        assert!(s.corals.colonies[0].tips[0].live, "it only waits");
        // one cell up adds the 5 cells of the next disc's upper rim
        s.corals.colonies[0].skeleton_mol = 18.0 * cell_mol(0.03, &st) * (1.0 - 1e-9);
        assert!(s.grow(0, 2).is_empty(), "just short of 18 cells");
        s.corals.colonies[0].skeleton_mol = 18.0 * cell_mol(0.03, &st);
        let new = s.grow(0, 2);
        assert_eq!(new.len(), 5);
        let c = &s.corals.colonies[0];
        assert_eq!(c.cells.len(), 18);
        assert!(new.iter().all(|(x, y)| s.corals.occ[0].get(*x, *y) == CORAL));
        assert!(new.iter().all(|(x, y)| c.cells.iter().any(|k| (k.x as usize, k.y as usize) == (*x, *y))));
        assert!(new.iter().all(|(_, y)| *y <= 52), "upwards: {new:?}");
        assert_eq!((c.tips[0].x, c.tips[0].y, c.tips[0].since_fork), (40.0, 52.0, 1.0));
        s.check();
    }

    #[test]
    fn a_thin_branch_grows_a_rim_of_three_and_forks_soon() {
        // the built-in Pocillopora: a disc of radius 1 (5 cells) on the floor's top row 56
        let mut s = stage_with(built_in(), 54);
        let st = built_in().remove(0).stony.unwrap();
        assert_eq!((st.branch_radius_cells, st.fork_every_cells), (1.0, 5.0));
        assert_eq!(s.corals.colonies[0].cells.len(), 5);
        s.corals.colonies[0].skeleton_mol = 1.0; // plenty
        let new = s.grow(0, 2);
        assert_eq!(new.len(), 3, "one cell up: the upper rim of a disc of radius 1");
        let mut steps = 1;
        while s.corals.colonies[0].tips.len() == 1 {
            steps += 1;
            assert!(!s.grow(0, steps * GROW_EVERY + 2).is_empty());
            assert!(steps <= 7, "a tip forks after 5 cells, give or take 30%");
        }
        assert!(steps >= 3, "{steps}");
        s.check();
    }

    #[test]
    fn a_tip_forks_after_its_length() {
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 1.0; // plenty
        let mut steps = 0;
        while s.corals.colonies[0].tips.len() == 1 {
            steps += 1;
            assert!(!s.grow(0, steps * GROW_EVERY + 2).is_empty());
            assert!(steps <= 11, "a tip forks after 8 cells, give or take 30%");
        }
        assert!(steps >= 5, "{steps}");
        let c = &s.corals.colonies[0];
        let half = 35f32.to_radians();
        assert!((c.tips[1].angle - c.tips[0].angle - 2.0 * half).abs() < 1e-5);
        assert_eq!((c.tips[0].since_fork, c.tips[1].since_fork), (0.0, 0.0));
        assert!(c.tips.iter().all(|t| t.live));
        assert_eq!((c.tips[0].x, c.tips[0].y), (c.tips[1].x, c.tips[1].y));
        // the two now grow apart, one cell an hour between them
        for k in 0..12 {
            s.grow(0, 100 * GROW_EVERY + k);
        }
        let c = &s.corals.colonies[0];
        assert!(c.tips.iter().filter(|t| t.live).count() >= 2);
        let xs: Vec<f32> = c.tips.iter().map(|t| t.x).collect();
        assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 3.0);
        s.check();
    }

    #[test]
    fn a_tip_bends_to_the_light() {
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 1.0;
        // brighter on the right half of the tank
        let fw = W * FINE;
        for (i, cell) in s.light.cell.iter_mut().enumerate() {
            if i % fw > 40 {
                *cell = [30.0; N_BANDS];
            }
        }
        assert!(!s.grow(0, 2).is_empty());
        let turn = 10f32.to_radians();
        assert!((s.corals.colonies[0].tips[0].angle - turn).abs() < 1e-6, "ten degrees to the right");
        assert!(s.corals.colonies[0].tips[0].x > 40.0);
        // in even light it grows straight
        let mut even = stage();
        even.corals.colonies[0].skeleton_mol = 1.0;
        even.grow(0, 2);
        assert_eq!(even.corals.colonies[0].tips[0].angle, 0.0);
    }

    #[test]
    fn a_tip_stops_at_rock_glass_and_surface() {
        // straight up to the surface: it stops below the surface row and is no longer live
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 100.0;
        s.corals.colonies[0].tips[0].since_fork = -1000.0; // never forks
        let mut hours = 0;
        while s.corals.colonies[0].tips[0].live {
            s.grow(0, hours * GROW_EVERY + 2);
            hours += 1;
            assert!(hours < 200);
        }
        let c = &s.corals.colonies[0];
        assert!(c.cells.iter().all(|k| k.y >= 1), "the surface row stays free");
        assert!(c.cells.iter().any(|k| k.y <= 3), "it came close to the surface");
        s.check();
        // towards the glass on the left: no cell in the first column
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 100.0;
        s.corals.colonies[0].tips[0].since_fork = -1000.0;
        s.corals.colonies[0].tips[0].angle = -std::f32::consts::FRAC_PI_2;
        for hours in 0..200 {
            s.grow(0, hours * GROW_EVERY + 2);
        }
        let c = &s.corals.colonies[0];
        assert!(c.cells.iter().all(|k| k.x >= 1 && k.y < 56));
        assert!(c.cells.iter().any(|k| k.x <= 3));
        // never into the rock
        assert!(c.cells.iter().all(|k| s.grid.kind(k.x as usize / FINE, k.y as usize / FINE) == CellKind::Water));
        // a tip pointing down into the floor finds no way and gives up
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 100.0;
        s.corals.colonies[0].tips[0].angle = std::f32::consts::PI;
        assert!(s.grow(0, 2).is_empty());
        assert!(!s.corals.colonies[0].tips[0].live);
        // a dead colony does not grow
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 100.0;
        s.corals.colonies[0].alive = false;
        assert!(s.grow(0, 2).is_empty());
        let _ = DEAD;
    }

    #[test]
    fn two_colonies_never_share_a_cell() {
        let mut s = stage();
        // a second frag 9 fine cells to the right; both grow towards each other
        let (grid, cfg) = (s.grid.clone(), s.cfg.clone());
        add(&mut s.corals, &grid, &cfg, 49, 53);
        for (i, angle) in [(0, 1.2f32), (1, -1.2f32)] {
            s.corals.colonies[i].skeleton_mol = 100.0;
            s.corals.colonies[i].tips[0].angle = angle;
            s.corals.colonies[i].tips[0].since_fork = -1000.0;
        }
        for hours in 0..40 {
            s.grow(0, hours * GROW_EVERY + 2);
            s.grow(1, hours * GROW_EVERY + 2);
        }
        s.check(); // every taken cell belongs to exactly one colony
        let cells = |i: usize| -> Vec<(i64, i64)> {
            s.corals.colonies[i].cells.iter().map(|k| (k.x as i64, k.y as i64)).collect()
        };
        let (a, b) = (cells(0), cells(1));
        assert!(a.len() > 13 || b.len() > 13, "they did grow");
        for (ax, ay) in &a {
            for (bx, by) in &b {
                assert!((ax - bx).abs() > 1 || (ay - by).abs() > 1, "({ax}, {ay}) touches ({bx}, {by})");
            }
        }
    }

    #[test]
    fn buried_tissue_moves_to_the_new_cell() {
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 1.0;
        let before = s.corals.colonies[0].tissue_c();
        let (host, sym) = {
            let c = &s.corals.colonies[0];
            (c.cells.iter().map(|k| k.host_c).sum::<f64>(), c.cells.iter().map(|k| k.sym_c).sum::<f64>())
        };
        for hours in 0..6 {
            assert!(!s.grow(0, hours * GROW_EVERY + 2).is_empty());
            let c = &s.corals.colonies[0];
            assert!((c.tissue_c() / before - 1.0).abs() < 1e-14, "growing moves tissue, it makes none");
            // no tissue is left inside the skeleton
            let fine = Fine { grid: &s.grid, occ: &s.corals.occ[0] };
            for k in &c.cells {
                if !touches_water(&fine, k.x as usize, k.y as usize) {
                    assert_eq!((k.host_c, k.sym_c), (0.0, 0.0), "({}, {})", k.x, k.y);
                } else {
                    assert!(k.sym_c > 0.0, "no surface is left without symbionts: ({}, {})", k.x, k.y);
                }
            }
        }
        let c = &s.corals.colonies[0];
        assert!((c.cells.iter().map(|k| k.host_c).sum::<f64>() / host - 1.0).abs() < 1e-14);
        assert!((c.cells.iter().map(|k| k.sym_c).sum::<f64>() / sym - 1.0).abs() < 1e-14);
        // new rim cells that touch water are seeded with starter host tissue before symbionts
        assert!(c.cells.iter().all(|k| {
            !touches_water(&Fine { grid: &s.grid, occ: &s.corals.occ[0] }, k.x as usize, k.y as usize)
                || k.host_c > 0.0
        }));
    }

    #[test]
    fn a_tank_at_the_patch_cap_does_not_grow() {
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 1.0;
        let Corals { colonies, occ, species, .. } = &mut s.corals;
        let none = grow(&mut colonies[0], &mut occ[0], &s.grid, &s.cfg, &s.light, &species[0], 7, 2, 4);
        assert!(none.is_empty(), "5 cells do not fit in room for 4");
        assert_eq!(colonies[0].cells.len(), 13);
        let some = grow(&mut colonies[0], &mut occ[0], &s.grid, &s.cfg, &s.light, &species[0], 7, 2, 5);
        assert_eq!(some.len(), 5);
        // a soft coral has no skeleton to grow
        let xenia = built_in().remove(1);
        assert!(grow(&mut colonies[0], &mut occ[0], &s.grid, &s.cfg, &s.light, &xenia, 7, 2, 100).is_empty());
    }

    #[test]
    fn a_colony_wider_than_its_least_depth_pays_for_the_depth() {
        let mut s = stage();
        let st = stony();
        s.corals.colonies[0].tips[0].angle = std::f32::consts::FRAC_PI_2; // along the floor? no: sideways, one row up
        s.corals.colonies[0].tips[0].y = 51.0;
        s.corals.colonies[0].tips[0].since_fork = -1000.0;
        s.corals.colonies[0].skeleton_mol = 100.0;
        for hours in 0..12 {
            s.grow(0, hours * GROW_EVERY + 2);
        }
        let c = &s.corals.colonies[0];
        let width = {
            let xs = || c.cells.iter().map(|k| k.x);
            (xs().max().unwrap() - xs().min().unwrap() + 1) as f64 * FINE_M
        };
        assert!(width > 0.03, "{width}");
        assert!((c.depth_m - width).abs() < 1e-12, "as deep as wide");
        // with a skeleton that fills its cells at the old depth only, it cannot widen further
        let mut tight = s;
        let n = tight.corals.colonies[0].cells.len() as f64;
        tight.corals.colonies[0].skeleton_mol = (n + 6.0) * cell_mol(0.03, &st);
        assert!(tight.grow(0, 99 * GROW_EVERY + 2).is_empty());
    }

    #[test]
    fn new_rim_cells_never_have_symbionts_without_host_and_never_pile_above_full_host() {
        let mut s = stage();
        s.corals.colonies[0].skeleton_mol = 100.0;
        let host_before: f64 = s.corals.colonies[0].cells.iter().map(|c| c.host_c).sum();
        let sym_before: f64 = s.corals.colonies[0].cells.iter().map(|c| c.sym_c).sum();
        for hours in 0..8 {
            s.grow(0, hours * GROW_EVERY + 2);
        }
        let c = &s.corals.colonies[0];
        let sp = &s.corals.species[0];
        let full_host = sp.body.host_c_m2 * c.patch_area_m2(sp);
        let host_after: f64 = c.cells.iter().map(|k| k.host_c).sum();
        let sym_after: f64 = c.cells.iter().map(|k| k.sym_c).sum();
        assert!((host_after - host_before).abs() < 1e-12 * host_before, "host carbon conserved");
        assert!((sym_after - sym_before).abs() < 1e-12 * sym_before, "sym carbon conserved");
        for (idx, k) in c.cells.iter().enumerate() {
            assert!(
                !(k.host_c == 0.0 && k.sym_c > 0.0),
                "cell {idx} has hostless symbionts: host={}, sym={}",
                k.host_c,
                k.sym_c
            );
            assert!(
                k.host_c <= full_host * (1.0 + 1e-9),
                "cell {idx} piled above full_host: {} > {}",
                k.host_c,
                full_host
            );
        }
    }
}
