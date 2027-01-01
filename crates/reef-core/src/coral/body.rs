//! What a coral's body does in one coral step, as a budget with closed books.
//!
//! A patch is a coral cell that touches open water; it carries the host's tissue and its
//! symbionts. The colony shares one reserve of carbohydrate. `budget` works out, for one
//! colony, everything that moves between the open water, the tissue and the reserve; every
//! mol of it goes through a reaction of `reactions.rs` or through one of four plain transfers
//! (tissue or drifting cells to particles; a particle's nitrogen or phosphorus into tissue),
//! so the elements add up to zero.
//!
//! No colony takes more than its share of the open water: `demand` gives the most a colony
//! could take of each field, the caller turns the demands of all colonies into one share per
//! field, and `budget` never takes more than that share of its own demand.

pub use crate::coral::brain::NAIVE;
use crate::coral::brain::{COUT_ATTACK, COUT_EXPEL, COUT_FEED, COUT_MUCUS, COUT_PULSE};
use crate::coral::species::{Body, SpeciesDef};
use crate::coral::{Colony, screen, skeleton, soft};
use crate::fields::{Field, N_FIELDS};
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::light::{LightField, N_BANDS};
use crate::net::N_OUT;
use crate::params::Params;
use crate::reactions::{
    ABSORB_C, BUILD_TISSUE, BURN_RESERVE, CALCIFY, DIGEST_C, DIGEST_N, DIGEST_P, FIX_C, MINERALISE_N, MINERALISE_P,
    MUCUS, N_FROM_NO3, N_FROM_TAN, P_FROM_PO4, Reaction, STORE_C,
};
use crate::strain::{Pigment, pigment_absorption_peaking};
use crate::transport::boundary_layer_m;

/// The corals' body runs on every `COR_EVERY`th step, in one step of a minute.
pub const COR_EVERY: u64 = 6;

/// What one cell of a colony meets. `conc`, `drift_c`, `temp_c` and `omega` are the open
/// water's; `area_m2` is the cell's tissue area, 0 for a cell that touches no water.
#[derive(Clone, Debug)]
pub struct PatchEnv {
    /// Light on the cell's face, µmol photons per m² per s per band.
    pub light: [f32; N_BANDS],
    pub flow_m_s: f64,
    /// Concentrations of the open water, mol per m³.
    pub conc: [f64; N_FIELDS],
    /// Microbes drifting in the open water, mol C per m³.
    pub drift_c: f64,
    pub temp_c: f64,
    /// Aragonite saturation of the open water.
    pub omega: f64,
    pub area_m2: f64,
    /// The part of `area_m2` that is a soft coral's polyps on this cell (its crown), m².
    pub crown_m2: f64,
    /// Whether a patch of another colony stands within this patch's reach (`Corals::contacts`).
    pub in_reach: bool,
    /// Carbon of the animals this patch caught in this step, mol C (`catch_hazard`); set by
    /// the coral step, 0 elsewhere.
    pub prey_c: f64,
}

/// The most a colony could take in one coral step: of each field of the open water (mol),
/// and of the drifting microbes (mol C).
#[derive(Clone, Debug, PartialEq)]
pub struct Demand {
    pub fields: [f64; N_FIELDS],
    pub drift_c: f64,
}

/// The share of its demand every colony may take, per field and of the drifting microbes.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub fields: [f64; N_FIELDS],
    pub drift: f64,
}

impl Share {
    /// Every colony may take all it asks for.
    pub fn all() -> Share {
        Share { fields: [1.0; N_FIELDS], drift: 1.0 }
    }

    /// The shares that keep all colonies together within `uptake_share` of what the open
    /// water holds: `pool` in mol per field, `drift_c` in mol C, `total` the summed demands.
    pub fn of(total: &Demand, pool: &[f64; N_FIELDS], drift_c: f64, uptake_share: f64) -> Share {
        let part = |have: f64, want: f64| {
            if want > 0.0 { (uptake_share * have.max(0.0) / want).min(1.0) } else { 1.0 }
        };
        Share { fields: std::array::from_fn(|f| part(pool[f], total.fields[f])), drift: part(drift_c, total.drift_c) }
    }
}

/// What one coral step does to a cell.
#[derive(Clone, Debug, PartialEq)]
pub struct CellOut {
    pub d_host: f64,
    pub d_sym: f64,
    /// The cell's stress after the step.
    pub stress: f32,
    /// How hard the cell's polyps pulse after the step (a soft coral's crown), 0 to 1.
    pub pulse: f32,
    /// The symbionts' pigment after the step (rule 4b).
    pub pigment: f32,
}

/// What one coral step does to a colony and, through it, to the open water.
#[derive(Clone, Debug, PartialEq)]
pub struct ColonyOut {
    /// Change of each field of the open water, mol.
    pub d_pool: [f64; N_FIELDS],
    /// Water molecules formed.
    pub d_h2o: f64,
    /// Drifting microbes eaten, mol C; taken from every strain's drifting cells alike.
    pub eaten_c: f64,
    /// Carbon of particles taken in, mol: for the day's totals.
    pub eaten_pom_c: f64,
    /// Dissolved organic carbon taken up through the tissue, mol: for the day's totals.
    pub absorbed_c: f64,
    /// Carbon of the animals caught, mol: for the day's totals.
    pub prey_c: f64,
    pub cells: Vec<CellOut>,
    pub d_reserve: f64,
    pub d_skeleton: f64,
    /// Carbon fixed by the symbionts and carbon burnt, mol: for the log and the tests.
    pub fixed_c: f64,
    pub burnt_c: f64,
    /// Why the colony died in this step, if it did. Its tissue and reserve are then already
    /// returned to the water in the numbers above.
    pub died: Option<&'static str>,
}

/// What a patch can do in this step, before any share is applied.
struct Patch {
    /// Photons the symbionts absorb, mol.
    absorbed: f64,
    /// The most carbon the symbionts can fix, mol.
    fix_max: f64,
    /// The most carbon they could fix if none of them were stressed, mol: the measure of
    /// harmful excess light (rule 4).
    fix_free: f64,
    /// Room for symbionts to grow into and for host tissue to be rebuilt, mol C.
    sym_room: f64,
    host_room: f64,
    /// The most skeleton the patch would lay down, mol CaCO3.
    calc_max: f64,
    /// The host tissue that fills the cell, mol C; 0 where the coral has none (inside a
    /// stony coral).
    full: f64,
    /// How hard the cell's polyps pulse, 0 to 1; 0 for a cell without a crown.
    pulse: f32,
}

/// Everything `demand` and `budget` both need.
struct Prepared {
    patches: Vec<Patch>,
    host_c: f64,
    sym_c: f64,
    /// Carbon the colony must burn: upkeep of host and symbionts, extension, feeding; mol.
    upkeep: f64,
    mean_mucus: f64,
    bound: Demand,
    /// Carbon of the animals the patches caught, mol C.
    prey: f64,
}

const DAY_S: f64 = 86400.0;
/// Energy from burning one mol of reserve carbon, kJ.
pub(super) const BURN_KJ: f64 = BURN_RESERVE.energy_kj;

fn level(expr: &[f32; N_OUT], out: usize) -> f64 {
    (expr[out] as f64).clamp(0.0, 1.0)
}

