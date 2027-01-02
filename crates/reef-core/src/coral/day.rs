//! What a day at a place leaves a shop frag: the carbon its cells fix in the light each of them
//! gets, and what it feeds on, less what it burns. `Needs` holds for a small piece lit evenly in
//! clean water; a whole frag stands in its own shade and carries tissue that gets no light.
//!
//! Every place of a tank is asked, so a cell's day is worked out once per species from
//! `body::budget` and then only added up: fixation is the least of a part that goes with the
//! light and a ceiling that goes with the current.

use crate::config::{FINE_M, Layer};
use crate::coral::body::{PatchEnv, Share, budget};
use crate::coral::brain::{COUT_EXTEND, NAIVE};
use crate::coral::needs::piece;
use crate::coral::species::SpeciesDef;
use crate::coral::{Colony, soft};
use crate::light::{LightField, N_BANDS};
use crate::world::World;

/// The currents the ceiling is worked out at, m/s: `SLOWEST * 2^(k/2)`.
const SLOWEST: f64 = 0.002;
const FLOWS: usize = 20;
/// Light far above what any coral can use, and light so weak that it alone limits, PAR.
const GLARE: f64 = 1e7;
const GLIMMER: f64 = 1e-3;
/// The body's own step in seconds (`COR_EVERY` steps).
const STEP_S: f64 = 60.0;
const DAY_S: f64 = 86400.0;

/// One of a frag's cells: the noon PAR on it and the polyps of its crown, `None` where it
/// touches no water.
pub type LitCell = Option<(f64, usize)>;

/// A frag as the light falls on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LitFrag {
    pub cells: Vec<LitCell>,
    /// In fine cells; the frag is as deep as it is wide (`Colony::full_depth`).
    pub width: usize,
}

/// A cell that touches water, by the polyps it carries.
#[derive(Clone, Debug, PartialEq)]
struct Cell {
    /// Carbon fixed per second and PAR while the light limits, mol.
    by_light: f64,
    /// The most carbon fixed per second at each current of `FLOWS`, mol.
    most: [f64; FLOWS],
    /// Carbon fed on less carbon burnt in a day, mol.
    rest: f64,
}

/// The cells of a frag of one depth.
#[derive(Clone, Debug, PartialEq)]
struct Cells {
    /// By the polyps on the cell (only 0 for a stony coral).
    wet: Vec<Cell>,
    /// What a cell inside a soft coral burns in a day, mol; 0 for a stony coral.
    inner: f64,
}

/// A day of one species' frag in the tank as it is: its lamp schedule and its water.
#[derive(Clone, Debug, PartialEq)]
pub struct FragDay {
    /// For every width up to the one that fills the layer's depth, from 1 fine cell.
    by_width: Vec<Cells>,
    /// The lit part of the day: the light as a share of the brightest, and for how long, s.
    hours: Vec<(f64, f64)>,
}

impl FragDay {
    /// `noon` is the lamp's output at its brightest, `hours` as in `FragDay`.
    pub(crate) fn of(world: &World, sp: &SpeciesDef, noon: &[f64; N_BANDS], hours: &[(f64, f64)]) -> FragDay {
        let deepest = world.cfg.layer_depth_m(Layer::Rock).max(world.cfg.layer_depth_m(Layer::Front));
        let widths = (deepest / FINE_M).ceil().max(1.0) as usize;
        // a cell of a stony coral has all its tissue on its surface, so its depth changes no balance's sign
        let widths = if sp.soft.is_some() { widths } else { 1 };
        let depth = |width: usize| (width as f64 * FINE_M).max(sp.body.depth_min_m).min(deepest);
        FragDay { by_width: (1..=widths).map(|n| cells_of(world, sp, noon, depth(n))).collect(), hours: hours.to_vec() }
    }

