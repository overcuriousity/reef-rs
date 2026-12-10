//! What one strain does in one place during one step: what it takes up, what it gains in
//! energy, how much it grows or shrinks, and what it gives back.
//!
//! The network has already decided how strongly each ability runs. Everything here follows
//! from that by fixed rules: uptake rates from the local chemistry, energy from the reaction
//! table, maintenance first, growth with what is left, limited by nitrogen and phosphorus.
//! Every change is made by applying a reaction from the table or by moving biomass, so each
//! budget conserves carbon, nitrogen, phosphorus and oxygen.

use crate::config::DT_S;
use crate::fields::{Field, N_FIELDS};
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C, Elements, biomass_elements, field_elements};
use crate::light::N_BANDS;
use crate::net::{N_OUT, OUT_DORMANT};
use crate::params::Params;
use crate::reactions::{
    AMM_OX, DENIT, EXUDE, FIX_C, MINERALISE_N, MINERALISE_P, N_FROM_DOM, N_FROM_N2, N_FROM_NO2, N_FROM_NO3, N_FROM_TAN,
    NIT_OX, P_FROM_DOM, P_FROM_PO4, RESP, Reaction, TAKE_C,
};
use crate::strain::{Ability, Pigment, pigment_absorption};

/// The surroundings of a strain in one place.
#[derive(Clone, Debug)]
pub struct CellEnv {
    /// Concentrations in mol per m³ of water.
    pub conc: [f64; N_FIELDS],
    /// Water the biomass of this place is counted against for prey density and grazers'
    /// crowding: the open water, or a slot's `Volumes::crowd_m3`.
    pub water_m3: f64,
    /// Photon flux per band, µmol per m² per s.
    pub light: [f32; N_BANDS],
    pub temp_c: f64,
    /// Biomass of all strains here, mol C per m³ of `water_m3`.
    pub total_c_m3: f64,
    /// Biomass here that grazers can eat, mol C.
    pub prey_c: f64,
    /// Biomass here that a film keeps out of the grazers' reach, mol C. Zero in open water.
    pub sheltered_c: f64,
    /// How much holding on protects from grazers: 1 in a film, 0 in open water.
    pub grip: f64,
    /// Whether grazers here die faster the denser they are, the stand-in for the animals that
    /// would eat them: true only where no animal grazes yet (rock insides, deep sand; design
    /// section 11).
    pub stand_in: bool,
}

/// The outcome of one step for one strain in one place. Amounts in mol.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Budget {
    /// Change of each field of the water.
    pub d_field: [f64; N_FIELDS],
    /// Water molecules formed.
    pub d_h2o: f64,
    /// Net change of the strain's own biomass carbon.
    pub d_biomass_c: f64,
    /// Net change of the strain's living frustule silica (mol Si as SiO2).
    pub d_biomass_si: f64,
    /// Biomass built this step; drives mutation.
    pub new_c: f64,
    /// Biomass of other strains eaten.
    pub prey_eaten_c: f64,
    /// Own biomass lost to starvation and baseline mortality.
    pub lysed_c: f64,
}

const DAY_S: f64 = 86400.0;

fn monod(c: f64, k: f64) -> f64 {
    let c = c.max(0.0);
    if k <= 0.0 { 1.0 } else { c / (c + k) }
}

/// What the strain would take up and turn over at full `scale`, in mol per step.
#[derive(Clone, Debug)]
pub(crate) struct Rates {
    /// Organic carbon taken up with oxygen.
    u_o: f64,
    /// Organic carbon taken up with nitrate.
    u_n: f64,
    /// Ammonia oxidised.
    r_a: f64,
    /// Nitrite oxidised.
    r_n: f64,
    /// Carbon fixed by photosynthesis, before any use.
    photo: f64,
    /// Prey carbon eaten.
    u_g: f64,
    /// Most nitrogen that can be fixed from N2.
    nfix_cap: f64,
    /// Energy for staying alive, kJ. Does not shrink with `scale`.
    maintenance_kj: f64,
    /// How much of a silica shell the strain builds, 0 to 1.
    shell: f64,
}

impl Rates {
    /// Prey carbon the strain would eat at full scale.
    pub(crate) fn prey(&self) -> f64 {
        self.u_g
    }
}

/// `absorption` is the strain's pigment absorption per band (see `pigment_absorption`).
/// `dt_s` is the time the step covers in this place, in seconds.
pub(crate) fn rates(
    abilities: u8,
    absorption: &[f32; N_BANDS],
    expr: &[f32; N_OUT],
    biomass_c: f64,
    env: &CellEnv,
    dt_s: f64,
    p: &Params,
) -> Rates {
    let mb = &p.microbe;
    let dt = dt_s / DAY_S;
    let warmth = mb.q10.powf((env.temp_c - 25.0) / 10.0);
    let dormant = (expr[OUT_DORMANT] as f64).clamp(0.0, 1.0);
    let awake = 1.0 - (1.0 - mb.dormant_maint) * dormant;
    let room = (1.0 - env.total_c_m3 / mb.b_max).max(0.0);
    let base = awake * warmth * biomass_c * dt * room;
    let c = |f: Field| env.conc[f as usize];
    // expression of an ability, 0 if the strain does not carry it
    let on = |a: Ability| {
        if abilities & a.bit() != 0 { (expr[a as usize] as f64).clamp(0.0, 1.0) } else { 0.0 }
    };
    let k = |a: Ability| mb.kin(a as usize);

    let het = k(Ability::AerobicHet);
    let u_o = base * on(Ability::AerobicHet) * het.vmax * monod(c(Field::DomLC), het.k0) * monod(c(Field::O2), het.k1);
    let den = k(Ability::Denit);
    let oxygen_block = den.ki_o2 / (den.ki_o2 + c(Field::O2).max(0.0));
    let u_n = base
        * on(Ability::Denit)
        * den.vmax
        * monod(c(Field::DomLC), den.k0)
        * monod(c(Field::No3), den.k1)
        * oxygen_block;
    let amm = k(Ability::AmmOx);
    let r_a = base * on(Ability::AmmOx) * amm.vmax * monod(c(Field::Tan), amm.k0) * monod(c(Field::O2), amm.k1);
    let nit = k(Ability::NitOx);
    let r_n = base * on(Ability::NitOx) * nit.vmax * monod(c(Field::No2), nit.k0) * monod(c(Field::O2), nit.k1);

    let photo = if on(Ability::Photo) > 0.0 {
        let absorbed: f64 = (0..N_BANDS).map(|b| env.light[b] as f64 * absorption[b] as f64).sum();
        // mol C per C-mol per day that the absorbed photons could fix
        let light_limited = p.light.quantum_yield * absorbed * DAY_S * 1e-6;
        // Only the saturated rate follows the temperature: the initial slope, set by the
        // photochemistry, hardly does (Davison 1991, J. Phycol. 27:2; recalled, unverified).
        let p_max = k(Ability::Photo).vmax * warmth;
        let x = light_limited / p_max;
        // saturating, and damaged by excess light (Platt, Gallegos & Harrison 1980)
        let rate = p_max * (1.0 - (-x).exp()) * (-p.light.photoinhib_beta * x).exp();
        base / warmth * on(Ability::Photo) * rate * monod(c(Field::Dic), 1e-3)
    } else {
        0.0
    };

    let gr = k(Ability::Graze);
    let prey_density = if env.water_m3 > 0.0 { env.prey_c / env.water_m3 } else { 0.0 };
    let u_g = (base * on(Ability::Graze) * gr.vmax * monod(prey_density, gr.k0)).min(0.5 * env.prey_c.max(0.0));
    let nfix_cap = base * on(Ability::NFix) * k(Ability::NFix).vmax * monod(c(Field::N2), 1e-3);

    let running: f64 = Ability::ALL.iter().map(|a| on(*a)).sum();
    let carried = abilities.count_ones() as f64;
    // algae and cyanobacteria keep themselves for a fraction of what bacteria need
    let maint = if abilities & Ability::Photo.bit() != 0 { mb.maint_photo } else { mb.maint };
    let maintenance_kj =
        maint * 24.0 * warmth * biomass_c * dt * awake * (1.0 + mb.carry_frac * carried + mb.run_frac * running);
    Rates { u_o, u_n, r_a, r_n, photo, u_g, nfix_cap, maintenance_kj, shell: on(Ability::Shell) }
}

