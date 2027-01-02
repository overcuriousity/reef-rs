//! An animal's body: what it can reach to eat, its stresses, and (Task 6) eating, breathing,
//! excretion and death, booked against the pool and the pores.

use crate::animal::Animal;
use crate::animal::species::{AnimalBody, AnimalDef, Diet, Food};
use crate::fields::N_FIELDS;
use crate::strain::Strain;
use crate::world::{Cache, World};

/// Allometric scaling of grazing and clearance with structural carbon (M^0.75).
pub fn intake_scale(c: f64, c_adult: f64) -> f64 {
    if !c.is_finite() || !c_adult.is_finite() || c <= 0.0 || c_adult <= 0.0 {
        return 0.0;
    }
    (c / c_adult).clamp(0.0, 1.0).powf(0.75)
}

/// Allometric scaling of crawling and swimming speed with structural carbon (length ~ M^(1/3)).
pub fn speed_scale(c: f64, c_adult: f64) -> f64 {
    if !c.is_finite() || !c_adult.is_finite() || c <= 0.0 || c_adult <= 0.0 {
        return 0.05;
    }
    (c / c_adult).clamp(0.05, 1.0).cbrt()
}

/// Overhead respiration burnt per mol of structural carbon built during growth.
pub const GROW_RESP_SHARE: f64 = 0.25;

/// What an animal ate in one coral step, mol.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Intake {
    /// Strain biomass taken from films: (strain, slot, mol C).
    pub films: Vec<(usize, usize, f64)>,
    /// Strain biomass taken from the open water: (strain, mol C).
    pub cells: Vec<(usize, f64)>,
    /// Particulate organic matter taken from the open water (`None`) or a slot's pore water:
    /// (where, [C, N, P] mol).
    pub particles: Vec<(Option<usize>, [f64; 3])>,
    /// Biomass already in its gut (a crab's prey, `CrabState::gut_c`), mol C.
    pub gut_c: f64,
    /// Soft tissue of corpses: (whose, [C, N, P] mol); who books the meal takes it from them
    /// (`corpse::eat_of`).
    pub corpses: Vec<(u64, [f64; 3])>,
}

/// Where an animal breathes and gives off what it gives off, and what it meets there.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimalEnv {
    pub temp_c: f64,
    /// Concentrations where it breathes, mol per m³.
    pub conc: [f64; N_FIELDS],
    /// `None` = the open water (in open water and on surfaces); a slot = that pore water.
    pub slot: Option<usize>,
}

/// What one animal's coral step changes, mol. Every element is conserved: what leaves the
/// water, the pores and the strains is in the animal's change, in what it gave off and in
/// `d_h2o`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimalOut {
    /// Change of the open water's fields.
    pub d_pool: [f64; N_FIELDS],
    /// Change of pore water fields: (slot, change).
    pub d_pore: Vec<(usize, [f64; N_FIELDS])>,
    /// Change of strain biomass: (strain, slot (`None` = open water), mol C).
    pub d_strains: Vec<(usize, Option<usize>, f64)>,
    /// Oxygen the animal asked for this step, mol O2 (before the share it was granted).
    pub o2_asked: f64,
    /// Water molecules formed by its burning.
    pub d_h2o: f64,
    /// Change of its structural and its reserve carbon.
    pub d_c: f64,
    /// Positive structural carbon newly built during growth this step, mol C.
    pub grew_c: f64,
    pub d_reserve: f64,
    pub d_harm: f32,
    /// Carbon eaten this step (before faeces).
    pub ate_c: f64,
    /// The chance it died in this step, before the draw decided (a pool takes this share of its
    /// heads, `animal::pool`).
    pub chance: f64,
    pub died: bool,
    /// Carbon that became particles because it died.
    pub dead_c: f64,
    /// Reserve beyond what the body holds, given off as dissolved organic matter, mol C.
    pub over_c: f64,
}

/// One coral step of an animal's body (design section 5): what it ate goes, beyond its
/// faeces, into its reserve; it breathes by `o2_share` (the share of what it asked that the
/// step grants) and its oxygen stress; young grow from the reserve towards their stage's size;
/// a reserve beyond `reserve_max` leaves as dissolved organic matter; stress harms it; it dies
/// by chance of harm, starvation, old age and suffocation (against the uniform `draw`), or
/// when starving has burnt it below half an egg. The dead become particles where it is.
pub fn body_step(
    def: &AnimalDef,
    g: &Animal,
    ate: &Intake,
    env: &AnimalEnv,
    o2_share: f64,
    draw: f64,
    dt_s: f64,
) -> AnimalOut {
    body_step_with(def, &def.body, g, ate, env, o2_share, f64::INFINITY, draw, dt_s)
}