    /// What the day leaves a frag of these cells in a current of `flow` m/s, mol C; below 0 it starves.
    pub fn leaves(&self, frag: &LitFrag, flow: f64) -> f64 {
        let cells = &self.by_width[frag.width.clamp(1, self.by_width.len()) - 1];
        let at = (2.0 * (flow.max(SLOWEST) / SLOWEST).log2()).min((FLOWS - 1) as f64);
        let (k, part) = ((at as usize).min(FLOWS - 2), at - ((at as usize).min(FLOWS - 2)) as f64);
        frag.cells
            .iter()
            .map(|cell| {
                let Some((par, polyps)) = *cell else { return -cells.inner };
                let c = &cells.wet[polyps.min(cells.wet.len() - 1)];
                let most = c.most[k] + part * (c.most[k + 1] - c.most[k]);
                let fixed: f64 = self.hours.iter().map(|(share, s)| (c.by_light * par * share).min(most) * s).sum();
                fixed + c.rest
            })
            .sum()
    }
}

/// The cells of a frag `depth_m` deep.
fn cells_of(world: &World, sp: &SpeciesDef, noon: &[f64; N_BANDS], depth_m: f64) -> Cells {
    let p = &world.params;
    let (mut one, _) = piece(sp);
    one.depth_m = depth_m;
    one.cells.truncate(1);
    one.stalks.clear();
    let area = one.patch_area_m2(sp);
    let spectrum: [f32; N_BANDS] = noon.map(|v| v as f32);
    let par = LightField::par(&spectrum);
    let mut expr = NAIVE;
    expr[COUT_EXTEND] = 1.0;
    let (conc, drift_c) = world.food_in_water();
    // carbon fixed and carbon left over in one step by a cell with `crown_m2` of polyps
    let step = |colony: &Colony, area_m2: f64, crown_m2: f64, light: f64, flow: f64| {
        let scale = if par > 0.0 { light / par } else { 0.0 };
        let env = PatchEnv {
            light: spectrum.map(|v| (v as f64 * scale) as f32),
            flow_m_s: flow,
            conc,
            drift_c,
            temp_c: world.temp_c,
            omega: 1.0,
            area_m2,
            crown_m2,
            in_reach: false,
            prey_c: 0.0,
        };
        let out = budget(colony, sp, &[env], &[expr], &Share::all(), STEP_S, p);
        let fed = out.eaten_pom_c + sp.body.assim * out.eaten_c + out.absorbed_c;
        (out.fixed_c, out.fixed_c + fed - out.burnt_c)
    };
    let host_c = match &sp.soft {
        Some(so) => soft::cell_c(one.depth_m, so),
        None => sp.body.host_c_m2 * area,
    };
    let most_polyps = sp.soft.as_ref().map_or(0, |so| 2 * so.polyps_max as usize);
    let wet = (0..=most_polyps)
        .map(|polyps| {
            let crown = sp
                .soft
                .as_ref()
                .map_or(0.0, |so| polyps as f64 * so.polyp_area_m2 / so.stalk_width_cells.round().max(1.0));
            let c = &mut one.cells[0];
            (c.host_c, c.sym_c) = (host_c, sp.body.sym_c_m2 * (area + crown));
            one.reserve_c = sp.body.reserve_start * one.tissue_c();
            let of = |light: f64, flow: f64| step(&one, area + crown, crown, light, flow);
            Cell {
                by_light: of(GLIMMER, 1.0).0 / GLIMMER / STEP_S,
                most: std::array::from_fn(|k| of(GLARE, SLOWEST * 2f64.powf(k as f64 / 2.0)).0 / STEP_S),
                rest: of(0.0, 1.0).1 * DAY_S / STEP_S,
            }
        })
        .collect();
    let inner = if sp.soft.is_some() {
        let c = &mut one.cells[0];
        (c.host_c, c.sym_c) = (host_c, 0.0);
        one.reserve_c = sp.body.reserve_start * one.tissue_c();
        -step(&one, 0.0, 0.0, 0.0, 1.0).1 * DAY_S / STEP_S
    } else {
        0.0
    };
    Cells { wet, inner }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layer;
    use crate::coral::soft::crown_areas;
    use crate::testutil::{coral_world, shop_site};

    const HOURS: [(f64, f64); 2] = [(0.5, 7200.0), (1.0, 28800.0)];

    fn day(w: &World, species: usize) -> (FragDay, [f64; N_BANDS]) {
        let noon = w.equip.lamp.output(&[1.0; 5]);
        (FragDay::of(w, &w.corals.species[species], &noon, &HOURS), noon)
    }

    /// The same day by the body itself, all cells of a real frag at once.
    #[test]
    fn a_day_added_up_by_cells_is_the_bodys_own_day() {
        let w = coral_world(3);
        for species in 0..2 {
            let (x, y) = shop_site(&w, species, Layer::Rock, 0, 0);
            let (day, noon) = day(&w, species);
            let mut tank = w.clone();
            let net = crate::coral::brain::naive_net();
            let id = tank.add_shop_frag_with(species, 0, net, Layer::Rock, x, y).unwrap();
            let c = tank.corals.colonies.iter_mut().find(|c| c.id == id).unwrap();
            c.cells.iter_mut().for_each(|k| k.ext = 1.0);
            let (c, sp) = (c.clone(), &w.corals.species[species]);
            let crowns = sp.soft.as_ref().map_or(vec![0.0; c.cells.len()], |so| crown_areas(&c, so));
            let polyps = sp.soft.as_ref().map_or(vec![0; c.cells.len()], |so| {
                crate::coral::soft::crown_polyps(c.cells.iter().map(|k| (k.x as usize, k.y as usize)), &c.stalks, so)
            });
            let (conc, drift_c) = w.food_in_water();
            let xs = || c.cells.iter().map(|k| k.x as usize);
            let width = xs().max().unwrap() - xs().min().unwrap() + 1;
            let full = LightField::par(&noon.map(|v| v as f32));
            for (par, flow) in [(60.0, 0.03), (250.0, 0.2)] {
                // every third cell stands in shade
                let on = |k: usize| if k.is_multiple_of(3) { 0.3 * par } else { par };
                let wet: Vec<bool> = c.cells.iter().map(|k| k.sym_c > 0.0).collect();
                let cells = (0..wet.len()).map(|k| wet[k].then(|| (on(k), polyps[k]))).collect();
                let frag = LitFrag { cells, width };
                let mut expr = NAIVE;
                expr[COUT_EXTEND] = 1.0;
                let mut left = 0.0;
                for (share, s) in HOURS.into_iter().chain([(0.0, DAY_S - 36000.0)]) {
                    let env = |k: usize| PatchEnv {
                        light: noon.map(|v| (v * share * on(k) / full) as f32),
                        flow_m_s: flow,
                        conc,
                        drift_c,
                        temp_c: w.temp_c,
                        omega: 1.0,
                        area_m2: if wet[k] { c.patch_area_m2(sp) + crowns[k] } else { 0.0 },
                        crown_m2: if wet[k] { crowns[k] } else { 0.0 },
                        in_reach: false,
                        prey_c: 0.0,
                    };
                    let envs: Vec<PatchEnv> = (0..wet.len()).map(env).collect();
                    let out = budget(&c, sp, &envs, &vec![expr; wet.len()], &Share::all(), STEP_S, &w.params);
                    let fed = out.eaten_pom_c + sp.body.assim * out.eaten_c + out.absorbed_c;
                    left += (out.fixed_c + fed - out.burnt_c) * s / STEP_S;
                }
                // a stony coral's sum is kept for the least depth only
                let deeper = if sp.soft.is_some() { 1.0 } else { c.depth_m / sp.body.depth_min_m };
                let got = day.leaves(&frag, flow) * deeper;
                let burns = c.tissue_c() * 0.03;
                assert!(
                    (got - left).abs() < 0.1 * burns,
                    "{} at {par} PAR, {flow} m/s: {got:e}, body {left:e}",
                    sp.name
                );
            }
        }
    }

    #[test]
    fn more_light_and_more_current_never_leave_less() {
        let w = coral_world(3);
        for species in 0..2 {
            let (day, _) = day(&w, species);
            let at = |par: f64, flow: f64| day.leaves(&LitFrag { cells: vec![Some((par, 0)), None], width: 10 }, flow);
            assert!(at(0.0, 0.2) < 0.0, "in the dark it starves");
            assert!(at(0.0, 0.2) < at(100.0, 0.2) && at(100.0, 0.2) <= at(1000.0, 0.2));
            assert!(at(1000.0, 0.01) < at(1000.0, 0.2));
            assert_eq!(at(100.0, 0.0), at(100.0, 0.001), "still water is the slowest current it knows");
        }
    }
}
