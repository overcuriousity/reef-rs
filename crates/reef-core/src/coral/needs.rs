//! What a species needs, worked out from the numbers that run its body: the light and the
//! current at which it breaks even over a day, the light that bleaches it, and what it eats.
//! Nothing here is a parameter; a species sheet shows these numbers.

use crate::config::Layer;
use crate::coral::body::{BURN_KJ, PatchEnv, Share, budget};
use crate::coral::brain::{COUT_EXTEND, NAIVE, naive_net};
use crate::coral::species::SpeciesDef;
use crate::coral::{Colony, CoralCell, Stalk, soft};
use crate::fields::{Field, N_FIELDS};
use crate::light::{Lamp, LightField, N_BANDS, default_schedule};
use crate::params::Params;

/// What a species needs to live, from its body's numbers (`SpeciesDef::needs`).
#[derive(Clone, Debug, PartialEq)]
pub struct Needs {
    /// PAR on the face at which a fully extended patch fixes what it burns in a day of the
    /// default schedule, µmol photons per m² per s at full power. `None`: no light is enough.
    pub par_min: Option<f64>,
    /// PAR above which the stress from unused light settles above `bleach_at`. `None`: never.
    pub par_stress: Option<f64>,
    /// The slowest current at which the patch still breaks even under the default lamp, m/s.
    pub flow_min: Option<f64>,
    /// The slowest current at which the patch grows its tissue by `GROW_A_DAY` under the default
    /// lamp, m/s. `None`: no current is enough.
    pub flow_grow: Option<f64>,
    pub temp_max_c: f64,
    /// Aragonite saturation below which a stony coral lays down nothing; `None` for a soft coral.
    pub omega_min: Option<f64>,
    pub feeds_on: Vec<&'static str>,
}

/// The current the light is searched in, m/s: the slower end of the reference tank's
/// current over its rock (0.18 to 0.37 m/s, changelog of 2026-12-05). At 0.1 m/s the oxygen
/// that can leave the tissue caps Pocillopora's fixation below its upkeep in any light.
pub(crate) const FLOW_M_S: f64 = 0.18;
/// The brightest light and the fastest current the searches try.
const PAR_MOST: f64 = 5000.0;
const FLOW_MOST: f64 = 1.0;
/// The growth `flow_grow` asks for, of the piece's own tissue a day: it doubles in five weeks.
/// This is in full light and with the polyps always out, so frags in a tank grow slower: at
/// 0.15 to 0.18 m/s xenia gained 0.9 to 1.6 % a day, at 0.04 m/s nothing (docs/gates-stage4.md).
const GROW_A_DAY: f64 = 0.02;
/// The day is walked in steps of ten minutes.
const STEP_S: f64 = 600.0;
const STEPS: u32 = 144;

/// Reef water at 25 degrees with a little of everything a coral takes (the values of the
/// body's tests), at aragonite saturation 1: nothing is laid down.
fn reef_water() -> [f64; N_FIELDS] {
    let mut conc = [0.0; N_FIELDS];
    conc[Field::O2 as usize] = 0.2;
    conc[Field::Dic as usize] = 2.0;
    conc[Field::Alk as usize] = 2.5;
    conc[Field::Ca as usize] = 10.0;
    conc[Field::Tan as usize] = 1e-3;
    conc[Field::No3 as usize] = 5e-3;
    conc[Field::Po4 as usize] = 2e-4;
    conc[Field::PomC as usize] = 0.01;
    conc[Field::PomN as usize] = 0.0015;
    conc[Field::PomP as usize] = 0.0001;
    conc
}

/// The smallest piece of the species that lives as stocked, with its polyps fully out, and
/// the tissue area and crown area of each of its cells. A stony coral: one patch. A soft
/// coral: one column of a frag's stalk, four cells with the polyps on the top one (a crown
/// does not live without its stalk).
pub(crate) fn piece(sp: &SpeciesDef) -> (Colony, Vec<(f64, f64)>) {
    let depth_m = sp.body.depth_min_m;
    let blank = |y: usize| CoralCell {
        x: 0,
        y: y as u16,
        host_c: 0.0,
        sym_c: 0.0,
        ext: 1.0,
        touch: 0.0,
        stress: 0.0,
        light_mean: 0.0,
        pulse: 0.0,
        pigment: 1.0,
    };
    let mut colony = Colony {
        id: 0,
        species: 0,
        form: 0,
        parent: None,
        born_step: 0,
        layer: Layer::Rock,
        behaviour: crate::coral::controller::CoralBehaviour::Network(naive_net()),
        cells: Vec::new(),
        tips: Vec::new(),
        stalks: Vec::new(),
        depth_m,
        reserve_c: 0.0,
        skeleton_mol: 0.0,
        alive: true,
        last_spawn_step: 0,
    };
    let area = colony.patch_area_m2(sp);
    let mut areas = Vec::new();
    match &sp.soft {
        Some(so) => {
            let stalk = Stalk::upright(0, 3, 4, 3);
            let width = so.stalk_width_cells.round().max(1.0);
            let crown = soft::polyps(&stalk, so) as f64 * so.polyp_area_m2 / width;
            for y in 0..4 {
                let crown = if y == 0 { crown } else { 0.0 };
                let mut cell = blank(y);
                cell.host_c = soft::cell_c(depth_m, so);
                cell.sym_c = sp.body.sym_c_m2 * (area + crown);
                colony.cells.push(cell);
                areas.push((area + crown, crown));
            }
            colony.stalks.push(stalk);
        }
        None => {
            let mut cell = blank(0);
            cell.host_c = sp.body.host_c_m2 * area;
            cell.sym_c = sp.body.sym_c_m2 * area;
            colony.cells.push(cell);
            areas.push((area, 0.0));
        }
    }
    colony.reserve_c = sp.body.reserve_start * colony.tissue_c();
    (colony, areas)
}