fn can_fix_carbon_chemically(abilities: u8) -> bool {
    abilities & (Ability::AmmOx.bit() | Ability::NitOx.bit()) != 0
}

/// Nitrogen and phosphorus per carbon in the labile dissolved matter here.
fn dom_ratios(env: &CellEnv) -> (f64, f64) {
    let c = env.conc[Field::DomLC as usize];
    if c > 0.0 {
        (env.conc[Field::DomLN as usize].max(0.0) / c, env.conc[Field::DomLP as usize].max(0.0) / c)
    } else {
        (0.0, 0.0)
    }
}

/// For each field, an amount the strain's consumption can never exceed at `scale = 1`.
/// At a smaller scale the consumption stays below `scale` times this.
pub fn demand_bound(
    abilities: u8,
    pigment: Pigment,
    expr: &[f32; N_OUT],
    biomass_c: f64,
    env: &CellEnv,
    p: &Params,
) -> [f64; N_FIELDS] {
    if biomass_c <= 0.0 {
        return [0.0; N_FIELDS];
    }
    let r = rates(abilities, &pigment_absorption(pigment, p), expr, biomass_c, env, DT_S, p);
    let b = bound_from(&r, abilities, env, p);
    std::array::from_fn(|f| b.energy[f] + b.nutrient[f])
}

/// Upper bounds on what a strain can take at full scale, in two parts.
pub(crate) struct Bounds {
    /// What its abilities turn over: food, oxygen, the nitrogen compounds it oxidises or
    /// breathes, carbon dioxide. Shrinks in proportion to the uptake scale.
    pub energy: [f64; N_FIELDS],
    /// What it may take from the water to build biomass, beyond what its food brings.
    /// Shrinks in proportion to the nutrient scale.
    pub nutrient: [f64; N_FIELDS],
}

/// The bounds of `demand_bound`, from rates that are already known.
pub(crate) fn bound_from(r: &Rates, abilities: u8, env: &CellEnv, p: &Params) -> Bounds {
    let mut energy = [0.0; N_FIELDS];
    let mut nutrient = [0.0; N_FIELDS];
    let mb = &p.microbe;
    let (rn, rp) = dom_ratios(env);
    let chem_energy = AMM_OX.energy_kj * r.r_a + NIT_OX.energy_kj * r.r_n + RESP.energy_kj * r.u_g;
    // a full shell makes building cheaper, so the same energy builds more
    let cost_auto = mb.cost_auto * (1.0 - mb.shell_saving * r.shell);
    let auto_growth = if can_fix_carbon_chemically(abilities) { chem_energy / cost_auto } else { 0.0 };
    let max_growth = r.u_o + r.u_n + r.photo + r.u_g + auto_growth;
    energy[Field::DomLC as usize] = r.u_o + r.u_n;
    energy[Field::DomLN as usize] = (r.u_o + r.u_n) * rn;
    energy[Field::DomLP as usize] = (r.u_o + r.u_n) * rp;
    energy[Field::O2 as usize] = r.u_o + 1.5 * r.r_a + 0.5 * r.r_n + r.u_g;
    energy[Field::No3 as usize] = 0.8 * r.u_n;
    energy[Field::Tan as usize] = r.r_a;
    energy[Field::No2 as usize] = r.r_n;
    energy[Field::Dic as usize] = r.photo + auto_growth;
    // Nitrogen and phosphorus that food and prey cannot cover, times how available each
    // source in the water is.
    let not_egested = r.u_g * (1.0 - mb.graze_egested);
    let n_ext = (max_growth * BIOMASS_N_PER_C - (r.u_o + r.u_n) * rn - not_egested * BIOMASS_N_PER_C).max(0.0);
    let p_ext = (max_growth * BIOMASS_P_PER_C - (r.u_o + r.u_n) * rp - not_egested * BIOMASS_P_PER_C).max(0.0);
    nutrient[Field::Tan as usize] = n_ext * monod(env.conc[Field::Tan as usize], mb.k_tan_assim);
    nutrient[Field::No2 as usize] = n_ext * monod(env.conc[Field::No2 as usize], mb.k_no2_assim);
    nutrient[Field::No3 as usize] = n_ext * monod(env.conc[Field::No3 as usize], mb.k_no3_assim);
    nutrient[Field::N2 as usize] = 0.5 * n_ext.min(r.nfix_cap);
    nutrient[Field::Po4 as usize] = p_ext * monod(env.conc[Field::Po4 as usize], mb.k_po4);
    nutrient[Field::Si as usize] = max_growth * mb.si_per_c * r.shell * monod(env.conc[Field::Si as usize], mb.k_si);
    Bounds { energy, nutrient }
}

/// Running totals while a budget is put together.
#[derive(Default)]
struct Acc {
    f: [f64; N_FIELDS],
    h2o: f64,
    bio_c: f64,
    bio_n: f64,
    bio_p: f64,
}

impl Acc {
    fn apply(&mut self, r: &Reaction, extent: f64) {
        for (field, coefficient) in r.fields {
            self.f[*field as usize] += coefficient * extent;
        }
        self.h2o += r.h2o * extent;
        self.bio_c += r.biomass_c * extent;
        self.bio_n += r.biomass_n * extent;
        self.bio_p += r.biomass_p * extent;
    }

    fn add(&mut self, f: Field, amount: f64) {
        self.f[f as usize] += amount;
    }
}

/// Growth that energy allows once maintenance is paid: (from organic carbon, from CO2).
/// `carbon` is the organic carbon left, `energy` the energy left that needs no carbon.
fn energy_limited_growth(
    carbon: f64,
    energy: f64,
    kj_per_carbon: f64,
    cost_org: f64,
    cost_auto: f64,
    can_auto: bool,
) -> (f64, f64) {
    let (g_org, energy_left) = if carbon <= 0.0 {
        (0.0, energy)
    } else if energy >= carbon * cost_org {
        (carbon, energy - carbon * cost_org)
    } else {
        // part of the carbon is burnt to pay for building in the rest
        ((carbon * kj_per_carbon + energy) / (kj_per_carbon + cost_org), 0.0)
    };
    let g_auto = if can_auto { energy_left / cost_auto } else { 0.0 };
    (g_org, g_auto)
}

/// One step for one strain in one place. `scale` (0 to 1) is the share of its uptake the
/// strain gets when several strains compete for the same resource.
pub fn budget(
    abilities: u8,
    pigment: Pigment,
    expr: &[f32; N_OUT],
    biomass_c: f64,
    env: &CellEnv,
    scale: f64,
    p: &Params,
) -> Budget {
    budget_with_si(abilities, pigment, expr, biomass_c, 0.0, env, scale, p)
}