/// `body_step` with the body's numbers given: those of the species (`body_step`) or of a
/// number of its animals together (`AnimalBody::scaled`, a pool), and with the most structural
/// carbon it can grow to, `most_c` (a crab between two moults).
#[allow(clippy::too_many_arguments)]
pub fn body_step_with(
    def: &AnimalDef,
    b: &AnimalBody,
    g: &Animal,
    ate: &Intake,
    env: &AnimalEnv,
    o2_share: f64,
    most_c: f64,
    draw: f64,
    dt_s: f64,
) -> AnimalOut {
    use crate::fields::Field;
    use crate::inventory::{BIOMASS_N_PER_C as RN, BIOMASS_P_PER_C as RP};
    const DAY_S: f64 = 86_400.0;
    let dt_d = dt_s / DAY_S;
    let mut out = AnimalOut::default();
    // what goes into or out of the water where the animal is
    let mut here = [0.0; N_FIELDS];

    // 1. eating
    let built = digest(ate, b.assim, &mut out, &mut here);
    let mut reserve = g.reserve + built;
    let mut c = g.c;

    // 2. breathing: the reserve is burnt first, then the body
    let temp = b.q10.powf((env.temp_c - 25.0) / 10.0);
    let basal_o2 = (b.resp_25 * temp * (c + reserve) * dt_d).max(0.0);
    let breathe = o2_share.clamp(0.0, 1.0) * (1.0 - o2_stress(def, env.conc[Field::O2 as usize]));
    // Estimate potential growth respiration so total O2 demand includes growth overhead.
    let (grow_target, grow_most) = match def.stages.get(g.stage as usize) {
        Some(stage) => {
            let target = stage.c_share * b.c_adult;
            let most = target / (stage.days * DAY_S) * temp * dt_s;
            (target.min(most_c), most)
        }
        None => (0.0, 0.0),
    };
    let rem_reserve_est = (reserve - basal_o2).max(0.0);
    let grow_est = grow_most.min(grow_target - c).min(rem_reserve_est / (1.0 + GROW_RESP_SHARE)).max(0.0);
    out.o2_asked = basal_o2 + grow_est * GROW_RESP_SHARE;
    let burn = basal_o2 * breathe;
    let from_reserve = burn.min(reserve);
    let from_body = (burn - from_reserve).min(c);
    reserve -= from_reserve;
    c -= from_body;
    let mut burnt = from_reserve + from_body;
    let starving = reserve <= 0.0;

    // 3. growth of the body from the reserve towards its stage's size (with growth respiration)
    if grow_most > 0.0 && breathe > 0.0 && reserve > 0.0 {
        let grow = grow_most.min(grow_target - c).min(reserve / (1.0 + GROW_RESP_SHARE)).max(0.0) * breathe;
        let grow_resp = grow * GROW_RESP_SHARE;
        c += grow;
        reserve -= grow + grow_resp;
        burnt += grow_resp;
        out.grew_c = grow;
    }
    here[Field::O2 as usize] -= burnt;
    here[Field::Dic as usize] += burnt;
    here[Field::Tan as usize] += burnt * RN;
    here[Field::Po4 as usize] += burnt * RP;
    out.d_h2o += burnt;
    // a reserve beyond what the body holds leaves as dissolved organic matter
    let over = (reserve - b.reserve_max * c).max(0.0);
    reserve -= over;
    out.over_c = over;
    here[Field::DomLC as usize] += over;
    here[Field::Tan as usize] += over * RN;
    here[Field::Po4 as usize] += over * RP;

    // 4. stress and harm
    let conc = &env.conc;
    let temp_stress = ((env.temp_c - b.temp_max) / 2.0).max((b.temp_min - env.temp_c) / 2.0).clamp(0.0, 1.0);
    let no2_s = no2_stress(def, conc[Field::No2 as usize]);
    let stress = tan_stress(def, conc[Field::Tan as usize]).max(no2_s).max(temp_stress);
    let harm = g.harm as f64;
    let heal = b.heal_per_day * harm * (1.0 - stress) * dt_d;
    let harm_now = (harm + b.harm_per_day * stress * dt_d - heal).clamp(0.0, 1.0);
    out.d_harm = (harm_now - harm) as f32;

    // 5. death
    let mut hazard = harm_now;
    if starving {
        hazard += 1.0 / b.starve_days;
    }
    if g.age_s > b.lifespan_days * DAY_S {
        hazard += 1.0;
    }
    if out.o2_asked > 0.0 {
        hazard += (1.0 - breathe) * 24.0 / b.anoxia_hours;
    }
    let pool_mode = !draw.is_finite();
    if pool_mode && c < 0.5 * b.c_egg {
        hazard += 1.0 / b.starve_days;
    }
    let chance = 1.0 - (-hazard * dt_d).exp();
    out.chance = chance;
    out.died = if pool_mode { c <= 0.0 } else { draw < chance || c < 0.5 * b.c_egg };
    if out.died {
        let dead = c + reserve;
        here[Field::PomC as usize] += dead;
        here[Field::PomN as usize] += dead * RN;
        here[Field::PomP as usize] += dead * RP;
        out.dead_c = dead;
        c = 0.0;
        reserve = 0.0;
    }
    out.d_c = c - g.c;
    out.d_reserve = reserve - g.reserve;
    add_at(&mut out, env.slot, &here);
    out
}

/// Eating `ate`, booked in `out` and, what is given off, in `here`: faeces leave as particles; the
/// share `assim` is built into biomass as far as its nitrogen and phosphorus allow, and what is
/// left of it over is given off. The biomass built, mol C.
pub(crate) fn digest(ate: &Intake, assim: f64, out: &mut AnimalOut, here: &mut [f64; N_FIELDS]) -> f64 {
    use crate::fields::Field;
    use crate::inventory::{BIOMASS_N_PER_C as RN, BIOMASS_P_PER_C as RP};
    let (mut c_in, mut n_in, mut p_in) = (0.0, 0.0, 0.0);
    for &(strain, slot, c) in &ate.films {
        out.d_strains.push((strain, Some(slot), -c));
        (c_in, n_in, p_in) = (c_in + c, n_in + c * RN, p_in + c * RP);
    }
    for &(strain, c) in &ate.cells {
        out.d_strains.push((strain, None, -c));
        (c_in, n_in, p_in) = (c_in + c, n_in + c * RN, p_in + c * RP);
    }
    for &(at, [c, n, p]) in &ate.particles {
        let mut taken = [0.0; N_FIELDS];
        taken[Field::PomC as usize] = -c;
        taken[Field::PomN as usize] = -n;
        taken[Field::PomP as usize] = -p;
        add_at(out, at, &taken);
        (c_in, n_in, p_in) = (c_in + c, n_in + n, p_in + p);
    }
    (c_in, n_in, p_in) = (c_in + ate.gut_c, n_in + ate.gut_c * RN, p_in + ate.gut_c * RP);
    for &(_, [c, n, p]) in &ate.corpses {
        (c_in, n_in, p_in) = (c_in + c, n_in + n, p_in + p);
    }
    out.ate_c = c_in;
    let waste = 1.0 - assim;
    here[Field::PomC as usize] += waste * c_in;
    here[Field::PomN as usize] += waste * n_in;
    here[Field::PomP as usize] += waste * p_in;
    let (a_c, a_n, a_p) = (assim * c_in, assim * n_in, assim * p_in);
    let built = a_c.min(a_n / RN).min(a_p / RP).max(0.0);
    here[Field::DomLC as usize] += a_c - built;
    here[Field::Tan as usize] += a_n - built * RN;
    here[Field::Po4 as usize] += a_p - built * RP;
    built
}

/// Adds `d` to the open water (`None`) or to a slot's pore water in `out`.
pub(crate) fn add_at(out: &mut AnimalOut, at: Option<usize>, d: &[f64; N_FIELDS]) {
    let target = match at {
        None => &mut out.d_pool,
        Some(slot) => match out.d_pore.iter().position(|(s, _)| *s == slot) {
            Some(i) => &mut out.d_pore[i].1,
            None => {
                out.d_pore.push((slot, [0.0; N_FIELDS]));
                &mut out.d_pore.last_mut().expect("just pushed").1
            }
        },
    };
    for f in 0..N_FIELDS {
        target[f] += d[f];
    }
}