/// One day of the default schedule for the species' `piece`, its state held as stocked:
/// the carbon it fixes and burns (mol), and the day's mean share of absorbed light its
/// symbionts could not use (0 by night). `par` is the PAR on its faces at full power, with
/// the default lamp's spectrum; `flow` the current, m/s.
fn day_balance(sp: &SpeciesDef, par: f64, flow: f64, p: &Params) -> (f64, f64, f64) {
    let lamp = Lamp::default_lamp(p.equipment.surface_par);
    let full: [f32; N_BANDS] = lamp.output(&[1.0; 5]).map(|v| v as f32);
    let scale = if LightField::par(&full) > 0.0 { par / LightField::par(&full) } else { 0.0 };
    let schedule = default_schedule();
    let (colony, areas) = piece(sp);
    let mut expr = NAIVE;
    expr[COUT_EXTEND] = 1.0;
    let exprs = vec![expr; colony.cells.len()];
    let conc = reef_water();
    let dt_day = STEP_S / 86400.0;
    let (mut fixed, mut burnt, mut unused) = (0.0, 0.0, 0.0);
    for k in 0..STEPS {
        let now = lamp.output(&schedule.levels(k * STEP_S as u32 + STEP_S as u32 / 2));
        let light: [f32; N_BANDS] = std::array::from_fn(|b| (now[b] * scale) as f32);
        let envs: Vec<PatchEnv> = areas
            .iter()
            .map(|(area_m2, crown_m2)| PatchEnv {
                light,
                flow_m_s: flow,
                conc,
                drift_c: 0.005,
                temp_c: 25.0,
                omega: 1.0,
                area_m2: *area_m2,
                crown_m2: *crown_m2,
                in_reach: false,
                prey_c: 0.0,
            })
            .collect();
        let out = budget(&colony, sp, &envs, &exprs, &Share::all(), STEP_S, p);
        fixed += out.fixed_c;
        burnt += out.burnt_c;
        // The patches start without stress and below the heat limit, so the stress a step
        // leaves is `ros_k × unused share × dt` (rule 4 of the body).
        let total: f64 = areas.iter().map(|a| a.0).sum();
        let stress: f64 = out.cells.iter().zip(&areas).map(|(c, a)| c.stress as f64 * a.0).sum::<f64>() / total;
        unused += stress / (sp.body.ros_k * dt_day) / STEPS as f64;
    }
    (fixed, burnt, unused)
}

/// The least `x` in `lo..=hi` at which `enough` holds, for an `enough` that holds from some
/// point on: `None` if not even at `hi`, `lo` if already there.
fn least(lo: f64, hi: f64, enough: impl Fn(f64) -> bool) -> Option<f64> {
    if !enough(hi) {
        return None;
    }
    if enough(lo) {
        return Some(lo);
    }
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if enough(mid) { hi = mid } else { lo = mid }
    }
    Some(hi)
}