/// `budget` with the strain's current frustule silica `current_si` (mol Si as SiO2) at this
/// place, so lysis releases proportional particulate `Opal`.
#[allow(clippy::too_many_arguments)]
pub fn budget_with_si(
    abilities: u8,
    pigment: Pigment,
    expr: &[f32; N_OUT],
    biomass_c: f64,
    current_si: f64,
    env: &CellEnv,
    scale: f64,
    p: &Params,
) -> Budget {
    if biomass_c <= 0.0 {
        return Budget::default();
    }
    let r = rates(abilities, &pigment_absorption(pigment, p), expr, biomass_c, env, DT_S, p);
    budget_from(&r, abilities, biomass_c, current_si, env, scale, &[scale; N_FIELDS], DT_S, p)
}

/// The budget of `budget`, from rates that are already known. `scale` is the share of its
/// uptake the strain gets. `nutrient_share` is, per field, the share it gets of what it
/// would take from the water to grow; a scarce nutrient slows growth without stopping the
/// strain from feeding, and a scarce source of nitrogen is made up from the others.
/// `dt_s` is the time the step covers, the same the rates were worked out for.
#[allow(clippy::too_many_arguments)]
pub(crate) fn budget_from(
    r: &Rates,
    abilities: u8,
    biomass_c: f64,
    current_si: f64,
    env: &CellEnv,
    scale: f64,
    nutrient_share: &[f64; N_FIELDS],
    dt_s: f64,
    p: &Params,
) -> Budget {
    let mb = &p.microbe;
    let s = scale.clamp(0.0, 1.0);
    let (u_o, u_n, r_a, r_n, photo, u_g) = (r.u_o * s, r.u_n * s, r.r_a * s, r.r_n * s, r.photo * s, r.u_g * s);
    let nfix_cap = r.nfix_cap * s;
    let mut acc = Acc::default();

    // Prey: a fixed share is egested, a fixed share burnt, the rest is carbon in hand.
    let prey_egested = mb.graze_egested * u_g;
    let prey_assimilated = mb.graze_assimilated * u_g;
    let prey_burnt = u_g - prey_egested - prey_assimilated;

    // Energy that involves no choice.
    acc.apply(&AMM_OX, r_a);
    acc.apply(&NIT_OX, r_n);
    let energy = AMM_OX.energy_kj * r_a + NIT_OX.energy_kj * r_n + RESP.energy_kj * prey_burnt;

    // Organic carbon in hand: taken up with oxygen, taken up with nitrate, fixed with light,
    // assimilated from prey. Each can be burnt for energy or built into biomass.
    let carbon = [u_o, u_n, photo, prey_assimilated];
    let kj = [RESP.energy_kj, DENIT.energy_kj, RESP.energy_kj, RESP.energy_kj];
    let carbon_total: f64 = carbon.iter().sum();
    let kj_per_carbon = if carbon_total > 0.0 {
        carbon.iter().zip(kj).map(|(c, e)| c * e).sum::<f64>() / carbon_total
    } else {
        RESP.energy_kj
    };

    // Maintenance comes first: from free energy, then by burning carbon, then by starving.
    // A cell that cannot cover its upkeep shuts down what it cannot pay for, as real cells
    // do: the uncovered share costs it only what dormancy costs.
    let need = r.maintenance_kj;
    let (deficit, burnt_for_upkeep, energy_left) = if energy + carbon_total * kj_per_carbon < need {
        ((need - energy - carbon_total * kj_per_carbon) * mb.dormant_maint, carbon_total, 0.0)
    } else if energy >= need {
        (0.0, 0.0, energy - need)
    } else {
        (0.0, (need - energy) / kj_per_carbon, 0.0)
    };
    let carbon_left = carbon_total - burnt_for_upkeep;
    let can_auto = can_fix_carbon_chemically(abilities);

    // Nitrogen and phosphorus in hand: what comes with the organic matter and the prey.
    let (rn, rp) = dom_ratios(env);
    let n_dom_cap = (u_o + u_n) * rn;
    let p_dom_cap = (u_o + u_n) * rp;
    let n_prey = (u_g - prey_egested) * BIOMASS_N_PER_C;
    let p_prey = (u_g - prey_egested) * BIOMASS_P_PER_C;

    // How the rest of the nitrogen would be sourced, and how limiting the nutrients are.
    let got = |f: Field| nutrient_share[f as usize].clamp(0.0, 1.0);
    let m_tan = monod(env.conc[Field::Tan as usize], mb.k_tan_assim);
    let m_no2 = monod(env.conc[Field::No2 as usize], mb.k_no2_assim);
    let m_no3 = monod(env.conc[Field::No3 as usize], mb.k_no3_assim);
    let m_po4 = monod(env.conc[Field::Po4 as usize], mb.k_po4);
    let (mut g_org, mut g_auto) = (0.0, 0.0);
    let (mut w_tan, mut w_no2, mut w_no3, mut w_n2, mut external) = (0.0, 0.0, 0.0, 0.0, 0.0);
    // Carbon fixed by light is built in at the cost of growth respiration alone, and so is the
    // nitrogen that comes with it (the light reactions supply ATP and reductant); other carbon
    // pays the full cost of building from organic matter.
    let photo_share = if carbon_total > 0.0 { photo / carbon_total } else { 0.0 };
    let cost_build = mb.cost_het * (1.0 - photo_share) + mb.cost_photo * photo_share;
    let mut cost_org = cost_build;
    let mut shell_per_c = 0.0;
    if deficit == 0.0 {
        // A shell is built only as far as there is silicate; the rest of that growth waits.
        let shelled = r.shell * monod(env.conc[Field::Si as usize], mb.k_si) * got(Field::Si);
        let l_si = 1.0 - r.shell + shelled;
        let saved = 1.0 - mb.shell_saving * shelled;
        // The most growth the energy allows, with the shell's saving and before any cost of
        // the nitrogen source. What food and prey bring is weighed against this growth, so
        // that the growth realised below never needs more nitrogen or phosphorus than allowed.
        let (g0_org, g0_auto) = energy_limited_growth(
            carbon_left,
            energy_left,
            kj_per_carbon,
            cost_build * saved,
            mb.cost_auto * saved,
            can_auto,
        );
        let g0 = g0_org + g0_auto;
        if g0 > 0.0 {
            let (n_need, p_need) = (g0 * BIOMASS_N_PER_C, g0 * BIOMASS_P_PER_C);
            let h_n = ((n_dom_cap + n_prey) / n_need).min(1.0);
            let h_p = ((p_dom_cap + p_prey) / p_need).min(1.0);
            let still_missing = n_need * (1.0 - h_n) * (1.0 - m_tan) * (1.0 - m_no2) * (1.0 - m_no3);
            let z = if abilities & Ability::NFix.bit() != 0 && still_missing > 0.0 {
                (nfix_cap / still_missing).min(1.0)
            } else {
                0.0
            };
            // Ammonia first, then nitrite, then nitrate, then N2; each as far as the strain
            // gets its share of it.
            w_tan = m_tan * got(Field::Tan);
            w_no2 = (1.0 - m_tan) * m_no2 * got(Field::No2);
            w_no3 = (1.0 - m_tan) * (1.0 - m_no2) * m_no3 * got(Field::No3);
            w_n2 = (1.0 - m_tan) * (1.0 - m_no2) * (1.0 - m_no3) * z * got(Field::N2);
            external = w_tan + w_no2 + w_no3 + w_n2;
            let l_n = h_n + (1.0 - h_n) * external;
            let l_p = h_p + (1.0 - h_p) * m_po4 * got(Field::Po4);
            // Nitrite, nitrate and N2 cost energy per nitrogen, which makes each carbon dearer.
            let extra = if l_n > 0.0 {
                BIOMASS_N_PER_C
                    * (1.0 - h_n)
                    * ((w_no2 * mb.cost_no2 + w_no3 * mb.cost_no3) * (1.0 - photo_share) + w_n2 * mb.cost_nfix)
                    / l_n
            } else {
                0.0
            };
            cost_org = cost_build * saved + extra;
            let (ge_org, ge_auto) = energy_limited_growth(
                carbon_left,
                energy_left,
                kj_per_carbon,
                cost_org,
                mb.cost_auto * saved + extra,
                can_auto,
            );
            shell_per_c = mb.si_per_c * shelled / l_si.max(1e-30);
            // The tiny margin keeps rounding from asking for more nutrient than there is.
            let limit = l_n.min(l_p).min(l_si) * (1.0 - 1e-12);
            g_org = ge_org * limit;
            g_auto = ge_auto * limit;
        }
    }

    // Split every carbon source into built-in, burnt and unused, all in the same proportions.
    let burnt_for_growth = if g_org > 0.0 { ((g_org * cost_org - energy_left) / kj_per_carbon).max(0.0) } else { 0.0 };
    let wanted = g_org + burnt_for_upkeep + burnt_for_growth;
    let used_share = if carbon_total > 0.0 { (wanted / carbon_total).min(1.0) } else { 0.0 };
    let built_share = if wanted > 0.0 { g_org / wanted } else { 0.0 };
    let split = |c: f64| {
        let used = c * used_share;
        let built = used * built_share;
        (built, used - built, c - used) // built in, burnt, unused
    };
    let (built_o, burnt_o, _) = split(u_o);
    let (built_n, burnt_n, _) = split(u_n);
    let (built_p, _, unused_p) = split(photo);
    let (built_g, burnt_g, unused_g) = split(prey_assimilated);

    acc.apply(&TAKE_C, built_o);
    acc.apply(&RESP, burnt_o);
    acc.apply(&TAKE_C, built_n);
    acc.apply(&DENIT, burnt_n);
    // Photosynthate that is burnt was, in net, never fixed. What cannot be used leaks out.
    acc.apply(&FIX_C, built_p);
    acc.apply(&EXUDE, unused_p);
    // Prey carbon: built in directly, or burnt with oxygen. What cannot be used is burnt too.
    acc.bio_c += built_g;
    let prey_respired = prey_burnt + burnt_g + unused_g;
    acc.add(Field::O2, -prey_respired);
    acc.add(Field::Dic, prey_respired);
    acc.h2o += prey_respired;
    acc.add(Field::PomC, prey_egested);
    acc.add(Field::PomN, prey_egested * BIOMASS_N_PER_C);
    acc.add(Field::PomP, prey_egested * BIOMASS_P_PER_C);
    acc.apply(&FIX_C, g_auto);

    // Nitrogen for the biomass built: prey first, then organic matter, then the water.
    let growth = acc.bio_c;
    let n_need = growth * BIOMASS_N_PER_C;
    let n_from_prey = n_prey.min(n_need);
    acc.bio_n += n_from_prey;
    acc.add(Field::Tan, n_prey - n_from_prey); // prey nitrogen it cannot use
    acc.add(Field::Alk, n_prey - n_from_prey);
    let n_from_dom = n_dom_cap.min(n_need - n_from_prey);
    acc.apply(&N_FROM_DOM, n_from_dom);
    let dom_carbon_used = (u_o + u_n) * used_share;
    acc.apply(&MINERALISE_N, (dom_carbon_used * rn - n_from_dom).max(0.0));
    let n_rest = n_need - n_from_prey - n_from_dom;
    if n_rest > 0.0 {
        if external > 0.0 {
            acc.apply(&N_FROM_TAN, n_rest * w_tan / external);
            acc.apply(&N_FROM_NO2, n_rest * w_no2 / external);
            acc.apply(&N_FROM_NO3, n_rest * w_no3 / external);
            acc.apply(&N_FROM_N2, n_rest * w_n2 / external);
        } else {
            acc.apply(&N_FROM_TAN, n_rest);
        }
    }

    // Silicate becomes living frustule silica stored in biomass (`d_biomass_si`),
    // released as particulate `Opal` only upon lysis, grazing, or culling.
    let si_taken = growth * shell_per_c;
    acc.add(Field::Si, -si_taken);

    // Phosphorus likewise.
    let p_need = growth * BIOMASS_P_PER_C;
    let p_from_prey = p_prey.min(p_need);
    acc.bio_p += p_from_prey;
    acc.add(Field::Po4, p_prey - p_from_prey);
    acc.add(Field::Alk, -(p_prey - p_from_prey));
    let p_from_dom = p_dom_cap.min(p_need - p_from_prey);
    acc.apply(&P_FROM_DOM, p_from_dom);
    acc.apply(&MINERALISE_P, (dom_carbon_used * rp - p_from_dom).max(0.0));
    acc.apply(&P_FROM_PO4, (p_need - p_from_prey - p_from_dom).max(0.0));

    // Starvation and baseline mortality return biomass to the water.
    // Grazers also die faster the denser they are where their own predators are not modelled
    // (`CellEnv::stand_in`).
    let crowding = if env.stand_in && abilities & Ability::Graze.bit() != 0 && env.water_m3 > 0.0 {
        mb.graze_crowding * biomass_c / env.water_m3
    } else {
        0.0
    };
    let lysed = (deficit / RESP.energy_kj + (mb.mortality + crowding) * dt_s / DAY_S * biomass_c).min(biomass_c);
    let si_lysed = if biomass_c > 0.0 && current_si > 0.0 {
        (current_si * (lysed / biomass_c)).min(current_si)
    } else {
        0.0
    };
    if si_lysed > 0.0 {
        acc.add(Field::Opal, si_lysed);
    }
    let o = &p.organic;
    for (share, c, n, ph) in [
        (o.lysis_pom, Field::PomC, Field::PomN, Field::PomP),
        (o.lysis_labile, Field::DomLC, Field::DomLN, Field::DomLP),
        (o.lysis_refractory, Field::DomRC, Field::DomRN, Field::DomRP),
    ] {
        acc.add(c, lysed * share);
        acc.add(n, lysed * share * BIOMASS_N_PER_C);
        acc.add(ph, lysed * share * BIOMASS_P_PER_C);
    }

    Budget {
        d_field: acc.f,
        d_h2o: acc.h2o,
        d_biomass_c: growth - lysed,
        d_biomass_si: si_taken - si_lysed,
        new_c: growth,
        prey_eaten_c: u_g,
        lysed_c: lysed,
    }
}