/// The weight a diet gives a strain in a film (`Food::Strains` of an ability it carries), the
/// largest of those that match; 0 if none does.
pub fn film_weight(diet: &Diet, strain: &Strain) -> f64 {
    diet.foods
        .iter()
        .filter_map(|(food, w)| match food {
            Food::Strains { ability } if strain.has(*ability) => Some(*w),
            _ => None,
        })
        .fold(0.0, f64::max)
}

/// The weight a diet gives a strain adrift: as in a film, or `Food::DriftingCells`, the larger.
pub fn drift_weight(diet: &Diet, strain: &Strain) -> f64 {
    let drifting = diet.foods.iter().filter(|(f, _)| *f == Food::DriftingCells).map(|(_, w)| *w).fold(0.0, f64::max);
    film_weight(diet, strain).max(drifting)
}

/// The weight a diet gives particulate organic matter: `Food::Particles` or
/// `Food::KeeperFood` (keeper food arrives as particles), the larger.
pub fn particle_weight(diet: &Diet) -> f64 {
    diet.foods
        .iter()
        .filter(|(f, _)| matches!(f, Food::Particles | Food::KeeperFood))
        .map(|(_, w)| *w)
        .fold(0.0, f64::max)
}

/// What an animal grazing `slot` can reach of each strain its diet eats there (weight above
/// 0), mol C: the biomass above the film's refuge share, times (1 − attach) as the grazer
/// strains meet it (master spec 6.4). A strain whose attach wish was not evaluated this step
/// counts as firm and is spared. A deposit feeder (`spare_attached` false) swallows the film with
/// what holds on to it: every strain counts as loose (design 2026-12-11, section 3). One function
/// for the senses and for eating.
pub(crate) fn reachable_c(w: &World, cache: &Cache, slot: usize, diet: &Diet, spare_attached: bool) -> Vec<(usize, f64)> {
    let strains = &w.reg.strains;
    let total: f64 = strains.iter().map(|s| s.pore_c.get(slot).copied().unwrap_or(0.0).max(0.0)).sum();
    let Some(&crowd_m3) = cache.vol.crowd_m3.get(slot) else { return Vec::new() };
    if total <= 0.0 {
        return Vec::new();
    }
    // the film keeps `graze_refuge` per m³ of its water out of reach, as for the grazer strains
    let open = (total - w.params.microbe.graze_refuge * crowd_m3).max(0.0) / total;
    strains
        .iter()
        .enumerate()
        .filter(|(_, s)| film_weight(diet, s) > 0.0)
        .filter_map(|(i, s)| {
            let bio = s.pore_c.get(slot).copied().unwrap_or(0.0).max(0.0);
            if bio <= 0.0 {
                return None;
            }
            let attach = if spare_attached {
                let attach = cache.attach_slot.get(i).and_then(|v| v.get(slot)).copied().unwrap_or(f32::NAN);
                if attach.is_nan() { 1.0 } else { attach.clamp(0.0, 1.0) as f64 }
            } else {
                0.0
            };
            Some((i, bio * (1.0 - attach) * open))
        })
        .collect()
}

/// What an animal grazing `slot` eats in a step of `dt_s` by its eating output `eat` (0 to 1):
/// at most `eat × graze_rate × dt_s` of what it can reach of the film (`reachable_c`) and of the
/// slot's pore particles, shared by the diet's weights, each of its real animals taking at most
/// half of what is left (`intake`). Any slot: a surface's, or a glass tile's for a forager on
/// the glass.
#[cfg(test)]
pub(crate) fn graze_slot(w: &World, cache: &Cache, def: &AnimalDef, slot: usize, eat: f32, dt_s: f64) -> Intake {
    graze_slot_scaled(w, cache, def, slot, eat, dt_s, 1.0)
}

pub(crate) fn graze_slot_scaled(
    w: &World,
    cache: &Cache,
    def: &AnimalDef,
    slot: usize,
    eat: f32,
    dt_s: f64,
    scale: f64,
) -> Intake {
    let cap = 1.0 - 0.5f64.powi(def.represents.clamp(1, 64) as i32);
    graze_heads(w, cache, def, slot, eat, dt_s, scale, cap)
}

/// What `heads` times one simulated animal of `def` grazing `slot` eat in a step of `dt_s`, as
/// `graze_slot`, taking at most the share `cap` of anything reachable (a pool of hidden animals
/// takes at most half, `animal::pool`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn graze_heads(
    w: &World,
    cache: &Cache,
    def: &AnimalDef,
    slot: usize,
    eat: f32,
    dt_s: f64,
    heads: f64,
    cap: f64,
) -> Intake {
    use crate::fields::Field;
    let mut ate = Intake::default();
    let eat = eat.clamp(0.0, 1.0) as f64;
    let most = eat * def.body.graze_rate * heads * dt_s;
    if most.is_nan() || most <= 0.0 {
        return ate;
    }
    let wp = particle_weight(&def.diet);
    let films = reachable_c(w, cache, slot, &def.diet, !def.deposit);
    let pore = [Field::PomC, Field::PomN, Field::PomP]
        .map(|f| w.pore.f[f as usize].get(slot).copied().unwrap_or(0.0).max(0.0));
    let w_dead = def.body.carrion;
    let dead: Vec<(u64, [f64; 3])> =
        if w_dead > 0.0 && !w.animals.corpses.is_empty() { super::corpse::at_slot(w, slot).collect() } else { Vec::new() };
    let offered: f64 =
        films.iter().map(|(i, c)| film_weight(&def.diet, &w.reg.strains[*i]) * c).sum::<f64>()
            + wp * pore[0]
            + w_dead * dead.iter().map(|(_, t)| t[0]).sum::<f64>();
    if offered <= 0.0 {
        return ate;
    }
    for (i, c) in films {
        let take = (most * film_weight(&def.diet, &w.reg.strains[i]) * c / offered).min(cap * c);
        if take > 0.0 {
            ate.films.push((i, slot, take));
        }
    }
    if wp > 0.0 && pore[0] > 0.0 {
        let share = (most * wp / offered).min(cap);
        ate.particles.push((Some(slot), pore.map(|v| v * share)));
    }
    for (id, tissue) in dead {
        let share = (most * w_dead / offered).min(cap);
        ate.corpses.push((id, tissue.map(|v| v * share)));
    }
    ate
}