fn prepare(
    colony: &Colony,
    sp: &SpeciesDef,
    envs: &[PatchEnv],
    expr: &[[f32; N_OUT]],
    dt_s: f64,
    p: &Params,
) -> Prepared {
    let b = &sp.body;
    let dt_day = dt_s / DAY_S;
    let sym_abs = pigment_absorption_peaking(Pigment::Brown, p.light.symbiont_peak);
    let pigments = &sp.forms[colony.form as usize].pigments;
    let mut patches = Vec::with_capacity(colony.cells.len());
    let (mut host_c, mut sym_c, mut upkeep, mut mucus, mut area) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut bound = Demand { fields: [0.0; N_FIELDS], drift_c: 0.0 };
    let mut reach_sum = [0.0f64; 3];
    let (mut sym_room, mut host_room, mut calc) = (0.0, 0.0, 0.0);
    // the most carbon that could come in, and the most nitrogen and phosphorus the food could bring
    let (mut income, mut food_n, mut food_p) = (0.0, 0.0, 0.0);
    // Animals caught (`catch_hazard`): they become particles before they are digested, as
    // caught drifting cells do.
    let prey: f64 = envs.iter().map(|e| e.prey_c.max(0.0)).sum();
    income += b.assim * prey;
    food_n += b.assim * prey * BIOMASS_N_PER_C;
    food_p += b.assim * prey * BIOMASS_P_PER_C;
    for ((cell, env), expr) in colony.cells.iter().zip(envs).zip(expr) {
        let a = env.area_m2;
        // The host tissue that fills the cell: a stony coral's lies on its surface, a soft
        // coral's stalk is tissue throughout, and may thicken beyond that so far that the
        // colony can grow (`soft::reshape`).
        let (full, room_h) = match &sp.soft {
            Some(so) => {
                let full = soft::cell_c(colony.depth_m, so);
                (full, ((1.0 + 2.0 * so.grow_margin) * full - cell.host_c).max(0.0))
            }
            None => (b.host_c_m2 * a, (b.host_c_m2 * a - cell.host_c).max(0.0)),
        };
        let warmth = p.microbe.q10.powf((env.temp_c - 25.0) / 10.0);
        let keep = (b.maint_host * cell.host_c + b.maint_sym * cell.sym_c) * warmth * dt_day;
        if a <= 0.0 {
            // inside a stony coral there is no tissue; a soft coral's inner cell keeps its
            // tissue alive and takes nothing in
            if full > 0.0 {
                upkeep += keep;
                host_c += cell.host_c;
                sym_c += cell.sym_c;
                host_room += room_h;
            }
            let host_room = if full > 0.0 { room_h } else { 0.0 };
            patches.push(Patch {
                absorbed: 0.0,
                fix_max: 0.0,
                fix_free: 0.0,
                sym_room: 0.0,
                host_room,
                calc_max: 0.0,
                full,
                pulse: 0.0,
            });
            continue;
        }
        // 1. How far the polyps are out (`Corals::sense` moves them, every step).
        let e = b.ext_floor + (1.0 - b.ext_floor) * (cell.ext as f64).clamp(0.0, 1.0);
        // 13. A soft coral's polyps pulse as its network asks, scaled by polyp extension `e`.
        let (pulse, stir, pulse_cost) = match &sp.soft {
            Some(so) if env.crown_m2 > 0.0 => {
                let pulse = level(expr, COUT_PULSE);
                (pulse, 1.0 + so.pulse_gain * pulse * e, so.pulse_cost * pulse * e * env.crown_m2 * dt_s)
            }
            _ => (0.0, 1.0, 0.0),
        };
        // 2. Light: through the host's pigments to the symbionts. Light intercepted by a cell
        // cannot exceed the physical horizontal column area (`FINE_M * depth_m`).
        let (passed, _) = screen(&env.light, pigments, (cell.host_c / a).min(b.host_c_m2));
        let col_area = crate::config::FINE_M * colony.depth_m;
        let face = if col_area > 0.0 { (a / b.area_factor).min(2.0 * col_area) } else { a / b.area_factor };
        // Over a skeleton the light passes the symbionts `light_gain` times. The symbionts
        // carry the share `pigment` of their full pigment (rule 4b).
        let passes = sp.stony.as_ref().map_or(1.0, |st| st.light_gain) * cell.pigment as f64;
        let photons: f64 = (0..N_BANDS)
            .map(|band| passed[band] as f64 * (1.0 - (-(sym_abs[band] as f64) * passes * cell.sym_c / a).exp()))
            .sum();
        let absorbed = photons * e * face * dt_s * 1e-6;
        // 3. Fixation: the least of the light, the symbionts' capacity (less the stressed
        // share) and the oxygen that can leave the tissue.
        let reach = p.physics.d_solute / (boundary_layer_m(env.flow_m_s, p) / stir) * a * dt_s;
        let by_light = p.light.quantum_yield * absorbed;
        let by_capacity_free = b.pmax * warmth * cell.sym_c * dt_day;
        let by_capacity = by_capacity_free * (1.0 - cell.stress as f64).clamp(0.0, 1.0);
        let by_oxygen = reach * b.o2_excess_max;
        let fix_max = by_light.min(by_capacity).min(by_oxygen).max(0.0);
        let fix_free = by_light.min(by_capacity_free).min(by_oxygen).max(0.0);
        // 5. What nitrogen and phosphorus can reach the tissue: limited by their transport
        // through the boundary layer (proportional to the concentration), as far as growth
        // needs them (`n_need`, `p_need` below). Until 2026-12-09 this was also multiplied by
        // c / (c + k), which counted the uptake's limit twice and left the corals, at low
        // concentrations, a share going as c² against the microbes' c (changelog).
        let via = |f: Field| reach * env.conc[f as usize].max(0.0);
        // The tissue reaches `po4_reach` times as far for phosphate as diffusion alone brings.
        let reach3 = [via(Field::Tan), via(Field::No3), b.po4_reach * via(Field::Po4)];
        // 6. Feeding.
        let feed = level(expr, COUT_FEED);
        let cleared_m3 = b.clearance * a * e * feed * dt_s;
        // 7. Costs. Attacking costs only where there is something to attack.
        let attack = if env.in_reach { level(expr, COUT_ATTACK) } else { 0.0 };
        upkeep += keep + (b.ext_cost * e + b.feed_cost * feed + b.attack_cost * attack) * a * dt_s + pulse_cost;
        let room_s = (b.sym_growth_max * warmth * cell.sym_c * dt_day).min((b.sym_c_m2_max * a - cell.sym_c).max(0.0));
        host_c += cell.host_c;
        sym_c += cell.sym_c;
        mucus += level(expr, COUT_MUCUS) * a;
        area += a;
        sym_room += room_s;
        host_room += room_h;
        for i in 0..3 {
            reach_sum[i] += reach3[i];
        }
        // 12. Skeleton: by the saturation of the open water and the light on the face, under
        // living tissue only (bare skeleton lays nothing down).
        let calc_max = match &sp.stony {
            Some(st) if cell.host_c > 0.0 => {
                let cover = (cell.host_c / (b.host_c_m2 * a)).min(1.0);
                skeleton::calcify_rate(env.omega, LightField::par(&env.light), st) * a * cover * dt_day
            }
            _ => 0.0,
        };
        calc += calc_max;
        bound.fields[Field::Dic as usize] += fix_max + calc_max;
        bound.fields[Field::Ca as usize] += calc_max;
        bound.fields[Field::Alk as usize] += 2.0 * calc_max;
        bound.fields[Field::PomC as usize] += b.assim * cleared_m3 * env.conc[Field::PomC as usize].max(0.0);
        bound.fields[Field::PomN as usize] += b.assim * cleared_m3 * env.conc[Field::PomN as usize].max(0.0);
        bound.fields[Field::PomP as usize] += b.assim * cleared_m3 * env.conc[Field::PomP as usize].max(0.0);
        bound.drift_c += cleared_m3 * env.drift_c.max(0.0);
        let caught = b.assim * cleared_m3 * env.drift_c.max(0.0);
        income += fix_max + b.assim * cleared_m3 * env.conc[Field::PomC as usize].max(0.0) + caught;
        food_n += b.assim * cleared_m3 * env.conc[Field::PomN as usize].max(0.0) + caught * BIOMASS_N_PER_C;
        food_p += b.assim * cleared_m3 * env.conc[Field::PomP as usize].max(0.0) + caught * BIOMASS_P_PER_C;
        // 6b. Dissolved organic matter, through the tissue of polyps that are out (0 when withdrawn).
        let passed_m3 = b.dom_uptake_m_per_day * a * cell.ext as f64 * dt_day;
        for f in [Field::DomLC, Field::DomLN, Field::DomLP] {
            bound.fields[f as usize] += passed_m3 * env.conc[f as usize].max(0.0);
        }
        income += passed_m3 * env.conc[Field::DomLC as usize].max(0.0);
        patches.push(Patch {
            absorbed,
            fix_max,
            fix_free,
            sym_room: room_s,
            host_room: room_h,
            calc_max,
            full,
            pulse: pulse as f32,
        });
    }
    // The most nitrogen and phosphorus any growth could use, and the most oxygen any
    // burning could use.
    let n_need = (sym_room + host_room) * BIOMASS_N_PER_C;
    let p_need = (sym_room + host_room) * BIOMASS_P_PER_C;
    bound.fields[Field::Tan as usize] = reach_sum[0].min(n_need);
    bound.fields[Field::No3 as usize] = reach_sum[1].min(n_need);
    bound.fields[Field::Po4 as usize] = reach_sum[2].min(p_need);
    // 7b. The oxygen a colony asks for is what it could burn in this step and no more: for
    // its upkeep, for the tissue it could build (as far as its room, the nitrogen and the
    // phosphorus in its reach and in its food, and its reserve with all that could come in
    // above what it keeps allow), for the skeleton and for the nitrate. Room that nothing
    // could fill in one step asks for no oxygen: it would cut every colony's share of the
    // water's oxygen for burning that cannot happen.
    let per_c = b.cost_tissue_kj / BURN_KJ;
    let spare = (colony.reserve_c + income - b.reserve_keep * (host_c + sym_c)).max(0.0);
    let buildable = host_room
        .min((reach_sum[0] + reach_sum[1] + food_n) / BIOMASS_N_PER_C)
        .min((reach_sum[2] + food_p) / BIOMASS_P_PER_C)
        .min(spare / (1.0 + per_c));
    bound.fields[Field::O2 as usize] = upkeep
        + buildable * per_c
        + calc * sp.stony.as_ref().map_or(0.0, |st| st.cost_calc_kj) / BURN_KJ
        + bound.fields[Field::No3 as usize] * p.microbe.cost_no3 / BURN_KJ;
    Prepared { patches, host_c, sym_c, upkeep, mean_mucus: if area > 0.0 { mucus / area } else { 0.0 }, bound, prey }
}

/// The most this colony would take from each field of the open water and of the drifting
/// microbes in one coral step. `envs` and `expr` hold one entry per cell of the colony.
pub fn demand(
    colony: &Colony,
    sp: &SpeciesDef,
    envs: &[PatchEnv],
    expr: &[[f32; N_OUT]],
    dt_s: f64,
    p: &Params,
) -> Demand {
    prepare(colony, sp, envs, expr, dt_s, p).bound
}

/// How likely, per second, a patch catches one animal that stands in a fine cell touching it:
/// the water its polyps clear of such prey (`catch_copepods`, m³ per m² of tissue per s, at
/// the polyps' extension) over the volume of that fine cell (`cell_m3`), in which the animal is
/// anywhere. 0 for a patch that touches no water or a species that catches none.
pub fn catch_hazard(b: &Body, ext: f32, area_m2: f64, cell_m3: f64) -> f64 {
    if area_m2 <= 0.0 || cell_m3 <= 0.0 || b.catch_copepods <= 0.0 {
        return 0.0;
    }
    let e = b.ext_floor + (1.0 - b.ext_floor) * (ext as f64).clamp(0.0, 1.0);
    b.catch_copepods * area_m2 * e / cell_m3
}

/// Units of each reaction and of each plain transfer a budget runs, in mol.
#[derive(Default)]
struct Tally {
    store_c: f64,
    fix_c: f64,
    burn: f64,
    build: f64,
    mucus: f64,
    digest_c: f64,
    digest_n: f64,
    digest_p: f64,
    n_from_tan: f64,
    n_from_no3: f64,
    p_from_po4: f64,
    calcify: f64,
    /// Dissolved organic carbon taken up, and the nitrogen and phosphorus that came with it
    /// and are given off as ammonia and phosphate.
    absorb_c: f64,
    mineralise_n: f64,
    mineralise_p: f64,
    /// Tissue lost to particles, mol C (with its nitrogen and phosphorus).
    shed: f64,
    /// Drifting cells caught, mol C: they become particles before they are digested.
    caught: f64,
    /// Animals caught, mol C: they too become particles before they are digested.
    prey: f64,
    /// Nitrogen and phosphorus of digested particles built straight into tissue.
    n_from_food: f64,
    p_from_food: f64,
}