impl SpeciesDef {
    /// What this species needs, from the same numbers that run its body: see `Needs`. The
    /// water is reef water at 25 degrees, the current 0.18 m/s where it is not searched, the
    /// lamp the default one on its default schedule.
    pub fn needs(&self, p: &Params) -> Needs {
        let b = &self.body;
        let pays = |par: f64, flow: f64| {
            let (fixed, burnt, _) = day_balance(self, par, flow, p);
            fixed >= burnt
        };
        // Tissue is built from what the day leaves over, and building it burns carbon too.
        let tissue: f64 = piece(self).0.cells.iter().map(|c| c.host_c).sum();
        let growth = GROW_A_DAY * tissue * (1.0 + b.cost_tissue_kj / BURN_KJ);
        let grows = |flow: f64| {
            let (fixed, burnt, _) = day_balance(self, p.equipment.surface_par, flow, p);
            fixed - burnt >= growth
        };
        let mut feeds_on = Vec::new();
        if b.clearance > 0.0 {
            feeds_on.push("particles");
            feeds_on.push("drifting microbes");
        }
        if b.catch_copepods > 0.0 {
            feeds_on.push("copepods");
        }
        if b.dom_uptake_m_per_day > 0.0 {
            feeds_on.push("dissolved organic matter");
        }
        Needs {
            par_min: least(0.0, PAR_MOST, |par| pays(par, FLOW_M_S)),
            par_stress: least(0.0, PAR_MOST, |par| {
                b.ros_k * day_balance(self, par, FLOW_M_S, p).2 >= b.repair * b.bleach_at
            }),
            flow_min: least(0.0, FLOW_MOST, |flow| pays(p.equipment.surface_par, flow)),
            flow_grow: least(0.0, FLOW_MOST, grows),
            temp_max_c: b.temp_max,
            omega_min: self.stony.as_ref().map(|_| 1.0),
            feeds_on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coral::species::built_in;

    #[test]
    fn the_needs_are_finite_and_ordered() {
        for sp in built_in() {
            let n = sp.needs(&Params::default_params());
            let (lo, hi) = (n.par_min.unwrap(), n.par_stress.unwrap_or(f64::INFINITY));
            assert!(lo > 0.0 && lo < 300.0 && lo < hi, "{}: {lo} {hi}", sp.name);
            assert!(n.flow_min.unwrap() < 0.37, "the reference tank's current is enough");
            assert!(n.flow_grow.unwrap() > n.flow_min.unwrap(), "{}: growing takes more than living", sp.name);
            assert_eq!(n.temp_max_c, sp.body.temp_max);
            assert_eq!(n.omega_min.is_some(), sp.stony.is_some());
            assert!(n.feeds_on.contains(&"particles") && n.feeds_on.contains(&"drifting microbes"));
        }
    }

    #[test]
    fn xenia_lives_in_a_current_too_slow_to_grow_in() {
        // in full tanks its frags gained nothing at 0.04 m/s and grew at 0.15 (gates-stage4.md)
        let n = built_in()[1].needs(&Params::default_params());
        assert!(n.flow_min.unwrap() < 0.04, "{n:?}");
        assert!((0.08..0.15).contains(&n.flow_grow.unwrap()), "{n:?}");
    }

    #[test]
    fn more_upkeep_needs_more_light() {
        let mut sp = built_in().remove(0);
        let before = sp.needs(&Params::default_params()).par_min.unwrap();
        sp.body.maint_host *= 2.0;
        let after = sp.needs(&Params::default_params()).par_min;
        assert!(after.is_none_or(|v| v > before));
    }

    #[test]
    fn the_light_it_needs_is_the_light_it_breaks_even_at() {
        let p = Params::default_params();
        for sp in built_in() {
            let par = sp.needs(&p).par_min.unwrap();
            let (fixed, burnt, _) = day_balance(&sp, par, FLOW_M_S, &p);
            assert!((fixed - burnt).abs() < 0.01 * burnt, "{}: {fixed} {burnt}", sp.name);
            let (fixed, burnt, _) = day_balance(&sp, 0.9 * par, FLOW_M_S, &p);
            assert!(fixed < 0.99 * burnt, "{}: below its light it fixes {fixed} and burns {burnt}", sp.name);
        }
    }

    #[test]
    fn the_stressing_light_is_where_the_stress_settles_at_bleaching() {
        let p = Params::default_params();
        for sp in built_in() {
            let Some(par) = sp.needs(&p).par_stress else { continue };
            let b = &sp.body;
            let (_, _, unused) = day_balance(&sp, par, FLOW_M_S, &p);
            assert!((b.ros_k * unused - b.repair * b.bleach_at).abs() < 0.01 * b.repair * b.bleach_at, "{}", sp.name);
        }
    }

    #[test]
    fn a_coral_that_cannot_break_even_states_no_light() {
        let mut sp = built_in().remove(0);
        sp.body.maint_host *= 1000.0;
        let n = sp.needs(&Params::default_params());
        assert_eq!((n.par_min, n.flow_min, n.flow_grow), (None, None, None));
    }

    #[test]
    fn needs_feeds_on_reflects_actual_species_diets() {
        let p = Params::default_params();
        let all = built_in();
        let poc = all[0].needs(&p);
        let xen = all[1].needs(&p);
        assert!(poc.feeds_on.contains(&"copepods"), "Pocillopora eats copepods: {:?}", poc.feeds_on);
        assert!(!poc.feeds_on.contains(&"dissolved organic matter"), "{:?}", poc.feeds_on);
        assert!(
            xen.feeds_on.contains(&"dissolved organic matter"),
            "Xenia absorbs DOM: {:?}",
            xen.feeds_on
        );
        assert!(!xen.feeds_on.contains(&"copepods"), "{:?}", xen.feeds_on);
    }
}