/// What an animal eats in a step of `dt_s` by its eating output `eat` (0 to 1), from the world
/// as it stands. On a surface with a film it grazes: at most `eat × graze_rate × dt_s` of what
/// it can reach of the film (`reachable_c`) and of the pore water's particles, shared by the
/// diet's weights. Elsewhere it clears `eat × clearance × dt_s` of open water of drifting
/// cells and particles, by the weights, and takes at most `eat × graze_rate × dt_s` in all.
/// Each of its real animals takes at most half of what is left of anything in one step, so a
/// representative of N takes at most 1 - 0.5^N of it (as N heads booked one after another
/// would). The caller books it in list order, so the next animal finds what this one left.
pub(crate) fn intake(w: &World, cache: &Cache, def: &AnimalDef, a: &Animal, eat: f32, dt_s: f64) -> Intake {
    use crate::animal::senses::{Spot, spot_of_animal};
    use crate::fields::Field;
    let mut ate = Intake::default();
    let eat = eat.clamp(0.0, 1.0) as f64;
    let scale = intake_scale(a.c, def.body.c_adult);
    let most = eat * def.body.graze_rate * scale * dt_s;
    if most <= 0.0 {
        return ate;
    }
    let wp = particle_weight(&def.diet);
    let cap = 1.0 - 0.5f64.powi(def.represents.clamp(1, 64) as i32);
    match spot_of_animal(w, a) {
        Spot::Surface { slot } if slot != usize::MAX && a.on_surface => {
            return graze_slot_scaled(w, cache, def, slot, eat as f32, dt_s, scale);
        }
        Spot::Coral | Spot::Solid | Spot::Outside => {}
        _ => {
            let pool_m3 = cache.vol.pool_m3;
            if pool_m3.is_nan() || pool_m3 <= 0.0 {
                return ate;
            }
            let cleared = (eat * def.body.clearance * scale * dt_s / pool_m3).min(cap);
            let mut cells: Vec<(usize, f64)> = w
                .reg
                .strains
                .iter()
                .enumerate()
                .map(|(i, st)| (i, st.pool_c.max(0.0) * cleared * drift_weight(&def.diet, st)))
                .filter(|(_, c)| *c > 0.0)
                .collect();
            let pool = [Field::PomC, Field::PomN, Field::PomP].map(|f| w.pool[f as usize].max(0.0));
            let mut particles = pool.map(|v| v * cleared * wp);
            let total = cells.iter().map(|(_, c)| c).sum::<f64>() + particles[0];
            if total > most {
                let k = most / total;
                cells.iter_mut().for_each(|(_, c)| *c *= k);
                particles = particles.map(|v| v * k);
            }
            ate.cells = cells;
            if particles[0] > 0.0 {
                ate.particles.push((None, particles));
            }
        }
    }
    ate
}

/// Oxygen stress from 0 to 1: none at twice `o2_min` and above, full at `o2_min` and below.
pub fn o2_stress(def: &AnimalDef, o2: f64) -> f64 {
    let m = def.body.o2_min;
    if o2.is_nan() {
        return 1.0;
    }
    if m <= 0.0 {
        return if o2 <= 0.0 { 1.0 } else { 0.0 };
    }
    ((2.0 * m - o2) / m).clamp(0.0, 1.0)
}

/// Linear stress above `stress_floor * tol`, reaching 1 at `tol`.
fn toxin_stress(conc: f64, tol: f64, floor_share: f64) -> f64 {
    if conc.is_nan() {
        return 1.0;
    }
    let floor = floor_share.clamp(0.0, 0.99) * tol;
    let span = tol - floor;
    if span <= 0.0 {
        return if conc > floor { 1.0 } else { 0.0 };
    }
    ((conc - floor) / span).clamp(0.0, 1.0)
}

/// Ammonia stress from 0 to 1: none below `stress_floor * tan_tol`, full at `tan_tol`.
pub fn tan_stress(def: &AnimalDef, tan: f64) -> f64 {
    toxin_stress(tan, def.body.tan_tol, def.body.stress_floor)
}