impl Tally {
    fn reactions(&self) -> [(&'static Reaction, f64); 15] {
        [
            (&STORE_C, self.store_c),
            (&FIX_C, self.fix_c),
            (&BURN_RESERVE, self.burn),
            (&BUILD_TISSUE, self.build),
            (&MUCUS, self.mucus),
            (&DIGEST_C, self.digest_c),
            (&DIGEST_N, self.digest_n),
            (&DIGEST_P, self.digest_p),
            (&N_FROM_TAN, self.n_from_tan),
            (&N_FROM_NO3, self.n_from_no3),
            (&P_FROM_PO4, self.p_from_po4),
            (&CALCIFY, self.calcify),
            (&ABSORB_C, self.absorb_c),
            (&MINERALISE_N, self.mineralise_n),
            (&MINERALISE_P, self.mineralise_p),
        ]
    }

    /// The change of the open water, the water molecules formed, and the changes of the
    /// reserve and of the skeleton.
    fn books(&self) -> ([f64; N_FIELDS], f64, f64, f64) {
        let mut d_pool = [0.0; N_FIELDS];
        let (mut h2o, mut reserve, mut skeleton) = (0.0, 0.0, 0.0);
        for (r, units) in self.reactions() {
            for (f, coefficient) in r.fields {
                d_pool[*f as usize] += coefficient * units;
            }
            h2o += r.h2o * units;
            reserve += r.reserve_c * units;
            skeleton += r.skeleton * units;
        }
        let to_particles = self.shed + self.caught + self.prey;
        d_pool[Field::PomC as usize] += to_particles;
        d_pool[Field::PomN as usize] += to_particles * BIOMASS_N_PER_C - self.n_from_food;
        d_pool[Field::PomP as usize] += to_particles * BIOMASS_P_PER_C - self.p_from_food;
        (d_pool, h2o, reserve, skeleton)
    }
}

/// Takes `want` of nitrogen or phosphorus from the sources in order, each as far as it
/// lasts. Returns what each source gave.
fn draw<const N: usize>(want: f64, sources: &mut [f64; N]) -> [f64; N] {
    let mut left = want;
    std::array::from_fn(|i| {
        let take = left.min(sources[i]).max(0.0);
        sources[i] -= take;
        left -= take;
        take
    })
}

/// Rule 4: the share of absorbed photons whose excess does harm. The symbionts dissipate up
/// to the share `npq_max` of what they absorb as heat (non-photochemical quenching); only what
/// goes unused beyond it harms them, rescaled so that every photon unused harms fully.
pub fn harmful(unused: f64, p: &Params) -> f64 {
    let q = p.coral.npq_max;
    ((unused - q) / (1.0 - q)).clamp(0.0, 1.0)
}

/// Rule 4b: the symbionts' pigment after a step of `dt_day` days. Only a lit patch acclimates;
/// its pigment changes by the factor exp((excess_set − unused) · dt_day / acclim_days).
pub fn acclimate(pigment: f32, lit: bool, unused: f64, dt_day: f64, p: &Params) -> f32 {
    if !lit {
        return pigment;
    }
    let c = &p.coral;
    let factor = ((c.excess_set - unused) * dt_day / c.acclim_days).exp();
    (pigment as f64 * factor).clamp(c.pigment_min, 1.0) as f32
}

/// One coral step of one colony: what it takes from and gives to the open water, what
/// becomes of its tissue and its reserve, and whether it dies. `envs` and `expr` hold one
/// entry per cell of the colony; `share` is the share of its `demand` the colony may take.
pub fn budget(
    colony: &Colony,
    sp: &SpeciesDef,
    envs: &[PatchEnv],
    expr: &[[f32; N_OUT]],
    share: &Share,
    dt_s: f64,
    p: &Params,
) -> ColonyOut {
    let b: &Body = &sp.body;
    let dt_day = dt_s / DAY_S;
    let pre = prepare(colony, sp, envs, expr, dt_s, p);
    let cap = |f: Field| share.fields[f as usize] * pre.bound.fields[f as usize];
    let mut t = Tally::default();
    let mut cells: Vec<CellOut> = Vec::with_capacity(colony.cells.len());

    // Fixation, stress and the shedding of symbionts, patch by patch.
    let dic_share = share.fields[Field::Dic as usize];
    let mut fixed = 0.0;
    for ((cell, env), (patch, expr)) in colony.cells.iter().zip(envs).zip(pre.patches.iter().zip(expr)) {
        if env.area_m2 <= 0.0 {
            cells.push(CellOut { d_host: 0.0, d_sym: 0.0, stress: cell.stress, pulse: 0.0, pigment: cell.pigment });
            continue;
        }
        let fix = patch.fix_max * dic_share;
        fixed += fix;
        // 4. Photons the symbionts absorbed and could not use raise the stress, as far as
        // they are more than the symbionts dissipate as heat (`harmful`); heat of the water
        // raises it, repair lowers it. The harm is measured against what unstressed symbionts
        // could use: photoinactivated reaction centres dissipate the light they still absorb
        // (Matsubara & Chow 2004, recalled), so a patch's own damage is no new excess. Without
        // that, a patch at full stress uses no photon and could never heal while lit.
        let unused_share = |used_c: f64| {
            if patch.absorbed > 0.0 {
                ((patch.absorbed - used_c / p.light.quantum_yield) / patch.absorbed).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let unused = unused_share(fix);
        let excess = unused_share(patch.fix_free * dic_share);
        let temp_stress = b.heat_k * (env.temp_c - b.temp_max).max(b.temp_min - env.temp_c).max(0.0);
        let stress = (cell.stress as f64 + (b.ros_k * harmful(excess, p) + temp_stress - b.repair * cell.stress as f64) * dt_day)
            .clamp(0.0, 1.0);
        // Symbionts leave when the patch bleaches or expels them, and a little every day
        // whatever happens (`sym_loss`): they come back only by growing, which takes
        // nitrogen and phosphorus (rule 5).
        let rate =
            if stress > b.bleach_at { b.bleach_rate } else { 0.0 } + b.expel_max * level(expr, COUT_EXPEL) + b.sym_loss;
        // A remnant stays whatever happens (`sym_remnant`): from it a bleached patch recovers.
        let remnant = b.sym_remnant * b.sym_c_m2 * env.area_m2;
        let shed = (cell.sym_c * rate * dt_day).min((cell.sym_c - remnant).max(0.0));
        t.shed += shed;
        // 4b. Photoacclimation: while lit, the symbionts lower their pigment when more than
        // the share `excess_set` of the photons they absorb go unused, and raise it when fewer
        // do, over `acclim_days`; between `pigment_min` and their full pigment. Excitation
        // pressure drives it whether or not the excess is dissipated, so it reads all of
        // `unused`.
        let pigment = acclimate(cell.pigment, patch.absorbed > 0.0, unused, dt_day, p);
        cells.push(CellOut { d_host: 0.0, d_sym: -shed, stress: stress as f32, pulse: patch.pulse, pigment });
    }

    // 6. Feeding: particles and drifting cells from the water the patches clear. What is
    // not assimilated stays in the water as particles.
    let fed =
        [Field::PomC, Field::PomN, Field::PomP].iter().map(|f| share.fields[*f as usize]).fold(share.drift, f64::min);
    let assim = |f: Field| fed * pre.bound.fields[f as usize];
    t.caught = fed * pre.bound.drift_c;
    t.prey = pre.prey;
    let eaten_pom_c = assim(Field::PomC);
    let food_c = eaten_pom_c + b.assim * (t.caught + t.prey);
    let mut food_n = assim(Field::PomN) + b.assim * (t.caught + t.prey) * BIOMASS_N_PER_C;
    let mut food_p = assim(Field::PomP) + b.assim * (t.caught + t.prey) * BIOMASS_P_PER_C;
    t.digest_c = food_c;
    // 6b. Dissolved organic matter taken up: its carbon goes to the reserve; the nitrogen and
    // phosphorus that came with it are given off as ammonia and phosphate, where the tissue
    // takes what it needs as it takes them from the water.
    let dissolved =
        [Field::DomLC, Field::DomLN, Field::DomLP].iter().map(|f| share.fields[*f as usize]).fold(1.0, f64::min);
    t.absorb_c = dissolved * pre.bound.fields[Field::DomLC as usize];
    t.mineralise_n = dissolved * pre.bound.fields[Field::DomLN as usize];
    t.mineralise_p = dissolved * pre.bound.fields[Field::DomLP as usize];

    // 5. The symbionts grow on the carbon they fixed beyond their own upkeep, as far as
    // nitrogen and phosphorus allow: from the food first, then ammonia, then nitrate.
    let sym_upkeep = b.maint_sym * pre.sym_c * dt_day;
    let sym_room: f64 = pre.patches.iter().map(|x| x.sym_room).sum();
    let mut n_from = [food_n, cap(Field::Tan), cap(Field::No3)];
    let mut p_from = [food_p, cap(Field::Po4)];
    let grow_sym = sym_room
        .min((fixed - sym_upkeep).max(0.0))
        .min(n_from.iter().sum::<f64>() / BIOMASS_N_PER_C)
        .min(p_from.iter().sum::<f64>() / BIOMASS_P_PER_C);
    let mut n_used = draw(grow_sym * BIOMASS_N_PER_C, &mut n_from);
    let mut p_used = draw(grow_sym * BIOMASS_P_PER_C, &mut p_from);
    t.fix_c = grow_sym;
    t.store_c = fixed - grow_sym;

    // 9. Mucus: a share of the carbon that reached the reserve.
    let income = t.store_c + food_c + t.absorb_c;
    t.mucus = b.mucus_max * pre.mean_mucus * income;
    let mut reserve = colony.reserve_c + income - t.mucus;

    // 7. Costs, paid by burning the reserve; the symbionts' nitrate costs energy too.
    let mut oxygen = cap(Field::O2);
    let costs = pre.upkeep + n_used[2] * p.microbe.cost_no3 / BURN_KJ;
    let paid = costs.min(reserve).min(oxygen).max(0.0);
    reserve -= paid;
    oxygen -= paid;
    t.burn = paid;
    // 8. Starvation: upkeep the reserve cannot pay costs host tissue.
    let unpaid = if costs > 0.0 { (1.0 - paid / costs).clamp(0.0, 1.0) } else { 0.0 };

    // 10. Tissue: a reserve above what the colony keeps rebuilds host tissue where it is thin.
    let host_room: f64 = pre.patches.iter().map(|x| x.host_room).sum();
    let surplus = reserve - b.reserve_keep * (pre.host_c + pre.sym_c);
    let mut built = 0.0;
    if surplus > 0.0 && unpaid == 0.0 && host_room > 0.0 {
        let per_c = b.cost_tissue_kj / BURN_KJ;
        let mut want = host_room
            .min(n_from.iter().sum::<f64>() / BIOMASS_N_PER_C)
            .min(p_from.iter().sum::<f64>() / BIOMASS_P_PER_C);
        // what the nitrate among its nitrogen would cost
        let nitrate = |want: f64, n_from: &[f64; 3]| {
            let mut probe = *n_from;
            draw(want * BIOMASS_N_PER_C, &mut probe)[2] * p.microbe.cost_no3 / BURN_KJ
        };
        let burn = want * per_c + nitrate(want, &n_from);
        // the reserve must pay for the carbon and the burning, the oxygen for the burning
        let scale = (surplus / (want + burn)).min(if burn > 0.0 { oxygen / burn } else { 1.0 }).clamp(0.0, 1.0);
        want *= scale;
        if want > 0.0 {
            let n = draw(want * BIOMASS_N_PER_C, &mut n_from);
            let ph = draw(want * BIOMASS_P_PER_C, &mut p_from);
            // a smaller build never needs more nitrate per carbon, so this burn fits
            let burn = want * per_c + n[2] * p.microbe.cost_no3 / BURN_KJ;
            for i in 0..3 {
                n_used[i] += n[i];
            }
            for i in 0..2 {
                p_used[i] += ph[i];
            }
            t.build = want;
            t.burn += burn;
            reserve -= want + burn;
            oxygen -= burn;
            built = want;
        }
    }
    t.n_from_food = n_used[0];
    t.n_from_tan = n_used[1];
    t.n_from_no3 = n_used[2];
    t.p_from_food = p_used[0];
    t.p_from_po4 = p_used[1];
    // food nitrogen and phosphorus no tissue took are released
    food_n -= n_used[0];
    food_p -= p_used[0];
    t.digest_n = food_n.max(0.0);
    t.digest_p = food_p.max(0.0);

    // What each patch gets of the growth, and what it loses to starvation.
    let mut host_after = 0.0;
    let mut host_full = 0.0;
    for (cell, (patch, out)) in colony.cells.iter().zip(pre.patches.iter().zip(&mut cells)) {
        if patch.full <= 0.0 {
            continue;
        }
        if sym_room > 0.0 {
            out.d_sym += grow_sym * patch.sym_room / sym_room;
        }
        if host_room > 0.0 {
            out.d_host += built * patch.host_room / host_room;
        }
        let starved = (cell.host_c * b.starve_rate * dt_day * unpaid).min(cell.host_c);
        out.d_host -= starved;
        t.shed += starved;
        host_after += cell.host_c + out.d_host;
        host_full += patch.full;
    }

    // 11. Death: too little host tissue left. All tissue becomes particles, the reserve
    // dissolved organic carbon.
    let died = (host_full > 0.0 && host_after < b.dead_below * host_full).then_some("its tissue wasted away");
    // 12. Skeleton: what the calcium and the carbon in reach allow, as far as the reserve
    // left after upkeep and tissue, and the oxygen, pay for it. A starving colony lays
    // nothing down, nor does a dying one.
    if let Some(st) = &sp.stony {
        let want: f64 = pre.patches.iter().map(|x| x.calc_max).sum::<f64>()
            * dic_share.min(share.fields[Field::Ca as usize]).min(share.fields[Field::Alk as usize]);
        let per_mol = st.cost_calc_kj / BURN_KJ;
        if want > 0.0 && unpaid == 0.0 && died.is_none() {
            let afford = if per_mol > 0.0 { reserve.min(oxygen).max(0.0) / per_mol } else { f64::INFINITY };
            t.calcify = want.min(afford);
            t.burn += t.calcify * per_mol;
            reserve -= t.calcify * per_mol;
        }
    }

    // 14. The reserve has an upper limit (`reserve_max`): what is beyond it leaves as
    // dissolved organic carbon, as mucus does.
    let most = b.reserve_max * (pre.host_c + pre.sym_c);
    if died.is_none() && reserve > most {
        t.mucus += reserve - most;
        reserve = most;
    }

    if died.is_some() {
        for (cell, out) in colony.cells.iter().zip(&mut cells) {
            t.shed += (cell.host_c + out.d_host) + (cell.sym_c + out.d_sym);
            out.d_host = -cell.host_c;
            out.d_sym = -cell.sym_c;
        }
        t.mucus += reserve.max(0.0);
    }

    let (d_pool, d_h2o, d_reserve, d_skeleton) = t.books();
    ColonyOut {
        d_pool,
        d_h2o,
        eaten_c: t.caught,
        eaten_pom_c,
        absorbed_c: t.absorb_c,
        prey_c: t.prey,
        cells,
        d_reserve,
        d_skeleton,
        fixed_c: fixed,
        burnt_c: t.burn,
        died,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Layer;
    use crate::coral::species::built_in;
    use crate::coral::testutil::{bare_colony, cell};
    use crate::coral::{Corals, Occupancy};
    use crate::inventory::{Elements, amounts_elements, biomass_elements};
    use crate::rng::{hash64, unit};

    const DT: f64 = 60.0;
    /// One patch's tissue area in these tests: 3 mm x 3 cm x 3.
    const AREA: f64 = 0.003 * 0.03 * 3.0;

    #[test]
    fn strong_light_lowers_the_pigment_over_the_acclimation_time() {
        let p = Params::default_params();
        let days = p.coral.acclim_days;
        // most absorbed photons unused, for one acclimation time in steps of an hour
        let mut g = 1.0f32;
        for _ in 0..(days * 24.0) as usize {
            g = acclimate(g, true, 0.7, 1.0 / 24.0, &p);
        }
        let expected = ((p.coral.excess_set - 0.7) as f32).exp();
        assert!((g - expected).abs() < 1e-3, "{g} against {expected}");
        // and it stops at the least pigment
        for _ in 0..(days * 24.0 * 20.0) as usize {
            g = acclimate(g, true, 1.0, 1.0 / 24.0, &p);
        }
        assert_eq!(g, p.coral.pigment_min as f32);
    }

    #[test]
    fn a_fully_stressed_patch_heals_in_light_its_symbionts_could_use() {
        let (mut colony, sp) = one_patch();
        colony.cells[0].stress = 1.0;
        let out = run(&colony, &sp, &env(5.0, 0.1), NAIVE);
        assert!(out.cells[0].stress < 1.0, "its own damage is no excess light: {}", out.cells[0].stress);
    }

    #[test]
    fn excess_light_up_to_the_quenched_share_does_no_harm() {
        let p = Params::default_params();
        let q = p.coral.npq_max;
        assert_eq!(harmful(0.0, &p), 0.0);
        assert_eq!(harmful(q, &p), 0.0, "all dissipated as heat");
        assert_eq!(harmful(1.0, &p), 1.0, "every photon unused harms fully");
        let half = q + (1.0 - q) / 2.0;
        assert!((harmful(half, &p) - 0.5).abs() < 1e-12, "linear above the quenched share");
    }

    #[test]
    fn dim_light_raises_the_pigment_up_to_full_and_darkness_holds_it() {
        let p = Params::default_params();
        assert_eq!(acclimate(0.5, false, 1.0, 1.0, &p), 0.5, "no acclimation in the dark");
        assert_eq!(acclimate(0.5, true, p.coral.excess_set, 1.0, &p), 0.5, "the set share holds it");
        let mut g = 0.5f32;
        for _ in 0..1000 {
            g = acclimate(g, true, 0.0, 1.0, &p);
        }
        assert_eq!(g, 1.0, "never beyond full pigment");
    }

    #[test]
    fn less_pigment_absorbs_fewer_photons() {
        let (mut colony, sp) = one_patch();
        let p = params();
        let e = [env(50.0, 0.1)];
        let expr = [[0.5f32; N_OUT]];
        let full = prepare(&colony, &sp, &e, &expr, 10.0, &p).patches[0].absorbed;
        colony.cells[0].pigment = 0.25;
        let low = prepare(&colony, &sp, &e, &expr, 10.0, &p).patches[0].absorbed;
        assert!(low < full && low > 0.0, "{low} against {full}");
    }

    fn params() -> Params {
        Params::default_params()
    }

    /// Reef water at 25 degrees with a little of everything a coral takes, under the light
    /// `par_per_band` in every band. Its aragonite saturation is 1: no skeleton is laid down
    /// unless a test raises `omega`.
    fn env(par_per_band: f32, flow: f64) -> PatchEnv {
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
        PatchEnv {
            light: [par_per_band; N_BANDS],
            flow_m_s: flow,
            conc,
            drift_c: 0.005,
            temp_c: 25.0,
            omega: 1.0,
            area_m2: AREA,
            crown_m2: 0.0,
            in_reach: false,
            prey_c: 0.0,
        }
    }

    /// A stony colony of one patch with the species' tissue and a reserve.
    fn one_patch() -> (Colony, SpeciesDef) {
        let sp = built_in().remove(0);
        let mut corals = Corals {
            species: vec![],
            colonies: vec![],
            next_id: 1,
            adrift: Vec::new(),
            occ: [Occupancy::new(1, 1), Occupancy::new(1, 1)],
            today: Default::default(),
            yesterday: Default::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        };
        let mut colony = bare_colony(&mut corals, Layer::Rock);
        let mut c = cell(0, 0, sp.body.host_c_m2 * AREA, sp.body.sym_c_m2 * AREA);
        c.ext = 0.5;
        colony.cells.push(c);
        colony.reserve_c = 0.2 * (sp.body.host_c_m2 + sp.body.sym_c_m2) * AREA;
        (colony, sp)
    }

    fn run(colony: &Colony, sp: &SpeciesDef, env: &PatchEnv, expr: [f32; N_OUT]) -> ColonyOut {
        budget(colony, sp, std::slice::from_ref(env), &[expr], &Share::all(), DT, &params())
    }

    /// The elements a `ColonyOut` moves, summed over the water, the water molecules, the
    /// reserve, the tissue and the drifting cells: zero for closed books.
    fn net_elements(out: &ColonyOut) -> (Elements, f64) {
        let mut e = amounts_elements(&out.d_pool);
        let mut gross: f64 = out.d_pool.iter().map(|v| v.abs()).sum();
        e.o += out.d_h2o;
        e.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(out.d_reserve));
        let tissue: f64 = out.cells.iter().map(|c| c.d_host + c.d_sym).sum();
        e.add(biomass_elements().scaled(tissue - out.eaten_c - out.prey_c));
        e.add(Elements { c: 1.0, o: 3.0, ca: 1.0, ..Elements::default() }.scaled(out.d_skeleton));
        gross += out.d_h2o.abs() + out.d_reserve.abs() + tissue.abs() + out.eaten_c + out.prey_c + out.d_skeleton;
        (e, gross)
    }

    fn assert_balanced(out: &ColonyOut) {
        let (e, gross) = net_elements(out);
        for (name, v) in [("C", e.c), ("N", e.n), ("P", e.p), ("O", e.o), ("Ca", e.ca)] {
            assert!(v.abs() <= 1e-12 * gross.max(1e-300), "{name} is off by {v} of {gross}");
        }
    }

    #[test]
    fn a_lit_patch_stores_carbon_and_gives_off_oxygen() {
        let (colony, sp) = one_patch();
        // bright light: 40 umol photons per m2 per s in every band, 600 of them PAR
        let out = run(&colony, &sp, &env(40.0, 0.1), NAIVE);
        let (o2, dic) = (out.d_pool[Field::O2 as usize], out.d_pool[Field::Dic as usize]);
        assert!(out.fixed_c > 0.0);
        assert!(o2 > 0.0, "oxygen leaves the tissue: {o2}");
        assert!(out.d_reserve > 0.0);
        // carbon dioxide in = carbon fixed less carbon burnt
        assert!((dic + out.fixed_c - out.burnt_c).abs() < 1e-15);
        // oxygen out = the same, plus what building tissue from nitrate gives off formally
        let from_nitrate = -2.0 * out.d_pool[Field::No3 as usize];
        assert!((o2 - (out.fixed_c - out.burnt_c) - from_nitrate).abs() < 1e-15, "{o2}");
        assert!(out.died.is_none());
        assert_balanced(&out);
    }

    /// Not a test of a rule: prints what a frag's patch fixes and burns under the lamp at
    /// full power at several depths, for the scale check in the changelog.
    #[test]
    #[ignore]
    fn long_scale_check_of_production_against_upkeep() {
        let (colony, sp) = one_patch();
        let p = params();
        let lamp = crate::light::Lamp::default_lamp(p.equipment.surface_par).output(&[1.0; 5]);
        let mut clean = [0.0; N_FIELDS];
        clean[Field::O2 as usize] = 0.2;
        let profile = crate::light::row_profile(180, &lamp, &clean, &p);
        for row in [0usize, 60, 120, 170] {
            let mut e = env(0.0, 0.1);
            e.light = profile[row];
            let par = crate::light::LightField::par(&e.light);
            let out = run(&colony, &sp, &e, NAIVE);
            let per_m2_s = 1e6 / (AREA * DT);
            println!(
                "row {row:3} ({:.0} cm deep): PAR {par:5.0}, fixed {:.2}, burnt {:.2} umol C per m2 tissue per s, stress {:.4}",
                row as f64 * 0.3,
                out.fixed_c * per_m2_s,
                out.burnt_c * per_m2_s,
                out.cells[0].stress
            );
        }
    }

    #[test]
    fn a_dark_patch_burns_its_reserve() {
        let (colony, sp) = one_patch();
        let mut dark = env(0.0, 0.1);
        // nothing to eat either
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            dark.conc[f as usize] = 0.0;
        }
        dark.drift_c = 0.0;
        let out = run(&colony, &sp, &dark, NAIVE);
        let (o2, dic) = (out.d_pool[Field::O2 as usize], out.d_pool[Field::Dic as usize]);
        assert_eq!(out.fixed_c, 0.0);
        assert!(o2 < 0.0 && out.d_reserve < 0.0);
        assert!((dic + o2).abs() < 1e-18, "one carbon dioxide per oxygen");
        assert!((out.d_reserve + out.burnt_c).abs() < 1e-18);
        // the upkeep by hand: host 0.08 and symbionts 0.10 per day, extension and feeding
        let b = &sp.body;
        let e = b.ext_floor + (1.0 - b.ext_floor) * 0.5;
        let want = (b.maint_host * b.host_c_m2 + b.maint_sym * b.sym_c_m2) * AREA * DT / 86400.0
            + (b.ext_cost * e + b.feed_cost * 0.5) * AREA * DT;
        assert!((out.burnt_c / want - 1.0).abs() < 1e-12, "{} vs {want}", out.burnt_c);
        assert_balanced(&out);
    }

    #[test]
    fn still_water_caps_fixation() {
        let (colony, sp) = one_patch();
        let moving = run(&colony, &sp, &env(200.0, 0.1), NAIVE);
        let still = run(&colony, &sp, &env(200.0, 0.0), NAIVE);
        assert!(still.fixed_c < moving.fixed_c, "{} vs {}", still.fixed_c, moving.fixed_c);
        // in still water it is the oxygen's way out that limits
        let p = params();
        let by_oxygen = p.physics.d_solute / p.physics.bl_max * AREA * DT * sp.body.o2_excess_max;
        assert!((still.fixed_c / by_oxygen - 1.0).abs() < 1e-12);
        assert_balanced(&still);
    }

    #[test]
    fn symbionts_grow_only_with_nitrogen() {
        let (colony, sp) = one_patch();
        let fed = env(20.0, 0.1);
        let mut bare = fed.clone();
        for f in [Field::Tan, Field::No3, Field::PomN] {
            bare.conc[f as usize] = 0.0;
        }
        bare.drift_c = 0.0;
        let with = run(&colony, &sp, &fed, NAIVE);
        let without = run(&colony, &sp, &bare, NAIVE);
        assert!(with.cells[0].d_sym > 0.0);
        assert!(without.cells[0].d_sym <= 0.0);
        assert_eq!(with.fixed_c, without.fixed_c);
        // the carbon the symbionts could not build with goes to the reserve
        let stored = |out: &ColonyOut| out.fixed_c - out.cells[0].d_sym;
        assert!(stored(&without) > stored(&with));
        assert_balanced(&with);
        assert_balanced(&without);
    }

    #[test]
    fn too_much_light_raises_stress_and_sheds_symbionts() {
        let (mut colony, sp) = one_patch();
        // without food: what the symbionts build from a catch is not this test's matter
        let mut bright = env(400.0, 0.1);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            bright.conc[f as usize] = 0.0;
        }
        bright.drift_c = 0.0;
        let out = run(&colony, &sp, &bright, NAIVE);
        assert!(out.cells[0].stress > 0.0, "more photons than the symbionts can use");
        let calm = run(&colony, &sp, &env(5.0, 0.1), NAIVE);
        assert_eq!(calm.cells[0].stress, 0.0);
        // above the threshold symbionts are shed, below it they are not
        colony.cells[0].stress = 0.9;
        let shedding = run(&colony, &sp, &bright, NAIVE);
        colony.cells[0].stress = 0.2;
        let holding = run(&colony, &sp, &bright, NAIVE);
        assert!(shedding.cells[0].d_sym < 0.0);
        assert!(shedding.cells[0].d_sym < holding.cells[0].d_sym);
        assert!(shedding.d_pool[Field::PomC as usize] > holding.d_pool[Field::PomC as usize]);
        // stress heals in the dark, and heat raises it
        let healing = run(&colony, &sp, &env(0.0, 0.1), NAIVE);
        assert!(healing.cells[0].stress < 0.2);
        let mut hot = env(0.0, 0.1);
        hot.temp_c = 32.0;
        colony.cells[0].stress = 0.0;
        assert!(run(&colony, &sp, &hot, NAIVE).cells[0].stress > 0.0);
        assert_balanced(&shedding);
    }

    #[test]
    fn caught_animals_are_digested_with_closed_books() {
        let (colony, sp) = one_patch();
        let dark = env(0.0, 0.1);
        let fed = PatchEnv { prey_c: 1e-6, ..dark.clone() };
        let (with, without) = (run(&colony, &sp, &fed, NAIVE), run(&colony, &sp, &dark, NAIVE));
        assert!((with.prey_c - 1e-6).abs() < 1e-21);
        assert!(with.d_reserve > without.d_reserve);
        assert_balanced(&with);
        // what is not assimilated stays in the water as particles
        let more_pom = with.d_pool[Field::PomC as usize] - without.d_pool[Field::PomC as usize];
        assert!((more_pom - (1.0 - sp.body.assim) * 1e-6).abs() < 1e-15, "{more_pom}");
    }

    #[test]
    fn the_catch_rises_with_extension_and_xenia_catches_none() {
        let sp = built_in();
        let (poc, xen) = (&sp[0].body, &sp[1].body);
        let cell_m3 = 1e-6;
        let out = catch_hazard(poc, 1.0, AREA, cell_m3);
        let floor = catch_hazard(poc, 0.0, AREA, cell_m3);
        assert!((out - poc.catch_copepods * AREA / cell_m3).abs() < 1e-12 * out);
        assert!((floor - poc.ext_floor * out).abs() < 1e-12 * out);
        assert_eq!(catch_hazard(xen, 1.0, AREA, cell_m3), 0.0);
        assert_eq!(catch_hazard(poc, 1.0, 0.0, cell_m3), 0.0);
    }

    #[test]
    fn feeding_takes_particles_and_drifting_cells() {
        let (colony, sp) = one_patch();
        let dark = env(0.0, 0.1);
        let out = run(&colony, &sp, &dark, NAIVE);
        let b = &sp.body;
        let e = b.ext_floor + (1.0 - b.ext_floor) * 0.5;
        let cleared = b.clearance * AREA * e * 0.5 * DT;
        assert!((out.eaten_c / (cleared * 0.005) - 1.0).abs() < 1e-12);
        // particles: the assimilated share leaves, the unassimilated rest of the cells arrives
        // and the day's loss of symbionts with it
        let lost = colony.cells[0].sym_c * b.sym_loss * DT / 86400.0;
        let want = -b.assim * cleared * 0.01 + (1.0 - b.assim) * out.eaten_c + lost;
        assert!((out.d_pool[Field::PomC as usize] - want).abs() < 1e-18);
        // a mouthful is worth more than nothing
        let mut empty = dark.clone();
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            empty.conc[f as usize] = 0.0;
        }
        empty.drift_c = 0.0;
        assert!(out.d_reserve > run(&colony, &sp, &empty, NAIVE).d_reserve);
        assert_balanced(&out);
    }