/// The net change of each element over a budget: water fields, water molecules, the strain's
/// own biomass (including living frustule silica) and the prey it ate. Zero for a correct budget.
pub fn budget_elements(b: &Budget) -> Elements {
    let mut e = Elements::default();
    for f in Field::ALL {
        e.add(field_elements(f).scaled(b.d_field[f as usize]));
    }
    e.o += b.d_h2o;
    e.add(biomass_elements().scaled(b.d_biomass_c - b.prey_eaten_c));
    e.add(field_elements(Field::Opal).scaled(b.d_biomass_si));
    e
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::BIOMASS_N_PER_C;
    use crate::net::OUT_ATTACH;
    use crate::rng::{hash64, unit};
    use crate::strain::Ability::{self, *};

    fn p() -> Params {
        Params::default_params()
    }

    fn bit(a: Ability) -> u8 {
        a.bit()
    }

    /// Carried abilities at `level`, awake, everything else off.
    fn expr_for(abilities: u8, level: f32) -> [f32; N_OUT] {
        let mut e = [0.0; N_OUT];
        for a in Ability::ALL {
            if abilities & a.bit() != 0 {
                e[a as usize] = level;
            }
        }
        e[OUT_ATTACH] = 0.5;
        e
    }

    /// One litre of water at 25 °C in the dark with the given concentrations (mol/m³).
    fn env_with(conc: &[(Field, f64)]) -> CellEnv {
        let mut c = [0.0; N_FIELDS];
        for (f, v) in conc {
            c[*f as usize] = *v;
        }
        CellEnv {
            conc: c,
            water_m3: 1e-3,
            light: [0.0; N_BANDS],
            temp_c: 25.0,
            total_c_m3: 0.0,
            prey_c: 0.0,
            sheltered_c: 0.0,
            grip: 0.0,
            stand_in: true,
        }
    }

    fn assert_balanced(b: &Budget, scale: f64) {
        let e = budget_elements(b);
        for (name, v) in [("C", e.c), ("N", e.n), ("P", e.p), ("O", e.o)] {
            assert!(v.abs() <= 1e-9 * scale, "{name} is off by {v}");
        }
    }

    #[test]
    fn ammonia_oxidiser_yield_is_small_and_books_balance() {
        let e = env_with(&[(Field::Tan, 0.05), (Field::O2, 0.2), (Field::Dic, 2.0), (Field::Po4, 0.01)]);
        let b = budget(bit(AmmOx), Pigment::None, &expr_for(bit(AmmOx), 1.0), 1e-6, &e, 1.0, &p());
        let n_ox = b.d_field[Field::No2 as usize];
        assert!(n_ox > 0.0);
        assert!(b.d_field[Field::Tan as usize] < -n_ox, "ammonia is oxidised and also built in");
        assert!((b.d_field[Field::Alk as usize] + 2.0 * n_ox).abs() < 0.1 * n_ox, "two equivalents per N");
        let y = b.new_c / n_ox;
        assert!((0.04..0.09).contains(&y), "yield {y} mol C per mol N");
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn nitrite_oxidiser_grows_slower_per_nitrogen() {
        let e = env_with(&[
            (Field::No2, 0.05),
            (Field::O2, 0.2),
            (Field::Dic, 2.0),
            (Field::Tan, 0.01),
            (Field::Po4, 0.01),
        ]);
        let b = budget(bit(NitOx), Pigment::None, &expr_for(bit(NitOx), 1.0), 1e-6, &e, 1.0, &p());
        let n_ox = b.d_field[Field::No3 as usize];
        assert!(n_ox > 0.0 && b.d_field[Field::No2 as usize] < 0.0);
        let y = b.new_c / n_ox;
        assert!((0.01..0.03).contains(&y), "yield {y} mol C per mol N");
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn consumer_yield_is_about_half() {
        let lean = env_with(&[
            (Field::DomLC, 0.1),
            (Field::DomLN, 0.1 * 16.0 / 106.0),
            (Field::DomLP, 0.1 / 106.0),
            (Field::O2, 0.2),
        ]);
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &lean, 1.0, &p());
        let y = b.new_c / -b.d_field[Field::DomLC as usize];
        assert!((0.42..0.55).contains(&y), "yield {y}");
        assert!(b.d_field[Field::O2 as usize] < 0.0 && b.d_field[Field::Dic as usize] > 0.0);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn nitrogen_rich_food_releases_ammonia() {
        let rich =
            env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.1 / 5.0), (Field::DomLP, 0.1 / 106.0), (Field::O2, 0.2)]);
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &rich, 1.0, &p());
        assert!(b.d_field[Field::Tan as usize] > 0.0);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn nitrogen_poor_food_makes_the_consumer_take_ammonia() {
        let poor = env_with(&[(Field::DomLC, 0.1), (Field::Tan, 0.05), (Field::Po4, 0.01), (Field::O2, 0.2)]);
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &poor, 1.0, &p());
        assert!(b.d_field[Field::Tan as usize] < 0.0 && b.new_c > 0.0);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn without_oxygen_the_oxygen_user_starves() {
        let e = env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.015), (Field::DomLP, 0.001)]);
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &e, 1.0, &p());
        assert!(b.d_field[Field::DomLC as usize] > 0.0, "it eats nothing and leaks its own matter");
        assert!(b.new_c == 0.0 && b.d_biomass_c < 0.0 && b.lysed_c > 0.0);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn nitrate_breathing_needs_oxygen_gone() {
        let anoxic = env_with(&[(Field::DomLC, 0.1), (Field::No3, 0.5), (Field::DomLN, 0.015), (Field::DomLP, 0.001)]);
        let a = budget(bit(Denit), Pigment::None, &expr_for(bit(Denit), 1.0), 1e-6, &anoxic, 1.0, &p());
        assert!(a.d_field[Field::N2 as usize] > 0.0 && a.new_c > 0.0);
        // nitrate lost = twice the N2 made, plus at most the nitrogen built into biomass
        assert!(
            (a.d_field[Field::N2 as usize] * 2.0 + a.d_field[Field::No3 as usize]).abs()
                <= 1.01 * (a.new_c * BIOMASS_N_PER_C) + 1e-18
        );
        assert!(a.d_field[Field::Alk as usize] > 0.0, "denitrification returns alkalinity");
        let mut oxic = anoxic;
        oxic.conc[Field::O2 as usize] = 0.05;
        let o = budget(bit(Denit), Pigment::None, &expr_for(bit(Denit), 1.0), 1e-6, &oxic, 1.0, &p());
        let uptake = |b: &Budget| -b.d_field[Field::DomLC as usize] + b.lysed_c * 0.1; // net of leaked matter
        assert!(uptake(&o) < 0.1 * uptake(&a), "oxygen must shut nitrate breathing down");
        assert_balanced(&a, 1e-6);
        assert_balanced(&o, 1e-6);
    }

    #[test]
    fn starving_strain_shrinks_and_running_idle_machinery_costs_more() {
        let empty = env_with(&[(Field::O2, 0.2)]);
        let on = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &empty, 1.0, &p());
        let off = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 0.0), 1e-6, &empty, 1.0, &p());
        assert!(on.d_biomass_c < off.d_biomass_c && off.d_biomass_c < 0.0);
        assert_balanced(&on, 1e-6);
    }

    #[test]
    fn carrying_an_unused_ability_costs_upkeep() {
        let empty = env_with(&[(Field::O2, 0.2)]);
        let one = budget(bit(AerobicHet), Pigment::None, &[0.0; N_OUT], 1e-6, &empty, 1.0, &p());
        let two = budget(bit(AerobicHet) | bit(Denit), Pigment::None, &[0.0; N_OUT], 1e-6, &empty, 1.0, &p());
        assert!(two.d_biomass_c < one.d_biomass_c);
    }

    #[test]
    fn algae_pay_their_own_upkeep_and_bacteria_theirs() {
        let dark = env_with(&[(Field::O2, 0.2)]);
        let upkeep = |abilities: u8, p: &Params| {
            let absorption = pigment_absorption(Pigment::Brown, p);
            rates(abilities, &absorption, &[0.0; N_OUT], 1e-6, &dark, DAY_S, p).maintenance_kj
        };
        let mut a = p();
        a.microbe.maint = 4.0;
        a.microbe.maint_photo = 1.0;
        let mut b = a.clone();
        b.microbe.maint_photo = 2.0;
        // an alga, and one that also eats, pay twice the upkeep at twice maint_photo
        for alga in [bit(Photo), bit(Photo) | bit(AerobicHet)] {
            assert!((upkeep(alga, &b) / upkeep(alga, &a) - 2.0).abs() < 1e-12);
        }
        // a bacterium is untouched by it
        assert_eq!(upkeep(bit(AerobicHet), &b), upkeep(bit(AerobicHet), &a));
        // one ability carried, none running, a day at 25 °C: maint × 24 × (1 + carry_frac)
        let want = 1.0 * 24.0 * 1e-6 * (1.0 + a.microbe.carry_frac);
        assert!((upkeep(bit(Photo), &a) - want).abs() < 1e-15, "{} against {want}", upkeep(bit(Photo), &a));
    }

    #[test]
    fn dormancy_saves_energy_and_stops_feeding() {
        let food = env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.015), (Field::DomLP, 0.001), (Field::O2, 0.2)]);
        let mut asleep = expr_for(bit(AerobicHet), 1.0);
        asleep[OUT_DORMANT] = 1.0;
        let a = budget(bit(AerobicHet), Pigment::None, &asleep, 1e-6, &food, 1.0, &p());
        let w = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &food, 1.0, &p());
        assert!(-a.d_field[Field::O2 as usize] < 0.2 * -w.d_field[Field::O2 as usize]);
        let empty = env_with(&[(Field::O2, 0.2)]);
        let a = budget(bit(AerobicHet), Pigment::None, &asleep, 1e-6, &empty, 1.0, &p());
        let w = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &empty, 1.0, &p());
        assert!(a.d_biomass_c > w.d_biomass_c, "a dormant strain starves more slowly");
    }

    #[test]
    fn light_user_makes_oxygen_in_light_only_and_leaks_carbon_when_short_of_nitrogen() {
        let mut e = env_with(&[(Field::Dic, 2.0), (Field::Tan, 0.01), (Field::Po4, 0.01)]);
        let dark = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
        assert!(dark.d_field[Field::O2 as usize] <= 0.0 && dark.new_c == 0.0);
        e.light = [20.0; N_BANDS];
        let lit = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
        assert!(lit.d_field[Field::O2 as usize] > 0.0 && lit.new_c > 0.0);
        assert!(lit.d_field[Field::Dic as usize] < 0.0);
        e.conc[Field::Tan as usize] = 0.0; // no nitrogen at all
        let starved = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
        assert!(starved.d_field[Field::DomLC as usize] > 0.0 && starved.new_c == 0.0);
        for b in [&dark, &lit, &starved] {
            assert_balanced(b, 1e-6);
        }
    }

    #[test]
    fn light_users_can_live_on_nitrate_and_fixers_on_nitrogen_gas() {
        let mut e = env_with(&[(Field::Dic, 2.0), (Field::No3, 0.2), (Field::Po4, 0.01)]);
        e.light = [20.0; N_BANDS];
        let b = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
        assert!(b.new_c > 0.0 && b.d_field[Field::No3 as usize] < 0.0);
        assert_balanced(&b, 1e-6);
        let mut e = env_with(&[(Field::Dic, 2.0), (Field::N2, 0.4), (Field::Po4, 0.01)]);
        e.light = [20.0; N_BANDS];
        let both = bit(Photo) | bit(NFix);
        let fixer = budget(both, Pigment::Red, &expr_for(both, 1.0), 1e-6, &e, 1.0, &p());
        let plain = budget(bit(Photo), Pigment::Red, &expr_for(bit(Photo), 1.0), 1e-6, &e, 1.0, &p());
        assert!(fixer.new_c > 0.0 && fixer.d_field[Field::N2 as usize] < 0.0);
        assert_eq!(plain.new_c, 0.0);
        assert_balanced(&fixer, 1e-6);
    }

    #[test]
    fn too_much_light_reduces_photosynthesis() {
        let mut e = env_with(&[(Field::Dic, 2.0), (Field::Tan, 0.05), (Field::Po4, 0.01)]);
        let fixed = |e: &CellEnv| {
            let b = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, e, 1.0, &p());
            -b.d_field[Field::Dic as usize]
        };
        e.light = [125.0; N_BANDS];
        let moderate = fixed(&e);
        e.light = [1250.0; N_BANDS];
        assert!(fixed(&e) < moderate);
    }

    #[test]
    fn grazer_eats_prey_and_returns_part_as_detritus() {
        let mut e = env_with(&[(Field::O2, 0.2)]);
        e.prey_c = 1e-2; // a dense film: 10 mol C per m³ of water
        let b = budget(bit(Graze), Pigment::None, &expr_for(bit(Graze), 1.0), 1e-6, &e, 1.0, &p());
        assert!(b.prey_eaten_c > 0.0 && b.prey_eaten_c <= 0.5 * e.prey_c);
        assert!(b.new_c > 0.0 && b.new_c < 0.3 * b.prey_eaten_c + 1e-30);
        assert!(b.d_field[Field::PomC as usize] >= 0.3 * b.prey_eaten_c);
        assert!(b.d_field[Field::O2 as usize] < 0.0);
        assert!(b.d_field[Field::Tan as usize] > 0.0, "prey nitrogen it cannot use is released");
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn crowding_stops_growth() {
        let mut e = env_with(&[(Field::DomLC, 0.1), (Field::DomLN, 0.015), (Field::DomLP, 0.001), (Field::O2, 0.2)]);
        e.total_c_m3 = 600.0; // above the densest film allowed
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &e, 1.0, &p());
        assert_eq!(b.new_c, 0.0);
    }

    fn random_case(i: u64) -> (u8, Pigment, [f32; N_OUT], f64, CellEnv, f64) {
        let r = |k: u64| unit(hash64(77, i, k, 0));
        // any set of the eight abilities, the silica shell included
        let abilities = 1 + (r(0) * 255.0) as u8;
        let pigment = [Pigment::None, Pigment::Brown, Pigment::Red, Pigment::Green][(r(1) * 4.0) as usize];
        let expr: [f32; N_OUT] = std::array::from_fn(|k| r(10 + k as u64) as f32);
        let biomass = 10f64.powf(-12.0 + 9.0 * r(2));
        let mut conc = [0.0; N_FIELDS];
        for f in 0..N_FIELDS {
            // a third of all values are exactly zero, to hit the empty-resource paths
            conc[f] = if r(30 + f as u64) < 0.33 { 0.0 } else { r(60 + f as u64) * 2.0 };
        }
        // silicate absent, scarce (around its half-saturation) or plentiful, a third each
        let si = r(90);
        conc[Field::Si as usize] = if si < 0.33 {
            0.0
        } else if si < 0.67 {
            r(91) * 4e-3
        } else {
            r(91) * 2.0
        };
        let light = if r(3) < 0.4 { [0.0; N_BANDS] } else { [(r(4) * 200.0) as f32; N_BANDS] };
        let env = CellEnv {
            conc,
            water_m3: 2e-6,
            light,
            temp_c: 15.0 + 17.0 * r(5),
            total_c_m3: r(6) * 600.0,
            prey_c: if r(7) < 0.3 { 0.0 } else { r(8) * 1e-3 },
            sheltered_c: 0.0,
            grip: 0.0,
            stand_in: true,
        };
        (abilities, pigment, expr, biomass, env, r(9))
    }

    #[test]
    fn every_budget_balances_and_respects_its_bound() {
        let p = p();
        for i in 0..20000 {
            let (abil, pig, expr, bio, env, scale) = random_case(i);
            let b = budget(abil, pig, &expr, bio, &env, scale, &p);
            let e = budget_elements(&b);
            for (name, v) in [("C", e.c), ("N", e.n), ("P", e.p), ("O", e.o)] {
                assert!(v.abs() <= 1e-9 * bio, "case {i}: {name} off by {v} (biomass {bio})");
            }
            let bound = demand_bound(abil, pig, &expr, bio, &env, &p);
            for f in Field::ALL {
                if f == Field::Alk {
                    continue; // alkalinity is not a resource that runs out
                }
                let taken = -b.d_field[f as usize];
                assert!(
                    taken <= scale * bound[f as usize] * (1.0 + 1e-9) + 1e-300,
                    "case {i}: took {taken} of {f:?}, bound {}",
                    scale * bound[f as usize]
                );
            }
            // nitrogen, phosphorus and silicon that are not in the water cannot be taken
            for f in [Field::Tan, Field::No2, Field::No3, Field::N2, Field::Po4, Field::DomLN, Field::DomLP, Field::Si]
            {
                if env.conc[f as usize] == 0.0 {
                    let taken = -b.d_field[f as usize];
                    assert!(taken <= 0.0, "case {i}: took {taken} of {f:?}, of which there is none");
                }
            }
            assert!(b.prey_eaten_c <= 0.5 * env.prey_c * scale + 1e-300, "case {i}: prey");
            assert!(b.d_biomass_c >= -bio * (1.0 + 1e-12), "case {i}: lost more than it had");
            assert!(b.new_c >= 0.0 && b.lysed_c >= 0.0);
            assert!(b.d_field.iter().all(|v| v.is_finite()), "case {i}");
        }
    }

    #[test]
    fn nutrients_a_strain_does_not_need_are_not_in_its_bound() {
        // food richer in nitrogen and phosphorus than biomass: the consumer needs nothing else
        let e = env_with(&[
            (Field::DomLC, 0.1),
            (Field::DomLN, 0.1 / 5.0),
            (Field::DomLP, 0.1 / 50.0),
            (Field::O2, 0.2),
            (Field::Tan, 0.05),
            (Field::No3, 0.05),
            (Field::Po4, 0.05),
        ]);
        let b = demand_bound(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &e, &p());
        assert_eq!(b[Field::Tan as usize], 0.0);
        assert_eq!(b[Field::No3 as usize], 0.0);
        assert_eq!(b[Field::Po4 as usize], 0.0);
        assert!(b[Field::DomLC as usize] > 0.0 && b[Field::O2 as usize] > 0.0);
    }

    #[test]
    fn an_absent_nutrient_source_is_not_in_the_bound() {
        // carbon only: nitrogen must come from the water, but there is no nitrate to take
        let e = env_with(&[(Field::DomLC, 0.1), (Field::O2, 0.2), (Field::Tan, 0.05), (Field::Po4, 0.01)]);
        let b = demand_bound(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 1e-6, &e, &p());
        assert!(b[Field::Tan as usize] > 0.0);
        assert_eq!(b[Field::No3 as usize], 0.0);
    }

    #[test]
    fn a_scarce_nutrient_slows_growth_but_not_feeding() {
        let e = env_with(&[(Field::DomLC, 0.1), (Field::O2, 0.2), (Field::Tan, 0.05), (Field::Po4, 0.01)]);
        let x = expr_for(bit(AerobicHet), 1.0);
        let r = rates(bit(AerobicHet), &[0.0; N_BANDS], &x, 1e-6, &e, DT_S, &p());
        let full = budget_from(&r, bit(AerobicHet), 1e-6, 0.0, &e, 1.0, &[1.0; N_FIELDS], DT_S, &p());
        let short = budget_from(&r, bit(AerobicHet), 1e-6, 0.0, &e, 1.0, &[0.25; N_FIELDS], DT_S, &p());
        assert!((short.new_c / full.new_c - 0.25).abs() < 1e-9, "growth follows the nutrient share");
        assert!((short.d_field[Field::Tan as usize] / full.d_field[Field::Tan as usize] - 0.25).abs() < 1e-9);
        assert!(short.d_field[Field::O2 as usize] < 0.0, "it still breathes to stay alive");
        assert_balanced(&short, 1e-6);
    }

    #[test]
    fn nitrite_oxidiser_builds_from_nitrite_when_there_is_no_ammonia() {
        let e = env_with(&[(Field::No2, 0.05), (Field::O2, 0.2), (Field::Dic, 2.0), (Field::Po4, 0.01)]);
        let b = budget(bit(NitOx), Pigment::None, &expr_for(bit(NitOx), 1.0), 1e-6, &e, 1.0, &p());
        assert!(b.new_c > 0.0, "it grows");
        assert_eq!(b.d_field[Field::Tan as usize], 0.0);
        // more nitrite goes than comes out as nitrate: the difference is in the biomass
        let built_in = -b.d_field[Field::No2 as usize] - b.d_field[Field::No3 as usize];
        assert!((built_in / (b.new_c * BIOMASS_N_PER_C) - 1.0).abs() < 1e-6);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn a_scarce_nitrogen_source_is_made_up_from_another() {
        let e = env_with(&[
            (Field::DomLC, 0.1),
            (Field::O2, 0.2),
            (Field::Tan, 0.0005),
            (Field::No3, 0.05),
            (Field::Po4, 0.01),
        ]);
        let x = expr_for(bit(AerobicHet), 1.0);
        let r = rates(bit(AerobicHet), &[0.0; N_BANDS], &x, 1e-6, &e, DT_S, &p());
        let full = budget_from(&r, bit(AerobicHet), 1e-6, 0.0, &e, 1.0, &[1.0; N_FIELDS], DT_S, &p());
        let mut share = [1.0; N_FIELDS];
        share[Field::Tan as usize] = 0.01;
        let short = budget_from(&r, bit(AerobicHet), 1e-6, 0.0, &e, 1.0, &share, DT_S, &p());
        assert!(short.new_c > 0.45 * full.new_c, "nitrate carries most of the growth");
        assert!(short.new_c < full.new_c);
        // it takes no more ammonia than its share
        assert!(short.d_field[Field::Tan as usize] >= 0.011 * full.d_field[Field::Tan as usize]);
        assert_balanced(&short, 1e-6);
    }

    #[test]
    fn crowded_grazers_die_faster() {
        let mut e = env_with(&[(Field::O2, 0.2)]);
        e.water_m3 = 1e-6;
        let x = expr_for(bit(Graze), 1.0);
        // the same water, a thousand times the grazers: 0.001 and 1 mol C per m3
        let sparse = budget(bit(Graze), Pigment::None, &x, 1e-9, &e, 1.0, &p());
        let dense = budget(bit(Graze), Pigment::None, &x, 1e-6, &e, 1.0, &p());
        assert!(dense.lysed_c / 1e-6 > 1.2 * sparse.lysed_c / 1e-9);
        // other strains do not
        let y = expr_for(bit(AerobicHet), 1.0);
        let few = budget(bit(AerobicHet), Pigment::None, &y, 1e-9, &e, 1.0, &p());
        let many = budget(bit(AerobicHet), Pigment::None, &y, 1e-6, &e, 1.0, &p());
        assert!((many.lysed_c / 1e-6 / (few.lysed_c / 1e-9) - 1.0).abs() < 1e-9);
        assert_balanced(&dense, 1e-6);
        // where animals graze, the stand-in is lifted: crowding kills no faster
        e.stand_in = false;
        let sparse = budget(bit(Graze), Pigment::None, &x, 1e-9, &e, 1.0, &p());
        let dense = budget(bit(Graze), Pigment::None, &x, 1e-6, &e, 1.0, &p());
        assert!((dense.lysed_c / 1e-6 / (sparse.lysed_c / 1e-9) - 1.0).abs() < 1e-9);
    }

    fn lit(conc: &[(Field, f64)]) -> CellEnv {
        let mut e = env_with(conc);
        e.light = [20.0; N_BANDS];
        e
    }

    #[test]
    fn a_shell_needs_silicate_and_makes_growth_cheaper() {
        let both = bit(Photo) | bit(Shell);
        let x = expr_for(both, 1.0);
        let base = [(Field::Dic, 2.0), (Field::Tan, 0.05), (Field::Po4, 0.01), (Field::O2, 0.2)];
        let with_si = lit(&[&base[..], &[(Field::Si, 0.05)]].concat());
        let without = lit(&base);
        let rich = budget(both, Pigment::Brown, &x, 1e-6, &with_si, 1.0, &p());
        let poor = budget(both, Pigment::Brown, &x, 1e-6, &without, 1.0, &p());
        let plain = budget(bit(Photo), Pigment::Brown, &expr_for(bit(Photo), 1.0), 1e-6, &with_si, 1.0, &p());
        assert!(rich.new_c > 0.0);
        assert!(poor.new_c < 1e-6 * rich.new_c, "no silicate, no growth with a full shell: {}", poor.new_c);
        // The shell saves a share of the cost of building; carbon fixed by light is cheap to
        // build in (`cost_photo`), so the gain is small, about 1 %, but it is there.
        assert!(rich.new_c > 1.005 * plain.new_c, "the shell pays: {} against {}", rich.new_c, plain.new_c);
        // silicate turns into living frustule silica in biomass at the set ratio
        let si = -rich.d_field[Field::Si as usize];
        assert!((rich.d_biomass_si - si).abs() < 1e-18);
        assert_eq!(rich.d_field[Field::Opal as usize], 0.0);
        let per_c = si / rich.new_c;
        assert!(per_c > 0.12 && per_c <= 0.13 + 1e-9, "{per_c} mol Si per mol C");
        assert_eq!(plain.d_field[Field::Si as usize], 0.0);
        assert_balanced(&rich, 1e-6);
    }

    /// Organic food that covers the nitrogen and phosphorus of the growth the strain would make
    /// without its shell, but not of the larger growth the shell allows. With no ammonia and no
    /// phosphate in the water, the rest of that growth must wait; nothing is taken from the
    /// empty fields.
    #[test]
    fn a_shelled_consumer_takes_no_nitrogen_or_phosphorus_that_is_not_there() {
        let both = bit(AerobicHet) | bit(Shell);
        // food nitrogen and phosphorus per carbon: 0.55 of what biomass needs, between the
        // yield without a shell (about 0.50 here) and with one (about 0.58)
        let e = env_with(&[
            (Field::DomLC, 0.1),
            (Field::DomLN, 0.1 * 0.55 * BIOMASS_N_PER_C),
            (Field::DomLP, 0.1 * 0.55 * BIOMASS_P_PER_C),
            (Field::O2, 0.2),
            (Field::Si, 0.05),
        ]);
        let b = budget(both, Pigment::None, &expr_for(both, 1.0), 1e-6, &e, 1.0, &p());
        assert!(b.new_c > 0.0);
        assert!(-b.d_field[Field::Tan as usize] <= 0.0, "took ammonia: {}", -b.d_field[Field::Tan as usize]);
        assert!(-b.d_field[Field::Po4 as usize] <= 0.0, "took phosphate: {}", -b.d_field[Field::Po4 as usize]);
        assert!(b.d_biomass_si > 0.0, "it builds its shell into biomass");
        assert_balanced(&b, 1e-6);
    }

    /// A shelled nitrogen fixer short of everything but N2 never fixes more than its capacity.
    #[test]
    fn a_shelled_fixer_fixes_no_more_than_its_capacity() {
        let all = bit(Photo) | bit(NFix) | bit(Shell);
        let x = expr_for(all, 1.0);
        // little N2, so that fixation, not light, limits growth
        let e = lit(&[(Field::Dic, 2.0), (Field::N2, 1e-5), (Field::Po4, 0.01), (Field::O2, 0.2), (Field::Si, 0.05)]);
        let r = rates(all, &pigment_absorption(Pigment::Red, &p()), &x, 1e-6, &e, DT_S, &p());
        let b = budget_from(&r, all, 1e-6, 0.0, &e, 1.0, &[1.0; N_FIELDS], DT_S, &p());
        let fixed = -2.0 * b.d_field[Field::N2 as usize];
        assert!(fixed > 0.0 && b.new_c > 0.0);
        assert!(fixed <= r.nfix_cap, "fixed {fixed} mol N, capacity {}", r.nfix_cap);
        assert_balanced(&b, 1e-6);
    }

    #[test]
    fn no_biomass_no_budget() {
        let e = env_with(&[(Field::DomLC, 0.1), (Field::O2, 0.2)]);
        let b = budget(bit(AerobicHet), Pigment::None, &expr_for(bit(AerobicHet), 1.0), 0.0, &e, 1.0, &p());
        assert!(b.d_field.iter().all(|v| *v == 0.0) && b.d_biomass_c == 0.0);
    }

    #[test]
    fn diatom_growth_stores_si_in_biomass_and_does_not_emit_opal_immediately() {
        let both = bit(Photo) | bit(Shell);
        let x = expr_for(both, 1.0);
        let with_si = lit(&[
            (Field::Dic, 2.0),
            (Field::Tan, 0.05),
            (Field::Po4, 0.01),
            (Field::O2, 0.2),
            (Field::Si, 0.05),
        ]);
        let b = budget(both, Pigment::Brown, &x, 1e-6, &with_si, 1.0, &p());
        assert!(b.new_c > 0.0);
        assert!(b.d_field[Field::Si as usize] < 0.0, "took silicate");
        assert_eq!(b.d_field[Field::Opal as usize], 0.0, "growth stores Si in biomass, not dead Opal");
        assert!((b.d_biomass_si + b.d_field[Field::Si as usize]).abs() < 1e-18);
        assert_balanced(&b, 1e-6);

        // Starving in the dark with existing frustule Si releases proportional Opal on lysis.
        let dark = env_with(&[(Field::O2, 0.2)]);
        let current_si = 0.13 * 1e-6;
        let lysed = budget_with_si(both, Pigment::Brown, &x, 1e-6, current_si, &dark, 1.0, &p());
        assert!(lysed.lysed_c > 0.0);
        assert!(lysed.d_field[Field::Opal as usize] > 0.0, "lysis releases frustule Opal");
        assert!((lysed.d_field[Field::Opal as usize] + lysed.d_biomass_si).abs() < 1e-18);
        assert_balanced(&lysed, 1e-6);
    }
}