/// Nitrite stress from 0 to 1: none below `stress_floor * no2_tol`, full at `no2_tol`.
pub fn no2_stress(def: &AnimalDef, no2: f64) -> f64 {
    toxin_stress(no2, def.body.no2_tol, def.body.stress_floor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::built_in_animals;
    use crate::strain::Ability;

    /// A small world, its cache with every attach wish evaluated at `attach`, and a surface
    /// slot of the rock layer where a strain the copepod eats has grown to ten times the
    /// film's refuge (a new tank's films are all below it).
    fn film_world(attach: f32) -> (World, Box<Cache>, usize) {
        let mut w = crate::testutil::small_world(5);
        let mut cache = Box::new(w.build_cache());
        let diet = &built_in_animals()[0].diet;
        cache.attach_slot = vec![vec![attach; w.n_slots()]; w.reg.strains.len()];
        let slot = (0..w.grid.n_porous())
            .find(|&slot| w.reg.strains.iter().any(|s| s.pore_c[slot] > 1e-9 && film_weight(diet, s) > 0.0))
            .expect("some film the copepod eats");
        let i = w.reg.strains.iter().position(|s| s.pore_c[slot] > 1e-9 && film_weight(diet, s) > 0.0).unwrap();
        w.reg.strains[i].pore_c[slot] = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        (w, cache, slot)
    }

    #[test]
    fn intake_on_a_surface_is_graze_slot_of_its_slot() {
        let (w, cache, slot) = film_world(0.0);
        let def = &built_in_animals()[0];
        let (fx, fy) = (0..w.grid.w * FINE * w.grid.h * FINE)
            .map(|i| (i % (w.grid.w * FINE), i / (w.grid.w * FINE)))
            .find(|&(x, y)| where_is(&w, Layer3::Rock, x, y) == Spot::Surface { slot })
            .expect("a fine cell beside the slot");
        let a = crate::animal::Animal { on_surface: true, ..animal(0, fx as f32 + 0.5, fy as f32 + 0.5) };
        let by_intake = intake(&w, &cache, def, &a, 0.8, 60.0);
        assert!(!by_intake.films.is_empty());
        assert_eq!(by_intake, graze_slot(&w, &cache, def, slot, 0.8, 60.0));
    }

    #[test]
    fn a_copepod_grazes_the_face_slot_and_the_books_close() {
        let mut w = crate::testutil::small_world_with_copepods(3);
        crate::animal::pool::bring_out(&mut w, 1);
        let ((fx, fy), face) = crate::animal::senses::tests::open_face(&w);
        let def = w.animals.defs[0].clone();
        // a loose film the copepod eats on the face, above the grazing refuge
        let mut cache = Box::new(w.build_cache());
        cache.attach_slot = vec![vec![0.0; w.n_slots()]; w.reg.strains.len()];
        let i = w.reg.strains.iter().position(|s| film_weight(&def.diet, s) > 0.0).expect("a strain it eats");
        w.reg.strains[i].pore_c[face] = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[face];
        let mut a = w.animals.list[0].clone();
        (a.x, a.y, a.layer, a.on_face, a.on_surface) = (fx as f32 + 0.5, fy as f32 + 0.5, Layer3::Rock, true, true);
        let ate = intake(&w, &cache, &def, &a, 0.8, 60.0);
        assert_eq!(ate, graze_slot(&w, &cache, &def, face, 0.8, 60.0), "from the face slot and nowhere else");
        assert!(!ate.films.is_empty());
        // in the tank, a step later every mole is still booked
        w.animals.list[0] = a;
        let before = w.inventory();
        w.step();
        assert!(w.drift_since(before) < 1e-12, "the books close");
    }

    #[test]
    fn firm_films_are_spared() {
        let diet = built_in_animals()[0].diet.clone();
        let (w, cache, slot) = film_world(1.0);
        assert!(reachable_c(&w, &cache, slot, &diet, true).iter().all(|(_, c)| *c == 0.0));
        let (w, cache, slot) = film_world(0.0);
        let loose = reachable_c(&w, &cache, slot, &diet, true);
        assert!(loose.iter().any(|(_, c)| *c > 0.0));
        for (i, c) in &loose {
            assert!(*c <= w.reg.strains[*i].pore_c[slot] + 1e-18, "never more than is there");
            assert!(film_weight(&diet, &w.reg.strains[*i]) > 0.0, "only strains the diet eats");
        }
        let mut unevaluated = cache.clone();
        unevaluated.attach_slot.clear();
        assert!(reachable_c(&w, &unevaluated, slot, &diet, true).iter().all(|(_, c)| *c == 0.0));
    }

    #[test]
    fn a_deposit_feeder_takes_attached_strains() {
        let (w, cache, slot) = film_world(1.0);
        let grazer = built_in_animals()[0].clone();
        assert!(graze_slot(&w, &cache, &grazer, slot, 1.0, 60.0).films.is_empty(), "a grazer spares firm films");
        let worm = AnimalDef { deposit: true, ..grazer };
        let ate = graze_slot(&w, &cache, &worm, slot, 1.0, 60.0);
        assert!(ate.films.iter().any(|(_, _, c)| *c > 0.0), "a deposit feeder swallows them");
    }

    #[test]
    fn a_deposit_feeder_keeps_the_refuge() {
        let (w, cache, slot) = film_world(1.0);
        let diet = built_in_animals()[0].diet.clone();
        let total: f64 = w.reg.strains.iter().map(|s| s.pore_c[slot].max(0.0)).sum();
        let open = (total - w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot]).max(0.0) / total;
        let reach = reachable_c(&w, &cache, slot, &diet, false);
        assert!(!reach.is_empty());
        for (i, c) in reach {
            let want = w.reg.strains[i].pore_c[slot] * open;
            assert!((c - want).abs() <= 1e-12 * want.max(1e-30), "strain {i}: {c} against {want}");
        }
    }

    #[test]
    fn the_diet_weighs_strains_by_ability() {
        let diet = Diet { foods: vec![(Food::Strains { ability: Ability::Photo }, 0.8), (Food::DriftingCells, 0.3)] };
        let w = crate::testutil::small_world(5);
        for s in &w.reg.strains {
            let want = if s.has(Ability::Photo) { 0.8 } else { 0.0 };
            assert_eq!(film_weight(&diet, s), want);
            assert_eq!(drift_weight(&diet, s), want.max(0.3));
        }
        assert_eq!(particle_weight(&diet), 0.0);
        assert_eq!(particle_weight(&built_in_animals()[0].diet), 0.5);
    }

    use crate::animal::Layer3;
    use crate::animal::senses::{Spot, where_is};
    use crate::animal::tests::animal;
    use crate::config::FINE;
    use crate::fields::Field;
    use crate::inventory::{Elements, biomass_elements, field_elements};
    use crate::rng::Rng;

    const COR_S: f64 = 60.0;

    fn pool_env(o2: f64) -> AnimalEnv {
        let mut conc = [0.0; N_FIELDS];
        conc[Field::O2 as usize] = o2;
        AnimalEnv { temp_c: 25.0, conc, slot: None }
    }

    /// Everything a step moved, as elements: zero when nothing was made or lost.
    fn balance(out: &AnimalOut) -> Elements {
        let mut e = Elements::default();
        for f in Field::ALL {
            e.add(field_elements(f).scaled(out.d_pool[f as usize]));
            for (_, d) in &out.d_pore {
                e.add(field_elements(f).scaled(d[f as usize]));
            }
        }
        let strains: f64 = out.d_strains.iter().map(|(_, _, c)| c).sum();
        e.add(biomass_elements().scaled(strains + out.d_c + out.d_reserve));
        e.o += out.d_h2o;
        e
    }

    fn apply(g: &mut Animal, out: &AnimalOut) {
        g.c += out.d_c;
        g.reserve += out.d_reserve;
        g.harm += out.d_harm;
        g.age_s += COR_S;
    }

    fn meal(def: &AnimalDef) -> Intake {
        let c = def.body.graze_rate * COR_S;
        let n = c * crate::inventory::BIOMASS_N_PER_C;
        Intake { films: vec![(0, 3, c)], cells: vec![(1, 0.2 * c)], particles: vec![(None, [0.3 * c, 0.5 * n, 0.0])], ..Intake::default() }
    }

    #[test]
    fn a_fed_copepod_grows_and_a_starved_one_dies() {
        let def = &built_in_animals()[0];
        let mut young = Animal { stage: 0, c: def.body.c_egg, reserve: 0.0, ..animal(0, 1.0, 1.0) };
        let mut rng = Rng::new(1, 2, 3);
        for _ in 0..2 * 1440 {
            let out = body_step(def, &young, &meal(def), &pool_env(0.2), 1.0, rng.unit(), COR_S);
            assert!(!out.died, "a fed young copepod lives");
            apply(&mut young, &out);
        }
        assert!(young.c > 10.0 * def.body.c_egg, "it grew: {} from {}", young.c, def.body.c_egg);
        assert!(young.c <= def.stages[0].c_share * def.body.c_adult * (1.0 + 1e-12), "not beyond its stage");
        assert!(young.reserve <= def.body.reserve_max * young.c * (1.0 + 1e-12));

        let mut starved: Vec<Animal> = (0..100).map(|i| animal(i, 1.0, 1.0)).collect();
        let mut dead_at = Vec::new();
        for step in 0..12 * 1440 {
            for a in starved.iter_mut().filter(|a| a.c > 0.0) {
                let out = body_step(def, a, &Intake::default(), &pool_env(0.2), 1.0, rng.unit(), COR_S);
                apply(a, &out);
                if out.died {
                    dead_at.push(step);
                }
            }
        }
        assert_eq!(dead_at.len(), 100, "every starved copepod died within 12 days");
        assert!(dead_at.iter().all(|s| *s > 60), "none in its first hour");
    }

    #[test]
    fn what_a_body_cannot_hold_is_told() {
        let def = &built_in_animals()[0];
        let step = |reserve: f64| {
            let a = Animal { reserve: reserve * def.body.reserve_max * def.body.c_adult, ..animal(3, 1.0, 1.0) };
            body_step(def, &a, &meal(def), &pool_env(0.2), 1.0, 0.9, COR_S)
        };
        let (full, hungry) = (step(1.0), step(0.2));
        // beside it, only what of the meal had no nitrogen or phosphorus to go with it is dissolved
        let dissolved = |o: &AnimalOut| o.d_pool[Field::DomLC as usize];
        assert!(full.over_c > 0.0);
        assert!((full.over_c - (dissolved(&full) - dissolved(&hungry))).abs() < 1e-18, "{}", full.over_c);
        assert_eq!(hungry.over_c, 0.0);
    }

    #[test]
    fn body_step_conserves_c_n_p_o() {
        let def = &built_in_animals()[0];
        let fed = animal(0, 1.0, 1.0);
        let starving = Animal { reserve: 0.0, ..animal(1, 1.0, 1.0) };
        let dying = Animal { harm: 1.0, age_s: 1e9, ..animal(2, 1.0, 1.0) };
        let full = Animal { reserve: def.body.reserve_max * def.body.c_adult, ..animal(3, 1.0, 1.0) };
        let mut pore = pool_env(0.2);
        pore.slot = Some(7);
        for (g, ate, env, draw) in [
            (&fed, meal(def), pool_env(0.2), 0.9),
            (&starving, Intake::default(), pool_env(0.2), 0.9),
            (&dying, meal(def), pool_env(0.2), 0.0),
            (&full, meal(def), pore.clone(), 0.9),
            (&fed, meal(def), pool_env(0.0), 0.9),
        ] {
            let out = body_step(def, g, &ate, &env, 0.7, draw, COR_S);
            let e = balance(&out);
            let scale = def.body.c_adult;
            for (what, v) in [("c", e.c), ("n", e.n), ("p", e.p), ("o", e.o)] {
                assert!(v.abs() < 1e-12 * scale, "{what} off by {v} (animal {})", g.id);
            }
            assert!(out.o2_asked > 0.0);
        }
        let out = body_step(def, &dying, &meal(def), &pool_env(0.2), 1.0, 0.0, COR_S);
        assert!(out.died);
    }

    #[test]
    fn no_oxygen_kills_by_suffocation_and_stays_finite() {
        let def = &built_in_animals()[0];
        let mut rng = Rng::new(4, 5, 6);
        let mut list: Vec<Animal> = (0..100).map(|i| animal(i, 1.0, 1.0)).collect();
        let mut particles = 0.0;
        for _ in 0..2 * 1440 {
            for a in list.iter_mut().filter(|a| a.c > 0.0) {
                let out = body_step(def, a, &Intake::default(), &pool_env(0.0), 0.0, rng.unit(), COR_S);
                assert!(out.d_pool.iter().all(|v| v.is_finite()) && out.d_c.is_finite() && out.d_reserve.is_finite());
                assert_eq!(out.d_pool[Field::Dic as usize], 0.0, "nothing is burnt without oxygen");
                particles += out.d_pool[Field::PomC as usize];
                apply(a, &out);
            }
        }
        assert!(list.iter().all(|a| a.c == 0.0 && a.reserve == 0.0), "all suffocated");
        let start = 100.0 * (def.body.c_adult * 1.2);
        assert!((particles - start).abs() < 1e-12 * start, "all their matter became particles");
    }

    #[test]
    fn an_animal_that_dies_books_its_last_matter() {
        let def = &built_in_animals()[0];
        let g = Animal { harm: 1.0, ..animal(0, 1.0, 1.0) };
        let out = body_step(def, &g, &meal(def), &pool_env(0.2), 1.0, 0.0, COR_S);
        assert!(out.died);
        assert_eq!((g.c + out.d_c, g.reserve + out.d_reserve), (0.0, 0.0));
        assert!(out.dead_c > 0.0);
        assert!(out.d_pool[Field::PomC as usize] >= out.dead_c);
        assert!(balance(&out).c.abs() < 1e-12 * def.body.c_adult);
    }

    #[test]
    fn an_animal_eats_what_is_in_reach_and_no_more_than_half() {
        let def = &built_in_animals()[0];
        let (mut w, cache, slot) = film_world(0.0);
        // on the film's surface, holding on
        let (cl, grid) = (Layer3::Rock, &w.grid);
        assert!(slot < grid.n_porous(), "a surface of the rock layer");
        let (ex, ey) = grid.cell_of(slot);
        let above = (ex * crate::config::FINE, ey * crate::config::FINE - 1);
        let mut a = Animal { on_surface: true, ..animal(0, above.0 as f32 + 0.5, above.1 as f32 + 0.5) };
        a.layer = cl;
        let surface = crate::animal::senses::where_is(&w, cl, above.0, above.1);
        if let crate::animal::senses::Spot::Surface { slot: s } = surface
            && s == slot
        {
            let ate = intake(&w, &cache, def, &a, 1.0, COR_S);
            let reach = reachable_c(&w, &cache, slot, &def.diet, true);
            let total: f64 =
                ate.films.iter().map(|(_, _, c)| c).sum::<f64>() + ate.particles.iter().map(|(_, p)| p[0]).sum::<f64>();
            assert!(total > 0.0 && total <= def.body.graze_rate * COR_S * (1.0 + 1e-12), "{total}");
            for (i, s, c) in &ate.films {
                assert_eq!(*s, slot);
                let r = reach.iter().find(|(j, _)| j == i).unwrap().1;
                assert!(*c <= (1.0 - 0.5f64.powi(def.represents as i32)) * r);
            }
            assert!(ate.cells.is_empty(), "a grazer on a film does not filter the water");
            assert_eq!(intake(&w, &cache, def, &a, 0.0, COR_S), Intake::default(), "no eating, nothing eaten");
        } else {
            panic!("the test's animal is not above the film's slot: {surface:?}");
        }
        // in open water it filters drifting cells and particles
        w.pool[crate::fields::Field::PomC as usize] = 1e-3 * cache.vol.pool_m3;
        let (ox, oy) = crate::animal::senses::tests::open_water(&w, 2);
        let free = animal(1, ox as f32 + 0.5, oy as f32 + 0.5);
        let ate = intake(&w, &cache, def, &free, 1.0, COR_S);
        assert!(ate.films.is_empty());
        assert!(!ate.particles.is_empty() && ate.particles[0].0.is_none());
        let total: f64 = ate.cells.iter().map(|(_, c)| c).sum::<f64>() + ate.particles[0].1[0];
        assert!(total > 0.0 && total <= def.body.graze_rate * COR_S * (1.0 + 1e-12));
        for (i, c) in &ate.cells {
            assert!(*c <= 0.5 * w.reg.strains[*i].pool_c);
        }
    }

    #[test]
    fn stresses_run_from_none_to_full() {
        let def = &built_in_animals()[0];
        let m = def.body.o2_min;
        assert_eq!(o2_stress(def, 3.0 * m), 0.0);
        assert_eq!(o2_stress(def, 0.5 * m), 1.0);
        assert!((o2_stress(def, 1.5 * m) - 0.5).abs() < 1e-12);
        assert_eq!(tan_stress(def, 0.0), 0.0);
        assert_eq!(tan_stress(def, 9.0 * def.body.tan_tol), 1.0);
        assert!(o2_stress(def, f64::NAN).is_finite() && tan_stress(def, -1.0) == 0.0);
    }

    #[test]
    fn a_representative_books_ten_times_one_animal() {
        let ten = &crate::animal::species::tisbe_of(10);
        let one = &crate::animal::species::tisbe_of(1);
        let a10 = Animal { c: ten.body.c_adult, reserve: 0.2 * ten.body.c_adult, ..animal(0, 1.0, 1.0) };
        let a1 = Animal { c: one.body.c_adult, reserve: 0.2 * one.body.c_adult, ..animal(0, 1.0, 1.0) };
        let mut pore = pool_env(0.2);
        pore.slot = Some(4);
        for env in [pool_env(0.2), pore] {
            let o10 = body_step(ten, &a10, &meal(ten), &env, 1.0, 0.9, COR_S);
            let o1 = body_step(one, &a1, &meal(one), &env, 1.0, 0.9, COR_S);
            let close = |p: f64, q: f64| (p - 10.0 * q).abs() <= 1e-12 * p.abs().max(1e-30);
            for f in 0..N_FIELDS {
                assert!(
                    close(o10.d_pool[f], o1.d_pool[f]),
                    "pool field {f}: {} against {}",
                    o10.d_pool[f],
                    o1.d_pool[f]
                );
            }
            assert_eq!(o10.d_pore.len(), o1.d_pore.len());
            for ((s10, d10), (s1, d1)) in o10.d_pore.iter().zip(&o1.d_pore) {
                assert_eq!(s10, s1);
                for f in 0..N_FIELDS {
                    assert!(close(d10[f], d1[f]), "pore field {f}");
                }
            }
            assert!(close(o10.d_c, o1.d_c) && close(o10.d_reserve, o1.d_reserve));
            assert!(close(o10.o2_asked, o1.o2_asked));
        }
    }

    #[test]
    fn a_representative_takes_of_a_scarce_film_what_its_heads_would() {
        // ten heads booked one after another, each taking at most half of what is left, take at
        // most 1 - 0.5^10 of a film; a representative of ten may take as much
        let (w, cache, slot) = film_world(0.0);
        let mut hungry = crate::animal::species::tisbe_of(10);
        hungry.body.graze_rate *= 1.0e9;
        let (ex, ey) = w.grid.cell_of(slot);
        let (fx, fy) = (ex * crate::config::FINE, ey * crate::config::FINE - 1);
        let a = Animal { on_surface: true, ..animal(0, fx as f32 + 0.5, fy as f32 + 0.5) };
        let reach = reachable_c(&w, &cache, slot, &hungry.diet, true);
        let ate = intake(&w, &cache, &hungry, &a, 1.0, COR_S);
        assert!(!ate.films.is_empty());
        let cap = 1.0 - 0.5f64.powi(10);
        for (i, _, c) in &ate.films {
            let r = reach.iter().find(|(j, _)| j == i).unwrap().1;
            assert!(*c > 0.5 * r * (1.0 + 1e-9), "more than one head's half: {c} of {r}");
            assert!(*c <= cap * r * (1.0 + 1e-12), "no more than ten heads': {c} of {r}");
        }
    }

    #[test]
    fn body_step_with_the_species_body_is_body_step() {
        let def = &built_in_animals()[0];
        let a = Animal { c: def.body.c_adult, reserve: 0.2 * def.body.c_adult, ..animal(0, 1.0, 1.0) };
        let by_step = body_step(def, &a, &meal(def), &pool_env(0.2), 1.0, 0.5, COR_S);
        let by_with = body_step_with(def, &def.body, &a, &meal(def), &pool_env(0.2), 1.0, f64::INFINITY, 0.5, COR_S);
        assert_eq!(by_step, by_with);
    }

    #[test]
    fn the_chance_is_reported_and_a_draw_of_one_never_kills() {
        let def = &built_in_animals()[0];
        let starving = Animal { c: def.body.c_adult, reserve: 0.0, ..animal(0, 1.0, 1.0) };
        let out = body_step(def, &starving, &Intake::default(), &pool_env(0.2), 1.0, 1.0, COR_S);
        let want = 1.0 - (-(1.0 / def.body.starve_days) * COR_S / 86_400.0).exp();
        assert!((out.chance - want).abs() <= 1e-12, "{} against {want}", out.chance);
        assert!(!out.died);
    }

    #[test]
    fn graze_heads_of_n_is_n_times_one_below_the_cap() {
        let (w, cache, slot) = film_world(0.0);
        let def = &built_in_animals()[0];
        let total = |ate: &Intake| {
            ate.films.iter().map(|(_, _, c)| c).sum::<f64>() + ate.particles.iter().map(|(_, p)| p[0]).sum::<f64>()
        };
        let one = graze_heads(&w, &cache, def, slot, 1.0, COR_S, 1.0, 0.5);
        let fifty = graze_heads(&w, &cache, def, slot, 1.0, COR_S, 50.0, 0.5);
        assert!(total(&one) > 0.0);
        assert!((total(&fifty) - 50.0 * total(&one)).abs() <= 1e-12 * total(&fifty), "{} against {}", total(&fifty), total(&one));
    }

    #[test]
    fn graze_heads_never_takes_more_than_the_cap() {
        let (w, cache, slot) = film_world(0.0);
        let def = &built_in_animals()[0];
        let reach = reachable_c(&w, &cache, slot, &def.diet, true);
        let ate = graze_heads(&w, &cache, def, slot, 1.0, COR_S, 1.0e12, 0.5);
        assert!(!ate.films.is_empty());
        for (i, _, c) in &ate.films {
            let r = reach.iter().find(|(j, _)| j == i).unwrap().1;
            assert!(*c <= 0.5 * r * (1.0 + 1e-12), "{c} of {r}");
        }
    }

    #[test]
    fn trace_tan_and_no2_below_floor_cause_zero_stress_and_allow_healing() {
        let trochus = &built_in_animals()[1];
        let mut env = pool_env(0.2);
        env.conc[crate::fields::Field::Tan as usize] = 0.007; // 0.6% of tan_tol (1.2)
        env.conc[crate::fields::Field::No2 as usize] = 0.001; // 0.2% of no2_tol (0.56)
        assert_eq!(tan_stress(trochus, 0.007), 0.0);
        let a = Animal {
            c: trochus.body.c_adult,
            reserve: 0.2 * trochus.body.c_adult,
            harm: 0.2,
            ..animal(1, 1.0, 1.0)
        };
        let out = body_step(trochus, &a, &Intake::default(), &env, 1.0, 1.0, 86_400.0 * 0.1);
        assert!(out.d_harm < 0.0, "expected healing in clean reef water, got d_harm={}", out.d_harm);
    }

    #[test]
    fn partial_stress_still_allows_proportional_healing() {
        let tisbe = &built_in_animals()[0];
        let mut env = pool_env(0.2);
        // TAN above floor giving partial stress ~0.2
        env.conc[crate::fields::Field::Tan as usize] = 0.24 * tisbe.body.tan_tol;
        let a = Animal {
            c: tisbe.body.c_adult,
            reserve: 0.3 * tisbe.body.c_adult,
            harm: 0.9,
            ..animal(0, 1.0, 1.0)
        };
        let dt_d = 0.01;
        let out = body_step(tisbe, &a, &Intake::default(), &env, 1.0, 1.0, dt_d * 86_400.0);
        // At high harm (0.9) and low stress (~0.2): heal = 0.5 * 0.9 * 0.8 = 0.36 > gain = 1.0 * 0.2 = 0.2
        assert!(out.d_harm < 0.0, "expected net healing at high harm / low stress, got d_harm={}", out.d_harm);
    }

    #[test]
    fn juvenile_grazing_and_clearance_scale_with_body_mass_and_zero_mass_is_safe() {
        let (w, cache, slot) = film_world(0.0);
        let tisbe = &built_in_animals()[0];
        let (ex, ey) = w.grid.cell_of(slot);
        let (fx, fy) = (ex * crate::config::FINE, ey * crate::config::FINE - 1);
        let adult = Animal {
            c: tisbe.body.c_adult,
            on_surface: true,
            ..animal(0, fx as f32 + 0.5, fy as f32 + 0.5)
        };
        let juv = Animal {
            c: tisbe.body.c_egg,
            on_surface: true,
            ..animal(0, fx as f32 + 0.5, fy as f32 + 0.5)
        };
        let zero = Animal { c: 0.0, on_surface: true, ..adult.clone() };
        let sum = |ate: &Intake| {
            ate.films.iter().map(|(_, _, c)| c).sum::<f64>()
                + ate.particles.iter().map(|(_, p)| p[0]).sum::<f64>()
        };
        let ate_adult = sum(&intake(&w, &cache, tisbe, &adult, 1.0, COR_S));
        let ate_juv = sum(&intake(&w, &cache, tisbe, &juv, 1.0, COR_S));
        let ate_zero = sum(&intake(&w, &cache, tisbe, &zero, 1.0, COR_S));
        assert!(ate_adult > 0.0);
        assert!(ate_juv > 0.0 && ate_juv < 0.1 * ate_adult, "juv {ate_juv} should be much smaller than adult {ate_adult}");
        assert_eq!(ate_zero, 0.0);
    }

    #[test]
    fn growth_burns_respiration_and_conserves_elements() {
        let tisbe = &built_in_animals()[0];
        let a = Animal {
            stage: 0,
            c: 0.1 * tisbe.body.c_adult,
            reserve: 0.05 * tisbe.body.c_adult,
            ..animal(0, 1.0, 1.0)
        };
        let out = body_step(tisbe, &a, &Intake::default(), &pool_env(0.2), 1.0, 1.0, COR_S);
        assert!(out.d_c > 0.0, "juvenile should grow");
        // Reserve drops by basal respiration + grow * 1.25 -> net carbon lost > basal respiration alone
        let basal = tisbe.body.resp_25 * (a.c + a.reserve) * COR_S / 86_400.0;
        let burnt = -out.d_pool[crate::fields::Field::O2 as usize];
        assert!(burnt > basal + 0.2 * out.d_c, "growth should burn respiration: burnt={burnt} basal={basal} d_c={}", out.d_c);
        // Element balance check
        let mut el = crate::inventory::amounts_elements(&out.d_pool);
        el.o += out.d_h2o;
        el.add(crate::inventory::biomass_elements().scaled(out.d_c + out.d_reserve));
        for (name, v) in [("C", el.c), ("N", el.n), ("P", el.p), ("O", el.o)] {
            assert!(v.abs() < 1e-18, "{name} not conserved: {v}");
        }
        let _ = a;
    }

    #[test]
    fn signature_is_zero_mean_offset_not_doubled_scent() {
        let trochus = &built_in_animals()[1];
        let f = crate::animal::Forager::of(trochus, 1, 1);
        assert_eq!(f.a.signature, [0.0; crate::animal::SCENT_LEN]);
    }
}