    /// Water as `env` gives it, with dissolved organic matter: 75 µmol/L of carbon (the
    /// reef water assumed for the measured uptake), and nitrogen and phosphorus with it.
    fn with_dissolved(mut e: PatchEnv) -> PatchEnv {
        e.conc[Field::DomLC as usize] = 0.075;
        e.conc[Field::DomLN as usize] = 0.004;
        e.conc[Field::DomLP as usize] = 0.0003;
        e
    }

    #[test]
    fn xenia_takes_dissolved_carbon_into_its_reserve() {
        let (mut colony, sp, e) = crown_patch(0.0, 0.1);
        colony.cells[0].ext = 1.0;
        let (plain, rich) = (run(&colony, &sp, &e, NAIVE), run(&colony, &sp, &with_dissolved(e.clone()), NAIVE));
        assert_eq!(plain.absorbed_c, 0.0, "nothing to take from water without any");
        // the measured rate: 1.1e-7 mol C per m2 per s from 75 µmol/L, polyps fully out
        let per_m2_s = rich.absorbed_c / e.area_m2 / DT;
        assert!((per_m2_s / 1.1e-7 - 1.0).abs() < 0.05, "{per_m2_s:e}");
        // the water loses it (less the mucus the coral gives off from that income)
        assert!(rich.d_pool[Field::DomLC as usize] < plain.d_pool[Field::DomLC as usize] - 0.5 * rich.absorbed_c);
        // the reserve gains what was taken, less the mucus share of it
        let gain = rich.d_reserve - plain.d_reserve;
        assert!(gain > 0.5 * rich.absorbed_c && gain <= rich.absorbed_c + 1e-18, "{gain:e} of {:e}", rich.absorbed_c);
        // its nitrogen and phosphorus come out of the dissolved organic matter in the water's ratio
        let (dn, dp) = (rich.d_pool[Field::DomLN as usize], rich.d_pool[Field::DomLP as usize]);
        assert!((dn / -rich.absorbed_c - 0.004 / 0.075).abs() < 1e-12);
        assert!((dp / -rich.absorbed_c - 0.0003 / 0.075).abs() < 1e-12);
        assert_balanced(&rich);
        assert_balanced(&plain);
    }

    #[test]
    fn no_dissolved_uptake_with_polyps_in_and_none_by_pocillopora() {
        let (mut colony, sp, e) = crown_patch(0.0, 0.1);
        colony.cells[0].ext = 0.0;
        assert_eq!(run(&colony, &sp, &with_dissolved(e), NAIVE).absorbed_c, 0.0);
        let (mut colony, sp) = one_patch();
        colony.cells[0].ext = 1.0;
        let out = run(&colony, &sp, &with_dissolved(env(0.0, 0.1)), NAIVE);
        assert_eq!(sp.body.dom_uptake_m_per_day, 0.0);
        assert_eq!(out.absorbed_c, 0.0);
        assert_balanced(&out);
    }

    #[test]
    fn dissolved_uptake_keeps_to_the_colonys_share() {
        let (mut colony, sp, e) = crown_patch(0.0, 0.1);
        colony.cells[0].ext = 1.0;
        let e = with_dissolved(e);
        let all = run(&colony, &sp, &e, NAIVE).absorbed_c;
        let mut share = Share::all();
        share.fields[Field::DomLC as usize] = 0.25;
        let part = budget(&colony, &sp, std::slice::from_ref(&e), &[NAIVE], &share, DT, &params());
        assert!((part.absorbed_c / all - 0.25).abs() < 1e-12);
        assert_balanced(&part);
    }

    /// The naive outputs without the trace of expulsion `Net::flat` leaves.
    fn no_expulsion() -> [f32; N_OUT] {
        let mut expr = NAIVE;
        expr[COUT_EXPEL] = 0.0;
        expr
    }

    /// A lit patch in water that holds neither nitrogen nor phosphorus in any form.
    fn bare_water() -> PatchEnv {
        let mut bare = env(20.0, 0.1);
        for f in [Field::Tan, Field::No3, Field::Po4, Field::PomC, Field::PomN, Field::PomP] {
            bare.conc[f as usize] = 0.0;
        }
        bare.drift_c = 0.0;
        bare
    }

    #[test]
    fn without_nutrients_the_symbionts_dwindle() {
        let (colony, sp) = one_patch();
        assert_eq!(sp.body.sym_loss, 0.01);
        // one budget of 600 s
        let out = budget(&colony, &sp, &[bare_water()], &[no_expulsion()], &Share::all(), 600.0, &params());
        assert!(out.cells[0].stress < sp.body.bleach_at as f32, "not bleaching: the loss alone");
        let want = -colony.cells[0].sym_c * 0.01 * 600.0 / 86400.0;
        let got = out.cells[0].d_sym;
        assert!(got < 0.0 && (got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
        // the lost symbionts become particles, as shed ones do
        assert!((out.d_pool[Field::PomC as usize] / -want - 1.0).abs() < 1e-12);
        assert_balanced(&out);
    }

    #[test]
    fn with_nutrients_the_symbionts_hold() {
        let (colony, sp) = one_patch();
        let mut fed = bare_water();
        fed.conc[Field::Tan as usize] = 1e-3;
        fed.conc[Field::Po4 as usize] = 1e-4;
        let out = run(&colony, &sp, &fed, no_expulsion());
        assert!(out.cells[0].d_sym >= 0.0, "{}", out.cells[0].d_sym);
        assert_balanced(&out);
    }

    #[test]
    fn a_patch_without_symbionts_loses_none() {
        let (mut colony, sp) = one_patch();
        colony.cells[0].sym_c = 0.0;
        let out = run(&colony, &sp, &bare_water(), no_expulsion());
        assert_eq!(out.cells[0].d_sym, 0.0);
        assert_balanced(&out);
        // nor does a colony that dies in this budget lose more than it has
        let (mut dying, sp) = one_patch();
        dying.cells[0].host_c *= 0.01;
        let out = run(&dying, &sp, &bare_water(), no_expulsion());
        assert!(out.died.is_some());
        assert_eq!(out.cells[0].d_sym, -dying.cells[0].sym_c);
        assert_balanced(&out);
    }

    #[test]
    fn the_daily_loss_never_takes_more_than_there_is() {
        let (colony, mut sp) = one_patch();
        sp.body.sym_loss = 1.0e6;
        sp.body.sym_remnant = 0.0;
        let out = run(&colony, &sp, &bare_water(), no_expulsion());
        assert_eq!(out.cells[0].d_sym, -colony.cells[0].sym_c);
        assert_balanced(&out);
    }

    #[test]
    fn a_remnant_of_symbionts_stays_whatever_is_lost() {
        let (mut colony, mut sp) = one_patch();
        sp.body.sym_loss = 1.0e6;
        let remnant = sp.body.sym_remnant * sp.body.sym_c_m2 * AREA;
        assert!(remnant > 0.0 && remnant < colony.cells[0].sym_c);
        let out = run(&colony, &sp, &bare_water(), no_expulsion());
        assert!(((colony.cells[0].sym_c + out.cells[0].d_sym) / remnant - 1.0).abs() < 1e-12);
        assert_balanced(&out);
        // a patch at or under the remnant loses nothing
        colony.cells[0].sym_c = 0.5 * remnant;
        let out = run(&colony, &sp, &bare_water(), no_expulsion());
        assert_eq!(out.cells[0].d_sym, 0.0);
    }

    #[test]
    fn a_reserve_over_its_limit_leaves_as_dissolved_carbon() {
        let (mut colony, sp) = one_patch();
        let tissue = colony.cells[0].host_c + colony.cells[0].sym_c;
        colony.reserve_c = 3.0 * sp.body.reserve_max * tissue;
        let out = run(&colony, &sp, &bare_water(), no_expulsion());
        let after = colony.reserve_c + out.d_reserve;
        assert!((after / (sp.body.reserve_max * tissue) - 1.0).abs() < 1e-9, "{after}");
        assert!(out.d_pool[Field::DomLC as usize] > 1.9 * sp.body.reserve_max * tissue);
        assert_balanced(&out);
        // under the limit nothing leaves that way
        colony.reserve_c = 0.5 * sp.body.reserve_max * tissue;
        let calm = run(&colony, &sp, &bare_water(), no_expulsion());
        assert!(calm.d_pool[Field::DomLC as usize] < 1e-3 * tissue);
    }

    #[test]
    fn outputs_at_zero_stop_feeding_mucus_and_expulsion() {
        let (mut colony, sp) = one_patch();
        colony.cells[0].ext = 0.0;
        let lit = env(20.0, 0.1);
        let out = run(&colony, &sp, &lit, [0.0; N_OUT]);
        assert_eq!(out.eaten_c, 0.0);
        assert_eq!(out.d_pool[Field::DomLC as usize], 0.0);
        // no particles but the day's loss of symbionts
        let lost = colony.cells[0].sym_c * sp.body.sym_loss * DT / 86400.0;
        assert!((out.d_pool[Field::PomC as usize] / lost - 1.0).abs() < 1e-12);
        assert!(out.cells[0].d_sym >= 0.0);
        // and at one they all happen
        let mut all = [0.0; N_OUT];
        for o in [COUT_FEED, COUT_MUCUS, COUT_EXPEL] {
            all[o] = 1.0;
        }
        let out = run(&colony, &sp, &lit, all);
        assert!(out.eaten_c > 0.0);
        assert!(out.d_pool[Field::DomLC as usize] > 0.0);
        // expelled: fewer symbionts than with the same feeding and mucus and no expulsion
        let mut kept = all;
        kept[COUT_EXPEL] = 0.0;
        assert!(out.cells[0].d_sym < run(&colony, &sp, &lit, kept).cells[0].d_sym, "expelled");
        // further out, the polyps catch more
        colony.cells[0].ext = 1.0;
        assert!(run(&colony, &sp, &lit, all).eaten_c > out.eaten_c);
    }

    #[test]
    fn a_colony_never_takes_more_than_its_share_of_its_demand() {
        let (colony, sp) = one_patch();
        let lit = env(20.0, 0.1);
        let p = params();
        let want = demand(&colony, &sp, std::slice::from_ref(&lit), &[NAIVE], DT, &p);
        let free = run(&colony, &sp, &lit, NAIVE);
        // (alkalinity is a signed balance, not a stock: nothing limits it)
        let stocks = || (0..N_FIELDS).filter(|f| *f != Field::Alk as usize);
        for f in stocks() {
            assert!(-free.d_pool[f] <= want.fields[f] * (1.0 + 1e-12) + 1e-300, "field {f}: {}", free.d_pool[f]);
        }
        assert!(free.eaten_c <= want.drift_c * (1.0 + 1e-12));
        let tight = Share { fields: [0.1; N_FIELDS], drift: 0.1 };
        let out = budget(&colony, &sp, std::slice::from_ref(&lit), &[NAIVE], &tight, DT, &p);
        for f in stocks() {
            assert!(-out.d_pool[f] <= 0.1 * want.fields[f] * (1.0 + 1e-12) + 1e-300, "field {f}");
        }
        assert!(out.eaten_c <= 0.1 * want.drift_c * (1.0 + 1e-12));
        assert_balanced(&out);
        // the shares of a crowd: a quarter of the water for all of them together
        let total = Demand { fields: [4.0; N_FIELDS], drift_c: 0.0 };
        let s = Share::of(&total, &[8.0; N_FIELDS], 0.0, 0.25);
        assert_eq!(s.fields, [0.5; N_FIELDS]);
        assert_eq!(s.drift, 1.0);
        assert_eq!(Share::of(&total, &[-1.0; N_FIELDS], 0.0, 0.25).fields, [0.0; N_FIELDS]);
    }

    #[test]
    fn a_patch_that_cannot_pay_starves_and_then_the_colony_dies() {
        let (mut colony, sp) = one_patch();
        colony.reserve_c = 0.0;
        let mut dark = env(0.0, 0.1);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            dark.conc[f as usize] = 0.0;
        }
        dark.drift_c = 0.0;
        let out = run(&colony, &sp, &dark, NAIVE);
        let b = &sp.body;
        let want = -colony.cells[0].host_c * b.starve_rate * DT / 86400.0;
        assert!((out.cells[0].d_host / want - 1.0).abs() < 1e-12, "{} vs {want}", out.cells[0].d_host);
        assert_eq!(out.burnt_c, 0.0);
        assert!(out.died.is_none());
        assert_balanced(&out);
        // with hardly any host tissue left, it dies and gives everything back
        colony.cells[0].host_c = 0.04 * b.host_c_m2 * AREA;
        colony.reserve_c = 1e-6;
        let out = run(&colony, &sp, &dark, NAIVE);
        assert!(out.died.is_some());
        assert_eq!(out.cells[0].d_host, -colony.cells[0].host_c);
        assert_eq!(out.cells[0].d_sym, -colony.cells[0].sym_c);
        assert!((out.d_reserve + colony.reserve_c).abs() < 1e-20);
        assert!(out.d_pool[Field::PomC as usize] > 0.0 && out.d_pool[Field::DomLC as usize] > 0.0);
        assert_balanced(&out);
    }

    #[test]
    fn a_full_reserve_rebuilds_thin_tissue() {
        let (mut colony, sp) = one_patch();
        colony.cells[0].host_c *= 0.5;
        colony.reserve_c = 10.0 * colony.cells[0].host_c;
        let out = run(&colony, &sp, &env(0.0, 0.1), NAIVE);
        assert!(out.cells[0].d_host > 0.0);
        // tissue comes with its nitrogen and phosphorus, from the food and the water
        let n_in =
            -(out.d_pool[Field::Tan as usize] + out.d_pool[Field::No3 as usize] + out.d_pool[Field::PomN as usize])
                + out.eaten_c * BIOMASS_N_PER_C;
        let tissue = out.cells[0].d_host + out.cells[0].d_sym;
        assert!((n_in / (tissue * BIOMASS_N_PER_C) - 1.0).abs() < 1e-9, "{n_in}");
        assert_balanced(&out);
        // a colony with a thin reserve does not build
        colony.reserve_c = 0.0;
        assert!(run(&colony, &sp, &env(0.0, 0.1), NAIVE).cells[0].d_host <= 0.0);
    }

    /// The tissue a colony of one patch gains in 200 coral steps in bright, moving water with
    /// food and nitrogen to spare and `po4` mol/m3 of phosphate. Its tissue starts at half and
    /// its reserve near its limit, so that it has room and carbon to grow.
    fn tissue_gained_at(mut colony: Colony, sp: &SpeciesDef, mut e: PatchEnv, po4: f64) -> f64 {
        e.light = [40.0; N_BANDS];
        e.flow_m_s = 0.1;
        e.conc[Field::Tan as usize] = 5e-3;
        e.conc[Field::No3 as usize] = 10e-3;
        e.conc[Field::Po4 as usize] = po4;
        colony.cells[0].host_c *= 0.5;
        colony.cells[0].sym_c *= 0.5;
        colony.reserve_c = 0.8 * sp.body.reserve_max * colony.tissue_c();
        let start = colony.tissue_c();
        for _ in 0..200 {
            let out = run(&colony, sp, &e, no_expulsion());
            assert!(out.died.is_none());
            assert_balanced(&out);
            let (cell, d) = (&mut colony.cells[0], &out.cells[0]);
            cell.host_c += d.d_host;
            cell.sym_c += d.d_sym;
            cell.stress = d.stress;
            cell.pigment = d.pigment;
            colony.reserve_c += out.d_reserve;
        }
        colony.tissue_c() - start
    }

    #[test]
    fn growth_at_0_3_umol_phosphate_is_at_least_four_fifths_of_full() {
        let (stony, pocillopora) = one_patch();
        let (soft, xenia, crown) = crown_patch(40.0, 0.1);
        for (colony, sp, e) in [(stony, pocillopora, env(40.0, 0.1)), (soft, xenia, crown)] {
            let low = tissue_gained_at(colony.clone(), &sp, e.clone(), 0.3e-3);
            let full = tissue_gained_at(colony, &sp, e, 2e-3);
            assert!(full > 0.0, "{}: no growth at 2 µmol/L", sp.name);
            assert!(low >= 0.8 * full, "{}: {low:e} at 0.3 µmol/L against {full:e} at 2", sp.name);
        }
    }

    #[test]
    fn calcification_moves_calcium_into_the_skeleton() {
        let (colony, sp) = one_patch();
        let st = sp.stony.clone().unwrap();
        let reef = PatchEnv { omega: 3.5, ..env(0.0, 0.1) };
        let without = run(&colony, &sp, &env(0.0, 0.1), NAIVE);
        let with = run(&colony, &sp, &reef, NAIVE);
        // in the dark: the dark share of calc_k x (omega - 1)^calc_n per m2 per day
        let g = st.calc_k * 2.5f64.powf(st.calc_n) * st.calc_dark * AREA * DT / 86400.0;
        assert!(g > 0.0);
        assert!((with.d_skeleton / g - 1.0).abs() < 1e-12, "{} vs {g}", with.d_skeleton);
        assert_eq!(without.d_skeleton, 0.0);
        let d = |f: Field| with.d_pool[f as usize] - without.d_pool[f as usize];
        let burnt = g * st.cost_calc_kj / BURN_KJ;
        assert!((d(Field::Ca) + g).abs() < 1e-12 * g, "one calcium per carbonate");
        assert!((d(Field::Alk) + 2.0 * g).abs() < 1e-9 * g, "two of alkalinity");
        assert!((d(Field::Dic) + g - burnt).abs() < 1e-9 * g, "one carbon, less what the burning gave off");
        assert!((with.burnt_c - without.burnt_c - burnt).abs() < 1e-9 * burnt, "at the species' cost");
        assert!((with.d_reserve - without.d_reserve + burnt).abs() < 1e-9 * burnt);
        assert_balanced(&with);
        // light raises it
        let lit = run(&colony, &sp, &PatchEnv { omega: 3.5, ..env(40.0, 0.1) }, NAIVE);
        let par = LightField::par(&[40.0; N_BANDS]);
        let factor = st.calc_dark + (1.0 - st.calc_dark) * par / (par + st.calc_light_half);
        assert!(
            (lit.d_skeleton / (g / st.calc_dark * factor) - 1.0).abs() < 1e-9,
            "{} {}",
            lit.d_skeleton,
            g / st.calc_dark * factor
        );
        assert_balanced(&lit);
        // under half the tissue, half the skeleton; under none, none; a soft coral lays none
        let mut thin = colony.clone();
        thin.cells[0].host_c *= 0.5;
        assert!((run(&thin, &sp, &reef, NAIVE).d_skeleton / g - 0.5).abs() < 1e-9);
        let xenia = built_in().remove(1);
        assert_eq!(run(&colony, &xenia, &reef, NAIVE).d_skeleton, 0.0);
        // the share of calcium granted bounds it, and the demand names it
        let asked = demand(&colony, &sp, std::slice::from_ref(&reef), &[NAIVE], DT, &params());
        assert!((asked.fields[Field::Ca as usize] / g - 1.0).abs() < 1e-12);
        let mut share = Share::all();
        share.fields[Field::Ca as usize] = 0.25;
        let part = budget(&colony, &sp, std::slice::from_ref(&reef), &[NAIVE], &share, DT, &params());
        assert!((part.d_skeleton / g - 0.25).abs() < 1e-9);
        assert_balanced(&part);
    }

    #[test]
    fn no_reserve_no_skeleton() {
        let (mut colony, sp) = one_patch();
        let st = sp.stony.clone().unwrap();
        let reef = PatchEnv { omega: 3.5, ..env(0.0, 0.1) };
        // without feeding, so that nothing comes in
        let mut quiet = NAIVE;
        quiet[COUT_FEED] = 0.0;
        let full = run(&colony, &sp, &reef, quiet).d_skeleton;
        // a reserve that pays the upkeep and half of the skeleton's cost: half the skeleton
        let upkeep = run(&colony, &sp, &env(0.0, 0.1), quiet).burnt_c;
        colony.reserve_c = upkeep + 0.5 * full * st.cost_calc_kj / BURN_KJ;
        let half = run(&colony, &sp, &reef, quiet);
        assert!((half.d_skeleton / full - 0.5).abs() < 1e-9, "{} of {full}", half.d_skeleton);
        assert!((colony.reserve_c + half.d_reserve).abs() < 1e-9 * colony.reserve_c, "the reserve is spent");
        assert_balanced(&half);
        // a reserve that cannot pay the upkeep: none, and the tissue starves instead
        colony.reserve_c = 0.5 * upkeep;
        let none = run(&colony, &sp, &reef, quiet);
        assert_eq!(none.d_skeleton, 0.0);
        assert!(none.cells[0].d_host < 0.0);
        assert_balanced(&none);
    }

    /// A xenia colony of one cell that carries a crown of four polyps on three cells, with
    /// the water it stands in: `par_per_band` of light and `flow` m/s.
    fn crown_patch(par_per_band: f32, flow: f64) -> (Colony, SpeciesDef, PatchEnv) {
        let sp = built_in().remove(1);
        let so = sp.soft.clone().unwrap();
        let (mut colony, _) = one_patch();
        colony.species = 1;
        colony.depth_m = 0.03;
        let crown = 4.0 * so.polyp_area_m2 / 3.0;
        let area = crate::config::FINE_M * 0.03 * sp.body.area_factor + crown;
        colony.cells[0].host_c = soft::cell_c(0.03, &so);
        colony.cells[0].sym_c = sp.body.sym_c_m2 * area;
        colony.cells[0].ext = 1.0;
        colony.reserve_c = 0.2 * colony.tissue_c();
        let e = PatchEnv { area_m2: area, crown_m2: crown, ..env(par_per_band, flow) };
        (colony, sp, e)
    }

    /// Rule 7b. A colony with room for tissue and nothing to build it from asks for the oxygen
    /// of its upkeep only.
    #[test]
    fn room_that_nothing_can_fill_asks_for_no_oxygen() {
        let (mut colony, sp, mut e) = crown_patch(0.0, 0.1);
        colony.reserve_c = sp.body.reserve_max * colony.tissue_c();
        // water without nitrogen in any form, and nothing to eat
        for f in [Field::Tan, Field::No3, Field::PomC, Field::PomN, Field::PomP] {
            e.conc[f as usize] = 0.0;
        }
        e.drift_c = 0.0;
        let out = run(&colony, &sp, &e, NAIVE);
        assert_eq!(out.cells[0].d_host, 0.0, "nothing is built without nitrogen");
        let asked = demand(&colony, &sp, std::slice::from_ref(&e), &[NAIVE], DT, &params());
        let o2 = asked.fields[Field::O2 as usize];
        assert!((o2 / out.burnt_c - 1.0).abs() < 1e-9, "asked {o2:e}, burnt {:e}", out.burnt_c);
        // with nitrogen, phosphorus and reserve in reach it asks for the building too, and gets it
        let fed = PatchEnv { area_m2: e.area_m2, crown_m2: e.crown_m2, ..env(0.0, 0.1) };
        let out = run(&colony, &sp, &fed, NAIVE);
        assert!(out.cells[0].d_host > 0.0);
        let asked = demand(&colony, &sp, std::slice::from_ref(&fed), &[NAIVE], DT, &params());
        assert!(asked.fields[Field::O2 as usize] >= out.burnt_c * (1.0 - 1e-12));
    }

    /// The finding of the full hatch of 2026-12-06: a Pocillopora with its polyps fully out,
    /// feeding, its reserve full, beside a xenia that has room to grow, in water that holds a
    /// hundred times the oxygen the two burn in a step. Its upkeep is paid and it lays down
    /// skeleton.
    #[test]
    fn a_pocillopora_fully_out_and_fed_lays_down_skeleton_beside_a_xenia_with_room() {
        let p = params();
        let (mut stony, pocillopora) = one_patch();
        stony.cells[0].ext = 1.0;
        stony.reserve_c = pocillopora.body.reserve_max * stony.tissue_c();
        let reef = PatchEnv { omega: 3.5, ..env(20.0, 0.2) };
        let mut out_and_feeding = NAIVE;
        out_and_feeding[COUT_FEED] = 1.0;
        let (mut soft, xenia, crown) = crown_patch(20.0, 0.2);
        soft.reserve_c = xenia.body.reserve_max * soft.tissue_c();
        let alone = [run(&stony, &pocillopora, &reef, out_and_feeding), run(&soft, &xenia, &crown, NAIVE)];
        assert!(alone[0].d_skeleton > 0.0);
        let asked = [
            demand(&stony, &pocillopora, std::slice::from_ref(&reef), &[out_and_feeding], DT, &p),
            demand(&soft, &xenia, std::slice::from_ref(&crown), &[NAIVE], DT, &p),
        ];
        let mut total = Demand { fields: [0.0; N_FIELDS], drift_c: 0.0 };
        for d in &asked {
            for f in 0..N_FIELDS {
                total.fields[f] += d.fields[f];
            }
            total.drift_c += d.drift_c;
        }
        // a pool with plenty of everything, and of oxygen a hundred times what the two burn
        let mut pool = [1.0; N_FIELDS];
        pool[Field::O2 as usize] = 100.0 * (alone[0].burnt_c + alone[1].burnt_c);
        let share = Share::of(&total, &pool, 1.0, p.coral.uptake_share);
        assert_eq!(share.fields[Field::O2 as usize], 1.0, "the oxygen is not short");
        let out = budget(&stony, &pocillopora, std::slice::from_ref(&reef), &[out_and_feeding], &share, DT, &p);
        assert!(out.d_skeleton > 0.0, "no skeleton laid down");
        assert!(out.cells[0].d_host >= 0.0, "its tissue starves beside a full reserve");
        assert_balanced(&out);
    }

    fn pulsing(level: f32) -> [f32; N_OUT] {
        let mut expr = NAIVE;
        expr[COUT_PULSE] = level;
        expr
    }

    #[test]
    fn pulsing_pays_in_still_bright_water() {
        // PAR 300 in water moving at 1 cm/s
        let (colony, sp, e) = crown_patch(20.0, 0.01);
        let still = run(&colony, &sp, &e, pulsing(0.0));
        let beating = run(&colony, &sp, &e, pulsing(1.0));
        assert_eq!((still.cells[0].pulse, beating.cells[0].pulse), (0.0, 1.0));
        assert!(beating.fixed_c > 1.5 * still.fixed_c, "{} vs {}", beating.fixed_c, still.fixed_c);
        let net = |o: &ColonyOut| o.fixed_c - o.burnt_c;
        assert!(net(&beating) > net(&still), "pulsing pays: {} vs {}", net(&beating), net(&still));
        assert_balanced(&still);
        assert_balanced(&beating);
        // half the beat: in between, or as much as the full beat where the light then limits
        let half = run(&colony, &sp, &e, pulsing(0.5));
        assert!(half.fixed_c > still.fixed_c && half.fixed_c <= beating.fixed_c);
        assert_eq!(half.cells[0].pulse, 0.5);
    }

    #[test]
    fn pulsing_costs_in_the_dark() {
        let (colony, sp, e) = crown_patch(0.0, 0.01);
        let so = sp.soft.clone().unwrap();
        let still = run(&colony, &sp, &e, pulsing(0.0));
        let beating = run(&colony, &sp, &e, pulsing(1.0));
        assert!(beating.d_reserve < still.d_reserve, "a smaller reserve");
        // by the species' cost on the crown's area
        let cost = so.pulse_cost * e.crown_m2 * DT;
        assert!((beating.burnt_c - still.burnt_c - cost).abs() < 1e-9 * cost);
        assert_balanced(&beating);
        // a cell without a crown does not pulse, whatever is asked
        let side = PatchEnv { crown_m2: 0.0, ..e.clone() };
        let out = run(&colony, &sp, &side, pulsing(1.0));
        assert_eq!(out.cells[0].pulse, 0.0);
        assert_eq!(out.burnt_c, run(&colony, &sp, &side, pulsing(0.0)).burnt_c);
        // nor does a stony coral
        let (stony, pocillopora) = one_patch();
        let crowned = PatchEnv { crown_m2: 1e-4, ..env(0.0, 0.01) };
        assert_eq!(run(&stony, &pocillopora, &crowned, pulsing(1.0)).cells[0].pulse, 0.0);
    }

    #[test]
    fn in_fast_water_pulsing_gains_nothing() {
        let (colony, sp, e) = crown_patch(20.0, 0.3);
        let still = run(&colony, &sp, &e, pulsing(0.0));
        let beating = run(&colony, &sp, &e, pulsing(1.0));
        assert!((beating.fixed_c / still.fixed_c - 1.0).abs() < 0.01, "{} vs {}", beating.fixed_c, still.fixed_c);
        assert!(beating.burnt_c > still.burnt_c, "and it still costs");
    }

    #[test]
    fn a_soft_corals_inner_cell_lives_on_the_colony() {
        // two cells of stalk: one at the surface, one inside
        let (mut colony, sp, e) = crown_patch(0.0, 0.1);
        let so = sp.soft.clone().unwrap();
        let mut inner = colony.cells[0].clone();
        inner.x = 1;
        inner.sym_c = 0.0;
        colony.cells.push(inner);
        let inside = PatchEnv { area_m2: 0.0, crown_m2: 0.0, ..e.clone() };
        let run2 = |c: &Colony| budget(c, &sp, &[e.clone(), inside.clone()], &[NAIVE; 2], &Share::all(), DT, &params());
        let alone = run(&colony, &sp, &e, NAIVE);
        let both = run2(&colony);
        // the inner cell's host tissue is kept alive: more is burnt, by its maintenance
        let keep = sp.body.maint_host * soft::cell_c(0.03, &so) * DT / 86400.0;
        assert!(
            (both.burnt_c - alone.burnt_c - keep).abs() < 1e-6 * keep,
            "{} vs {keep}",
            both.burnt_c - alone.burnt_c
        );
        assert_balanced(&both);
        // a thin inner cell is rebuilt from a full reserve, up to twice the margin above full
        colony.cells[1].host_c *= 0.5;
        colony.reserve_c = colony.tissue_c();
        let out = run2(&colony);
        assert!(out.cells[1].d_host > 0.0);
        assert_balanced(&out);
        colony.cells[0].host_c = (1.0 + 2.0 * so.grow_margin) * soft::cell_c(0.03, &so);
        colony.cells[1].host_c = colony.cells[0].host_c;
        let out = run2(&colony);
        assert_eq!((out.cells[0].d_host, out.cells[1].d_host), (0.0, 0.0), "no thicker than that");
        // a starving colony loses tissue inside as well, and dies of too little of it
        colony.reserve_c = 0.0;
        let out = run2(&colony);
        assert!(out.cells[1].d_host < 0.0);
        colony.cells[0].host_c = 0.01 * soft::cell_c(0.03, &so);
        colony.cells[1].host_c = colony.cells[0].host_c;
        let out = run2(&colony);
        assert!(out.died.is_some());
        assert_balanced(&out);
    }

    #[test]
    fn every_budget_balances() {
        let species = built_in();
        let p = params();
        for i in 0..2000u64 {
            let r = |k: u64| unit(hash64(77, i, k, 0));
            let sp = &species[(i % 2) as usize];
            let (mut colony, _) = one_patch();
            colony.form = 0;
            let n = 1 + (i % 3) as usize;
            colony.cells = (0..n)
                .map(|j| {
                    let rr = |k: u64| unit(hash64(78, i, k, j as u64));
                    let mut c =
                        cell(j, 0, rr(0) * 2.0 * sp.body.host_c_m2 * AREA, rr(1) * 3.0 * sp.body.sym_c_m2 * AREA);
                    c.ext = rr(2) as f32;
                    c.stress = rr(3) as f32;
                    c
                })
                .collect();
            colony.reserve_c = r(0) * r(0) * 1e-3;
            let envs: Vec<PatchEnv> = (0..n)
                .map(|j| {
                    let rr = |k: u64| unit(hash64(79, i, k, j as u64));
                    let mut e = env((rr(0) * rr(0) * 400.0) as f32, rr(1) * 0.3);
                    for f in 0..N_FIELDS {
                        e.conc[f] *= 2.0 * r(10 + f as u64);
                    }
                    e.drift_c = r(40) * 0.02;
                    e.temp_c = 20.0 + 14.0 * r(41);
                    e.omega = 5.0 * r(42);
                    // every third cell touches no water
                    e.area_m2 = if j == 2 { 0.0 } else { AREA * (0.5 + rr(2)) };
                    e.crown_m2 = if j == 0 { 0.5 * e.area_m2 } else { 0.0 };
                    e
                })
                .collect();
            let expr: Vec<[f32; N_OUT]> =
                (0..n).map(|j| std::array::from_fn(|o| unit(hash64(80, i, o as u64, j as u64)) as f32)).collect();
            let share = Share { fields: std::array::from_fn(|f| r(50 + f as u64)), drift: r(90) };
            let out = budget(&colony, sp, &envs, &expr, &share, DT, &p);
            assert_balanced(&out);
            let want = demand(&colony, sp, &envs, &expr, DT, &p);
            for f in (0..N_FIELDS).filter(|f| *f != Field::Alk as usize) {
                assert!(
                    -out.d_pool[f] <= share.fields[f] * want.fields[f] * (1.0 + 1e-9) + 1e-300,
                    "case {i}, field {f}"
                );
            }
            assert!(out.cells.iter().zip(&colony.cells).all(|(o, c)| c.host_c + o.d_host >= -1e-18));
            assert!(out.cells.iter().zip(&colony.cells).all(|(o, c)| c.sym_c + o.d_sym >= -1e-18));
            assert!(colony.reserve_c + out.d_reserve >= -1e-18, "case {i}: the reserve is overdrawn");
            assert!(out.d_pool.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn attack_costs_only_with_a_victim_in_reach() {
        let (colony, sp) = one_patch();
        let dark = env(0.0, 0.1);
        let mut attacking = NAIVE;
        attacking[COUT_ATTACK] = 0.75;
        let rest = run(&colony, &sp, &dark, NAIVE);
        // no victim in reach: attacking costs nothing
        let alone = run(&colony, &sp, &dark, attacking);
        assert_eq!(alone.burnt_c, rest.burnt_c);
        // a victim in reach: the cost by hand
        let near = PatchEnv { in_reach: true, ..dark.clone() };
        let out = run(&colony, &sp, &near, attacking);
        let want = sp.body.attack_cost * 0.75 * AREA * DT;
        assert!(want > 0.0);
        assert!(((out.burnt_c - rest.burnt_c) / want - 1.0).abs() < 1e-9, "{} vs {want}", out.burnt_c - rest.burnt_c);
        assert!(out.d_reserve < rest.d_reserve);
        assert_balanced(&out);
        // in reach but not attacking: nothing
        let mut calm = NAIVE;
        calm[COUT_ATTACK] = 0.0;
        assert_eq!(run(&colony, &sp, &near, calm).burnt_c, run(&colony, &sp, &dark, calm).burnt_c);
    }

    #[test]
    fn coral_calcification_respects_alk_demand_and_never_drives_alk_negative() {
        let (colony, sp) = one_patch();
        let mut lit = env(200.0, 0.1);
        lit.omega = 3.5;
        let p = Params::default_params();
        let pre = prepare(&colony, &sp, &[lit.clone()], &[NAIVE], DT, &p);
        assert!(pre.bound.fields[Field::Ca as usize] > 0.0);
        assert!(
            (pre.bound.fields[Field::Alk as usize] - 2.0 * pre.bound.fields[Field::Ca as usize]).abs() < 1e-18,
            "Alk demand must be 2x Ca demand, got {}",
            pre.bound.fields[Field::Alk as usize]
        );
        let mut share = Share::all();
        share.fields[Field::Alk as usize] = 0.0;
        let out = budget(&colony, &sp, &[lit], &[NAIVE], &share, DT, &p);
        assert_eq!(out.d_skeleton, 0.0, "zero Alk share must stop calcification");
    }

    #[test]
    fn retracted_xenia_does_not_stir_water_or_pay_full_pulse_cost() {
        let sp = &built_in()[1];
        let (mut colony, _) = one_patch();
        colony.species = 1;
        colony.cells[0] = cell(5, 5, 1e-3, 1e-5);
        colony.reserve_c = 1e-3;
        let mut e = env(0.0, 0.1);
        e.area_m2 = AREA + 8e-4;
        e.crown_m2 = 8e-4;
        let mut pulsing = NAIVE;
        pulsing[COUT_PULSE] = 1.0;
        colony.cells[0].ext = 1.0;
        let extended = run(&colony, sp, &e, pulsing);
        colony.cells[0].ext = 0.0;
        let retracted = run(&colony, sp, &e, pulsing);
        let mut quiet = pulsing;
        quiet[COUT_PULSE] = 0.0;
        let retr_quiet = run(&colony, sp, &e, quiet);
        let cost_ext = extended.burnt_c - run(&colony, sp, &e, quiet).burnt_c;
        let cost_retr = retracted.burnt_c - retr_quiet.burnt_c;
        assert!(cost_retr < 0.5 * cost_ext, "retracted pulse cost {cost_retr} should scale down vs extended {cost_ext}");
    }

    #[test]
    fn xenia_crown_light_interception_is_capped_at_column_horizontal_area() {
        let sp = &built_in()[1];
        let (mut colony, _) = one_patch();
        colony.species = 1;
        colony.cells[0] = cell(5, 5, 1e-3, 1e-4);
        colony.cells[0].ext = 1.0;
        let mut e = env(100.0, 0.1);
        e.area_m2 = 1.35e-4 + 8e-4;
        e.crown_m2 = 8e-4;
        let p = Params::default_params();
        let pre = prepare(&colony, sp, &[e.clone()], &[NAIVE], DT, &p);
        let col_area = crate::config::FINE_M * colony.depth_m; // 9e-5 m2
        let incident_photons = LightField::par(&e.light) * (2.0 * col_area) * DT * 1e-6;
        assert!(
            pre.patches[0].absorbed <= incident_photons * (1.0 + 1e-9),
            "absorbed {} exceeds capped canopy incident photons {}",
            pre.patches[0].absorbed,
            incident_photons
        );
    }

    #[test]
    fn corals_suffer_cold_stress_below_temp_min_and_symbionts_scale_with_q10() {
        let (colony, sp) = one_patch();
        let mut cold = env(200.0, 0.1);
        cold.temp_c = 12.0; // below temp_min (18 C)
        let out_cold = run(&colony, &sp, &cold, NAIVE);
        assert!(out_cold.cells[0].stress > 0.0, "cold water should induce coral stress");
        let warm = env(200.0, 0.1);
        let p = Params::default_params();
        let mut dark_warm = warm.clone();
        dark_warm.light = [0.0; N_BANDS];
        let mut dark_cold = dark_warm.clone();
        dark_cold.temp_c = 15.0;
        let mut sym_only = colony.clone();
        sym_only.cells[0].host_c = 0.0;
        let pre_w = prepare(&sym_only, &sp, &[dark_warm], &[NAIVE], DT, &p);
        let pre_c = prepare(&sym_only, &sp, &[dark_cold], &[NAIVE], DT, &p);
        assert!(pre_c.upkeep < pre_w.upkeep, "symbiont maintenance must scale down in cold water");
    }
}
