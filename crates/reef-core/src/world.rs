//! The world: all state of one tank, and the step that advances it by ten seconds.
//!
//! The step is repeatable: the same world gives the same next world whatever the number of
//! threads. Parallel work is split into fixed blocks of porous slots, each block is computed
//! from the state at the start of the step, and the results are applied in block order.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::animal::Animals;
use crate::config::STEPS_PER_DAY;
use crate::config::{
    BACK_SHARE, CELL_M, ConfigError, DT_S, FINE, FRONT_SHARE, HEIGHT_CELLS, HEIGHT_FINE, Layer, ROCK_SHARE, WorldConfig,
};
use crate::coral::body::{COR_EVERY, ColonyOut, Demand, PatchEnv, Share, budget, demand};
use crate::coral::brain::{COUT_ATTACK, Contact};
use crate::coral::skeleton::{GROW_EVERY, grow};
use crate::coral::soft::{Reshaped, crown_areas, reshape};
use crate::coral::{Colony, Corals, Fine, touches_water};
use crate::current::{BACK_SLABS, Current, FRONT_SLABS, ROCK_SLABS};
use crate::dynamics::{
    Event, attach_detach_with, creep_pairs, enforce_limits, mutate, refresh_active, spread, surface_slots_open,
};
use crate::equipment::{
    BrainChoice, Command, CommandError, Equipment, Feeder, WaterChanger, feed, run_devices, validate, water_change,
};
use crate::faces::FaceShares;
use crate::fields::{Field, N_DISSOLVED, N_FIELDS, PoreFields, Volumes};
use crate::flow::{Flow, default_pumps};
use crate::grid::{CellKind, Grid};
use crate::inventory::{
    BIOMASS_N_PER_C, BIOMASS_P_PER_C, Elements, Ledger, amounts_elements, biomass_elements, field_elements,
};
use crate::layout::{Rockwork, front_bed, generate_layout_with};
use crate::light::{
    DirectShares, FineOf, LightField, Moonlight, N_BANDS, TankClock, coarse_profile, light_from_profile,
    light_from_shares, row_profile_under,
};
use crate::metabolism::{Bounds, CellEnv, Rates, bound_from, budget_from, rates};
use crate::net::{BLOCK, IN_OWN, N_IN, N_OUT, Net, OUT_ATTACH, inputs, own_density_input, shared_inputs};
use crate::params::Params;
use crate::plume::{ColonyPlace, Geometry, N_PLUME, Plume, PlumeDay, compute_plume, over_pool};
use crate::pool::{gas_exchange, initial_pool};
use crate::strain::{Ability, Registry, Strain, pigment_absorption, place_live_rock, seed_registry};
use crate::transport::{
    diffuse_with, exchange_with_plume, hydrolyse, landing_sites_open, lift_sites, lift_with, mix_particles_with,
    pore_pairs_open, sand_mix_pairs, settle_with, surface_contacts_open, trap_with,
};

/// Light is recomputed every minute of tank time.
pub(crate) const LIGHT_EVERY: u64 = 6;
/// The last step of a tank day, on which dead skeleton becomes rock, the corals' totals of the
/// day are set aside, and the water's state is taken for the day's solve of its flow.
pub const FLOW_AT: u64 = STEPS_PER_DAY - 1;
/// The films inside the rock run their metabolism once a minute, in one step of a minute, on
/// the steps where `step % INSIDE_EVERY == INSIDE_EVERY - 1`; films on surfaces and in sand
/// run every step. An inside exchanges matter only with its own surface, at about 3.4 per day
/// (`transport::pore_pairs`): a time of about 7 hours, so a minute is far below anything that
/// changes what the films inside find. Transport, the trap of particles and hydrolysis still
/// run every step. The phase follows from the step counter alone, so a world saved at any
/// step continues as an unbroken run does.
const INSIDE_EVERY: u64 = 6;
/// Films creep, and the map of where each strain lives is refreshed, every ten minutes.
const CREEP_EVERY: u64 = 60;
/// Mutation and the limits on strains are handled every hour.
const MUTATE_EVERY: u64 = 360;
// Mutation and culling change the list of strains, and the cached wish of each strain to stay
// attached is kept by position in that list and cleared only on a creep step (as `active` is
// refreshed only then). Every mutation step must therefore also be a creep step, or a strain
// born and another culled in the same hour would inherit each other's cached rows.
const _: () = assert!(MUTATE_EVERY.is_multiple_of(CREEP_EVERY));
// The insides' step must fall on every creep step (and with it on every mutation step): films
// creep between a surface and its inside from the state the insides' minute has left, the map
// of who lives where is refreshed after it, and the growth counted for mutation up to that
// step then holds the insides' whole minutes and no part of one.
const _: () = assert!(CREEP_EVERY.is_multiple_of(INSIDE_EVERY));

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    /// Steps since creation; one step is ten seconds of tank time.
    pub step: u64,
    pub clock: TankClock,
    /// The slice: the rock layer's cells.
    pub grid: Grid,
    /// The front layer's cells: a sand bed under open water (`layout::front_bed`). Its slots
    /// follow the slice's in every vector indexed by slot.
    pub front: Grid,
    /// The current, in three dimensions: solved when the tank is created or carried over, and
    /// again from a snapshot taken at the end of every tank day (`FLOW_AT`) that takes effect
    /// `hydro.apply_after_steps` later (`crate::hydro`), with the corals in it as they stood
    /// at the snapshot. Saved.
    pub current: Current,
    /// The day's solve of the water between its snapshot and the step its field applies at.
    /// Saved settled (`hydro::pending_serde`).
    #[serde(with = "crate::hydro::pending_serde")]
    pub pending_flow: Option<crate::hydro::PendingFlow>,
    /// Amounts in the open water, mol.
    pub pool: [f64; N_FIELDS],
    /// Amounts in the pore water of rock and sand, mol.
    pub pore: PoreFields,
    pub temp_c: f64,
    /// Water level relative to full.
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    /// The light in the slice, on the fine grid (cells of 3 mm). Not saved: it follows from
    /// `light_profile` and the shapes (`light::light_from_profile`), and `from_bytes` rebuilds
    /// it.
    #[serde(skip)]
    pub light: LightField,
    /// The light in the front layer, on the fine grid, computed with `light`: its beams stop
    /// at the front bed. Not saved either.
    #[serde(skip)]
    pub light_front: LightField,
    /// How much light the front face of each rock cell of the slice receives, as a share of
    /// its row's unshadowed light (`faces::FaceShares`). Not saved: it follows from the
    /// rock, and is computed anew when the tank is made or loaded and when the slice gains
    /// rock.
    #[serde(skip)]
    pub faces: FaceShares,
    /// The direct light's share at every fine cell of the slice and of the front layer
    /// (`light::DirectShares`). Not saved: it follows from the shapes, and is traced anew
    /// whenever they differ from those it was traced for.
    #[serde(skip)]
    pub(crate) direct: [DirectShares; 2],
    /// Counts how often the light of the layers was computed since the world was made or
    /// loaded, so that whoever shows it can tell a new light from the old without comparing
    /// it. Not saved.
    #[serde(skip)]
    pub light_epoch: u64,
    /// Counts the times the glass's films were changed at once (a wipe) since the world was
    /// made or loaded, so that whoever shows the glass can show it anew. Not saved.
    #[serde(skip)]
    pub glass_epoch: u64,
    /// The unshadowed light of each fine row (`light::row_profile`), from the lamp and the
    /// open water the light was last computed with: the light of the back layer's water at
    /// that depth. Saved with the world so that a reloaded world continues exactly.
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    /// Biomass each strain built since mutation was last handled.
    pub(crate) growth_c: Vec<f64>,
    /// Each strain's largest growth in one place in ten seconds since then, and where (`None` =
    /// open water). A rock inside's growth over its minute counts as a sixth per ten seconds.
    pub(crate) best_amount: Vec<f64>,
    pub(crate) best_slot: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    /// The corals: species, colonies, and where they stand in each layer's water.
    pub corals: Corals,
    /// The animals (stage 3): every one an individual, in booking order.
    pub animals: Animals,
    /// Whether the corals' plumes are worked out: on for an aquarium, off for the hatchery's
    /// side worlds (spec 4.5 of the completion of stage 2).
    pub plumes: bool,
    /// The corals' plumes, laid over the open water where corals and films meet it: worked
    /// out at the end of every tank day in which a living colony stands (`crate::plume`), and
    /// held for the next day; nothing before the first such day.
    pub plume: Plume,
    /// What every colony exchanged with the water so far today, for the plumes.
    pub(crate) plume_day: PlumeDay,
    /// The feeding ring and the food in the water. Format 29.
    pub food: crate::food::Food,
    /// The key holder before the glass, as last told (`Command::Presence`). The last saved field. Format 30.
    pub keeper: Option<crate::animal::keeper::Keeper>,
    /// Values derived from the state above; rebuilt whenever missing.
    #[serde(skip)]
    pub(crate) cache: Option<Box<Cache>>,
}

/// Where a slot lies, with its number there (`World::slot_place`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotPlace {
    /// A slot of the rock layer's grid.
    Rock(usize),
    /// A slot of the front layer's grid.
    Front(usize),
    /// A tile of the film on the front glass.
    Glass(usize),
}

/// What `colony_current` reads for every colony: each layer's filled cells.
struct CurrentTables {
    filled: [Vec<bool>; 2],
}

impl CurrentTables {
    fn new(w: &World) -> CurrentTables {
        CurrentTables { filled: [w.filled(Layer::Rock), w.filled(Layer::Front)] }
    }
}

/// What one coral patch senses and answers (`World::colony_views`).
#[derive(Clone, Debug, PartialEq)]
pub struct PatchView {
    /// The light on the patch's face, µmol photons per m² per s per band.
    pub light: [f32; N_BANDS],
    pub inputs: [f32; N_IN],
    pub outputs: [f32; N_OUT],
}

/// The open water's concentrations (mol per m³), its drifting microbes (mol C per m³) and
/// its temperature, to hold a side world at.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldWater {
    pub conc: [f64; N_FIELDS],
    pub drift_c: f64,
    pub temp_c: f64,
    /// The animals the corals catch, as mol C per m³ of the water at their polyps
    /// (`World::coral_prey_c_m3`); 0 for a side world without prey.
    pub prey_c: f64,
}

/// What the corals' patches met in a step and what their networks answered, per colony
/// (empty for a dead one) and cell.
pub(crate) struct Sensed {
    envs: Vec<Vec<PatchEnv>>,
    exprs: Vec<Vec<[f32; N_OUT]>>,
}

/// A slot where hidden swarm animals may live in a pool (`animal::pool`): its layer, whether it
/// is a face slot, the fine cells where an animal stands on it (none for a pool whose surface
/// was overgrown, and none for a burrow site), and whether it is a burrow site: a rock or sand
/// slot no animal stands beside, reached only by a burrowing species (`species::Reach::Burrow`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PoolSite {
    pub slot: u32,
    pub layer: crate::animal::Layer3,
    pub face: bool,
    pub cells: Vec<(u16, u16)>,
    pub burrow: bool,
}

#[derive(Clone)]
pub(crate) struct Cache {
    /// The pool sites in slot order, and the neighbouring sites hidden animals crawl between,
    /// as slot pairs (`World::pool_sites`).
    pub(crate) pool_sites: Vec<PoolSite>,
    /// The holes in the rock, in slot order (`World::rock_holes`).
    pub(crate) rock_holes: Vec<crate::rock_holes::RockHole>,
    pub(crate) pool_pairs: Vec<(u32, u32)>,
    /// The pairs only burrowing species crawl along besides `pool_pairs`: neighbouring rock and
    /// sand slots, each rock slot with its inside, the face with its inside, and the insides of
    /// neighbouring rock cells, each within its layer (`World::pool_sites`).
    pub(crate) burrow_pairs: Vec<(u32, u32)>,
    pub(crate) vol: Volumes,
    full_pool_m3: f64,
    pairs: Vec<(u32, u32)>,
    /// Layout-only geometry of transport and settling. `diffusion` holds the in-plane pairs
    /// and then each rock's (surface, inside) pair; `mix` the sand pairs particles mix over.
    diffusion: Vec<(u32, u32, f64)>,
    contacts: Vec<(u32, f64)>,
    /// What the films of each contact meet of the plumes (`World::film_excess`), in the
    /// order of `contacts`; empty while there is no plume.
    contact_excess: Vec<[f64; N_PLUME]>,
    landing: Vec<(u32, f64)>,
    /// Where strong water lifts settled particles, with the share per step (`lift_sites`).
    lifting: Vec<(u32, f64)>,
    mix: Vec<(u32, u32, f64)>,
    surface: Vec<(usize, f64)>,
    /// (back, inside) and (face, inside) of every rock cell with their conductances, for the
    /// creep of films between them (`dynamics::creep_pairs`).
    creep_inside: Vec<(u32, u32, f64)>,
    /// Light reaching the films of every slot (`LightField::at_surface` on the layers' light
    /// on the environment's cells).
    slot_light: Vec<[f32; N_BANDS]>,
    slot_par: Vec<f64>,
    pool_light: [f32; N_BANDS],
    /// Light reaching the tissue of every cell of every colony (`World::face_light`).
    face_light: Vec<Vec<[f32; N_BANDS]>>,
    /// Whether another colony stands within reach of each cell of each colony (`Corals::foreign`).
    foreign: Vec<Vec<f32>>,
    /// The patches with a patch of another colony in their reach (`Corals::contacts`).
    coral_contacts: Vec<Contact>,
    /// True when `light` was computed with the lamp fully off.
    dark: bool,
    /// False when the light of the slots and of the open water is older than `light`.
    films_lit: bool,
    /// Per strain and slot: the wish to stay attached, NaN where not evaluated.
    pub(crate) attach_slot: Vec<Vec<f32>>,
}

/// A strain present in one place.
struct Present {
    local: usize,
    idx: usize,
    bio: f64,
    si: f64,
    expr: [f32; N_OUT],
}

struct PlaceResult {
    d_bio: f64,
    d_si: f64,
    new_c: f64,
}

/// What one block of slots worked out for one strain.
struct StrainOut {
    idx: usize,
    d_bio: Vec<f64>,
    d_si: Vec<f64>,
    attach: Vec<f32>,
    new_c: f64,
    best: (f64, usize),
}

/// What the networks of one block of slots sense; see `World::block_sense`.
struct BlockSense {
    conc: Vec<[f64; N_FIELDS]>,
    total: Vec<f64>,
    /// Inputs by input and slot; the own-density row is filled per strain.
    x: Box<[[f32; BLOCK]; N_IN]>,
}

/// What a strain's network says where it lives; see `World::strain_outputs`.
#[derive(Clone, Debug, PartialEq)]
pub struct StrainOutputs {
    /// In the open water.
    pub pool: [f32; N_OUT],
    /// In every slot where it lives, by slot, in slot order.
    pub slots: Vec<(usize, [f32; N_OUT])>,
}

struct BlockOut {
    d_field: Vec<[f64; N_FIELDS]>,
    d_h2o: f64,
    per_strain: Vec<StrainOut>,
}

/// One place with every strain present in it: they compete for what is there, then each
/// gets its budget for a step of `dt_s` seconds. Returns the change of the water and of the
/// water-molecule ledger.
#[allow(clippy::too_many_arguments)]
fn place(
    strains: &[Strain],
    absorption: &[[f32; N_BANDS]],
    p: &Params,
    mut env: CellEnv,
    available: &[f64; N_FIELDS],
    present: &[Present],
    dt_s: f64,
    rates_buf: &mut Vec<(Rates, Bounds)>,
    results: &mut Vec<PlaceResult>,
) -> ([f64; N_FIELDS], f64) {
    let is_grazer = |idx: usize| strains[idx].has(Ability::Graze);
    let prey: f64 = present.iter().filter(|pr| !is_grazer(pr.idx)).map(|pr| pr.bio).sum();
    // In a film, the firmer a strain holds on, the less of it grazers can pick off.
    let grip = env.grip;
    let exposed_of = |pr: &Present| pr.bio * (1.0 - grip * (pr.expr[OUT_ATTACH] as f64).clamp(0.0, 1.0));
    let exposed: f64 = present.iter().filter(|pr| !is_grazer(pr.idx)).map(exposed_of).sum();
    // And grazers reach only what stands out of the film's shelter.
    let edible = if prey > 0.0 { (prey - env.sheltered_c).max(0.0) * exposed / prey } else { 0.0 };
    env.prey_c = edible;

    // First pass: what everyone would take at most.
    rates_buf.clear();
    let mut demand = [0.0; N_FIELDS];
    let mut prey_demand = 0.0;
    for pr in present {
        let s = &strains[pr.idx];
        let r = rates(s.abilities, &absorption[pr.idx], &pr.expr, pr.bio, &env, dt_s, p);
        let bound = bound_from(&r, s.abilities, &env, p);
        for f in 0..N_FIELDS {
            demand[f] += bound.energy[f] + bound.nutrient[f];
        }
        prey_demand += r.prey();
        rates_buf.push((r, bound));
    }
    // No more than half of anything may be taken in one step, however long the step is.
    let mut share = [1.0f64; N_FIELDS];
    for f in 0..N_FIELDS {
        if demand[f] > 0.0 {
            share[f] = (0.5 * available[f].max(0.0) / demand[f]).min(1.0);
        }
    }
    let prey_share = if prey_demand > 0.0 { (0.5 * edible / prey_demand).min(1.0) } else { 1.0 };

    // Second pass: budgets at the share each strain gets. Scarce food or oxygen scales the
    // whole budget; a scarce nutrient taken only for growth scales the growth alone.
    results.clear();
    let mut d_field = [0.0; N_FIELDS];
    let (mut h2o, mut eaten) = (0.0, 0.0);
    for (pr, (r, bound)) in present.iter().zip(rates_buf.iter()) {
        let mut scale = 1.0f64;
        for f in 0..N_FIELDS {
            if bound.energy[f] > 0.0 {
                scale = scale.min(share[f]);
            }
        }
        if r.prey() > 0.0 {
            scale = scale.min(prey_share);
        }
        let b = budget_from(r, strains[pr.idx].abilities, pr.bio, pr.si, &env, scale, &share, dt_s, p);
        for f in 0..N_FIELDS {
            d_field[f] += b.d_field[f];
        }
        h2o += b.d_h2o;
        eaten += b.prey_eaten_c;
        results.push(PlaceResult { d_bio: b.d_biomass_c, d_si: b.d_biomass_si, new_c: b.new_c });
    }
    // What grazers ate comes out of the others, in proportion to what each exposes; any
    // frustule silica carried by grazed diatoms is released into particulate `Opal`.
    if eaten > 0.0 && exposed > 0.0 {
        for (pr, res) in present.iter().zip(results.iter_mut()) {
            if !is_grazer(pr.idx) {
                let lost_c = eaten * exposed_of(pr) / exposed;
                res.d_bio -= lost_c;
                if pr.bio > 0.0 && pr.si > 0.0 {
                    let rem_si = (pr.si + res.d_si).max(0.0);
                    let lost_si = (pr.si * (lost_c / pr.bio)).min(rem_si);
                    res.d_si -= lost_si;
                    d_field[Field::Opal as usize] += lost_si;
                }
            }
        }
    }
    // Ensure no frustule silica is left orphaned on a strain whose biomass reached zero.
    for (pr, res) in present.iter().zip(results.iter_mut()) {
        if pr.bio + res.d_bio <= 0.0 {
            let rem_si = pr.si + res.d_si;
            if rem_si > 0.0 {
                res.d_si -= rem_si;
                d_field[Field::Opal as usize] += rem_si;
            }
        }
    }
    (d_field, h2o)
}

/// Applies animal grazing changes to microbial strains, releasing proportional diatom
/// frustule silica into `Field::Opal` at the grazed slot or open water.
fn apply_animal_strains(
    reg: &mut Registry,
    pore: &mut PoreFields,
    pool: &mut [f64; N_FIELDS],
    d_strains: &[(usize, Option<usize>, f64)],
) {
    for &(strain, slot, c) in d_strains {
        let s = &mut reg.strains[strain];
        if c < 0.0 {
            let (_, si) = match slot {
                Some(slot) => s.take_pore_c(slot, -c),
                None => s.take_pool_c(-c),
            };
            if si > 0.0 {
                match slot {
                    Some(slot) => pore.f[Field::Opal as usize][slot] += si,
                    None => pool[Field::Opal as usize] += si,
                }
            }
        } else if c > 0.0 {
            match slot {
                Some(slot) => s.pore_c[slot] += c,
                None => s.pool_c += c,
            }
        }
    }
}

/// The aragonite saturation of the open water, and how it changes per mol per m³ more of
/// inorganic carbon, alkalinity and calcium (its slope there).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Saturation {
    pub open: f64,
    pub per: [f64; 3],
}

impl Saturation {
    /// The saturation of water `conc` that differs a little from the open water `open`.
    fn with(&self, open: &[f64; N_FIELDS], conc: &[f64; N_FIELDS]) -> f64 {
        let of = [Field::Dic as usize, Field::Alk as usize, Field::Ca as usize];
        (self.open + (0..3).map(|k| self.per[k] * (conc[of[k]] - open[of[k]])).sum::<f64>()).max(0.0)
    }
}

/// Whether the live rock of a new tank of `seed` brings a young forager of species `species`,
/// whose chance is `chance` (`World::seed_rock_trochus`): the generator that drew yes, to draw
/// the rest of the animal from, or `None`.
fn rock_brings_forager(seed: u64, species: usize, chance: f64) -> Option<crate::rng::Rng> {
    const SALT_ROCK_FORAGER: u64 = 0xA41D_0002;
    let mut rng = crate::rng::Rng::new(seed ^ SALT_ROCK_FORAGER, 0, species as u64);
    (rng.unit() < chance).then_some(rng)
}

impl World {
    /// A new tank: generated live rock and bare sand, clean saltwater, the seed strains
    /// drifting in it.
    /// `start_unix_s` is the real time of step 0.
    pub fn create(cfg: WorldConfig, params: Params, start_unix_s: i64) -> Result<World, ConfigError> {
        let rocks = Rockwork::for_length(cfg.length_cells);
        World::create_with(cfg, &rocks, params, start_unix_s)
    }

    /// A new tank as `create` makes it, with the rock `rocks` instead of what its length gets.
    pub fn create_with(
        cfg: WorldConfig,
        rocks: &Rockwork,
        params: Params,
        start_unix_s: i64,
    ) -> Result<World, ConfigError> {
        let mut w = World::unseeded(cfg, rocks, params, start_unix_s)?;
        w.seed_swarms();
        w.seed_rock_trochus();
        let brings = w.corals.species.iter().find_map(|s| s.anemone.as_ref()).map_or(0.0, |an| an.rock_brings);
        w.seed_rock_polyps(brings as usize, false);
        w.seed_rock_crabs();
        Ok(w)
    }

    /// A new tank as `create` makes it, but its live rock brings no forager
    /// (`seed_rock_trochus`, `seed_rock_crabs`) and no polyp (`seed_rock_polyps`), and the dead material that would
    /// have paid for a forager stays in the rock: for the corals' hatchery side worlds, which hold no animal until the corals'
    /// re-hatch with the cast.
    pub fn create_without_rock_foragers(cfg: WorldConfig, params: Params, start_unix_s: i64) -> Result<World, ConfigError> {
        let rocks = Rockwork::for_length(cfg.length_cells);
        let mut w = World::unseeded(cfg, &rocks, params, start_unix_s)?;
        w.seed_swarms();
        Ok(w)
    }

    /// A new tank as `create` makes it, but its live rock brings no polyp
    /// (`seed_rock_polyps`) and no crab (`seed_rock_crabs`): the small worlds of the unit tests (`testutil::small_world` and the
    /// `reef` crate's), which look at one thing at a time, as their parameters bring no
    /// copepods (`testutil::no_copepods`). Not for a keeper's tank.
    pub fn create_without_rock_polyps(cfg: WorldConfig, params: Params, start_unix_s: i64) -> Result<World, ConfigError> {
        let rocks = Rockwork::for_length(cfg.length_cells);
        let mut w = World::unseeded(cfg, &rocks, params, start_unix_s)?;
        w.seed_swarms();
        w.seed_rock_trochus();
        Ok(w)
    }

    /// A new tank as `create_with` makes it before its live rock's animals are put in.
    fn unseeded(cfg: WorldConfig, rocks: &Rockwork, params: Params, start_unix_s: i64) -> Result<World, ConfigError> {
        cfg.validate()?;
        rocks.validate().map_err(ConfigError::Rock)?;
        params.validate().map_err(ConfigError::Params)?;
        let grid = generate_layout_with(&cfg, rocks);
        let front = front_bed(&grid);
        let flow_input = crate::hydro::FlowInput {
            rock: grid.clone(),
            front: front.clone(),
            depth_m: cfg.depth_m,
            height_m: grid.h as f64 * crate::config::CELL_M,
            corals: Vec::new(),
            pumps: default_pumps(&grid, &front, &cfg, &params.hydro),
        };
        let (current, _, _) = crate::hydro::solve_flow(&flow_input, &params.hydro, None);
        let vol = Volumes::with_front(&cfg, &grid, &front, &params, 1.0);
        let glass_base = grid.n_slots() + front.n_slots();
        let n_slots = glass_base + crate::glass::n_tiles(grid.w, grid.h);
        let pool = initial_pool(&vol, &params);
        // pore water starts as the same seawater, in the rock insides and the front bed too
        let mut pore = PoreFields::new(n_slots);
        for f in 0..N_FIELDS {
            let conc = pool[f] / vol.pool_m3;
            for (amount, water) in pore.f[f].iter_mut().zip(&vol.pore_water_m3) {
                *amount = conc * water;
            }
        }
        // new rock and sand carry phosphate and silicate that leach out over the first weeks;
        // the glass carries none
        for slot in 0..glass_base {
            // the front bed is sand throughout
            let sand = slot >= grid.n_slots() || {
                let (x, y) = grid.cell_of(slot);
                grid.kind(x, y) == CellKind::Sand
            };
            let s = &params.start;
            let (po4, si) = if sand { (s.sand_po4, s.sand_si) } else { (s.rock_po4, s.rock_si) };
            pore.f[Field::Po4 as usize][slot] = po4 * vol.pore_water_m3[slot];
            pore.f[Field::Si as usize][slot] = si * vol.pore_water_m3[slot];
        }
        let mut reg = seed_registry(n_slots, vol.pool_m3, &params);
        // live rock stands in the slice only; its slots come first
        place_live_rock(&mut reg, &mut pore, &grid, &vol, &params);
        let equip = Equipment::sized_for(&cfg, &grid, &params);
        let clock = TankClock { start_unix_s, utc_offset_min: 0 };
        let conc = pool.map(|a| a / vol.pool_m3);
        let top = equip.lamp_output(clock.second_of_day(0), clock.unix_s(0));
        let light_profile = row_profile_under(HEIGHT_FINE, &top, &conc, &params, cfg.top_m());
        let light = light_from_profile(&FineOf(&grid), &light_profile, params.light.scatter);
        let light_front = light_from_profile(&FineOf(&front), &light_profile, params.light.scatter);
        let faces = FaceShares::compute(&grid, &cfg, params.light.scatter);
        let n = reg.strains.len();
        let corals = Corals::new(&cfg);
        let mut world = World {
            temp_c: params.equipment.temp_target,
            cfg,
            step: 0,
            clock,
            grid,
            front,
            current,
            pending_flow: None,
            pool,
            pore,
            volume_factor: 1.0,
            reg,
            equip,
            ledger: Ledger::default(),
            light,
            light_front,
            faces,
            direct: Default::default(),
            light_epoch: 0,
            glass_epoch: 0,
            light_profile,
            params,
            growth_c: vec![0.0; n],
            best_amount: vec![0.0; n],
            best_slot: vec![None; n],
            events: Vec::new(),
            corals,
            animals: Animals::new(),
            plumes: true,
            plume: Plume::default(),
            plume_day: PlumeDay::default(),
            food: Default::default(),
            keeper: None,
            cache: None,
        };
        world.food.ring = crate::food::ring_place(&world);
        Ok(world)
    }

    /// The volume of rock in the rock layer, litres: its rock cells times their area times the
    /// layer's depth.
    pub fn rock_litres(&self) -> f64 {
        let g = &self.grid;
        let cells = (0..g.h).map(|y| (0..g.w).filter(|&x| g.kind(x, y) == CellKind::Rock).count()).sum::<usize>();
        cells as f64 * CELL_M * CELL_M * self.cfg.layer_depth_m(Layer::Rock) * 1000.0
    }

    /// The index in `animals.polyps` of the polyp whose tissue is the colony (or the piece
    /// adrift) of id `colony_id`.
    pub fn polyp_of_colony(&self, colony_id: u32) -> Option<usize> {
        self.animals.polyps.iter().position(|p| p.colony == colony_id)
    }

    /// Makes a polyp of animal species `species` (plan `Polyp`) with its foot on fine cell
    /// `foot` of `layer`, its column standing out along `normal`: a colony of the species'
    /// tissue holding `host_c` and `sym_c` (mol C) in a body of the shape that tissue fills
    /// (`coral::anemone::body_cells`, `reshape`) and `reserve_c` (mol C) in reserve, running on
    /// the outputs of a closed polyp (`polyp::CLOSED`) until its rule decides; and the polyp,
    /// with `dials` and `stage`, linked to it. Returns the polyp's id. Books nothing: the
    /// caller books the matter it gives (a piece moves it from its parent, live rock imports
    /// it). Nothing changes if the species is no polyp's, an amount is no quantity, or the
    /// foot cannot be held.
    #[allow(clippy::too_many_arguments)]
    pub fn new_polyp(
        &mut self,
        species: u16,
        layer: Layer,
        foot: (usize, usize),
        normal: f32,
        host_c: f64,
        sym_c: f64,
        reserve_c: f64,
        dials: crate::behaviour::Dials,
        stage: u8,
    ) -> Result<u64, String> {
        let id = self.place_polyp(species, layer, foot, normal, host_c, sym_c, reserve_c, dials, stage)?;
        self.shape_changed(layer, &[]);
        Ok(id)
    }

    /// `new_polyp` without telling the world that a shape changed (`shape_changed`, which
    /// works out the light anew): for a caller that makes several polyps, or changes other
    /// shapes too, and tells it once.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_polyp(
        &mut self,
        species: u16,
        layer: Layer,
        foot: (usize, usize),
        normal: f32,
        host_c: f64,
        sym_c: f64,
        reserve_c: f64,
        dials: crate::behaviour::Dials,
        stage: u8,
    ) -> Result<u64, String> {
        use crate::animal::polyp::{CLOSED, Polyp, PolypState, STAGE_ADULT};
        use crate::animal::species::AnimalPlan;
        use crate::coral::controller::CoralBehaviour;
        use crate::coral::{BodyPlan, CoralCell, SOFT, anemone};
        let Some(def) = self.animals.defs.get(species as usize) else {
            return Err(format!("there is no animal species {species}"));
        };
        if def.plan != AnimalPlan::Polyp {
            return Err(format!("{} is no polyp species", def.name));
        }
        let tissue = def.tissue.as_deref().unwrap_or("");
        let Some(csp) = self.corals.species.iter().position(|d| d.name == tissue && d.plan == BodyPlan::Anemone) else {
            return Err(format!("{}'s tissue {tissue:?} is no anemone species of the tank", def.name));
        };
        let sp = &self.corals.species[csp];
        let Some(an) = sp.anemone.as_ref() else {
            return Err(format!("{} has no [anemone] numbers", sp.name));
        };
        if stage > STAGE_ADULT {
            return Err(format!("a polyp has no stage {stage}"));
        }
        let amounts = [host_c, sym_c, reserve_c];
        if amounts.iter().any(|v| !v.is_finite() || *v < 0.0) || host_c + sym_c <= 0.0 {
            return Err("a polyp needs tissue, and every amount must be a quantity".into());
        }
        if !normal.is_finite() || !dials.is_finite() {
            return Err("the normal or a dial is not a number".into());
        }
        let grid = match layer {
            Layer::Rock => &self.grid,
            Layer::Front => &self.front,
        };
        let occ = &self.corals.occ[layer as usize];
        let fine = Fine { grid, occ };
        let none = std::collections::HashSet::new();
        if anemone::body_cells(&fine, occ, foot, normal, 1, &none, an).is_empty() {
            return Err(format!("a polyp's foot cannot stand at ({}, {}) of the {layer:?} layer", foot.0, foot.1));
        }
        // the colony: its tissue on the foot, then spread over the body it fills
        let mut colony = Colony {
            id: self.corals.next_id,
            species: csp as u16,
            form: 0,
            parent: None,
            born_step: self.step,
            layer,
            behaviour: CoralBehaviour::Polyp(CLOSED),
            cells: vec![CoralCell {
                x: foot.0 as u16,
                y: foot.1 as u16,
                host_c,
                sym_c,
                ext: 0.0,
                touch: 0.0,
                stress: 0.0,
                light_mean: 0.0,
                pulse: 0.0,
                pigment: 1.0,
            }],
            tips: Vec::new(),
            stalks: Vec::new(),
            depth_m: 0.0,
            reserve_c,
            skeleton_mol: 0.0,
            alive: true,
            last_spawn_step: 0,
        };
        colony.set_depth(&self.cfg, sp);
        let colony_id = colony.id;
        self.corals.next_id += 1;
        self.corals.occ[layer as usize].set(grid, foot.0, foot.1, SOFT);
        self.corals.colonies.push(colony);
        let i = self.corals.colonies.len() - 1;
        anemone::reshape(&mut self.corals, i, [&self.grid, &self.front], foot, normal);
        let id = self.animals.next_id;
        self.animals.next_id += 1;
        self.animals.polyps.push(Polyp {
            id,
            species,
            colony: colony_id,
            layer,
            foot: (foot.0 as u16, foot.1 as u16),
            normal,
            stage,
            age_s: 0.0,
            dials,
            state: PolypState::default(),
            adrift: false,
        });
        Ok(id)
    }

    /// What polyp `i` (an index into `animals.polyps`) senses now (`animal::polyp::PolypSenses`),
    /// from its colony's cells: the light on them (`face_light`) and whether a coral stands in
    /// their reach (`Corals::reaches_another`). `None` for a polyp adrift or whose colony is
    /// gone or dead.
    pub fn polyp_senses(&self, i: usize) -> Option<crate::animal::polyp::PolypSenses> {
        let ci = self.polyp_colony_index(i)?;
        let light = self.face_light(ci);
        Some(self.polyp_senses_with(ci, &light, self.corals.reaches_another(ci)))
    }

    /// The index in `corals.colonies` of polyp `i`'s living colony; `None` while it is adrift
    /// or its colony is gone or dead.
    fn polyp_colony_index(&self, i: usize) -> Option<usize> {
        let p = &self.animals.polyps[i];
        if p.adrift {
            return None;
        }
        self.corals.colonies.iter().position(|c| c.id == p.colony && c.alive)
    }

    /// `polyp_senses` for colony `ci` (an anemone's), given the light on its cells (`light`,
    /// per cell, as `face_light`) and whether a coral stands in its reach. Light, remembered
    /// light and the blue share are its crown's (`coral::anemone::below_crown`: the cells past
    /// the foot and the column; all its cells while it has no crown), as the corals' inputs
    /// read them (`coral::brain::patch_inputs`); stress and touch are its cells' highest.
    fn polyp_senses_with(&self, ci: usize, light: &[[f32; N_BANDS]], coral_in_reach: bool) -> crate::animal::polyp::PolypSenses {
        use crate::coral::brain::log_scaled;
        let c = &self.corals.colonies[ci];
        let sp = &self.corals.species[c.species as usize];
        let below = sp.anemone.as_ref().map_or(0, crate::coral::anemone::below_crown);
        let crown: Vec<usize> = if c.cells.len() > below { (below..c.cells.len()).collect() } else { (0..c.cells.len()).collect() };
        let n = crown.len().max(1) as f32;
        let light_in: f32 = crown.iter().map(|&k| log_scaled(LightField::par(&light[k]), 10.0)).sum::<f32>() / n;
        let light_mean: f32 = crown.iter().map(|&k| log_scaled(c.cells[k].light_mean as f64, 100.0)).sum::<f32>() / n;
        // the photons of the bands below 500 nm against all the crown's photons
        let (mut blue, mut all) = (0.0f64, 0.0f64);
        for &k in &crown {
            for (b, v) in light[k].iter().enumerate() {
                all += *v as f64;
                if crate::light::band_centre_nm(b) < 500.0 {
                    blue += *v as f64;
                }
            }
        }
        crate::animal::polyp::PolypSenses {
            light: light_in,
            light_mean,
            blue_share: if all > 0.0 { (blue / all) as f32 } else { 0.0 },
            hunger: crate::animal::polyp::hunger(c, &sp.body),
            stress: c.cells.iter().map(|k| k.stress).fold(0.0, f32::max),
            touch: c.cells.iter().map(|k| k.touch).fold(0.0, f32::max),
            coral_in_reach,
        }
    }

    /// Checks that every polyp and its tissue find each other (`check_shape`): a polyp's
    /// colony is a living anemone colony of its layer whose first cell is its foot, or, while
    /// it is adrift, an anemone's piece adrift; every living anemone colony and every anemone
    /// piece adrift has exactly one polyp. Names the first fault.
    fn check_polyps(&self) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for p in &self.animals.polyps {
            let at = |what: &str| format!("polyp {}: {what}", p.id);
            if p.id >= self.animals.next_id || !seen.insert(p.id) {
                return Err(at("its id is taken or was never given"));
            }
            if p.adrift {
                let Some(piece) = self.corals.adrift.iter().find(|q| q.id == p.colony) else {
                    return Err(at(&format!("adrift, but no piece {} is", p.colony)));
                };
                let anemone = self.corals.species.get(piece.species as usize).is_some_and(|d| d.anemone.is_some());
                if !anemone {
                    return Err(at(&format!("its piece {} is no anemone's", p.colony)));
                }
                continue;
            }
            let Some(c) = self.corals.colonies.iter().find(|c| c.id == p.colony && c.alive) else {
                return Err(at(&format!("there is no living colony {}", p.colony)));
            };
            if !self.corals.is_anemone(c) {
                return Err(at(&format!("its colony {} is no anemone", c.id)));
            }
            if c.layer != p.layer {
                return Err(at(&format!("it is in the {:?} layer, its colony {} in the {:?}", p.layer, c.id, c.layer)));
            }
            if c.cells.first().map(|k| (k.x, k.y)) != Some(p.foot) {
                return Err(at(&format!("its foot {:?} is not the first cell of its colony {}", p.foot, c.id)));
            }
        }
        let polyps_of = |id: u32| self.animals.polyps.iter().filter(|p| p.colony == id).count();
        for c in self.corals.colonies.iter().filter(|c| c.alive && self.corals.is_anemone(c)) {
            let n = polyps_of(c.id);
            if n != 1 {
                return Err(format!("colony {} is an anemone's with {n} polyps, not one", c.id));
            }
        }
        for piece in &self.corals.adrift {
            let anemone = self.corals.species.get(piece.species as usize).is_some_and(|d| d.anemone.is_some());
            let n = polyps_of(piece.id);
            if anemone && n != 1 {
                return Err(format!("the piece adrift {} is an anemone's with {n} polyps, not one", piece.id));
            }
        }
        Ok(())
    }

    /// The free water fine cells of the rock layer beside rock, row by row from the top: where
    /// animals of the rock are put.
    pub fn rock_sites(&self) -> Vec<(usize, usize)> {
        use crate::animal::Layer3;
        use crate::animal::senses::{Spot, where_is};
        let g = &self.grid;
        let (fw, fh) = (g.w * FINE, g.h * FINE);
        let mut sites = Vec::new();
        for fy in 0..fh {
            for fx in 0..fw {
                if !matches!(where_is(self, Layer3::Rock, fx, fy), Spot::Surface { .. }) {
                    continue;
                }
                let beside_rock = [(0i64, 1i64), (-1, 0), (1, 0), (0, -1)].iter().any(|&(dx, dy)| {
                    let (nx, ny) = (fx as i64 + dx, fy as i64 + dy);
                    nx >= 0
                        && ny >= 0
                        && (nx as usize) < fw
                        && (ny as usize) < fh
                        && g.kind(nx as usize / FINE, ny as usize / FINE) == CellKind::Rock
                });
                if beside_rock {
                    sites.push((fx, fy));
                }
            }
        }
        sites
    }

    /// Puts the swarm animals a new tank's live rock brings into their pools
    /// (`seed_species`): of every swarm species that hides in pools and has a density in the
    /// parameters (`swarm_density`), that many real animals per litre of rock, on top of the
    /// rock's dead material (owner, 2026-12-13: the animals that survive shipping are not part
    /// of the die-off `live_rock.dead_c` stands for; a new tank's books start after it is made).
    fn seed_swarms(&mut self) {
        self.seed_species(|name, a| swarm_density(name, a), false);
    }

    /// Puts `share` of the bristle worms a new tank's live rock brings into the tank's rock and
    /// sand (`seed_species`), and no other animal: what a tank carried over from a format
    /// without worms gets (`save::v23`).
    pub(crate) fn seed_worms_share(&mut self, share: f64) {
        self.seed_species(|name, a| if name == "capitella" { Some(share * a.worms_per_l_rock) } else { None }, true);
    }

    /// Puts `share` of the amphipods a new tank's live rock brings into the tank's rock
    /// (`seed_species`), and no other animal: what a tank carried over from a format without
    /// amphipods gets (`save::v24`).
    pub(crate) fn seed_amphipods_share(&mut self, share: f64) {
        self.seed_species(|name, a| if name == "elasmopus" { Some(share * a.amphipods_per_l_rock) } else { None }, true);
    }

    /// Seeds every swarm species with a pool for which `per_l` gives a density (real animals per
    /// litre of rock in the rock layer), in species order: the real count goes into its pools
    /// in equal shares as adults, each with a quarter of its full reserve. A species that hides
    /// on surfaces (`Reach::Surface`) goes to the rock layer's rock surface slots, else its sand
    /// ones; one that burrows (`Reach::Burrow`) to the rock layer's rock insides and sand slots.
    /// With `pay` (a running tank's migration, whose books must close) all are paid together
    /// from the dead material in the pores, in proportion to what each slot can give at the
    /// animals' ratios of carbon, nitrogen and phosphorus, never more than half of it: if they
    /// ask more, every species is cut by the same share, so the order of the species does not
    /// change who is seeded. Without `pay` (a new tank) they come in full and the pores keep
    /// their dead material. A pool already held at a slot takes its share in.
    fn seed_species(&mut self, per_l: impl Fn(&str, &crate::params::AnimalParams) -> Option<f64>, pay: bool) {
        use crate::animal::Layer3;
        use crate::animal::pool::{Heads, Pool, surface_cells};
        use crate::animal::species::{AnimalPlan, Reach};
        use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
        let litres = self.rock_litres();
        let g = &self.grid;
        let kind_of = |s: usize| {
            let (x, y) = g.cell_of(s);
            g.kind(x, y)
        };
        // the rock layer's surface slots, those of rock first, else those of sand
        let rock_slots: std::collections::BTreeSet<usize> = (0..g.h)
            .flat_map(|y| (0..g.w).map(move |x| (x, y)))
            .filter(|&(x, y)| g.kind(x, y) == CellKind::Rock)
            .filter_map(|(x, y)| g.slot(x, y))
            .collect();
        let (mut rock, mut sand) = (Vec::new(), Vec::new());
        for (_, _, slot) in surface_cells(self, Layer3::Rock) {
            if rock_slots.contains(&(slot as usize)) { rock.push(slot) } else { sand.push(slot) }
        }
        for v in [&mut rock, &mut sand] {
            v.sort_unstable();
            v.dedup();
        }
        let surface = seed_slots(rock, sand);
        // the rock layer's rock insides and sand slots
        let burrow: Vec<u32> = (0..g.n_slots())
            .filter(|&s| {
                !g.is_face(s)
                    && match kind_of(s) {
                        CellKind::Rock => g.is_inside(s),
                        CellKind::Sand => true,
                        _ => false,
                    }
            })
            .map(|s| s as u32)
            .collect();
        // (species, slots, real count, carbon and reserve of one adult)
        let mut wants = Vec::new();
        for (sp, def) in self.animals.defs.iter().enumerate() {
            let (AnimalPlan::Swarm, Some(pool)) = (def.plan, def.pool.as_ref()) else { continue };
            let Some(density) = per_l(&def.name, &self.params.animal) else { continue };
            let real = density * litres;
            let slots = if pool.reach == Reach::Burrow { &burrow } else { &surface };
            if real.is_nan() || real <= 0.0 || def.stages.is_empty() || slots.is_empty() {
                continue;
            }
            let c = def.stages[def.stages.len() - 1].c_share * def.body.c_adult;
            let reserve = 0.25 * def.body.reserve_max * c;
            wants.push((sp, slots.clone(), real, c, reserve));
        }
        // the dead material each slot can give at the animals' ratios: its carbon, or less where
        // its particles are poor in nitrogen or phosphorus (a mature tank's), so that no slot
        // gives more than it holds of any of them
        let pom = Field::PomC as usize;
        let (pn, pp) = (Field::PomN as usize, Field::PomP as usize);
        let can: Vec<f64> = (0..self.pore.f[pom].len())
            .map(|s| {
                let f = &self.pore.f;
                f[pom][s].min(f[pn][s] / BIOMASS_N_PER_C).min(f[pp][s] / BIOMASS_P_PER_C).max(0.0)
            })
            .collect();
        let dead: f64 = can.iter().sum();
        let asked: f64 = wants.iter().map(|(_, _, real, c, reserve)| real * (c + reserve)).sum();
        let cut = if pay && asked > 0.5 * dead { 0.5 * dead / asked } else { 1.0 };
        if cut.is_nan() || cut <= 0.0 {
            return;
        }
        let mut paid = 0.0;
        let mut all = std::mem::take(&mut self.animals.pools);
        for (sp, slots, real, c, reserve) in wants {
            let each = real * cut / slots.len() as f64;
            if each.is_nan() || each <= 0.0 {
                continue;
            }
            let dials = crate::animal::rule::starting_dials(&self.animals.defs[sp].dials);
            let first = self.animals.defs[sp].pool.as_ref().map_or_else(Default::default, |p| p.first_hiding());
            let add = Heads { n: each, c: each * c, reserve: each * reserve, harm: 0.0 };
            for slot in slots {
                paid += add.c + add.reserve;
                match all.iter_mut().find(|p| p.slot == slot && usize::from(p.species) == sp) {
                    Some(p) => {
                        p.hiding = p.hiding.mixed(p.carbon(), &first, add.carbon());
                        p.adult.n += add.n;
                        p.adult.c += add.c;
                        p.adult.reserve += add.reserve;
                    }
                    None => {
                        let mut p = Pool::new(sp as u16, slot, dials);
                        p.adult = add.clone();
                        p.hiding = first;
                        all.push(p);
                    }
                }
            }
        }
        all.sort_by_key(|p| (p.slot, p.species));
        self.animals.pools = all;
        if !pay || paid <= 0.0 {
            return;
        }
        for (slot, &here) in can.iter().enumerate() {
            if here <= 0.0 {
                continue;
            }
            let take = paid * here / dead;
            self.pore.f[pom][slot] -= take;
            self.pore.f[Field::PomN as usize][slot] -= take * BIOMASS_N_PER_C;
            self.pore.f[Field::PomP as usize][slot] -= take * BIOMASS_P_PER_C;
        }
    }

    /// Where hidden swarm animals may live (`PoolSite`, slot order) and which sites they crawl
    /// between: the rock and sand outline slots of the rock and front layers and the face slots
    /// on which an animal stands at some fine cell (`where_is`, `face_spot`), and the slots of
    /// pools already held that no cell reaches any more. Two sites neighbour each other when a
    /// cell of one is 4-adjacent to a cell of the other in the same layer, or a face cell to a
    /// cell of the rock layer's outline; a site with no cell neighbours the sites with a cell in
    /// or beside its environment cell. Empty while no species hides in pools. While a species
    /// burrows (`species::Reach::Burrow`), every other rock slot (porous and inside, not the
    /// face) and sand slot of both layers is a burrow site, and the burrow pairs join them
    /// (`Cache::burrow_pairs`); otherwise there are none.
    pub(crate) fn pool_sites(&self) -> (Vec<PoolSite>, Vec<(u32, u32)>, Vec<(u32, u32)>) {
        use crate::animal::Layer3;
        use crate::animal::pool::{face_cells, surface_cells};
        use std::collections::{BTreeMap, BTreeSet, HashMap};
        if self.animals.defs.iter().all(|d| d.pool.is_none()) {
            return (Vec::new(), Vec::new(), Vec::new());
        }
        let burrows = self
            .animals
            .defs
            .iter()
            .any(|d| d.pool.as_ref().is_some_and(|p| p.reach == crate::animal::species::Reach::Burrow));
        let tags = [
            (Layer3::Rock, false, surface_cells(self, Layer3::Rock)),
            (Layer3::Front, false, surface_cells(self, Layer3::Front)),
            (Layer3::Rock, true, face_cells(self)),
        ];
        let mut sites: BTreeMap<u32, PoolSite> = BTreeMap::new();
        let mut pairs: BTreeSet<(u32, u32)> = BTreeSet::new();
        let maps: Vec<HashMap<(u16, u16), u32>> =
            tags.iter().map(|(_, _, cells)| cells.iter().map(|&(x, y, s)| ((x, y), s)).collect()).collect();
        let mut pair = |a: u32, b: u32| {
            if a != b {
                pairs.insert((a.min(b), a.max(b)));
            }
        };
        for (t, (layer, face, cells)) in tags.iter().enumerate() {
            for &(x, y, slot) in cells {
                sites
                    .entry(slot)
                    .or_insert_with(|| PoolSite { slot, layer: *layer, face: *face, cells: Vec::new(), burrow: false })
                    .cells
                    .push((x, y));
                let near = [(x.wrapping_add(1), y), (x, y.wrapping_add(1)), (x.wrapping_sub(1), y), (x, y.wrapping_sub(1))];
                for n in near {
                    if let Some(&other) = maps[t].get(&n) {
                        pair(slot, other);
                    }
                    if t == 2
                        && let Some(&other) = maps[0].get(&n)
                    {
                        pair(slot, other);
                    }
                }
            }
        }
        let n_rock = self.grid.n_slots() as u32;
        let mut burrow_pairs: BTreeSet<(u32, u32)> = BTreeSet::new();
        if burrows {
            for (grid, base, layer) in [(&self.grid, 0u32, Layer3::Rock), (&self.front, n_rock, Layer3::Front)] {
                for slot in 0..grid.n_slots() {
                    if grid.is_face(slot) {
                        continue;
                    }
                    let (x, y) = grid.cell_of(slot);
                    if matches!(grid.kind(x, y), CellKind::Rock | CellKind::Sand) {
                        let at = slot as u32 + base;
                        sites.entry(at).or_insert_with(|| PoolSite {
                            slot: at,
                            layer,
                            face: false,
                            cells: Vec::new(),
                            burrow: true,
                        });
                    }
                }
                let mut join = |a: u32, b: u32| {
                    if a != b {
                        burrow_pairs.insert(((a.min(b)) + base, (a.max(b)) + base));
                    }
                };
                for (a, b) in grid.porous_pairs() {
                    join(a, b);
                    if let (Some(ia), Some(ib)) = (grid.inside_of(a as usize), grid.inside_of(b as usize)) {
                        join(ia as u32, ib as u32);
                    }
                }
                for (a, b) in grid.inside_pairs().into_iter().chain(grid.face_inside_pairs()) {
                    join(a, b);
                }
            }
        }
        // a pool of a species that does not burrow on a site no animal stands on any more keeps
        // its surface neighbours, even where the site is also a burrow site
        let surface_held: BTreeSet<u32> = self
            .animals
            .pools
            .iter()
            .filter(|p| {
                self.animals.defs.get(p.species as usize).and_then(|d| d.pool.as_ref()).is_some_and(|d| d.reach != crate::animal::species::Reach::Burrow)
            })
            .map(|p| p.slot)
            .collect();
        for p in &self.animals.pools {
            sites.entry(p.slot).or_insert_with(|| PoolSite {
                slot: p.slot,
                layer: if p.slot < n_rock { Layer3::Rock } else { Layer3::Front },
                face: false,
                cells: Vec::new(),
                burrow: false,
            });
        }
        // a site with no cell left (overgrown) keeps as neighbours the sites with a cell in or
        // beside its environment cell, on its own side of the front layer
        let near: Vec<(u32, (usize, usize), bool)> = sites
            .values()
            .filter(|s| s.cells.is_empty() && (!s.burrow || surface_held.contains(&s.slot)))
            .filter_map(|s| {
                let (grid, local, front) = if s.slot < n_rock {
                    (&self.grid, s.slot as usize, false)
                } else {
                    (&self.front, (s.slot - n_rock) as usize, true)
                };
                (local < grid.n_slots()).then(|| (s.slot, grid.slot_xy(grid.surface_of(local)), front))
            })
            .collect();
        for (slot, (x, y), front) in near {
            for other in sites.values().filter(|o| !o.cells.is_empty() && (o.layer == Layer3::Front) == front) {
                let beside = other.cells.iter().any(|&(fx, fy)| {
                    (fx as usize / FINE).abs_diff(x) <= 1 && (fy as usize / FINE).abs_diff(y) <= 1
                });
                if beside {
                    pairs.insert((slot.min(other.slot), slot.max(other.slot)));
                }
            }
        }
        // a pair both lists hold is crawled along once
        let burrow_pairs = burrow_pairs.difference(&pairs).copied().collect();
        (sites.into_values().collect(), pairs.into_iter().collect(), burrow_pairs)
    }

    /// The holes in the tank's rock (`rock_holes`), in slot order.
    pub fn rock_holes(&self) -> Vec<crate::rock_holes::RockHole> {
        crate::rock_holes::rock_holes(&self.grid, &self.front, self.cfg.seed)
    }

    /// Gives every pool site of `cache` a pool of every species that hides in pools (empty, with
    /// the species' starting dials), and drops pools with fewer than `pool::EMPTY_HEADS` heads
    /// whose site has no cell any more, their carbon left given off to the open water as
    /// particles. Pools stay in (slot, species) order.
    pub(crate) fn sync_pools(&mut self, cache: &Cache) {
        use crate::animal::pool::{EMPTY_HEADS, Pool};
        use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
        use crate::animal::species::Reach;
        let species: Vec<(u16, crate::animal::rule::Dials, bool)> = self
            .animals
            .defs
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let burrows = d.pool.as_ref()?.reach == Reach::Burrow;
                Some((i as u16, crate::animal::rule::starting_dials(&d.dials), burrows))
            })
            .collect();
        let burrower = |sp: u16| species.iter().any(|&(s, _, b)| s == sp && b);
        if species.is_empty() {
            return;
        }
        let standable = |slot: u32| {
            cache
                .pool_sites
                .binary_search_by_key(&slot, |s| s.slot)
                .is_ok_and(|i| !cache.pool_sites[i].cells.is_empty())
        };
        let burrow_site = |slot: u32| {
            cache.pool_sites.binary_search_by_key(&slot, |s| s.slot).is_ok_and(|i| cache.pool_sites[i].burrow)
        };
        let mut pools = std::mem::take(&mut self.animals.pools);
        let mut left = 0.0;
        pools.retain(|p| {
            let keep = p.heads() >= EMPTY_HEADS || standable(p.slot) || (burrower(p.species) && burrow_site(p.slot));
            if !keep {
                left += p.carbon();
            }
            keep
        });
        if left != 0.0 {
            self.pool[Field::PomC as usize] += left;
            self.pool[Field::PomN as usize] += left * BIOMASS_N_PER_C;
            self.pool[Field::PomP as usize] += left * BIOMASS_P_PER_C;
        }
        let held: std::collections::HashSet<(u32, u16)> = pools.iter().map(|p| (p.slot, p.species)).collect();
        let before = pools.len();
        for site in &cache.pool_sites {
            for &(sp, dials, burrows) in &species {
                let reaches = !site.cells.is_empty() || (burrows && site.burrow);
                if reaches && !held.contains(&(site.slot, sp)) {
                    pools.push(Pool::new(sp, site.slot, dials));
                }
            }
        }
        if pools.len() != before {
            pools.sort_by_key(|p| (p.slot, p.species));
        }
        self.animals.pools = pools;
    }

    /// The pools' coral step (design `2026-12-10-copepod-pools-design.md`, sections 1 and 2),
    /// after the single animals' bodies: (1) each pool's body in slot order (`pool_body`),
    /// grazing its slot's film by its heads at most half of it (`graze_heads`, eat 1), breathing
    /// the open water by its first cell, the pools together at most `coral.uptake_share` of its
    /// oxygen; (2) the hidden animals crawl between neighbouring pools (`diffuse`); (3) each
    /// single animal of a pooled species that stands on a pooled surface by day (its light at or
    /// above its `night_light` dial) hides with chance 1 − exp(−`hide_per_day` × dt); (4) each
    /// pool with cells releases heads at `emerge_per_day`, `night_emerge` times that at night
    /// (its first cell's light below its mean `night_light`), as whole single animals at its
    /// cells, the step's due heads rounded to a whole number by chance. Heads born and died are
    /// counted as whole numbers, rounded by chance.
    #[cfg(test)]
    pub(crate) fn pools_turn(&mut self, cache: &Cache) {
        self.pools_turn_with_o2(cache, 1.0);
    }

    fn pools_turn_with_o2(&mut self, cache: &Cache, o2_share: f64) {
        use crate::animal::body::{AnimalEnv, Intake, graze_heads};
        use crate::animal::pool::{animal_from_head, diffuse, extra_mates, gather_head, hide, mate_reach_sites, pool_body};
        use crate::animal::senses::{Spot, fine_cell, light_sense, spot_of_animal, water_conc};
        use std::collections::HashMap;
        const SALT_COUNT: u64 = 0xA41E_0001;
        const SALT_HIDE: u64 = 0xA41E_0002;
        const SALT_RELEASE: u64 = 0xA41E_0003;
        const DAY_S: f64 = 86_400.0;
        if self.animals.defs.iter().all(|d| d.pool.is_none()) {
            return;
        }
        // nobody hides and nobody could: a side world without swarm animals
        if self.animals.list.is_empty() && self.animals.pools.iter().all(|p| p.heads() == 0.0) {
            return;
        }
        self.sync_pools(cache);
        if self.animals.pools.is_empty() {
            return;
        }
        let dt_s = COR_EVERY as f64 * DT_S;
        let (seed, step) = (self.cfg.seed, self.step);
        let site_of = |slot: u32| cache.pool_sites.binary_search_by_key(&slot, |s| s.slot).ok().map(|i| &cache.pool_sites[i]);
        let mut pools = std::mem::take(&mut self.animals.pools);

        // Each species' neighbouring pools (what step 2 crawls between), and the sites a hidden
        // adult crawls over between broods: the reach of its mating and of a gathered release
        // (owner, 2026-12-11).
        let index: HashMap<(u32, u16), u32> =
            pools.iter().enumerate().map(|(i, p)| ((p.slot, p.species), i as u32)).collect();
        let mut sp_pairs: Vec<Vec<(u32, u32)>> = vec![Vec::new(); self.animals.defs.len()];
        let mut adj: Vec<Vec<u32>> = vec![Vec::new(); pools.len()];
        let mut sp_reach = vec![1.0f64; self.animals.defs.len()];
        for (sp, def) in self.animals.defs.iter().enumerate() {
            let Some(pd) = &def.pool else { continue };
            let sp16 = sp as u16;
            let extra: &[(u32, u32)] =
                if pd.reach == crate::animal::species::Reach::Burrow { &cache.burrow_pairs } else { &[] };
            let pairs: Vec<(u32, u32)> = cache
                .pool_pairs
                .iter()
                .chain(extra)
                .filter_map(|&(a, b)| Some((*index.get(&(a, sp16))?, *index.get(&(b, sp16))?)))
                .collect();
            for &(a, b) in &pairs {
                adj[a as usize].push(b);
                adj[b as usize].push(a);
            }
            let n_pools = pools.iter().filter(|p| p.species == sp16).count();
            let mean_nb = if n_pools > 0 && !pairs.is_empty() { 2.0 * pairs.len() as f64 / n_pools as f64 } else { 1.0 };
            sp_reach[sp] = mate_reach_sites(pd.diffuse_per_day, mean_nb, def.body.brood_days).min(n_pools.max(1) as f64);
            sp_pairs[sp] = pairs;
        }
        let sp_count: Vec<usize> =
            (0..self.animals.defs.len()).map(|sp| pools.iter().filter(|p| usize::from(p.species) == sp).count()).collect();
        let mates: Vec<f64> = (0..pools.len())
            .map(|i| {
                let sp = usize::from(pools[i].species);
                extra_mates(&pools, &adj, i, sp_reach.get(sp).copied().unwrap_or(1.0), sp_count.get(sp).copied().unwrap_or(1))
            })
            .collect();

        // 1. Bodies, in slot order.
        let mut sp_born = vec![0.0f64; self.animals.defs.len()];
        let mut sp_died = vec![0.0f64; self.animals.defs.len()];
        for (pi, p) in pools.iter_mut().enumerate() {
            let heads = p.heads();
            if heads <= 0.0 {
                continue;
            }
            let Some(def) = self.animals.defs.get(p.species as usize) else { continue };
            let extra_m = mates[pi];
            let conc = match site_of(p.slot).and_then(|s| s.cells.first().map(|c| (s.layer, *c))) {
                Some((layer, (fx, fy))) => water_conc(self, cache, layer, fx as usize / FINE, fy as usize / FINE),
                None => water_conc(self, cache, crate::animal::Layer3::Back, 0, 0),
            };
            // a burrowing species lives in its slot's pore water (design 2026-12-11, section 2)
            let burrows = def.pool.as_ref().is_some_and(|d| d.reach == crate::animal::species::Reach::Burrow);
            let slot = p.slot as usize;
            let env = if burrows {
                let water = cache.vol.pore_water_m3.get(slot).copied().unwrap_or(0.0);
                let conc = std::array::from_fn(|f| if water > 0.0 { self.pore.f[f][slot] / water } else { 0.0 });
                AnimalEnv { temp_c: self.temp_c, conc, slot: Some(slot) }
            } else {
                AnimalEnv { temp_c: self.temp_c, conc, slot: None }
            };
            // both stages graze the one film together, scaled by each stage's body mass
            let eff_y = if p.young.n > 0.0 {
                p.young.n * crate::animal::body::intake_scale(p.young.c / p.young.n, def.body.c_adult)
            } else {
                0.0
            };
            let eff_a = if p.adult.n > 0.0 {
                p.adult.n * crate::animal::body::intake_scale(p.adult.c / p.adult.n, def.body.c_adult)
            } else {
                0.0
            };
            let eff = eff_y + eff_a;
            let all = graze_heads(self, cache, def, p.slot as usize, 1.0, dt_s, eff, 0.5);
            let part = |q: f64| Intake {
                films: all.films.iter().map(|&(s, slot, c)| (s, slot, c * q)).collect(),
                cells: all.cells.iter().map(|&(s, c)| (s, c * q)).collect(),
                particles: all.particles.iter().map(|&(at, e)| (at, e.map(|v| v * q))).collect(),
                gut_c: 0.0,
            };
            let qy = if eff > 0.0 { eff_y / eff } else { 0.0 };
            let (young, adult) = (part(qy), part(1.0 - qy));
            // a burrow pool breathes at most `coral.uptake_share` of its pore water's oxygen in a
            // step: what its bodies would ask at a full share, from a trial on a copy
            let share = if burrows {
                let asked = pool_body(def, &mut p.clone(), [&young, &adult], &env, 1.0, dt_s, extra_m).o2_asked;
                let most = self.params.coral.uptake_share * self.pore.f[Field::O2 as usize][slot].max(0.0);
                if asked > most { most / asked } else { 1.0 }
            } else {
                o2_share
            };
            let r = pool_body(def, p, [&young, &adult], &env, share, dt_s, extra_m);
            if r.born > 0.0 && def.pool.as_ref().is_some_and(|d| d.first_spread > 0.0) {
                p.hiding.births((r.born * def.body.c_egg / p.carbon()).min(1.0), self.params.animal.mutation_sigma);
            }
            for f in 0..N_FIELDS {
                self.pool[f] += r.d_pool[f];
            }
            for (slot, d) in &r.d_pore {
                for f in 0..N_FIELDS {
                    self.pore.f[f][*slot] += d[f];
                }
            }
            apply_animal_strains(&mut self.reg, &mut self.pore, &mut self.pool, &r.d_strains);
            self.ledger.water_o += r.d_h2o;
            self.animals.today.ate(p.species, r.ate_c);
            {
                let sd = self.animals.species_today_mut(p.species);
                sd.eaten_c += r.ate_c;
                sd.burnt_c += r.d_h2o;
            }
            if let Some(slot) = sp_born.get_mut(usize::from(p.species)) {
                *slot += r.born;
            }
            if let Some(slot) = sp_died.get_mut(usize::from(p.species)) {
                *slot += r.died;
            }
        }
        let mut rng = crate::rng::Rng::new(seed ^ SALT_COUNT, step, 0);
        let mut whole = |x: f64| x.floor() as u64 + u64::from(rng.unit() < x - x.floor());
        for (sp, (&b, &d)) in sp_born.iter().zip(&sp_died).enumerate() {
            let (b, d) = (whole(b), whole(d));
            self.animals.today.born += b;
            self.animals.today.died += d;
            let day = self.animals.species_today_mut(sp as u16);
            day.born += b;
            day.died += d;
        }

        // 2. Crawling between neighbouring pools, per species.
        for (sp, def) in self.animals.defs.iter().enumerate() {
            let Some(pd) = &def.pool else { continue };
            let pairs = &sp_pairs[sp];
            if !pairs.is_empty() && pd.diffuse_per_day > 0.0 {
                diffuse(&mut pools, pairs, pd.diffuse_per_day / DAY_S, dt_s);
            }
        }

        // 3. Single animals on a pooled surface hide by day.
        let list = std::mem::take(&mut self.animals.list);
        let mut kept = Vec::with_capacity(list.len());
        for a in list {
            let hides = (|| {
                let def = self.animals.defs.get(a.species as usize)?;
                let pd = def.pool.as_ref()?;
                if !a.on_surface || a.on_glass {
                    return None; // no pool on the pane
                }
                let Spot::Surface { slot } = spot_of_animal(self, &a) else { return None };
                let i = *index.get(&(u32::try_from(slot).ok()?, a.species))? as usize;
                let (fx, fy) = fine_cell(self, a.x, a.y);
                let night_lim = def.dial_value(&a.dials, "night_light", 0.05);
                if light_sense(self, a.layer, a.on_face, fx, fy) < night_lim {
                    return None; // night: out for the rise
                }
                let chance = 1.0 - (-pd.hide_per_day * f64::from(a.hiding.0[crate::behaviour::HIDING_IN]) * dt_s / DAY_S).exp();
                (crate::rng::Rng::new(seed ^ SALT_HIDE, step, a.id).unit() < chance).then_some((i, def))
            })();
            match hides {
                Some((i, def)) => hide(&mut pools[i], &a, def),
                None => kept.push(a),
            }
        }

        // 4. Release, in slot order.
        let (sigma, scent_sigma) =
            (self.params.animal.mutation_sigma as f32, self.params.animal.scent_individual as f32);
        crate::animal::breed::mate_swarm(&self.animals.defs, &mut kept);
        let mut next_id = self.animals.next_id;
        // what those that come out are bolder than the hidden, and its square, times their carbon, by species
        let mut excess = vec![[0.0f64; 2]; self.animals.defs.len()];
        for pi in 0..pools.len() {
            let p = &mut pools[pi];
            let Some(def) = self.animals.defs.get(p.species as usize) else { continue };
            let Some(pd) = &def.pool else { continue };
            let Some(site) = site_of(p.slot).filter(|s| !s.cells.is_empty()) else {
                p.waiting = 0.0;
                continue;
            };
            let heads = p.heads();
            if heads <= 0.0 {
                p.waiting = 0.0;
                continue;
            }
            let (fx, fy) = site.cells[0];
            let night_lim = def.dial_value(&p.dials, "night_light", 0.05);
            let night = light_sense(self, site.layer, site.face, fx as usize, fy as usize) < night_lim;
            let rate = pd.emerge_per_day * p.hiding.comes_out() * if night { pd.night_emerge } else { 1.0 } / DAY_S;
            // the heads due this step, made whole by chance: crawling spreads the hidden
            // animals thin, and a pool of a few heads must still release its share
            let mut rng = crate::rng::Rng::new(seed ^ SALT_RELEASE, step, u64::from(p.slot) << 16 | u64::from(p.species));
            let due = p.waiting + heads * (1.0 - (-rate * dt_s).exp());
            p.waiting = 0.0;
            let n = due.floor() as u64 + u64::from(rng.unit() < due - due.floor());
            let last = def.stages.len().saturating_sub(1);
            // the chance an adult female has met a mate (the pool's own adults count at release)
            let m = pools[pi].adult.n.max(0.0) + mates[pi];
            let mated = if pools[pi].adult.n >= 1.0 { 1.0 } else { m / (m + 1.0) };
            let reach = sp_reach.get(usize::from(pools[pi].species)).copied().unwrap_or(1.0).ceil().max(1.0) as usize;
            for _ in 0..n {
                let (cx, cy) = site.cells[(rng.next_u64() % site.cells.len() as u64) as usize];
                let at = (cx as f32 + rng.unit() as f32, cy as f32 + rng.unit() as f32);
                let p = &mut pools[pi];
                let (y, a) = (p.young.n.max(0.0), p.adult.n.max(0.0));
                if y + a <= 0.0 {
                    break;
                }
                let stage = if rng.unit() * (y + a) < y { 0 } else { last };
                let own = if stage == 0 { p.young.n } else { p.adult.n };
                let head = if own >= 1.0 {
                    Some(p.take_one(stage))
                } else {
                    // a thin pool: one whole head from it and its neighbours
                    gather_head(&mut pools, &adj, pi, stage, reach)
                };
                let Some((h, hiding)) = head else { break };
                let p = &pools[pi];
                let bolder = hiding.var[crate::behaviour::HIDING_OUT];
                let e = &mut excess[usize::from(p.species)];
                *e = [e[0] + h.carbon() * bolder, e[1] + h.carbon() * bolder * bolder];
                let a = animal_from_head(&h, stage, p.species, &p.dials.clone(), &hiding.bolder(), def, &mut rng, sigma, scent_sigma, next_id, at, site.layer, site.face, mated);
                next_id += 1;
                kept.push(a);
            }
        }
        // Those left behind are the shyer for it. A hiding place often holds less than a whole animal, so this is
        // shared by all of the species rather than by the place it came from; crawling mixes them within days.
        for (sp, e) in excess.into_iter().enumerate().filter(|(_, e)| e[0] > 0.0) {
            let of = |p: &&mut crate::animal::pool::Pool| usize::from(p.species) == sp;
            let (c, differ) = pools.iter().filter(|p| usize::from(p.species) == sp).fold((0.0, 0.0), |(c, d), p| {
                (c + p.carbon(), d + p.carbon() * p.hiding.var[crate::behaviour::HIDING_OUT])
            });
            if c > 0.0 && differ > 0.0 {
                pools.iter_mut().filter(of).for_each(|p| p.hiding.left_behind(e[0] / c, e[1] / differ));
            }
        }
        self.animals.next_id = next_id;
        self.animals.list = kept;
        self.animals.pools = pools;
    }

    /// The young trochus a new tank's live rock may bring (cast design section 4, amended by
    /// the owner on 2026-12-09): for each forager species with `forager.rock_chance` above 0, in
    /// species order, one young simulated animal with that chance, by the seed. It is halfway
    /// through its young stage (`young.c_share × c_adult × 0.5`) with no reserve, on a free
    /// water fine cell beside the rock layer's rock (`rock_sites`), with starting rule dials,
    /// default rule state and its signature drawn as the copepods' are. Its matter is taken from the rock's dead material as theirs
    /// is, so the tank holds the same organic load; it is never more than half of it. Only a
    /// new tank gets one: an upgraded, migrated or imported tank does not.
    fn seed_rock_trochus(&mut self) {
        use crate::animal::Forager;
        use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
        let sites = self.rock_sites();
        if sites.is_empty() {
            return;
        }
        let pom = Field::PomC as usize;
        for sp in 0..self.animals.defs.len() {
            let def = self.animals.defs[sp].clone();
            let Some(fd) = def.forager.as_ref() else { continue };
            if fd.rock_chance <= 0.0 || def.stages.is_empty() {
                continue;
            }
            let Some(mut rng) = rock_brings_forager(self.cfg.seed, sp, fd.rock_chance) else { continue };
            let c = def.stages[0].c_share * def.body.c_adult * 0.5;
            let dead: f64 = self.pore.f[pom].iter().map(|v| v.max(0.0)).sum();
            if c <= 0.0 || c > 0.5 * dead {
                continue;
            }
            let (fx, fy) = sites[(rng.next_u64() % sites.len() as u64) as usize];
            let id = self.animals.next_id;
            let mut f = Forager::of(&def, sp as u16, id);
            f.a.female = crate::animal::spawn::female_of(&def, self.cfg.seed, id);
            f.a.stage = 0;
            f.a.c = c;
            f.a.reserve = 0.0;
            f.shell_mol = c * def.body.shell_mol_per_c;
            if f.shell_mol > 0.0 {
                self.ledger.imported.add(crate::animal::shell_elements(f.shell_mol));
            }
            f.a.x = fx as f32 + rng.unit() as f32;
            f.a.y = fy as f32 + rng.unit() as f32;
            f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
            f.a.age_s = 0.5 * def.stages[0].days * 86_400.0;
            let scent_sigma = self.params.animal.scent_individual as f32;
            f.a.signature = std::array::from_fn(|_| scent_sigma * rng.gauss() as f32);
            for slot in 0..self.pore.f[pom].len() {
                let here = self.pore.f[pom][slot].max(0.0);
                if here <= 0.0 {
                    continue;
                }
                let take = c * here / dead;
                self.pore.f[pom][slot] -= take;
                self.pore.f[Field::PomN as usize][slot] -= take * BIOMASS_N_PER_C;
                self.pore.f[Field::PomP as usize][slot] -= take * BIOMASS_P_PER_C;
            }
            self.animals.next_id += 1;
            self.animals.foragers.push(f);
        }
    }

    /// The pair of crabs live rock always brings (owner, 2026-12-20): of the first crab species, one
    /// grown female and one grown male, each hidden in its own hole in the rock (`crab::open_holes`) drawn by
    /// the seed (`SALT_ROCK_CRABS`), with half its greatest reserve, at the start of its adult
    /// stage and at a drawn time of its moult cycle. Their bodies are taken from the pores' dead
    /// material at the biomass ratios, from each slot in proportion to what it can give, at most
    /// half of it; the rest and their shells are booked as imported, so that every tank gets its
    /// pair and its books close. Puts both, or neither where fewer than two shelters or places for
    /// foragers (`animal.max_foragers`) are free; returns whether they came.
    pub(crate) fn seed_rock_crabs(&mut self) -> bool {
        use crate::animal::{Forager, crab, crab_life};
        use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
        let Some(sp) = self.animals.defs.iter().position(|d| d.crab.is_some()) else { return false };
        let def = self.animals.defs[sp].clone();
        let Some(cd) = &def.crab else { return false };
        let held: Vec<u32> = self.animals.foragers.iter().filter_map(crab_life::shelter_of).collect();
        let girth = crab::girth(&def, Forager::of(&def, sp as u16, 0).a.c);
        let free = |h: &crate::rock_holes::RockHole| h.fits(girth) && !held.contains(&h.slot);
        let mut sites: Vec<_> = crab::open_holes(self).into_iter().filter(|(h, _)| free(h)).map(|(_, s)| s).collect();
        if sites.len() < 2 || self.animals.foragers.len() + 2 > self.params.animal.max_foragers {
            return false;
        }
        let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_ROCK_CRABS, 0, 0);
        let sigma = self.params.animal.scent_individual as f32;
        let mut wanted = 0.0;
        for female in [true, false] {
            let site = sites.swap_remove((rng.next_u64() % sites.len() as u64) as usize);
            let mut f = Forager::of(&def, sp as u16, self.animals.next_id);
            self.animals.next_id += 1;
            f.a.female = female;
            (f.a.layer, f.a.on_face) = (site.layer, site.face);
            (f.a.x, f.a.y) = (f32::from(site.cells[0].0) + 0.5, f32::from(site.cells[0].1) + 0.5);
            f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
            f.a.reserve = 0.5 * def.body.reserve_max * f.a.c;
            f.a.age_s = def.stages.iter().rev().skip(1).map(|s| s.days).sum::<f64>() * 86_400.0;
            f.a.signature = std::array::from_fn(|_| sigma * rng.gauss() as f32);
            if let Some(c) = &mut f.crab {
                (c.home, c.hidden) = (Some(site.slot), true);
                c.moult_s = rng.unit() * crab_life::moult_due_s(&def, cd, c.size_c);
            }
            self.ledger.imported.add(crate::animal::shell_elements(f.shell_mol));
            wanted += f.a.carbon();
            self.animals.foragers.push(f);
        }
        let [pom, pn, pp] = [Field::PomC, Field::PomN, Field::PomP].map(|f| f as usize);
        let can: Vec<f64> = (0..self.pore.f[pom].len())
            .map(|s| {
                let f = &self.pore.f;
                f[pom][s].min(f[pn][s] / BIOMASS_N_PER_C).min(f[pp][s] / BIOMASS_P_PER_C).max(0.0)
            })
            .collect();
        let dead: f64 = can.iter().sum();
        let paid = wanted.min(0.5 * dead);
        for (slot, here) in can.iter().enumerate().filter(|(_, here)| **here > 0.0) {
            let take = paid * here / dead;
            self.pore.f[pom][slot] -= take;
            self.pore.f[pn][slot] -= take * BIOMASS_N_PER_C;
            self.pore.f[pp][slot] -= take * BIOMASS_P_PER_C;
        }
        self.ledger.imported.add(crate::inventory::biomass_elements().scaled(wanted - paid));
        true
    }

    /// Puts up to `count` adult Aiptasia polyps on lit live rock (design 2026-12-13, section 6):
    /// of the first animal species of plan `Polyp` whose tissue is an anemone species of the
    /// tank, each on a distinct rock surface cell (`rock_sites`) drawn by the seed
    /// (`SALT_ROCK_POLYP`, draw `k`), with tissue at `adult_at_c`, its symbionts in the share
    /// `sym_c_m2` has of the tissue per area, a reserve of `reserve_start` of the tissue, and
    /// starting dials. Lit means light above 0 on the cell under the lamp at noon; while the
    /// tank has no light field yet (a tank being carried over), the cells in the top half of
    /// the rock stand for the lit ones. A cell where the polyp cannot stand is passed over.
    ///
    /// Without `pay` (a new tank) they come in on top: the tank's books start after it is made.
    /// With `pay` (a running tank's migration, whose books must close) each is paid from the
    /// dead particles in the pores, its tissue at the biomass ratios of carbon, nitrogen and
    /// phosphorus and its reserve as carbon, from each slot in proportion to what the slot can
    /// give at those ratios (`seed_species`), and never more than half of that: one that cannot
    /// be paid is not placed. Returns the number placed.
    pub(crate) fn seed_rock_polyps(&mut self, count: usize, pay: bool) -> usize {
        use crate::animal::species::AnimalPlan;
        use crate::coral::BodyPlan;
        use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
        if count == 0 {
            return 0;
        }
        let found = self.animals.defs.iter().enumerate().find_map(|(sp, d)| {
            let tissue = d.tissue.as_deref()?;
            let sp_c = self.corals.species.iter().find(|s| s.name == tissue && s.plan == BodyPlan::Anemone)?;
            (d.plan == AnimalPlan::Polyp).then(|| (sp as u16, sp_c.clone()))
        });
        let Some((species, csp)) = found else { return 0 };
        let Some(an) = csp.anemone.as_ref() else { return 0 };
        let b = &csp.body;
        let tissue = an.adult_at_c;
        let per_m2 = b.host_c_m2 + b.sym_c_m2;
        if !(tissue > 0.0 && per_m2 > 0.0) {
            return 0;
        }
        let sym = tissue * b.sym_c_m2 / per_m2;
        let host = tissue - sym;
        let reserve = b.reserve_start * tissue;
        let mut sites = self.lit_rock_sites();
        let dials = crate::behaviour::starting_dials(&self.animals.defs[species as usize].dials);
        let (pom, pn, pp) = (Field::PomC as usize, Field::PomN as usize, Field::PomP as usize);
        let tries = count + sites.len();
        let mut placed = 0;
        for k in 0..tries {
            if placed == count || sites.is_empty() {
                break;
            }
            // what each slot can give at the tissue's ratios, and all of it
            let can: Vec<f64> = (0..self.pore.f[pom].len())
                .map(|s| {
                    let f = &self.pore.f;
                    f[pom][s].min(f[pn][s] / BIOMASS_N_PER_C).min(f[pp][s] / BIOMASS_P_PER_C).max(0.0)
                })
                .collect();
            let dead: f64 = can.iter().sum();
            if pay && !(tissue + reserve <= 0.5 * dead) {
                break;
            }
            let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_ROCK_POLYP, 0, k as u64);
            let foot = sites.remove((rng.next_u64() % sites.len() as u64) as usize);
            let occ = &self.corals.occ[Layer::Rock as usize];
            if occ.get(foot.0, foot.1) != crate::coral::FREE {
                continue;
            }
            let Some(normal) = crate::coral::soft::way_out(foot.0 as i64, foot.1 as i64, occ, &self.grid, None) else {
                continue;
            };
            if self.place_polyp(species, Layer::Rock, foot, normal, host, sym, reserve, dials.clone(), crate::animal::polyp::STAGE_ADULT).is_err() {
                continue;
            }
            placed += 1;
            if !pay {
                continue;
            }
            for (slot, &here) in can.iter().enumerate() {
                if here <= 0.0 {
                    continue;
                }
                let share = here / dead;
                self.pore.f[pom][slot] -= (tissue + reserve) * share;
                self.pore.f[pn][slot] -= tissue * share * BIOMASS_N_PER_C;
                self.pore.f[pp][slot] -= tissue * share * BIOMASS_P_PER_C;
            }
        }
        if placed > 0 {
            self.shape_changed(Layer::Rock, &[]);
        }
        placed
    }

    /// The rock surface cells (`rock_sites`) a polyp of the rock may be put on: those with
    /// light above 0 under the lamp at noon, or, while the tank has no light field yet, those
    /// in the top half of the rock.
    fn lit_rock_sites(&self) -> Vec<(usize, usize)> {
        let sites = self.rock_sites();
        let fw = self.grid.w * FINE;
        if self.light.cell.len() != fw * self.grid.h * FINE {
            let rows: Vec<usize> = (0..self.grid.h)
                .filter(|&y| (0..self.grid.w).any(|x| self.grid.kind(x, y) == CellKind::Rock))
                .collect();
            let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else { return Vec::new() };
            let middle = (top * FINE + (bottom + 1) * FINE) / 2;
            return sites.into_iter().filter(|&(_, y)| y < middle).collect();
        }
        let noon = self.equip.lamp_output(43_200, self.clock.unix_s(self.step));
        let pool_m3 = self.volumes().pool_m3;
        let conc = self.pool.map(|a| a / pool_m3);
        let profile = row_profile_under(HEIGHT_FINE, &noon, &conc, &self.params, self.cfg.top_m());
        let field = light_from_profile(&self.fine(Layer::Rock), &profile, self.params.light.scatter);
        sites.into_iter().filter(|&(x, y)| LightField::par(&field.cell[y * fw + x]) > 0.0).collect()
    }

    /// Water volumes at the current water level.
    pub fn volumes(&self) -> Volumes {
        Volumes::with_front(&self.cfg, &self.grid, &self.front, &self.params, self.volume_factor)
    }

    /// The open water of the full tank (water level 1.0).
    pub(crate) fn full_pool_m3(&self) -> f64 {
        crate::fields::full_pool_m3(&self.cfg, &self.grid, self.front.n_porous())
    }

    /// The grid of a layer.
    pub fn layer_grid(&self, layer: Layer) -> &Grid {
        match layer {
            Layer::Rock => &self.grid,
            Layer::Front => &self.front,
        }
    }

    /// The first slot of a layer in the vectors indexed by slot: the slice's slots (surfaces
    /// and sand, then rock insides) come first, the front bed's follow.
    pub fn slot_base(&self, layer: Layer) -> usize {
        match layer {
            Layer::Rock => 0,
            Layer::Front => self.grid.n_slots(),
        }
    }

    /// The first glass tile's slot: the glass follows both layers' slots (`crate::glass`).
    pub fn glass_base(&self) -> usize {
        self.grid.n_slots() + self.front.n_slots()
    }

    /// The number of slots: both layers', then one per glass tile.
    pub fn n_slots(&self) -> usize {
        self.glass_base() + crate::glass::n_tiles(self.grid.w, self.grid.h)
    }

    /// Where a slot lies: in the rock layer's grid, the front layer's, or on the glass, with
    /// its number there.
    pub fn slot_place(&self, slot: usize) -> SlotPlace {
        let (rock, glass) = (self.grid.n_slots(), self.glass_base());
        if slot < rock {
            SlotPlace::Rock(slot)
        } else if slot < glass {
            SlotPlace::Front(slot - rock)
        } else {
            SlotPlace::Glass(slot - glass)
        }
    }

    /// The layer a slot of a layer's grid lies in and its number in that grid; for slots
    /// below `glass_base` only (the glass is no layer's: ask `slot_place`).
    pub fn place_of(&self, slot: usize) -> (Layer, usize) {
        debug_assert!(slot < self.glass_base(), "slot {slot} is on the glass");
        let base = self.grid.n_slots();
        if slot < base { (Layer::Rock, slot) } else { (Layer::Front, slot - base) }
    }

    /// Whether a slot is a rock inside.
    fn is_inside(&self, slot: usize) -> bool {
        match self.slot_place(slot) {
            SlotPlace::Rock(s) => self.grid.is_inside(s),
            SlotPlace::Front(s) => self.front.is_inside(s),
            SlotPlace::Glass(_) => false,
        }
    }

    /// Concentrations in the open water, mol/m³.
    pub fn conc_pool(&self) -> [f64; N_FIELDS] {
        let v = self.full_pool_m3() * self.volume_factor;
        self.pool.map(|a| a / v)
    }

    /// Events since the last call, oldest first.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// The whole world as bytes. Two worlds are the same exactly when these are equal. A
    /// pending solve nobody has delivered is solved here first (`settled_flow`), so a world
    /// whose solve was delivered and one that solves it itself give the same bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        if let Some(p) = &self.pending_flow
            && p.result.is_none()
            && let Some((apply_at, current, report)) = self.settled_flow()
        {
            let mut settled = self.clone();
            settled.pending_flow =
                Some(crate::hydro::PendingFlow { apply_at, input: None, result: Some((current, report)) });
            return settled.to_bytes();
        }
        postcard::to_allocvec(self).expect("a world always serialises")
    }

    /// Swaps the rules the world runs by. Derived values are rebuilt on the next step.
    /// Parameters that fail `Params::validate` are refused and the world is left as it was.
    pub fn replace_params(&mut self, params: Params) -> Result<(), String> {
        params.validate()?;
        self.params = params;
        // the light follows the saved profile by the rules in force, as it does after a reload
        self.light_from_profile();
        self.cache = None;
        Ok(())
    }

    /// Gives every species the program knows by name the program's stock of starter networks
    /// (`coral::species::built_in`), where the tank's differs: a tank made before a stock was
    /// hatched has none. Colonies keep their networks. Returns the names of the species
    /// whose stock was replaced.
    pub fn refresh_stock(&mut self) -> Vec<String> {
        let program = crate::coral::species::built_in();
        let mut replaced = Vec::new();
        for sp in &mut self.corals.species {
            if let Some(ours) = program.iter().find(|o| o.name == sp.name)
                && ours.stock != sp.stock
            {
                sp.stock = ours.stock.clone();
                replaced.push(sp.name.clone());
            }
        }
        replaced
    }

    /// Gives every species the program knows by name the program's values, stock and sheet
    /// (`coral::species::built_in`), where the tank's differ. Colonies keep what they hold
    /// and their networks. Returns the names of the species replaced.
    pub fn refresh_species(&mut self) -> Vec<String> {
        let program = crate::coral::species::built_in();
        let mut replaced = Vec::new();
        for sp in &mut self.corals.species {
            if let Some(ours) = program.iter().find(|o| o.name == sp.name)
                && ours != sp
            {
                *sp = ours.clone();
                replaced.push(sp.name.clone());
            }
        }
        replaced
    }

    /// Moves the wall clock by whole seconds without touching the state of the world.
    pub fn shift_clock(&mut self, seconds: i64) {
        self.clock.start_unix_s += seconds;
    }

    /// Everything the tank holds and ever held: water, pores and biomass, plus what left,
    /// minus what came in, plus the oxygen that went into water molecules. Constant.
    pub fn inventory(&self) -> Elements {
        let mut e = amounts_elements(&self.pool);
        for f in Field::ALL {
            e.add(field_elements(f).scaled(self.pore.f[f as usize].iter().sum()));
        }
        let biomass: f64 = self.reg.strains.iter().map(|s| s.total_c()).sum();
        e.add(biomass_elements().scaled(biomass));
        let bio_si: f64 = self.reg.strains.iter().map(|s| s.total_si()).sum();
        e.add(field_elements(Field::Opal).scaled(bio_si));
        e.add(self.corals.elements());
        e.add(self.animals.elements());
        e.add(self.food.elements());
        e.add(self.ledger.exported);
        e.add(self.ledger.imported.scaled(-1.0));
        e.o += self.ledger.water_o;
        e
    }

    /// How far the inventory has moved since `start`, relative to all the matter that is in
    /// the tank or has passed through it. The inventory itself can be a small difference of
    /// large flows, so comparing against it alone would exaggerate rounding.
    pub fn drift_since(&self, start: Elements) -> f64 {
        let now = self.inventory();
        let mut gross = amounts_elements(&self.pool.map(f64::abs));
        for f in Field::ALL {
            gross.add(field_elements(f).scaled(self.pore.f[f as usize].iter().sum::<f64>().abs()));
        }
        let biomass: f64 = self.reg.strains.iter().map(|s| s.total_c()).sum();
        gross.add(biomass_elements().scaled(biomass));
        let bio_si: f64 = self.reg.strains.iter().map(|s| s.total_si()).sum();
        gross.add(field_elements(Field::Opal).scaled(bio_si));
        gross.add(self.corals.elements());
        gross.add(self.animals.elements());
        gross.add(self.food.elements());
        gross.add(self.ledger.exported);
        gross.add(self.ledger.imported);
        gross.o += self.ledger.water_o.abs();
        let pairs = [
            (now.c - start.c, gross.c),
            (now.n - start.n, gross.n),
            (now.p - start.p, gross.p),
            (now.o - start.o, gross.o),
            (now.ca - start.ca, gross.ca),
            (now.si - start.si, gross.si),
        ];
        pairs.into_iter().map(|(d, g)| if g > 0.0 { d.abs() / g } else { 0.0 }).fold(0.0, f64::max)
    }

    /// Checks that no amount is NaN, infinite or negative, and names the first that is; also the
    /// light, the ledger, the growth tallies and every network weight. Not called on the step path
    /// of a release build: tools, tests and debug builds call it.
    pub fn check_finite(&self) -> Result<(), String> {
        let bad = |v: f64, may_be_negative: bool| !v.is_finite() || (!may_be_negative && v < -1e-12);
        for f in Field::ALL {
            let signed = f == Field::Alk;
            if bad(self.pool[f as usize], signed) {
                return Err(format!("open water {} is {}", f.name(), self.pool[f as usize]));
            }
            if let Some((slot, v)) = self.pore.f[f as usize].iter().enumerate().find(|(_, v)| bad(**v, signed)) {
                return Err(format!("pore water {} in slot {slot} is {v}", f.name()));
            }
        }
        self.food.check()?;
        for s in &self.reg.strains {
            if bad(s.pool_c, false) {
                return Err(format!("strain {} in open water is {}", s.id, s.pool_c));
            }
            if bad(s.pool_si, false) {
                return Err(format!("strain {} silica in open water is {}", s.id, s.pool_si));
            }
            if let Some((slot, v)) = s.pore_c.iter().enumerate().find(|(_, v)| bad(**v, false)) {
                return Err(format!("strain {} in slot {slot} is {v}", s.id));
            }
            if let Some((slot, v)) = s.pore_si.iter().enumerate().find(|(_, v)| bad(**v, false)) {
                return Err(format!("strain {} silica in slot {slot} is {v}", s.id));
            }
        }
        if !self.temp_c.is_finite() || !self.volume_factor.is_finite() {
            return Err("temperature or water level is not a number".into());
        }
        for s in &self.reg.strains {
            let n = &s.net;
            let weights = n.w1.iter().flatten().chain(&n.b1).chain(n.w2.iter().flatten()).chain(&n.b2);
            if let Some(v) = weights.copied().find(|v| !v.is_finite()) {
                return Err(format!("strain {} has a network weight of {v}", s.id));
            }
        }
        for (what, field) in [("light", &self.light), ("light of the front layer", &self.light_front)] {
            if let Some((cell, band, v)) = field.cell.iter().enumerate().find_map(|(cell, bands)| {
                bands.iter().enumerate().find(|(_, v)| !v.is_finite() || **v < 0.0).map(|(b, v)| (cell, b, *v))
            }) {
                return Err(format!("{what} in cell {cell}, band {band} is {v}"));
            }
        }
        if let Some((row, band, v)) = self.light_profile.iter().enumerate().find_map(|(row, bands)| {
            bands.iter().enumerate().find(|(_, v)| !v.is_finite() || **v < 0.0).map(|(b, v)| (row, b, *v))
        }) {
            return Err(format!("light profile in row {row}, band {band} is {v}"));
        }
        let l = &self.ledger;
        for (what, e) in [("imported", &l.imported), ("exported", &l.exported)] {
            for (element, v) in [("C", e.c), ("N", e.n), ("P", e.p), ("O", e.o), ("Ca", e.ca), ("Si", e.si)] {
                if !v.is_finite() {
                    return Err(format!("ledger: {element} {what} is {v}"));
                }
            }
        }
        if !l.water_o.is_finite() {
            return Err(format!("ledger: oxygen moved into water is {}", l.water_o));
        }
        let growth = self.growth_c.iter().chain(&self.best_amount);
        if let Some(v) = growth.copied().find(|v| !v.is_finite()) {
            return Err(format!("growth since the last mutation is {v}"));
        }
        if !self.plume_day.is_finite() {
            return Err("the corals' exchange with the water today is not a number".into());
        }
        // the corals' amounts, states and network weights
        self.corals.check([&self.grid, &self.front])?;
        self.animals.check()?;
        Ok(())
    }

    /// Checks that the parts of a world read from a file fit together: the grid matches the
    /// tank's size, and every vector indexed by cell, slot (rock insides included), block, lamp
    /// channel or strain has the length the rest of the world implies. Names the first that does not.
    pub fn check_shape(&self) -> Result<(), String> {
        self.cfg.validate().map_err(|e| e.to_string())?;
        let g = &self.grid;
        if g.w != self.cfg.length_cells || g.h != HEIGHT_CELLS {
            return Err(format!(
                "the grid is {} x {} cells, the tank {} x {HEIGHT_CELLS}",
                g.w, g.h, self.cfg.length_cells
            ));
        }
        for c in self.animals.foragers.iter().filter_map(|f| f.fish.as_ref()) {
            c.memory.check(g.w * FINE, g.h * FINE)?;
        }
        g.check()?;
        self.front.check().map_err(|e| format!("front layer: {e}"))?;
        // the front layer holds the sand bed the slice's sand gives, and rock only where
        // dead skeleton became rock: never sand elsewhere, never water in the bed
        let bed = front_bed(g);
        let sand = |grid: &Grid, i: usize| grid.kind(i % g.w, i / g.w) == CellKind::Sand;
        if (self.front.w, self.front.h) != (g.w, g.h) || (0..g.w * g.h).any(|i| sand(&self.front, i) != sand(&bed, i)) {
            return Err("the front layer is not the sand bed the slice's sand gives".into());
        }
        self.corals.check([g, &self.front])?;
        self.check_polyps()?;
        let cells = g.w * g.h;
        let n = self.n_slots();
        let blocks = n.div_ceil(BLOCK);
        let wrong = |what: &str, got: usize, want: usize| {
            if got == want { Ok(()) } else { Err(format!("{what} has {got} entries, not {want}")) }
        };
        if !self.current.fits(g.w, g.h) {
            return Err(format!(
                "the current does not fit a tank of {cells} cells, or holds numbers that are not finite"
            ));
        }
        if let Some(p) = &self.pending_flow
            && let Some((c, _)) = &p.result
            && !c.fits(g.w, g.h)
        {
            return Err(format!(
                "the pending current does not fit a tank of {cells} cells, or holds numbers that are not finite"
            ));
        }
        if !self.plume.fits(g.w, g.h) {
            return Err(format!("the plumes do not fit a tank of {cells} cells, or hold numbers that are not finite"));
        }
        // the light fields are rebuilt from the profile, not read: nothing to check in a file
        wrong("the light profile", self.light_profile.len(), HEIGHT_FINE)?;
        for f in Field::ALL {
            wrong(&format!("pore water {}", f.name()), self.pore.f[f as usize].len(), n)?;
        }
        for s in &self.reg.strains {
            wrong(&format!("strain {} in rock and sand", s.id), s.pore_c.len(), n)?;
            if !s.pore_si.is_empty() {
                wrong(&format!("strain {} silica in rock and sand", s.id), s.pore_si.len(), n)?;
            }
            wrong(&format!("strain {}'s map of blocks", s.id), s.active.len(), blocks)?;
        }
        let channels = self.equip.lamp.channels.len();
        wrong("the lamp caps", self.equip.lamp_caps.len(), channels)?;
        wrong("the moonlight's levels", self.equip.moon.levels.len(), channels)?;
        for (time, levels) in &self.equip.schedule.points {
            wrong(&format!("the lamp schedule at second {time}"), levels.len(), channels)?;
        }
        let tallies = self.growth_c.len();
        wrong("the tally of best growth", self.best_amount.len(), tallies)?;
        wrong("the tally of where growth was best", self.best_slot.len(), tallies)?;
        if let Some(slot) = self.best_slot.iter().flatten().find(|slot| **slot >= n) {
            return Err(format!("best growth is recorded in slot {slot} of {n}"));
        }
        Ok(())
    }

    /// Replaces `fraction` of the open water with fresh saltwater, as a water change command
    /// does, but as maintenance: no command is recorded. The water taken holds its share of
    /// the drifting eggs and larvae.
    pub fn automatic_water_change(&mut self, fraction: f64) {
        let fresh = initial_pool(&self.volumes(), &self.params);
        water_change(fraction, &mut self.pool, &fresh, &mut self.reg, &mut self.ledger);
        self.remove_drifting_share(fraction.clamp(0.0, 1.0));
    }

    /// Carries out a key holder's command, or rejects it and changes nothing.
    pub fn apply(&mut self, cmd: Command) -> Result<(), CommandError> {
        validate(&cmd, &self.cfg, self.equip.lamp.channels.len())?;
        let text = format!("{cmd:?}");
        let lamp_changed = matches!(
            cmd,
            Command::SetLampLevelCap { .. }
                | Command::SetLampStrength { .. }
                | Command::SetSchedule(_)
                | Command::SetUtcOffset { .. }
                | Command::SetMoonlight { .. }
        );
        match cmd {
            Command::Feed { grams } => feed(grams, &mut self.pool, &mut self.food, self.cfg.seed, self.step, &mut self.ledger, &self.params),
            Command::SetLampLevelCap { channel, cap } => self.equip.lamp_caps[channel] = cap,
            Command::SetLampStrength { surface_par } => self.equip.lamp.set_strength(surface_par),
            Command::SetSchedule(schedule) => self.equip.schedule = schedule,
            Command::SetAlkTarget { eq_m3 } => self.equip.doser.alk_target = eq_m3,
            Command::SetCaTarget { mol_m3 } => self.equip.doser.ca_target = mol_m3,
            Command::SetTempTarget { celsius } => self.equip.heater.target_c = celsius,
            Command::SetFeeder { times_s, grams } => self.equip.feeder = Feeder { times_s, grams },
            Command::SetSkimmer { on } => self.equip.skimmer.on = on,
            Command::SetWaterChanger { every_days, fraction } => {
                self.equip.changer = WaterChanger { every_days, fraction }
            }
            Command::WaterChange { fraction } => self.automatic_water_change(fraction),
            Command::SetUtcOffset { minutes } => self.clock.utc_offset_min = minutes,
            Command::SetMoonlight { lunar, levels, start_s, end_s } => {
                self.equip.moon = Moonlight { lunar, levels, start_s, end_s }
            }
            Command::AddCoral { species, form, brain, layer, x, y } => {
                let refused = CommandError::Refused;
                let Some(sp) = self.corals.species.iter().position(|s| s.name == species) else {
                    return Err(refused(format!("there is no coral species {species:?}")));
                };
                let Some(colour) = self.corals.species[sp].forms.iter().position(|f| f.name == form) else {
                    return Err(refused(format!("{species} has no colour form {form:?}")));
                };
                let net = match brain {
                    BrainChoice::Naive => crate::coral::brain::naive_net(),
                    BrainChoice::Stock(n) => {
                        let stock = &self.corals.species[sp].stock;
                        let Some(net) = stock.get(n as usize) else {
                            return Err(refused(format!(
                                "{species} has no stock network {n} (its stock holds {})",
                                stock.len()
                            )));
                        };
                        net.clone()
                    }
                };
                let id = self.add_shop_frag_with(sp, colour, net, layer, x, y).map_err(refused)?;
                self.events.push(Event::CoralAdded { id, step: self.step, species });
            }
            Command::SetTurbine { turbine, turnover_per_h } => {
                let k = (0..self.equip.pumps.len())
                    .filter(|&k| self.equip.pumps[k].kind == crate::flow::PumpKind::Turbine)
                    .nth(turbine)
                    .ok_or_else(|| CommandError::Refused(format!("there is no turbine {turbine}")))?;
                self.equip.pumps[k].rate_m3_s = turnover_per_h * self.cfg.gross_litres() / 1000.0 / 3600.0;
                // the water is solved anew with it, taking effect within the tank hour
                self.snapshot_flow();
            }
            Command::WipeGlass {} => {
                let g = self.glass_base();
                self.film_to_water(g..self.n_slots());
                self.glass_epoch += 1;
            }
            Command::RemoveCoral { id } => {
                if self.animals.polyps.iter().any(|p| p.colony == id) {
                    return Err(CommandError::Refused(format!("colony {id} is a polyp's tissue: remove the animal")));
                }
                let Some((layer, cells, elements)) = self.corals.remove([&self.grid, &self.front], id) else {
                    return Err(CommandError::Refused(format!("there is no colony {id}")));
                };
                self.ledger.exported.add(elements);
                self.shape_changed(layer, &cells);
                self.events.push(Event::CoralRemoved { id, step: self.step });
            }
            Command::CutStalk { id, stalk } => {
                let grids = [&self.grid, &self.front];
                let cut = self.corals.cut_stalk(grids, &self.cfg, id, stalk as usize).map_err(CommandError::Refused)?;
                self.ledger.exported.add(cut.elements);
                self.shape_changed(cut.layer, &cut.cells);
                let step = self.step;
                self.events.push(if cut.colony_gone {
                    Event::CoralRemoved { id, step }
                } else {
                    Event::CoralShrank { id, step, cells: cut.cells.len() as u32 }
                });
            }
            Command::Disturb { layer, x, y, radius_cells } => {
                self.corals.disturb(&mut self.pool, layer, x, y, radius_cells, &self.params);
                crate::animal::gramma::startle(self, x as f32, y as f32, radius_cells as f32);
            }
            Command::Presence { x, y } => {
                let until = self.step + crate::animal::keeper::STAYS_STEPS;
                self.keeper = Some(crate::animal::keeper::Keeper { x: x as u16, y: y as u16, until });
            }
            Command::AddAnimal { species, brain, layer, glass, x, y } => {
                let id = self.buy_forager(&species, brain, layer, glass, x, y).map_err(CommandError::Refused)?;
                self.events.push(Event::AnimalAdded { id, step: self.step, species });
            }
            Command::RemoveAnimal { id } if self.animals.polyps.iter().any(|p| p.id == id) => {
                let k = self.animals.polyps.iter().position(|p| p.id == id).expect("the polyp is there");
                self.remove_polyp(k);
                self.events.push(Event::AnimalRemoved { id, step: self.step });
            }
            Command::RemoveAnimal { id } => {
                let Some(k) = self.animals.foragers.iter().position(|f| f.a.id == id) else {
                    let why = if self.animals.list.iter().any(|a| a.id == id) {
                        "animals of a swarm cannot be taken out".to_string()
                    } else {
                        format!("there is no animal {id}")
                    };
                    return Err(CommandError::Refused(why));
                };
                let f = self.animals.foragers.remove(k);
                self.ledger.exported.add(crate::inventory::biomass_elements().scaled(f.carbon()));
                self.ledger.exported.add(crate::animal::shell_elements(f.shell_mol));
                self.ledger.exported.add(f.gut_elements());
                self.events.push(Event::AnimalRemoved { id, step: self.step });
            }
        }
        if lamp_changed {
            self.relight_now();
        }
        self.events.push(Event::Command { step: self.step, text });
        Ok(())
    }

    /// `Command::AddAnimal`: one simulated adult of the forager species `species`, sold in the
    /// shop, with starting rule dials and default state, set at the nearest fine cell within
    /// (x, y), ties to the first row by row, where it can stand: a surface of `layer` (rock or
    /// front), or with `glass` (front only) the inside of the front glass (`glass_slot`). It has
    /// the adult's carbon and half its greatest reserve, a signature drawn by the seed, the
    /// step and its id, and is booked as imported. Its id, or why it was refused: never for how many
    /// animals the tank holds (the keeper decides, and the tank shows what comes of it).
    fn buy_forager(
        &mut self,
        species: &str,
        _brain: BrainChoice,
        layer: crate::animal::Layer3,
        glass: bool,
        x: usize,
        y: usize,
    ) -> Result<u64, String> {
        use crate::animal::senses::{Spot, glass_slot, where_is};
        use crate::animal::{Forager, Layer3};
        const BUY_REACH: i64 = 4;
        const SALT_BUY: u64 = 0xA41D_0003;
        let Some(sp) = self.animals.defs.iter().position(|d| d.name == species) else {
            return Err(format!("there is no animal species {species:?}"));
        };
        let def = self.animals.defs[sp].clone();
        let Some(fd) = def.forager.as_ref().filter(|fd| fd.sold) else {
            return Err(format!("{species} is not sold in the shop"));
        };
        if glass && !fd.walks_glass {
            return Err(format!("a {species} cannot stand on the glass"));
        }
        if glass && layer != Layer3::Front {
            return Err("the glass belongs to the front layer".into());
        }
        if def.gramma.is_some() {
            return crate::animal::gramma::buy(self, layer, x, y);
        }
        let (fw, fh) = ((self.grid.w * FINE) as i64, HEIGHT_FINE as i64);
        let stands = |fx: usize, fy: usize| match (layer, glass) {
            (_, true) => glass_slot(self, fx, fy).is_some(),
            (Layer3::Rock | Layer3::Front, false) => matches!(where_is(self, layer, fx, fy), Spot::Surface { .. }),
            (Layer3::Back, false) => false,
        };
        let (cx, cy) = (x.min(i64::MAX as usize) as i64, y.min(i64::MAX as usize) as i64);
        let mut best: Option<(i64, usize, usize)> = None;
        for fy in (cy - BUY_REACH).max(0)..=(cy + BUY_REACH).min(fh - 1) {
            for fx in (cx - BUY_REACH).max(0)..=(cx + BUY_REACH).min(fw - 1) {
                let d2 = (fx - cx).pow(2) + (fy - cy).pow(2);
                if d2 > BUY_REACH * BUY_REACH || best.is_some_and(|b| b.0 <= d2) {
                    continue;
                }
                if stands(fx as usize, fy as usize) {
                    best = Some((d2, fx as usize, fy as usize));
                }
            }
        }
        let Some((_, fx, fy)) = best else {
            let what = if glass { "glass" } else { "surface" };
            return Err(format!("no {what} here to stand on"));
        };
        if def.berghia.is_some() {
            return crate::animal::berghia::buy(self, layer, fx, fy);
        }
        let id = self.animals.next_id;
        let mut f = Forager::of(&def, sp as u16, id);
        f.a.female = crate::animal::spawn::female_of(&def, self.cfg.seed, id);
        (f.a.layer, f.a.on_glass) = (layer, glass);
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.reserve = 0.5 * def.body.reserve_max * def.body.c_adult;
        f.a.age_s = def.stages.iter().take(def.stages.len().saturating_sub(1)).map(|s| s.days).sum::<f64>() * 86_400.0;
        let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_BUY, self.step, id);
        f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
        let sigma = self.params.animal.scent_individual as f32;
        f.a.signature = std::array::from_fn(|_| sigma * rng.gauss() as f32);
        self.ledger.imported.add(crate::inventory::biomass_elements().scaled(f.a.carbon()));
        self.ledger.imported.add(crate::animal::shell_elements(f.shell_mol));
        self.animals.next_id += 1;
        self.animals.foragers.push(f);
        Ok(id)
    }

    pub(crate) fn build_cache(&self) -> Cache {
        let vol = self.volumes();
        let p = &self.params;
        // Everything that follows a layout is built for each layer with that layer's depth,
        // the front's with its slots numbered on from the slice's. No pair joins the layers.
        let (front, base) = (&self.front, self.grid.n_slots() as u32);
        let front_vol = Volumes::of_front(&self.cfg, front, p);
        // Water cells that corals fill are no water to exchange with, to land from or to
        // flow through: every list below asks the layer's mask.
        let (filled, filled_front) = (self.filled(Layer::Rock), self.filled(Layer::Front));
        let [flow, front_flow] = self.speeds();
        // the water behind the rock, in the back layer's first slab: nothing stands in it
        let (w, h) = (self.grid.w, self.grid.h);
        let behind = Flow { speed: (0..w * h).map(|i| self.current.speed(BACK_SLABS.start, i % w, i / w)).collect() };
        // the water in front of the rock: the front layer's last slab, still where the front
        // layer is solid there
        let before = Flow::of_band(&self.current, FRONT_SLABS.end - 1..FRONT_SLABS.end, front);
        let mut pairs = self.grid.porous_pairs();
        pairs.extend(front.porous_pairs().into_iter().map(|(a, b)| (a + base, b + base)));
        let mut diffusion = pore_pairs_open(&self.grid, &filled, &vol, p);
        diffusion.extend(
            pore_pairs_open(front, &filled_front, &front_vol, p).into_iter().map(|(a, b, k)| (a + base, b + base, k)),
        );
        let mut contacts = surface_contacts_open(&self.grid, &filled, &flow, Some((&before, &behind)), &vol, p);
        contacts.extend(
            surface_contacts_open(front, &filled_front, &front_flow, None, &front_vol, p)
                .into_iter()
                .map(|(s, k)| (s + base, k)),
        );
        // the glass meets the water at the pane, the front layer's first slab
        let at_pane = Flow::of_band(&self.current, FRONT_SLABS.start..FRONT_SLABS.start + 1, front);
        let glass = self.glass_base();
        contacts.extend(crate::transport::glass_contacts(&self.cfg, front, &filled_front, &at_pane, glass, &vol, p));
        let contact_excess = if self.plume.is_empty() {
            Vec::new()
        } else {
            let masks = [filled.clone(), filled_front.clone()];
            contacts.iter().map(|(slot, _)| self.film_excess(*slot as usize, &masks)).collect()
        };
        let mut lifting = lift_sites(&self.grid, &filled, &flow, p);
        lifting.extend(lift_sites(front, &filled_front, &front_flow, p).into_iter().map(|(s, k)| (s + base, k)));
        let mut landing = landing_sites_open(&self.grid, &filled, &flow, &vol, p);
        landing.extend(
            landing_sites_open(front, &filled_front, &front_flow, &front_vol, p)
                .into_iter()
                .map(|(s, k)| (s + base, k)),
        );
        let mut mix = sand_mix_pairs(&self.grid, &vol, p);
        mix.extend(sand_mix_pairs(front, &front_vol, p).into_iter().map(|(a, b, k)| (a + base, b + base, k)));
        // settling counts a slot's area in cell faces of the slice; a face of the front layer
        // is as much smaller as the layer is less deep
        let face = front_vol.face_m2 / vol.face_m2;
        let mut surface = surface_slots_open(&self.grid, &filled, &vol, p);
        surface.extend(
            surface_slots_open(front, &filled_front, &front_vol, p)
                .into_iter()
                .map(|(s, faces)| (s + base as usize, faces * face)),
        );
        // a glass tile is settled on over its open area, as many of the slice's cell faces
        let tile_m2 = crate::glass::tile_area_m2(&self.cfg);
        surface.extend((0..crate::glass::n_tiles(front.w, front.h)).filter_map(|t| {
            let share = crate::glass::open_share(front, Some(&filled_front), t);
            (share > 0.0).then(|| (glass + t, share * tile_m2 / vol.face_m2))
        }));
        let (pool_sites, pool_pairs, burrow_pairs) = self.pool_sites();
        let mut cache = Cache {
            pool_sites,
            rock_holes: self.rock_holes(),
            pool_pairs,
            burrow_pairs,
            full_pool_m3: self.full_pool_m3(),
            pairs,
            diffusion,
            contacts,
            contact_excess,
            landing,
            lifting,
            mix,
            surface,
            creep_inside: {
                let mut inside = creep_pairs(&self.grid, &vol, p);
                inside.extend(creep_pairs(front, &front_vol, p).into_iter().map(|(a, b, k)| (a + base, b + base, k)));
                inside
            },
            slot_light: Vec::new(),
            face_light: Vec::new(),
            foreign: self.corals.foreign(),
            coral_contacts: self.corals.contacts(),
            slot_par: Vec::new(),
            pool_light: [0.0; N_BANDS],
            dark: false,
            films_lit: false,
            attach_slot: Vec::new(),
            vol,
        };
        self.derive_light(&mut cache);
        cache
    }

    /// Light at every slot (none in a rock inside) and the mean light of the open water, from
    /// `self.light` and `self.light_profile`.
    fn derive_light(&self, cache: &mut Cache) {
        self.derive_film_light(cache);
        cache.face_light = (0..self.corals.colonies.len()).map(|c| self.face_light(c)).collect();
    }

    /// The part of `derive_light` only the microbes read.
    fn derive_film_light(&self, cache: &mut Cache) {
        cache.slot_light = self.slot_light(self.n_slots());
        cache.slot_par = cache.slot_light.iter().map(LightField::par).collect();
        cache.pool_light = self.pool_light();
        cache.films_lit = true;
    }

    /// The slice's light on the environment's cells: per cell the mean over its fine cells
    /// that hold water.
    pub fn light_cells(&self) -> LightField {
        self.light.coarsen(&self.fine(Layer::Rock))
    }

    /// The unshadowed light of each row of environment cells.
    pub fn profile_rows(&self) -> Vec<[f32; N_BANDS]> {
        coarse_profile(&self.light_profile)
    }

    /// A world from the bytes `to_bytes` gave, with the light of both layers rebuilt from the
    /// saved row profile, and every species the program knows by name given the program's
    /// sheet (which is not saved). The world is as the file had it: check it (`check_shape`,
    /// `check_finite`) before use if the bytes are not trusted.
    pub fn from_bytes(bytes: &[u8]) -> Result<World, postcard::Error> {
        let mut world: World = postcard::from_bytes(bytes)?;
        for sp in &mut world.corals.species {
            sp.sheet = crate::coral::sheet::built_in(&sp.name).unwrap_or_default();
        }
        world.corals.refresh_scents();
        world.animals.defs = crate::animal::species::built_in_animals();
        let surface_par = world.params.equipment.surface_par;
        world.equip.gain_warm_channel(surface_par);
        // a grid that does not fit its own size cannot be lit; `check_shape` will refuse it
        if world.grid.check().is_ok() && world.front.check().is_ok() {
            world.light_from_profile();
            world.faces = FaceShares::compute(&world.grid, &world.cfg, world.params.light.scatter);
        }
        Ok(world)
    }

    /// What the solve of the water needs from the tank (`crate::hydro`): rock, sand, the pumps
    /// and the corals. Each colony stands in each environment cell it takes fine cells of as a
    /// block: the share of the cell's four fine cells it takes, over its own depth
    /// (`Colony::depth_m`) centred on the depth the page draws its layer at (`DRAW_DEPTH`).
    pub fn flow_input(&self) -> crate::hydro::FlowInput {
        let mut corals = Vec::new();
        for c in &self.corals.colonies {
            let half = c.depth_m / 2.0 / self.cfg.depth_m;
            let middle = crate::config::DRAW_DEPTH[c.layer as usize];
            let mut cells: std::collections::BTreeMap<(usize, usize), u32> = std::collections::BTreeMap::new();
            for cell in &c.cells {
                *cells.entry((cell.y as usize / FINE, cell.x as usize / FINE)).or_default() += 1;
            }
            for ((ey, ex), n) in cells {
                corals.push(crate::hydro::CoralBlock {
                    layer: c.layer,
                    ex,
                    ey,
                    share: (n as f64 / (FINE * FINE) as f64).min(1.0),
                    depth_from: middle - half,
                    depth_to: middle + half,
                });
            }
        }
        crate::hydro::FlowInput {
            rock: self.grid.clone(),
            front: self.front.clone(),
            depth_m: self.cfg.depth_m,
            height_m: self.grid.h as f64 * crate::config::CELL_M,
            corals,
            pumps: self.equip.pumps.clone(),
        }
    }

    /// The day's solve not yet solved: the step its field applies at, and what it needs.
    pub fn flow_job(&self) -> Option<(u64, &crate::hydro::FlowInput)> {
        let p = self.pending_flow.as_ref()?;
        if p.result.is_some() {
            return None;
        }
        p.input.as_ref().map(|i| (p.apply_at, i))
    }

    /// Hands in the solve of the pending day's water (`hydro::solve_flow` of `flow_job`'s
    /// input), solved elsewhere; ignored unless a solve for `apply_at` is pending.
    pub fn deliver_flow(&mut self, apply_at: u64, current: Current, report: crate::hydro::Report) {
        if let Some(p) = self.pending_flow.as_mut()
            && p.apply_at == apply_at
            && p.result.is_none()
        {
            p.result = Some((current, report));
        }
    }

    /// The pending field, solved from its input here if nobody has delivered it: the step it
    /// applies at, the field, and how its solve ended. Reads only.
    pub fn settled_flow(&self) -> Option<(u64, Current, crate::hydro::Report)> {
        let p = self.pending_flow.as_ref()?;
        let (current, report) = match (&p.result, &p.input) {
            (Some((c, r)), _) => (c.clone(), r.clone()),
            (None, Some(input)) => {
                let (c, _, r) = crate::hydro::solve_flow(input, &self.params.hydro, None);
                (c, r)
            }
            (None, None) => return None,
        };
        Some((p.apply_at, current, report))
    }

    /// The end of a day: pumps whose cell has become rock or sand, or whose jet the solve could
    /// not run (its solve cell, environment cells merged by `hydro.cell_merge`, or the next one
    /// along its jet counts as rock or sand), move to the nearest water cell of their layer
    /// where the jet runs, and the tank's state is taken for the day's solve.
    fn snapshot_flow(&mut self) {
        let mut input = self.flow_input();
        let g = crate::hydro::build(&input, &self.params.hydro);
        for k in 0..self.equip.pumps.len() {
            let pump = self.equip.pumps[k].clone();
            // the layer's cells (the back layer is water: the slice's grid only sizes it)
            let grid = if (pump.depth as f64) < crate::config::FRONT_SHARE { &self.front } else { &self.grid };
            let (x, y) = (pump.x.min(grid.w - 1), pump.y.min(grid.h - 1));
            let at = |xx: usize, yy: usize| crate::flow::Pump { x: xx, y: yy, ..pump.clone() };
            let fits = |xx: usize, yy: usize| {
                let in_layer = (pump.depth as f64) >= crate::config::FRONT_SHARE + crate::config::ROCK_SHARE
                    || grid.kind(xx, yy) == CellKind::Water;
                in_layer && crate::hydro::jet_fits(&g, &at(xx, yy))
            };
            if fits(x, y) {
                continue;
            }
            // the nearest such cell, by distance, the first in a fixed order
            let mut best: Option<(usize, usize, usize)> = None;
            for yy in 0..grid.h {
                for xx in 0..grid.w {
                    let d = (xx as i64 - x as i64).pow(2) as usize + (yy as i64 - y as i64).pow(2) as usize;
                    if best.is_none_or(|b| d < b.0) && fits(xx, yy) {
                        best = Some((d, xx, yy));
                    }
                }
            }
            if let Some((_, nx, ny)) = best {
                self.equip.pumps[k].x = nx;
                self.equip.pumps[k].y = ny;
                input.pumps[k] = self.equip.pumps[k].clone();
                self.events.push(Event::PumpMoved {
                    kind: pump.kind,
                    from: (pump.x, pump.y),
                    to: (nx, ny),
                    step: self.step,
                });
            }
        }
        self.pending_flow = Some(crate::hydro::PendingFlow {
            apply_at: self.step + 1 + self.params.hydro.apply_after_steps,
            input: Some(input),
            result: None,
        });
    }

    /// The day's field takes effect, solved here if nobody has delivered it. Returns whether
    /// the current changed hands (the caches that follow it are then stale).
    fn apply_flow(&mut self) -> bool {
        let Some(p) = self.pending_flow.take_if(|p| p.apply_at <= self.step) else { return false };
        let (current, report) = match (p.result, p.input) {
            (Some(done), _) => done,
            (None, Some(input)) => {
                let (c, _, r) = crate::hydro::solve_flow(&input, &self.params.hydro, None);
                (c, r)
            }
            (None, None) => return false,
        };
        self.current = current;
        self.events.push(Event::FlowRefreshed {
            step: self.step,
            iterations: report.iterations as u32,
            converged: report.converged,
        });
        true
    }

    /// The speed of the water in every cell of the two layers that hold corals, rock and sand,
    /// `[rock layer, front layer]`: the mean over the layer's slabs of the current, 0 in rock
    /// and sand and in cells corals fill.
    pub fn speeds(&self) -> [Flow; 2] {
        [Flow::of_band(&self.current, ROCK_SLABS, &self.grid), Flow::of_band(&self.current, FRONT_SLABS, &self.front)]
    }

    /// The speed of the rock layer's water at an environment cell, m/s: 0 in rock and sand.
    pub fn speed_rock(&self, ex: usize, ey: usize) -> f32 {
        if self.grid.kind(ex, ey) != CellKind::Water {
            return 0.0;
        }
        self.current.band_speed(ROCK_SLABS, ex, ey, None)
    }

    /// The speed of the front layer's water at an environment cell, m/s.
    pub fn speed_front(&self, ex: usize, ey: usize) -> f32 {
        if self.front.kind(ex, ey) != CellKind::Water {
            return 0.0;
        }
        self.current.band_speed(FRONT_SLABS, ex, ey, None)
    }

    /// The speed of the water just behind the rock layer at an environment cell, m/s.
    pub fn speed_back(&self, ex: usize, ey: usize) -> f32 {
        self.current.speed(BACK_SLABS.start, ex, ey)
    }

    /// The current's vector in m/s at an environment cell of a layer (x to the right, y down,
    /// z to the back), the mean over the layer's slabs; nothing where the cell is not open
    /// water.
    pub fn current_at(&self, layer: Layer, ex: usize, ey: usize) -> [f32; 3] {
        let (grid, slabs) = match layer {
            Layer::Rock => (&self.grid, ROCK_SLABS),
            Layer::Front => (&self.front, FRONT_SLABS),
        };
        if !grid.is_open(ex, ey, &self.filled(layer)) {
            return [0.0; 3];
        }
        self.current.band_vector(slabs, ex, ey)
    }

    /// `current_at` of every environment cell of a layer, row by row: the layer's filled cells
    /// are worked out once.
    pub fn layer_current(&self, layer: Layer) -> Vec<[f32; 3]> {
        let (grid, slabs) = match layer {
            Layer::Rock => (&self.grid, ROCK_SLABS),
            Layer::Front => (&self.front, FRONT_SLABS),
        };
        let filled = self.filled(layer);
        (0..grid.w * grid.h)
            .map(|i| {
                let (x, y) = (i % grid.w, i / grid.w);
                if grid.is_open(x, y, &filled) { self.current.band_vector(slabs.clone(), x, y) } else { [0.0; 3] }
            })
            .collect()
    }

    /// The mean of `current_at` over the distinct open environment cells that hold or touch (4
    /// neighbours) a cell of the colony; nothing if there is none.
    pub fn colony_current(&self, colony: usize) -> [f32; 3] {
        self.colony_current_in(&self.corals.colonies[colony], &CurrentTables::new(self))
    }

    /// `colony_current` of every colony, in the order of `corals.colonies`, with the tables
    /// they share made once.
    pub fn colony_currents(&self) -> Vec<[f32; 3]> {
        let tables = CurrentTables::new(self);
        self.corals.colonies.iter().map(|c| self.colony_current_in(c, &tables)).collect()
    }

    fn colony_current_in(&self, c: &Colony, tables: &CurrentTables) -> [f32; 3] {
        let (grid, filled, slabs) = match c.layer {
            Layer::Rock => (&self.grid, &tables.filled[0], ROCK_SLABS),
            Layer::Front => (&self.front, &tables.filled[1], FRONT_SLABS),
        };
        let mut seen = std::collections::BTreeSet::new();
        for cell in &c.cells {
            let (ex, ey) = (cell.x as usize / FINE, cell.y as usize / FINE);
            seen.insert((ex, ey));
            for n in grid.neighbours(ex, ey) {
                seen.insert(n);
            }
        }
        let open: Vec<_> = seen.into_iter().filter(|(x, y)| grid.is_open(*x, *y, filled)).collect();
        if open.is_empty() {
            return [0.0; 3];
        }
        let mut sum = [0.0f64; 3];
        for (x, y) in &open {
            let v = self.current.band_vector(slabs.clone(), *x, *y);
            for k in 0..3 {
                sum[k] += v[k] as f64;
            }
        }
        let n = open.len() as f64;
        [(sum[0] / n) as f32, (sum[1] / n) as f32, (sum[2] / n) as f32]
    }

    /// The lamp's photon flux per band at the water surface at a step: the day's programme
    /// and the moonlight for that step's time of day and real date.
    pub fn lamp_at(&self, step: u64) -> [f64; N_BANDS] {
        self.equip.lamp_output(self.clock.second_of_day(step), self.clock.unix_s(step))
    }

    /// The water cells of a layer that corals fill (`Occupancy::filled`), per environment
    /// cell; empty while the layer holds no coral cell.
    pub fn filled(&self, layer: Layer) -> Vec<bool> {
        let occ = &self.corals.occ[layer as usize];
        if occ.is_empty() {
            return Vec::new();
        }
        let (w, h) = (occ.w / FINE, occ.h / FINE);
        (0..w * h).map(|i| occ.filled(i % w, i / w)).collect()
    }

    /// Sets a frag of a coral species at the fine cell (x, y) of `layer`
    /// (`Corals::add_frag`), with the network of a coral that has learnt nothing, and tells
    /// the world about the new shape. Returns the colony's id.
    pub fn add_frag(&mut self, species: usize, form: usize, layer: Layer, x: usize, y: usize) -> Result<u32, String> {
        self.add_frag_with(species, form, crate::coral::brain::naive_net(), layer, x, y)
    }

    /// As `add_frag`, with the network the frag comes with.
    pub fn add_frag_with(
        &mut self,
        species: usize,
        form: usize,
        net: Net,
        layer: Layer,
        x: usize,
        y: usize,
    ) -> Result<u32, String> {
        self.add_frag_of(species, form, net, layer, x, y, crate::coral::frag::Frag::Small)
    }

    /// Sets the 5 cm frag a keeper sets (`coral::frag::shop_frag`), with the network it comes
    /// with: what `Command::AddCoral`, the hatchery and the placing tool set.
    pub fn add_shop_frag_with(
        &mut self,
        species: usize,
        form: usize,
        net: Net,
        layer: Layer,
        x: usize,
        y: usize,
    ) -> Result<u32, String> {
        self.add_frag_of(species, form, net, layer, x, y, crate::coral::frag::Frag::Shop)
    }

    #[allow(clippy::too_many_arguments)]
    fn add_frag_of(
        &mut self,
        species: usize,
        form: usize,
        net: Net,
        layer: Layer,
        x: usize,
        y: usize,
        frag: crate::coral::frag::Frag,
    ) -> Result<u32, String> {
        let (id, cells) = self.corals.add_frag_of(
            &self.cfg,
            [&self.grid, &self.front],
            &mut self.ledger,
            species,
            form,
            net,
            layer,
            x,
            y,
            self.step,
            &self.params,
            frag,
        )?;
        self.shape_changed(layer, &cells);
        Ok(id)
    }

    /// The open water as the corals meet it now: concentrations, drifting cells (mol C per
    /// m³) and the aragonite saturation.
    /// `drift_c` replaces the tank's own drifting cells where the water is held
    /// (`step_corals_only`).
    fn coral_water(&self, pool_m3: f64, drift_c: Option<f64>) -> ([f64; N_FIELDS], f64, Saturation) {
        let conc = self.pool.map(|a| a / pool_m3);
        let drifting: f64 = match drift_c {
            Some(c) => c * pool_m3,
            None => self.reg.strains.iter().map(|s| s.pool_c).sum(),
        };
        let ph = &self.params.physics;
        let solve = |dic: f64, alk: f64, ca: f64| {
            crate::carbonate::solve(dic, alk, ca, self.temp_c, ph.salinity, ph.rho_sw).omega_arag
        };
        let at = [conc[Field::Dic as usize], conc[Field::Alk as usize], conc[Field::Ca as usize]];
        let open = solve(at[0], at[1], at[2]);
        // How the saturation follows a little more of each of the three where a plume lies
        // over the open water: its slope there, from one more solve each (a plume's excess is
        // small beside the open water's, so the slope serves; a solve for every patch of every
        // coral would not be paid for by what it adds). Without plumes nothing asks for it.
        let mut per = [0.0; 3];
        if !self.plume.is_empty() {
            for k in 0..3 {
                let step = (at[k].abs() * 1e-3).max(1e-9);
                let mut more = at;
                more[k] += step;
                per[k] = (solve(more[0], more[1], more[2]) - open) / step;
            }
        }
        let omega = Saturation { open, per };
        (conc, drifting / pool_m3, omega)
    }

    /// The open water now and its drifting cells, mol C per m³, as the corals feed from it.
    pub(crate) fn food_in_water(&self) -> ([f64; N_FIELDS], f64) {
        let (conc, drift_c, _) = self.coral_water(self.volumes().pool_m3, None);
        (conc, drift_c)
    }

    /// What every cell of colony `i` meets, given the light on its faces and `coral_water`.
    fn patch_envs(
        &self,
        i: usize,
        face_light: &[[f32; N_BANDS]],
        (conc, drift_c, omega): &([f64; N_FIELDS], f64, Saturation),
    ) -> Vec<PatchEnv> {
        let c = &self.corals.colonies[i];
        let sp = &self.corals.species[c.species as usize];
        let fine = self.fine(c.layer);
        let area = c.patch_area_m2(sp);
        // a soft coral's polyps add tissue area to its stalks' top rows, an anemone's tentacles
        // to its crown cells
        let crowns = sp
            .soft
            .as_ref()
            .map(|so| crown_areas(c, so))
            .or_else(|| sp.anemone.as_ref().map(|an| crate::coral::anemone::crown_areas(c, an)));
        let half = c.depth_m / 2.0 / self.cfg.depth_m;
        let middle = crate::config::DRAW_DEPTH[c.layer as usize];
        let span = (middle - half, middle + half);
        c.cells
            .iter()
            .zip(face_light)
            .enumerate()
            .map(|(k, (cell, light))| {
                let crown_m2 = crowns.as_ref().map_or(0.0, |areas| areas[k]);
                let (x, y) = (cell.x as usize, cell.y as usize);
                let (ex, ey) = (x / FINE, y / FINE);
                // the open water with the other colonies' plumes at the cell, never its own;
                // and the saturation of that water (a neighbour that calcifies upstream has
                // taken alkalinity and calcium out of it)
                let open = conc;
                let conc = if self.plume.is_empty() {
                    *conc
                } else {
                    over_pool(conc, &self.plume.excess(c.layer, ex, ey, Some(c.id)))
                };
                let omega = omega.with(open, &conc);
                // the water at the cell over the colony's own depth: the day's solve has the
                // colony in it, slowed between its branches
                let flow_m_s = self.current.span_speed(span.0, span.1, ex, ey) as f64;
                PatchEnv {
                    light: *light,
                    flow_m_s,
                    conc,
                    drift_c: *drift_c,
                    temp_c: self.temp_c,
                    omega,
                    area_m2: if touches_water(&fine, x, y) { area + crown_m2 } else { 0.0 },
                    crown_m2: if touches_water(&fine, x, y) { crown_m2 } else { 0.0 },
                    in_reach: false,
                    prey_c: 0.0,
                }
            })
            .collect()
    }

    /// The light's turn of a step: every `LIGHT_EVERY` steps the row profile and both layers'
    /// light follow the lamp and the open water. With the lamp off the field is all zero and
    /// need not be recomputed.
    /// `films`: whether microbes live in this step; where none do (`step_corals_only`), their
    /// light is left as it was, and worked out by the first step in which they do.
    fn light_turn(&mut self, cache: &mut Cache, pool_m3: f64, films: bool) {
        if films && !cache.films_lit {
            self.derive_film_light(cache);
        }
        if self.step.is_multiple_of(LIGHT_EVERY) {
            let top = self.lamp_at(self.step);
            let lamp_off = top.iter().all(|v| *v == 0.0);
            if !(lamp_off && cache.dark) {
                let conc = self.pool.map(|a| a / pool_m3);
                self.light_profile = row_profile_under(HEIGHT_FINE, &top, &conc, &self.params, self.cfg.top_m());
                self.light_from_profile();
                if films {
                    self.derive_light(cache);
                } else {
                    cache.face_light = (0..self.corals.colonies.len()).map(|c| self.face_light(c)).collect();
                    cache.films_lit = false;
                }
                cache.dark = lamp_off;
            }
        }
    }

    /// The corals' turn of a step: every patch's network, every step; the bodies once a
    /// minute; tips and stalks once an hour. Returns whether a shape changed. `held` is the
    /// water of a side world (`step_corals_only`): it is put back before the bodies' step,
    /// and its drifting cells stand for the tank's.
    fn corals_turn(&mut self, cache: &Cache, pool_m3: f64, held: Option<&HeldWater>) -> bool {
        let body_now = self.step % COR_EVERY == 2;
        if let (Some(water), true) = (held, body_now) {
            self.hold_water_in(pool_m3, water);
        }
        // 5a. Every patch's network, every step.
        let sensed = self.sense(cache, pool_m3, held.map(|w| w.drift_c));
        // 5b. The corals' bodies, once a minute.
        let mut shapes_changed = match &sensed {
            Some(sensed) if body_now => {
                self.coral_step(sensed, &cache.coral_contacts, held.map(|w| (w.drift_c * pool_m3, w.prey_c)))
            }
            _ => false,
        };
        // 5c. Stony corals' tips and soft corals' stalks, once an hour; then larvae.
        if self.step % GROW_EVERY == 2 {
            shapes_changed |= self.grow_corals();
            if let Some(sensed) = &sensed {
                shapes_changed |= self.spawn_corals(sensed);
            }
        }
        // 5d. Pieces of soft coral and polyps adrift, every step; then the polyps follow
        // their pieces.
        if !self.corals.adrift.is_empty() {
            let events_from = self.events.len();
            for (layer, cells) in crate::coral::drift::drift_step(self) {
                self.shape_changed(layer, &cells);
                shapes_changed = true;
            }
            if !self.animals.polyps.is_empty() {
                self.polyps_after_drift(events_from);
            }
        }
        shapes_changed
    }

    /// The share of what they ask that the animals breathing the open water (single animals,
    /// pools that do not burrow, foragers, the larvae) get over a body step of `dt_s`: at most
    /// `coral.uptake_share` of the open water's oxygen together.
    pub(crate) fn open_water_o2_share(&self, dt_s: f64) -> f64 {
        let dt_d = dt_s / 86_400.0;
        let temp_for = |sp: u16| -> Option<(f64, f64)> {
            let b = &self.animals.defs.get(sp as usize)?.body;
            Some((b.resp_25, b.q10.powf((self.temp_c - 25.0) / 10.0)))
        };
        let swarm_o2: f64 = self
            .animals
            .list
            .iter()
            .filter_map(|a| {
                let (r, t) = temp_for(a.species)?;
                Some(r * t * a.carbon() * dt_d)
            })
            .sum();
        let pool_o2: f64 = self
            .animals
            .pools
            .iter()
            .filter(|p| {
                // a burrow pool breathes its pore water (`pools_turn_with_o2`)
                self.animals.defs.get(p.species as usize).and_then(|d| d.pool.as_ref()).is_none_or(|d| d.reach != crate::animal::species::Reach::Burrow)
            })
            .filter_map(|p| {
                let (r, t) = temp_for(p.species)?;
                Some(r * t * p.carbon() * dt_d)
            })
            .sum();
        let forager_o2: f64 = self
            .animals
            .foragers
            .iter()
            .filter_map(|f| {
                let (r, t) = temp_for(f.a.species)?;
                let mult = crate::animal::crab::resp_mult(self.animals.defs.get(f.a.species as usize)?, f);
                Some(r * mult * t * f.a.carbon() * dt_d)
            })
            .sum();
        let water_o2 = crate::animal::larvae::water_o2_asked(&self.animals.water, &self.animals.defs, self.temp_c, dt_s);
        let total_asked = swarm_o2 + pool_o2 + forager_o2 + water_o2 + crate::animal::nursery::o2_asked(self, dt_s);
        let avail = self.pool[Field::O2 as usize].max(0.0) * self.params.coral.uptake_share;
        if avail <= 0.0 {
            0.0
        } else if total_asked > avail {
            avail / total_asked
        } else {
            1.0
        }
    }

    /// The animals' turn of a step (design sections 1 to 6; design 2026-12-08). Every step each
    /// animal senses what its species' rule reads (`animal::senses::sense_rule`), the rule
    /// answers by its dials (`Rule::decide`) and it moves (`move_animal`); this is worked out for
    /// all animals side by side from the world as it stands, and applied in list order: an
    /// animal that reaches the overflow leaves the tank (booked as exported). On the corals'
    /// body steps (`step % COR_EVERY == 2`), in list order and each booked before the next is
    /// looked at, every animal eats (`intake`), breathes, grows and may die (`body_step`), and
    /// breeds (`breed`); its young stand right after it in the list. The animals together
    /// breathe at most `coral.uptake_share` of the open water's oxygen in a body step, by what
    /// each asks.
    /// Last, on the body steps, the open water's gametes and larvae (`water_turn`). The
    /// polyps come first: they age, are touched and decide every step, and once an hour, with
    /// the corals' growth (`step % GROW_EVERY == 2`), they creep, tear, grow and let go
    /// (`polyps_hour`). Returns whether a shape changed (the caller drops its cache).
    pub(crate) fn animals_turn(&mut self, cache: &Cache) -> bool {
        let mut shapes_changed = false;
        if !self.animals.polyps.is_empty() {
            for p in &mut self.animals.polyps {
                p.age_s += DT_S;
            }
            self.touch_polyps();
            self.polyps_turn(cache);
            if self.step % GROW_EVERY == 2 {
                shapes_changed = self.polyps_hour();
            }
        }
        let dt_s = COR_EVERY as f64 * DT_S;
        let o2_share = if self.step % COR_EVERY == 2 { self.open_water_o2_share(dt_s) } else { 1.0 };
        self.swarm_turn(cache, o2_share);
        if self.step % COR_EVERY == 2 {
            self.pools_turn_with_o2(cache, o2_share);
        }
        shapes_changed |= self.foragers_turn(cache, o2_share);
        if self.step % COR_EVERY == 2 {
            self.water_turn(cache.vol.pool_m3, o2_share);
            shapes_changed |= crate::animal::nursery::nursery_turn(self, cache, o2_share, dt_s);
        }
        shapes_changed
    }

    /// The larger animals touch the anemones they stand beside (design section 4, the owner
    /// 2026-12-13: an amphipod, a trochus, later a crab; copepods are prey, not a touch). Every
    /// animal of `list` and `foragers` whose species `touches_anemones`, standing in a coral
    /// layer (on the rock's front face counts as the front layer, as in `catch_animals`; the
    /// back layer holds no corals), touches every living anemone colony with a cell in the
    /// 3 × 3 fine cells around its own: `touch = 1` on all that colony's cells (an anemone
    /// closes as a whole). No tissue is lost. Every step, before the polyps decide.
    fn touch_polyps(&mut self) {
        use crate::animal::{Animal, Layer3};
        // the anemones' living cells, by layer and fine cell: the colony's index
        let mut cells: std::collections::HashMap<(usize, usize, usize), usize> = Default::default();
        for (i, c) in self.corals.colonies.iter().enumerate() {
            if c.alive && self.corals.is_anemone(c) {
                for k in &c.cells {
                    cells.insert((c.layer as usize, k.x as usize, k.y as usize), i);
                }
            }
        }
        if cells.is_empty() {
            return;
        }
        let defs = &self.animals.defs;
        let touches = |a: &Animal| defs.get(a.species as usize).is_some_and(|d| d.touches_anemones);
        let animals = self.animals.list.iter().chain(self.animals.foragers.iter().map(|f| &f.a)).filter(|a| touches(a));
        let mut touched: std::collections::BTreeSet<usize> = Default::default();
        for a in animals {
            let layer = match (a.on_face, a.layer) {
                (true, _) | (false, Layer3::Front) => Layer::Front,
                (false, Layer3::Rock) => Layer::Rock,
                (false, Layer3::Back) => continue,
            };
            let (fx, fy) = crate::animal::senses::fine_cell(self, a.x, a.y);
            for y in fy.saturating_sub(1)..=fy + 1 {
                for x in fx.saturating_sub(1)..=fx + 1 {
                    if let Some(&i) = cells.get(&(layer as usize, x, y)) {
                        touched.insert(i);
                    }
                }
            }
        }
        for i in touched {
            for k in &mut self.corals.colonies[i].cells {
                k.touch = 1.0;
            }
        }
    }

    /// The polyps' rule, every step (author's call, plan Task 4: so that a touch closes a polyp
    /// within a step): each polyp on the rock senses (`polyp_senses`, its colony's light and
    /// reach from the step's `cache` while they fit its cells), decides
    /// (`animal::polyp::decide`) and writes its outputs into its state and its colony's
    /// `CoralBehaviour::Polyp`, which the corals' step applies to all its cells from the next
    /// step on. A polyp touched in this step (a touch of 1 on its cells) counts its time since
    /// the touch from 0. A creeping polyp is held partly closed (`polyp::while_creeping`).
    fn polyps_turn(&mut self, cache: &Cache) {
        use crate::coral::controller::CoralBehaviour;
        for i in 0..self.animals.polyps.len() {
            let Some(ci) = self.polyp_colony_index(i) else { continue };
            let cells = self.corals.colonies[ci].cells.len();
            let fresh;
            let light: &[[f32; N_BANDS]] = match cache.face_light.get(ci) {
                Some(l) if l.len() == cells => l,
                _ => {
                    fresh = self.face_light(ci);
                    &fresh
                }
            };
            let in_reach = match cache.foreign.get(ci) {
                Some(f) if f.len() == cells => f.iter().any(|v| *v > 0.0),
                _ => self.corals.reaches_another(ci),
            };
            let senses = self.polyp_senses_with(ci, light, in_reach);
            let body = &self.corals.species[self.corals.colonies[ci].species as usize].body;
            let p = &self.animals.polyps[i];
            let mut out = crate::animal::polyp::decide(&senses, &p.dials, body, self.params.coral.touch_close_at as f32);
            if p.state.creep_left > 0.0 {
                out = crate::animal::polyp::while_creeping(out, &p.dials);
            }
            let p = &mut self.animals.polyps[i];
            p.state.out = out;
            p.state.since_touch_s = if senses.touch >= 1.0 { 0.0 } else { p.state.since_touch_s + DT_S };
            self.corals.colonies[ci].behaviour = CoralBehaviour::Polyp(out);
        }
    }

    /// The polyps' hour (design sections 4 and 5; the owner's answers of 2026-12-18), once an
    /// hour with the corals' growth, in the polyps' order, each from the world as the polyps
    /// before it left it. Each polyp on the rock, with its colony living:
    ///
    /// 1. lets go of the rock with its tissue's `let_go_per_day` over the day's hours
    ///    (`coral::drift::lets_go`) and then does nothing else this hour; it lets go after the
    ///    others' turns (`coral::drift::let_go_whole`) and is marked adrift;
    /// 2. if it is not creeping, starts a move with the chance `polyp::move_chance_per_h`
    ///    (one draw keyed by `SALT_POLYP_MOVE`, the step and its id): `move_cells` to go, away
    ///    from the light (`creep_direction`); a creeping polyp's foot advances up to
    ///    `creep_cells_per_h` cells along the rock (`creep`);
    /// 3. if it is an adult (owner, 2026-12-19), tears a piece off its foot with the chance
    ///    `polyp::tear_chance_per_h` (one draw keyed by `SALT_POLYP_TEAR`), whether or not it
    ///    moves (`tear`);
    /// 4. grows: its body is rebuilt from its foot when its tissue fills another number of
    ///    cells (`coral::anemone::cells_for`, `reshape`);
    /// 5. comes of age: a piece gets its tentacles (young) at `young_at_days` of age, by age
    ///    and not by growth (owner, 2026-12-18; Clayton 1985, Mar. Ecol. Prog. Ser. 21:75: a
    ///    lacerate became a juvenile in 7.07 days without gaining weight); a young polyp is an
    ///    adult once its tissue holds `adult_at_c`. A stage is never lost.
    ///
    /// Pieces torn in the hour wait for the next. Returns whether a shape changed.
    pub(crate) fn polyps_hour(&mut self) -> bool {
        use crate::animal::polyp::{STAGE_ADULT, STAGE_PIECE, STAGE_YOUNG, move_cells, move_chance_per_h, tear_chance_per_h};
        let (seed, step) = (self.cfg.seed, self.step);
        // the living colonies by id, once for the hour (pieces torn in it are added at the end)
        let index: std::collections::HashMap<u32, usize> =
            self.corals.colonies.iter().enumerate().filter(|(_, c)| c.alive).map(|(i, c)| (c.id, i)).collect();
        let mut changed = false;
        let mut letting_go = Vec::new();
        for i in 0..self.animals.polyps.len() {
            let p = &self.animals.polyps[i];
            if p.adrift {
                continue;
            }
            let Some(&ci) = index.get(&p.colony) else { continue };
            let csp = self.corals.colonies[ci].species as usize;
            let Some(an) = self.corals.species[csp].anemone.clone() else { continue };
            let (pid, colony_id) = (p.id, p.colony);
            if crate::coral::drift::lets_go(an.let_go_per_day, seed, colony_id, step) {
                letting_go.push(i);
                continue;
            }
            let light = self.face_light(ci);
            let senses = self.polyp_senses_with(ci, &light, false);
            // 2. moving
            let mut rng = crate::rng::Rng::new(seed ^ SALT_POLYP_MOVE, step, pid);
            let p = &self.animals.polyps[i];
            if p.state.creep_left <= 0.0 && rng.unit() < move_chance_per_h(&senses, &p.dials, &an) {
                let dir = self.creep_direction(i, &an, &mut rng);
                let p = &mut self.animals.polyps[i];
                (p.state.creep_dir, p.state.creep_left) = (dir, move_cells(senses.hunger, &an));
            }
            let mut left = None;
            if self.animals.polyps[i].state.creep_left > 0.0 {
                let (moved, from) = self.creep(i, ci, &an);
                changed |= moved;
                left = from;
            }
            // 3. tearing: adults only (owner, 2026-12-19: the 1.63 lacerates a week of Bedgood et
            // al. 2020 were measured on adult anemones; pieces and young polyps do not tear, so a
            // piece never splits into ever smaller pieces). The draw stays keyed by the polyp.
            let p = &self.animals.polyps[i];
            let draw = crate::rng::Rng::new(seed ^ SALT_POLYP_TEAR, step, pid).unit();
            if p.stage == STAGE_ADULT && draw < tear_chance_per_h(senses.hunger, &p.dials, &an) {
                changed |= self.tear(i, ci, left, &an);
            }
            // 4. growing
            let p = &self.animals.polyps[i];
            let (foot, normal) = ((p.foot.0 as usize, p.foot.1 as usize), p.normal);
            let c = &self.corals.colonies[ci];
            if crate::coral::anemone::cells_for(c.tissue_c(), &self.corals.species[csp]) != c.cells.len() {
                let (freed, taken) = crate::coral::anemone::reshape(&mut self.corals, ci, [&self.grid, &self.front], foot, normal);
                changed |= !freed.is_empty() || !taken.is_empty();
            }
            // 5. the stages
            let tissue = self.corals.colonies[ci].tissue_c();
            let p = &mut self.animals.polyps[i];
            if p.stage == STAGE_PIECE && p.age_s >= an.young_at_days * 86_400.0 {
                p.stage = STAGE_YOUNG;
            }
            if p.stage == STAGE_YOUNG && tissue >= an.adult_at_c {
                p.stage = STAGE_ADULT;
            }
        }
        // 1. letting go, last: it takes a colony out of the list
        for i in letting_go {
            let colony_id = self.animals.polyps[i].colony;
            let Some(ci) = self.corals.colonies.iter().position(|c| c.id == colony_id && c.alive) else { continue };
            let grids = [&self.grid, &self.front];
            if let Some((piece, _, _)) = crate::coral::drift::let_go_whole(&mut self.corals, ci, grids, step) {
                let p = &mut self.animals.polyps[i];
                p.adrift = true;
                p.state.creep_left = 0.0;
                self.events.push(Event::PieceLetGo { parent: colony_id, piece, step });
                changed = true;
            }
        }
        if changed {
            self.shape_changed(Layer::Rock, &[]);
        }
        changed
    }

    /// The light (PAR, µmol photons per m² per s) on the crown of a polyp whose foot would be
    /// `foot` of `layer`, standing out along `normal` (`coral::anemone::crown_spot`), as its
    /// cells get it (`face_light`).
    pub(crate) fn crown_light(&self, layer: Layer, foot: (usize, usize), normal: f32, an: &crate::coral::species::Anemone) -> f64 {
        let fine = self.fine(layer);
        let (x, y) = crate::coral::anemone::crown_spot(&fine, foot, normal, an);
        let light = match layer {
            Layer::Rock => self.light.at_face(&fine, &self.light_profile, x, y, &self.params),
            Layer::Front => self.held_on_face(x, y, self.light_front.at_face(&fine, &self.light_profile, x, y, &self.params)),
        };
        LightField::par(&light)
    }

    /// The layer's grid and, for the front layer, the rock layer's grid behind it, as the
    /// corals' feet use them (`coral::soft::feet_along_surface`, `way_out`).
    fn grids_of(&self, layer: Layer) -> (&Grid, Option<&Grid>) {
        match layer {
            Layer::Rock => (&self.grid, None),
            Layer::Front => (&self.front, Some(&self.grid)),
        }
    }

    /// Which way polyp `i` sets out on a move: away from the light along the rock (negative
    /// phototaxis; design section 4, Sci. Rep. 2023, PMC10587101), towards the free foot beside
    /// its own (`feet_along_surface`, one cell) under the least crown light (`crown_light`; the
    /// first among equals), if that is less than on its own crown; else a random direction
    /// from `rng`. Radians, 0 up and positive to the right.
    fn creep_direction(&self, i: usize, an: &crate::coral::species::Anemone, rng: &mut crate::rng::Rng) -> f32 {
        let p = &self.animals.polyps[i];
        let (layer, foot) = (p.layer, (p.foot.0 as usize, p.foot.1 as usize));
        let (grid, behind) = self.grids_of(layer);
        let own = self.crown_light(layer, foot, p.normal, an);
        let feet = crate::coral::soft::feet_along_surface(&self.corals.occ[layer as usize], grid, behind, foot, 1);
        let mut best: Option<((usize, usize), f64)> = None;
        for (cell, angle, _) in feet {
            let l = self.crown_light(layer, cell, angle, an);
            if best.is_none_or(|(_, b)| l < b) {
                best = Some((cell, l));
            }
        }
        match best {
            Some((cell, l)) if l < own => direction(foot, cell),
            _ => ((rng.unit() * 2.0 - 1.0) * std::f64::consts::PI) as f32,
        }
    }

    /// One hour of polyp `i`'s creep (its colony is `ci`): its foot steps up to
    /// `creep_cells_per_h` cells (the creep's cells still to go, rounded) along the rock
    /// surface (`feet_along_surface`, one cell a step), each step to the free foot most nearly
    /// ahead (`creep_dir`, which then turns to the step taken, so the creep follows the rock
    /// round corners), and its body is rebuilt there (`coral::anemone::reshape`), standing out
    /// along that foot's way out. Its tissue and reserve do not change. A step with no foot
    /// ahead, or onto a foot where its body would have fewer cells than it has (a coral or a
    /// polyp in the way), is blocked, and the creep ends. Returns whether it moved and the
    /// cell its foot left last.
    fn creep(&mut self, i: usize, ci: usize, an: &crate::coral::species::Anemone) -> (bool, Option<(usize, usize)>) {
        let p = &self.animals.polyps[i];
        let layer = p.layer;
        let (mut foot, mut normal, mut dir) = ((p.foot.0 as usize, p.foot.1 as usize), p.normal, p.state.creep_dir);
        let this_hour = p.state.creep_left.min(an.creep_cells_per_h as f32);
        let mut left = None;
        let mut blocked = false;
        for _ in 0..this_hour.round() as usize {
            let (grid, behind) = self.grids_of(layer);
            let occ = &self.corals.occ[layer as usize];
            let (dx, dy) = (dir.sin(), -dir.cos());
            let mut ahead: Option<(f32, (usize, usize), f32)> = None;
            for (cell, angle, _) in crate::coral::soft::feet_along_surface(occ, grid, behind, foot, 1) {
                let (ex, ey) = (cell.0 as f32 - foot.0 as f32, cell.1 as f32 - foot.1 as f32);
                let dot = (ex * dx + ey * dy) / (ex * ex + ey * ey).sqrt();
                if dot > 1e-3 && ahead.is_none_or(|(best, _, _)| dot > best) {
                    ahead = Some((dot, cell, angle));
                }
            }
            let Some((_, cell, angle)) = ahead else {
                blocked = true;
                break;
            };
            let c = &self.corals.colonies[ci];
            let want = crate::coral::anemone::cells_for(c.tissue_c(), &self.corals.species[c.species as usize]);
            let own: std::collections::HashSet<(usize, usize)> = c.cells.iter().map(|k| (k.x as usize, k.y as usize)).collect();
            let fine = Fine { grid, occ };
            let fits = crate::coral::anemone::body_cells(&fine, occ, cell, angle, want, &own, an).len();
            if fits < want.min(c.cells.len()) {
                blocked = true;
                break;
            }
            crate::coral::anemone::reshape(&mut self.corals, ci, [&self.grid, &self.front], cell, angle);
            left = Some(foot);
            dir = direction(foot, cell);
            (foot, normal) = (cell, angle);
        }
        let p = &mut self.animals.polyps[i];
        p.foot = (foot.0 as u16, foot.1 as u16);
        p.normal = normal;
        p.state.creep_dir = dir;
        let to_go = p.state.creep_left - this_hour;
        p.state.creep_left = if blocked || to_go < 1e-6 { 0.0 } else { to_go };
        (left.is_some(), left)
    }

    /// Polyp `i` (its colony `ci`) tears a piece off its foot (pedal laceration): a new polyp
    /// in the piece stage (`STAGE_PIECE`) with `piece_share` of the parent's host tissue,
    /// symbionts and reserve, taken from each of its cells in proportion, and the parent's
    /// dials mutated (`Dials::mutated`, `animal.mutation_sigma`; one draw keyed by
    /// `SALT_POLYP_DIALS`). It is left at `left`, the cell the creeping foot left this hour,
    /// if that is given, else at the first free rock-surface cell beside the foot
    /// (`feet_along_surface`, one cell): the edge of the pedal disc (Bedgood et al. 2020). If
    /// the cell cannot hold it, nothing is torn. Matter only moves. Returns whether it tore.
    fn tear(&mut self, i: usize, ci: usize, left: Option<(usize, usize)>, an: &crate::coral::species::Anemone) -> bool {
        use crate::animal::polyp::STAGE_PIECE;
        let p = &self.animals.polyps[i];
        let (layer, foot, pid, species) = (p.layer, (p.foot.0 as usize, p.foot.1 as usize), p.id, p.species);
        let (grid, behind) = self.grids_of(layer);
        let occ = &self.corals.occ[layer as usize];
        let spot = match left {
            Some(at) if occ.get(at.0, at.1) == crate::coral::FREE => {
                crate::coral::soft::way_out(at.0 as i64, at.1 as i64, occ, grid, behind).map(|angle| (at, angle))
            }
            Some(_) => None,
            None => crate::coral::soft::feet_along_surface(occ, grid, behind, foot, 1).first().map(|&(cell, angle, _)| (cell, angle)),
        };
        let Some((at, normal)) = spot else { return false };
        let share = an.piece_share;
        let c = &self.corals.colonies[ci];
        let (parent_colony, host, sym, reserve) = (
            c.id,
            c.cells.iter().map(|k| k.host_c * share).sum::<f64>(),
            c.cells.iter().map(|k| k.sym_c * share).sum::<f64>(),
            c.reserve_c * share,
        );
        let sigma = self.params.animal.mutation_sigma as f32;
        let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_POLYP_DIALS, self.step, pid);
        let dials = p.dials.mutated(&self.animals.defs[species as usize].dials, &mut rng, sigma);
        let Ok(piece) = self.place_polyp(species, layer, at, normal, host, sym, reserve, dials, STAGE_PIECE) else {
            return false;
        };
        // the matter moves from the parent; nothing is made
        let c = &mut self.corals.colonies[ci];
        for k in &mut c.cells {
            k.host_c -= k.host_c * share;
            k.sym_c -= k.sym_c * share;
        }
        c.reserve_c -= reserve;
        if let Some(made) = self.corals.colonies.last_mut() {
            made.parent = Some(parent_colony);
        }
        let real = u64::from(self.animals.defs[species as usize].represents);
        self.animals.today.born += real;
        self.animals.species_today_mut(species).born += real;
        self.events.push(Event::PolypTorn { parent: pid, piece, step: self.step });
        true
    }

    /// After the corals' body step: every polyp on the rock whose colony died in it (or is no
    /// more) is removed. Its matter already left as a dead colony's does (`coral_step`).
    fn polyps_after_corals(&mut self) {
        if self.animals.polyps.is_empty() {
            return;
        }
        let living: std::collections::HashSet<u32> = self.corals.colonies.iter().filter(|c| c.alive).map(|c| c.id).collect();
        let mut died = Vec::new();
        self.animals.polyps.retain(|p| {
            let stays = p.adrift || living.contains(&p.colony);
            if !stays {
                died.push((p.id, p.species));
            }
            stays
        });
        for (id, species) in died {
            let real = self.animals.defs.get(species as usize).map_or(1, |d| u64::from(d.represents));
            self.animals.today.died += real;
            self.animals.species_today_mut(species).died += real;
            self.events.push(Event::PolypDied { id, step: self.step });
        }
    }

    /// After the pieces adrift moved (`coral::drift::drift_step`): every polyp adrift whose
    /// piece settled stands on its colony's foot again (its first cell, the rock's way out
    /// there its normal); one whose piece is no more (neither a colony nor a piece of its id)
    /// is removed: it left through the overflow (counted as exported) or died adrift (counted
    /// as died, `Event::PolypDied`), as the piece's `Event::PieceLost` since `events_from` says.
    fn polyps_after_drift(&mut self, events_from: usize) {
        let mut gone = Vec::new();
        for i in 0..self.animals.polyps.len() {
            let p = &self.animals.polyps[i];
            if !p.adrift {
                continue;
            }
            if let Some(c) = self.corals.colonies.iter().find(|c| c.id == p.colony && c.alive)
                && let Some(foot) = c.cells.first()
            {
                let (layer, foot) = (c.layer, (foot.x as usize, foot.y as usize));
                let (grid, behind) = self.grids_of(layer);
                let normal = crate::coral::soft::way_out(foot.0 as i64, foot.1 as i64, &self.corals.occ[layer as usize], grid, behind)
                    .unwrap_or(0.0);
                let p = &mut self.animals.polyps[i];
                (p.adrift, p.layer, p.foot, p.normal) = (false, layer, (foot.0 as u16, foot.1 as u16), normal);
                p.state.creep_left = 0.0;
            } else if !self.corals.adrift.iter().any(|q| q.id == p.colony) {
                gone.push(i);
            }
        }
        for i in gone.into_iter().rev() {
            let p = self.animals.polyps.remove(i);
            let real = self.animals.defs.get(p.species as usize).map_or(1, |d| u64::from(d.represents));
            let overflow = self.events[events_from..].iter().any(|e| {
                matches!(e, Event::PieceLost { id, how: crate::dynamics::Lost::Overflow, .. } if *id == p.colony)
            });
            if overflow {
                self.animals.today.exported += real;
                self.animals.species_today_mut(p.species).exported += real;
            } else {
                self.animals.today.died += real;
                self.animals.species_today_mut(p.species).died += real;
                self.events.push(Event::PolypDied { id: p.id, step: self.step });
            }
        }
    }

    /// `Command::RemoveAnimal` for polyp `k` (an index into `animals.polyps`; design section
    /// 5): its colony is taken out (`Corals::remove`), or its piece if it is adrift, and all it
    /// held is booked as exported. Then, with its tissue's `regrow_chance` (one draw keyed by
    /// `SALT_POLYP_REGROW`, the step and its id), and only for a polyp on the rock whose foot
    /// is still a free cell on the rock, a piece of its foot stays (keepers: "Even a tiny speck
    /// that you might miss will likely survive and recover", TFH, read 2026-12-18):
    /// `piece_share` of its host, symbionts and reserve, which are not exported, as a new polyp
    /// in the piece stage with its dials mutated (`Dials::mutated`, a draw keyed by
    /// `SALT_POLYP_REGROW_DIALS`). A piece that cannot stand is exported with the rest.
    fn remove_polyp(&mut self, k: usize) {
        use crate::animal::polyp::STAGE_PIECE;
        let p = self.animals.polyps.remove(k);
        if p.adrift {
            if let Some(j) = self.corals.adrift.iter().position(|q| q.id == p.colony) {
                let piece = self.corals.adrift.remove(j);
                self.ledger.exported.add(piece.elements());
            }
            return;
        }
        let Some(ci) = self.corals.colonies.iter().position(|c| c.id == p.colony) else { return };
        let an = self.corals.species[self.corals.colonies[ci].species as usize].anemone.clone();
        let draw = crate::rng::Rng::new(self.cfg.seed ^ SALT_POLYP_REGROW, self.step, p.id).unit();
        let regrows = an.as_ref().is_some_and(|an| draw < an.regrow_chance);
        let mut kept = (0.0, 0.0, 0.0);
        if let (true, Some(an)) = (regrows, &an) {
            let share = an.piece_share;
            let c = &mut self.corals.colonies[ci];
            kept = (
                c.cells.iter().map(|k| k.host_c * share).sum::<f64>(),
                c.cells.iter().map(|k| k.sym_c * share).sum::<f64>(),
                c.reserve_c * share,
            );
            for cell in &mut c.cells {
                cell.host_c -= cell.host_c * share;
                cell.sym_c -= cell.sym_c * share;
            }
            c.reserve_c -= kept.2;
        }
        let (layer, cells, elements) = self.corals.remove([&self.grid, &self.front], p.colony).expect("the colony is there");
        self.ledger.exported.add(elements);
        if !regrows {
            self.shape_changed(layer, &cells);
            return;
        }
        let foot = (p.foot.0 as usize, p.foot.1 as usize);
        let (grid, behind) = self.grids_of(layer);
        let occ = &self.corals.occ[layer as usize];
        let normal = (occ.get(foot.0, foot.1) == crate::coral::FREE)
            .then(|| crate::coral::soft::way_out(foot.0 as i64, foot.1 as i64, occ, grid, behind))
            .flatten();
        let (host, sym, reserve) = kept;
        // its dials inherited with mutation, as a torn piece's (design section 4)
        let sigma = self.params.animal.mutation_sigma as f32;
        let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_POLYP_REGROW_DIALS, self.step, p.id);
        let dials = p.dials.mutated(&self.animals.defs[p.species as usize].dials, &mut rng, sigma);
        let made = normal.and_then(|n| self.place_polyp(p.species, layer, foot, n, host, sym, reserve, dials, STAGE_PIECE).ok());
        match made {
            Some(_) => {
                if let Some(c) = self.corals.colonies.last_mut() {
                    c.parent = Some(p.colony);
                }
            }
            None => {
                let mut e = crate::inventory::biomass_elements().scaled(host + sym);
                e.add(Elements { c: 1.0, o: 1.0, ..Elements::default() }.scaled(reserve));
                self.ledger.exported.add(e);
            }
        }
        self.shape_changed(layer, &cells);
    }

    /// One coral step of the open water's gametes and larvae (`animal::larvae::step_water`), the
    /// feeding ones' meals first (`larvae_feed`):
    /// what eggs and larvae burnt is booked as the body's burning is, the dead become particles,
    /// and the settlers become young foragers (`place_settler`). Settled larvae that find no
    /// place, or meet a full tank (`animal.max_foragers`), go back adrift.
    fn water_turn(&mut self, pool_m3: f64, o2_share: f64) {
        use crate::animal::larvae::{drop_empty, larvae_feed, step_water_with_o2};
        let dt_s = COR_EVERY as f64 * DT_S;
        // Empty aragonite shells dissolve slowly when water is under-saturated (omega < 1).
        if !self.animals.shells.is_empty() && pool_m3 > 0.0 {
            let ph = &self.params.physics;
            let omega = crate::carbonate::solve(
                self.pool[Field::Dic as usize] / pool_m3,
                self.pool[Field::Alk as usize] / pool_m3,
                self.pool[Field::Ca as usize] / pool_m3,
                self.temp_c,
                ph.salinity,
                ph.rho_sw,
            )
            .omega_arag;
            if omega < 1.0 {
                let frac = ((1.0 - omega) * 0.02 * (dt_s / 86_400.0)).clamp(0.0, 1.0);
                let mut total_d = 0.0;
                for sh in &mut self.animals.shells {
                    let d = sh.shell_mol * frac;
                    sh.shell_mol -= d;
                    total_d += d;
                }
                self.pool[Field::Ca as usize] += total_d;
                self.pool[Field::Dic as usize] += total_d;
                self.pool[Field::Alk as usize] += 2.0 * total_d;
                self.ledger.water_o += total_d;
                self.animals.shells.retain(|sh| sh.shell_mol >= 1e-12);
            }
        }
        let water = &self.animals.water;
        if water.cohorts.is_empty() && water.sperm.iter().all(|&s| s == 0.0) {
            return;
        }
        larvae_feed(self, pool_m3, dt_s);
        let out = step_water_with_o2(&mut self.animals.water, &self.animals.defs, pool_m3, self.temp_c, dt_s, o2_share);
        let b = out.burnt_c;
        self.pool[Field::O2 as usize] -= b;
        self.pool[Field::Dic as usize] += b;
        self.pool[Field::Tan as usize] += b * BIOMASS_N_PER_C;
        self.pool[Field::Po4 as usize] += b * BIOMASS_P_PER_C;
        self.ledger.water_o += b;
        let d = out.dead_c;
        self.pool[Field::PomC as usize] += d;
        self.pool[Field::PomN as usize] += d * BIOMASS_N_PER_C;
        self.pool[Field::PomP as usize] += d * BIOMASS_P_PER_C;
        for (i, n) in out.settling {
            if self.animals.defs[self.animals.water.cohorts[i].species as usize].berghia.is_some() {
                continue; // (they settle as groups: `nursery::nursery_turn`)
            }
            const SALT_SETTLE: u64 = 0xA42C_0003;
            let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_SETTLE, self.step, i as u64);
            let represents = f64::from(self.animals.represented(self.animals.water.cohorts[i].species) as u32);
            let mut placed = 0;
            while placed < n && self.place_settler(i, &mut rng) {
                placed += 1;
            }
            let back = (n - placed) as f64 * represents;
            let c = &mut self.animals.water.cohorts[i];
            c.settled -= back;
            c.larvae += back;
        }
        drop_empty(&mut self.animals.water);
    }

    /// One young forager from `represents` settled larvae of cohort `i`, on a surface of the
    /// rock or front layer drawn uniformly over the fine cells (up to 64 draws by `rng`): of the
    /// first stage, its carbon theirs, no reserve, the cohort's dials, default rule state, a sex
    /// by draw and the mother's signature with `animal.scent_individual` noise. A crab settles at
    /// one of the rock's holes (`crab::shelters`) drawn evenly, with a genome mixed from its parents' (`crab_net::crossover`, its own draw) and a
    /// hard skin of its size without a shell yet. Returns false, and changes nothing, when the tank holds `animal.max_foragers` or no draw finds a surface.
    fn place_settler(&mut self, i: usize, rng: &mut crate::rng::Rng) -> bool {
        use crate::animal::senses::{Spot, where_is};
        use crate::animal::{Forager, Layer3};
        if self.animals.foragers.len() >= self.params.animal.max_foragers {
            return false;
        }
        let (fw, fh) = (self.grid.w * FINE, self.grid.h * FINE);
        let is_crab = self.animals.water.cohorts[i].parents.is_some();
        let mut spot = None;
        if is_crab {
            let sites = crate::animal::crab::shelters(self);
            let k = (rng.unit() * sites.len() as f64) as usize;
            spot = sites.get(k).map(|&(layer, face, x, y)| (layer, face, x as usize, y as usize));
        }
        let draws = if is_crab { 0 } else { 64 };
        for _ in 0..draws {
            let layer = if rng.unit() < 0.5 { Layer3::Rock } else { Layer3::Front };
            let fx = ((rng.unit() * fw as f64) as usize).min(fw - 1);
            let fy = ((rng.unit() * fh as f64) as usize).min(fh - 1);
            if matches!(where_is(self, layer, fx, fy), Spot::Surface { .. }) {
                spot = Some((layer, false, fx, fy));
                break;
            }
        }
        let Some((layer, face, fx, fy)) = spot else { return false };
        let c = &self.animals.water.cohorts[i];
        let def = self.animals.defs[c.species as usize].clone();
        let represents = f64::from(def.represents);
        let id = self.animals.next_id;
        self.animals.next_id += 1;
        let noise = self.params.animal.scent_individual as f32;
        let mut f = Forager::of(&def, c.species, id);
        f.a.dials = c.dials;
        f.a.stage = 0;
        f.a.c = represents * c.c_each;
        f.a.reserve = 0.0;
        f.shell_mol = 0.0;
        (f.a.layer, f.a.on_face, f.a.x, f.a.y) = (layer, face, fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
        f.a.signature = std::array::from_fn(|k| c.signature[k] + noise * rng.gauss() as f32);
        f.a.female = crate::animal::spawn::female_of(&def, self.cfg.seed, id);
        if let (Some(p), Some(crab)) = (&c.parents, &mut f.crab) {
            const SALT_GENES: u64 = 0xC4AB_0005;
            let mut draw = crate::rng::Rng::new(self.cfg.seed ^ SALT_GENES, self.step, id);
            let genome = crate::animal::crab_net::crossover(&p.0, &p.1, &mut draw, self.params.animal.mutation_sigma as f32);
            **crab = crate::animal::crab::CrabState::new(genome, f.a.c);
        }
        let settled_sp = c.species;
        self.animals.water.cohorts[i].settled -= represents;
        self.animals.water.today.settled += represents;
        self.animals.today.born += u64::from(def.represents);
        {
            let sd = self.animals.species_today_mut(settled_sp);
            sd.born += u64::from(def.represents);
            sd.settled += represents;
        }
        self.animals.foragers.push(f);
        true
    }

    /// Takes `share` of every drifting cohort's eggs and larvae out of the tank, booked as
    /// exported: what the skimmer foams out and a water change takes, as of drifting cells.
    pub(crate) fn remove_drifting_share(&mut self, share: f64) {
        let mut gone = 0.0;
        for c in &mut self.animals.water.cohorts {
            gone += (c.eggs + c.larvae) * share * c.c_each;
            c.eggs -= c.eggs * share;
            c.larvae -= c.larvae * share;
        }
        self.ledger.exported.add(biomass_elements().scaled(gone));
    }

    /// The share of the drifting cells the devices took this step (`equipment::run_devices`):
    /// the skimmer's `skim_cells`, and a water change's fraction in its step.
    fn drifting_share_taken(&self) -> f64 {
        let e = &self.equip;
        let skim = if e.skimmer.on { self.params.equipment.skim_cells * DT_S / 86_400.0 } else { 0.0 };
        let every = (e.changer.every_days * 86_400.0 / DT_S).round() as u64;
        let changed = every > 0 && self.step > 0 && self.step.is_multiple_of(every) && e.changer.fraction > 0.0;
        let change = if changed { e.changer.fraction } else { 0.0 };
        1.0 - (1.0 - skim.min(1.0)) * (1.0 - change.min(1.0))
    }

    /// The swarm's animals' turn of a step (`animals_turn`).
    fn swarm_turn(&mut self, cache: &Cache, o2_share: f64) {
        use crate::animal::body::{AnimalEnv, body_step, intake};
        use crate::animal::brain::{S_OUT, SOUT_EAT};
        use crate::animal::breed::breed;
        use crate::animal::crawl::move_swarm;
        use crate::animal::motion::Moved;
        use crate::animal::senses::{fine_cell, sense_rule, water_conc};
        use crate::animal::species::AnimalDef;
        const SALT_BODY: u64 = 0xA41B_0001;
        const SALT_BREED: u64 = 0xA41B_0002;
        if self.animals.list.is_empty() {
            return;
        }
        let mut list = std::mem::take(&mut self.animals.list);
        // 1. Senses, networks and moves, side by side: each reads the world and changes only its
        // own animal.
        let world = &*self;
        let moved: Vec<([f32; S_OUT], Moved)> = list
            .par_iter_mut()
            .map(|a| {
                let out = match world.animals.defs.get(a.species as usize) {
                    Some(def @ AnimalDef { rule: Some(rule), .. }) => {
                        rule.decide(&sense_rule(world, cache, def, a), &a.dials, &def.body, &mut crate::animal::rule::RuleState::default())
                    }
                    _ => {
                        let mut still = [0.5; S_OUT];
                        still[SOUT_EAT] = 0.0;
                        still
                    }
                };
                let m = move_swarm(world, a, &out, DT_S);
                a.age_s += DT_S;
                a.since_meal_s += DT_S;
                (out, m)
            })
            .collect();
        let mut outs = Vec::with_capacity(list.len());
        let mut kept = Vec::with_capacity(list.len());
        for (a, (out, m)) in list.into_iter().zip(moved) {
            if m == Moved::Exported {
                self.ledger.exported.add(biomass_elements().scaled(a.carbon()));
                let rep = self.animals.represented(a.species);
                self.animals.today.exported += rep;
                self.animals.species_today_mut(a.species).exported += rep;
            } else {
                kept.push(a);
                outs.push(out);
            }
        }
        if self.step % COR_EVERY != 2 {
            self.animals.list = kept;
            return;
        }

        // 2. Bodies and broods, in list order.
        let dt_s = COR_EVERY as f64 * DT_S;
        let (seed, step) = (self.cfg.seed, self.step);
        let (sigma, scent_sigma) =
            (self.params.animal.mutation_sigma as f32, self.params.animal.scent_individual as f32);
        // the oxygen the animals ask for together, against what they may take of the open water
        crate::animal::breed::mate_swarm(&self.animals.defs, &mut kept);
        let mut next_id = self.animals.next_id;
        let mut list = Vec::with_capacity(kept.len());
        for (mut a, out) in kept.into_iter().zip(outs) {
            let Some(def) = self.animals.defs.get(a.species as usize) else {
                list.push(a);
                continue;
            };
            let ate = intake(self, cache, def, &a, out[SOUT_EAT], dt_s);
            let (fx, fy) = fine_cell(self, a.x, a.y);
            let layer = if a.on_face { crate::animal::Layer3::Front } else { a.layer };
            let env = AnimalEnv {
                temp_c: self.temp_c,
                conc: water_conc(self, cache, layer, fx / FINE, fy / FINE),
                slot: None,
            };
            let draw = crate::rng::Rng::new(seed ^ SALT_BODY, step, a.id).unit();
            let real = u64::from(def.represents);
            let r = body_step(def, &a, &ate, &env, o2_share, draw, dt_s);
            for f in 0..N_FIELDS {
                self.pool[f] += r.d_pool[f];
            }
            for (slot, d) in &r.d_pore {
                for f in 0..N_FIELDS {
                    self.pore.f[f][*slot] += d[f];
                }
            }
            apply_animal_strains(&mut self.reg, &mut self.pore, &mut self.pool, &r.d_strains);
            self.ledger.water_o += r.d_h2o;
            self.animals.today.ate(a.species, r.ate_c);
            let sp = a.species;
            let sp_idx = usize::from(sp);
            if self.animals.today_by_species.len() <= sp_idx {
                self.animals.today_by_species.resize(sp_idx + 1, crate::animal::AnimalSpeciesDay::default());
            }
            self.animals.today_by_species[sp_idx].eaten_c += r.ate_c;
            self.animals.today_by_species[sp_idx].burnt_c += r.d_h2o;
            if r.died {
                self.animals.today.died += real;
                self.animals.today_by_species[sp_idx].died += real;
                continue;
            }
            a.c += r.d_c;
            a.reserve = (a.reserve + r.d_reserve).max(0.0);
            a.harm = (a.harm + r.d_harm).clamp(0.0, 1.0);
            if r.ate_c > 0.0 {
                a.since_meal_s = 0.0;
            }
            let mut rng = crate::rng::Rng::new(seed ^ SALT_BREED, step, a.id);
            let young = breed(def, &mut a, &out, dt_s, &mut rng, &mut next_id, sigma, scent_sigma);
            list.push(a);
            let born_n = young.len() as u64 * real;
            self.animals.today.born += born_n;
            self.animals.today_by_species[sp_idx].born += born_n;
            list.extend(young);
        }
        self.animals.next_id = next_id;
        self.animals.list = list;
    }

    /// The foragers' turn of a step, after the swarm's. Every step each forager senses only its
    /// rule's fields, decides by its statically dispatched species rule, a crab by its network
    /// (`crab_decide`), and moves (`move_forager`),
    /// side by side; one that reaches the overflow leaves the tank, booked as exported. Then the
    /// crabs strike (`crabs_hunt`) and bite corals (`crabs_nip`). On the body
    /// steps, in forager order, each eats (on the glass the film of its tile, `graze_slot`; elsewhere
    /// `intake`), breathes, grows and may die (`body_step`, booked as the swarm's). The foragers
    /// together breathe at most `coral.uptake_share` of the open water's oxygen in a body step, by
    /// what each asks.
    fn foragers_turn(&mut self, cache: &Cache, o2_share: f64) -> bool {
        use crate::animal::brain::{S_OUT, SOUT_BREED, SOUT_EAT};
        use crate::animal::crawl::move_forager;
        use crate::animal::motion::Moved;
        use crate::animal::senses::sense_forager;
        use crate::animal::species::AnimalPlan;
        if self.animals.foragers.is_empty() {
            return false;
        }
        // (moved on a copy: a crab looks for the others where they were)
        let mut foragers = self.animals.foragers.clone();
        let world = &*self;
        let moved: Vec<([f32; S_OUT], Moved)> = foragers
            .par_iter_mut()
            .map(|f| {
                if let Some(def) = world.animals.defs.get(f.a.species as usize).filter(|d| d.gramma.is_some()) {
                    // a fish swims its own way, not as a crawler
                    crate::animal::gramma::fish_turn(world, cache, def, f, DT_S);
                    f.a.age_s += DT_S;
                    f.a.since_meal_s += DT_S;
                    return (crate::animal::crab::standing(), Moved::Stayed);
                }
                let out = match world.animals.defs.get(f.a.species as usize) {
                    Some(def) if def.crab.is_some() => crate::animal::crab::crab_decide(world, cache, def, f, DT_S),
                    Some(def) if def.berghia.is_some() => crate::animal::berghia::slug_decide(world, cache, def, f, DT_S),
                    Some(def) if def.plan == AnimalPlan::Forager => {
                        def.rule.expect("forager rule").decide(
                            &sense_forager(world, cache, def, f),
                            &f.a.dials,
                            &def.body,
                            &mut f.state,
                        )
                    }
                    _ => {
                        let mut still = [0.5; S_OUT];
                        still[SOUT_EAT] = 0.0;
                        still
                    }
                };
                let m = move_forager(world, f, &out, DT_S);
                f.a.age_s += DT_S;
                f.a.since_meal_s += DT_S;
                (out, m)
            })
            .collect();
        let held: Vec<(u64, u32)> =
            self.animals.foragers.iter().filter_map(|f| Some((f.a.id, crate::animal::crab_life::shelter_of(f)?))).collect();
        self.animals.foragers.clear();
        let mut outs = Vec::with_capacity(foragers.len());
        let mut kept = Vec::with_capacity(foragers.len());
        for (f, (out, m)) in foragers.into_iter().zip(moved) {
            if m == Moved::Exported {
                self.ledger.exported.add(biomass_elements().scaled(f.carbon()));
                self.ledger.exported.add(f.gut_elements());
                if f.shell_mol > 0.0 {
                    self.ledger.exported.add(crate::animal::shell_elements(f.shell_mol));
                }
                let rep = self.animals.represented(f.a.species);
                self.animals.today.exported += rep;
                self.animals.species_today_mut(f.a.species).exported += rep;
            } else {
                kept.push(f);
                outs.push(out);
            }
        }
        crate::animal::crab_life::crabs_contest(&mut kept, &held);
        crate::animal::gramma::one_fish_a_hole(self, cache, &mut kept);
        crate::animal::gramma::fish_bite(self, &mut kept);
        crate::animal::crab::crabs_hunt(self, cache, &mut kept, &mut outs);
        crate::animal::crab::crabs_nip(self, &mut kept);
        crate::animal::crab_life::crabs_mate(self, &mut kept);
        crate::animal::gramma::fish_eat(self, &mut kept);
        let shapes_changed = crate::animal::berghia::slugs_eat(self, &mut kept);
        crate::animal::berghia::slugs_mate(self, &mut kept);
        crate::animal::berghia::slugs_lay(self, &mut kept);
        if self.step % COR_EVERY == 2 {
            let dt_s = COR_EVERY as f64 * DT_S;
            let mut alive = Vec::with_capacity(kept.len());
            for (mut f, out) in kept.into_iter().zip(outs) {
                if self.forager_body(cache, &mut f, out[SOUT_EAT], out[SOUT_BREED], o2_share, dt_s) {
                    alive.push(f);
                }
            }
            kept = alive;
        }
        self.animals.foragers = kept;
        shapes_changed
    }

    /// The empty shell of the dead forager `f` sinks from its place to the first surface below.
    pub(crate) fn leave_shell(&mut self, f: &crate::animal::Forager) {
        self.leave_shell_of(f, f.shell_mol);
    }

    /// An empty shell of `shell_mol` sinks from the place of the forager `f` to the first
    /// surface below: its own when it died, what is left of the old one after a crab's moult.
    pub(crate) fn leave_shell_of(&mut self, f: &crate::animal::Forager, shell_mol: f64) {
        use crate::animal::senses::{Spot, where_is};
        if shell_mol <= 0.0 {
            return;
        }
        let mut sy = f.a.y as f64;
        let max_y = (self.grid.h * FINE).saturating_sub(1) as f64;
        while sy + 1.0 <= max_y {
            match where_is(self, f.a.layer, f.a.x as usize, (sy + 1.0) as usize) {
                Spot::Water => sy += 1.0,
                Spot::Surface { .. } => {
                    sy += 1.0;
                    break;
                }
                _ => break,
            }
        }
        self.animals.shells.push(crate::animal::EmptyShell {
            species: f.a.species,
            layer: f.a.layer,
            x: f.a.x,
            y: sy as f32,
            shell_mol,
        });
    }

    /// One body step of forager `f` (`foragers_turn`) by its eating output `eat` and its
    /// breeding output `breed`, with `o2_share` of the oxygen it asks: it eats (on the glass the
    /// film of its tile, `graze_slot`; elsewhere `intake`), breathes, grows and may die
    /// (`body_step`), all booked into the world. A living one then passes to its next stage when its age says so (`advance_stage`), rests
    /// `dt_s` less, and may spawn (`spawn::spawn`): a female's eggs become a cohort in the open
    /// water, a male's sperm carbon becomes particles and its count the water's active sperm.
    /// Returns whether it lives.
    pub(crate) fn forager_body(
        &mut self,
        cache: &Cache,
        f: &mut crate::animal::Forager,
        eat: f32,
        breed: f32,
        o2_share: f64,
        dt_s: f64,
    ) -> bool {
        use crate::animal::body::{AnimalEnv, Intake, body_step_with, graze_slot_scaled, intake, intake_scale, o2_stress, tan_stress};
        use crate::animal::senses::{fine_cell, glass_slot, water_conc};
        const SALT_FORAGER_BODY: u64 = 0xA41B_0003;
        let Some(def) = self.animals.defs.get(f.a.species as usize) else { return true };
        let (fx, fy) = fine_cell(self, f.a.x, f.a.y);
        let taste = crate::animal::crab::with_own_taste(def, f);
        let eat = if f.crab.is_some() { eat * crate::animal::crab::appetite(def, &f.a) as f32 } else { eat };
        let digested = match (&def.gramma, f.fish.as_deref_mut(), &def.berghia, f.slug.as_deref_mut()) {
            (Some(gd), Some(c), ..) => Some(crate::animal::gramma::digested(gd, c, dt_s)),
            (_, _, Some(bd), Some(c)) => Some(crate::animal::berghia::digested(bd, c, dt_s)),
            _ => None,
        };
        let mut ate = if let Some(food) = digested {
            // a fish or a slug digests the food in its gut: it passes through the open water's particles,
            // from which an animal's meals are booked
            for (field, v) in crate::food::PARTICLES.into_iter().zip(food) {
                self.pool[field as usize] += v;
            }
            Intake { particles: vec![(None, food)], ..Intake::default() }
        } else if f.a.on_glass {
            let scale = intake_scale(f.a.c, def.body.c_adult);
            match glass_slot(self, fx, fy) {
                Some(slot) => graze_slot_scaled(self, cache, &taste, slot, eat, dt_s, scale),
                None => Intake::default(),
            }
        } else {
            intake(self, cache, &taste, &f.a, eat, dt_s)
        };
        // on the glass or the rock's face it breathes the front layer's water
        let layer = if f.a.on_glass || f.a.on_face { crate::animal::Layer3::Front } else { f.a.layer };
        let env = AnimalEnv { temp_c: self.temp_c, conc: water_conc(self, cache, layer, fx / FINE, fy / FINE), slot: None };
        let draw = crate::rng::Rng::new(self.cfg.seed ^ SALT_FORAGER_BODY, self.step, f.a.id).unit();
        // a crab digests what it caught, and breathes more while it is out
        ate.gut_c = f.crab.as_mut().map_or(0.0, |c| std::mem::take(&mut c.gut_c));
        let mut body = def.body.clone();
        body.resp_25 *= crate::animal::crab::resp_mult(def, f);
        let most_c = crate::animal::crab_life::growth_limit(def, f);
        let r = body_step_with(def, &body, &f.a, &ate, &env, o2_share, most_c, draw, dt_s);
        if let Some(c) = f.crab.as_mut() {
            let stress = o2_stress(def, env.conc[Field::O2 as usize]).max(tan_stress(def, env.conc[Field::Tan as usize]));
            let gained = r.d_c + r.d_reserve;
            let reward = crate::animal::crab::crab_reward(def, &c.genome.learn, gained, r.d_harm, stress as f32, dt_s);
            c.mind.reward += reward;
            c.reward_today += f64::from(reward);
        }
        if let Some(c) = f.fish.as_mut() {
            let stress = o2_stress(def, env.conc[Field::O2 as usize]).max(tan_stress(def, env.conc[Field::Tan as usize]));
            c.earn(crate::animal::gramma::body_reward(def, &c.genome.learn, f.a.c, r.d_h2o, r.d_harm, stress as f32, dt_s));
            c.contest.effort_s = 0.0;
        }
        if let Some(c) = f.slug.as_mut() {
            let stress = o2_stress(def, env.conc[Field::O2 as usize]).max(tan_stress(def, env.conc[Field::Tan as usize]));
            c.mind.reward += crate::animal::gramma::body_reward(def, &c.genome.learn, f.a.c, r.d_h2o, r.d_harm, stress as f32, dt_s);
        }
        let real = u64::from(def.represents);
        self.book_animal_out(&r);
        self.animals.today.ate(f.a.species, r.ate_c);
        {
            let sd = self.animals.species_today_mut(f.a.species);
            sd.eaten_c += r.ate_c;
            sd.burnt_c += r.d_h2o;
            sd.over_c += r.over_c;
        }
        if r.died {
            self.animals.today.died += real;
            self.animals.species_today_mut(f.a.species).died += real;
            self.leave_shell(f);
            // a brooding crab's eggs die with her
            let eggs = f.crab.as_mut().and_then(|c| c.brood.take()).map_or(0.0, |b| b.carbon());
            self.pool[Field::PomC as usize] += eggs;
            self.pool[Field::PomN as usize] += eggs * BIOMASS_N_PER_C;
            self.pool[Field::PomP as usize] += eggs * BIOMASS_P_PER_C;
            for (field, v) in crate::food::PARTICLES.into_iter().zip(f.gut()) {
                self.pool[field as usize] += v;
            }
            return false;
        }
        f.a.c += r.d_c;
        f.a.reserve = (f.a.reserve + r.d_reserve).max(0.0);
        f.a.harm = (f.a.harm + r.d_harm).clamp(0.0, 1.0);
        let shell_per_c = self.animals.defs[f.a.species as usize].body.shell_mol_per_c;
        if f.crab.is_none() {
            f.shell_mol += self.build_shell(cache.vol.pool_m3, r.grew_c * shell_per_c);
        }
        if f.crab.is_some() {
            // a crab's shell grows only at its moults
            self.crab_moult(f, cache.vol.pool_m3, dt_s);
            self.crab_brood(f, dt_s);
            let def = &self.animals.defs[f.a.species as usize];
            f.a.since_meal_s = crate::animal::crab::unfed_s(def, f.a.since_meal_s, r.ate_c);
        } else if r.ate_c > 0.0 && f.fish.is_none() && f.slug.is_none() {
            f.a.since_meal_s = 0.0;
        }
        let def = &self.animals.defs[f.a.species as usize];
        crate::animal::breed::advance_stage_at(def, &mut f.a, self.temp_c);
        f.a.brood_s = (f.a.brood_s - dt_s).max(0.0);
        const SALT_SPAWN: u64 = 0xA42C_0002;
        let mut rng = crate::rng::Rng::new(self.cfg.seed ^ SALT_SPAWN, self.step, f.a.id);
        let (sigma, scent_sigma) = (self.params.animal.mutation_sigma as f32, self.params.animal.scent_individual as f32);
        match crate::animal::spawn::spawn(def, f, breed, &mut rng, sigma, scent_sigma) {
            Some(crate::animal::spawn::Release::Eggs(cohort)) => {
                self.animals.water.today.eggs += cohort.eggs;
                self.animals.species_today_mut(cohort.species).eggs += cohort.eggs;
                self.animals.water.cohorts.push(cohort);
            }
            Some(crate::animal::spawn::Release::Sperm { species, count, c }) => {
                self.animals.water.add_sperm(species, count);
                self.pool[Field::PomC as usize] += c;
                self.pool[Field::PomN as usize] += c * BIOMASS_N_PER_C;
                self.pool[Field::PomP as usize] += c * BIOMASS_P_PER_C;
            }
            None => {}
        }
        true
    }

    /// Takes the calcium, carbonate and alkalinity of up to `want` mol of shell out of an open
    /// water of `pool_m3`, at most a quarter of what is there and none where aragonite would
    /// dissolve; the shell built, mol.
    pub(crate) fn build_shell(&mut self, pool_m3: f64, want: f64) -> f64 {
        if want <= 0.0 || pool_m3 <= 0.0 {
            return 0.0;
        }
        let ph = &self.params.physics;
        let omega = crate::carbonate::solve(
            self.pool[Field::Dic as usize] / pool_m3,
            self.pool[Field::Alk as usize] / pool_m3,
            self.pool[Field::Ca as usize] / pool_m3,
            self.temp_c,
            ph.salinity,
            ph.rho_sw,
        )
        .omega_arag;
        if omega.is_nan() || omega <= 1.0 {
            return 0.0;
        }
        let avail = self.pool[Field::Ca as usize]
            .max(0.0)
            .min(self.pool[Field::Dic as usize].max(0.0))
            .min(0.5 * self.pool[Field::Alk as usize].max(0.0));
        let d_shell = want.min(0.25 * avail).max(0.0);
        self.pool[Field::Ca as usize] -= d_shell;
        self.pool[Field::Dic as usize] -= d_shell;
        self.pool[Field::Alk as usize] -= 2.0 * d_shell;
        self.ledger.water_o -= d_shell;
        d_shell
    }

    /// Books what an animal's body step moved: the open water, the pores, the strains and the
    /// water formed by burning.
    pub(crate) fn book_animal_out(&mut self, r: &crate::animal::body::AnimalOut) {
        for f in 0..N_FIELDS {
            self.pool[f] += r.d_pool[f];
        }
        for (slot, d) in &r.d_pore {
            for f in 0..N_FIELDS {
                self.pore.f[f][*slot] += d[f];
            }
        }
        apply_animal_strains(&mut self.reg, &mut self.pore, &mut self.pool, &r.d_strains);
        self.ledger.water_o += r.d_h2o;
    }

    /// Once an hour, after growth, in colony order: every stony colony that would release a
    /// larva (`coral::breed::wants_to_spawn`, by its patches' last answers) releases one,
    /// and it settles on rock of either layer, the front of the rock included, where the noon
    /// light and the current are what its species needs (`coral::breed::settle`). A colony
    /// releases at most one larva a turn, and a recruit none in the turn it settled. Returns
    /// whether a colony was added.
    pub(crate) fn spawn_corals(&mut self, sensed: &Sensed) -> bool {
        let mut changed = false;
        // what the places offer, made when a larva first needs it and again after a recruit
        // has changed the shapes
        let mut ground: Option<(crate::coral::place::NoonLight, [Flow; 2])> = None;
        let mut needs: Vec<Option<crate::coral::needs::Needs>> = vec![None; self.corals.species.len()];
        for i in 0..self.corals.colonies.len().min(sensed.exprs.len()) {
            let c = &self.corals.colonies[i];
            let sp = &self.corals.species[c.species as usize];
            // (an anemone's polyp breeds by its own rule, not as a coral)
            if sp.stony.is_none() || sp.plan == crate::coral::BodyPlan::Anemone || !c.alive {
                continue;
            }
            let areas: Vec<f64> = sensed.envs[i].iter().map(|e| e.area_m2).collect();
            let moon_lit = crate::light::moon_lit(self.clock.unix_s(self.step));
            if !crate::coral::breed::wants_to_spawn(c, sp, &sensed.exprs[i], &areas, self.step, moon_lit) {
                continue;
            }
            let (species, parent) = (c.species as usize, c.id);
            let needs = needs[species].get_or_insert_with(|| sp.needs(&self.params)).clone();
            let (noon, speeds) =
                ground.get_or_insert_with(|| (crate::coral::place::NoonLight::of(self), self.speeds()));
            let at = crate::coral::breed::Ground { light: [&noon.light[0], &noon.light[1]], speeds, needs: &needs };
            let settled = crate::coral::breed::settle(
                &mut self.corals,
                [&self.grid, &self.front],
                &at,
                i,
                &self.cfg,
                self.cfg.seed,
                self.step,
                &self.params,
            );
            if let Some((child, layer, cells)) = settled {
                self.shape_changed(layer, &cells);
                self.corals.species_today_mut(species as u16).spawned += 1;
                self.events.push(Event::CoralSpawned { parent, child, step: self.step });
                ground = None;
                changed = true;
            }
        }
        changed
    }

    /// What this tank's open water holds now, without prey (`HeldWater::prey_c` 0).
    pub fn held_water(&self) -> HeldWater {
        let pool_m3 = self.volumes().pool_m3;
        let drifting: f64 = self.reg.strains.iter().map(|s| s.pool_c).sum();
        HeldWater { conc: self.pool.map(|a| a / pool_m3), drift_c: drifting / pool_m3, temp_c: self.temp_c, prey_c: 0.0 }
    }

    /// Sets the open water to `water`; what that adds is booked as imported, what it takes
    /// away as exported. Drifting microbes are not changed: `drift_c` is what the corals are
    /// told is drifting (see `step_corals_only`).
    pub fn hold_water(&mut self, water: &HeldWater) {
        let pool_m3 = self.volumes().pool_m3;
        self.hold_water_in(pool_m3, water);
    }

    /// As `hold_water`, for the dissolved fields only: the particles (`PomC`, `PomN`, `PomP`)
    /// are left as they are, to be eaten down and refilled by the tank's own life. The forager
    /// hatchery holds its side worlds' water so (framework design, section 8).
    pub fn hold_dissolved(&mut self, water: &HeldWater) {
        let pool_m3 = self.volumes().pool_m3;
        let mut held = water.clone();
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            held.conc[f as usize] = if pool_m3 > 0.0 { self.pool[f as usize] / pool_m3 } else { 0.0 };
        }
        held.temp_c = water.temp_c;
        self.hold_water_in(pool_m3, &held);
    }

    fn hold_water_in(&mut self, pool_m3: f64, water: &HeldWater) {
        for f in Field::ALL {
            let want = water.conc[f as usize] * pool_m3;
            let more = want - self.pool[f as usize];
            if more > 0.0 {
                self.ledger.imported.add(field_elements(f).scaled(more));
            } else {
                self.ledger.exported.add(field_elements(f).scaled(-more));
            }
            self.pool[f as usize] = want;
        }
        self.temp_c = water.temp_c;
    }

    /// One step of the clock, the lamp, the light and the corals only. No microbe eats or
    /// grows, nothing is transported, skimmed, dosed, fed or changed, and the flow field
    /// stays as it is (a changed shape leaves `corals.flow_stale` set). `water` is put back
    /// first (`hold_water`) on every step of the corals' bodies; the drifting cells the
    /// corals catch are those of `water`, booked as imported. The step numbers of the light,
    /// the bodies, growth and the skeleton's turn to rock are those of `step`.
    pub fn step_corals_only(&mut self, water: &HeldWater) {
        let mut cache = match self.cache.take() {
            Some(c) => c,
            None => Box::new(self.build_cache()),
        };
        cache.vol.pool_m3 = cache.full_pool_m3 * self.volume_factor;
        let pool_m3 = cache.vol.pool_m3;
        self.light_turn(&mut cache, pool_m3, false);
        let shapes_changed = self.corals_turn(&cache, pool_m3, Some(water));
        let shapes_changed = self.animals_turn(&cache) | shapes_changed;
        let mut cache = Some(cache);
        // (the skeleton's turn comes whether or not a shape changed in this step, as in `step`)
        let to_rock = self.step % STEPS_PER_DAY == FLOW_AT && self.skeleton_to_rock();
        if shapes_changed || to_rock {
            cache = None;
        }
        if self.end_corals_day() {
            cache = None;
        }
        self.step += 1;
        self.cache = cache;
    }

    /// Every step: every patch of every living colony runs its colony's network on what it
    /// senses (`Corals::sense`). Returns what the patches met and what they answered, per
    /// colony; `None` in a tank without a living coral.
    pub(crate) fn sense(&mut self, cache: &Cache, pool_m3: f64, drift_c: Option<f64>) -> Option<Sensed> {
        if !self.corals.colonies.iter().any(|c| c.alive) {
            return None;
        }
        let water = self.coral_water(pool_m3, drift_c);
        let mut envs: Vec<Vec<PatchEnv>> = (0..self.corals.colonies.len())
            .map(|i| {
                if self.corals.colonies[i].alive {
                    self.patch_envs(i, &cache.face_light[i], &water)
                } else {
                    Vec::new()
                }
            })
            .collect();
        for contact in &cache.coral_contacts {
            envs[contact.attacker.0 as usize][contact.attacker.1 as usize].in_reach = true;
        }
        let food = water.0[Field::PomC as usize] + water.1;
        let exprs = self.corals.sense(&envs, &cache.foreign, food, DT_S, &self.params);
        Some(Sensed { envs, exprs })
    }

    /// What every cell of colony `colony` (an index into `corals.colonies`) senses and answers
    /// now, in cell order, built as the step builds them: the light on its face, and the
    /// inputs and outputs of its behaviour controller. Empty for a dead colony. The water, the
    /// light and the colony's reach are worked out once for all its cells.
    pub fn colony_views(&self, colony: usize) -> Vec<PatchView> {
        let c = &self.corals.colonies[colony];
        if !c.alive {
            return Vec::new();
        }
        let pool_m3 = self.volumes().pool_m3;
        let water = self.coral_water(pool_m3, None);
        let light = self.face_light(colony);
        let envs = self.patch_envs(colony, &light, &water);
        let food = water.0[Field::PomC as usize] + water.1;
        let foreign = self.corals.foreign();
        let inputs = crate::coral::brain::colony_inputs(c, &envs, food, &foreign[colony]);
        let def = &self.corals.species[c.species as usize];
        let outputs = c.behaviour.answers(def.rule, &def.body, &inputs, self.params.coral.touch_close_at as f32);
        c.cells
            .iter()
            .enumerate()
            .map(|(k, _)| PatchView { light: light[k], inputs: inputs[k], outputs: outputs[k] })
            .collect()
    }

    /// What the patch of colony `colony_id` at fine cell (x, y) of its layer senses and
    /// answers now: the inputs and outputs of its network (see `colony_views`).
    /// `None` if there is no such patch or the colony is dead.
    pub fn patch_view(&self, colony_id: u32, x: usize, y: usize) -> Option<([f32; N_IN], [f32; N_OUT])> {
        let i = self.corals.colonies.iter().position(|c| c.id == colony_id && c.alive)?;
        let k = self.corals.colonies[i].cells.iter().position(|cell| (cell.x as usize, cell.y as usize) == (x, y))?;
        let v = self.colony_views(i).swap_remove(k);
        Some((v.inputs, v.outputs))
    }

    /// One coral step: every living colony's body (`coral::body::budget`) with what
    /// `sense` found, the open water shared out so that all colonies together take no more
    /// than `coral.uptake_share` of any field. Budgets are worked out side by side and
    /// applied in colony order. Then the attacks, in the order of `contacts`
    /// (`Corals::contacts`): a patch that touches water takes `attack_rate` × its attack ×
    /// the step's share of a day off the host and symbiont tissue of every patch in its
    /// reach; the tissue becomes particles, the attacker gains nothing (it paid in its
    /// budget). Returns whether a shape changed (a colony died).
    /// `held` is the drifting cells (mol C) and the prey (mol C per m³ at the polyps) of water
    /// that is held: the corals then eat of those, what they eat is booked as imported, and
    /// the tank's own strains are left alone. The held prey is caught as its mean: each patch
    /// takes its chance of what stands beside it (`prey_water`).
    pub(crate) fn coral_step(&mut self, sensed: &Sensed, contacts: &[Contact], held: Option<(f64, f64)>) -> bool {
        let alive: Vec<usize> = (0..self.corals.colonies.len()).filter(|i| self.corals.colonies[*i].alive).collect();
        if alive.is_empty() {
            return false;
        }
        let dt_s = COR_EVERY as f64 * DT_S;
        let held_drift = held.map(|h| h.0);
        let drifting: f64 = held_drift.unwrap_or_else(|| self.reg.strains.iter().map(|s| s.pool_c).sum());
        let (envs, exprs) = (&sensed.envs, &sensed.exprs);
        let (corals, p) = (&self.corals, &self.params);
        let of = |k: usize| {
            (alive[k], &corals.colonies[alive[k]], &corals.species[corals.colonies[alive[k]].species as usize])
        };
        let demands: Vec<Demand> = (0..alive.len())
            .into_par_iter()
            .map(|k| {
                let (i, c, sp) = of(k);
                demand(c, sp, &envs[i], &exprs[i], dt_s, p)
            })
            .collect();
        let mut total = Demand { fields: [0.0; N_FIELDS], drift_c: 0.0 };
        for d in &demands {
            for f in 0..N_FIELDS {
                total.fields[f] += d.fields[f];
            }
            total.drift_c += d.drift_c;
        }
        let share = Share::of(&total, &self.pool, drifting, p.coral.uptake_share);
        // The animals the patches catch: taken out of the tank here, digested in the budgets.
        let mut prey = self.catch_animals(&alive, envs, dt_s);
        if let Some(density) = held.map(|h| h.1).filter(|d| *d > 0.0) {
            for ((layer, ..), patches) in self.prey_water(&alive, envs) {
                let hazard: f64 = patches.iter().map(|p| p.2).sum();
                let cell_m3 = self.cfg.cell_m3_of(if layer == Layer::Front as usize { Layer::Front } else { Layer::Rock });
                let caught = density * cell_m3 / (FINE * FINE) as f64 * (1.0 - (-hazard * dt_s).exp());
                for (k, kc, h) in patches {
                    prey[k].push((kc, caught * h / hazard));
                }
                self.ledger.imported.add(biomass_elements().scaled(caught));
            }
        }
        // Drifting eggs and larvae are caught by colonies whose species catches zooplankton
        // (`catch_copepods > 0`; not xenia), cleared from `pool_m3` directly by
        // `catch_copepods * area * ext * dt_s / pool_m3` (independent of drifting microbes or
        // `COUT_FEED`), delivered as prey to the colony's first living surface patch.
        let pool_m3 = self.full_pool_m3() * self.volume_factor;
        if !self.animals.water.cohorts.is_empty() && pool_m3 > 0.0 {
            let mut shares: Vec<f64> = alive
                .iter()
                .map(|&i| {
                    let c = &self.corals.colonies[i];
                    let sp = &self.corals.species[c.species as usize];
                    if sp.body.catch_copepods <= 0.0 {
                        return 0.0;
                    }
                    let cleared_m3: f64 = c
                        .cells
                        .iter()
                        .zip(&envs[i])
                        .filter(|(cell, env)| env.area_m2 > 0.0 && cell.host_c > 0.0)
                        .map(|(cell, env)| {
                            sp.body.catch_copepods * env.area_m2 * (cell.ext as f64).clamp(0.0, 1.0) * dt_s
                        })
                        .sum();
                    (cleared_m3 / pool_m3).max(0.0)
                })
                .collect();
            let total_share: f64 = shares.iter().sum();
            if total_share > 0.0 {
                let taken_total = 1.0 - (-total_share).exp();
                let scale = taken_total / total_share;
                for s in &mut shares {
                    *s *= scale;
                }
                let left = (1.0 - taken_total).max(0.0);
                let mut caught_c = vec![0.0; alive.len()];
                let mut caught_n = 0.0;
                let mut caught_by_sp: Vec<(u16, f64)> = Vec::new();
                for c in &mut self.animals.water.cohorts {
                    let n = c.eggs + c.larvae;
                    if n <= 0.0 {
                        continue;
                    }
                    for (k, s) in shares.iter().enumerate() {
                        caught_c[k] += n * s * c.c_each;
                    }
                    let taken_n = n * (1.0 - left);
                    caught_n += taken_n;
                    if let Some((_, count)) = caught_by_sp.iter_mut().find(|(sp, _)| *sp == c.species) {
                        *count += taken_n;
                    } else {
                        caught_by_sp.push((c.species, taken_n));
                    }
                    c.eggs *= left;
                    c.larvae *= left;
                }
                for (k, c_mol) in caught_c.into_iter().enumerate() {
                    if c_mol > 0.0 {
                        let target = self.corals.colonies[alive[k]]
                            .cells
                            .iter()
                            .enumerate()
                            .find(|(idx, cell)| envs[alive[k]][*idx].area_m2 > 0.0 && cell.host_c > 0.0)
                            .map_or(0, |(idx, _)| idx);
                        prey[k].push((target, c_mol));
                        self.animals.today.caught_c += c_mol;
                    }
                }
                self.animals.today.caught += caught_n.round() as u64;
                for (sp, n) in caught_by_sp {
                    self.animals.species_today_mut(sp).caught += n.round() as u64;
                }
            }
        }
        let (corals, p) = (&self.corals, &self.params);
        let of = |k: usize| {
            (alive[k], &corals.colonies[alive[k]], &corals.species[corals.colonies[alive[k]].species as usize])
        };
        let outs: Vec<ColonyOut> = (0..alive.len())
            .into_par_iter()
            .map(|k| {
                let (i, c, sp) = of(k);
                if prey[k].is_empty() {
                    budget(c, sp, &envs[i], &exprs[i], &share, dt_s, p)
                } else {
                    let mut env = envs[i].clone();
                    for (cell, c_mol) in &prey[k] {
                        env[*cell].prey_c += c_mol;
                    }
                    budget(c, sp, &env, &exprs[i], &share, dt_s, p)
                }
            })
            .collect();

        // Apply, in colony order.
        let mut eaten = 0.0;
        let mut freed: Vec<(Layer, Vec<(usize, usize)>)> = Vec::new();
        for (&i, out) in alive.iter().zip(outs) {
            for f in 0..N_FIELDS {
                self.pool[f] += out.d_pool[f];
            }
            if self.plumes {
                self.plume_day.add(self.corals.colonies[i].id, &out.d_pool);
            }
            self.ledger.water_o += out.d_h2o;
            eaten += out.eaten_c;
            let eaten_step = out.eaten_c + out.eaten_pom_c + out.absorbed_c + out.prey_c;
            let today = &mut self.corals.today;
            today.fixed_c += out.fixed_c;
            today.burnt_c += out.burnt_c;
            today.eaten_c += eaten_step;
            let sp_idx = self.corals.colonies[i].species;
            {
                let sd = self.corals.species_today_mut(sp_idx);
                sd.fixed_c += out.fixed_c;
                sd.burnt_c += out.burnt_c;
                sd.eaten_c += eaten_step;
            }
            let stony = self.corals.species[sp_idx as usize].plan.is_stony();
            let c = &mut self.corals.colonies[i];
            c.reserve_c = (c.reserve_c + out.d_reserve).max(0.0);
            c.skeleton_mol += out.d_skeleton;
            for (cell, d) in c.cells.iter_mut().zip(&out.cells) {
                cell.host_c = (cell.host_c + d.d_host).max(0.0);
                cell.sym_c = (cell.sym_c + d.d_sym).max(0.0);
                cell.stress = d.stress;
                cell.pulse = d.pulse;
                cell.pigment = d.pigment;
            }
            if let Some(cause) = out.died {
                // a stony coral leaves its skeleton standing, a soft coral leaves nothing
                c.alive = false;
                c.reserve_c = 0.0;
                for tip in &mut c.tips {
                    tip.live = false;
                }
                let cells: Vec<(usize, usize)> =
                    c.cells.iter().map(|cell| (cell.x as usize, cell.y as usize)).collect();
                let (layer, id) = (c.layer, c.id);
                if !stony {
                    c.cells.clear();
                    c.stalks.clear();
                }
                let grid = if layer == Layer::Rock { &self.grid } else { &self.front };
                let mark = if stony { crate::coral::DEAD } else { crate::coral::FREE };
                for (x, y) in &cells {
                    self.corals.occ[layer as usize].set(grid, *x, *y, mark);
                }
                self.corals.species_today_mut(sp_idx).died += 1;
                self.events.push(Event::CoralDied { id, step: self.step, cause: cause.to_string() });
                freed.push((layer, cells));
            }
        }
        if self.plumes {
            self.plume_day.secs += dt_s;
        }
        // The attacks. A colony that died in this step neither attacks nor is attacked.
        // Incoming damage to each victim cell accumulates additively across attacking patches,
        // capped at 100% per day (`dt_day`), and preserves the `sym_remnant` floor on symbionts.
        let dt_day = dt_s / 86400.0;
        let report = self.step % GROW_EVERY == 2;
        let mut pairs: std::collections::BTreeMap<(usize, usize), f64> = Default::default();
        let mut incoming: std::collections::BTreeMap<(usize, usize), Vec<(usize, f64)>> = Default::default();
        for contact in contacts {
            let (a, ka) = (contact.attacker.0 as usize, contact.attacker.1 as usize);
            let (v, kv) = (contact.victim.0 as usize, contact.victim.1 as usize);
            let colonies = &self.corals.colonies;
            if !colonies[a].alive
                || !colonies[v].alive
                || envs[a][ka].area_m2 <= 0.0
                || colonies[a].cells[ka].host_c <= 0.0
                || colonies[a].cells[ka].ext <= 0.05
            {
                continue;
            }
            let rate = self.corals.species[colonies[a].species as usize].body.attack_rate;
            if rate <= 0.0 {
                continue;
            }
            let share = rate * (exprs[a][ka][COUT_ATTACK] as f64).clamp(0.0, 1.0) * dt_day;
            if share > 0.0 {
                incoming.entry((v, kv)).or_default().push((a, share));
            }
        }
        let mut lost_all = 0.0;
        for ((v, kv), hits) in incoming {
            let raw_sum: f64 = hits.iter().map(|(_, s)| *s).sum();
            if raw_sum <= 0.0 {
                continue;
            }
            let applied = raw_sum.min(dt_day.min(1.0));
            let sp_v = &self.corals.species[self.corals.colonies[v].species as usize];
            let sym_floor = sp_v.body.sym_remnant * sp_v.body.sym_c_m2 * envs[v][kv].area_m2;
            let cell = &mut self.corals.colonies[v].cells[kv];
            let lost_host = cell.host_c * applied;
            let max_sym_loss = if cell.sym_c > sym_floor { cell.sym_c - sym_floor } else { 0.0 };
            let lost_sym = (cell.sym_c * applied).min(max_sym_loss);
            cell.host_c -= lost_host;
            cell.sym_c -= lost_sym;
            let lost = lost_host + lost_sym;
            lost_all += lost;
            if report && lost > 0.0 {
                for (a, s) in hits {
                    *pairs.entry((a, v)).or_default() += lost * (s / raw_sum);
                }
            }
        }
        // one event for each pair of colonies, in the colonies' order
        for ((a, v), lost_c) in pairs {
            if lost_c > 0.0 {
                let (attacker, victim) = (self.corals.colonies[a].id, self.corals.colonies[v].id);
                self.events.push(Event::CoralAttacked { attacker, victim, step: self.step, lost_c });
            }
        }
        self.pool[Field::PomC as usize] += lost_all;
        self.pool[Field::PomN as usize] += lost_all * BIOMASS_N_PER_C;
        self.pool[Field::PomP as usize] += lost_all * BIOMASS_P_PER_C;
        if held_drift.is_some() {
            self.ledger.imported.add(biomass_elements().scaled(eaten));
        } else if eaten > 0.0 && drifting > 0.0 {
            let share_eaten = (eaten / drifting).clamp(0.0, 1.0);
            for s in &mut self.reg.strains {
                let (_, si) = s.take_pool_c(s.pool_c * share_eaten);
                self.pool[Field::Opal as usize] += si;
            }
        }
        for (layer, cells) in &freed {
            self.shape_changed(*layer, cells);
        }
        // a polyp whose colony died goes with it
        self.polyps_after_corals();
        !freed.is_empty()
    }

    /// Which animals the living colonies `alive` (indices into `corals.colonies`) catch in a
    /// coral step of `dt_s`, given what their cells meet (`envs`, per colony). An animal in a
    /// fine cell of a layer with cells that touches (or is) a patch's cell of a catching
    /// species meets the summed hazard of those patches (`coral::body::catch_hazard`); it is
    /// caught with the chance `1 − exp(−hazard × dt_s)`, one draw keyed by the seed, the step
    /// and its id, and then by one of the patches in proportion to their hazards. Caught animals
    /// leave the list (an animal is caught at most once). Returns, per entry of `alive`, the
    /// cells that caught and the carbon (structure and reserve) of what each caught, mol C.
    pub(crate) fn catch_animals(
        &mut self,
        alive: &[usize],
        envs: &[Vec<PatchEnv>],
        dt_s: f64,
    ) -> Vec<Vec<(usize, f64)>> {
        const SALT_CATCH: u64 = 0xA41C_0001;
        let mut prey: Vec<Vec<(usize, f64)>> = vec![Vec::new(); alive.len()];
        if self.animals.list.is_empty() {
            return prey;
        }
        // the patches that catch, by layer and fine cell: (entry of `alive`, cell, hazard per s)
        let mut patches: std::collections::BTreeMap<(usize, usize, usize), (usize, usize, f64)> = Default::default();
        for (k, &i) in alive.iter().enumerate() {
            let c = &self.corals.colonies[i];
            let body = &self.corals.species[c.species as usize].body;
            if body.catch_copepods <= 0.0 {
                continue;
            }
            let cell_m3 = self.cfg.cell_m3_of(c.layer) / (FINE * FINE) as f64;
            for (kc, cell) in c.cells.iter().enumerate() {
                let h = crate::coral::body::catch_hazard(body, cell.ext, envs[i][kc].area_m2, cell_m3);
                if h > 0.0 {
                    patches.insert((c.layer as usize, cell.x as usize, cell.y as usize), (k, kc, h));
                }
            }
        }
        if patches.is_empty() {
            return prey;
        }
        let (seed, step) = (self.cfg.seed, self.step);
        let list = std::mem::take(&mut self.animals.list);
        let mut kept = Vec::with_capacity(list.len());
        for a in list {
            if !self.animals.defs.get(a.species as usize).is_some_and(|d| d.coral_prey) {
                kept.push(a);
                continue;
            }
            let layer = if a.on_face {
                Layer::Front
            } else {
                match a.layer {
                    crate::animal::Layer3::Front => Layer::Front,
                    crate::animal::Layer3::Rock => Layer::Rock,
                    crate::animal::Layer3::Back => {
                        kept.push(a);
                        continue;
                    }
                }
            };
            let (fx, fy) = crate::animal::senses::fine_cell(self, a.x, a.y);
            let mut near: Vec<(usize, usize, f64)> = Vec::new();
            for y in fy.saturating_sub(1)..=fy + 1 {
                for x in fx.saturating_sub(1)..=fx + 1 {
                    if let Some(p) = patches.get(&(layer as usize, x, y)) {
                        near.push(*p);
                    }
                }
            }
            let hazard: f64 = near.iter().map(|p| p.2).sum();
            if hazard <= 0.0 {
                kept.push(a);
                continue;
            }
            let chance = 1.0 - (-hazard * dt_s).exp();
            let u = crate::rng::Rng::new(seed ^ SALT_CATCH, step, a.id).unit();
            if u >= chance {
                kept.push(a);
                continue;
            }
            // which patch: in proportion to the hazards, by where the draw fell
            let mut at = u / chance * hazard;
            let mut pick = near[near.len() - 1];
            for p in &near {
                if at < p.2 {
                    pick = *p;
                    break;
                }
                at -= p.2;
            }
            prey[pick.0].push((pick.1, a.carbon()));
            let rep = self.animals.represented(a.species);
            self.animals.today.caught += rep;
            self.animals.today.caught_c += a.carbon();
            self.animals.species_today_mut(a.species).caught += rep;
        }
        self.animals.list = kept;
        prey
    }

    /// The free water within reach of the colonies `alive`: by layer and fine cell, the patches
    /// that catch an animal standing there and each one's hazard per s (`catch_animals`).
    fn prey_water(&self, alive: &[usize], envs: &[Vec<PatchEnv>]) -> std::collections::BTreeMap<(usize, usize, usize), Vec<(usize, usize, f64)>> {
        use crate::animal::senses::{Spot, where_is};
        let mut water: std::collections::BTreeMap<_, Vec<_>> = Default::default();
        for (k, &i) in alive.iter().enumerate() {
            let c = &self.corals.colonies[i];
            let body = &self.corals.species[c.species as usize].body;
            let layer = if c.layer == Layer::Rock { crate::animal::Layer3::Rock } else { crate::animal::Layer3::Front };
            let cell_m3 = self.cfg.cell_m3_of(c.layer) / (FINE * FINE) as f64;
            for (kc, (cell, env)) in c.cells.iter().zip(&envs[i]).enumerate() {
                let h = crate::coral::body::catch_hazard(body, cell.ext, env.area_m2, cell_m3);
                if h <= 0.0 {
                    continue;
                }
                let (x, y) = (cell.x as usize, cell.y as usize);
                for ny in y.saturating_sub(1)..=y + 1 {
                    for nx in x.saturating_sub(1)..=x + 1 {
                        if matches!(where_is(self, layer, nx, ny), Spot::Water | Spot::Surface { .. }) {
                            water.entry((c.layer as usize, nx, ny)).or_default().push((k, kc, h));
                        }
                    }
                }
            }
        }
        water
    }

    /// The prey beside the living corals now (anemones left out): the carbon of the animals they
    /// catch that stand in the free fine cells touching a patch that catches, over the volume of
    /// those cells, mol C per m³. Held water of this much prey (`HeldWater::prey_c`) feeds the
    /// corals what this tank does on the mean. 0 without a coral that catches.
    pub fn coral_prey_c_m3(&self) -> f64 {
        let corals = &self.corals;
        let alive: Vec<usize> = (0..corals.colonies.len())
            .filter(|&i| corals.colonies[i].alive && !corals.is_anemone(&corals.colonies[i]))
            .collect();
        if alive.is_empty() {
            return 0.0;
        }
        let water = self.coral_water(self.volumes().pool_m3, None);
        let mut envs = vec![Vec::new(); corals.colonies.len()];
        for &i in &alive {
            envs[i] = self.patch_envs(i, &self.face_light(i), &water);
        }
        let near = self.prey_water(&alive, &envs);
        let fine = (FINE * FINE) as f64;
        let volume: f64 = near
            .keys()
            .map(|k| self.cfg.cell_m3_of(if k.0 == Layer::Front as usize { Layer::Front } else { Layer::Rock }) / fine)
            .sum();
        let prey: f64 = self
            .animals
            .list
            .iter()
            .filter(|a| self.animals.defs.get(a.species as usize).is_some_and(|d| d.coral_prey))
            .filter(|a| {
                let layer = match (a.on_face, a.layer) {
                    (true, _) | (false, crate::animal::Layer3::Front) => Layer::Front,
                    (false, crate::animal::Layer3::Rock) => Layer::Rock,
                    (false, crate::animal::Layer3::Back) => return false,
                };
                let (fx, fy) = crate::animal::senses::fine_cell(self, a.x, a.y);
                near.contains_key(&(layer as usize, fx, fy))
            })
            .map(|a| a.carbon())
            .sum();
        if volume > 0.0 { prey / volume } else { 0.0 }
    }

    /// At the last step of a tank day (`FLOW_AT`): the day's totals become yesterday's and
    /// the count starts anew, and the plumes follow the day just ended (`end_plume_day`).
    /// Returns whether the plumes changed.
    fn end_corals_day(&mut self) -> bool {
        if self.step % STEPS_PER_DAY == FLOW_AT {
            self.corals.yesterday = std::mem::take(&mut self.corals.today);
            self.corals.yesterday_by_species = std::mem::take(&mut self.corals.today_by_species);
            self.animals.yesterday = std::mem::take(&mut self.animals.today);
            for c in self.animals.foragers.iter_mut().filter_map(|f| f.crab.as_mut()) {
                c.reward_yesterday = std::mem::take(&mut c.reward_today);
            }
            self.animals.yesterday_by_species = std::mem::take(&mut self.animals.today_by_species);
            self.animals.water.yesterday = std::mem::take(&mut self.animals.water.today);
            return self.end_plume_day();
        }
        false
    }

    /// The plumes of the next day: in an aquarium (`plumes`) with a living colony that
    /// exchanged something with the water today, worked out from what each did on average
    /// (`plume::compute_plume`); otherwise none. A side world with plumes off works out
    /// nothing and keeps what it holds. The day's sums start anew. Returns whether the
    /// plumes changed.
    pub(crate) fn end_plume_day(&mut self) -> bool {
        let day = std::mem::take(&mut self.plume_day);
        if !self.plumes {
            return false;
        }
        let living: Vec<&Colony> = self.corals.colonies.iter().filter(|c| c.alive && !c.cells.is_empty()).collect();
        let ids: Vec<u32> = living.iter().map(|c| c.id).collect();
        let exchanges = day.exchanges(&ids);
        let next = if exchanges.is_empty() {
            Plume::default()
        } else {
            let places: Vec<ColonyPlace> = living
                .iter()
                .map(|c| {
                    let mut cells: Vec<(usize, usize)> =
                        c.cells.iter().map(|k| (k.x as usize / FINE, k.y as usize / FINE)).collect();
                    cells.sort_unstable();
                    cells.dedup();
                    ColonyPlace { colony: c.id, layer: c.layer, cells }
                })
                .collect();
            let geometry = Geometry {
                rock: &self.grid,
                front: &self.front,
                depth_m: self.cfg.depth_m,
                overflow: crate::flow::overflow_of(&self.equip.pumps),
                spread_m2_s: self.params.plume.spread_m2_s,
            };
            compute_plume(&self.current, &geometry, &places, &exchanges, self.cfg.seed)
        };
        let changed = next != self.plume;
        self.plume = next;
        changed
    }

    /// What the films of `slot` meet of the plumes, per plume field: the mean over the faces
    /// the slot has to open water of its layer (`Grid::is_open`), a rock surface of the slice
    /// also its face to the front layer's water. Nothing where there is no plume or no face.
    fn film_excess(&self, slot: usize, filled: &[Vec<bool>; 2]) -> [f64; N_PLUME] {
        let mut sum = [0.0; N_PLUME];
        // the glass stands away from the corals: its film meets no plume (author's call)
        if self.plume.is_empty() || slot >= self.glass_base() {
            return sum;
        }
        let (layer, local) = self.place_of(slot);
        let grid = self.layer_grid(layer);
        // a face meets what the water in front of its rock holds; where that is not open
        // water, what its back meets
        let face = grid.is_face(local);
        let (x, y) = grid.slot_xy(grid.surface_of(local));
        let mut faces = 0usize;
        let mut add = |layer: Layer, x: usize, y: usize| {
            let e = self.plume.excess(layer, x, y, None);
            for k in 0..N_PLUME {
                sum[k] += e[k];
            }
            faces += 1;
        };
        let front_open = layer == Layer::Rock
            && grid.kind(x, y) == CellKind::Rock
            && self.front.is_open(x, y, &filled[Layer::Front as usize]);
        if !(face && front_open) {
            for (nx, ny) in grid.neighbours(x, y) {
                if grid.is_open(nx, ny, &filled[layer as usize]) {
                    add(layer, nx, ny);
                }
            }
        }
        if front_open {
            add(Layer::Front, x, y);
        }
        if faces > 0 {
            for v in &mut sum {
                *v /= faces as f64;
            }
        }
        sum
    }

    /// Once an hour, in colony order: every living stony colony tries its tips
    /// (`coral::skeleton::grow`) and every living soft colony fits its stalks to its tissue
    /// (`coral::soft::reshape`); a stalk that starts far from its colony leaves it
    /// (`coral::breed::split`). Colonies added in the turn wait for the next; anemones' colonies
    /// are left to their polyps. Returns whether any shape changed.
    pub(crate) fn grow_corals(&mut self) -> bool {
        let mut changed = false;
        for i in 0..self.corals.colonies.len() {
            // an anemone's body follows its polyp (`coral::anemone::reshape`), not this
            if self.corals.is_anemone(&self.corals.colonies[i]) {
                continue;
            }
            let room = self.params.coral.max_patches.saturating_sub(self.corals.n_patches());
            let layer = self.corals.colonies[i].layer;
            let (grid, behind, light) = match layer {
                Layer::Rock => (&self.grid, None, &self.light),
                Layer::Front => (&self.front, Some(&self.grid), &self.light_front),
            };
            let Corals { colonies, occ, species, .. } = &mut self.corals;
            let c = &mut colonies[i];
            let sp = &species[c.species as usize];
            let (seed, step, id) = (self.cfg.seed, self.step, c.id);
            let occ = &mut occ[layer as usize];
            let mut new_stalk = None;
            let mut crowded = false;
            let cells = if sp.soft.is_some() {
                match reshape(c, occ, grid, behind, &self.cfg, light, sp, seed, step, room) {
                    Reshaped::Same => Vec::new(),
                    Reshaped::Crowded => {
                        let per_day = sp.soft.as_ref().map_or(0.0, |so| so.let_go_per_day);
                        crowded = crate::coral::drift::lets_go(per_day, seed, id, step);
                        Vec::new()
                    }
                    Reshaped::Grew(cells, stalk) => {
                        self.events.push(Event::CoralGrew { id, step, cells: cells.len() as u32 });
                        new_stalk = stalk;
                        cells
                    }
                    Reshaped::Shrank(cells) => {
                        self.events.push(Event::CoralShrank { id, step, cells: cells.len() as u32 });
                        cells
                    }
                }
            } else {
                let cells = grow(c, occ, grid, &self.cfg, light, sp, seed, step, room);
                if !cells.is_empty() {
                    self.events.push(Event::CoralGrew { id, step, cells: cells.len() as u32 });
                }
                cells
            };
            // a stalk that started far from its colony becomes a colony of its own
            if let Some(stalk) = new_stalk
                && let Some(child) =
                    crate::coral::breed::split(&mut self.corals, i, stalk, &self.cfg, seed, step, &self.params)
            {
                self.corals.species_today_mut(self.corals.colonies[i].species).split += 1;
                self.events.push(Event::CoralSplit { parent: id, child, step });
            }
            // a well-fed colony with no room to grow may let an outer stalk go
            let cells = if crowded {
                let grids = [&self.grid, &self.front];
                match crate::coral::drift::let_go(&mut self.corals, i, grids, &self.cfg, seed, step, &self.params) {
                    Some((piece, _, freed)) => {
                        self.events.push(Event::PieceLetGo { parent: id, piece, step });
                        freed
                    }
                    None => cells,
                }
            } else {
                cells
            };
            if !cells.is_empty() {
                self.shape_changed(layer, &cells);
                changed = true;
            }
        }
        changed
    }

    /// At the day's end: every cell of the environment that dead skeleton fills
    /// (`coral::reef_rock::ready`) becomes rock, with a surface and an inside that hold pore
    /// water taken from the open water at its concentrations, and nothing else: no films, no
    /// particles, no bound phosphate. The dead fine cells there leave their colonies; their
    /// share of the skeleton is booked as exported (it is rock now, and rock is not in the
    /// books). Every vector indexed by slot is renumbered, the front layer's slots too when
    /// the slice gains some. The open water shrinks by the new rock. Dead colonies without
    /// cells are dropped. Returns whether anything changed; the caller drops its cache.
    pub(crate) fn skeleton_to_rock(&mut self) -> bool {
        if self.corals.colonies.iter().all(|c| c.alive) {
            return false;
        }
        let mut changed = false;
        for layer in [Layer::Rock, Layer::Front] {
            let cells = crate::coral::reef_rock::ready(&self.corals, layer);
            if cells.is_empty() {
                continue;
            }
            // the dead cells leave their colonies and the occupancy
            let env: std::collections::HashSet<(usize, usize)> = cells.iter().copied().collect();
            for c in self.corals.colonies.iter_mut().filter(|c| !c.alive && c.layer == layer) {
                let before = c.cells.len();
                c.cells.retain(|k| !env.contains(&(k.x as usize / FINE, k.y as usize / FINE)));
                let left = before - c.cells.len();
                if left > 0 {
                    let mol = c.skeleton_mol * left as f64 / before as f64;
                    c.skeleton_mol -= mol;
                    self.ledger.exported.add(Elements { ca: 1.0, c: 1.0, o: 3.0, ..Elements::default() }.scaled(mol));
                }
            }
            let grid = match layer {
                Layer::Rock => &self.grid,
                Layer::Front => &self.front,
            };
            for (ex, ey) in &cells {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    self.corals.occ[layer as usize].set(grid, ex * FINE + dx, ey * FINE + dy, crate::coral::FREE);
                }
            }
            self.turn_to_rock(layer, &cells);
            self.events.push(Event::SkeletonBecameRock { step: self.step, layer, cells: cells.len() as u32 });
            changed = true;
        }
        let colonies = self.corals.colonies.len();
        self.corals.colonies.retain(|c| c.alive || !c.cells.is_empty());
        changed |= self.corals.colonies.len() != colonies;
        if changed {
            self.light_from_profile();
            self.cache = None;
        }
        changed
    }

    /// Turns the environment cells `cells` of `layer` into rock: every slot is renumbered, the
    /// new rock's pores fill from the open water.
    pub(crate) fn turn_to_rock(&mut self, layer: Layer, cells: &[(usize, usize)]) {
        let old_vol = self.volumes();
        let old_pool_m3 = old_vol.pool_m3;
        let glass_water: Vec<f64> = old_vol.pore_water_m3[self.glass_base()..].to_vec();
        let conc = self.pool.map(|a| a / old_pool_m3);
        let grid = match layer {
            Layer::Rock => &self.grid,
            Layer::Front => &self.front,
        };
        // the layer's grid, and every slot's new number
        let (old_rock, old_front) = (self.grid.n_slots(), self.front.n_slots());
        let tiles = crate::glass::n_tiles(self.grid.w, self.grid.h);
        let (new_grid, local) = grid.with_rock_at(cells);
        // the glass follows both layers, tile for tile
        let glass = (0..tiles).map(|t| Some(old_rock + old_front + t));
        let map: Vec<Option<usize>> = match layer {
            Layer::Rock => local
                .iter()
                .map(|o| o.map(|s| s as usize))
                .chain((0..old_front).map(|k| Some(old_rock + k)))
                .chain(glass)
                .collect(),
            Layer::Front => (0..old_rock)
                .map(Some)
                .chain(local.iter().map(|o| o.map(|s| old_rock + s as usize)))
                .chain(glass)
                .collect(),
        };
        match layer {
            Layer::Rock => {
                self.grid = new_grid;
                self.faces = FaceShares::compute(&self.grid, &self.cfg, self.params.light.scatter);
            }
            Layer::Front => self.front = new_grid,
        }
        self.renumber_slots(&map);
        // the new rock's pores fill from the open water
        let vol = self.volumes();
        for (slot, _) in map.iter().enumerate().filter(|(_, old)| old.is_none()) {
            for f in 0..N_DISSOLVED {
                let amount = conc[f] * vol.pore_water_m3[slot];
                self.pore.f[f][slot] += amount;
                self.pool[f] -= amount;
            }
        }
        // a glass tile that front rock narrows keeps its concentrations and gives the rest to
        // the open water; one closed whole gives its film too
        let g = self.glass_base();
        for (t, &before) in glass_water.iter().enumerate() {
            let (slot, after) = (g + t, vol.pore_water_m3[g + t]);
            if after == before {
                continue;
            }
            let keep = if before > 0.0 { after / before } else { 0.0 };
            for f in 0..N_DISSOLVED {
                let amount = self.pore.f[f][slot];
                self.pore.f[f][slot] = amount * keep;
                self.pool[f] += amount - amount * keep;
            }
            if after == 0.0 {
                self.film_to_water(slot..slot + 1);
            }
        }
    }

    /// Moves the films of `slots` into the open water as particles, as `dynamics::bury`
    /// books a strain's biomass.
    fn film_to_water(&mut self, slots: std::ops::Range<usize>) {
        let (c, n, ph, op) =
            (Field::PomC as usize, Field::PomN as usize, Field::PomP as usize, Field::Opal as usize);
        for s in &mut self.reg.strains {
            let film: f64 = s.pore_c[slots.clone()].iter().sum();
            s.pore_c[slots.clone()].iter_mut().for_each(|v| *v = 0.0);
            self.pool[c] += film;
            self.pool[n] += film * BIOMASS_N_PER_C;
            self.pool[ph] += film * BIOMASS_P_PER_C;
            if !s.pore_si.is_empty() {
                let si: f64 = s.pore_si[slots.clone()].iter().sum();
                s.pore_si[slots.clone()].iter_mut().for_each(|v| *v = 0.0);
                self.pool[op] += si;
            }
        }
    }

    /// Moves everything stored per slot to new slot numbers: `map` names for every new slot
    /// the old slot it continues, or `None` for a slot that is new and starts empty. Every old
    /// slot must be continued by exactly one new slot.
    fn renumber_slots(&mut self, map: &[Option<usize>]) {
        let moved = |old: &[f64]| -> Vec<f64> { map.iter().map(|o| o.map_or(0.0, |k| old[k])).collect() };
        for f in &mut self.pore.f {
            *f = moved(f);
        }
        let blocks = map.len().div_ceil(BLOCK);
        for s in &mut self.reg.strains {
            s.pore_c = moved(&s.pore_c);
            if !s.pore_si.is_empty() {
                s.pore_si = moved(&s.pore_si);
            }
            s.active = (0..blocks)
                .map(|b| s.pore_c[b * BLOCK..((b + 1) * BLOCK).min(map.len())].iter().any(|c| *c != 0.0))
                .collect();
        }
        let old_n = map.iter().flatten().count();
        let mut new_of_old = vec![usize::MAX; old_n];
        for (new, old) in map.iter().enumerate() {
            if let Some(old) = old {
                new_of_old[*old] = new;
            }
        }
        debug_assert!(new_of_old.iter().all(|n| *n != usize::MAX), "an old slot was dropped");
        for slot in self.best_slot.iter_mut().flatten() {
            *slot = new_of_old[*slot];
        }
        // the hidden animals' pools follow their slots (the map is one to one, so no two meet)
        for p in &mut self.animals.pools {
            if let Some(&new) = new_of_old.get(p.slot as usize) {
                p.slot = new as u32;
            }
        }
        self.animals.pools.sort_by_key(|p| (p.slot, p.species));
    }

    /// Tells the world that fine cells of `layer` were taken or freed by a coral. Every change
    /// of a coral cell goes through this. The light follows the shapes at once; the cache
    /// (pairs, contacts, landing sites, face lists) is rebuilt on the next step, and with it
    /// the water counts as still in the cells that are now filled. The current itself is not
    /// computed anew: it is the aquarium's, from rock and sand alone.
    pub fn shape_changed(&mut self, _layer: Layer, _cells: &[(usize, usize)]) {
        self.light_from_profile();
        self.cache = None;
    }

    /// A layer as corals see it: its environment grid and the coral cells in its water.
    pub fn fine(&self, layer: Layer) -> Fine<'_> {
        let grid = match layer {
            Layer::Rock => &self.grid,
            Layer::Front => &self.front,
        };
        self.corals.fine(layer, grid)
    }

    /// The film of one pigment on the drawn rock faces of the slice, in mg C per m² of face:
    /// the carbon of every strain of that pigment on all faces over their area. What a keeper
    /// sees on the rock (`serve::runin` waits for the diatoms' brown film to pass).
    pub fn face_film_mg_m2(&self, pigment: crate::strain::Pigment) -> f64 {
        let faces = self.grid.face_pairs();
        if faces.is_empty() {
            return 0.0;
        }
        let carbon: f64 = self
            .reg
            .strains
            .iter()
            .filter(|s| s.pigment == pigment)
            .map(|s| faces.iter().map(|&(_, f)| s.pore_c[f as usize]).sum::<f64>())
            .sum();
        carbon * 12e3 / (faces.len() as f64 * self.volumes().face_m2_of_cell)
    }

    /// Light reaching the tissue of every cell of colony `colony` (its index in
    /// `corals.colonies`), from its layer's light and the row profile (`LightField::at_face`);
    /// zeros for cells that touch no water.
    pub fn face_light(&self, colony: usize) -> Vec<[f32; N_BANDS]> {
        let c = &self.corals.colonies[colony];
        let fine = self.fine(c.layer);
        let field = match c.layer {
            Layer::Rock => &self.light,
            Layer::Front => &self.light_front,
        };
        c.cells
            .iter()
            .map(|cell| {
                let (x, y) = (cell.x as usize, cell.y as usize);
                let light = field.at_face(&fine, &self.light_profile, x, y, &self.params);
                match c.layer {
                    Layer::Rock => light,
                    Layer::Front => self.held_on_face(x, y, light),
                }
            })
            .collect()
    }

    /// Light `light` at the fine cell (x, y) of the front layer, as a coral there gets it:
    /// where rock of the slice stands behind the cell, no more than the rock's front face
    /// receives (`faces::FaceShares::on_face`), for the coral lies against that face and the
    /// rock shades it as it shades the face.
    pub fn held_on_face(&self, x: usize, y: usize, light: [f32; N_BANDS]) -> [f32; N_BANDS] {
        let row = self.light_profile.get(y).copied().unwrap_or([0.0; N_BANDS]);
        match self.faces.on_face(x, y, &row) {
            Some(face) => std::array::from_fn(|b| light[b].min(face[b])),
            None => light,
        }
    }

    /// The light of both layers from `self.light_profile` and the shapes, coral cells
    /// included: they stop the beam like rock.
    fn light_from_profile(&mut self) {
        let scatter = self.params.light.scatter;
        for layer in [Layer::Rock, Layer::Front] {
            let fine = self.fine(layer);
            if !self.direct[layer as usize].fits(&fine) {
                let traced = DirectShares::trace(&fine);
                self.direct[layer as usize] = traced;
            }
        }
        self.light = light_from_shares(&self.direct[0], &self.light_profile, scatter);
        self.light_front = light_from_shares(&self.direct[1], &self.light_profile, scatter);
        self.light_epoch += 1;
    }

    /// After a command that changed the lamp (its programme, a cap, the moonlight or the
    /// clock's offset), the light follows it at once, not at the next light step, so that the
    /// keeper sees the lamp they set without waiting up to a minute.
    fn relight_now(&mut self) {
        let top = self.lamp_at(self.step);
        let conc = self.conc_pool();
        self.light_profile = row_profile_under(HEIGHT_FINE, &top, &conc, &self.params, self.cfg.top_m());
        self.light_from_profile();
        if let Some(mut cache) = self.cache.take() {
            self.derive_light(&mut cache);
            cache.dark = top.iter().all(|v| *v == 0.0);
            self.cache = Some(cache);
        }
    }

    /// Computes the light of both layers and the row profile for the lamp output `top` and
    /// the open water as it is now, as a light step does.
    pub fn relight(&mut self, top: &[f64; N_BANDS]) {
        let conc = self.conc_pool();
        self.light_profile = row_profile_under(HEIGHT_FINE, top, &conc, &self.params, self.cfg.top_m());
        self.light_from_profile();
        self.cache = None;
    }

    /// Light reaching the films of slots `0..n`, from `self.light`, `self.light_front` and
    /// `self.light_profile`, each taken to the environment's cells.
    fn slot_light(&self, n: usize) -> Vec<[f32; N_BANDS]> {
        let slice = self.light_cells();
        let share = crate::faces::vertical_share(self.params.light.scatter) as f32;
        let front = if n > self.grid.n_slots() {
            self.light_front.coarsen(&self.fine(Layer::Front))
        } else {
            LightField { cell: Vec::new() }
        };
        let rows = self.profile_rows();
        (0..n)
            .map(|slot| match self.slot_place(slot) {
                SlotPlace::Rock(s) => slice.at_surface(&self.grid, &rows, Some(&self.faces), s, &self.params),
                SlotPlace::Front(s) => front.at_surface(&self.front, &rows, None, s, &self.params),
                SlotPlace::Glass(t) => self.glass_light(&front, t, share),
            })
            .collect()
    }

    /// Light reaching the film of glass tile `t`: the front layer's light on the environment's
    /// cells (`front`), mean over the tile's open water cells, times the share an open vertical
    /// face receives (`share`); none on a tile with no open cell.
    fn glass_light(&self, front: &LightField, t: usize, share: f32) -> [f32; N_BANDS] {
        let mut sum = [0.0f32; N_BANDS];
        let mut open = 0usize;
        for (x, y) in crate::glass::tile_cells(t, self.front.w, self.front.h) {
            if self.front.kind(x, y) == CellKind::Water {
                open += 1;
                for b in 0..N_BANDS {
                    sum[b] += front.cell[y * self.front.w + x][b];
                }
            }
        }
        if open == 0 { [0.0; N_BANDS] } else { sum.map(|v| share * v / open as f32) }
    }

    /// Light reaching the films of every slot of the slice (rock backs and sand, insides with
    /// none, then the rock's faces), as the step uses it.
    pub fn surface_light(&self) -> Vec<[f32; N_BANDS]> {
        self.slot_light(self.grid.n_slots())
    }

    /// Light reaching the films of every slot of the front layer, in the front layer's slot
    /// order, as the step uses it.
    pub fn front_surface_light(&self) -> Vec<[f32; N_BANDS]> {
        self.slot_light(self.n_slots()).split_off(self.grid.n_slots())
    }

    /// Mean light of the open water, per band, weighted by volume: the slice's fine water
    /// cells from `self.light`, the front layer's from `self.light_front`, and the back layer,
    /// which nothing shades, from `self.light_profile` in every cell of each fine row.
    pub fn pool_light(&self) -> [f32; N_BANDS] {
        let (slice, slice_cells) = self.light.sum_free(&self.fine(Layer::Rock));
        let (front, front_cells) = self.light_front.sum_free(&self.fine(Layer::Front));
        let mut open = [0.0f64; N_BANDS];
        for row in &self.light_profile {
            for b in 0..N_BANDS {
                open[b] += row[b] as f64;
            }
        }
        // in fine cells: the back layer has `w · FINE` of them in every fine row
        let back = BACK_SHARE * (self.grid.w * FINE) as f64;
        let cells =
            ROCK_SHARE * slice_cells as f64 + FRONT_SHARE * front_cells as f64 + back * self.light_profile.len() as f64;
        std::array::from_fn(|b| ((ROCK_SHARE * slice[b] + FRONT_SHARE * front[b] + back * open[b]) / cells) as f32)
    }

    /// What a strain's network senses in the open water, given the pool's concentrations,
    /// mean light, volume and total biomass.
    fn pool_inputs_from(
        &self,
        strain: &Strain,
        pool_conc: &[f64; N_FIELDS],
        pool_light: &[f32; N_BANDS],
        pool_m3: f64,
        pool_total: f64,
    ) -> [f32; N_IN] {
        inputs(pool_conc, LightField::par(pool_light), self.temp_c, strain.pool_c / pool_m3, pool_total / pool_m3)
    }

    /// What a strain's network senses in the open water now. Reads only.
    pub fn pool_inputs(&self, strain: &Strain) -> [f32; N_IN] {
        let pool_total: f64 = self.reg.strains.iter().map(|s| s.pool_c).sum();
        self.pool_inputs_from(strain, &self.conc_pool(), &self.pool_light(), self.volumes().pool_m3, pool_total)
    }

    fn reset_accumulators(&mut self) {
        let n = self.reg.strains.len();
        self.growth_c = vec![0.0; n];
        self.best_amount = vec![0.0; n];
        self.best_slot = vec![None; n];
    }

    /// The first slot of block `b` and the number of slots in it.
    fn block_span(&self, b: usize) -> (usize, usize) {
        let s0 = b * BLOCK;
        (s0, (self.n_slots() - s0).min(BLOCK))
    }

    /// Positions in the list of the strains present in block `b`.
    fn block_locals(&self, b: usize) -> Vec<usize> {
        let strains = &self.reg.strains;
        (0..strains.len()).filter(|&i| strains[i].active.get(b).copied().unwrap_or(false)).collect()
    }

    /// What the networks sense in the `n` slots from `s0`, for the strains `locals`: the
    /// concentrations, the total biomass, and the inputs shared by every strain of a slot.
    /// `water`, `crowd` and `par` hold the pore water, the water biomass is counted against
    /// (`Volumes::crowd_m3`) and the light of those slots. Concentrations are per the slot's
    /// own water; the density of biomass is per `crowd`.
    fn block_sense(
        &self,
        s0: usize,
        n: usize,
        water: &[f64],
        crowd: &[f64],
        par: &[f64],
        locals: &[usize],
    ) -> BlockSense {
        let strains = &self.reg.strains;
        let conc: Vec<[f64; N_FIELDS]> =
            (0..n).map(|c| std::array::from_fn(|f| self.pore.f[f][s0 + c] / water[c])).collect();
        let mut total = vec![0.0f64; n];
        for &i in locals {
            for c in 0..n {
                total[c] += strains[i].pore_c[s0 + c];
            }
        }
        // All inputs but a strain's own density are the same for every strain in a slot, so
        // they are worked out once.
        let mut x = Box::new([[0.0f32; BLOCK]; N_IN]);
        for c in 0..n {
            let v = shared_inputs(&conc[c], par[c], self.temp_c, total[c] / crowd[c]);
            for k in 0..N_IN {
                x[k][c] = v[k];
            }
        }
        BlockSense { conc, total, x }
    }

    /// A strain's network over the `n` slots from `s0`, given what the block senses. `crowd`
    /// holds the water its biomass is counted against in those slots.
    fn block_outputs(
        strain: &Strain,
        s0: usize,
        n: usize,
        crowd: &[f64],
        x: &mut [[f32; BLOCK]; N_IN],
    ) -> Box<[[f32; BLOCK]; N_OUT]> {
        for c in 0..n {
            x[IN_OWN][c] = own_density_input(strain.pore_c[s0 + c] / crowd[c]);
        }
        let mut o = Box::new([[0.0f32; BLOCK]; N_OUT]);
        strain.net.eval_block(x, n, &mut o);
        o
    }

    /// What a strain's network says in the open water and in every slot where it lives (has
    /// biomass, in a block where it is marked present), from the inputs the step builds for it
    /// in the current state. Reads only.
    pub fn strain_outputs(&self, strain: &Strain) -> StrainOutputs {
        let pool = strain.net.eval(&self.pool_inputs(strain));
        let vol = self.volumes();
        let slot_par: Vec<f64> = self.slot_light(self.n_slots()).iter().map(LightField::par).collect();
        let mut slots = Vec::new();
        for b in 0..self.n_slots().div_ceil(BLOCK) {
            if !strain.active.get(b).copied().unwrap_or(false) {
                continue;
            }
            let (s0, n) = self.block_span(b);
            let (water, crowd) = (&vol.pore_water_m3[s0..s0 + n], &vol.crowd_m3[s0..s0 + n]);
            let mut sense = self.block_sense(s0, n, water, crowd, &slot_par[s0..s0 + n], &self.block_locals(b));
            let o = Self::block_outputs(strain, s0, n, crowd, &mut sense.x);
            for c in 0..n {
                if strain.pore_c[s0 + c] > 0.0 {
                    slots.push((s0 + c, std::array::from_fn(|k| o[k][c])));
                }
            }
        }
        StrainOutputs { pool, slots }
    }

    /// The surroundings of the films in `slot`, which holds `total_c` of biomass and has the
    /// concentrations `conc` in its own water. Every density of biomass (room, prey, grazers'
    /// crowding, shelter) is per the water the slot's biomass is counted against
    /// (`Volumes::crowd_m3`).
    fn film_env(&self, cache: &Cache, slot: usize, conc: [f64; N_FIELDS], total_c: f64) -> CellEnv {
        let crowd_m3 = cache.vol.crowd_m3[slot];
        let light = cache.slot_light[slot];
        CellEnv {
            conc,
            water_m3: crowd_m3,
            light,
            temp_c: self.temp_c,
            total_c_m3: total_c / crowd_m3,
            prey_c: 0.0,
            sheltered_c: self.params.microbe.graze_refuge * crowd_m3,
            grip: 1.0,
        }
    }

    /// Metabolism of one block of slots, from the state at the start of the step. Rock insides
    /// take part only with `insides_now`, and then for a step of `INSIDE_EVERY` steps' length;
    /// otherwise nothing of an inside changes, and a block of insides alone is not looked at.
    fn block(&self, b: usize, cache: &Cache, absorption: &[[f32; N_BANDS]], insides_now: bool) -> BlockOut {
        let strains = &self.reg.strains;
        let (s0, n) = self.block_span(b);
        // A block of insides alone has nothing to do between their minutes.
        if !insides_now && (s0..s0 + n).all(|slot| self.is_inside(slot)) {
            return BlockOut { d_field: Vec::new(), d_h2o: 0.0, per_strain: Vec::new() };
        }
        let locals = self.block_locals(b);
        let mut out = BlockOut {
            d_field: vec![[0.0; N_FIELDS]; n],
            d_h2o: 0.0,
            per_strain: locals
                .iter()
                .map(|&idx| StrainOut {
                    idx,
                    d_bio: vec![0.0; n],
                    d_si: vec![0.0; n],
                    attach: vec![0.0; n],
                    new_c: 0.0,
                    best: (0.0, s0),
                })
                .collect(),
        };
        if locals.is_empty() {
            return out;
        }
        let water = &cache.vol.pore_water_m3[s0..s0 + n];
        let crowd = &cache.vol.crowd_m3[s0..s0 + n];
        // Networks, a whole block at a time.
        let BlockSense { conc, total, mut x } =
            self.block_sense(s0, n, water, crowd, &cache.slot_par[s0..s0 + n], &locals);
        let mut exprs: Vec<Box<[[f32; BLOCK]; N_OUT]>> = Vec::with_capacity(locals.len());
        for (l, &i) in locals.iter().enumerate() {
            let o = Self::block_outputs(&strains[i], s0, n, crowd, &mut x);
            out.per_strain[l].attach.copy_from_slice(&o[OUT_ATTACH][..n]);
            exprs.push(o);
        }
        // Each slot is one place.
        let mut present: Vec<Present> = Vec::new();
        let mut rates_buf = Vec::new();
        let mut results = Vec::new();
        for c in 0..n {
            let inside = self.is_inside(s0 + c);
            if inside && !insides_now {
                continue;
            }
            let stride = if inside { INSIDE_EVERY as f64 } else { 1.0 };
            present.clear();
            for (l, &i) in locals.iter().enumerate() {
                let bio = strains[i].pore_c[s0 + c];
                if bio > 0.0 {
                    present.push(Present {
                        local: l,
                        idx: i,
                        bio,
                        si: strains[i].pore_si_at(s0 + c),
                        expr: std::array::from_fn(|k| exprs[l][k][c]),
                    });
                }
            }
            if present.is_empty() {
                continue;
            }
            let available: [f64; N_FIELDS] = std::array::from_fn(|f| self.pore.f[f][s0 + c]);
            let env = self.film_env(cache, s0 + c, conc[c], total[c]);
            let (d_field, h2o) = place(
                strains,
                absorption,
                &self.params,
                env,
                &available,
                &present,
                stride * DT_S,
                &mut rates_buf,
                &mut results,
            );
            out.d_field[c] = d_field;
            out.d_h2o += h2o;
            for (pr, res) in present.iter().zip(&results) {
                let so = &mut out.per_strain[pr.local];
                so.d_bio[c] = res.d_bio;
                so.d_si[c] = res.d_si;
                so.new_c += res.new_c;
                // The best place is the one of the largest growth per ten seconds, so that an
                // inside's minute does not count six times against a surface's ten seconds.
                let per_step = res.new_c / stride;
                if per_step > so.best.0 {
                    so.best = (per_step, s0 + c);
                }
            }
        }
        out
    }

    /// Advances the world by one step of ten seconds.
    pub fn step(&mut self) {
        if self.apply_flow() {
            self.cache = None; // the lists follow the new current
        }
        let mut cache = match self.cache.take() {
            Some(c) => c,
            None => Box::new(self.build_cache()),
        };
        let n_strains = self.reg.strains.len();
        if self.growth_c.len() != n_strains {
            self.reset_accumulators();
        }
        if cache.attach_slot.len() != n_strains {
            cache.attach_slot = vec![vec![f32::NAN; self.n_slots()]; n_strains];
        }

        // 1. Equipment.
        cache.vol.pool_m3 = cache.full_pool_m3 * self.volume_factor;
        run_devices(
            self.step,
            &self.clock,
            &self.equip,
            &mut self.pool,
            &mut self.food,
            self.cfg.seed,
            &mut self.reg,
            &mut self.temp_c,
            &mut self.volume_factor,
            &cache.vol,
            &mut self.ledger,
            &self.params,
        );
        self.food_turn();
        if !self.animals.water.cohorts.is_empty() {
            let share = self.drifting_share_taken();
            if share > 0.0 {
                self.remove_drifting_share(share);
            }
        }
        cache.vol.pool_m3 = cache.full_pool_m3 * self.volume_factor;
        let pool_m3 = cache.vol.pool_m3;

        // 2. Light.
        self.light_turn(&mut cache, pool_m3, true);

        // 3. Metabolism in rock and sand, block by block in parallel; inside the rock only on
        // every `INSIDE_EVERY`th step.
        let insides_now = self.step % INSIDE_EVERY == INSIDE_EVERY - 1;
        let absorption: Vec<[f32; N_BANDS]> =
            self.reg.strains.iter().map(|s| pigment_absorption(s.pigment, &self.params)).collect();
        let n_blocks = self.n_slots().div_ceil(BLOCK);
        let blocks: Vec<BlockOut> = {
            let this = &*self;
            let cache_ref = &*cache;
            let absorption = &absorption;
            (0..n_blocks).into_par_iter().map(|b| this.block(b, cache_ref, absorption, insides_now)).collect()
        };

        // 4. Metabolism in the open water, as one place.
        let pool_conc = self.pool.map(|a| a / pool_m3);
        let pool_total: f64 = self.reg.strains.iter().map(|s| s.pool_c).sum();
        let mut attach_pool = vec![0.0f32; n_strains];
        let mut present: Vec<Present> = Vec::new();
        for (i, s) in self.reg.strains.iter().enumerate() {
            let x = self.pool_inputs_from(s, &pool_conc, &cache.pool_light, pool_m3, pool_total);
            let expr = s.net.eval(&x);
            attach_pool[i] = expr[OUT_ATTACH];
            if s.pool_c > 0.0 {
                present.push(Present { local: i, idx: i, bio: s.pool_c, si: s.pool_si, expr });
            }
        }
        let mut pool_results = Vec::new();
        let (pool_d_field, pool_h2o) = if present.is_empty() {
            ([0.0; N_FIELDS], 0.0)
        } else {
            let env = CellEnv {
                conc: pool_conc,
                water_m3: pool_m3,
                light: cache.pool_light,
                temp_c: self.temp_c,
                total_c_m3: pool_total / pool_m3,
                prey_c: 0.0,
                sheltered_c: 0.0,
                grip: 0.0,
            };
            place(
                &self.reg.strains,
                &absorption,
                &self.params,
                env,
                &self.pool,
                &present,
                DT_S,
                &mut Vec::new(),
                &mut pool_results,
            )
        };

        // 5. Apply everything, blocks in order.
        for (b, out) in blocks.into_iter().enumerate() {
            let s0 = b * BLOCK;
            for (c, d) in out.d_field.iter().enumerate() {
                for f in 0..N_FIELDS {
                    self.pore.f[f][s0 + c] += d[f];
                }
            }
            self.ledger.water_o += out.d_h2o;
            for so in out.per_strain {
                let strain = &mut self.reg.strains[so.idx];
                let n = so.d_bio.len();
                for (c_idx, (&d_c, &d_si)) in so.d_bio.iter().zip(&so.d_si).enumerate() {
                    strain.pore_c[s0 + c_idx] += d_c;
                    if d_si != 0.0 {
                        strain.add_pore_si(s0 + c_idx, d_si);
                    }
                }
                cache.attach_slot[so.idx][s0..s0 + n].copy_from_slice(&so.attach);
                self.growth_c[so.idx] += so.new_c;
                if so.best.0 > self.best_amount[so.idx] {
                    self.best_amount[so.idx] = so.best.0;
                    self.best_slot[so.idx] = Some(so.best.1);
                }
            }
        }
        for f in 0..N_FIELDS {
            self.pool[f] += pool_d_field[f];
        }
        self.ledger.water_o += pool_h2o;
        for (pr, res) in present.iter().zip(&pool_results) {
            let s = &mut self.reg.strains[pr.idx];
            s.pool_c += res.d_bio;
            s.pool_si = (s.pool_si + res.d_si).max(0.0);
            self.growth_c[pr.idx] += res.new_c;
            if res.new_c > self.best_amount[pr.idx] {
                self.best_amount[pr.idx] = res.new_c;
                self.best_slot[pr.idx] = None;
            }
        }

        // 5a to 5c. The corals.
        let shapes_changed = self.corals_turn(&cache, pool_m3, None);
        // 5e. The animals.
        let shapes_changed = self.animals_turn(&cache) | shapes_changed;

        // 6. Settling, release and the slow creep of films.
        attach_detach_with(&mut self.reg, &attach_pool, &cache.attach_slot, &cache.surface, &cache.vol, &self.params);
        let creep_now = self.step % CREEP_EVERY == CREEP_EVERY - 1;
        if creep_now {
            spread(
                &mut self.reg,
                &cache.pairs,
                &cache.creep_inside,
                &cache.vol.crowd_m3,
                &self.params,
                CREEP_EVERY as f64 * DT_S,
            );
        }

        // 7. Water moves matter.
        diffuse_with(&cache.diffusion, &cache.vol.pore_water_m3, &mut self.pore);
        exchange_with_plume(&cache.contacts, &cache.contact_excess, &cache.vol, &mut self.pore, &mut self.pool);
        settle_with(&cache.landing, cache.vol.pool_m3, &mut self.pore, &mut self.pool);
        lift_with(&cache.lifting, &mut self.pore, &mut self.pool);
        trap_with(&self.grid, self.params.organic.k_trap * DT_S / 86400.0, &mut self.pore);
        mix_particles_with(&cache.mix, &cache.vol.pore_water_m3, &mut self.pore);
        hydrolyse(self.temp_c, &self.params, &mut self.pore, &mut self.pool);

        // 8. Gas exchange with the room.
        let surface_m2 = self.cfg.length_cells as f64 * CELL_M * self.cfg.depth_m;
        gas_exchange(&mut self.pool, self.temp_c, surface_m2, &cache.vol, &self.params, &mut self.ledger);

        // 9. New strains, vanished strains, and the map of who lives where.
        if self.step % MUTATE_EVERY == MUTATE_EVERY - 1 {
            let born = mutate(&mut self.reg, self.cfg.seed, self.step, &self.growth_c, &self.best_slot, &self.params);
            self.events.extend(born);
            let gone = enforce_limits(&mut self.reg, self.step, &mut self.pore, &mut self.pool, &self.params);
            self.events.extend(gone);
            self.reset_accumulators();
        }
        if creep_now {
            refresh_active(&mut self.reg);
            cache.attach_slot.clear(); // rebuilt at the start of the next step
        }

        // 10. At the day's end the corals' totals of the day are set aside, the plumes follow
        // the day just ended, and dead skeleton becomes rock.
        let plume_changed = self.end_corals_day();
        let rock_changed = self.step % STEPS_PER_DAY == FLOW_AT && self.skeleton_to_rock();
        // 11. The water's state for the day's solve of its flow, after the rock's turn.
        if self.step % STEPS_PER_DAY == FLOW_AT {
            self.snapshot_flow();
        }
        let mut cache = Some(cache);
        if plume_changed || rock_changed {
            cache = None;
        }
        if shapes_changed {
            cache = None; // the lists follow the shapes on the next step
        }

        self.step += 1;
        self.cache = cache;
        #[cfg(debug_assertions)]
        if let Err(problem) = self.check_finite() {
            panic!("step {}: {problem}", self.step);
        }
    }
}

/// The direction from fine cell `from` to fine cell `to`, radians (0 up, positive to the
/// right, as `Stalk::angle`).
fn direction(from: (usize, usize), to: (usize, usize)) -> f32 {
    let (dx, dy) = (to.0 as f32 - from.0 as f32, to.1 as f32 - from.1 as f32);
    dx.atan2(-dy)
}

/// The draws of the polyps' hour (`World::polyps_hour`): whether a polyp starts a move and
/// where to, whether it tears a piece off its foot, the piece's inherited dials, and whether a
/// removed polyp leaves a piece that regrows (`World::remove_polyp`).
const SALT_POLYP_MOVE: u64 = 0xA43A_0001;
const SALT_POLYP_TEAR: u64 = 0xA43A_0002;
const SALT_POLYP_DIALS: u64 = 0xA43A_0003;
const SALT_POLYP_REGROW: u64 = 0xA43A_0004;
const SALT_POLYP_REGROW_DIALS: u64 = 0xA43A_0005;
/// The draws of where live rock puts its polyps (`World::seed_rock_polyps`).
const SALT_ROCK_POLYP: u64 = 0xA43A_0006;
const SALT_ROCK_CRABS: u64 = 0xA43A_0007;

/// The slots a new tank's copepods are seeded into: the rock layer's rock outline slots, or
/// where it has none its sand outline slots, or none.
/// The share of the bristle worms a new tank's rock brings that a tank carried over from a
/// format without worms gets (`save::v23`): a few, which then multiply (owner, 2026-12-11;
/// the hundredth is the author's call).
pub const MIGRATED_WORM_SHARE: f64 = 0.01;

/// The share of the amphipods a new tank's rock brings that a tank carried over from a format
/// without amphipods gets (`save::v24`): a few, which then multiply, as the worms (owner,
/// 2026-12-11, reversing the plan's "none on migration"; the hundredth as the worms').
pub const MIGRATED_AMPHIPOD_SHARE: f64 = 0.01;

/// The density in the parameters of the swarm species `name`, real animals per litre of rock:
/// `copepods_per_l_rock` for Tisbe, `worms_per_l_rock` for the bristle worm,
/// `amphipods_per_l_rock` for the amphipod; none for others.
fn swarm_density(name: &str, a: &crate::params::AnimalParams) -> Option<f64> {
    match name {
        "tisbe" => Some(a.copepods_per_l_rock),
        "capitella" => Some(a.worms_per_l_rock),
        "elasmopus" => Some(a.amphipods_per_l_rock),
        _ => None,
    }
}

pub(crate) fn seed_slots(rock: Vec<u32>, sand: Vec<u32>) -> Vec<u32> {
    if rock.is_empty() { sand } else { rock }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DRAW_DEPTH, FINE_M};
    use crate::equipment::Command;
    use crate::fields::Field;

    /// The bytes of a small world after 400 steps, pinned before the fixes of the core review
    /// (which must not change what a world does) and checked after them. Re-pinned in Task 1 of
    /// plan 5 because every rock cell gained an inside slot (longer per-slot vectors, five new
    /// parameters) and a rock surface now holds a fifth of the cell's pore water.
    /// Re-pinned in Task 2 of plan 5 because rock insides now exchange with their surfaces,
    /// every rock surface meets the pool through its front and back faces, particles move into
    /// the rock and mix in the sand, and deep sand is no longer flushed.
    /// Left as it was by the light on rock surfaces of Task 3 of plan 5: these 400 steps run from
    /// midnight with the lamp off, so no light reaches any surface. Re-pinned later in Task 3
    /// because the world file now holds the light's row profile (180 rows of 16 bands, 11,522
    /// bytes more); what the world does is unchanged.
    /// Re-pinned in Task 4 of plan 5 because films now count their crowding against the whole
    /// cell's pore water, every rock surface is settled from the water through its front and
    /// back, films creep between a rock's surface and its inside, and live rock is placed on
    /// both with its dead material inside. Re-pinned again in Task 4 (review ruling) because
    /// the creep between a surface and its inside is now driven by carbon per `crowd_m3`.
    /// Re-pinned in Task 8 of plan 5 because the films inside the rock now run their metabolism
    /// once a minute in one step of a minute (`INSIDE_EVERY`), not every ten seconds; the file
    /// has the same length, as the saved world's shape is unchanged.
    /// Re-pinned in stage 2 Task 2: the environment is on 6 mm cells.
    /// Re-pinned in stage 2 Task 5: three real layers (rock and sand half as deep, more open water).
    /// Re-pinned in stage 2 Task 6: the front layer's sand bed (more slots, a second light field).
    /// Re-pinned in stage 2 Task 7: fine light; shadowed water is lit from the front; the light fields are no longer saved.
    /// Re-pinned in stage 2 Task 8: the evening's moonlight follows the moon (and the world holds the moonlight's settings).
    /// Re-pinned in stage 2 Plan B2 Task 1: the parameters hold the lamp's height (8 bytes more) and the default lamp gives 500 at the surface.
    /// Re-pinned in stage 2 Plan B2 Task 2: the lamp's light, the night's moonlight included, thins with the distance from the lamp.
    /// Re-pinned in stage 2 Plan B2 Task 4: the front layer (its sand bed here) moves with the fastest open water of its row.
    /// Re-pinned in stage 2 Plan B2 (feeding scaled to the corals): the parameters hold the corals' feeding share (8 bytes more); what the world does is unchanged.
    /// Re-pinned in the completion of stage 2, Task 1: the default feeding share is 0.3 (the parameter's bytes only; this world has no corals to feed).
    /// Re-pinned in the completion of stage 2, Task 3: the world holds its current in three dimensions (saved), and every surface meets the current of its own place, a rock's front and back faces that of the water in front of and behind it.
    /// Re-pinned on 2026-12-07: the default feeding share is 0.02 again (the parameter's bytes only; this world has no corals to feed, and the file's length is unchanged).
    /// Re-pinned on 2026-12-07: the rock is laid out as pieces of rock stacked on the sand (`layout`), so the small world has other rock (fewer cells, a shorter file).
    /// Re-pinned on 2026-12-07: a rock surface's films are lit from the front by the share its face receives, from the face's tilt and what shades it (`faces`), not by the even scattered share; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: a piece of rock standing on the sand alone is bedded deeper into it, and the sand banks up against the rock (`layout`), so the small world has other rock and sand (a shorter file).
    /// Re-pinned on 2026-12-07: shadows are traced along the slanting rays of Snell's window (`light::DirectShares`), with half shadows, not cast straight down; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: the lamp has a fifth, warm channel of amber and deep red (`light::warm_channel`), the default programme rises and sets with it and eases between its points, so the file holds a fifth channel and the day's light differs.
    /// Re-pinned on 2026-12-07: the lamp's light thins with depth as under a panel spanning the tank's top (`light::spread_share`), not as under a narrow strip; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: the layout's merge breaks exact ties by the cell's surroundings, not by column + row (`layout::merge_fine`), so the small world has other rock (a shorter file).
    /// Re-pinned on 2026-12-08: every rock cell has a drawn face (format 9), which takes its share of the skin's water from the back and has its own pairs, contacts, light and live rock; the back gets `light.back_share` of the front light (a longer file).
    /// Re-pinned on 2026-12-08: the default lamp gives 1000 at the surface, not 500 (the owner: one ReefLED 90 suits a 60 cm tank); the file is unchanged in length.
    /// Re-pinned on 2026-12-08: carbon fixed by light is built in at the cost of growth respiration (`microbe.cost_photo`), free algae absorb 12 m² per mol C at their peak (the corals' symbionts keep 5, `light.symbiont_peak`), and live rock brings more diatoms (format 10, two parameters: a longer file); only an alga's saturated rate follows the temperature, not its initial slope; the nitrifiers re-fitted.
    /// Re-pinned on 2026-12-08: shipped rock carries fewer nitrite oxidisers (`live_rock.c[1]` 0.002, was 0.05), so that the die-off gives its first rise of nitrite; the file is unchanged in length.
    /// Re-pinned on 2026-12-08: algae and cyanobacteria pay their own upkeep, `microbe.maint_photo` (format 11, one parameter: a longer file), and the ammonia oxidisers' `vmax` is 36.
    /// Re-pinned on 2026-12-09 (the tank's flow): the pumps are jets with a place, a direction and a rate, and the parameters hold the `hydro` section (a longer file); the current is a fluid solve, solved again once a tank day.
    /// Re-pinned on 2026-12-09 (stage 3 rebased on the tank's flow, format 14): the grazers' stand-in death is lifted in the open water and on surfaces, faces included (`CellEnv::stand_in`); the file is unchanged in length.
    /// Re-pinned on 2026-12-09 (stage 3, patch 2a): the front glass's tiles are slots after both layers', bare, their water the open water's (a longer file); their films are lit, meet the water and are settled on, their grazers keeping the stand-in death.
    /// Re-pinned on 2026-12-09 (the flow's faults): a jet pushes with its outlet's momentum flux, rho Q² / (width × width), over a solve patch of any size, not at Q over the patch's area; the file is unchanged in length.
    /// Re-pinned on 2026-12-09 (format 15, owner): a second stream turbine high on the left wall (one pump more, a longer file), the parameters `hydro.upper_turnover_per_h` and `hydro.rock_top_share` (16 bytes more), and the rock narrowing upward in the water's solve.
    /// Re-pinned on 2026-12-10 (format 22, species audit fixes): diatom silica stored in microbial biomass (`Strain::{pool_si, pore_si}`), Trochus CaCO3 shells and empty shells, sexual Tisbe mating, animal stress floor and smooth healing, swimmer flow resampling, coral Alk demand and non-aggressive Xenia, and 1-cell Pocillopora recruits.
    /// Re-pinned on 2026-12-11 (format 23): the current carries its eddy viscosity (`Current::nu_t`, a longer file); written without it (as format 22) the bytes are the earlier pin's, so the step is unchanged.
    /// Re-pinned on 2026-12-11 (format 24, stage 3 patch 3a): the grazers' stand-in death is removed everywhere (`microbe.graze_crowding` gone, 8 bytes less), so grazer strains in rock insides, deep sand and on the glass no longer die of their own crowding. The worms' parameter and pools did not move the pin: the animals' parameters are cut out, and the small world seeds no worms.
    #[test]
    fn the_step_is_unchanged_by_the_review_fixes() {
        let mut w = crate::testutil::small_world(3);
        for _ in 0..400 {
            w.step();
        }
        let bytes = bytes_without_corals(&w);
        assert_eq!((bytes.len(), crc32fast::hash(&bytes)), (2_095_578, 4_292_287_568));
    }

    /// The same small world by day: the clock moved by 12 hours puts the lamp at noon, and one
    /// feeding at step 20 gives the strains something to eat. Pinned before the core hooks of
    /// plan 4 (which must not change what a world does) and checked after them. Re-pinned in
    /// Task 1 of plan 5 because every rock cell gained an inside slot (longer per-slot vectors,
    /// five new parameters) and a rock surface now holds a fifth of the cell's pore water.
    /// Re-pinned in Task 2 of plan 5 because rock insides now exchange with their surfaces,
    /// every rock surface meets the pool through its front and back faces, particles move into
    /// the rock and mix in the sand, and deep sand is no longer flushed.
    /// Re-pinned in Task 3 of plan 5 because a rock surface now also gets the scattered light of
    /// the open water in front of and behind the rock at its depth, and again in Task 3 because
    /// the world file now holds the light's row profile (11,522 bytes more).
    /// Re-pinned in Task 4 of plan 5 because films now count their crowding against the whole
    /// cell's pore water, every rock surface is settled from the water through its front and
    /// back, films creep between a rock's surface and its inside, and live rock is placed on
    /// both with its dead material inside. Re-pinned again in Task 4 (review ruling) because
    /// the creep between a surface and its inside is now driven by carbon per `crowd_m3`.
    /// Re-pinned in Task 8 of plan 5 because the films inside the rock now run their metabolism
    /// once a minute in one step of a minute (`INSIDE_EVERY`), not every ten seconds; the file
    /// has the same length, as the saved world's shape is unchanged.
    /// Re-pinned in stage 2 Task 2: the environment is on 6 mm cells.
    /// Re-pinned in stage 2 Task 5: three real layers (rock and sand half as deep, more open water).
    /// Re-pinned in stage 2 Task 6: the front layer's sand bed (more slots, a second light field).
    /// Re-pinned in stage 2 Task 7: fine light; shadowed water is lit from the front; the light fields are no longer saved.
    /// Re-pinned in stage 2 Task 8: the evening's moonlight follows the moon (and the world holds the moonlight's settings).
    /// Re-pinned in stage 2 Plan B2 Task 1: the parameters hold the lamp's height (8 bytes more) and the default lamp gives 500 at the surface.
    /// Re-pinned in stage 2 Plan B2 Task 2: the lamp's light, the night's moonlight included, thins with the distance from the lamp.
    /// Re-pinned in stage 2 Plan B2 Task 4: the front layer (its sand bed here) moves with the fastest open water of its row.
    /// Re-pinned in stage 2 Plan B2 (feeding scaled to the corals): the parameters hold the corals' feeding share (8 bytes more); what the world does is unchanged.
    /// Re-pinned in the completion of stage 2, Task 1: the default feeding share is 0.3 (the parameter's bytes only; this world has no corals to feed).
    /// Re-pinned in the completion of stage 2, Task 3: the world holds its current in three dimensions (saved), and every surface meets the current of its own place, a rock's front and back faces that of the water in front of and behind it.
    /// Re-pinned on 2026-12-07: the default feeding share is 0.02 again (the parameter's bytes only; this world has no corals to feed, and the file's length is unchanged).
    /// Re-pinned on 2026-12-07: the rock is laid out as pieces of rock stacked on the sand (`layout`), so the small world has other rock (fewer cells, a shorter file).
    /// Re-pinned on 2026-12-07: a rock surface's films are lit from the front by the share its face receives, from the face's tilt and what shades it (`faces`), not by the even scattered share; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: a piece of rock standing on the sand alone is bedded deeper into it, and the sand banks up against the rock (`layout`), so the small world has other rock and sand (a shorter file).
    /// Re-pinned on 2026-12-07: shadows are traced along the slanting rays of Snell's window (`light::DirectShares`), with half shadows, not cast straight down; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: the lamp has a fifth, warm channel of amber and deep red (`light::warm_channel`), the default programme rises and sets with it and eases between its points, so the file holds a fifth channel and the day's light differs.
    /// Re-pinned on 2026-12-07: the lamp's light thins with depth as under a panel spanning the tank's top (`light::spread_share`), not as under a narrow strip; the file is unchanged in length.
    /// Re-pinned on 2026-12-07: the layout's merge breaks exact ties by the cell's surroundings, not by column + row (`layout::merge_fine`), so the small world has other rock (a shorter file).
    /// Re-pinned on 2026-12-08: every rock cell has a drawn face (format 9), which takes its share of the skin's water from the back and has its own pairs, contacts, light and live rock; the back gets `light.back_share` of the front light (a longer file).
    /// Re-pinned on 2026-12-08: the default lamp gives 1000 at the surface, not 500 (the owner: one ReefLED 90 suits a 60 cm tank); the file is unchanged in length.
    /// Re-pinned on 2026-12-08: carbon fixed by light is built in at the cost of growth respiration (`microbe.cost_photo`), free algae absorb 12 m² per mol C at their peak (the corals' symbionts keep 5, `light.symbiont_peak`), and live rock brings more diatoms (format 10, two parameters: a longer file); only an alga's saturated rate follows the temperature, not its initial slope; the nitrifiers re-fitted.
    /// Re-pinned on 2026-12-08: shipped rock carries fewer nitrite oxidisers (`live_rock.c[1]` 0.002, was 0.05), so that the die-off gives its first rise of nitrite; the file is unchanged in length.
    /// Re-pinned on 2026-12-08: algae and cyanobacteria pay their own upkeep, `microbe.maint_photo` (format 11, one parameter: a longer file), and the ammonia oxidisers' `vmax` is 36.
    /// Re-pinned on 2026-12-09 (the tank's flow): the pumps are jets with a place, a direction and a rate, and the parameters hold the `hydro` section (a longer file); the current is a fluid solve, solved again once a tank day.
    /// Re-pinned on 2026-12-09 (stage 3 rebased on the tank's flow, format 14): the grazers' stand-in death is lifted in the open water and on surfaces, faces included (`CellEnv::stand_in`); the file is unchanged in length.
    /// Re-pinned on 2026-12-09 (stage 3, patch 2a): the front glass's tiles are slots after both layers', bare, their water the open water's (a longer file); their films are lit, meet the water and are settled on, their grazers keeping the stand-in death.
    /// Re-pinned on 2026-12-09 (the flow's faults): a jet pushes with its outlet's momentum flux, rho Q² / (width × width), over a solve patch of any size, not at Q over the patch's area; the file is unchanged in length.
    /// Re-pinned on 2026-12-09 (format 15, owner): a second stream turbine high on the left wall (one pump more, a longer file), the parameters `hydro.upper_turnover_per_h` and `hydro.rock_top_share` (16 bytes more), and the rock narrowing upward in the water's solve.
    /// Re-pinned on 2026-12-10 (format 22, species audit fixes): diatom silica stored in microbial biomass (`Strain::{pool_si, pore_si}`), Trochus CaCO3 shells and empty shells, sexual Tisbe mating, animal stress floor and smooth healing, swimmer flow resampling, coral Alk demand and non-aggressive Xenia, and 1-cell Pocillopora recruits.
    /// Re-pinned on 2026-12-11 (format 23): the current carries its eddy viscosity (`Current::nu_t`, a longer file); written without it (as format 22) the bytes are the earlier pin's, so the step is unchanged.
    /// Re-pinned on 2026-12-11 (format 24, stage 3 patch 3a): the grazers' stand-in death is removed everywhere (`microbe.graze_crowding` gone, 8 bytes less), so grazer strains in rock insides, deep sand and on the glass no longer die of their own crowding. The worms' parameter and pools did not move the pin: the animals' parameters are cut out, and the small world seeds no worms.
    /// Re-pinned on 2026-12-28 (format 29): the meal at step 20 sinks from the feeding ring and crumbles over minutes (`food`), where it was mixed into the open water at once; the night's pin above, without a meal, is unchanged.
    #[test]
    fn the_daytime_step_is_unchanged() {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(12 * 3600);
        for _ in 0..100 {
            if w.step == 20 {
                w.apply(Command::Feed { grams: 0.5 }).unwrap();
            }
            w.step();
        }
        assert!(w.light.cell.iter().any(|bands| bands.iter().any(|v| *v > 0.0)), "the lamp is on");
        let bytes = bytes_without_corals(&w);
        assert_eq!((bytes.len(), crc32fast::hash(&bytes)), (2_095_602, 4_257_787_401));
    }

    #[test]
    fn the_face_film_is_the_pigment_s_carbon_over_the_faces_area() {
        let mut w = crate::testutil::small_world(3);
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let faces = w.grid.face_pairs();
        let brown = w.reg.strains.iter().position(|s| s.pigment == crate::strain::Pigment::Brown).unwrap();
        // 1 mmol C on every face: 12 mg over one face's area
        for &(_, f) in &faces {
            w.reg.strains[brown].pore_c[f as usize] = 1e-3;
        }
        let area = w.volumes().face_m2_of_cell;
        assert!((w.face_film_mg_m2(crate::strain::Pigment::Brown) - 12.0 / area).abs() < 1e-9 * (12.0 / area));
        assert_eq!(w.face_film_mg_m2(crate::strain::Pigment::Red), 0.0);
    }

    /// The small world by day, fed, after 30 steps: made once per test run, handed out as clones.
    fn lit_world() -> World {
        static LIT: std::sync::OnceLock<World> = std::sync::OnceLock::new();
        LIT.get_or_init(|| {
            let mut w = crate::testutil::small_world(3);
            w.shift_clock(12 * 3600);
            w.apply(Command::Feed { grams: 0.5 }).unwrap();
            for _ in 0..30 {
                w.step();
            }
            w
        })
        .clone()
    }

    /// The small world of `seed`, new, with its step counter set to `step` (a test-only jump: the
    /// counter is public, and a new world counted from a later step is still a whole world whose
    /// clock reads `step` steps after its start). It lets a few steps cross the periodic events:
    /// light every 6 steps, the insides' metabolism every 6 (at `step % 6 == 5`), creep every 60
    /// (at `step % 60 == 59`), mutation every 360 (at 359).
    /// After a `shift_clock` the light stays as computed at creation until the first light step
    /// after the jump.
    fn at_step(seed: u64, step: u64) -> World {
        let mut w = crate::testutil::small_world(seed);
        w.step = step;
        w
    }

    #[test]
    fn a_split_leaves_the_inventory_alone() {
        let mut w = lit_world();
        let before = w.inventory();
        let id = w.reg.strains[4].id;
        let mut shuffled = w.reg.strains[4].net.clone();
        shuffled.b2.reverse();
        let nets = [w.reg.strains[4].net.clone(), shuffled];
        let ids = w.reg.split_strain(id, &nets, w.step).unwrap();
        assert_eq!(ids.len(), 2);
        let drift = w.drift_since(before);
        // Each amount is divided exactly; the total is summed over strains in list order and the
        // twins come last, so the sum can differ in its last bits. Hence a bound, not equality.
        assert!(drift <= 1e-15, "drift {drift}");
        w.check_finite().unwrap();
        // 30 -> 60: crosses the creep step at 59, where the map of who lives where is refreshed
        for _ in 0..30 {
            w.step();
        }
        w.check_finite().unwrap();
        assert!(w.drift_since(before) < 1e-9);
        assert!(ids.iter().all(|id| w.reg.strains.iter().any(|s| s.id == *id)), "the twins live on");
    }

    #[test]
    fn outputs_of_a_flat_strain_are_the_same_everywhere() {
        let w = lit_world();
        let s = &w.reg.strains[4]; // diatoms: photosynthesis and a silica shell, no regulation
        let out = w.strain_outputs(s);
        assert!(out.slots.len() > 10, "the diatoms live in {} slots", out.slots.len());
        assert!(out.slots.iter().all(|(slot, _)| s.pore_c[*slot] > 0.0));
        for (_, o) in &out.slots {
            assert_eq!(*o, out.pool);
        }
        for a in [Ability::Photo, Ability::Shell] {
            assert!((out.pool[a as usize] - crate::strain::SEED_LEVEL).abs() < 1e-6);
        }
    }

    #[test]
    fn outputs_of_a_regulated_strain_follow_the_place() {
        let mut w = lit_world();
        let net = &mut w.reg.strains[0].net;
        net.w1[0][IN_OWN] = 3.0;
        net.w1[1][7] = 3.0; // light
        net.w1[2][0] = 3.0; // oxygen
        net.w2[Ability::AmmOx as usize] = [1.0, -2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0];
        let s = &w.reg.strains[0];
        let out = w.strain_outputs(s);
        let vol = w.volumes();
        let light = w.slot_light(w.n_slots()); // the surface light, and dark insides
        let mut expected = Vec::new();
        for slot in 0..w.n_slots() {
            let b = slot / BLOCK;
            if !s.active[b] || s.pore_c[slot] <= 0.0 {
                continue;
            }
            let water = vol.pore_water_m3[slot];
            let total: f64 = w.reg.strains.iter().filter(|t| t.active[b]).map(|t| t.pore_c[slot]).sum();
            let conc: [f64; N_FIELDS] = std::array::from_fn(|f| w.pore.f[f][slot] / water);
            let par = LightField::par(&light[slot]);
            let crowd = vol.crowd_m3[slot]; // densities of biomass per the whole cell's pore water
            let x = inputs(&conc, par, w.temp_c, s.pore_c[slot] / crowd, total / crowd);
            expected.push((slot, s.net.eval(&x)));
        }
        assert_eq!(out.slots.len(), expected.len());
        for ((slot, got), (want_slot, want)) in out.slots.iter().zip(&expected) {
            assert_eq!(slot, want_slot);
            for k in 0..N_OUT {
                assert!((got[k] - want[k]).abs() < 1e-6, "slot {slot} output {k}: {} vs {}", got[k], want[k]);
            }
        }
        let first = out.slots[0].1[Ability::AmmOx as usize];
        assert!(out.slots.iter().any(|(_, o)| (o[Ability::AmmOx as usize] - first).abs() > 1e-3), "it regulates");
        assert_eq!(out.pool, s.net.eval(&w.pool_inputs(s)));
    }

    #[test]
    fn reading_outputs_does_not_change_the_world() {
        let w = lit_world();
        let before = w.to_bytes();
        for s in &w.reg.strains {
            let _ = w.strain_outputs(s);
        }
        assert!(before == w.to_bytes());
        let mut stepped = w.clone();
        let mut untouched = lit_world();
        for _ in 0..10 {
            stepped.step();
            untouched.step();
        }
        assert!(stepped.to_bytes() == untouched.to_bytes());
    }

    /// Mutation, extinction and culling at world level, sped up by parameters set in this test
    /// alone: every growing strain throws off a mutant each hour, at most 12 strains may live,
    /// and a full water change after the first hour wipes out the strains that only drift.
    /// Long: strains are born, die out and are culled by themselves over two hours (720 steps,
    /// run three times). The books, the thread count and a reload across a mutation step are
    /// checked in the normal suite by the next test.
    #[test]
    #[ignore = "long: over two hours strains are born, the drifting mutants die out after a water change and the surplus is culled; books, threads and reload hold"]
    fn long_strains_are_born_die_out_and_are_culled_and_the_books_still_close() {
        const STEPS: u64 = 720;
        let start = || {
            let mut p = Params::default_params();
            p.microbe.mut_rate = 1e9;
            p.microbe.max_strains = 12;
            let mut w = World::create(small(3), p, 0).unwrap();
            w.apply(Command::Feed { grams: 0.5 }).unwrap();
            w
        };
        let advance = |w: &mut World, to: u64| {
            while w.step < to {
                w.step();
                if w.step == 360 {
                    w.apply(Command::WaterChange { fraction: 1.0 }).unwrap();
                }
            }
        };
        let with_threads = |threads: usize, work: &(dyn Fn() -> World + Sync)| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(work)
        };
        let straight = |threads: usize| {
            with_threads(threads, &|| {
                let mut w = start();
                advance(&mut w, STEPS);
                w
            })
        };

        let initial = start().inventory();
        let mut one = straight(1);
        let four = straight(4);
        let dir = crate::testutil::temp_dir("evolution");
        let path = dir.join("half.reef");
        let mut first = start();
        advance(&mut first, 433);
        crate::save::save(&first, &path).unwrap();
        let mut resumed = crate::save::load(&path).unwrap();
        advance(&mut resumed, STEPS);
        std::fs::remove_dir_all(dir).unwrap();

        let drift = one.drift_since(initial);
        assert!(drift < 1e-9, "drift {drift}");
        one.check_finite().unwrap();
        assert!(one.to_bytes() == four.to_bytes(), "1 and 4 threads differ");
        assert!(one.to_bytes() == resumed.to_bytes(), "a saved and reloaded world must continue identically");
        let events = one.drain_events();
        let count = |kind: fn(&Event) -> bool| events.iter().filter(|e| kind(e)).count();
        let born = count(|e| matches!(e, Event::Born { .. }));
        let extinct = count(|e| matches!(e, Event::Extinct { .. }));
        let culled = count(|e| matches!(e, Event::Culled { .. }));
        assert!(born > 0 && extinct > 0 && culled > 0, "born {born}, extinct {extinct}, culled {culled}");
        assert!(one.reg.strains.len() <= 12);
    }

    /// Mutation, extinction and culling across one mutation step (step 359), sped up by
    /// parameters set in this test alone: every growing strain throws off a mutant, and at most
    /// 6 strains may live. The world starts 9 steps before the mutation step, by day. The green
    /// algae are first moved wholly into the open water and a full water change takes them out,
    /// so that they have died out when the mutation step comes. Books, thread count and a reload
    /// before the mutation step and another after the births (at 360) are checked over
    /// 351 -> 363 (light steps at 354, 360; creep and mutation at 359).
    #[test]
    fn strains_are_born_die_out_and_are_culled_across_a_mutation_step_and_the_books_still_close() {
        const FROM: u64 = MUTATE_EVERY - 9;
        const TO: u64 = MUTATE_EVERY + 3;
        let start = || {
            let mut w = at_step(3, FROM);
            w.shift_clock(12 * 3600);
            let mut p = w.params.clone();
            p.microbe.mut_rate = 1e9;
            p.microbe.max_strains = 6;
            w.replace_params(p).unwrap();
            let algae = &mut w.reg.strains[7];
            algae.pool_c += algae.pore_c.iter().sum::<f64>();
            algae.pore_c.iter_mut().for_each(|c| *c = 0.0);
            algae.active.iter_mut().for_each(|a| *a = false);
            w.apply(Command::WaterChange { fraction: 1.0 }).unwrap();
            w.apply(Command::Feed { grams: 0.5 }).unwrap();
            w
        };
        let advance = |w: &mut World, to: u64| {
            while w.step < to {
                w.step();
            }
        };
        let with_threads = |threads: usize, work: &(dyn Fn() -> World + Sync)| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(work)
        };
        let straight = |threads: usize| {
            with_threads(threads, &|| {
                let mut w = start();
                advance(&mut w, TO);
                w
            })
        };

        let initial = start();
        assert_eq!(initial.reg.strains[7].total_c(), 0.0, "the algae are gone before the mutation step");
        let initial = initial.inventory();
        let mut one = straight(1);
        let four = straight(4);
        let dir = crate::testutil::temp_dir("evolution-short");
        let path = dir.join("before.reef");
        let mut first = start();
        advance(&mut first, FROM + 5);
        crate::save::save(&first, &path).unwrap();
        let mut resumed = crate::save::load(&path).unwrap();
        advance(&mut resumed, MUTATE_EVERY + 1);
        let path_after = dir.join("after.reef");
        crate::save::save(&resumed, &path_after).unwrap();
        let mut resumed_mutants = crate::save::load(&path_after).unwrap();
        advance(&mut resumed_mutants, TO);
        std::fs::remove_dir_all(dir).unwrap();

        let drift = one.drift_since(initial);
        assert!(drift < 1e-12, "drift {drift}");
        one.check_finite().unwrap();
        assert!(one.to_bytes() == four.to_bytes(), "1 and 4 threads differ");
        assert!(one.to_bytes() == resumed_mutants.to_bytes(), "a saved and reloaded world must continue identically");
        let events = one.drain_events();
        let count = |kind: fn(&Event) -> bool| events.iter().filter(|e| kind(e)).count();
        let born = count(|e| matches!(e, Event::Born { .. }));
        let extinct = count(|e| matches!(e, Event::Extinct { .. }));
        let culled = count(|e| matches!(e, Event::Culled { .. }));
        assert!(born > 0 && extinct > 0 && culled > 0, "born {born}, extinct {extinct}, culled {culled}");
        assert!(one.reg.strains.len() <= 6);
    }

    #[test]
    fn bad_parameters_are_refused_and_change_nothing() {
        let mut bad = Params::default_params();
        bad.physics.porosity_sand = 1.5;
        let err = World::create(small(3), bad.clone(), 0).err().expect("bad parameters create no world");
        assert!(err.to_string().contains("physics.porosity_sand"), "{err}");
        let mut w = crate::testutil::small_world(3);
        for _ in 0..5 {
            w.step();
        }
        let before = w.to_bytes();
        let err = w.replace_params(bad).unwrap_err();
        assert!(err.contains("physics.porosity_sand"), "{err}");
        assert!(before == w.to_bytes());
    }

    #[test]
    fn check_finite_looks_at_the_networks_the_light_the_ledger_and_the_growth() {
        let mut w = crate::testutil::small_world(3);
        for _ in 0..3 {
            w.step();
        }
        w.check_finite().unwrap();
        let broken = |edit: &dyn Fn(&mut World)| {
            let mut v = w.clone();
            edit(&mut v);
            v.check_finite().expect_err("a NaN is found")
        };
        let err = broken(&|v| v.reg.strains[2].net.w1[3][1] = f32::NAN);
        assert!(err.contains("network") && err.contains(&w.reg.strains[2].id.to_string()), "{err}");
        let err = broken(&|v| v.reg.strains[0].net.b2[4] = f32::INFINITY);
        assert!(err.contains("network"), "{err}");
        let err = broken(&|v| v.light.cell[700][5] = f32::NAN);
        assert!(err.contains("light") && err.contains("700"), "{err}");
        let err = broken(&|v| v.light.cell[10][0] = -1.0);
        assert!(err.contains("light"), "{err}");
        let err = broken(&|v| v.light_profile[40][2] = f32::INFINITY);
        assert!(err.contains("light profile") && err.contains("40"), "{err}");
        let err = broken(&|v| v.ledger.imported.n = f64::NAN);
        assert!(err.contains("ledger") && err.contains("imported"), "{err}");
        let err = broken(&|v| v.ledger.exported.ca = f64::INFINITY);
        assert!(err.contains("ledger") && err.contains("exported"), "{err}");
        let err = broken(&|v| v.ledger.water_o = f64::NAN);
        assert!(err.contains("ledger"), "{err}");
        let err = broken(&|v| v.growth_c[1] = f64::NAN);
        assert!(err.contains("growth"), "{err}");
        let err = broken(&|v| v.best_amount[1] = f64::NAN);
        assert!(err.contains("growth"), "{err}");
    }

    #[test]
    fn replacing_params_with_the_same_values_changes_nothing() {
        // 50 -> 55, replace, 55 -> 65: crosses the light steps at 54 and 60 and the creep step at 59
        let (mut a, mut b) = (at_step(3, 50), at_step(3, 50));
        for _ in 0..5 {
            a.step();
            b.step();
        }
        b.replace_params(b.params.clone()).unwrap();
        for _ in 0..10 {
            a.step();
            b.step();
        }
        assert!(a.to_bytes() == b.to_bytes());
    }

    #[test]
    fn replaced_params_take_effect_at_once() {
        // 50 -> 55, replace, 55 -> 65: crosses the light steps at 54 and 60 and the creep step at 59
        let mut b = at_step(3, 50);
        let mut c = at_step(3, 50);
        for _ in 0..5 {
            b.step(); // b now holds a cache built from the old values
            c.step();
        }
        let mut p = b.params.clone();
        p.physics.surface_rock *= 2.0; // lives in the cache
        b.replace_params(p.clone()).unwrap();
        // A reloaded world has no cache, so it must pick up the new value on its own.
        let mut c = World::from_bytes(&c.to_bytes()).unwrap();
        c.params = p;
        for _ in 0..10 {
            b.step();
            c.step();
        }
        assert!(b.to_bytes() == c.to_bytes());
        b.check_finite().unwrap();
    }

    #[test]
    fn shifting_the_clock_by_whole_days_keeps_the_time_of_day() {
        let mut w = crate::testutil::small_world(3);
        let before = w.clock.second_of_day(w.step);
        w.shift_clock(-3 * 86400);
        assert_eq!(w.clock.second_of_day(w.step), before);
        w.shift_clock(3600);
        assert_eq!(w.clock.second_of_day(w.step), (before + 3600) % 86400);
    }

    fn small(seed: u64) -> WorldConfig {
        WorldConfig { length_cells: 75, depth_m: 0.3, seed }
    }

    /// The small world of `seed`, new (a clone of the one made for this test run).
    fn new_world(seed: u64) -> World {
        crate::testutil::small_world(seed)
    }

    /// The saved bytes of a world that holds no colony and no animal, without what stage 2
    /// Task 10 and stage 3 added to the file: the corals and what follows them (the animals,
    /// the plumes, last), and the corals', the plumes' and the animals' parameters (the water's
    /// parameters between them stay). The pinned step tests hash these
    /// bytes, so their constants show that a tank without corals steps exactly as it did
    /// before corals existed.
    fn bytes_without_corals(w: &World) -> Vec<u8> {
        assert!(w.corals.colonies.is_empty(), "the pinned tests run without corals");
        assert!(w.animals.list.is_empty(), "the pinned tests run without animals");
        let mut bytes = w.to_bytes();
        let mut tail = postcard::to_allocvec(&w.corals).unwrap();
        tail.extend(postcard::to_allocvec(&w.animals).unwrap());
        tail.extend(postcard::to_allocvec(&(w.plumes, &w.plume, &w.plume_day, &w.food, &w.keeper)).unwrap());
        assert!(bytes.ends_with(&tail), "the corals, the animals, the plumes, the food and the keeper are the last saved fields");
        bytes.truncate(bytes.len() - tail.len());
        // the corals' and the plumes' parameters, then the water's (kept), then the animals'
        let mut params = postcard::to_allocvec(&w.params.coral).unwrap();
        params.extend(postcard::to_allocvec(&w.params.plume).unwrap());
        let hydro = postcard::to_allocvec(&w.params.hydro).unwrap();
        let animal = postcard::to_allocvec(&w.params.animal).unwrap();
        let block = [params.as_slice(), &hydro, &animal].concat();
        let at: Vec<usize> = (0..=bytes.len() - block.len()).filter(|i| bytes[*i..].starts_with(&block)).collect();
        assert_eq!(at.len(), 1, "the corals' parameters are found once");
        let at = at[0];
        bytes.drain(at + params.len() + hydro.len()..at + block.len());
        bytes.drain(at..at + params.len());
        bytes
    }

    #[test]
    fn a_new_world_has_every_species_and_no_colony() {
        let w = new_world(2);
        let names: Vec<&str> = w.corals.species.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis", "exaiptasia_diaphana"]);
        assert!(w.corals.colonies.is_empty());
        assert_eq!(w.corals.next_id, 1);
        for (occ, grid) in w.corals.occ.iter().zip([&w.grid, &w.front]) {
            assert_eq!((occ.w, occ.h), (grid.w * FINE, HEIGHT_FINE));
            assert!(occ.is_empty());
        }
        assert_eq!(w.corals.elements(), Elements::default());
        assert_eq!(w.params.coral.max_patches, 20_000);
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // the corals come back from a file as they went in
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.corals, w.corals);
    }

    /// Runs one coral step now, whatever the step number, with the cache a step would have.
    fn coral_step_now(w: &mut World) -> bool {
        coral_step_with(w, |_| {})
    }

    /// `coral_step_now`, after `change` had its way with what the patches met and answered.
    fn coral_step_with(w: &mut World, change: impl FnOnce(&mut Sensed)) -> bool {
        if w.cache.is_none() {
            let mut cache = w.build_cache();
            cache.attach_slot = Vec::new();
            w.cache = Some(Box::new(cache));
        }
        let cache = w.cache.take().unwrap();
        let pool_m3 = cache.vol.pool_m3;
        let mut sensed = w.sense(&cache, pool_m3, None);
        if let Some(s) = &mut sensed {
            change(s);
        }
        let contacts = cache.coral_contacts.clone();
        let changed = sensed.is_some_and(|s| w.coral_step(&s, &contacts, None));
        if !changed {
            w.cache = Some(cache);
        }
        changed
    }

    /// Animals on every free fine cell of the rock layer that touches a patch of colony
    /// `colony` and no patch of any other colony, ids from 0.
    fn animals_around(w: &World, colony: usize) -> Vec<crate::animal::Animal> {
        use crate::animal::senses::{Spot, where_is};
        let cell_of = |x: usize, y: usize| -> Option<usize> {
            w.corals.colonies.iter().position(|c| {
                c.alive && c.layer == Layer::Rock && c.cells.iter().any(|k| (k.x as usize, k.y as usize) == (x, y))
            })
        };
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let mut out = Vec::new();
        for fy in 1..fh - 1 {
            for fx in 1..fw - 1 {
                if !matches!(where_is(w, crate::animal::Layer3::Rock, fx, fy), Spot::Water | Spot::Surface { .. }) {
                    continue;
                }
                let touched: std::collections::BTreeSet<usize> =
                    (fy - 1..=fy + 1).flat_map(|y| (fx - 1..=fx + 1).filter_map(move |x| cell_of(x, y))).collect();
                if touched.len() == 1 && touched.contains(&colony) {
                    let id = out.len() as u64;
                    out.push(crate::animal::tests::animal(id, fx as f32 + 0.5, fy as f32 + 0.5));
                }
            }
        }
        out
    }

    /// `coral_world` with animals around colony `colony`, its patches' polyps out to `ext`.
    fn prey_world(colony: usize, ext: f32) -> World {
        let mut w = crate::testutil::coral_world(3);
        for cell in &mut w.corals.colonies[colony].cells {
            cell.ext = ext;
        }
        let list = animals_around(&w, colony);
        assert!(list.len() >= 10, "{} animals around colony {colony}", list.len());
        w.animals = crate::animal::tests::animals(list);
        w
    }

    #[test]
    fn pocillopora_catches_copepods_that_touch_its_extended_polyps() {
        let mut out = prey_world(0, 1.0);
        let mut floor = prey_world(0, 0.0);
        let before = out.animals.list.len();
        coral_step_now(&mut out);
        coral_step_now(&mut floor);
        let (lost_out, lost_floor) = (before - out.animals.list.len(), before - floor.animals.list.len());
        assert!(lost_out > 0, "none caught");
        assert!(lost_floor < lost_out, "out {lost_out}, at the floor {lost_floor}");
        // the same draws: what retracted polyps catch, extended polyps catch too
        let left: std::collections::BTreeSet<u64> = floor.animals.list.iter().map(|a| a.id).collect();
        assert!(out.animals.list.iter().all(|a| left.contains(&a.id)));
    }

    /// Steps of the corals alone leave the films' light behind; the first step of the whole tank
    /// after them has it as if it had been kept.
    #[test]
    fn the_films_light_is_made_good_after_steps_of_the_corals_alone() {
        let mut w = crate::testutil::coral_world(3);
        w.shift_clock(8 * 3600);
        let water = w.held_water();
        for _ in 0..8 {
            w.step_corals_only(&water);
        }
        let mut fresh = w.clone();
        fresh.cache = Some(Box::new(fresh.build_cache()));
        assert!(!w.cache.as_ref().unwrap().films_lit);
        w.step();
        fresh.step();
        assert_eq!(w.pool, fresh.pool);
    }

    /// Held prey of the density `coral_prey_c_m3` reads feeds the corals what the animals it
    /// was read from do on the mean, and the books close.
    #[test]
    fn held_prey_feeds_as_the_animals_it_stands_for() {
        let mut w = prey_world(0, 1.0);
        let density = w.coral_prey_c_m3();
        assert!(density > 0.0);
        // the mean catch of a step of the animals themselves, over many draws
        let mut caught = 0.0;
        const DRAWS: u64 = 400;
        for k in 0..DRAWS {
            let mut one = w.clone();
            one.cfg.seed = one.cfg.seed.wrapping_add(k);
            coral_step_now(&mut one);
            caught += one.animals.today.caught_c / DRAWS as f64;
        }
        w.animals.list.clear();
        assert_eq!(w.coral_prey_c_m3(), 0.0);
        let start = w.inventory();
        let mut water = w.held_water();
        let fed = |w: &World, prey_c: f64| {
            let mut w = w.clone();
            w.step_corals_only(&HeldWater { prey_c, ..w.held_water() });
            w.step_corals_only(&HeldWater { prey_c, ..w.held_water() });
            w.step_corals_only(&HeldWater { prey_c, ..w.held_water() });
            w.corals.today.eaten_c
        };
        let got = fed(&w, density) - fed(&w, 0.0);
        assert!((got / caught - 1.0).abs() < 0.25, "held {got:e}, caught {caught:e}");
        water.prey_c = density;
        for _ in 0..12 {
            w.step_corals_only(&water);
        }
        assert!(w.drift_since(start) < 1e-9);
    }

    #[test]
    fn a_caught_representative_counts_ten_and_books_its_carbon() {
        let mut w = prey_world(0, 1.0);
        w.animals.defs[0] = crate::animal::species::tisbe_of(10);
        let before_n = w.animals.list.len();
        let before_c: f64 = w.animals.list.iter().map(|a| a.carbon()).sum();
        coral_step_now(&mut w);
        let lost = (before_n - w.animals.list.len()) as u64;
        assert!(lost > 0);
        assert_eq!(w.animals.today.caught, 10 * lost, "real copepods");
        let left_c: f64 = w.animals.list.iter().map(|a| a.carbon()).sum();
        assert!((w.animals.today.caught_c - (before_c - left_c)).abs() <= 1e-12 * before_c);
    }

    #[test]
    fn pocillopora_catches_no_worms_or_amphipods() {
        // larger than the zooplankton a polyp takes (detritus loop design, non-goals)
        for name in ["capitella", "elasmopus"] {
            let mut w = prey_world(0, 1.0);
            let sp = w.animals.defs.iter().position(|d| d.name == name).unwrap() as u16;
            for a in &mut w.animals.list {
                a.species = sp;
            }
            let before = w.animals.list.clone();
            coral_step_now(&mut w);
            assert_eq!(w.animals.list, before, "{name}");
            assert_eq!(w.animals.today.caught, 0, "{name}");
        }
    }

    #[test]
    fn xenia_catches_none() {
        let mut w = prey_world(1, 1.0);
        let before = w.animals.list.clone();
        coral_step_now(&mut w);
        assert_eq!(w.animals.list, before);
    }

    #[test]
    fn catching_conserves_matter_and_feeds_the_coral() {
        let mut w = prey_world(0, 1.0);
        let mut empty = prey_world(0, 1.0);
        empty.animals.list.clear();
        let start = w.inventory();
        let animal_c: f64 = w.animals.list.iter().map(|a| a.carbon()).sum();
        coral_step_now(&mut w);
        coral_step_now(&mut empty);
        let caught_c = animal_c - w.animals.list.iter().map(|a| a.carbon()).sum::<f64>();
        assert!(caught_c > 0.0);
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
        // what was caught went to the coral as food and to the water as particles
        let pom = Field::PomC as usize;
        let gained =
            (w.corals.colonies[0].reserve_c - empty.corals.colonies[0].reserve_c) + (w.pool[pom] - empty.pool[pom]);
        assert!(gained > 0.5 * caught_c, "gained {gained} of {caught_c}");
        assert!(w.corals.today.eaten_c > empty.corals.today.eaten_c);
        w.check_finite().unwrap();
    }

    #[test]
    fn hold_dissolved_leaves_particles_alone() {
        let mut w = crate::testutil::small_world(3);
        let mut water = w.held_water();
        let (pom, o2) = (Field::PomC as usize, Field::O2 as usize);
        water.conc[o2] *= 0.5;
        water.conc[pom] *= 10.0;
        let before_pom = w.pool[pom];
        let start = w.inventory();
        w.hold_dissolved(&water);
        let pool_m3 = w.volumes().pool_m3;
        assert!((w.pool[o2] - water.conc[o2] * pool_m3).abs() < 1e-12 * w.pool[o2]);
        assert_eq!(w.pool[pom], before_pom, "particles are eaten down, not held");
        assert!(w.drift_since(start) < 1e-12, "what it took is booked");
    }

    #[test]
    fn corals_catch_larvae_as_they_eat_drifting_cells() {
        let mut w = crate::testutil::coral_world(3);
        let c_each = 2.4e-9;
        w.animals.water.cohorts.push(crate::animal::tests::cohort(0.0, 10_000.0, c_each));
        let start = w.inventory();
        let (caught_c, eaten) = (w.animals.today.caught_c, w.corals.today.eaten_c);
        coral_step_now(&mut w);
        let left = w.animals.water.cohorts[0].larvae;
        assert!(left < 10_000.0 && left > 0.0, "{left}");
        let got = w.animals.today.caught_c - caught_c;
        assert!((got - (10_000.0 - left) * c_each).abs() < 1e-9 * got, "{got}");
        assert!(w.corals.today.eaten_c > eaten);
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
        // corals that catch no zooplankton (xenia) take no larvae
        let mut soft = crate::testutil::coral_world(3);
        soft.corals.species.iter_mut().for_each(|sp| sp.body.catch_copepods = 0.0);
        soft.animals.water.cohorts.push(crate::animal::tests::cohort(0.0, 10_000.0, c_each));
        coral_step_now(&mut soft);
        assert_eq!(soft.animals.water.cohorts[0].larvae, 10_000.0);
        // no coral, no catch
        let mut bare = crate::testutil::small_world(3);
        bare.animals.water.cohorts.push(crate::animal::tests::cohort(0.0, 10_000.0, c_each));
        coral_step_now(&mut bare);
        assert_eq!(bare.animals.water.cohorts[0].larvae, 10_000.0);
    }

    #[test]
    fn an_animal_is_caught_at_most_once() {
        // two catching colonies around the same animals: each animal leaves the list once, and
        // the matter caught is exactly the matter that left
        let mut w = prey_world(0, 1.0);
        w.corals.species[1].body.catch_copepods = 1e3;
        let mut list = animals_around(&w, 0);
        list.extend(animals_around(&w, 1));
        for (i, a) in list.iter_mut().enumerate() {
            a.id = i as u64;
        }
        let n = list.len();
        w.animals = crate::animal::tests::animals(list);
        let start = w.inventory();
        coral_step_now(&mut w);
        let ids: Vec<u64> = w.animals.list.iter().map(|a| a.id).collect();
        assert!(ids.windows(2).all(|p| p[0] < p[1]), "order kept, no animal twice");
        assert!(ids.len() < n);
        assert!(w.drift_since(start) < 1e-12);
    }

    /// The small world (`coral_world` with `corals`) with 20 copepods: ten in open water,
    /// ten on rock, each with its own dials near the starting ones.
    fn animal_world(seed: u64, corals: bool) -> World {
        use crate::animal::senses::tests::{above_rock, open_water};
        let mut w = if corals { crate::testutil::coral_world(seed) } else { crate::testutil::small_world(seed) };
        let ((rx, ry), _) = above_rock(&w);
        let (ox, oy) = open_water(&w, 2);
        let mut rng = crate::rng::Rng::new(seed, 0, 0);
        let base = crate::animal::rule::starting_dials(&w.animals.defs[0].dials);
        let list = (0..20u64)
            .map(|i| {
                let (x, y) = if i < 10 {
                    (ox as f32 + 0.1 * i as f32, oy as f32 + 0.5)
                } else {
                    (rx as f32 + 0.5, ry as f32 + 0.5)
                };
                let mut a = crate::animal::tests::animal(i, x, y);
                a.dials = base.mutated(&w.animals.defs[0].dials, &mut rng, 0.3);
                a.reserve = 0.5 * a.c;
                a.age_s = 20.0 * 86_400.0;
                a
            })
            .collect();
        w.animals = crate::animal::tests::animals(list);
        w
    }

    #[test]
    fn the_books_close_with_animals() {
        let mut w = animal_world(3, true);
        let start = w.inventory();
        let c0: f64 = w.animals.list.iter().map(|a| a.carbon()).sum();
        for _ in 0..60 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-10, "drift {}", w.drift_since(start));
        w.check_finite().unwrap();
        // the animals lived: they moved, breathed and their carbon changed
        let c1: f64 = w.animals.list.iter().map(|a| a.carbon()).sum();
        assert!(!w.animals.list.is_empty());
        assert!(c1 != c0);
        assert!(w.animals.list.iter().all(|a| a.age_s >= 20.0 * 86_400.0 + 60.0 * DT_S - 1e-9 || a.id >= 20));
    }

    /// `animal_world` whose cache knows its pool sites, with every site's pool and `heads`
    /// adults (reserve half their carbon) in the first site that has cells to stand on; its
    /// pools' and copepods' `night_light` set so that it is always day.
    fn pool_world(seed: u64, corals: bool, heads: f64) -> (World, Box<Cache>, usize) {
        let mut w = animal_world(seed, corals);
        let cache = Box::new(w.build_cache());
        w.sync_pools(&cache);
        let site = cache.pool_sites.iter().position(|s| !s.cells.is_empty()).expect("a site to stand on");
        let def = w.animals.defs[0].clone();
        let i = w.animals.pools.iter().position(|p| p.slot == cache.pool_sites[site].slot).unwrap();
        let c = heads * def.body.c_adult;
        w.animals.pools[i].adult = crate::animal::pool::Heads { n: heads, c, reserve: 0.5 * c, harm: 0.0 };
        set_night_light(&mut w, 0.0);
        (w, cache, i)
    }

    fn set_night_light(w: &mut World, v: f32) {
        use crate::animal::rule::DIAL_NIGHT_LIGHT;
        w.animals.pools.iter_mut().for_each(|p| p.dials.0[DIAL_NIGHT_LIGHT] = v);
        w.animals.list.iter_mut().for_each(|a| a.dials.0[DIAL_NIGHT_LIGHT] = v);
    }

    /// The small world with a second, burrowing copy of Tisbe (species 1 after Tisbe in the
    /// defs: its pools reach rock insides and sand, design 2026-12-11 section 2).
    fn burrow_world(seed: u64) -> (World, u16) {
        let mut w = crate::testutil::small_world(seed);
        let mut d = w.animals.defs[0].clone();
        d.name = "burrower".into();
        d.pool.as_mut().unwrap().reach = crate::animal::species::Reach::Burrow;
        w.animals.defs.push(d);
        w.animals.today_by_species.resize(w.animals.defs.len(), Default::default());
        w.animals.yesterday_by_species.resize(w.animals.defs.len(), Default::default());
        let sp = (w.animals.defs.len() - 1) as u16;
        (w, sp)
    }

    /// `w` without its burrowing species (the bristle worm), for tests of pools as Tisbe alone
    /// had them. The worm must be last in the defs and have no animal.
    fn without_burrowers(mut w: World) -> World {
        use crate::animal::species::Reach;
        // the species from the last burrowing one on (the worm, and the amphipod after it)
        while w.animals.defs.iter().any(|d| d.pool.as_ref().is_some_and(|p| p.reach == Reach::Burrow)) {
            let sp = (w.animals.defs.len() - 1) as u16;
            assert!(w.animals.pools.iter().all(|p| p.species != sp || p.heads() == 0.0));
            w.animals.pools.retain(|p| p.species != sp);
            w.animals.defs.pop();
        }
        w.cache = None;
        w
    }

    /// Every rock slot (porous and inside) and sand slot of both layers, in world numbering.
    fn burrowable_slots(w: &World) -> std::collections::BTreeSet<u32> {
        let mut all = std::collections::BTreeSet::new();
        for (grid, base) in [(&w.grid, 0usize), (&w.front, w.grid.n_slots())] {
            for slot in 0..grid.n_slots() {
                if grid.is_face(slot) {
                    continue;
                }
                let (x, y) = grid.cell_of(slot);
                if matches!(grid.kind(x, y), CellKind::Rock | CellKind::Sand) {
                    all.insert((slot + base) as u32);
                }
            }
        }
        all
    }

    #[test]
    fn burrow_sites_cover_every_inside_and_sand_slot() {
        let (w, _) = burrow_world(3);
        let cache = w.build_cache();
        let sites: std::collections::BTreeSet<u32> = cache.pool_sites.iter().map(|s| s.slot).collect();
        let want = burrowable_slots(&w);
        assert!(want.iter().all(|s| sites.contains(s)), "every rock and sand slot is a site");
        assert!(w.grid.n_inside() > 0);
        for s in &cache.pool_sites {
            assert_eq!(s.burrow, s.cells.is_empty() && want.contains(&s.slot), "site {}", s.slot);
        }
        // without a burrowing species there is none
        let plain = without_burrowers(crate::testutil::small_world(3)).build_cache();
        assert!(plain.pool_sites.iter().all(|s| !s.burrow) && plain.burrow_pairs.is_empty());
    }

    #[test]
    fn burrow_pairs_stay_within_their_layer() {
        let (w, _) = burrow_world(3);
        let cache = w.build_cache();
        let n_rock = w.grid.n_slots() as u32;
        assert!(!cache.burrow_pairs.is_empty());
        let insides = cache.burrow_pairs.iter().filter(|&&(a, b)| w.is_inside(a as usize) && w.is_inside(b as usize)).count();
        assert!(insides > 0, "insides of neighbouring rock cells are joined");
        for &(a, b) in &cache.burrow_pairs {
            assert!(a < b, "sorted pair");
            assert_eq!(a < n_rock, b < n_rock, "pair ({a}, {b}) crosses the layers");
            assert!((b as usize) < w.glass_base(), "no glass");
        }
        let surface: std::collections::HashSet<&(u32, u32)> = cache.pool_pairs.iter().collect();
        assert!(cache.burrow_pairs.iter().all(|p| !surface.contains(p)), "no pair is counted twice");
    }

    #[test]
    fn a_surface_species_has_no_pool_at_a_burrow_site() {
        let (mut w, sp) = burrow_world(3);
        let cache = w.build_cache();
        w.sync_pools(&cache);
        let mut plain = crate::testutil::small_world(3);
        let plain_cache = plain.build_cache();
        plain.sync_pools(&plain_cache);
        let tisbe: Vec<u32> = w.animals.pools.iter().filter(|p| p.species == 0).map(|p| p.slot).collect();
        let before: Vec<u32> = plain.animals.pools.iter().filter(|p| p.species == 0).map(|p| p.slot).collect();
        assert_eq!(tisbe, before, "Tisbe's pools are unchanged");
        let burrow: std::collections::BTreeSet<u32> = w.animals.pools.iter().filter(|p| p.species == sp).map(|p| p.slot).collect();
        assert!(cache.pool_sites.iter().all(|s| burrow.contains(&s.slot)), "the burrower has a pool at every site");
        // an empty pool at a burrow site is kept
        w.sync_pools(&cache);
        assert_eq!(w.animals.pools.iter().filter(|p| p.species == sp).count(), burrow.len());
    }

    #[test]
    fn burrow_pools_survive_a_renumbering_with_their_matter() {
        let (mut w, sp) = burrow_world(3);
        let cache = w.build_cache();
        w.sync_pools(&cache);
        let site = cache.pool_sites.iter().find(|s| s.burrow && w.is_inside(s.slot as usize)).unwrap().slot;
        let i = w.animals.pools.iter().position(|p| p.slot == site && p.species == sp).unwrap();
        let c = 50.0 * w.animals.defs[sp as usize].body.c_adult;
        w.animals.pools[i].adult = crate::animal::pool::Heads { n: 50.0, c, reserve: 0.2 * c, harm: 0.0 };
        let carbon: f64 = w.animals.pools.iter().map(|p| p.carbon()).sum();
        let n = w.n_slots();
        let map: Vec<Option<usize>> = std::iter::once(None).chain((0..n).map(Some)).collect();
        w.renumber_slots(&map);
        let p = w.animals.pools.iter().find(|p| p.slot == site + 1 && p.species == sp).expect("followed its slot");
        assert_eq!(p.adult.n, 50.0);
        let after: f64 = w.animals.pools.iter().map(|p| p.carbon()).sum();
        assert!((after - carbon).abs() <= 1e-15 * carbon);
    }

    /// A burrow world with `heads` adult burrowers in the pool of its first rock inside: the
    /// world, its cache, the pool's index and its slot.
    fn inside_pool_world(heads: f64) -> (World, Box<Cache>, usize, usize) {
        let (mut w, sp) = burrow_world(3);
        let cache = Box::new(w.build_cache());
        w.sync_pools(&cache);
        let slot = cache.pool_sites.iter().find(|s| s.burrow && w.is_inside(s.slot as usize)).unwrap().slot;
        let i = w.animals.pools.iter().position(|p| p.slot == slot && p.species == sp).unwrap();
        let c = heads * w.animals.defs[sp as usize].body.c_adult;
        w.animals.pools[i].adult = crate::animal::pool::Heads { n: heads, c, reserve: 0.3 * c, harm: 0.0 };
        (w, cache, i, slot as usize)
    }

    #[test]
    fn worm_pools_eat_grazer_strains_in_insides_and_deep_sand() {
        let mut w = crate::testutil::small_world(3);
        let cache = Box::new(w.build_cache());
        w.sync_pools(&cache);
        let sp = w.animals.defs.iter().position(|d| d.name == "capitella").unwrap() as u16;
        let kind_of = |w: &World, slot: usize| match w.slot_place(slot) {
            SlotPlace::Rock(s) => Some(w.grid.kind(w.grid.cell_of(s).0, w.grid.cell_of(s).1)),
            SlotPlace::Front(s) => Some(w.front.kind(w.front.cell_of(s).0, w.front.cell_of(s).1)),
            SlotPlace::Glass(_) => None,
        };
        let held: Vec<usize> =
            w.animals.pools.iter().filter(|p| p.species == sp).map(|p| p.slot as usize).collect();
        let inside = *held.iter().find(|&&s| w.is_inside(s) && kind_of(&w, s) == Some(CellKind::Rock)).unwrap();
        let depth = |w: &World, slot: usize| match w.slot_place(slot) {
            SlotPlace::Rock(s) => w.grid.cell_of(s).1,
            SlotPlace::Front(s) => w.front.cell_of(s).1,
            SlotPlace::Glass(_) => 0,
        };
        let sand = *held
            .iter()
            .filter(|&&s| kind_of(&w, s) == Some(CellKind::Sand))
            .max_by_key(|&&s| depth(&w, s))
            .expect("a worm pool in the sand");
        let def = w.animals.defs[sp as usize].clone();
        let i = w.reg.strains.iter().position(|s| crate::animal::body::film_weight(&def.diet, s) > 0.0).unwrap();
        for slot in [inside, sand] {
            w.reg.strains[i].pore_c[slot] = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        }
        let empty = w.clone();
        for p in w.animals.pools.iter_mut().filter(|p| p.species == sp && (p.slot as usize == inside || p.slot as usize == sand)) {
            let c = 100.0 * def.body.c_adult;
            p.adult = crate::animal::pool::Heads { n: 100.0, c, reserve: 0.3 * c, harm: 0.0 };
        }
        let (mut fed, mut alone) = (w, empty);
        fed.pools_turn(&cache);
        alone.pools_turn(&cache);
        for slot in [inside, sand] {
            let (with, without) = (fed.reg.strains[i].pore_c[slot], alone.reg.strains[i].pore_c[slot]);
            assert!(with < without, "slot {slot}: {with} with worms against {without} without");
        }
    }

    #[test]
    fn a_burrow_pool_breathes_and_gives_off_in_its_pore_water() {
        let (mut w, cache, _, slot) = inside_pool_world(1000.0);
        let (o2, tan) = (Field::O2 as usize, Field::Tan as usize);
        let (pore_o2, pore_tan, pool_o2) = (w.pore.f[o2][slot], w.pore.f[tan][slot], w.pool[o2]);
        assert!(pore_o2 > 0.0);
        w.pools_turn(&cache);
        assert!(w.pore.f[o2][slot] < pore_o2, "it breathes its pore water");
        assert!(w.pore.f[tan][slot] > pore_tan, "and gives off ammonia there");
        assert_eq!(w.pool[o2], pool_o2, "the open water is not touched");
    }

    #[test]
    fn a_burrow_pool_never_takes_more_oxygen_than_its_pore_water_holds() {
        let (mut w, cache, _, slot) = inside_pool_world(1.0e6);
        let o2 = Field::O2 as usize;
        w.pore.f[o2][slot] = 1e-6 * cache.vol.pore_water_m3[slot];
        let before = w.pore.f[o2][slot];
        w.pools_turn(&cache);
        let after = w.pore.f[o2][slot];
        assert!(after >= 0.0 && after >= (1.0 - w.params.coral.uptake_share) * before - 1e-24, "{after} of {before}");
    }

    #[test]
    fn burrow_pools_do_not_share_the_open_waters_oxygen() {
        let (mut w, _, i, _) = inside_pool_world(10.0);
        w.pool[Field::O2 as usize] *= 1e-9;
        let few = w.open_water_o2_share(60.0);
        let c = w.animals.pools[i].adult.c;
        w.animals.pools[i].adult = crate::animal::pool::Heads { n: 1e9, c: c * 1e8, reserve: 0.3 * c * 1e8, harm: 0.0 };
        assert_eq!(w.open_water_o2_share(60.0), few);
    }

    #[test]
    fn the_books_close_through_a_burrow_pool() {
        let (mut w, cache, _, _) = inside_pool_world(1000.0);
        let before = w.inventory();
        for _ in 0..6 {
            w.pools_turn(&cache);
        }
        assert!(w.drift_since(before) < 1e-12, "drift {}", w.drift_since(before));
    }

    #[test]
    fn a_new_tank_seeds_copepods_into_pools() {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 8 };
        let mut params = Params::default_params();
        params.animal.amphipods_per_l_rock = 0.0;
        // (without the rock's polyps, which are put in after the copepods and take cells of the
        // rock's surface they are seeded on)
        let w = World::create_without_rock_polyps(cfg, params, 0).unwrap();
        assert!(w.animals.list.iter().all(|a| a.species != 0), "none outside at the start");
        let want = w.params.animal.copepods_per_l_rock * w.rock_litres();
        assert!((w.animals.heads_of(0) - want).abs() <= 1.0, "{} against {want}", w.animals.heads_of(0));
        let mut bare = w.clone();
        bare.animals.pools.clear();
        let pom = |w: &World| w.pore.f[Field::PomC as usize].iter().sum::<f64>();
        let c: f64 = w.animals.pools.iter().map(|p| p.carbon()).sum();
        let mut again = bare.clone();
        // a new tank's copepods come on top of the rock's dead material
        assert!(c > 0.0);
        let before = pom(&again);
        again.seed_swarms();
        assert_eq!(pom(&again), before);
        assert!(again.animals.pools == w.animals.pools);
    }

    /// A new small tank of `seed` with the default parameters before its live rock's animals
    /// are put in.
    fn unseeded_small(seed: u64) -> World {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
        World::unseeded(cfg, &Rockwork::for_length(75), Params::default_params(), 0).unwrap()
    }

    /// Whether `slot` (world numbering) is a rock inside or a sand slot of the rock layer.
    fn rock_inside_or_sand(w: &World, slot: usize) -> bool {
        match w.slot_place(slot) {
            SlotPlace::Rock(s) => {
                let (x, y) = w.grid.cell_of(s);
                !w.grid.is_face(s)
                    && match w.grid.kind(x, y) {
                        CellKind::Rock => w.grid.is_inside(s),
                        CellKind::Sand => true,
                        _ => false,
                    }
            }
            _ => false,
        }
    }

    #[test]
    fn a_new_tank_seeds_every_swarm_on_top_of_dead_material() {
        let mut w = unseeded_small(8);
        let pore = w.pore.f.clone();
        w.seed_swarms();
        assert!(w.pore.f == pore, "the pores keep their dead material");
        let litres = w.rock_litres();
        let (tisbe, worm) = (0u16, w.animals.defs.iter().position(|d| d.name == "capitella").unwrap() as u16);
        let copepods = w.params.animal.copepods_per_l_rock * litres;
        let worms = w.params.animal.worms_per_l_rock * litres;
        assert!(worms > 0.0);
        assert!((w.animals.heads_of(tisbe) - copepods).abs() <= 1e-9 * copepods, "{}", w.animals.heads_of(tisbe));
        assert!((w.animals.heads_of(worm) - worms).abs() <= 1e-9 * worms, "{}", w.animals.heads_of(worm));
        let worm_pools: Vec<_> = w.animals.pools.iter().filter(|p| p.species == worm).collect();
        assert!(!worm_pools.is_empty());
        assert!(worm_pools.iter().all(|p| rock_inside_or_sand(&w, p.slot as usize)), "worms in insides and sand only");
        assert!(worm_pools.iter().any(|p| w.is_inside(p.slot as usize)), "some in the rock's insides");
    }

    #[test]
    fn seeding_puts_amphipods_on_rock_surfaces() {
        let mut w = unseeded_small(8);
        w.seed_swarms();
        let litres = w.rock_litres();
        let amp = w.animals.defs.iter().position(|d| d.name == "elasmopus").unwrap() as u16;
        let want = w.params.animal.amphipods_per_l_rock * litres;
        assert!(want > 0.0);
        assert!((w.animals.heads_of(amp) - want).abs() <= 1e-9 * want, "{} against {want}", w.animals.heads_of(amp));
        let pools: Vec<_> = w.animals.pools.iter().filter(|p| p.species == amp).collect();
        assert!(!pools.is_empty());
        for p in &pools {
            assert!(
                w.animals.pools.iter().any(|q| q.species == 0 && q.slot == p.slot),
                "slot {} is one of Tisbe's surface slots",
                p.slot
            );
            assert!(!w.is_inside(p.slot as usize), "not inside the rock");
        }
        assert!(w.animals.list.iter().all(|a| a.species != amp), "all hidden at first");
    }

    #[test]
    fn a_new_tank_seeds_in_full_on_rock_without_dead_material() {
        let mut w = unseeded_small(8);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            for v in &mut w.pore.f[f as usize] {
                *v *= 1e-7;
            }
        }
        let pore = w.pore.f.clone();
        w.seed_swarms();
        let litres = w.rock_litres();
        let a = &w.params.animal;
        for (name, per_l) in [("tisbe", a.copepods_per_l_rock), ("capitella", a.worms_per_l_rock), ("elasmopus", a.amphipods_per_l_rock)] {
            let sp = w.animals.defs.iter().position(|d| d.name == name).unwrap() as u16;
            let want = per_l * litres;
            assert!((w.animals.heads_of(sp) - want).abs() <= 1e-9 * want, "{name}: {} against {want}", w.animals.heads_of(sp));
        }
        assert!(w.pore.f == pore, "the pores keep their dead material");
    }

    #[test]
    fn seeding_never_drives_a_slots_particles_negative() {
        // a mature tank: some slots' dead material is poor in nitrogen and phosphorus
        let mut w = crate::testutil::small_world(8);
        w.params.animal.worms_per_l_rock = 1.0e6;
        for slot in 0..w.pore.f[Field::PomC as usize].len() {
            if slot % 3 == 0 {
                w.pore.f[Field::PomN as usize][slot] *= 0.1;
                w.pore.f[Field::PomP as usize][slot] *= 0.1;
            }
        }
        let before = w.inventory();
        w.seed_worms_share(1.0);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            assert!(w.pore.f[f as usize].iter().all(|&v| v >= 0.0), "{f:?} went negative");
        }
        assert!(w.drift_since(before) < 1e-12, "drift {}", w.drift_since(before));
    }

    #[test]
    fn migration_seeds_few_worms_and_never_more_than_half_the_dead_material() {
        let mut w = crate::testutil::small_world(8);
        w.params.animal.worms_per_l_rock = 56.0;
        let worm = w.animals.defs.iter().position(|d| d.name == "capitella").unwrap() as u16;
        assert_eq!(w.animals.heads_of(worm), 0.0);
        let mut few = w.clone();
        few.seed_worms_share(MIGRATED_WORM_SHARE);
        let want = MIGRATED_WORM_SHARE * 56.0 * w.rock_litres();
        assert!((few.animals.heads_of(worm) - want).abs() <= 1e-9 * want, "{} against {want}", few.animals.heads_of(worm));
        assert_eq!(few.animals.heads_of(0), w.animals.heads_of(0), "no copepods are added");
        // a tank with little dead material gives at most half of it
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            for v in &mut w.pore.f[f as usize] {
                *v *= 1e-9;
            }
        }
        let pom = |w: &World| w.pore.f[Field::PomC as usize].iter().map(|v| v.max(0.0)).sum::<f64>();
        let dead = pom(&w);
        w.seed_worms_share(MIGRATED_WORM_SHARE);
        assert!(pom(&w) >= 0.5 * dead * (1.0 - 1e-9), "{} of {dead}", pom(&w));
    }

    #[test]
    fn seeding_goes_to_rock_then_sand_then_nowhere() {
        assert_eq!(seed_slots(vec![3, 5], vec![9]), vec![3, 5]);
        assert_eq!(seed_slots(vec![], vec![9, 11]), vec![9, 11]);
        assert!(seed_slots(vec![], vec![]).is_empty());
    }

    #[test]
    fn pools_release_about_their_share_and_singles_hide() {
        let (mut w, cache, i) = pool_world(3, false, 1.0e6);
        w.animals.list.clear();
        // (no crawling, so that the pool's release is not split among its neighbours)
        w.animals.defs[0].pool.as_mut().unwrap().diffuse_per_day = 0.0;
        let dt = COR_EVERY as f64 * DT_S;
        let pd = w.animals.defs[0].pool.clone().unwrap();
        // (no hiding, so that the released are counted: by day they go back within the hour)
        w.animals.defs[0].pool.as_mut().unwrap().hide_per_day = 0.0;
        let mut want = 0.0;
        for _ in 0..6 {
            want += w.animals.pools[i].heads() * (1.0 - (-pd.emerge_per_day * dt / 86_400.0).exp());
            w.pools_turn(&cache);
        }
        let out = w.animals.list.len() as f64;
        // whole heads and one chance a step
        assert!((out - want).abs() <= 3.0 + 0.01 * want, "{out} released, {want} expected");
        assert!(w.animals.list.iter().all(|a| a.on_surface && a.species == 0));
        // singles standing on a pooled surface by day hide at hide_per_day
        let (mut w, cache, i2) = pool_world(3, false, 10.0);
        assert_eq!(i, i2);
        let site = cache.pool_sites.iter().find(|s| s.slot == w.animals.pools[i].slot).unwrap();
        let (fx, fy) = site.cells[0];
        let template = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        w.animals.list = (0..20_000u64)
            .map(|id| crate::animal::Animal { id, on_surface: true, dials: w.animals.pools[i].dials, layer: site.layer, on_face: site.face, ..template.clone() })
            .collect();
        w.animals.next_id = 20_000;
        let heads0 = w.animals.heads_of(0) - w.animals.list.len() as f64;
        w.pools_turn(&cache);
        let hid = 20_000 - w.animals.list.len();
        let want = 20_000.0 * (1.0 - (-pd.hide_per_day * dt / 86_400.0).exp());
        assert!((hid as f64 - want).abs() <= 3.0 * want.sqrt() + 1.0, "{hid} hid, {want} expected");
        let hidden = w.animals.heads_of(0) - w.animals.list.len() as f64;
        assert!((hidden - heads0 - hid as f64).abs() < 1.0, "{hidden} hidden, {heads0} before, {hid} hid");
    }

    #[test]
    fn shy_animals_come_out_less_and_go_in_sooner() {
        let out = |shy: f64| {
            let (mut w, cache, i) = pool_world(3, false, 1.0e6);
            w.animals.list.clear();
            let pd = w.animals.defs[0].pool.as_mut().unwrap();
            (pd.diffuse_per_day, pd.hide_per_day) = (0.0, 0.0);
            w.animals.pools[i].hiding.mean[crate::behaviour::HIDING_OUT] = shy.ln();
            w.pools_turn(&cache);
            w.animals.list.len() as f64
        };
        let (some, few) = (out(1.0), out(0.25));
        assert!((few - 0.25 * some).abs() < 0.05 * some, "{few} against {some}");
        let hid = |k: f32| {
            let (mut w, cache, i) = pool_world(3, false, 10.0);
            let site = cache.pool_sites.iter().find(|s| s.slot == w.animals.pools[i].slot).unwrap();
            let (fx, fy) = site.cells[0];
            let mut one = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
            (one.on_surface, one.dials, one.layer, one.on_face) = (true, w.animals.pools[i].dials, site.layer, site.face);
            one.hiding.0[crate::behaviour::HIDING_IN] = k;
            w.animals.list = (0..20_000u64).map(|id| crate::animal::Animal { id, ..one.clone() }).collect();
            w.animals.next_id = 20_000;
            w.pools_turn(&cache);
            20_000.0 - w.animals.list.len() as f64
        };
        // with differences between them the bolder come out, and the mean of all stays
        let (mut w, cache, i) = pool_world(3, false, 1000.0);
        w.animals.list.clear();
        let pd = w.animals.defs[0].pool.as_mut().unwrap();
        (pd.diffuse_per_day, pd.hide_per_day, pd.emerge_per_day) = (0.0, 0.0, 400.0);
        w.animals.pools[i].hiding.var = [0.09; 2];
        w.pools_turn(&cache);
        let ln = |a: &crate::animal::Animal| f64::from(a.hiding.0[crate::behaviour::HIDING_OUT]).ln();
        let (n, c) = (w.animals.list.len() as f64, w.animals.list.iter().map(|a| a.carbon()).sum::<f64>());
        let bold = w.animals.list.iter().map(ln).sum::<f64>() / n;
        let sp0: Vec<_> = w.animals.pools.iter().filter(|p| p.species == 0).collect();
        let left = sp0.iter().map(|p| p.hiding.mean[crate::behaviour::HIDING_OUT] * p.carbon()).sum::<f64>();
        assert!(n > 100.0 && (bold - 0.09).abs() < 4.0 * 0.3 / n.sqrt(), "{n} out, {bold}");
        assert!((left + 0.09 * c).abs() < 1e-9 * c, "{left} against {c}");
        let (slow, quick) = (hid(1.0), hid(4.0));
        assert!(quick > 3.3 * slow && quick < 4.3 * slow, "{quick} against {slow}");
    }

    #[test]
    fn coming_out_and_going_in_keeps_the_differences() {
        // nobody is born, eats or dies here: all copepods together must stay as different as they were
        let (mut w, cache, i) = pool_world(3, false, 1000.0);
        w.animals.list.clear();
        let pd = w.animals.defs[0].pool.as_mut().unwrap();
        (pd.diffuse_per_day, pd.hide_per_day, pd.emerge_per_day) = (0.0, 0.0, 80.0);
        for p in w.animals.pools.iter_mut() {
            p.hiding = crate::behaviour::HidingSpread { mean: [0.0; 2], var: [0.5; 2] };
        }
        let all = |w: &World| {
            let hidden = w.animals.pools.iter().filter(|p| p.species == 0).map(|p| (p.carbon(), p.hiding));
            let out = w.animals.list.iter().filter(|a| a.species == 0).map(|a| (a.carbon(), crate::behaviour::HidingSpread::of(&a.hiding)));
            hidden.chain(out).fold((crate::behaviour::HidingSpread::default(), 0.0), |(s, m), (c, h)| (s.mixed(m, &h, c), m + c)).0
        };
        let mut came = 0;
        for _ in 0..60 {
            w.pools_turn(&cache);
            w.step += 1;
            let def = w.animals.defs[0].clone();
            came += w.animals.list.len();
            for a in std::mem::take(&mut w.animals.list) {
                crate::animal::pool::hide(&mut w.animals.pools[i], &a, &def);
            }
        }
        let (mean, var) = (all(&w).mean[crate::behaviour::HIDING_OUT], all(&w).var[crate::behaviour::HIDING_OUT]);
        assert!(came > 500, "{came} came out");
        assert!(mean.abs() < 0.1 && (var - 0.5).abs() < 0.1, "mean {mean}, var {var}");
    }

    #[test]
    fn a_copepod_on_the_glass_grazes_its_tile() {
        let mut w = crate::testutil::small_world(7);
        w.animals.list.clear();
        let (fx, fy) = crate::animal::senses::tests::open_front_cell(&w);
        let slot = crate::animal::senses::glass_slot(&w, fx, fy).unwrap();
        let cache = crate::animal::senses::tests::loose_cache(&w);
        let rich = 10.0 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        crate::animal::senses::tests::put_phototroph_film(&mut w, slot, rich);
        let mut a = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (a.layer, a.on_glass, a.on_surface) = (crate::animal::Layer3::Front, true, true);
        a.dials.0[crate::animal::rule::DIAL_NIGHT_LIGHT] = 0.0; // by day: it holds on and grazes
        w.animals.list.push(a);
        let film = |w: &World| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>();
        let before = (film(&w), w.inventory());
        while w.step % COR_EVERY != 2 {
            w.step += 1;
        }
        w.swarm_turn(&cache, 1.0);
        assert!(film(&w) < before.0, "the glass film was eaten: {} against {}", film(&w), before.0);
        assert!(w.drift_since(before.1) < 1e-12, "drift {}", w.drift_since(before.1));
    }

    #[test]
    fn a_copepod_on_the_glass_does_not_hide() {
        let (mut w, cache, _) = pool_world(3, false, 10.0);
        w.animals.list.clear();
        w.animals.defs[0].pool.as_mut().unwrap().hide_per_day = 1.0e6;
        let (fx, fy) = crate::animal::senses::tests::open_front_cell(&w);
        let mut a = crate::animal::tests::animal(7_777, fx as f32 + 0.5, fy as f32 + 0.5);
        (a.layer, a.on_glass, a.on_surface) = (crate::animal::Layer3::Front, true, true);
        w.animals.list.push(a);
        set_night_light(&mut w, 0.0);
        w.pools_turn(&cache);
        assert!(w.animals.list.iter().any(|a| a.id == 7_777 && a.on_glass), "still on the pane");
    }

    #[test]
    fn thin_pools_come_out_and_breed() {
        // worms spread at a fifth of a head per site: none holds a whole one, yet they come out,
        // gathered from their neighbours (owner, 2026-12-11)
        let mut w = crate::testutil::small_world(3);
        let cache = Box::new(w.build_cache());
        w.sync_pools(&cache);
        w.animals.list.clear();
        let sp = w.animals.defs.iter().position(|d| d.name == "capitella").unwrap() as u16;
        let def = w.animals.defs[sp as usize].clone();
        w.animals.defs[sp as usize].pool.as_mut().unwrap().emerge_per_day = 1.0e4;
        let c = 0.2 * def.body.c_adult;
        for p in w.animals.pools.iter_mut().filter(|p| p.species == sp) {
            p.young = crate::animal::pool::Heads::default();
            p.adult = crate::animal::pool::Heads { n: 0.2, c, reserve: def.body.reserve_max * c, harm: 0.0 };
        }
        set_night_light(&mut w, 0.0);
        let before = w.inventory();
        let heads = w.animals.heads_of(sp);
        let (born, died) = (w.animals.today.born, w.animals.today.died);
        w.pools_turn(&cache);
        let out = w.animals.list.iter().filter(|a| a.species == sp).count();
        assert!(out > 0, "no worm came out");
        let change = (w.animals.today.born - born) as f64 - (w.animals.today.died - died) as f64;
        assert!((w.animals.heads_of(sp) - heads - change).abs() < 2.0, "{} against {heads} and {change}", w.animals.heads_of(sp));
        assert!(w.drift_since(before) < 1e-12, "drift {}", w.drift_since(before));
    }

    #[test]
    fn births_in_the_rock_count_for_each_species() {
        // far less than one birth a step and species, which rounding each step would lose
        let mut w = crate::testutil::small_world(3);
        let cache = Box::new(w.build_cache());
        w.sync_pools(&cache);
        w.animals.list.clear();
        for (sp, n) in [("tisbe", 20.0), ("elasmopus", 20.0)] {
            let sp = w.animals.defs.iter().position(|d| d.name == sp).unwrap();
            let body = w.animals.defs[sp].body.clone();
            let p = w.animals.pools.iter_mut().find(|p| usize::from(p.species) == sp).unwrap();
            let c = n * body.c_adult;
            p.adult = crate::animal::pool::Heads { n, c, reserve: body.reserve_max * c, harm: 0.0 };
            w.animals.defs[sp].body.brood_days = 1.0;
        }
        for _ in 0..200 {
            w.pools_turn(&cache);
            w.step += 1;
        }
        let born: Vec<_> = ["tisbe", "elasmopus"].iter().map(|n| w.animals.today_by_species[w.animals.defs.iter().position(|d| d.name == *n).unwrap()].born).collect();
        assert!(born.iter().all(|&b| (1..60).contains(&b)), "{born:?}"); // well under a third a step
        assert_eq!(w.animals.today.born, w.animals.today_by_species.iter().map(|d| d.born).sum::<u64>());
    }

    #[test]
    fn pools_release_their_share_while_they_crawl() {
        // crawling spreads the heads over many pools; together they still release at
        // emerge_per_day, though no pool holds enough to make a whole animal of its own share
        // in these steps
        let (mut w, cache, _) = pool_world(3, false, 0.0);
        w.animals.list.clear();
        let c = 1.0e4 * w.animals.defs[0].body.c_adult;
        for p in w.animals.pools.iter_mut() {
            if p.species == 0 && cache.pool_sites.iter().any(|s| s.slot == p.slot && !s.cells.is_empty()) {
                p.adult = crate::animal::pool::Heads { n: 1.0e4, c, reserve: 0.5 * c, harm: 0.0 };
            }
        }
        let dt = COR_EVERY as f64 * DT_S;
        let share = 1.0 - (-w.animals.defs[0].pool.as_ref().unwrap().emerge_per_day * dt / 86_400.0).exp();
        let mut want = 0.0;
        for _ in 0..12 {
            want += w.animals.heads_of(0) * share;
            w.pools_turn(&cache);
        }
        let spread = w.animals.pools.iter().filter(|p| p.heads() > 1.0).count();
        assert!(spread > 10, "crawled into {spread} pools");
        let out = w.animals.list.len() as f64;
        assert!((out - want).abs() <= 3.0 * want.sqrt() + 1.0, "{out} released, {want} expected");
    }

    #[test]
    fn at_night_more_come_out_and_none_hide() {
        let (mut w, cache, i) = pool_world(3, false, 1.0e6);
        w.animals.list.clear();
        w.animals.defs[0].pool.as_mut().unwrap().diffuse_per_day = 0.0;
        set_night_light(&mut w, 10.0);
        for _ in 0..6 {
            w.pools_turn(&cache);
        }
        let dt = COR_EVERY as f64 * DT_S;
        let pd = w.animals.defs[0].pool.clone().unwrap();
        assert!(pd.night_emerge > 1.0, "more come out at night");
        let want = 6.0 * 1.0e6 * (1.0 - (-pd.night_emerge * pd.emerge_per_day * dt / 86_400.0).exp());
        let out = w.animals.list.len() as f64;
        assert!((out - want).abs() <= 3.0 + 0.01 * want, "{out} released at night, {want} expected");
        let site = cache.pool_sites.iter().find(|s| s.slot == w.animals.pools[i].slot).unwrap();
        let (fx, fy) = site.cells[0];
        let template = crate::animal::tests::animal(0, fx as f32 + 0.5, fy as f32 + 0.5);
        w.animals.list = (0..2_000u64)
            .map(|id| crate::animal::Animal { id, on_surface: true, layer: site.layer, on_face: site.face, ..template.clone() })
            .collect();
        set_night_light(&mut w, 10.0);
        w.pools_turn(&cache);
        assert!(w.animals.list.len() >= 2_000, "nobody hides at night");
    }

    #[test]
    fn an_overgrown_pool_releases_nobody_and_still_lives() {
        let mut w = without_burrowers(animal_world(3, false));
        w.animals.list.clear();
        let cache0 = w.build_cache();
        w.sync_pools(&cache0);
        // a pool in a slot nothing can stand beside: the inside of a rock cell
        let inside = (0..w.grid.n_slots()).find(|&s| cache0.pool_sites.iter().all(|p| p.slot as usize != s)).unwrap();
        let def = w.animals.defs[0].clone();
        let mut p = crate::animal::pool::Pool::new(0, inside as u32, crate::animal::rule::starting_dials(&def.dials));
        p.adult = crate::animal::pool::Heads { n: 1.0e5, c: 1.0e5 * def.body.c_adult, reserve: 0.0, harm: 0.0 };
        w.animals.pools.push(p);
        w.animals.pools.sort_by_key(|p| (p.slot, p.species));
        let cache = w.build_cache();
        assert!(cache.pool_sites.iter().any(|s| s.slot as usize == inside && s.cells.is_empty()));
        let c0 = w.animals.pools.iter().find(|p| p.slot as usize == inside).unwrap().carbon();
        // (no crawling: its heads reach neighbours that release them, see the test after this)
        w.animals.defs[0].pool.as_mut().unwrap().diffuse_per_day = 0.0;
        for _ in 0..3 {
            w.pools_turn(&cache);
        }
        let p = w.animals.pools.iter().find(|p| p.slot as usize == inside).unwrap();
        assert!(w.animals.list.is_empty(), "nobody comes out");
        assert!(p.heads() > 0.0 && p.carbon() < c0, "it breathes");
    }

    #[test]
    fn an_overgrown_pool_still_crawls_to_its_neighbours() {
        let (mut w, cache, i) = pool_world(3, false, 1.0e5);
        w.animals.list.clear();
        let slot = w.animals.pools[i].slot;
        let site = cache.pool_sites.iter().find(|s| s.slot == slot).unwrap().clone();
        assert!(!site.face && site.layer == crate::animal::Layer3::Rock);
        // a coral covers every fine cell where an animal stood on the slot
        let grid = w.grid.clone();
        for &(fx, fy) in &site.cells {
            w.corals.occ[Layer::Rock as usize].set(&grid, fx as usize, fy as usize, 1);
        }
        let cache = w.build_cache();
        assert!(cache.pool_sites.iter().any(|s| s.slot == slot && s.cells.is_empty()), "overgrown");
        assert!(cache.pool_pairs.iter().any(|&(a, b)| a == slot || b == slot), "it keeps its neighbours");
        let before = w.animals.pools[i].heads();
        w.pools_turn(&cache);
        let p = w.animals.pools.iter().find(|p| p.slot == slot).unwrap();
        assert!(p.heads() < 0.9 * before, "heads crawl out: {} of {before}", p.heads());
    }

    #[test]
    fn pools_do_not_leave_with_water() {
        let (mut w, _cache, _) = pool_world(3, false, 1.0e5);
        let before = w.animals.pools.clone();
        w.apply(crate::equipment::Command::WaterChange { fraction: 0.5 }).unwrap();
        assert!(w.animals.pools == before);
    }

    #[test]
    fn the_books_close_with_pools() {
        let (mut w, _cache, _) = pool_world(3, true, 1.0e5);
        let start = w.inventory();
        for _ in 0..12 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
        w.check_finite().unwrap();
        w.animals.check().unwrap();
    }

    #[test]
    fn pools_are_the_same_on_one_and_four_threads() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let (mut w, _, _) = pool_world(4, true, 1.0e5);
                for _ in 0..12 {
                    w.step();
                }
                w
            })
        };
        assert!(run(1).to_bytes() == run(4).to_bytes());
    }

    #[test]
    fn same_seed_same_animals() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = animal_world(4, true);
                for _ in 0..60 {
                    w.step();
                }
                w
            })
        };
        let (one, four, again) = (run(1), run(4), run(4));
        assert_eq!(one.animals.list, four.animals.list);
        assert_eq!(four.animals.list, again.animals.list);
        assert!(one.to_bytes() == four.to_bytes());
    }

    #[test]
    fn grazers_have_no_crowding_death_anywhere() {
        use crate::strain::{Ability, Pigment};
        let w = crate::testutil::small_world(3);
        assert!(w.animals.pools.iter().all(|p| p.heads() == 0.0) && w.animals.foragers.is_empty(), "no worms, no walkers");
        let cache = w.build_cache();
        let surface: std::collections::BTreeSet<usize> = cache.surface.iter().map(|(s, _)| *s).collect();
        let inside = (0..w.glass_base()).find(|&s| w.is_inside(s)).unwrap();
        let deep = (0..w.glass_base()).find(|&s| !surface.contains(&s) && !w.is_inside(s)).unwrap();
        let face = *surface.iter().next().unwrap();
        let glass = w.glass_base() + first_open_tile(&w);
        let graze = Ability::Graze.bit();
        let mut x = [0.0f32; crate::net::N_OUT];
        x[Ability::Graze as usize] = 1.0;
        let mut conc = [0.0; N_FIELDS];
        conc[Field::O2 as usize] = 0.2;
        for slot in [inside, deep, face, glass] {
            let env = w.film_env(&cache, slot, conc, 0.0);
            let lysis = |c: f64| crate::metabolism::budget(graze, Pigment::None, &x, c, &env, 1.0, &w.params).lysed_c / c;
            let (sparse, dense) = (lysis(1e-9), lysis(1e-6));
            assert!(sparse > 0.0);
            assert!((dense / sparse - 1.0).abs() < 1e-9, "slot {slot}: {dense} per mol C dense against {sparse} sparse");
        }
    }

    /// The organic carbon of `w`: its dead material and its animals.
    fn organic_c(w: &World) -> f64 {
        w.pore.f[Field::PomC as usize].iter().sum::<f64>()
            + w.animals.carbon_by_species().iter().sum::<f64>()
            + w.animals.water.cohorts.iter().map(|c| c.carbon()).sum::<f64>()
    }

    /// The small world of `seed` as `testutil::small_world` makes it, but without the young
    /// trochus its live rock may bring.
    fn small_world_without_rock_trochus(seed: u64) -> World {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
        let mut w = World::unseeded(cfg, &Rockwork::for_length(75), crate::testutil::no_copepods(), 0).unwrap();
        w.seed_swarms();
        w
    }

    /// The small tank of `seed` with the pair of crabs its rock brings.
    fn with_a_pair(seed: u64) -> World {
        let mut w = crate::testutil::small_world(seed);
        w.animals.foragers.clear();
        assert!(w.seed_rock_crabs());
        w
    }

    #[test]
    fn live_rock_brings_a_pair() {
        for seed in 1..=5 {
            let w = with_a_pair(seed);
            let [a, b] = &w.animals.foragers[..] else { panic!("two crabs") };
            assert_eq!((a.a.female, b.a.female), (true, false));
            let (ca, cb) = (a.crab.as_ref().unwrap(), b.crab.as_ref().unwrap());
            assert!(ca.hidden && cb.hidden && ca.home.is_some() && ca.home != cb.home, "seed {seed}");
            assert!(ca.moult_s != cb.moult_s && a.a.id != b.a.id);
            for f in [a, b] {
                assert!(crate::animal::crab_life::is_adult(&w.animals.defs[5], &f.a));
                assert!(f.crab.as_ref().unwrap().check(w.animals.defs[5].diet.foods.len()).is_ok());
            }
        }
        // as `create` makes a tank, whose rock may also bring a trochus
        let w = crate::testutil::small_world_with_copepods(3);
        assert_eq!(w.animals.foragers.iter().filter(|f| f.crab.is_some()).count(), 2);
        assert!(crate::testutil::small_world(3).animals.foragers.iter().all(|f| f.crab.is_none()));
    }

    #[test]
    fn the_pair_is_paid_or_imported() {
        for dead in [0.0, 1.0e-3, 10.0] {
            let mut w = crate::testutil::small_world(3);
            w.animals.foragers.clear();
            let slots = w.pore.f[Field::PomC as usize].len();
            for (f, ratio) in [
                (Field::PomC, 1.0),
                (Field::PomN, crate::inventory::BIOMASS_N_PER_C),
                (Field::PomP, crate::inventory::BIOMASS_P_PER_C),
            ] {
                w.pore.f[f as usize].fill(dead * ratio / slots as f64);
            }
            let (before, imported) = (w.inventory(), w.ledger.imported.c);
            assert!(w.seed_rock_crabs());
            assert!(w.drift_since(before) < 1e-12, "{dead}: {}", w.drift_since(before));
            let left: f64 = w.pore.f[Field::PomC as usize].iter().sum();
            let crabs: f64 = w.animals.foragers.iter().map(|f| f.a.carbon()).sum();
            let shells: f64 = w.animals.foragers.iter().map(|f| f.shell_mol).sum();
            let (paid, bought) = (dead - left, w.ledger.imported.c - imported - shells);
            assert!((paid + bought - crabs).abs() < 1e-12, "{dead}: {paid} {bought} {crabs}");
            assert!(paid <= 0.5 * dead + 1e-12);
            assert!((bought > 1e-9) == (dead < 1.0), "{dead}: {bought}");
        }
    }

    #[test]
    fn no_room_no_crabs() {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        w.params.animal.max_foragers = 1;
        let before = w.clone();
        assert!(!w.seed_rock_crabs());
        assert!(w.to_bytes() == before.to_bytes(), "nothing changed");
    }

    #[test]
    fn the_same_seed_brings_the_same_pair() {
        assert!(with_a_pair(3).animals == with_a_pair(3).animals);
        assert!(with_a_pair(3).animals.foragers[0].crab != with_a_pair(4).animals.foragers[0].crab);
    }

    /// The trochus's species index and its rock chance.
    fn trochus_chance() -> (usize, f64) {
        let defs = crate::animal::species::built_in_animals();
        let sp = defs.iter().position(|d| d.name == "trochus").unwrap();
        (sp, defs[sp].forager.as_ref().unwrap().rock_chance)
    }

    use crate::animal::species::AnimalPlan;
    use crate::coral::controller::CoralBehaviour;
    use crate::coral::{FREE, SOFT};

    /// The polyp species of the built-in animals, its tissue's species index and its
    /// `[anemone]` numbers.
    fn aiptasia(w: &World) -> (u16, usize, crate::coral::species::Anemone) {
        let sp = w.animals.defs.iter().position(|d| d.plan == AnimalPlan::Polyp).unwrap() as u16;
        let tissue = w.animals.defs[sp as usize].tissue.clone().unwrap();
        let csp = w.corals.species.iter().position(|d| d.name == tissue).unwrap();
        (sp, csp, w.corals.species[csp].anemone.clone().unwrap())
    }

    /// A fine cell of the rock layer on top of rock with free water above for a whole adult
    /// polyp (foot, column and crown).
    fn rock_top(w: &World) -> (usize, usize) {
        let fine = w.fine(Layer::Rock);
        w.rock_sites()
            .into_iter()
            .find(|&(x, y)| {
                x >= 3 && x + 3 < fine.occ.w && y > 10 && fine.is_rock(x, y + 1)
                    && (0..9).all(|k| (x - 2..=x + 2).all(|xx| fine.is_water(xx, y - k) && fine.occ.get(xx, y - k) == FREE))
            })
            .unwrap()
    }

    /// The small world with one adult polyp on a rock top, half the adult's tissue.
    fn with_one_polyp() -> (World, u64) {
        let mut w = new_world(5);
        let (sp, _, an) = aiptasia(&w);
        let dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        let foot = rock_top(&w);
        let tissue = 0.5 * an.adult_at_c;
        let id = w
            .new_polyp(sp, Layer::Rock, foot, 0.0, 0.8 * tissue, 0.2 * tissue, 0.1 * tissue, dials, crate::animal::polyp::STAGE_ADULT)
            .unwrap();
        (w, id)
    }

    #[test]
    fn a_new_polyp_is_one_colony_and_one_animal() {
        let w0 = new_world(5);
        let (sp, csp, an) = aiptasia(&w0);
        let animals_before = w0.animals.elements();
        let (w, id) = with_one_polyp();
        assert_eq!(w.animals.polyps.len(), 1);
        let p = &w.animals.polyps[0];
        assert_eq!((p.id, p.species, p.layer, p.stage, p.adrift), (id, sp, Layer::Rock, 2, false));
        let anemones: Vec<&Colony> = w.corals.colonies.iter().filter(|c| w.corals.is_anemone(c)).collect();
        assert_eq!(anemones.len(), 1);
        let c = anemones[0];
        assert_eq!((c.id, c.species as usize, c.alive), (p.colony, csp, true));
        assert_eq!(w.polyp_of_colony(c.id), Some(0));
        assert_eq!(w.polyp_of_colony(c.id + 1), None);
        assert_eq!(p.foot, (c.cells[0].x, c.cells[0].y));
        assert_eq!(c.behaviour, CoralBehaviour::Polyp(crate::animal::polyp::CLOSED));
        assert_eq!(p.state.out, crate::animal::polyp::CLOSED);
        // its body is the tissue's shape, standing up from the foot, and holds what was given
        let tissue = 0.5 * an.adult_at_c;
        let sp_def = &w.corals.species[csp];
        assert_eq!(c.cells.len(), crate::coral::anemone::cells_for(tissue, sp_def));
        assert!(c.cells.iter().enumerate().take(7).all(|(k, cell)| (cell.x, cell.y) == (p.foot.0, p.foot.1 - k as u16)));
        let host: f64 = c.cells.iter().map(|k| k.host_c).sum();
        let sym: f64 = c.cells.iter().map(|k| k.sym_c).sum();
        assert!((host / (0.8 * tissue) - 1.0).abs() < 1e-12 && (sym / (0.2 * tissue) - 1.0).abs() < 1e-12);
        assert_eq!(c.reserve_c, 0.1 * tissue);
        assert_eq!(c.depth_m, crate::coral::anemone::depth_m(sp_def));
        for k in &c.cells {
            assert_eq!(w.corals.occ[0].get(k.x as usize, k.y as usize), SOFT);
        }
        // the polyp holds nothing: the animals' matter is what it was
        assert_eq!(w.animals.elements(), animals_before);
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // a foot that cannot be held makes nothing
        let mut w2 = w.clone();
        let dials = w.animals.polyps[0].dials;
        let taken = (c.cells[1].x as usize, c.cells[1].y as usize);
        assert!(w2.new_polyp(sp, Layer::Rock, taken, 0.0, 1e-6, 1e-7, 0.0, dials, 0).is_err());
        assert!(w2.new_polyp(0, Layer::Rock, rock_top(&w), 0.0, 1e-6, 1e-7, 0.0, dials, 0).is_err(), "tisbe is no polyp");
        assert_eq!((&w2.corals, &w2.animals), (&w.corals, &w.animals));
    }

    #[test]
    fn check_names_an_orphan_polyp() {
        let (w, id) = with_one_polyp();
        let colony = w.animals.polyps[0].colony;
        // the colony taken away by hand, its cells freed
        let mut orphan = w.clone();
        let i = orphan.corals.colonies.iter().position(|c| c.id == colony).unwrap();
        let gone = orphan.corals.colonies.remove(i);
        for k in &gone.cells {
            orphan.corals.occ[0].set(&orphan.grid, k.x as usize, k.y as usize, FREE);
        }
        let e = orphan.check_shape().unwrap_err();
        assert!(e.contains(&format!("polyp {id}")), "{e}");
        // the colony without its polyp
        let mut lone = w.clone();
        lone.animals.polyps.clear();
        let e = lone.check_shape().unwrap_err();
        assert!(e.contains(&format!("colony {colony}")) && e.contains("polyp"), "{e}");
        // two polyps of one colony
        let mut twice = w.clone();
        let mut second = twice.animals.polyps[0].clone();
        second.id = twice.animals.next_id;
        twice.animals.next_id += 1;
        twice.animals.polyps.push(second);
        assert!(twice.check_shape().unwrap_err().contains(&format!("colony {colony}")));
        // a foot that is not the colony's first cell
        let mut astray = w.clone();
        astray.animals.polyps[0].foot.1 -= 1;
        let e = astray.check_shape().unwrap_err();
        assert!(e.contains(&format!("polyp {id}")) && e.contains("foot"), "{e}");
        // a polyp that says it is adrift while its colony stands
        let mut adrift = w.clone();
        adrift.animals.polyps[0].adrift = true;
        assert!(adrift.check_shape().unwrap_err().contains(&format!("polyp {id}")));
    }

    #[test]
    fn only_an_anemone_colony_runs_on_its_polyp() {
        let (w, _) = with_one_polyp();
        let i = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
        // an anemone colony with dials of its own
        let mut own = w.clone();
        let dials = crate::behaviour::starting_dials(&own.corals.species[0].dials);
        own.corals.colonies[i].behaviour = CoralBehaviour::Rule(dials);
        let e = own.check_shape().unwrap_err();
        assert!(e.contains("polyp"), "{e}");
        // a coral that runs on a polyp's outputs
        let mut coral = w.clone();
        coral.corals.colonies[i].species = 0;
        let e = coral.corals.check([&coral.grid, &coral.front]).unwrap_err();
        assert!(e.contains("polyp"), "{e}");
    }

    /// Lets every polyp decide now (`polyps_turn`), with the cache a step would have.
    fn decide_polyps(w: &mut World) {
        let cache = match w.cache.take() {
            Some(c) => c,
            None => Box::new(w.build_cache()),
        };
        w.polyps_turn(&cache);
        w.cache = Some(cache);
    }

    /// The small world with a frag of the coral species `name` on the rock and, as near it as
    /// one can stand, an adult polyp (half the adult's tissue, as `with_one_polyp`) that
    /// reaches it, its cells all out. Returns the world and the indices of the polyp's colony
    /// and of the frag in `corals.colonies`.
    fn polyp_beside(name: &str) -> (World, usize, usize) {
        let mut w = new_world(5);
        let (sp, _, an) = aiptasia(&w);
        let other = w.corals.species.iter().position(|d| d.name == name).unwrap();
        let (x, y) = crate::testutil::frag_site(&w, other, Layer::Rock, 0, 0);
        w.add_frag(other, 0, Layer::Rock, x, y).unwrap();
        let vi = w.corals.colonies.len() - 1;
        let frag: Vec<(i64, i64)> = w.corals.colonies[vi].cells.iter().map(|k| (k.x as i64, k.y as i64)).collect();
        let dist = |(fx, fy): (usize, usize)| {
            frag.iter().map(|&(x, y)| (x - fx as i64).pow(2) + (y - fy as i64).pow(2)).min().unwrap()
        };
        let fine = w.fine(Layer::Rock);
        let mut feet: Vec<(usize, usize)> = w
            .rock_sites()
            .into_iter()
            .filter(|&(x, y)| fine.is_rock(x, y + 1) && fine.occ.get(x, y) == FREE)
            .collect();
        feet.sort_by_key(|&f| (dist(f), f));
        let dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        let tissue = 0.5 * an.adult_at_c;
        for foot in feet.into_iter().take(40) {
            let mut t = w.clone();
            let made = t.new_polyp(
                sp, Layer::Rock, foot, 0.0, 0.8 * tissue, 0.2 * tissue, 0.1 * tissue, dials,
                crate::animal::polyp::STAGE_ADULT,
            );
            if made.is_err() {
                continue;
            }
            let pi = t.corals.colonies.len() - 1;
            if t.corals.contacts().iter().any(|c| c.attacker.0 as usize == pi && c.victim.0 as usize == vi) {
                for k in &mut t.corals.colonies[pi].cells {
                    k.ext = 1.0;
                }
                t.cache = None;
                t.check_shape().unwrap();
                return (t, pi, vi);
            }
        }
        panic!("no foot near the {name} reaches it");
    }

    /// Zeroes the attack of colony `colony`'s patches.
    fn no_attack_of(s: &mut Sensed, colony: usize) {
        for expr in &mut s.exprs[colony] {
            expr[COUT_ATTACK] = 0.0;
        }
    }

    #[test]
    fn a_polyp_beside_montipora_stings_it_and_is_not_stung_back() {
        let (mut w, pi, vi) = polyp_beside("montipora_capricornis");
        assert_eq!(w.corals.species[w.corals.colonies[vi].species as usize].plan, crate::coral::BodyPlan::StonyPlating);
        w.step = 2; // the first coral step of a tank hour: the attacks are reported
        decide_polyps(&mut w);
        assert_eq!(w.animals.polyps[0].state.out[COUT_ATTACK], 1.0, "a coral in reach and open: it stings");
        assert_eq!(w.corals.colonies[pi].behaviour, CoralBehaviour::Polyp(w.animals.polyps[0].state.out));
        // the Montipora has no reach (no sweepers): no patch of it reaches the polyp
        assert!(w.corals.contacts().iter().all(|c| c.victim.0 as usize != pi && c.attacker.0 as usize != vi));
        let mut calm = w.clone();
        let start = w.inventory();
        coral_step_with(&mut calm, |s| no_attack_of(s, pi));
        coral_step_now(&mut w);
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
        let stung: std::collections::BTreeSet<usize> =
            w.corals.contacts().iter().filter(|c| c.attacker.0 as usize == pi).map(|c| c.victim.1 as usize).collect();
        assert!(!stung.is_empty());
        for (k, (cell, was)) in w.corals.colonies[vi].cells.iter().zip(&calm.corals.colonies[vi].cells).enumerate() {
            if stung.contains(&k) && was.host_c > 0.0 {
                assert!(cell.host_c < was.host_c, "Montipora cell {k} in reach lost tissue");
            } else {
                assert_eq!(cell.host_c, was.host_c, "cell {k} out of reach");
            }
        }
        // the polyp's tissue is as without its sting: nothing stung it
        assert_eq!(w.corals.colonies[pi].cells, calm.corals.colonies[pi].cells);
        let (pid, vid) = (w.corals.colonies[pi].id, w.corals.colonies[vi].id);
        let attacks: Vec<(u32, u32)> = w
            .events
            .iter()
            .filter_map(|e| match e {
                Event::CoralAttacked { attacker, victim, .. } => Some((*attacker, *victim)),
                _ => None,
            })
            .collect();
        assert_eq!(attacks, [(pid, vid)]);
    }

    #[test]
    fn a_polyp_beside_xenia_takes_its_tissue() {
        let (mut w, pi, vi) = polyp_beside("pulsing_xenia");
        decide_polyps(&mut w);
        let mut calm = w.clone();
        let start = w.inventory();
        let mut areas = Vec::new();
        coral_step_with(&mut calm, |s| no_attack_of(s, pi));
        coral_step_with(&mut w, |s| areas = s.envs[pi].iter().map(|e| e.area_m2).collect());
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
        // the xenia in reach lost tissue, and it is particles in the open water
        let lost: f64 = w.corals.colonies[vi]
            .cells
            .iter()
            .zip(&calm.corals.colonies[vi].cells)
            .map(|(cell, was)| (was.host_c - cell.host_c) + (was.sym_c - cell.sym_c))
            .sum();
        assert!(lost > 0.0);
        let pom = Field::PomC as usize;
        let gained = w.pool[pom] - calm.pool[pom];
        assert!((gained / lost - 1.0).abs() < 1e-6, "{gained} vs {lost}");
        // the polyp paid `attack_cost` on every patch with the xenia in reach, out of its reserve
        let b = &w.corals.species[w.corals.colonies[pi].species as usize].body;
        let mut attackers: Vec<usize> = w
            .corals
            .contacts()
            .iter()
            .filter(|c| c.attacker.0 as usize == pi && areas[c.attacker.1 as usize] > 0.0)
            .map(|c| c.attacker.1 as usize)
            .collect();
        attackers.dedup();
        let cost: f64 = attackers.iter().map(|&k| b.attack_cost * areas[k] * (COR_EVERY as f64 * DT_S)).sum();
        let paid = calm.corals.colonies[pi].reserve_c - w.corals.colonies[pi].reserve_c;
        assert!(cost > 0.0 && (paid / cost - 1.0).abs() < 1e-6, "{paid} vs {cost}");
        assert_eq!(w.corals.colonies[pi].cells, calm.corals.colonies[pi].cells, "it gains no tissue by it");
    }

    #[test]
    fn a_polyp_catches_a_copepod_with_closed_books() {
        let (mut w, _) = with_one_polyp();
        let ci = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
        for k in &mut w.corals.colonies[ci].cells {
            k.ext = 1.0;
        }
        // a copepod in its crown cell, and a catch that cannot miss
        let crown = w.corals.colonies[ci].cells.last().unwrap().clone();
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        w.animals.list.push(crate::animal::tests::animal(id, crown.x as f32 + 0.5, crown.y as f32 + 0.5));
        let csp = w.corals.colonies[ci].species as usize;
        w.corals.species[csp].body.catch_copepods = 1e3;
        w.cache = None;
        decide_polyps(&mut w);
        let copepod_c = w.animals.list[0].carbon();
        // what the colony is given to eat
        let mut caught = w.clone();
        let cache = caught.cache.take().unwrap();
        let sensed = caught.sense(&cache, cache.vol.pool_m3, None).unwrap();
        let prey = caught.catch_animals(&[ci], &sensed.envs, COR_EVERY as f64 * DT_S);
        assert!(caught.animals.list.is_empty(), "the copepod leaves the list");
        assert_eq!(prey[0].iter().map(|p| p.1).sum::<f64>(), copepod_c);
        // and in a whole coral step, the books close
        let start = w.inventory();
        coral_step_now(&mut w);
        assert!(w.animals.list.is_empty());
        assert_eq!(w.animals.today.caught_c, copepod_c);
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
    }

    /// `with_one_polyp`, its cells all out, starved (so its rule opens it fully in the dark)
    /// and its rule asked once; and an animal of species `name` in the water beside its column.
    fn polyp_with_neighbour(name: &str) -> (World, usize) {
        let (mut w, _) = with_one_polyp();
        let ci = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
        w.corals.colonies[ci].reserve_c = 0.0;
        for k in &mut w.corals.colonies[ci].cells {
            k.ext = 1.0;
        }
        decide_polyps(&mut w);
        assert_eq!(w.animals.polyps[0].state.out[crate::coral::brain::COUT_EXTEND], 1.0);
        let foot = w.animals.polyps[0].foot;
        let sp = w.animals.defs.iter().position(|d| d.name == name).unwrap();
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        let mut a = crate::animal::tests::animal(id, foot.0 as f32 + 1.5, foot.1 as f32 - 1.5);
        a.species = sp as u16;
        a.c = w.animals.defs[sp].body.c_adult;
        a.reserve = 0.2 * a.c;
        a.dials = crate::behaviour::starting_dials(&w.animals.defs[sp].dials);
        w.animals.list.push(a);
        (w, ci)
    }

    #[test]
    fn an_amphipod_beside_it_closes_it_fast_and_it_reopens_slowly() {
        let (mut w, ci) = polyp_with_neighbour("elasmopus");
        let b = w.corals.species[w.corals.colonies[ci].species as usize].body.clone();
        let touch_ext = w.animals.polyps[0].dials.0[crate::animal::rule::AIP_TOUCH_EXT];
        // the step it is touched: every cell feels it and the rule closes the polyp
        w.step();
        let c = &w.corals.colonies[ci];
        assert!(c.cells.iter().all(|k| k.touch == 1.0), "{:?}", c.cells.iter().map(|k| k.touch).collect::<Vec<_>>());
        assert_eq!(w.animals.polyps[0].state.out[crate::coral::brain::COUT_EXTEND], touch_ext);
        assert_eq!(c.behaviour, CoralBehaviour::Polyp(w.animals.polyps[0].state.out));
        assert_eq!(w.animals.polyps[0].state.since_touch_s, 0.0);
        // the next step its cells draw in at the tissue's retract rate (seconds)
        w.step();
        let closed = (1.0 - (DT_S / b.retract_s) as f32).max(touch_ext);
        let exts: Vec<f32> = w.corals.colonies[ci].cells.iter().map(|k| k.ext).collect();
        assert!(exts.iter().all(|&e| e == closed), "{exts:?} vs {closed}");
        // the amphipod gone, it opens at most at the tissue's extend rate (tens of minutes)
        w.animals.list.clear();
        let n = 3;
        for _ in 0..n {
            w.step();
        }
        let most = closed + n as f32 * (DT_S / b.extend_s) as f32;
        let exts: Vec<f32> = w.corals.colonies[ci].cells.iter().map(|k| k.ext).collect();
        assert!(exts.iter().all(|&e| e >= closed && e <= most + 1e-6), "{exts:?} vs {closed} to {most}");
        assert!(w.animals.polyps[0].state.since_touch_s > 0.0);
    }

    #[test]
    fn a_touched_polyp_reopens_after_about_a_quarter_hour() {
        let (mut w, _) = with_one_polyp();
        let ci = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
        decide_polyps(&mut w);
        let open = w.animals.polyps[0].state.out[crate::coral::brain::COUT_EXTEND];
        let touch_ext = w.animals.polyps[0].dials.0[crate::animal::rule::AIP_TOUCH_EXT];
        assert!(open > touch_ext);
        // touched once, fully, at full extension: it closes
        for k in &mut w.corals.colonies[ci].cells {
            (k.ext, k.touch) = (open, 1.0);
        }
        decide_polyps(&mut w);
        let b = w.corals.species[w.corals.colonies[ci].species as usize].body.clone();
        let (fade_s, close_at) = (w.params.coral.touch_fade_s, w.params.coral.touch_close_at);
        let ends = ((1.0 / close_at).ln() * fade_s / DT_S).ceil() as usize;
        assert!((85..=95).contains(&ends), "about 15 min: {ends} steps");
        // the step's two parts, step by step: the corals' sense (the touch fades, the cells
        // follow the last outputs), then the polyp's rule
        let cache = w.build_cache();
        let mut reopened = None;
        for n in 1..=120usize {
            w.sense(&cache, cache.vol.pool_m3, None).unwrap();
            decide_polyps(&mut w);
            let out = w.animals.polyps[0].state.out[crate::coral::brain::COUT_EXTEND];
            let exts: Vec<f32> = w.corals.colonies[ci].cells.iter().map(|k| k.ext).collect();
            if n == 60 {
                assert_eq!(out, touch_ext, "still closed at 10 min");
                assert!(exts.iter().all(|&e| e == touch_ext), "{exts:?}");
            }
            if out > touch_ext && reopened.is_none() {
                reopened = Some(n);
            }
        }
        let reopened = reopened.expect("open again by 20 min");
        assert!(reopened.abs_diff(ends) <= 1, "reopened at step {reopened}, the touch ended at {ends}");
        // by 20 min the cells are rising at the tissue's extend rate
        let most = touch_ext + (120 - reopened) as f32 * (DT_S / b.extend_s) as f32;
        let exts: Vec<f32> = w.corals.colonies[ci].cells.iter().map(|k| k.ext).collect();
        assert!(exts.iter().all(|&e| e > touch_ext && e <= most + 1e-5), "{exts:?}, at most {most}");
    }

    #[test]
    fn a_copepod_beside_it_does_not_close_it() {
        let (mut w, ci) = polyp_with_neighbour("tisbe");
        w.step();
        assert!(w.corals.colonies[ci].cells.iter().all(|k| k.touch == 0.0));
        assert_eq!(w.animals.polyps[0].state.out[crate::coral::brain::COUT_EXTEND], 1.0);
    }

    use crate::animal::polyp::{STAGE_ADULT, STAGE_PIECE, STAGE_YOUNG};
    use crate::animal::rule::{AIP_MOVE_PER_H, AIP_TEAR_PER_H};

    /// Sets dial `k` of every polyp to `v`.
    fn set_dial(w: &mut World, k: usize, v: f32) {
        for p in &mut w.animals.polyps {
            p.dials.0[k] = v;
        }
    }

    /// The index in `corals.colonies` of polyp `i`'s colony.
    fn colony_of(w: &World, i: usize) -> usize {
        let id = w.animals.polyps[i].colony;
        w.corals.colonies.iter().position(|c| c.id == id).unwrap()
    }

    /// A colony's host tissue, symbionts and reserve, mol C.
    fn matter(c: &Colony) -> (f64, f64, f64) {
        (c.cells.iter().map(|k| k.host_c).sum(), c.cells.iter().map(|k| k.sym_c).sum(), c.reserve_c)
    }

    /// Polyp `i`'s foot.
    fn foot_of(w: &World, i: usize) -> (usize, usize) {
        let f = w.animals.polyps[i].foot;
        (f.0 as usize, f.1 as usize)
    }

    /// The free feet on the rock one cell from `foot` along the surface, in the rock layer.
    fn feet_beside(w: &World, foot: (usize, usize)) -> Vec<((usize, usize), f32, usize)> {
        crate::coral::soft::feet_along_surface(&w.corals.occ[0], &w.grid, None, foot, 1)
    }

    /// The anemone's `[anemone]` numbers of the tank, to change.
    fn anemone_mut(w: &mut World) -> &mut crate::coral::species::Anemone {
        let csp = aiptasia(w).1;
        w.corals.species[csp].anemone.as_mut().unwrap()
    }

    /// What `exported` gained since `before`: (C, N, P, O).
    fn exported_since(w: &World, before: Elements) -> (f64, f64, f64, f64) {
        let e = w.ledger.exported;
        (e.c - before.c, e.n - before.n, e.p - before.p, e.o - before.o)
    }

    /// Lets polyp 0 go of the rock in its hour: its tissue lets go once a day, and the step is
    /// one whose draw lets it go then (`coral::drift::lets_go`).
    fn let_go_now(w: &mut World) {
        anemone_mut(w).let_go_per_day = 1.0;
        let colony = w.animals.polyps[0].colony;
        w.step = (w.step..).find(|&s| crate::coral::drift::lets_go(1.0, w.cfg.seed, colony, s)).unwrap();
        assert!(w.polyps_hour());
        anemone_mut(w).let_go_per_day = 0.0;
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1e-30)
    }

    #[test]
    fn a_tank_with_polyps_in_every_state_reads_back_the_same() {
        let (mut w, _) = with_one_polyp();
        let (sp, _, an) = aiptasia(&w);
        // polyp 0 adrift
        let_go_now(&mut w);
        assert!(w.animals.polyps[0].adrift);
        // an adult that creeps and a fresh piece, on the first rock cells that hold them
        let dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        let t = an.adult_at_c;
        for stage in [STAGE_ADULT, STAGE_PIECE] {
            let tissue = if stage == STAGE_ADULT { t } else { an.piece_share * t };
            let made = w.rock_sites().into_iter().rev().find_map(|f| {
                let normal = crate::coral::soft::way_out(f.0 as i64, f.1 as i64, &w.corals.occ[0], &w.grid, None)?;
                w.new_polyp(sp, Layer::Rock, f, normal, 0.8 * tissue, 0.2 * tissue, 0.1 * tissue, dials.clone(), stage).ok()
            });
            assert!(made.is_some());
        }
        let creeper = w.animals.polyps.iter_mut().find(|p| p.stage == STAGE_ADULT && !p.adrift).unwrap();
        (creeper.state.creep_left, creeper.state.creep_dir) = (3.0, 1.0);
        assert_eq!(w.animals.polyps.len(), 3);
        w.check_shape().unwrap();
        let mut back = World::from_bytes(&w.to_bytes()).unwrap();
        back.check_shape().unwrap();
        assert!(back.animals.polyps == w.animals.polyps && back.corals == w.corals);
        assert!(back.to_bytes() == w.to_bytes(), "the worlds are equal");
        for _ in 0..20 {
            w.step();
            back.step();
        }
        assert!(back.to_bytes() == w.to_bytes(), "and go on the same");
    }

    #[test]
    fn a_still_polyp_tears_a_piece_beside_its_foot() {
        let (mut w, id) = with_one_polyp();
        set_dial(&mut w, AIP_MOVE_PER_H, 0.0);
        set_dial(&mut w, AIP_TEAR_PER_H, 1e3);
        let foot = foot_of(&w, 0);
        let beside = feet_beside(&w, foot)[0].0;
        let (start, born) = (w.inventory(), w.animals.today.born);
        assert!(w.polyps_hour());
        assert_eq!(w.animals.polyps.len(), 2);
        assert_eq!(foot_of(&w, 0), foot, "it did not move");
        let piece = w.animals.polyps[1].clone();
        assert_eq!((piece.stage, foot_of(&w, 1), piece.adrift), (STAGE_PIECE, beside, false));
        assert_eq!(w.corals.colonies[colony_of(&w, 1)].cells.len(), 1);
        assert_eq!(w.corals.colonies[colony_of(&w, 1)].parent, Some(w.animals.polyps[0].colony));
        assert_ne!(piece.dials, w.animals.polyps[0].dials, "its dials are the parent's, mutated");
        assert!(w.events.contains(&Event::PolypTorn { parent: id, piece: piece.id, step: w.step }));
        assert_eq!(w.animals.today.born, born + 1);
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
        // with every foot beside it taken, nothing is torn
        let (mut w, _) = with_one_polyp();
        set_dial(&mut w, AIP_MOVE_PER_H, 0.0);
        set_dial(&mut w, AIP_TEAR_PER_H, 1e3);
        let grid = w.grid.clone();
        for (cell, _, _) in feet_beside(&w, foot) {
            w.corals.occ[0].set(&grid, cell.0, cell.1, crate::coral::CORAL);
        }
        w.polyps_hour();
        assert_eq!(w.animals.polyps.len(), 1);
        assert!(!w.events.iter().any(|e| matches!(e, Event::PolypTorn { .. })));
    }

    #[test]
    fn only_adults_tear() {
        for (stage, tears) in [(STAGE_PIECE, false), (STAGE_YOUNG, false), (STAGE_ADULT, true)] {
            let (mut w, id) = with_one_polyp();
            w.animals.polyps[0].stage = stage;
            set_dial(&mut w, AIP_MOVE_PER_H, 0.0);
            set_dial(&mut w, AIP_TEAR_PER_H, 1e3);
            w.polyps_hour();
            assert_eq!(w.animals.polyps.len(), if tears { 2 } else { 1 }, "stage {stage}");
            let torn = w.events.iter().any(|e| matches!(e, Event::PolypTorn { parent, .. } if *parent == id));
            assert_eq!(torn, tears, "stage {stage}");
        }
    }

    #[test]
    fn a_creeping_polyp_moves_along_the_rock_away_from_the_light() {
        let mut w = new_world(5);
        w.shift_clock(12 * 3600);
        w.relight_now();
        let (sp, _, _) = aiptasia(&w);
        anemone_mut(&mut w).creep_cells_per_h = 1.0; // one cell this hour
        let an = aiptasia(&w).2;
        let mut dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        (dials.0[AIP_MOVE_PER_H], dials.0[AIP_TEAR_PER_H]) = (1e3, 0.0);
        let tissue = 0.5 * an.adult_at_c;
        // a foot on the rock with a foot beside it under less light
        let fine = w.fine(Layer::Rock);
        let sites: Vec<(usize, usize)> =
            w.rock_sites().into_iter().filter(|&(x, y)| fine.is_rock(x, y + 1) && fine.occ.get(x, y) == FREE).collect();
        let mut found = None;
        for foot in sites {
            let mut t = w.clone();
            if t.new_polyp(sp, Layer::Rock, foot, 0.0, 0.8 * tissue, 0.2 * tissue, 0.1 * tissue, dials, STAGE_ADULT).is_err() {
                continue;
            }
            let own = t.crown_light(Layer::Rock, foot, 0.0, &an);
            let lights: Vec<((usize, usize), f64)> =
                feet_beside(&t, foot).iter().map(|&(c, a, _)| (c, t.crown_light(Layer::Rock, c, a, &an))).collect();
            if own > 0.0 && lights.iter().any(|(_, l)| *l < own) {
                found = Some((t, foot, own, lights));
                break;
            }
        }
        let (mut w, foot, own, lights) = found.expect("a foot with a darker one beside it");
        let ci = colony_of(&w, 0);
        let (before, start) = (matter(&w.corals.colonies[ci]), w.inventory());
        assert!(w.polyps_hour());
        let p = &w.animals.polyps[0];
        let now = foot_of(&w, 0);
        assert_ne!(now, foot);
        let darkest = lights.iter().map(|(_, l)| *l).fold(f64::INFINITY, f64::min);
        let (_, l) = lights.iter().find(|(c, _)| *c == now).expect("one cell along the surface");
        assert!(*l < own && *l == darkest, "{l} against {own}");
        let way = crate::coral::soft::way_out(now.0 as i64, now.1 as i64, &w.corals.occ[0], &w.grid, None);
        assert_eq!(way, Some(p.normal), "a foot on the rock, standing out from it");
        assert!(p.state.creep_left > 0.0, "more to go in the next hours");
        let c = &w.corals.colonies[ci];
        assert_eq!((c.cells[0].x as usize, c.cells[0].y as usize), now);
        let after = matter(c);
        assert!(close(after.0, before.0) && close(after.1, before.1) && after.2 == before.2, "{before:?} {after:?}");
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_creep_stops_at_a_coral() {
        let (mut w, _) = with_one_polyp();
        set_dial(&mut w, AIP_MOVE_PER_H, 1e3);
        set_dial(&mut w, AIP_TEAR_PER_H, 0.0);
        let foot = foot_of(&w, 0);
        let grid = w.grid.clone();
        let beside = feet_beside(&w, foot);
        assert!(!beside.is_empty());
        for (cell, _, _) in &beside {
            w.corals.occ[0].set(&grid, cell.0, cell.1, crate::coral::CORAL);
        }
        let ci = colony_of(&w, 0);
        let cells = w.corals.colonies[ci].cells.clone();
        w.polyps_hour();
        assert_eq!(foot_of(&w, 0), foot, "it stays");
        assert_eq!(w.animals.polyps[0].state.creep_left, 0.0, "the creep ended");
        assert_eq!(w.corals.colonies[ci].cells, cells);
        // the way cleared, the next creep goes
        for (cell, _, _) in &beside {
            w.corals.occ[0].set(&grid, cell.0, cell.1, FREE);
        }
        w.check_shape().unwrap();
        w.step += GROW_EVERY;
        w.polyps_hour();
        assert_ne!(foot_of(&w, 0), foot);
        w.check_shape().unwrap();
    }

    #[test]
    fn a_torn_piece_takes_its_share_and_nothing_is_made() {
        let (mut w, _) = with_one_polyp();
        set_dial(&mut w, AIP_MOVE_PER_H, 0.0);
        set_dial(&mut w, AIP_TEAR_PER_H, 1e3);
        let share = aiptasia(&w).2.piece_share;
        let ci = colony_of(&w, 0);
        let (before, start) = (matter(&w.corals.colonies[ci]), w.inventory());
        w.polyps_hour();
        let parent = matter(&w.corals.colonies[ci]);
        let piece = matter(&w.corals.colonies[colony_of(&w, 1)]);
        for (b, p, q) in [(before.0, parent.0, piece.0), (before.1, parent.1, piece.1), (before.2, parent.2, piece.2)] {
            assert!(close(p + q, b), "{p} + {q} against {b}");
            assert!((q / b - share).abs() < 1e-12, "{} against {share}", q / b);
        }
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
    }

    #[test]
    fn a_piece_gets_tentacles_by_age_and_grows_adult_by_tissue() {
        let mut w = new_world(5);
        let (sp, _, an) = aiptasia(&w);
        anemone_mut(&mut w).let_go_per_day = 0.0;
        let mut dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        (dials.0[AIP_MOVE_PER_H], dials.0[AIP_TEAR_PER_H]) = (0.0, 0.0);
        let t = an.piece_share * an.adult_at_c;
        w.new_polyp(sp, Layer::Rock, rock_top(&w), 0.0, 0.8 * t, 0.2 * t, 0.1 * t, dials, STAGE_PIECE).unwrap();
        let young_s = an.young_at_days * 86_400.0;
        w.animals.polyps[0].age_s = young_s - 1.0;
        w.polyps_hour();
        assert_eq!(w.animals.polyps[0].stage, STAGE_PIECE);
        w.animals.polyps[0].age_s = young_s;
        w.polyps_hour();
        assert_eq!(w.animals.polyps[0].stage, STAGE_YOUNG, "tentacles by age, without growth");
        let ci = colony_of(&w, 0);
        assert_eq!(w.corals.colonies[ci].cells.len(), 1);
        // its tissue set across the adult's
        w.corals.colonies[ci].cells[0].host_c = an.adult_at_c;
        assert!(w.polyps_hour(), "reshaped");
        assert_eq!(w.animals.polyps[0].stage, STAGE_ADULT);
        let c = &w.corals.colonies[ci];
        assert_eq!(c.cells.len(), crate::coral::anemone::cells_for(c.tissue_c(), &w.corals.species[c.species as usize]));
        assert_eq!(c.cells.len(), 12);
        w.check_shape().unwrap();
        // the age is counted in the step
        let age = w.animals.polyps[0].age_s;
        w.step();
        assert_eq!(w.animals.polyps[0].age_s, age + DT_S);
    }

    #[test]
    fn a_dead_colony_takes_its_polyp_with_it() {
        let (mut w, id) = with_one_polyp();
        let ci = colony_of(&w, 0);
        w.corals.colonies[ci].reserve_c = 0.0;
        for k in &mut w.corals.colonies[ci].cells {
            k.host_c *= 1e-3;
        }
        let (start, died) = (w.inventory(), w.animals.today.died);
        assert!(coral_step_now(&mut w));
        assert!(!w.corals.colonies[ci].alive);
        assert!(w.animals.polyps.is_empty());
        assert!(w.events.contains(&Event::PolypDied { id, step: w.step }));
        assert_eq!(w.animals.today.died, died + 1);
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    /// A step at which removing polyp `id` of `w` draws regrowth (`regrow`) or not.
    fn removal_step(w: &World, id: u64, regrow: bool) -> u64 {
        let chance = aiptasia(w).2.regrow_chance;
        (0..10_000u64)
            .find(|&s| (crate::rng::Rng::new(w.cfg.seed ^ SALT_POLYP_REGROW, s, id).unit() < chance) == regrow)
            .unwrap()
    }

    #[test]
    fn removing_a_polyp_exports_it_or_leaves_a_regrowing_piece() {
        let (w0, id) = with_one_polyp();
        let share = aiptasia(&w0).2.piece_share;
        for regrow in [false, true] {
            let mut w = w0.clone();
            w.step = removal_step(&w, id, regrow);
            let ci = colony_of(&w, 0);
            let (held, (host, sym, reserve)) = (w.corals.colonies[ci].elements(), matter(&w.corals.colonies[ci]));
            let (foot, colony) = (foot_of(&w, 0), w.animals.polyps[0].colony);
            let (start, exported) = (w.inventory(), w.ledger.exported);
            w.apply(Command::RemoveAnimal { id }).unwrap();
            assert!(w.events.contains(&Event::AnimalRemoved { id, step: w.step }));
            assert!(!w.corals.colonies.iter().any(|c| c.id == colony));
            let out = exported_since(&w, exported);
            if regrow {
                assert_eq!(w.animals.polyps.len(), 1);
                let p = &w.animals.polyps[0];
                assert!(p.id != id && p.stage == STAGE_PIECE);
                assert_ne!(p.dials, w0.animals.polyps[0].dials, "its dials are the removed polyp's, mutated");
                assert_eq!(foot_of(&w, 0), foot, "at the foot");
                let piece = &w.corals.colonies[colony_of(&w, 0)];
                let (e, m) = (piece.elements(), matter(piece));
                assert!(close(out.0 + e.c, held.c) && close(out.1 + e.n, held.n) && close(out.2 + e.p, held.p));
                assert!(close(out.3 + e.o, held.o));
                assert!(close(m.0, share * host) && close(m.1, share * sym) && close(m.2, share * reserve));
            } else {
                assert!(w.animals.polyps.is_empty());
                assert!(!w.corals.colonies.iter().any(|c| w.corals.is_anemone(c)));
                assert!(close(out.0, held.c) && close(out.1, held.n) && close(out.2, held.p) && close(out.3, held.o));
            }
            w.check_shape().unwrap();
            assert!(w.drift_since(start) < 1e-12);
        }
        // a polyp's colony is not removed as a coral
        let mut w = w0.clone();
        let colony = w.animals.polyps[0].colony;
        assert!(w.apply(Command::RemoveCoral { id: colony }).is_err());
    }

    #[test]
    fn removing_an_adrift_polyp_takes_its_piece() {
        let (mut w, id) = with_one_polyp();
        let_go_now(&mut w);
        assert!(w.animals.polyps[0].adrift);
        assert_eq!(w.corals.adrift.len(), 1);
        let (piece, start, exported) = (w.corals.adrift[0].elements(), w.inventory(), w.ledger.exported);
        w.apply(Command::RemoveAnimal { id }).unwrap();
        assert!(w.animals.polyps.is_empty() && w.corals.adrift.is_empty());
        let out = exported_since(&w, exported);
        assert!(close(out.0, piece.c) && close(out.1, piece.n) && close(out.2, piece.p) && close(out.3, piece.o));
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn regrowth_on_a_taken_foot_leaves_nothing() {
        let (mut w, id) = with_one_polyp();
        let (sp, _, an) = aiptasia(&w);
        let foot = foot_of(&w, 0);
        // a second polyp, away from the first
        let fine = w.fine(Layer::Rock);
        let sites: Vec<(usize, usize)> = w
            .rock_sites()
            .into_iter()
            .filter(|&(x, y)| fine.is_rock(x, y + 1) && x.abs_diff(foot.0) > 8)
            .collect();
        let dials = w.animals.polyps[0].dials;
        let t = 0.1 * an.adult_at_c;
        let other = sites
            .into_iter()
            .find_map(|f| w.new_polyp(sp, Layer::Rock, f, 0.0, 0.8 * t, 0.2 * t, 0.0, dials, STAGE_ADULT).ok())
            .unwrap();
        // the foot the first polyp's piece would stay on is taken (by hand: the second's)
        w.animals.polyps[0].foot = w.animals.polyps[1].foot;
        w.step = removal_step(&w, id, true);
        let ci = colony_of(&w, 0);
        let (held, start, exported) = (w.corals.colonies[ci].elements(), w.inventory(), w.ledger.exported);
        w.apply(Command::RemoveAnimal { id }).unwrap();
        assert_eq!(w.animals.polyps.len(), 1);
        assert_eq!(w.animals.polyps[0].id, other);
        let out = exported_since(&w, exported);
        assert!(close(out.0, held.c) && close(out.1, held.n) && close(out.2, held.p) && close(out.3, held.o));
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_polyp_lets_go_drifts_and_settles_as_one_polyp() {
        let (mut w, id) = with_one_polyp();
        w.current = crate::current::Current::still(w.grid.w, w.grid.h);
        anemone_mut(&mut w).attach_per_hour = 1.0;
        let colony = w.animals.polyps[0].colony;
        let start = w.inventory();
        let_go_now(&mut w);
        assert!(w.animals.polyps[0].adrift);
        assert!(!w.corals.colonies.iter().any(|c| w.corals.is_anemone(c)), "its colony is a piece now");
        assert_eq!(w.corals.adrift.len(), 1);
        assert_eq!(w.corals.adrift[0].id, colony);
        assert!(w.events.contains(&Event::PieceLetGo { parent: colony, piece: colony, step: w.step }));
        w.check_shape().unwrap();
        for _ in 0..300 {
            w.step += 1;
            let from = w.events.len();
            for (layer, cells) in crate::coral::drift::drift_step(&mut w) {
                w.shape_changed(layer, &cells);
            }
            w.polyps_after_drift(from);
            if !w.animals.polyps[0].adrift {
                break;
            }
        }
        assert_eq!(w.animals.polyps.len(), 1);
        let p = &w.animals.polyps[0];
        assert!(!p.adrift && p.id == id);
        let anemones: Vec<&Colony> = w.corals.colonies.iter().filter(|c| w.corals.is_anemone(c)).collect();
        assert_eq!(anemones.len(), 1);
        assert_eq!(anemones[0].id, colony);
        assert_eq!((anemones[0].cells[0].x, anemones[0].cells[0].y), p.foot);
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn an_exported_polyp_piece_takes_its_polyp() {
        let (mut w, _) = with_one_polyp();
        w.current = crate::current::Current::still(w.grid.w, w.grid.h);
        anemone_mut(&mut w).attach_per_hour = 0.0;
        let_go_now(&mut w);
        let out = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap().clone();
        let piece = &mut w.corals.adrift[0];
        (piece.x, piece.y, piece.depth) = (out.x as f32 + 0.5, out.y as f32 + 0.5, 0.95);
        let (held, start, exported, gone) =
            (w.corals.adrift[0].elements(), w.inventory(), w.ledger.exported, w.animals.today.exported);
        let from = w.events.len();
        crate::coral::drift::drift_step(&mut w);
        w.polyps_after_drift(from);
        assert!(w.animals.polyps.is_empty() && w.corals.adrift.is_empty());
        assert_eq!(w.animals.today.exported, gone + 1);
        let e = exported_since(&w, exported);
        assert!(close(e.0, held.c) && close(e.1, held.n) && close(e.2, held.p) && close(e.3, held.o));
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    /// The small world with `n` polyps of a quarter of the adult's tissue on feet on top of
    /// rock, as close as they stand, their dials the starting ones with `move_per_h` and
    /// `tear_per_h` as given.
    fn packed_polyps(n: usize, move_per_h: f32, tear_per_h: f32) -> World {
        let mut w = new_world(5);
        let (sp, _, an) = aiptasia(&w);
        let mut dials = crate::behaviour::starting_dials(&w.animals.defs[sp as usize].dials);
        (dials.0[AIP_MOVE_PER_H], dials.0[AIP_TEAR_PER_H]) = (move_per_h, tear_per_h);
        let t = 0.25 * an.adult_at_c;
        let fine = w.fine(Layer::Rock);
        let feet: Vec<(usize, usize)> = w.rock_sites().into_iter().filter(|&(x, y)| fine.is_rock(x, y + 1)).collect();
        let mut made = 0;
        for foot in feet {
            if made == n {
                break;
            }
            if w.place_polyp(sp, Layer::Rock, foot, 0.0, 0.8 * t, 0.2 * t, 0.1 * t, dials, STAGE_ADULT).is_ok() {
                made += 1;
            }
        }
        assert_eq!(made, n);
        w.shape_changed(Layer::Rock, &[]);
        w
    }

    #[test]
    fn packed_polyps_neither_sting_nor_overlap() {
        let mut w = packed_polyps(50, 1e3, 0.0);
        w.check_shape().unwrap();
        let (start, feet) = (w.inventory(), (0..50).map(|i| foot_of(&w, i)).collect::<Vec<_>>());
        for _ in 0..10 {
            w.step();
        }
        assert!((0..50).any(|i| foot_of(&w, i) != feet[i]), "some crept");
        // every fine cell has at most one owner, every polyp its colony
        w.check_shape().unwrap();
        assert!(w.drift_since(start) < 1e-12);
        let anemones: std::collections::HashSet<u32> =
            w.corals.colonies.iter().filter(|c| w.corals.is_anemone(c)).map(|c| c.id).collect();
        assert_eq!(anemones.len(), 50);
        for e in &w.events {
            if let Event::CoralAttacked { attacker, victim, .. } = e {
                assert!(!(anemones.contains(attacker) && anemones.contains(victim)), "{e:?}");
            }
        }
    }

    #[test]
    fn polyps_repeat_on_one_and_four_threads() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = packed_polyps(8, 1e3, 1e3);
                for _ in 0..12 {
                    w.step();
                }
                w
            })
        };
        let (one, four) = (run(1), run(4));
        assert!(one.animals.polyps.len() > 8, "pieces were torn");
        assert!(one.to_bytes() == four.to_bytes());
    }

    #[test]
    fn live_rock_brings_a_young_trochus_for_some_seeds_only() {
        let (sp, chance) = trochus_chance();
        let with = (0..3000).filter(|&s| rock_brings_forager(s, sp, chance).is_some()).count();
        assert!((900..=1100).contains(&with), "about a third of 3000 seeds: {with}");
        assert!((0..100).all(|s| rock_brings_forager(s, sp, 0.0).is_none()), "never with chance 0");
        // a tank of a seed that draws no snail has none, one that draws one has exactly one
        let none = (0..).find(|&s| rock_brings_forager(s, sp, chance).is_none()).unwrap();
        assert!(crate::testutil::small_world(none).animals.foragers.is_empty());
        let (a, b) = (crate::testutil::new_small_world(4), crate::testutil::new_small_world(4));
        assert_eq!(a.animals.foragers, b.animals.foragers, "same seed, same rock");
    }

    #[test]
    fn the_rock_trochus_is_young_on_rock_and_paid_for_by_the_dead_material() {
        use crate::animal::Layer3;
        use crate::animal::senses::{Spot, fine_cell, where_is};
        let (sp, chance) = trochus_chance();
        let seed = (0..).find(|&s| rock_brings_forager(s, sp, chance).is_some()).unwrap();
        let w = crate::testutil::small_world(seed);
        assert_eq!(w.animals.foragers.len(), 1);
        let f = &w.animals.foragers[0];
        assert_eq!((f.a.stage, f.a.on_glass, f.a.layer), (0, false, Layer3::Rock));
        let (fx, fy) = fine_cell(&w, f.a.x, f.a.y);
        assert!(matches!(where_is(&w, Layer3::Rock, fx, fy), Spot::Surface { .. }));
        let def = &w.animals.defs[f.a.species as usize];
        assert_eq!(f.a.c, def.stages[0].c_share * def.body.c_adult * 0.5);
        assert_eq!(f.a.reserve, 0.0);
        assert_eq!(f.a.dials, crate::animal::rule::starting_dials(&def.dials));
        assert_eq!(f.state, crate::animal::rule::RuleState::default());
        assert_eq!(f.a.female, crate::animal::spawn::female_of(def, seed, f.a.id), "the sex its tank and id draw");
        // the organic load of a tank with the snail equals one made without it, same seed
        let without = small_world_without_rock_trochus(seed);
        assert!(without.animals.foragers.is_empty());
        assert!((organic_c(&w) / organic_c(&without) - 1.0).abs() < 1e-12);
        assert!(w.inventory().rel_diff(without.inventory()) < 1e-12);
        w.animals.check().unwrap();
    }

    /// The anemone numbers of the program's anemone species.
    fn anemone_numbers(w: &World) -> crate::coral::species::Anemone {
        w.corals.species.iter().find_map(|s| s.anemone.clone()).unwrap()
    }

    #[test]
    fn a_new_tank_brings_its_rock_polyps_on_lit_rock() {
        use crate::animal::Layer3;
        use crate::animal::senses::{Spot, where_is};
        let seed = 6;
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed };
        // (with no room for the rock's crabs, which are paid from its dead material)
        let mut params = crate::testutil::no_copepods();
        params.animal.max_foragers = 1;
        let w = World::create(cfg.clone(), params.clone(), 0).unwrap();
        let an = anemone_numbers(&w);
        // the same tank before its live rock's polyps were put in (the unit tests' small world)
        let before = crate::testutil::small_world(seed);
        assert!(before.animals.polyps.is_empty());
        let lit = before.lit_rock_sites();
        assert!(!lit.is_empty() && lit.len() <= before.rock_sites().len());
        let want = (an.rock_brings as usize).min(lit.len());
        assert!(want > 0);
        assert_eq!(w.animals.polyps.len(), want, "rock_brings {}", an.rock_brings);
        let mut feet = std::collections::HashSet::new();
        for p in &w.animals.polyps {
            assert_eq!((p.stage, p.layer, p.adrift), (crate::animal::polyp::STAGE_ADULT, Layer::Rock, false));
            let foot = (p.foot.0 as usize, p.foot.1 as usize);
            assert!(feet.insert(foot), "distinct cells");
            assert!(lit.contains(&foot), "on a lit rock surface cell");
            assert!(matches!(where_is(&before, Layer3::Rock, foot.0, foot.1), Spot::Surface { .. }));
            let c = w.corals.colonies.iter().find(|c| c.id == p.colony).unwrap();
            assert!((c.tissue_c() / an.adult_at_c - 1.0).abs() < 1e-12, "an adult's tissue");
            let b = &w.corals.species[c.species as usize].body;
            let sym: f64 = c.cells.iter().map(|k| k.sym_c).sum();
            assert!((sym / c.tissue_c() - b.sym_c_m2 / (b.host_c_m2 + b.sym_c_m2)).abs() < 1e-12);
            assert!((c.reserve_c - b.reserve_start * an.adult_at_c).abs() < 1e-15);
        }
        // on top: the pores keep their dead material, the books start after the tank is made
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            assert!(w.pore.f[f as usize] == before.pore.f[f as usize], "{f:?} unchanged");
        }
        assert!(w.ledger == before.ledger);
        w.check_shape().unwrap();
        let again = World::create(cfg, params, 0).unwrap();
        assert_eq!(again.animals.polyps, w.animals.polyps, "same seed, same rock");
    }

    #[test]
    fn a_hatchery_world_brings_no_polyps() {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 6 };
        let w = World::create_without_rock_foragers(cfg, crate::testutil::no_copepods(), 0).unwrap();
        assert!(w.animals.polyps.is_empty());
        assert!(w.corals.colonies.iter().all(|c| !w.corals.is_anemone(c)));
    }

    #[test]
    fn a_trochus_moves_by_its_rule_in_a_world_step_without_matter_drift() {
        use crate::animal::Forager;
        use crate::animal::rule::RuleState;
        use crate::animal::senses::tests::above_rock;
        let mut w = small_world_without_rock_trochus(7);
        let sp = w.animals.defs.iter().position(|d| d.name == "trochus").unwrap();
        let def = w.animals.defs[sp].clone();
        let ((fx, fy), _) = above_rock(&w);
        let mut f = Forager::of(&def, sp as u16, 50);
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.reserve = 0.5 * f.a.c * def.body.reserve_max;
        let before = (f.a.x, f.a.y);
        w.animals.foragers.push(f);
        let start = w.inventory();
        w.step();
        let f = &w.animals.foragers[0];
        assert_ne!((f.a.x, f.a.y), before, "the rule asked the existing motor to move");
        assert!(f.a.dials.is_finite());
        assert_eq!(f.state, RuleState::default());
        assert!(w.drift_since(start) < 1e-12, "drift {}", w.drift_since(start));
    }

    #[test]
    fn a_new_tank_holds_copepods_on_top_of_its_dead_material() {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 6 };
        let with = World::create(cfg.clone(), Params::default_params(), 0).unwrap();
        let mut bare = Params::default_params();
        bare.animal.copepods_per_l_rock = 0.0;
        bare.animal.worms_per_l_rock = 0.0;
        bare.animal.amphipods_per_l_rock = 0.0;
        let without = World::create(cfg, bare, 0).unwrap();
        assert!(without.animals.list.is_empty() && without.animals.pools.is_empty());
        let n = with.animals.heads_of(0);
        assert!(n > 50.0, "{n} copepods");
        // the same dead material, and the animals on top of it (owner, 2026-12-13)
        assert!(with.pore.f == without.pore.f);
        let organic = |w: &World| w.pore.f[Field::PomC as usize].iter().sum::<f64>() + w.animals.elements().c;
        // (both hold the rock's crabs)
        let animals = with.animals.elements().c - without.animals.elements().c;
        assert!(animals > 0.0);
        assert!((organic(&with) - organic(&without) - animals).abs() <= 1e-12 * organic(&with));
        // every copepod hides, as an adult, in a pool of a rock slot of the rock layer
        assert!(with.animals.list.is_empty());
        for p in &with.animals.pools {
            assert!((p.slot as usize) < with.grid.n_slots());
            assert!(p.young.n == 0.0 && p.adult.n > 0.0);
        }
        with.check_finite().unwrap();
        with.animals.check().unwrap();
    }

    /// `coral_world` with a Pocillopora (colony 0, id 1) whose reach takes in the xenia
    /// beside it (colony 1, id 2); the xenia does not reach back. Its network attacks at 0.7.
    fn attacking_world(seed: u64) -> World {
        let mut w = crate::testutil::coral_world(seed);
        let (a, b) = (&w.corals.colonies[0], &w.corals.colonies[1]);
        let gap2 = a
            .cells
            .iter()
            .flat_map(|p| {
                b.cells.iter().map(move |q| (p.x as i64 - q.x as i64).pow(2) + (p.y as i64 - q.y as i64).pow(2))
            })
            .min()
            .unwrap();
        w.corals.species[0].body.reach_cells = (gap2 as f64).sqrt() + 2.0;
        let mut expr = crate::coral::brain::NAIVE;
        expr[COUT_ATTACK] = 0.7;
        w.corals.colonies[0].behaviour = crate::coral::controller::CoralBehaviour::Network(crate::net::Net::flat(expr));
        for cell in &mut w.corals.colonies[0].cells {
            cell.ext = 1.0;
        }
        w.cache = None;
        let contacts = w.corals.contacts();
        assert!(!contacts.is_empty() && contacts.iter().all(|c| c.attacker.0 == 0 && c.victim.0 == 1));
        w
    }

    /// Sets every patch's attack: `level` for colony 0's, none for the others'.
    fn set_attack(s: &mut Sensed, level: f32) {
        for (i, colony) in s.exprs.iter_mut().enumerate() {
            for expr in colony {
                expr[COUT_ATTACK] = if i == 0 { level } else { 0.0 };
            }
        }
    }

    #[test]
    fn an_attack_returns_tissue_to_the_water() {
        let mut w = attacking_world(3);
        w.step = 2; // the first coral step of a tank hour
        let mut calm = w.clone();
        let start = w.inventory();
        let mut areas = Vec::new();
        assert!(!coral_step_with(&mut calm, |s| set_attack(s, 0.0)));
        assert!(!coral_step_with(&mut w, |s| {
            set_attack(s, 0.7);
            areas = s.envs[0].iter().map(|e| e.area_m2).collect();
        }));
        assert!(start.rel_diff(w.inventory()) < 1e-12, "the books close");
        let b = w.corals.species[0].body.clone();
        let level = 0.7f32 as f64; // what the network answered
        let share = b.attack_rate * level * 60.0 / 86400.0;
        assert!(share > 0.0);
        // every patch that touches water and has a victim in reach attacks, and pays
        let contacts: Vec<_> = w.corals.contacts().into_iter().filter(|c| areas[c.attacker.1 as usize] > 0.0).collect();
        assert!(!contacts.is_empty());
        let mut lost = 0.0;
        let mut hit = 0;
        for (k, (cell, was)) in w.corals.colonies[1].cells.iter().zip(&calm.corals.colonies[1].cells).enumerate() {
            let n = contacts.iter().filter(|c| c.victim.1 as usize == k).count();
            let applied = (n as f64 * share).min(60.0 / 86400.0);
            let left = 1.0 - applied;
            assert!((cell.host_c - was.host_c * left).abs() <= 1e-12 * was.host_c, "cell {k}");
            assert!((cell.sym_c - was.sym_c * left).abs() <= 1e-12 * was.sym_c, "cell {k}");
            lost += (was.host_c - cell.host_c) + (was.sym_c - cell.sym_c);
            hit += (n > 0 && was.host_c > 0.0) as usize;
        }
        assert!(hit > 0 && lost > 0.0);
        // the lost tissue is particles in the open water
        for (f, per_c) in [(Field::PomC, 1.0), (Field::PomN, BIOMASS_N_PER_C), (Field::PomP, BIOMASS_P_PER_C)] {
            let gained = w.pool[f as usize] - calm.pool[f as usize];
            assert!((gained / (lost * per_c) - 1.0).abs() < 1e-6, "{f:?}: {gained} vs {}", lost * per_c);
        }
        // the attacker gains nothing: its tissue is as without the attack, its reserve paid
        assert_eq!(w.corals.colonies[0].cells, calm.corals.colonies[0].cells);
        let mut attackers: Vec<u32> = contacts.iter().map(|c| c.attacker.1).collect();
        attackers.dedup();
        let cost: f64 = attackers.iter().map(|k| b.attack_cost * level * areas[*k as usize] * 60.0).sum();
        let paid = calm.corals.colonies[0].reserve_c - w.corals.colonies[0].reserve_c;
        assert!(cost > 0.0 && (paid / cost - 1.0).abs() < 1e-6, "{paid} vs {cost}");
        // the bystander in the other layer is untouched
        assert_eq!(w.corals.colonies[2], calm.corals.colonies[2]);
        // one event for the pair in the tank hour
        let attacks = |w: &World| -> Vec<Event> {
            w.events.iter().filter(|e| matches!(e, Event::CoralAttacked { .. })).cloned().collect()
        };
        assert!(attacks(&calm).is_empty());
        match attacks(&w)[..] {
            [Event::CoralAttacked { attacker: 1, victim: 2, step: 2, lost_c }] => {
                assert!((lost_c / lost - 1.0).abs() < 1e-9, "{lost_c} vs {lost}")
            }
            ref other => panic!("{other:?}"),
        }
        w.step = 8;
        coral_step_with(&mut w, |s| set_attack(s, 0.7));
        assert_eq!(attacks(&w).len(), 1, "the next coral step of the hour is not reported");
        w.check_finite().unwrap();
    }

    #[test]
    fn the_days_totals_roll_over() {
        use crate::coral::DayTotals;
        let mut w = crate::testutil::coral_world(3);
        w.shift_clock(12 * 3600); // lit: the symbionts fix carbon
        w.step(); // step 0: the light follows the lamp; no body runs
        assert_eq!(w.corals.today, DayTotals::default());
        // what the bodies will fix, burn and eat, worked out as the step does
        let cache = w.build_cache();
        let pool_m3 = cache.vol.pool_m3;
        let sensed = w.sense(&cache, pool_m3, None).unwrap();
        let dt_s = COR_EVERY as f64 * DT_S;
        let of = |i: usize| (&w.corals.colonies[i], &w.corals.species[w.corals.colonies[i].species as usize]);
        let mut total = Demand { fields: [0.0; N_FIELDS], drift_c: 0.0 };
        for i in 0..3 {
            let d = demand(of(i).0, of(i).1, &sensed.envs[i], &sensed.exprs[i], dt_s, &w.params);
            for f in 0..N_FIELDS {
                total.fields[f] += d.fields[f];
            }
            total.drift_c += d.drift_c;
        }
        let drifting: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
        let share = Share::of(&total, &w.pool, drifting, w.params.coral.uptake_share);
        let mut want = DayTotals::default();
        for i in 0..3 {
            let out = budget(of(i).0, of(i).1, &sensed.envs[i], &sensed.exprs[i], &share, dt_s, &w.params);
            want.fixed_c += out.fixed_c;
            want.burnt_c += out.burnt_c;
            want.eaten_c += out.eaten_c + out.eaten_pom_c + out.absorbed_c;
            assert!(out.eaten_pom_c > 0.0, "particles are eaten too");
        }
        assert!(want.fixed_c > 0.0 && want.burnt_c > 0.0 && want.eaten_c > 0.0);
        w.coral_step(&sensed, &cache.coral_contacts, None);
        assert_eq!(w.corals.today, want);
        // a second coral step adds to the day
        coral_step_now(&mut w);
        assert!(w.corals.today.fixed_c > want.fixed_c && w.corals.today.burnt_c > want.burnt_c);
        assert_eq!(w.corals.yesterday, DayTotals::default());
        // the totals survive a save and a load
        let today = w.corals.today;
        w = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(w.corals.today, today);
        // at the day's last step the day is over
        w.step = FLOW_AT;
        w.step();
        assert_eq!(w.corals.yesterday, today);
        assert_eq!(w.corals.today, DayTotals::default());
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.corals.yesterday, today);
        // and the corals alone keep the same days
        let mut alone = crate::testutil::coral_world(3);
        alone.corals.today = today;
        alone.step = FLOW_AT;
        let water = alone.held_water();
        alone.step_corals_only(&water);
        assert_eq!((alone.corals.yesterday, alone.corals.today), (today, DayTotals::default()));
    }

    #[test]
    fn an_attacker_of_two_colonies_is_reported_once_for_each() {
        // colony 0 reaches both other colonies of the rock layer: its patches' contacts
        // alternate between the two victims
        let mut w = crate::testutil::coral_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 1, Layer::Rock, w.corals.colonies[1].cells[0].x as usize, 12);
        let third = w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
        w.corals.species[0].body.reach_cells = 1000.0;
        for cell in &mut w.corals.colonies[0].cells {
            cell.ext = 1.0;
        }
        w.cache = None;
        let victims: std::collections::BTreeSet<u32> = w.corals.contacts().iter().map(|c| c.victim.0).collect();
        assert_eq!(victims.len(), 2);
        w.step = 2;
        let tissue = |w: &World, i: usize| w.corals.colonies[i].tissue_c();
        let mut calm = w.clone();
        coral_step_with(&mut calm, |s| set_attack(s, 0.0));
        coral_step_with(&mut w, |s| set_attack(s, 0.7));
        let attacks: Vec<&Event> = w.events.iter().filter(|e| matches!(e, Event::CoralAttacked { .. })).collect();
        match attacks[..] {
            [
                Event::CoralAttacked { attacker: 1, victim: 2, step: 2, lost_c: a },
                Event::CoralAttacked { attacker: 1, victim, step: 2, lost_c: b },
            ] => {
                assert_eq!(*victim, third);
                assert!((a / (tissue(&calm, 1) - tissue(&w, 1)) - 1.0).abs() < 1e-9);
                assert!((b / (tissue(&calm, 3) - tissue(&w, 3)) - 1.0).abs() < 1e-9);
            }
            ref other => panic!("{} events: {other:?}", other.len()),
        }
    }

    #[test]
    fn retracted_or_bare_cells_do_not_attack_xenia_cannot_attack_and_sym_remnant_holds() {
        // Xenia cannot attack by default.
        let built = crate::coral::species::built_in();
        assert_eq!(built[1].body.attack_rate, 0.0);
        assert_eq!(built[1].body.reach_cells, 0.0);
        assert_eq!(built[1].body.attack_cost, 0.0);

        // Retracted attacker (ext <= 0.05) deals 0 damage.
        let mut w = attacking_world(3);
        w.step = 2;
        for cell in &mut w.corals.colonies[0].cells {
            cell.ext = 0.02;
        }
        let mut calm = w.clone();
        coral_step_with(&mut calm, |s| set_attack(s, 0.0));
        coral_step_with(&mut w, |s| set_attack(s, 1.0));
        assert_eq!(w.corals.colonies[1].cells, calm.corals.colonies[1].cells);

        // Bare attacker (host_c == 0) deals 0 damage.
        let mut w2 = attacking_world(3);
        w2.step = 2;
        for cell in &mut w2.corals.colonies[0].cells {
            cell.host_c = 0.0;
            cell.sym_c = 0.0;
            cell.ext = 1.0;
        }
        let mut calm2 = w2.clone();
        coral_step_with(&mut calm2, |s| set_attack(s, 0.0));
        coral_step_with(&mut w2, |s| set_attack(s, 1.0));
        assert_eq!(w2.corals.colonies[1].cells, calm2.corals.colonies[1].cells);

        // Heavy multi-patch attack preserves sym_remnant floor on victim cells.
        let mut w3 = attacking_world(3);
        w3.step = 2;
        w3.corals.species[0].body.attack_rate = 5000.0;
        for cell in &mut w3.corals.colonies[0].cells {
            cell.ext = 1.0;
        }
        let sp_v = w3.corals.species[w3.corals.colonies[1].species as usize].clone();
        let mut v_areas = Vec::new();
        // Push victim sym_c down close to remnant before attack so a single 60s step hits the floor.
        let start = w3.inventory();
        coral_step_with(&mut w3, |s| {
            set_attack(s, 1.0);
            v_areas = s.envs[1].iter().map(|e| e.area_m2).collect();
        });
        assert!(start.rel_diff(w3.inventory()) < 1e-12);
        for (k, cell) in w3.corals.colonies[1].cells.iter().enumerate() {
            let floor = sp_v.body.sym_remnant * sp_v.body.sym_c_m2 * v_areas[k];
            if v_areas[k] > 0.0 {
                assert!(cell.sym_c >= floor * (1.0 - 1e-9), "cell {k}: {} < {floor}", cell.sym_c);
            }
        }
    }

    #[test]
    fn coral_catches_trochus_larvae_without_drifting_microbes_and_logs_species_caught() {
        let mut w = crate::testutil::coral_world(3);
        // Zero out all drifting microbes.
        for s in &mut w.reg.strains {
            s.pool_c = 0.0;
        }
        // Ensure Pocillopora polyps are extended and COUT_FEED = 0.
        for cell in &mut w.corals.colonies[0].cells {
            cell.ext = 1.0;
        }
        let trochus_sp = w.animals.defs.iter().position(|d| d.name == "trochus").unwrap() as u16;
        w.animals.water.cohorts.push(crate::animal::Cohort {
            species: trochus_sp,
            mother: 0,
            dials: crate::behaviour::Dials([0.0; crate::behaviour::N_DIALS]),
            signature: [0.0; crate::animal::species::SCENT_LEN],
            eggs: 0.0,
            larvae: 100_000.0,
            c_each: 1e-7,
            age_s: 3600.0,
            settled: 0.0,
            parents: None,
        });
        let start = w.inventory();
        let before_n = w.animals.water.cohorts[0].larvae;
        coral_step_with(&mut w, |s| {
            for colony in &mut s.exprs {
                for expr in colony {
                    expr[crate::coral::brain::COUT_FEED] = 0.0;
                }
            }
        });
        assert!(start.rel_diff(w.inventory()) < 1e-12, "conservation holds");
        assert!(w.animals.water.cohorts[0].larvae < before_n, "Pocillopora caught larvae with 0 drifting microbes");
        let total_caught = w.animals.today.caught;
        assert!(total_caught > 0);
        assert_eq!(w.animals.species_today_mut(trochus_sp).caught, total_caught);
    }

    #[test]
    fn the_programs_stock_replaces_a_tanks() {
        let mut w = crate::testutil::coral_world(3);
        let program = crate::coral::species::built_in();
        assert!(w.refresh_stock().is_empty(), "a new tank holds the program's stock");
        // a tank made before a stock was hatched, or with another one
        w.corals.species[0].stock.push(crate::coral::brain::naive_net());
        let nets: Vec<_> = w.corals.colonies.iter().map(|c| c.behaviour.clone()).collect();
        assert_eq!(w.refresh_stock(), vec![program[0].name.clone()]);
        assert_eq!(w.corals.species[0].stock, program[0].stock);
        assert!(w.refresh_stock().is_empty());
        // the colonies keep the networks they have
        assert_eq!(w.corals.colonies.iter().map(|c| c.behaviour.clone()).collect::<Vec<_>>(), nets);
        // a species the program does not know keeps its stock
        w.corals.species[1].name = "a_stranger".into();
        w.corals.species[1].stock.push(crate::coral::brain::naive_net());
        assert!(w.refresh_stock().is_empty());
        assert_eq!(w.corals.species[1].stock.len(), program[1].stock.len() + 1);
    }

    #[test]
    fn attack_repeats_on_any_thread_count() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = attacking_world(4);
                let start = w.inventory();
                let was = w.corals.colonies[1].tissue_c();
                for _ in 0..9 {
                    w.step(); // coral steps at 2 and 8
                }
                assert!(w.events.iter().any(|e| matches!(e, Event::CoralAttacked { attacker: 1, victim: 2, .. })));
                assert!(w.corals.colonies[1].tissue_c() < was);
                assert!(w.drift_since(start) < 1e-12);
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(run(3) == one);
        assert!(run(4) == one);
    }

    #[test]
    fn a_colony_does_not_attack_itself() {
        // every colony stands alone: whatever its patches ask, nothing is attacked or paid
        let mut w = crate::testutil::coral_world(3);
        assert!(w.corals.contacts().is_empty());
        w.step = 2;
        let mut calm = w.clone();
        let all = |s: &mut Sensed, level: f32| {
            for expr in s.exprs.iter_mut().flatten() {
                expr[COUT_ATTACK] = level;
            }
        };
        coral_step_with(&mut calm, |s| all(s, 0.0));
        coral_step_with(&mut w, |s| all(s, 1.0));
        assert!(!w.events.iter().any(|e| matches!(e, Event::CoralAttacked { .. })));
        assert!(w.to_bytes() == calm.to_bytes());
    }

    #[test]
    fn a_frag_brings_its_matter_through_the_ledger() {
        let mut w = new_world(2);
        let before = w.inventory();
        let imported = w.ledger.imported;
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        let id = w.add_frag(0, 1, Layer::Rock, x, y).unwrap();
        assert_eq!(id, 1);
        let c = &w.corals.colonies[0];
        let sp = &w.corals.species[0];
        // a disc of the branch's radius: the cells on its rim (and any other that touches
        // water) carry tissue, the middle does not
        let r = sp.stony.as_ref().unwrap().branch_radius_cells;
        let n = crate::testutil::disc_cells(r);
        assert_eq!(c.cells.len(), n);
        let patches = c.cells.iter().filter(|x| x.host_c > 0.0).count();
        assert!((n - crate::testutil::disc_cells(r - 1.0)..n).contains(&patches), "{patches}");
        assert_eq!(
            c.cells.iter().find(|k| (k.x as usize, k.y as usize) == (x, y)).unwrap().host_c,
            0.0,
            "the middle is inside"
        );
        let area = FINE_M * 0.03 * sp.body.area_factor;
        let tissue = patches as f64 * area * (sp.body.host_c_m2 + sp.body.sym_c_m2);
        assert!((c.tissue_c() / tissue - 1.0).abs() < 1e-12);
        assert!((c.reserve_c / (sp.body.reserve_start * tissue) - 1.0).abs() < 1e-12);
        // its cells of 3 mm x 3 mm x 3 cm, filled to 0.17 with skeleton of 2 g per cm3
        let skeleton = n as f64 * FINE_M * FINE_M * 0.03 * 0.17 * 2.0e6 / 100.0869;
        assert!((c.skeleton_mol / skeleton - 1.0).abs() < 1e-12);
        assert_eq!((c.form, c.alive, c.tips.len(), c.stalks.len()), (1, true, 1, 0));
        // everything it is made of came through the ledger
        let after = w.inventory();
        assert!(before.rel_diff(after) < 1e-14, "{before:?} vs {after:?}");
        let brought = w.ledger.imported.c - imported.c;
        assert!((brought / (tissue * (1.0 + sp.body.reserve_start) + skeleton) - 1.0).abs() < 1e-12);
        assert!((w.ledger.imported.ca - imported.ca - skeleton).abs() < 1e-15);
        w.check_shape().unwrap();
        // a second frag cannot stand in the first, in rock, in mid-water or outside the tank
        assert!(w.add_frag(0, 0, Layer::Rock, x, y).unwrap_err().contains("is not open water"));
        assert!(w.add_frag(0, 0, Layer::Rock, 40, 4).unwrap_err().contains("needs rock to stand on"));
        assert!(w.add_frag(0, 0, Layer::Rock, 0, 0).unwrap_err().contains("is not open water"));
        assert!(w.add_frag(7, 0, Layer::Rock, 40, 4).unwrap_err().contains("no coral species 7"));
        assert!(w.add_frag(0, 5, Layer::Rock, 40, 4).unwrap_err().contains("no colour form 5"));
        assert_eq!(w.corals.colonies.len(), 1);
        w.check_shape().unwrap();
        // and the tank's limit on patches holds
        let (x2, y2) = crate::testutil::frag_site(&w, 1, Layer::Front, 0, 0);
        w.params.coral.max_patches = patches;
        let marks = w.corals.occ.clone();
        assert!(w.add_frag(1, 0, Layer::Front, x2, y2).unwrap_err().contains("tank full of corals"));
        assert_eq!(w.corals.occ, marks, "a refused frag leaves no mark");
    }

    #[test]
    fn a_colony_is_as_deep_as_it_is_wide() {
        let w = crate::testutil::coral_world(2);
        let sp = &w.corals.species;
        // the frags are narrower than the least depth of 3 cm
        for c in &w.corals.colonies {
            assert_eq!(c.depth_m, 0.03);
        }
        assert_eq!(w.corals.colonies[1].stalks.len(), 1);
        assert_eq!(w.corals.colonies[2].layer, Layer::Front);
        let mut c = w.corals.colonies[0].clone();
        // 20 fine cells wide: 6 cm
        c.cells[0].x = c.cells.iter().map(|k| k.x).min().unwrap() + 19;
        c.cells.sort_by_key(|k| k.x);
        c.set_depth(&w.cfg, &sp[0]);
        let width = (c.cells.last().unwrap().x - c.cells[0].x + 1) as f64 * FINE_M;
        assert!((c.depth_m - width).abs() < 1e-15 && width >= 0.06);
        // never deeper than its layer
        c.cells[0].x = 0;
        c.cells.last_mut().unwrap().x = (w.grid.w * FINE - 1) as u16;
        c.set_depth(&w.cfg, &sp[0]);
        assert_eq!(c.depth_m, w.cfg.layer_depth_m(Layer::Rock));
        c.layer = Layer::Front;
        c.set_depth(&w.cfg, &sp[0]);
        assert_eq!(c.depth_m, w.cfg.layer_depth_m(Layer::Front));
    }

    #[test]
    fn corals_never_overdraw_the_open_water() {
        let mut w = crate::testutil::coral_world(2);
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        // hardly any ammonia, phosphate or food in the water, and a hungry crowd
        for f in [Field::Tan, Field::Po4, Field::PomC, Field::PomN, Field::PomP] {
            w.pool[f as usize] = 1e-9;
        }
        w.pool[Field::No3 as usize] = 0.0;
        for c in &mut w.corals.colonies {
            for cell in &mut c.cells {
                cell.host_c *= 0.2; // thin tissue wants rebuilding
            }
            c.reserve_c = 1.0;
        }
        let before = w.pool;
        let drifting: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
        let inventory = w.inventory();
        coral_step_now(&mut w);
        let share = w.params.coral.uptake_share;
        for f in [Field::Tan, Field::Po4] {
            let (was, is) = (before[f as usize], w.pool[f as usize]);
            assert!(is >= (1.0 - share) * was * (1.0 - 1e-12), "{f:?}: {is} of {was}");
        }
        assert!(w.pool[Field::Tan as usize] < before[Field::Tan as usize], "they did take some");
        assert!(Field::ALL.iter().all(|f| *f == Field::Alk || w.pool[*f as usize] >= 0.0));
        let left: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
        assert!(left >= (1.0 - share) * drifting && left <= drifting);
        assert!(inventory.rel_diff(w.inventory()) < 1e-13);
        w.check_finite().unwrap();
    }

    #[test]
    fn a_starved_colony_loses_tissue_slowly_then_dies() {
        let mut w = crate::testutil::coral_world(2);
        // dark, nothing to eat, no reserve
        w.relight(&[0.0; N_BANDS]);
        for f in [Field::PomC, Field::PomN, Field::PomP] {
            w.pool[f as usize] = 0.0;
        }
        for s in &mut w.reg.strains {
            s.pool_c = 0.0;
        }
        for c in &mut w.corals.colonies {
            c.reserve_c = 0.0;
        }
        let host = |w: &World, i: usize| w.corals.colonies[i].cells.iter().map(|c| c.host_c).sum::<f64>();
        let before = host(&w, 0);
        for _ in 0..10 {
            assert!(!coral_step_now(&mut w));
        }
        // ten minutes at 2% a day
        let rate = w.corals.species[0].body.starve_rate;
        let want = before * (1.0 - rate * 60.0 / 86400.0f64).powi(10);
        // (not quite all of it: the tissue it loses becomes particles, and it eats a few of them)
        let now = host(&w, 0);
        assert!(now < before && now >= want * (1.0 - 1e-12) && now < want * (1.0 + 1e-6), "{now} vs {want}");
        assert!(w.corals.colonies.iter().all(|c| c.alive));
        assert!(w.pool[Field::PomC as usize] > 0.0, "the lost tissue is particles now");
        // with next to no tissue left it dies
        for cell in &mut w.corals.colonies[0].cells {
            cell.host_c *= 0.04;
        }
        assert!(coral_step_now(&mut w), "a shape changed");
        assert!(!w.corals.colonies[0].alive);
        assert!(w.corals.colonies[1].alive);
        assert!(w.events.iter().any(|e| matches!(e, Event::CoralDied { id: 1, .. })));
        w.check_shape().unwrap();
        w.check_finite().unwrap();
    }

    #[test]
    fn a_dead_colony_returns_its_tissue() {
        let mut w = crate::testutil::coral_world(2);
        let before = w.inventory();
        let cells = |w: &World, i: usize| -> Vec<(usize, usize)> {
            w.corals.colonies[i].cells.iter().map(|c| (c.x as usize, c.y as usize)).collect()
        };
        let (stony, soft) = (cells(&w, 0), cells(&w, 1));
        let skeleton = w.corals.colonies[0].skeleton_mol;
        for i in [0, 1] {
            for cell in &mut w.corals.colonies[i].cells {
                cell.host_c *= 0.01;
            }
        }
        // (thinning the tissue by hand took matter out: count from here)
        let thinned = w.inventory();
        assert!(thinned.c < before.c);
        assert!(coral_step_now(&mut w));
        let after = w.inventory();
        assert!(thinned.rel_diff(after) < 1e-12, "{thinned:?} vs {after:?}");
        let (a, b, c) = (&w.corals.colonies[0], &w.corals.colonies[1], &w.corals.colonies[2]);
        assert!(!a.alive && !b.alive && c.alive);
        // the stony coral's skeleton stands, as dead skeleton, with no tissue and no reserve
        assert_eq!(a.skeleton_mol, skeleton);
        assert_eq!((a.tissue_c(), a.reserve_c), (0.0, 0.0));
        assert!(stony.iter().all(|(x, y)| w.corals.occ[0].get(*x, *y) == crate::coral::DEAD));
        assert!(a.tips.iter().all(|t| !t.live));
        // the soft coral is gone: its cells are water again
        assert!(b.cells.is_empty() && b.stalks.is_empty());
        assert!(soft.iter().all(|(x, y)| w.fine(Layer::Rock).is_water(*x, *y)));
        assert_eq!(w.events.iter().filter(|e| matches!(e, Event::CoralDied { .. })).count(), 2);
        w.check_shape().unwrap();
        // the dead take no further part
        let pool = w.pool;
        w.corals.colonies[2].alive = false;
        assert!(!coral_step_now(&mut w));
        assert_eq!(w.pool, pool);
    }

    #[test]
    fn corals_keep_the_books() {
        let mut w = crate::testutil::coral_world(5);
        w.shift_clock(12 * 3600); // by day, so that the symbionts work
        w.apply(Command::Feed { grams: 0.2 }).unwrap();
        let start = w.inventory();
        let reserve = w.corals.colonies[0].reserve_c;
        for _ in 0..200 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        assert_ne!(w.corals.colonies[0].reserve_c, reserve, "the corals lived");
        assert!(w.corals.colonies.iter().all(|c| c.alive));
        w.check_finite().unwrap();
        w.check_shape().unwrap();
    }

    #[test]
    fn held_water_is_booked() {
        let mut w = crate::testutil::coral_world(2);
        let start = w.inventory();
        let mut water = w.held_water();
        let pool_m3 = w.volumes().pool_m3;
        assert!((water.conc[Field::Ca as usize] - w.pool[Field::Ca as usize] / pool_m3).abs() < 1e-15);
        let drifting: f64 = w.reg.strains.iter().map(|s| s.pool_c).sum();
        assert!(water.drift_c > 0.0 && (water.drift_c - drifting / pool_m3).abs() < 1e-15);
        assert_eq!(water.temp_c, w.temp_c);
        let (ca, imported, exported) = (w.pool[Field::Ca as usize], w.ledger.imported.ca, w.ledger.exported.ca);
        water.conc[Field::Ca as usize] *= 2.0;
        let (dic, out_c) = (w.pool[Field::Dic as usize], w.ledger.exported.c);
        water.conc[Field::Dic as usize] *= 0.5;
        water.temp_c = 27.0;
        w.hold_water(&water);
        assert!((w.pool[Field::Ca as usize] - 2.0 * ca).abs() < 1e-12 * ca);
        assert!((w.ledger.imported.ca - imported - ca).abs() < 1e-12 * ca, "the calcium added is imported");
        assert_eq!(w.ledger.exported.ca, exported);
        assert!((w.ledger.exported.c - out_c - 0.5 * dic).abs() < 1e-12 * dic, "the carbon taken away is exported");
        assert_eq!(w.temp_c, 27.0);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        // the drifting microbes are not changed
        assert_eq!(w.reg.strains.iter().map(|s| s.pool_c).sum::<f64>(), drifting);
        // holding the same water again changes nothing
        let bytes = w.to_bytes();
        w.hold_water(&water);
        assert!(w.to_bytes() == bytes);
    }

    /// A tank in which nothing but the corals changes the open water before the corals' turn
    /// of a step: no microbes, no device that doses, skims, feeds, changes water, heats or
    /// cools, no evaporation.
    fn quiet_coral_world() -> World {
        let mut w = crate::testutil::coral_world(2);
        w.reg.strains.clear();
        w.equip.skimmer.on = false;
        w.equip.doser.alk_target = 0.0;
        w.equip.doser.ca_target = 0.0;
        w.equip.feeder.times_s.clear();
        w.equip.changer.fraction = 0.0;
        w.equip.heater.target_c = 0.0;
        w.params.physics.room_temp = w.temp_c;
        w.params.physics.evap_per_day = 0.0;
        w.shift_clock(12 * 3600);
        w
    }

    #[test]
    fn corals_alone_step_like_corals_in_the_tank() {
        let mut tank = quiet_coral_world();
        // step 2: a light step is behind (step 0), and the corals' body and growth run
        tank.step();
        tank.step();
        assert_eq!(tank.step % COR_EVERY, 2);
        let mut alone = tank.clone();
        let water = alone.held_water();
        tank.step();
        alone.step_corals_only(&water);
        assert_eq!(alone.step, tank.step);
        assert_eq!(alone.corals.colonies.len(), 3);
        for (a, b) in alone.corals.colonies.iter().zip(&tank.corals.colonies) {
            assert_eq!(a.cells, b.cells, "colony {}", a.id);
            assert_eq!((a.reserve_c, a.skeleton_mol), (b.reserve_c, b.skeleton_mol), "colony {}", a.id);
        }
        assert_ne!(alone.corals.colonies[0].reserve_c, quiet_coral_world().corals.colonies[0].reserve_c);
        // and across a light step and four more coral steps, the water put back each time
        for _ in 0..24 {
            alone.step_corals_only(&water);
        }
        let pool_m3 = alone.volumes().pool_m3;
        assert!(alone.corals.colonies.iter().all(|c| c.alive));
        assert!((alone.pool[Field::Dic as usize] / pool_m3 - water.conc[Field::Dic as usize]).abs() < 1e-3);
    }

    #[test]
    fn corals_alone_conserve() {
        let mut w = crate::testutil::coral_world(2);
        w.shift_clock(12 * 3600);
        let start = w.inventory();
        let water = w.held_water();
        let strains = w.reg.clone();
        let (pore, flow) = (w.pore.clone(), w.current.clone());
        let (reserve, imported_n) = (w.corals.colonies[0].reserve_c, w.ledger.imported.n);
        for _ in 0..200 {
            w.step_corals_only(&water);
        }
        assert_eq!(w.step, 200);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        assert_ne!(w.corals.colonies[0].reserve_c, reserve, "the corals lived");
        assert!(w.reg == strains, "no microbe ate, grew or was eaten");
        assert!(w.pore == pore && w.current == flow, "nothing was transported");
        assert!(w.ledger.imported.n > imported_n, "the drifting cells they caught were imported");
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // a side world goes through a file as any world does
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert!(back.to_bytes() == w.to_bytes());
    }

    #[test]
    fn corals_alone_repeat_on_any_thread_count() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = crate::testutil::coral_world(5);
                w.shift_clock(12 * 3600);
                let water = w.held_water();
                for _ in 0..30 {
                    w.step_corals_only(&water);
                }
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(run(3) == one);
        assert!(run(4) == one);
    }

    /// Not a test: what a tank day of one frag stepped alone costs, once, on demand.
    #[test]
    #[ignore]
    fn long_cost_of_a_corals_only_day() {
        for species in [0usize, 1] {
            let mut w = new_world(2);
            let (x, y) = crate::testutil::frag_site(&w, species, Layer::Rock, 0, 0);
            w.add_frag(species, 0, Layer::Rock, x, y).unwrap();
            let water = w.held_water();
            let start = w.inventory();
            let clock = std::time::Instant::now();
            for _ in 0..STEPS_PER_DAY {
                w.step_corals_only(&water);
            }
            let c = &w.corals.colonies[0];
            println!(
                "{}: a tank day stepped alone took {:.2} s; alive {}, {} cells, tissue {:.3e}, reserve {:.3e} mol C; drift {:.1e}",
                w.corals.species[species].name,
                clock.elapsed().as_secs_f64(),
                c.alive,
                c.cells.len(),
                c.tissue_c(),
                c.reserve_c,
                w.drift_since(start)
            );
        }
    }

    #[test]
    fn corals_are_repeatable_on_any_thread_count() {
        let run = |threads: usize, reload: bool| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = crate::testutil::coral_world(5);
                w.shift_clock(12 * 3600);
                for _ in 0..60 {
                    w.step();
                }
                if reload {
                    w = World::from_bytes(&w.to_bytes()).unwrap();
                }
                for _ in 0..60 {
                    w.step();
                }
                w.to_bytes()
            })
        };
        let one = run(1, false);
        assert_eq!(run(3, true), one);
        assert_eq!(run(4, false), one);
    }

    #[test]
    fn a_colony_with_skeleton_to_spare_grows_in_the_step() {
        let mut w = crate::testutil::coral_world(5);
        assert_eq!(w.step, 0);
        let cells = w.corals.colonies[0].cells.len();
        // without skeleton to spare nothing grows
        assert!(!w.grow_corals());
        w.corals.colonies[0].skeleton_mol *= 3.0;
        let start = w.inventory();
        let tissue = w.corals.colonies[0].tissue_c();
        w.cache = None;
        for _ in 0..3 {
            w.step(); // steps 0, 1 and 2: the tips are tried in step 2
        }
        let c = &w.corals.colonies[0];
        assert!(c.cells.len() > cells, "the tip advanced");
        let grown = (c.cells.len() - cells) as u32;
        assert!(w.events.contains(&Event::CoralGrew { id: c.id, step: 2, cells: grown }), "{:?}", w.events);
        assert!(w.drift_since(start) < 1e-12, "growing moves no matter");
        // the body ran once (step 2) before the tip moved; growth itself leaves the tissue alone
        assert!((c.tissue_c() / tissue - 1.0).abs() < 1e-3);
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // the soft corals did not grow
        assert_eq!(w.events.iter().filter(|e| matches!(e, Event::CoralGrew { .. })).count(), 1);
        // and the tank goes on
        for _ in 0..12 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
    }

    #[test]
    fn a_front_colony_grows_in_the_front_layer_only() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Front, 0, 0);
        w.add_frag(0, 0, Layer::Front, x, y).unwrap();
        w.corals.colonies[0].skeleton_mol *= 3.0;
        let cells = w.corals.colonies[0].cells.len();
        let (flow, light_rock) = (w.current.clone(), w.light.clone());
        assert!(w.grow_corals());
        let c = &w.corals.colonies[0];
        assert!(c.cells.len() > cells);
        assert_eq!(c.layer, Layer::Front);
        assert!(w.corals.occ[Layer::Rock as usize].is_empty(), "nothing stands in the rock layer");
        let front = w.fine(Layer::Front);
        for k in &c.cells {
            assert_eq!(w.corals.occ[Layer::Front as usize].get(k.x as usize, k.y as usize), crate::coral::CORAL);
            assert_eq!(w.front.kind(k.x as usize / FINE, k.y as usize / FINE), CellKind::Water);
            assert!(!front.is_water(k.x as usize, k.y as usize));
        }
        // the slice's water and light are as they were
        assert!(w.current == flow);
        assert!(w.light == light_rock);
        w.check_shape().unwrap();
    }

    #[test]
    fn growth_is_the_same_on_any_thread_count() {
        let run = |threads: usize, reload: bool| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = crate::testutil::coral_world(5);
                w.corals.colonies[0].skeleton_mol *= 3.0;
                w.shift_clock(12 * 3600);
                let at = w.step + (GROW_EVERY + 2 - w.step % GROW_EVERY) % GROW_EVERY;
                // start close before the hour's growth
                w.step = at - 2;
                for _ in 0..4 {
                    w.step();
                }
                if reload {
                    w = World::from_bytes(&w.to_bytes()).unwrap();
                }
                for _ in 0..8 {
                    w.step();
                }
                assert!(w.events.iter().any(|e| matches!(e, Event::CoralGrew { .. })));
                w.to_bytes()
            })
        };
        let one = run(1, false);
        assert!(run(3, true) == one);
        assert!(run(4, false) == one);
    }

    /// Gives every colony a network of hashed random numbers.
    fn random_brains(w: &mut World, salt: u64) {
        for c in &mut w.corals.colonies {
            let id = c.id as u64;
            let mut k = 0;
            let mut draw = |scale: f32| {
                k += 1;
                scale * (2.0 * crate::rng::unit(crate::rng::hash64(salt, id, k, 0)) as f32 - 1.0)
            };
            let net = c.behaviour.network_mut().unwrap();
            net.w1.iter_mut().flatten().for_each(|v| *v = draw(1.0));
            net.b1.iter_mut().for_each(|v| *v = draw(1.0));
            net.w2.iter_mut().flatten().for_each(|v| *v = draw(3.0));
            net.b2.iter_mut().for_each(|v| *v = draw(2.0));
        }
    }

    #[test]
    fn the_inspector_sees_what_the_step_feeds() {
        let mut w = crate::testutil::coral_world(5);
        w.shift_clock(12 * 3600);
        random_brains(&mut w, 11);
        w.apply(Command::Feed { grams: 0.1 }).unwrap();
        for _ in 0..4 {
            w.step();
        }
        // what the next step will feed and get, taken from the step's own code on a copy
        let mut copy = w.clone();
        let cache = copy.build_cache();
        let pool_m3 = cache.vol.pool_m3;
        let sensed = copy.sense(&cache, pool_m3, None).unwrap();
        let food =
            w.pool[Field::PomC as usize] / pool_m3 + w.reg.strains.iter().map(|s| s.pool_c).sum::<f64>() / pool_m3;
        let foreign = w.corals.foreign();
        for (i, c) in w.corals.colonies.iter().enumerate() {
            for (k, cell) in c.cells.iter().enumerate() {
                let (inputs, outputs) = w.patch_view(c.id, cell.x as usize, cell.y as usize).unwrap();
                assert_eq!(inputs, crate::coral::brain::patch_inputs(cell, c, &sensed.envs[i][k], food, foreign[i][k]));
                assert_eq!(outputs, sensed.exprs[i][k], "colony {i}, cell {k}");
            }
        }
        // the inputs are alive: light by day, the constant, and they differ between colonies
        let first = |i: usize| {
            let c = &w.corals.colonies[i];
            let lit = (0..c.cells.len()).max_by_key(|k| (sensed.envs[i][*k].light[5] * 1e6) as u64).unwrap();
            w.patch_view(c.id, c.cells[lit].x as usize, c.cells[lit].y as usize).unwrap()
        };
        assert!(first(0).0[crate::coral::brain::CIN_LIGHT] > 0.0);
        assert_eq!(first(0).0[crate::coral::brain::CIN_ONE], 1.0);
        assert_ne!(first(0).1, first(1).1, "two networks, two answers");
        // no such patch, no such colony, a dead colony
        let c = &w.corals.colonies[0];
        let (x, y) = (c.cells[0].x as usize, c.cells[0].y as usize);
        assert!(w.patch_view(c.id, 0, 0).is_none());
        assert!(w.patch_view(999, x, y).is_none());
        let id = c.id;
        w.corals.colonies[0].alive = false;
        assert!(w.patch_view(id, x, y).is_none());
        assert!(w.colony_views(0).is_empty());
    }

    #[test]
    fn a_colonys_views_are_its_patch_views() {
        let mut w = crate::testutil::coral_world(5);
        w.shift_clock(12 * 3600);
        random_brains(&mut w, 11);
        for _ in 0..2 {
            w.step();
        }
        for (i, c) in w.corals.colonies.iter().enumerate() {
            let views = w.colony_views(i);
            assert_eq!(views.len(), c.cells.len());
            for (cell, v) in c.cells.iter().zip(&views) {
                let one = w.patch_view(c.id, cell.x as usize, cell.y as usize).unwrap();
                assert_eq!((v.inputs, v.outputs), one);
            }
            assert_eq!(views.iter().map(|v| v.light).collect::<Vec<_>>(), w.face_light(i));
        }
    }

    #[test]
    fn outputs_only_scale_what_the_body_allows() {
        for salt in [1u64, 2, 3] {
            let mut w = crate::testutil::coral_world(5);
            w.shift_clock(12 * 3600);
            random_brains(&mut w, salt);
            w.apply(Command::Feed { grams: 0.2 }).unwrap();
            let start = w.inventory();
            for _ in 0..40 {
                w.step();
            }
            assert!(w.drift_since(start) < 1e-12, "salt {salt}: {}", w.drift_since(start));
            w.check_finite().unwrap();
            w.check_shape().unwrap();
            for c in &w.corals.colonies {
                assert!(c.cells.iter().all(|k| (0.0..=1.0).contains(&k.ext) && (0.0..=1.0).contains(&k.touch)));
                assert!(c.cells.iter().all(|k| k.host_c >= 0.0 && k.sym_c >= 0.0) && c.reserve_c >= 0.0);
            }
        }
    }

    #[test]
    fn polyps_move_every_step_and_remember_the_light() {
        let mut w = crate::testutil::coral_world(5);
        w.shift_clock(12 * 3600);
        for c in &mut w.corals.colonies {
            let mut levels = crate::coral::brain::NAIVE;
            levels[crate::coral::brain::COUT_EXTEND] = 1.0;
            c.behaviour = crate::coral::controller::CoralBehaviour::Network(crate::net::Net::flat(levels));
        }
        let before: Vec<f32> = w.corals.colonies.iter().map(|c| c.cells[0].ext).collect();
        w.step(); // step 0 is no coral step: the polyps move all the same
        for (c, was) in w.corals.colonies.iter().zip(&before) {
            let b = &w.corals.species[c.species as usize].body;
            assert!((c.cells[0].ext - was - (DT_S / b.extend_s) as f32).abs() < 1e-6, "one step's way out");
        }
        assert!(w.corals.colonies[0].cells.iter().any(|k| k.light_mean > 0.0), "the light is remembered");
        // a disturbance is felt and fades
        let c = &w.corals.colonies[0];
        let (layer, x, y) = (c.layer, c.cells[0].x as usize, c.cells[0].y as usize);
        let start = w.inventory();
        let World { corals, pool, params, .. } = &mut w;
        corals.disturb(pool, layer, x, y, 2, params);
        assert_eq!(w.corals.colonies[0].cells[0].touch, 1.0);
        assert!(w.drift_since(start) < 1e-12);
        w.step();
        let touch = w.corals.colonies[0].cells[0].touch;
        assert!((touch - (-DT_S / w.params.coral.touch_fade_s).exp() as f32).abs() < 1e-6);
    }

    #[test]
    fn xenia_keeps_the_books() {
        let mut w = crate::testutil::coral_world(5);
        w.shift_clock(12 * 3600);
        let cells = |w: &World, i: usize| -> Vec<(usize, usize)> {
            w.corals.colonies[i].cells.iter().map(|c| (c.x as usize, c.y as usize)).collect()
        };
        // as they come, neither xenia changes its shape
        assert!(!w.grow_corals());
        // the one on the rock is thickened by hand: it gains a row
        for cell in &mut w.corals.colonies[1].cells {
            cell.host_c *= 1.3;
        }
        let start = w.inventory();
        let before = cells(&w, 1);
        assert!(w.grow_corals());
        let id = w.corals.colonies[1].id;
        assert!(w.events.contains(&Event::CoralGrew { id, step: w.step, cells: 3 }), "{:?}", w.events);
        assert_eq!(cells(&w, 1).len(), before.len() + 3);
        assert_eq!(w.corals.colonies[1].stalks[0].height(), 5);
        w.check_shape().unwrap();
        for _ in 0..13 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        // its crown pulses, and only its crown
        let c = &w.corals.colonies[1];
        let top = c.cells.iter().map(|k| k.y).min().unwrap();
        assert!(c.cells.iter().all(|k| (k.pulse > 0.0) == (k.y == top)), "{:?}", c.cells);
        // the one on the front bed is wasted by hand: it gives up a row
        for cell in &mut w.corals.colonies[2].cells {
            cell.host_c *= 0.5;
            cell.sym_c *= 0.5;
        }
        let start = w.inventory();
        let before = cells(&w, 2);
        let flow = w.current.clone();
        assert!(w.grow_corals());
        let id = w.corals.colonies[2].id;
        assert!(w.events.contains(&Event::CoralShrank { id, step: w.step, cells: 3 }));
        let after = cells(&w, 2);
        assert_eq!(after.len(), before.len() - 3);
        for cell in before.iter().filter(|c| !after.contains(c)) {
            assert!(w.fine(Layer::Front).is_water(cell.0, cell.1), "the cells are water again");
        }
        assert!(w.current == flow, "the front layer's corals leave the slice's water alone");
        w.check_shape().unwrap();
        for _ in 0..13 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        assert!(w.corals.colonies.iter().all(|c| c.alive));
        w.check_finite().unwrap();
        w.check_shape().unwrap();
        // the shapes come back from a file
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.corals, w.corals);
    }

    /// Kills colony `i` as starvation does: its tissue thinned by hand, then one coral step.
    fn kill(w: &mut World, i: usize) {
        for cell in &mut w.corals.colonies[i].cells {
            cell.host_c *= 0.01;
        }
        assert!(coral_step_now(w));
        assert!(!w.corals.colonies[i].alive);
    }

    /// The small coral world with its stony colony dead, at the last step of a tank day.
    fn dead_coral_world(seed: u64) -> World {
        let mut w = crate::testutil::coral_world(seed);
        kill(&mut w, 0);
        w.step = FLOW_AT;
        w
    }

    /// A lit small world whose Pocillopora colony (colony 0) is mature, full of tissue and
    /// reserve, and run by a network that always asks to spawn.
    fn spawning_world(seed: u64) -> World {
        let mut w = crate::testutil::small_world(seed);
        // (counted with the thick branches: a recruit's share of a thin parent's many
        // patches leaves them above the spawning threshold)
        crate::testutil::thick_branches(&mut w);
        w.clock.start_unix_s = crate::light::NEW_MOON_UNIX_S;
        w.shift_clock(12 * 3600);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 0, Layer::Rock, x, y).unwrap();
        w.light.cell.fill([10.0; N_BANDS]);
        let mature = w.corals.species[0].stony.as_ref().unwrap().mature_cells as usize;
        for _ in 0..200 {
            if w.corals.colonies[0].cells.len() >= mature {
                break;
            }
            w.corals.colonies[0].skeleton_mol += 1.0;
            w.grow_corals();
            w.light.cell.fill([10.0; N_BANDS]);
        }
        assert!(w.corals.colonies[0].cells.len() >= mature, "the colony grew to maturity");
        // just the skeleton of its cells: it does not grow on, so its patches' answers fit
        let sp = w.corals.species[0].clone();
        let c = &mut w.corals.colonies[0];
        c.skeleton_mol = c.skeleton_per_cell(&sp) * c.cells.len() as f64;
        let mut levels = crate::coral::brain::NAIVE;
        levels[crate::coral::brain::COUT_SPAWN] = 1.0;
        w.corals.colonies[0].behaviour = crate::coral::controller::CoralBehaviour::Network(Net::flat(levels));
        refill(&mut w, 0);
        w
    }

    /// Gives every patch of colony `i` its full tissue and the colony a large reserve; the
    /// matter is booked as imported.
    fn refill(w: &mut World, i: usize) {
        let before = w.corals.colonies[i].elements();
        let sp = w.corals.species[w.corals.colonies[i].species as usize].clone();
        let area = w.corals.colonies[i].patch_area_m2(&sp);
        let wet: Vec<bool> = {
            let fine = w.fine(w.corals.colonies[i].layer);
            w.corals.colonies[i].cells.iter().map(|k| touches_water(&fine, k.x as usize, k.y as usize)).collect()
        };
        let c = &mut w.corals.colonies[i];
        for (cell, wet) in c.cells.iter_mut().zip(wet) {
            (cell.host_c, cell.sym_c) =
                if wet { (sp.body.host_c_m2 * area, sp.body.sym_c_m2 * area) } else { (0.0, 0.0) };
        }
        c.reserve_c = 10.0 * c.tissue_c();
        let mut gained = c.elements();
        gained.add(before.scaled(-1.0));
        w.ledger.imported.add(gained);
    }

    #[test]
    fn a_mature_colony_spawns_in_the_step() {
        let mut w = spawning_world(4);
        let start = w.inventory();
        // a light step, then the growth turn of the hour
        w.step = GROW_EVERY;
        for _ in 0..3 {
            w.step();
        }
        let spawned: Vec<&Event> = w.events.iter().filter(|e| matches!(e, Event::CoralSpawned { .. })).collect();
        assert_eq!(spawned.len(), 1, "{:?}", w.events);
        assert_eq!(w.corals.colonies.len(), 2);
        let (parent, child) = (&w.corals.colonies[0], &w.corals.colonies[1]);
        assert_eq!(*spawned[0], Event::CoralSpawned { parent: parent.id, child: child.id, step: GROW_EVERY + 2 });
        assert_eq!(child.parent, Some(parent.id));
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.check_shape().unwrap();
        // cooldown prevents immediate second spawning even if refilled
        refill(&mut w, 0);
        w.step = 2 * GROW_EVERY;
        for _ in 0..3 {
            w.step();
        }
        assert_eq!(w.corals.colonies.len(), 2, "cooldown blocks immediate repeat brooding");
        // the recruit lives on through coral steps
        assert!(w.corals.colonies[1].alive);
    }

    #[test]
    fn spawning_repeats_on_any_thread_count() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = spawning_world(4);
                let month_steps = (crate::light::SYNODIC_DAYS * 86_400.0 / DT_S).round() as u64;
                let month_aligned = (month_steps / GROW_EVERY) * GROW_EVERY;
                for turn in 0..2u64 {
                    refill(&mut w, 0);
                    w.step = GROW_EVERY + turn * month_aligned;
                    for _ in 0..4 {
                        w.step();
                    }
                }
                let spawned = w.events.iter().filter(|e| matches!(e, Event::CoralSpawned { .. })).count();
                assert_eq!(spawned, 2, "one larva per turn");
                assert_eq!(w.corals.colonies.len(), 3);
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(run(3) == one);
        assert!(run(4) == one);
    }

    /// A small world where a stalk beside its colony already counts as far (a spread of 4
    /// cells, stalks no higher than a frag's), with a xenia frag fed enough to start one.
    fn splitting_world(seed: u64) -> World {
        let mut base = crate::testutil::small_world(seed);
        let so = base.corals.species[1].soft.as_mut().unwrap();
        (so.spread_cells, so.stalk_max_cells) = (4.0, 4.0);
        let fw = base.corals.occ[0].w;
        // the first place whose frag finds a free foot beside it
        for after in (0..fw - 20).step_by(5) {
            let mut w = base.clone();
            let (x, y) = crate::testutil::frag_site(&w, 1, Layer::Rock, after, 0);
            w.add_frag(1, 0, Layer::Rock, x, y).unwrap();
            let before = w.corals.colonies[0].elements();
            for cell in &mut w.corals.colonies[0].cells {
                cell.host_c *= 1.5;
            }
            let mut fed = w.corals.colonies[0].elements();
            fed.add(before.scaled(-1.0));
            w.ledger.imported.add(fed);
            let mut probe = w.clone();
            probe.grow_corals();
            if probe.corals.colonies.len() == 2 {
                return w;
            }
        }
        panic!("no place in the small world lets a xenia frag start a stalk beside it");
    }

    #[test]
    fn a_split_is_logged_and_repeats() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = splitting_world(4);
                let start = w.inventory();
                let tissue = w.corals.colonies[0].tissue_c();
                w.step = GROW_EVERY + 2;
                for _ in 0..8 {
                    w.step();
                }
                let split: Vec<&Event> = w.events.iter().filter(|e| matches!(e, Event::CoralSplit { .. })).collect();
                assert_eq!(split, [&Event::CoralSplit { parent: 1, child: 2, step: GROW_EVERY + 2 }]);
                let grew = w.events.iter().position(|e| matches!(e, Event::CoralGrew { id: 1, .. })).unwrap();
                let left = w.events.iter().position(|e| matches!(e, Event::CoralSplit { .. })).unwrap();
                assert!(grew < left, "the stalk starts, then leaves");
                assert_eq!(w.corals.colonies.len(), 2);
                assert_eq!(w.corals.colonies[1].parent, Some(1));
                let child = &w.corals.colonies[1];
                assert!(child.alive && child.cells.len() == 6 && child.tissue_c() > 0.2 * tissue, "it lives on");
                assert!(w.corals.colonies.iter().map(|c| c.tissue_c()).sum::<f64>() > 0.9 * tissue);
                assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
                w.check_shape().unwrap();
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(run(3) == one);
        assert!(run(4) == one);
    }

    #[test]
    fn a_dead_recruit_becomes_rock_and_the_books_close() {
        let mut w = spawning_world(4);
        w.step = GROW_EVERY;
        for _ in 0..3 {
            w.step();
        }
        assert_eq!(w.corals.colonies.len(), 2);
        // (the recruit may have settled in either layer, on the front of the rock too)
        let rock = w.grid.n_inside() + w.front.n_inside();
        // Grow the 1-cell juvenile recruit into a multi-cell colony so its dead skeleton fills
        // at least one full 6 mm environment cell before converting to rock.
        let before_skel = w.corals.colonies[1].elements();
        w.corals.colonies[1].skeleton_mol = 0.05;
        let mut added = w.corals.colonies[1].elements();
        added.add(before_skel.scaled(-1.0));
        w.ledger.imported.add(added);
        for _ in 0..10 {
            w.grow_corals();
            w.light.cell.fill([10.0; N_BANDS]);
        }
        assert!(w.corals.colonies[1].cells.len() >= 4, "recruit grew into a small colony");
        kill(&mut w, 1);
        let start = w.inventory();
        w.step = FLOW_AT;
        assert!(w.skeleton_to_rock());
        assert!(w.grid.n_inside() + w.front.n_inside() > rock, "its dead disc is rock now");
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // and the tank steps on
        w.step();
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
    }

    /// Which of a cell's slots `s` is: 0 its porous slot (a rock back or sand), 1 its inside, 2
    /// its face.
    fn slot_kind(g: &Grid, s: usize) -> u8 {
        if g.is_face(s) { 2 } else { u8::from(g.is_inside(s)) }
    }

    /// Per place (layer, cell, which slot of it): what the slot there holds of every field and
    /// of every strain.
    /// A glass tile counts as layer 2, its tile number as its x, kind 3.
    fn by_place(w: &World) -> std::collections::BTreeMap<(usize, usize, usize, u8), Vec<f64>> {
        (0..w.n_slots())
            .map(|slot| {
                let mut held: Vec<f64> = w.pore.f.iter().map(|f| f[slot]).collect();
                held.extend(w.reg.strains.iter().map(|st| st.pore_c[slot]));
                let key = match w.slot_place(slot) {
                    SlotPlace::Glass(t) => (2, t, 0, 3),
                    _ => {
                        let (layer, s) = w.place_of(slot);
                        let grid = w.layer_grid(layer);
                        let (x, y) = grid.cell_of(s);
                        (layer as usize, x, y, slot_kind(grid, s))
                    }
                };
                (key, held)
            })
            .collect()
    }

    #[test]
    fn dead_skeleton_becomes_rock_at_the_days_end() {
        let mut w = dead_coral_world(5);
        let ready = crate::coral::reef_rock::ready(&w.corals, Layer::Rock);
        assert!(!ready.is_empty(), "13 fine cells fill some cells of the environment by half");
        let dead_before = w.corals.colonies[0].cells.len();
        let (slots, id) = (w.n_slots(), w.corals.colonies[0].id);
        assert!(ready.iter().all(|(x, y)| w.grid.kind(*x, *y) == CellKind::Water));
        w.step();
        for (x, y) in &ready {
            assert_eq!(w.grid.kind(*x, *y), CellKind::Rock);
            let surface = w.grid.slot(*x, *y).expect("a surface");
            assert!(w.grid.inside_of(surface).is_some(), "and an inside");
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                assert_eq!(w.corals.occ[0].get(x * FINE + dx, y * FINE + dy), crate::coral::FREE);
            }
        }
        assert_eq!(w.n_slots(), slots + 3 * ready.len(), "a back, an inside and a face each");
        let n = ready.len() as u32;
        assert!(w.events.contains(&Event::SkeletonBecameRock { step: FLOW_AT, layer: Layer::Rock, cells: n }));
        assert!(!w.events.iter().any(|e| matches!(e, Event::FlowRefreshed { .. })), "the current is not computed anew");
        // lone dead cells remain dead skeleton, and their colony with them
        let left: Vec<&crate::coral::Colony> = w.corals.colonies.iter().filter(|c| c.id == id).collect();
        let lone = dead_before - left.first().map_or(0, |c| c.cells.len());
        assert!(lone >= 2 * ready.len() && lone < dead_before, "{lone} of {dead_before} left");
        for cell in &left[0].cells {
            assert_eq!(w.corals.occ[0].get(cell.x as usize, cell.y as usize), crate::coral::DEAD);
            assert_eq!(w.grid.kind(cell.x as usize / FINE, cell.y as usize / FINE), CellKind::Water);
        }
        // the new rock stops the light and the water, and has a face of its own
        let (x, y) = ready[0];
        assert_eq!(w.light.cell[y * FINE * w.grid.w * FINE + x * FINE], [0.0; N_BANDS]);
        assert!(ready.iter().all(|(x, y)| w.faces.at(*x, *y).is_some()));
        assert_eq!(w.faces, crate::faces::FaceShares::compute(&w.grid, &w.cfg, w.params.light.scatter));
        assert_eq!(w.speeds()[0].speed[y * w.grid.w + x], 0.0);
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        // the day after, nothing more happens
        let events = w.events.len();
        assert!(!w.skeleton_to_rock());
        assert_eq!(w.events.len(), events);
    }

    #[test]
    fn the_new_rock_holds_pool_water_and_the_books_close() {
        let mut w = dead_coral_world(5);
        let ready = crate::coral::reef_rock::ready(&w.corals, Layer::Rock);
        let start = w.inventory();
        let (pool, pool_m3) = (w.pool, w.volumes().pool_m3);
        let (skeleton, cells) = (w.corals.colonies[0].skeleton_mol, w.corals.colonies[0].cells.len());
        let exported = w.ledger.exported;
        assert!(w.skeleton_to_rock());
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        // the skeleton that left is exported, cell for cell
        let left = w.corals.colonies[0].cells.len();
        assert!(!w.corals.colonies[0].alive && left < cells);
        let gone = skeleton * (cells - left) as f64 / cells as f64;
        assert!((w.ledger.exported.ca - exported.ca - gone).abs() < 1e-12 * gone);
        assert!((w.ledger.exported.c - exported.c - gone).abs() < 1e-12 * gone);
        assert!((w.corals.colonies[0].skeleton_mol + gone - skeleton).abs() < 1e-12 * skeleton);
        // back, inside and face hold the pool's water, and nothing else
        let vol = w.volumes();
        assert!(vol.pool_m3 < pool_m3, "the new rock stands where water was");
        for (x, y) in &ready {
            let surface = w.grid.slot(*x, *y).unwrap();
            for slot in [surface, w.grid.inside_of(surface).unwrap(), w.grid.face_of(surface).unwrap()] {
                for f in 0..N_FIELDS {
                    let held = w.pore.f[f][slot];
                    if f < N_DISSOLVED {
                        let want = pool[f] / pool_m3 * vol.pore_water_m3[slot];
                        assert!((held - want).abs() <= 1e-12 * want.abs(), "field {f}: {held} vs {want}");
                    } else {
                        assert_eq!(held, 0.0, "no particles, nothing bound: field {f}");
                    }
                }
                assert!(w.reg.strains.iter().all(|s| s.pore_c[slot] == 0.0), "no films");
            }
        }
        // what filled the pores left the pool
        let salt = Field::Ca as usize;
        let in_pores: f64 = ready
            .iter()
            .map(|(x, y)| {
                let surface = w.grid.slot(*x, *y).unwrap();
                [surface, w.grid.inside_of(surface).unwrap(), w.grid.face_of(surface).unwrap()]
                    .iter()
                    .map(|s| w.pore.f[salt][*s])
                    .sum::<f64>()
            })
            .sum();
        assert!((pool[salt] - w.pool[salt] - in_pores).abs() < 1e-12 * pool[salt]);
        w.check_shape().unwrap();
    }

    #[test]
    fn every_strain_keeps_its_biomass_where_it_was() {
        let mut w = dead_coral_world(5);
        // films everywhere, so that every slot is told apart
        for (k, s) in w.reg.strains.iter_mut().enumerate() {
            for (slot, c) in s.pore_c.iter_mut().enumerate() {
                *c = 1e-9 * (1 + k) as f64 + 1e-12 * slot as f64;
            }
            s.active.iter_mut().for_each(|a| *a = true);
        }
        // a strain's best place lies behind the cells that will turn: the last slot of the slice
        let last = w.grid.n_slots() - 1;
        let front_last = w.glass_base() - 1;
        w.best_slot[0] = Some(last);
        w.best_slot[1] = Some(front_last);
        let place = |w: &World, slot: usize| {
            let (layer, s) = w.place_of(slot);
            (layer, w.layer_grid(layer).cell_of(s), slot_kind(w.layer_grid(layer), s))
        };
        let (best, best_front) = (place(&w, last), place(&w, front_last));
        let before = by_place(&w);
        let totals: Vec<f64> = w.reg.strains.iter().map(|s| s.total_c()).collect();
        assert!(w.skeleton_to_rock());
        let after = by_place(&w);
        assert!(after.len() > before.len());
        for (key, held) in &before {
            let now = &after[key];
            // (the strains' columns exactly; the fields too, since only new slots took water)
            assert_eq!(now, held, "{key:?}");
        }
        let n_fields = N_FIELDS;
        for (key, held) in after.iter().filter(|(key, _)| !before.contains_key(*key)) {
            assert!(held[n_fields..].iter().all(|c| *c == 0.0), "a new slot holds no film: {key:?}");
        }
        for (s, total) in w.reg.strains.iter().zip(&totals) {
            assert_eq!(s.total_c(), *total);
            assert_eq!(s.pore_c.len(), w.n_slots());
            assert_eq!(s.active.len(), w.n_slots().div_ceil(BLOCK));
            for (slot, c) in s.pore_c.iter().enumerate() {
                assert!(*c == 0.0 || s.active[slot / BLOCK], "biomass in a block that is not looked at");
            }
        }
        assert_eq!(place(&w, w.best_slot[0].unwrap()), best, "the best place is the same cell");
        assert_eq!(place(&w, w.best_slot[1].unwrap()), best_front);
        assert_ne!(w.best_slot[0], Some(last), "under a new number");
        w.check_shape().unwrap();
    }

    #[test]
    fn films_settle_on_the_new_rock() {
        let mut w = dead_coral_world(5);
        let ready = crate::coral::reef_rock::ready(&w.corals, Layer::Rock);
        for s in &mut w.reg.strains {
            s.pool_c = s.pool_c.max(1e-6); // cells drift in the water
        }
        let start = w.inventory();
        for _ in 0..20 {
            w.step();
        }
        let settled = ready.iter().any(|(x, y)| {
            let surface = w.grid.slot(*x, *y).unwrap();
            w.reg.strains.iter().any(|s| s.pore_c[surface] > 0.0)
        });
        assert!(settled, "drifting cells attach to the new surface");
        // and the new pores take part in the water's exchange without losing matter
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.check_finite().unwrap();
        w.check_shape().unwrap();
    }

    #[test]
    fn renumbering_the_slots_moves_the_pools() {
        let (mut w, _cache, _) = pool_world(3, false, 1.0e3);
        let before: Vec<(u32, f64)> = w.animals.pools.iter().map(|p| (p.slot, p.heads())).collect();
        // a new slot at the front: every old slot k becomes k + 1
        let n = w.n_slots();
        let map: Vec<Option<usize>> = std::iter::once(None).chain((0..n).map(Some)).collect();
        w.renumber_slots(&map);
        let after: Vec<(u32, f64)> = w.animals.pools.iter().map(|p| (p.slot, p.heads())).collect();
        assert_eq!(after, before.iter().map(|&(s, h)| (s + 1, h)).collect::<Vec<_>>());
        w.animals.check().unwrap();
    }

    #[test]
    fn a_reload_across_the_change_continues_exactly() {
        let run = |reload_before: bool, reload_after: bool| {
            let mut w = dead_coral_world(5);
            if reload_before {
                w = World::from_bytes(&w.to_bytes()).unwrap();
            }
            w.step();
            assert!(w.events.iter().any(|e| matches!(e, Event::SkeletonBecameRock { .. })));
            if reload_after {
                w = World::from_bytes(&w.to_bytes()).unwrap();
            }
            for _ in 0..7 {
                w.step();
            }
            w.to_bytes()
        };
        let straight = run(false, false);
        assert!(run(true, false) == straight, "saved before the change");
        assert!(run(false, true) == straight, "saved after the change");
    }

    #[test]
    fn the_change_is_the_same_on_any_thread_count() {
        let run = |threads: usize| {
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                let mut w = dead_coral_world(5);
                for _ in 0..7 {
                    w.step();
                }
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(run(3) == one);
        assert!(run(4) == one);
    }

    #[test]
    fn front_rock_shifts_only_front_slots() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Front, 0, 0);
        w.add_frag(0, 0, Layer::Front, x, y).unwrap();
        kill(&mut w, 0);
        let ready = crate::coral::reef_rock::ready(&w.corals, Layer::Front);
        assert!(!ready.is_empty());
        assert!(crate::coral::reef_rock::ready(&w.corals, Layer::Rock).is_empty());
        let (grid, rock_slots, front_slots) = (w.grid.clone(), w.grid.n_slots(), w.front.n_slots());
        let rock_part = |w: &World| -> Vec<Vec<f64>> { w.pore.f.iter().map(|f| f[..rock_slots].to_vec()).collect() };
        let (slice, before, flow) = (rock_part(&w), by_place(&w), w.current.clone());
        // the glass tiles the new rock narrows keep their concentrations, not their amounts
        // (a_tile_partly_closed_by_rock_keeps_its_concentrations)
        let narrowed: Vec<usize> = ready.iter().map(|&(x, y)| crate::glass::tile_of(x, y, w.grid.w)).collect();
        let start = w.inventory();
        assert!(w.skeleton_to_rock());
        assert_eq!(w.grid, grid, "the slice is as it was");
        assert_eq!(rock_part(&w), slice, "and so are its slots, number for number");
        assert!(w.current == flow);
        assert_eq!(w.front.n_slots(), front_slots + 3 * ready.len());
        for (x, y) in &ready {
            assert_eq!(w.front.kind(*x, *y), CellKind::Rock);
        }
        let after = by_place(&w);
        assert!(
            before
                .iter()
                .filter(|(key, _)| !(key.0 == 2 && narrowed.contains(&key.1)))
                .all(|(key, held)| &after[key] == held),
            "the bed's slots moved with their cells"
        );
        let n = ready.len() as u32;
        assert!(w.events.contains(&Event::SkeletonBecameRock { step: w.step, layer: Layer::Front, cells: n }));
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
        // the front layer's rock lives as the slice's does: its inside runs with the others,
        // and a reload finds the same tank
        for s in &mut w.reg.strains {
            s.pool_c = s.pool_c.max(1e-6);
        }
        let start = w.inventory();
        for _ in 0..14 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.check_finite().unwrap();
        w.check_shape().unwrap();
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert!(back.to_bytes() == w.to_bytes());
    }

    #[test]
    fn a_tank_without_dead_coral_never_renumbers() {
        let mut w = crate::testutil::coral_world(5);
        let bytes = w.to_bytes();
        assert!(!w.skeleton_to_rock());
        assert!(w.to_bytes() == bytes);
        // a dead soft coral leaves nothing to turn to rock; its empty colony is dropped
        kill(&mut w, 1);
        let (slots, colonies) = (w.n_slots(), w.corals.colonies.len());
        assert!(w.skeleton_to_rock(), "the list of colonies changed");
        assert_eq!(w.n_slots(), slots);
        assert_eq!(w.corals.colonies.len(), colonies - 1);
        assert!(!w.events.iter().any(|e| matches!(e, Event::SkeletonBecameRock { .. })));
        w.check_shape().unwrap();
        // a tank without corals passes the day's end untouched
        let mut bare = crate::testutil::small_world(3);
        bare.step = FLOW_AT;
        let slots = bare.n_slots();
        bare.step();
        assert_eq!(bare.n_slots(), slots);
        assert!(bare.events.is_empty());
    }

    fn add_coral(species: usize, w: &World, layer: Layer, x: usize, y: usize) -> Command {
        let sp = &w.corals.species[species];
        Command::AddCoral {
            species: sp.name.clone(),
            form: sp.forms[0].name.clone(),
            brain: BrainChoice::Naive,
            layer,
            x,
            y,
        }
    }

    fn refusal(r: Result<(), CommandError>) -> String {
        match r {
            Err(CommandError::Refused(why)) => why,
            other => panic!("not refused: {other:?}"),
        }
    }

    #[test]
    fn a_frag_must_stand_and_be_in_free_water() {
        let mut w = new_world(2);
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let bytes = w.to_bytes();
        let place = |ok: &dyn Fn(usize, usize) -> bool| -> (usize, usize) {
            (0..fw * fh).map(|i| (i % fw, i / fw)).find(|(x, y)| ok(*x, *y)).expect("there is such a place")
        };
        let kind = |g: &Grid, x: usize, y: usize| g.kind(x / FINE, y / FINE);
        let can = |w: &World, species: usize, layer: Layer, x: usize, y: usize| {
            w.corals.can_place_shop([&w.grid, &w.front], species, layer, x, y, &w.params).is_ok()
        };
        for species in [0, 1] {
            // in open water: nothing to stand on
            let open = place(&|x, y| {
                (5..fw - 5).contains(&x)
                    && y == 20
                    && (0..12).all(|dy| (0..9).all(|dx| kind(&w.grid, x + dx - 4, y + dy - 6) == CellKind::Water))
            });
            let why = refusal(w.apply(add_coral(species, &w, Layer::Rock, open.0, open.1)));
            assert!(
                why.contains("needs rock or sand to stand on") || why.contains("needs rock to hold on to"),
                "{why}"
            );
            // inside rock
            let rock = place(&|x, y| kind(&w.grid, x, y) == CellKind::Rock);
            let why = refusal(w.apply(add_coral(species, &w, Layer::Rock, rock.0, rock.1)));
            assert!(why.contains("is not open water"), "{why}");
            assert!(w.to_bytes() == bytes, "a refused frag changes nothing");
        }
        // on the front bed, with no rock behind it: a stony frag is accepted, a xenia is not
        // (it holds on rock only)
        let bed = place(&|x, y| {
            y + 3 < fh
                && kind(&w.front, x, y + 3) == CellKind::Sand
                && (0..12).all(|dx| {
                    (0..20).all(|dy| kind(&w.grid, (x + dx).saturating_sub(6), y.saturating_sub(dy)) != CellKind::Rock)
                })
                && can(&w, 0, Layer::Front, x, y)
        });
        let why = refusal(w.apply(add_coral(1, &w, Layer::Front, bed.0, bed.1)));
        assert!(why.contains("needs rock below or behind it"), "{why}");
        w.apply(add_coral(0, &w, Layer::Front, bed.0, bed.1)).unwrap();
        // in front of rock, with open water under it: a xenia is accepted
        let wall = place(&|x, y| {
            kind(&w.grid, x, y) == CellKind::Rock
                && (x as i64 - bed.0 as i64).abs() > 20
                && (0..8).all(|dy| kind(&w.front, x, y + dy) == CellKind::Water)
                && can(&w, 1, Layer::Front, x, y)
        });
        w.apply(add_coral(1, &w, Layer::Front, wall.0, wall.1)).unwrap();
        // and on rock in the rock layer
        let on_rock = crate::testutil::shop_site(&w, 0, Layer::Rock, 0, 0);
        w.apply(add_coral(0, &w, Layer::Rock, on_rock.0, on_rock.1)).unwrap();
        assert_eq!(w.corals.colonies.len(), 3);
        assert_eq!(w.events.iter().filter(|e| matches!(e, Event::CoralAdded { .. })).count(), 3);
        assert!(w.events.contains(&Event::CoralAdded { id: 1, step: 0, species: "pocillopora_damicornis".into() }));
        assert_eq!(
            w.corals.colonies.iter().map(|c| c.layer).collect::<Vec<_>>(),
            [Layer::Front, Layer::Front, Layer::Rock]
        );
        w.check_shape().unwrap();
        // beside another colony: refused, and nothing changes (the rule's distances are
        // tested on a level floor in `no_frag_within_two_cells_of_another_colony`)
        let bytes = w.to_bytes();
        let why = refusal(w.apply(add_coral(0, &w, Layer::Front, bed.0 + 4, bed.1)));
        assert!(
            why.contains("within 2 cells") || why.contains("to stand on") || why.contains("not open water"),
            "{why}"
        );
        assert!(w.to_bytes() == bytes);
        // outside the tank: the command is out of range
        assert!(matches!(
            w.apply(add_coral(0, &w, Layer::Rock, fw, 5)),
            Err(CommandError::OutOfRange { what: "fine column", .. })
        ));
    }

    #[test]
    fn no_frag_within_two_cells_of_another_colony() {
        // open water over a floor of rock; a stalk at fine columns 40 to 42
        let mut w = new_world(2);
        let (gw, gh) = (w.grid.w, w.grid.h);
        let mut kinds = vec![CellKind::Water; gw * gh];
        for x in 0..gw {
            kinds[(gh - 1) * gw + x] = CellKind::Rock;
        }
        w.grid = Grid::new(gw, gh, kinds);
        w.front = crate::layout::front_bed(&w.grid);
        let foot = (gh - 1) * FINE - 1;
        let grids = [&w.grid, &w.front];
        let mut corals = Corals::new(&w.cfg);
        let mut ledger = Ledger::default();
        let net = crate::coral::brain::naive_net();
        corals.add_frag(&w.cfg, grids, &mut ledger, 1, 0, net, Layer::Rock, 40, foot, 0, &w.params).unwrap();
        // a second stalk needs 2 free columns between: its left foot at 45 or beyond
        for x in [43, 44] {
            let err = corals.can_place(grids, 1, Layer::Rock, x, foot, &w.params).unwrap_err();
            assert!(err.contains("within 2 cells"), "{x}: {err}");
        }
        assert!(corals.can_place(grids, 1, Layer::Rock, 45, foot, &w.params).is_ok());
        assert!(corals.can_place(grids, 1, Layer::Rock, 35, foot, &w.params).is_ok());
        assert!(corals.can_place(grids, 1, Layer::Rock, 36, foot, &w.params).unwrap_err().contains("within 2 cells"));
        // dead skeleton keeps its distance as well
        corals.colonies[0].alive = false;
        assert!(corals.can_place(grids, 0, Layer::Rock, 46, foot - 2, &w.params).is_err());
        // the other layer is another place
        assert!(
            corals.can_place(grids, 0, Layer::Front, 41, foot - 20, &w.params).is_err(),
            "nothing to stand on there"
        );
    }

    #[test]
    fn the_surface_row_and_the_slices_sand_hold_no_frag() {
        // a hand-made tank: rock up to the surface on the left, sand on the right
        let mut w = new_world(2);
        let (gw, gh) = (w.grid.w, w.grid.h);
        let mut kinds = vec![CellKind::Water; gw * gh];
        for y in 1..gh {
            kinds[y * gw + 5] = CellKind::Rock;
        }
        for x in 20..30 {
            kinds[(gh - 1) * gw + x] = CellKind::Sand;
        }
        let grid = Grid::new(gw, gh, kinds);
        let front = crate::layout::front_bed(&grid);
        let corals = Corals::new(&w.cfg);
        let p = &w.params;
        // a stony frag whose disc would reach row 0, beside rock (fine column 10) that nearly
        // reaches the surface
        // (the disc's side touches the rock below the rock's first row: x 9 for radius 1, 7 for 2)
        let r = crate::testutil::pocillopora_radius(&w).ceil() as usize;
        let x = 11 - 2 * r;
        let err = corals.can_place([&grid, &front], 0, Layer::Rock, x, r, p).unwrap_err();
        assert!(err.contains("too close to the surface"), "{err}");
        let lower = (0..10).any(|x| corals.can_place([&grid, &front], 0, Layer::Rock, x, r + 1, p).is_ok());
        assert!(lower, "one row lower it stands");
        // on the slice's sand alone: no; on the front bed above the same sand: yes
        let foot = (gh - 1) * FINE - 1;
        let err = corals.can_place([&grid, &front], 1, Layer::Rock, 50, foot, p).unwrap_err();
        assert!(err.contains("needs rock to stand on"), "{err}");
        assert!(corals.can_place([&grid, &front], 1, Layer::Front, 50, foot, p).is_ok());
        w.grid = grid;
    }

    #[test]
    fn an_unknown_species_or_form_is_refused() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        let bytes = w.to_bytes();
        let add = |species: &str, form: &str| Command::AddCoral {
            species: species.into(),
            form: form.into(),
            brain: BrainChoice::Naive,
            layer: Layer::Rock,
            x,
            y,
        };
        assert!(refusal(w.apply(add("acropora", "green"))).contains("no coral species \"acropora\""));
        let form = w.corals.species[0].forms[0].name.clone();
        assert!(refusal(w.apply(add("pocillopora_damicornis", "plaid"))).contains("no colour form \"plaid\""));
        assert!(refusal(w.apply(Command::RemoveCoral { id: 9 })).contains("no colony 9"));
        assert!(w.to_bytes() == bytes);
        w.apply(add("pocillopora_damicornis", &form)).unwrap();
        assert_eq!(w.corals.colonies[0].form, 0);
    }

    #[test]
    fn a_stock_network_is_given_to_the_frag() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        let mut levels = crate::coral::brain::NAIVE;
        levels[crate::coral::brain::COUT_EXTEND] = 0.9;
        let bold = crate::net::Net::flat(levels);
        w.corals.species[0].stock = vec![crate::coral::brain::naive_net(), bold.clone()];
        let mut cmd = add_coral(0, &w, Layer::Rock, x, y);
        if let Command::AddCoral { brain, .. } = &mut cmd {
            *brain = BrainChoice::Stock(1);
        }
        let start = w.inventory();
        w.apply(cmd).unwrap();
        assert_eq!(w.corals.colonies[0].behaviour.network().unwrap(), &bold);
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
    }

    #[test]
    fn a_stock_network_that_is_not_there_is_refused() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Rock, 0, 0);
        // whatever stock the program was built with: the test starts from an empty one
        w.corals.species[0].stock.clear();
        let bytes = w.to_bytes();
        let mut cmd = add_coral(0, &w, Layer::Rock, x, y);
        if let Command::AddCoral { brain, .. } = &mut cmd {
            *brain = BrainChoice::Stock(1);
        }
        let why = refusal(w.apply(cmd.clone()));
        assert_eq!(why, "pocillopora_damicornis has no stock network 1 (its stock holds 0)");
        assert!(w.to_bytes() == bytes);
        // one past the end of a stock that holds one
        w.corals.species[0].stock.push(crate::coral::brain::naive_net());
        let bytes = w.to_bytes();
        assert!(refusal(w.apply(cmd)).contains("(its stock holds 1)"));
        assert!(w.to_bytes() == bytes);
        w.corals.species[0].stock.clear();
        // a naive frag carries the naive network
        w.apply(add_coral(0, &w, Layer::Rock, x, y)).unwrap();
        assert_eq!(w.corals.colonies[0].behaviour.network().unwrap(), &crate::coral::brain::naive_net());
    }

    #[test]
    fn cutting_a_stalk_takes_its_share_out_of_the_tank() {
        let mut w = crate::testutil::two_stalks();
        let start = w.inventory();
        let exported = w.ledger.exported;
        let before = w.corals.colonies[0].clone();
        let so = w.corals.species[1].soft.clone().unwrap();
        let cut = crate::coral::soft::stalk_cells(&before.stalks[1], &so);
        w.apply(Command::CutStalk { id: before.id, stalk: 1 }).unwrap();
        let c = &w.corals.colonies[0];
        assert_eq!((c.stalks.len(), c.cells.len()), (1, before.cells.len() - cut.len()));
        assert_eq!(c.stalks[0], before.stalks[0], "the other stalk is untouched");
        assert!(cut.iter().all(|(x, y)| w.fine(Layer::Rock).is_water(*x, *y)), "water again");
        // its tissue, and the same share of the reserve, left the tank
        let cut_c: f64 = before
            .cells
            .iter()
            .filter(|k| cut.contains(&(k.x as usize, k.y as usize)))
            .map(|k| k.host_c + k.sym_c)
            .sum();
        let share = cut_c / before.tissue_c();
        assert!(share > 0.0 && share < 1.0);
        assert!((c.tissue_c() / before.tissue_c() - (1.0 - share)).abs() < 1e-12);
        assert!((c.reserve_c / before.reserve_c - (1.0 - share)).abs() < 1e-12);
        let gone = w.ledger.exported.c - exported.c;
        assert!((gone - (before.tissue_c() + before.reserve_c) * share).abs() < 1e-12 * gone);
        assert!(w.drift_since(start) < 1e-13, "the inventory counts what was exported");
        assert!(w.events.contains(&Event::CoralShrank { id: before.id, step: w.step, cells: cut.len() as u32 }));
        w.check_shape().unwrap();
    }

    #[test]
    fn cutting_the_last_stalk_removes_the_colony() {
        let mut w = crate::testutil::two_stalks();
        let start = w.inventory();
        let id = w.corals.colonies[0].id;
        w.apply(Command::CutStalk { id, stalk: 0 }).unwrap();
        w.apply(Command::CutStalk { id, stalk: 0 }).unwrap();
        assert!(w.corals.colonies.is_empty());
        assert!(w.events.contains(&Event::CoralRemoved { id, step: w.step }));
        assert!(w.corals.occ[0].is_empty());
        assert!(w.drift_since(start) < 1e-13);
        w.check_shape().unwrap();
    }

    #[test]
    fn what_cannot_be_cut_is_refused_and_nothing_changes() {
        let mut w = crate::testutil::coral_world(5);
        let bytes = w.to_bytes();
        let refusal = |r: Result<(), CommandError>| match r {
            Err(CommandError::Refused(why)) => why,
            other => panic!("{other:?}"),
        };
        let stony = w.corals.colonies[0].id;
        assert!(refusal(w.apply(Command::CutStalk { id: stony, stalk: 0 })).contains("has no stalks"));
        let xenia = w.corals.colonies[1].id;
        assert!(refusal(w.apply(Command::CutStalk { id: xenia, stalk: 7 })).contains("has no stalk 7"));
        assert!(refusal(w.apply(Command::CutStalk { id: 99, stalk: 0 })).contains("no colony 99"));
        assert!(w.to_bytes() == bytes);
    }

    #[test]
    fn removing_a_colony_exports_it() {
        let mut w = crate::testutil::coral_world(5);
        let start = w.inventory();
        let exported = w.ledger.exported;
        let c = w.corals.colonies[0].clone();
        let made_of = c.elements();
        w.apply(Command::RemoveCoral { id: c.id }).unwrap();
        assert!(w.drift_since(start) < 1e-13, "the inventory counts what was exported");
        let gone = w.ledger.exported;
        assert!((gone.c - exported.c - made_of.c).abs() < 1e-12 * made_of.c);
        assert!((gone.ca - exported.ca - c.skeleton_mol).abs() < 1e-12 * c.skeleton_mol);
        assert!((gone.n - exported.n - made_of.n).abs() < 1e-12 * made_of.n);
        assert!(c.cells.iter().all(|k| w.fine(Layer::Rock).is_water(k.x as usize, k.y as usize)), "water again");
        assert!(w.corals.colonies.iter().all(|k| k.id != c.id));
        assert!(w.events.contains(&Event::CoralRemoved { id: c.id, step: w.step }));
        w.check_shape().unwrap();
        // a dead colony's remaining skeleton goes the same way
        kill(&mut w, 0); // (the xenia on the rock is colony 0 now: soft, it leaves nothing)
        let mut w = dead_coral_world(5);
        w.skeleton_to_rock();
        let left = w.corals.colonies[0].clone();
        assert!(!left.alive && !left.cells.is_empty());
        let (start, exported) = (w.inventory(), w.ledger.exported.ca);
        w.apply(Command::RemoveCoral { id: left.id }).unwrap();
        assert!(w.drift_since(start) < 1e-13);
        assert!((w.ledger.exported.ca - exported - left.skeleton_mol).abs() < 1e-12 * left.skeleton_mol);
        for k in &left.cells {
            assert_eq!(w.corals.occ[0].get(k.x as usize, k.y as usize), crate::coral::FREE, "the dead cells too");
        }
        w.check_shape().unwrap();
        // the tank goes on
        for _ in 0..8 {
            w.step();
        }
        w.check_finite().unwrap();
    }

    #[test]
    fn a_disturb_command_reaches_the_patches() {
        let mut w = crate::testutil::coral_world(5);
        for c in &mut w.corals.colonies {
            c.cells.iter_mut().for_each(|k| k.ext = 1.0);
        }
        let start = w.inventory();
        let c = w.corals.colonies[2].clone(); // the xenia on the front bed
        let (x, y) = (c.cells[0].x as usize, c.cells[0].y as usize);
        w.apply(Command::Disturb { layer: Layer::Front, x, y, radius_cells: 10 }).unwrap();
        let now = &w.corals.colonies[2];
        assert!(now.cells.iter().all(|k| k.touch == 1.0));
        let loss = 1.0 - now.tissue_c() / c.tissue_c();
        assert!((loss - w.params.coral.disturb_loss).abs() < 1e-12, "{loss}");
        // the rock layer's colonies at the same place feel nothing
        assert!(w.corals.colonies[..2].iter().all(|k| k.cells.iter().all(|cell| cell.touch == 0.0)));
        assert!(w.drift_since(start) < 1e-13, "the tissue lost drifts as particles");
        assert!(w.events.iter().any(|e| matches!(e, Event::Command { text, .. } if text.contains("Disturb"))));
        // a radius out of range is no command
        assert!(matches!(
            w.apply(Command::Disturb { layer: Layer::Front, x, y, radius_cells: 0 }),
            Err(CommandError::OutOfRange { .. })
        ));
    }

    #[test]
    fn a_frag_of_each_species_lives_a_hundred_steps() {
        let mut w = crate::testutil::small_world(4);
        w.shift_clock(12 * 3600);
        // one frag in each layer
        let (x, y) = crate::testutil::shop_site(&w, 0, Layer::Rock, 0, 0);
        w.apply(add_coral(0, &w, Layer::Rock, x, y)).unwrap();
        let (x, y) = crate::testutil::shop_site(&w, 1, Layer::Front, 0, 0);
        w.apply(add_coral(1, &w, Layer::Front, x, y)).unwrap();
        let tissue: Vec<f64> = w.corals.colonies.iter().map(|c| c.tissue_c()).collect();
        let start = w.inventory();
        for _ in 0..100 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        for (c, was) in w.corals.colonies.iter().zip(&tissue) {
            assert!(c.alive);
            assert!(c.tissue_c() > 0.9 * was, "colony {}: {} of {was}", c.id, c.tissue_c());
        }
        w.check_finite().unwrap();
        w.check_shape().unwrap();
    }

    /// Not a test of a rule: what a frag of each species fixes and burns over one day of the
    /// default lamp, its state held as stocked, for the calibration in the changelog. Only the
    /// light and the body's budget are run, 144 times each; no tank step.
    #[test]
    #[ignore]
    fn long_daily_budget_of_a_frag() {
        use crate::coral::body::{Share, budget};
        use crate::coral::brain::{COUT_EXTEND, COUT_PULSE, NAIVE};
        for (species, layer) in [(0usize, Layer::Rock), (0, Layer::Front), (1, Layer::Rock), (1, Layer::Front)] {
            let mut w = new_world(2);
            let (x, y) = crate::testutil::frag_site(&w, species, layer, 0, 0);
            w.add_frag(species, 0, layer, x, y).unwrap();
            let pool_m3 = w.volumes().pool_m3;
            for (what, ext, pulse) in [("naive", 0.5f32, 0.5f32), ("out, pulsing", 1.0, 1.0), ("out, still", 1.0, 0.0)]
            {
                let mut colony = w.corals.colonies[0].clone();
                for c in &mut colony.cells {
                    c.ext = ext;
                }
                let sp = w.corals.species[species].clone();
                let mut expr = NAIVE;
                expr[COUT_EXTEND] = ext;
                expr[COUT_PULSE] = pulse;
                let exprs = vec![expr; colony.cells.len()];
                let (mut fixed, mut burnt, mut noon) = (0.0, 0.0, (0.0, 0.0, 0.0));
                let mut area = 0.0;
                for k in 0..144u32 {
                    let t = k * 600 + 300;
                    let top = w.equip.lamp.output(&w.equip.schedule.levels(t));
                    w.relight(&top);
                    let water = w.coral_water(pool_m3, None);
                    let envs = w.patch_envs(0, &w.face_light(0), &water);
                    let out = budget(&colony, &sp, &envs, &exprs, &Share::all(), 600.0, &w.params);
                    fixed += out.fixed_c;
                    burnt += out.burnt_c;
                    area = envs.iter().map(|e| e.area_m2).sum::<f64>();
                    if k == 78 {
                        let par = envs.iter().map(|e| LightField::par(&e.light) * e.area_m2).sum::<f64>() / area;
                        noon = (par, out.fixed_c / (area * 600.0) * 1e6, out.burnt_c / (area * 600.0) * 1e6);
                    }
                }
                println!(
                    "{} {layer:?} {what:13}: noon PAR on faces {:4.0}, fixes {:.2}, burns {:.2} umol C per m2 tissue per s; a day: fixes {:.3}, burns {:.3} mol C per m2 tissue, ratio {:.2}",
                    sp.name,
                    noon.0,
                    noon.1,
                    noon.2,
                    fixed / area,
                    burnt / area,
                    fixed / burnt
                );
            }
        }
    }

    /// Not a test: the cost of a coral step per patch, once, on demand.
    #[test]
    #[ignore]
    fn long_cost_of_a_coral_body_step() {
        let mut w = new_world(2);
        // frags of both species wherever one fits, up to 2,000 patches
        'fill: for layer in [Layer::Rock, Layer::Front] {
            for species in [0, 1] {
                let fine_w = w.grid.w * FINE;
                for i in 0..fine_w * HEIGHT_FINE {
                    if w.corals.n_patches() >= 2000 {
                        break 'fill;
                    }
                    let _ = w.add_frag(species, 0, layer, i % fine_w, i / fine_w);
                }
            }
        }
        let patches = w.corals.n_patches();
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        coral_step_now(&mut w);
        let started = std::time::Instant::now();
        let rounds = 50;
        for _ in 0..rounds {
            coral_step_now(&mut w);
        }
        let per_patch = started.elapsed().as_secs_f64() / rounds as f64 / patches as f64;
        println!(
            "{} colonies, {patches} patches: {:.2} us per patch and coral step",
            w.corals.colonies.len(),
            per_patch * 1e6
        );
    }

    /// A block of coral cells, 4 fine cells square, of one stony colony in open water high in
    /// `layer` of the small world, lit by the lamp at noon. Returns the block's left top cell.
    fn with_coral_block(w: &mut World, layer: Layer) -> (usize, usize) {
        use crate::coral::testutil::{bare_colony, cell};
        let (x0, y0) = (40, 20);
        let mut colony = bare_colony(&mut w.corals, layer);
        let grid = if layer == Layer::Rock { w.grid.clone() } else { w.front.clone() };
        for y in y0..y0 + 4 {
            for x in x0..x0 + 4 {
                assert!(w.fine(layer).is_water(x, y), "the block stands in open water");
                w.corals.occ[layer as usize].set(&grid, x, y, crate::coral::CORAL);
                colony.cells.push(cell(x, y, 0.0, 0.0));
            }
        }
        w.corals.colonies.push(colony);
        w.check_shape().unwrap();
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        (x0, y0)
    }

    /// Fills the fine cells `(x, y)` (given as the left top corner of a block `n` fine cells
    /// square) of `layer` with one new stony colony and tells the world.
    fn stand_coral(w: &mut World, layer: Layer, x0: usize, y0: usize, n: usize) {
        use crate::coral::testutil::{bare_colony, cell};
        let grid = if layer == Layer::Rock { w.grid.clone() } else { w.front.clone() };
        let mut colony = bare_colony(&mut w.corals, layer);
        let mut cells = Vec::new();
        for y in y0..y0 + n {
            for x in x0..x0 + n {
                w.corals.occ[layer as usize].set(&grid, x, y, crate::coral::CORAL);
                colony.cells.push(cell(x, y, 0.0, 0.0));
                cells.push((x, y));
            }
        }
        w.corals.colonies.push(colony);
        w.shape_changed(layer, &cells);
        w.check_shape().unwrap();
    }

    /// A water cell of the slice with a current, away from the pumps: (x, y) in cells.
    fn flowing_cell(w: &World) -> (usize, usize) {
        let g = &w.grid;
        let i = (0..g.w * g.h)
            .find(|i| {
                let (x, y) = (i % g.w, i / g.w);
                x > 10 && y > 10 && g.kind(x, y) == CellKind::Water && w.speeds()[0].speed[*i] > 0.0
            })
            .unwrap();
        (i % g.w, i / g.w)
    }

    /// A colony of `n` x `n` fine cells at a flowing cell of the slice, with the day's last
    /// step next.
    fn world_before_the_snapshot() -> (World, usize, usize) {
        let mut w = new_world(2);
        let (ex, ey) = flowing_cell(&w);
        stand_coral(&mut w, Layer::Rock, ex * FINE, ey * FINE, 2 * FINE);
        w.step = FLOW_AT;
        (w, ex, ey)
    }

    #[test]
    fn the_day_end_snapshots_and_the_field_applies_an_hour_later() {
        let (mut w, ex, ey) = world_before_the_snapshot();
        let before = w.current.clone();
        w.step();
        let at = FLOW_AT + 1 + w.params.hydro.apply_after_steps;
        assert_eq!(w.pending_flow.as_ref().map(|p| p.apply_at), Some(at));
        assert!(w.current == before, "the snapshot changes nothing yet");
        w.step = at - 1;
        w.step();
        assert!(w.current == before, "nor the step before the field applies");
        assert!(w.pending_flow.is_some());
        w.step();
        assert!(w.current != before, "the colony is in the new field");
        assert!(w.pending_flow.is_none());
        assert!(
            w.events.iter().any(|e| matches!(e, Event::FlowRefreshed { step, .. } if *step == at)),
            "{:?}",
            w.events
        );
        // the colony slows the water where it stands
        assert!(w.speed_rock(ex, ey) < before.band_speed(ROCK_SLABS, ex, ey, None));
    }

    #[test]
    fn a_delivered_field_and_an_inline_solve_give_the_same_tank() {
        let (mut w, _, _) = world_before_the_snapshot();
        w.step();
        let (at, input) = {
            let (at, input) = w.flow_job().expect("a job is pending");
            (at, input.clone())
        };
        let mut delivered = w.clone();
        let (current, _, report) = crate::hydro::solve_flow(&input, &w.params.hydro, None);
        delivered.deliver_flow(at, current, report);
        assert!(delivered.flow_job().is_none(), "nothing left to solve");
        // a delivery for another step is ignored
        let mut stray = w.clone();
        stray.deliver_flow(
            at + 1,
            Current::still(w.grid.w, w.grid.h),
            crate::hydro::Report { iterations: 0, converged: true, residual: 0.0 },
        );
        assert!(stray.flow_job().is_some());
        for t in [&mut w, &mut delivered] {
            t.step = at - 1;
            for _ in 0..3 {
                t.step();
            }
        }
        assert!(w.current == delivered.current);
        assert_eq!(w.to_bytes(), delivered.to_bytes());
    }

    #[test]
    fn a_growing_colony_changes_tomorrows_field() {
        let (w, ex, ey) = world_before_the_snapshot();
        let small = w.flow_input();
        let mut grown = w.clone();
        stand_coral(&mut grown, Layer::Rock, (ex + 2) * FINE, ey * FINE, FINE);
        let big = grown.flow_input();
        assert!(big.corals.len() > small.corals.len());
        // the blocks: a share of the cell's four fine cells and the colony's depth around the
        // depth the page draws its layer at
        let c = &w.corals.colonies[0];
        let half = c.depth_m / 2.0 / w.cfg.depth_m;
        for b in &small.corals {
            assert_eq!(b.layer, Layer::Rock);
            assert!((b.depth_from - (DRAW_DEPTH[0] - half)).abs() < 1e-12);
            assert!((b.depth_to - (DRAW_DEPTH[0] + half)).abs() < 1e-12);
            assert!(b.share > 0.0 && b.share <= 1.0);
        }
        let (a, _, _) = crate::hydro::solve_flow(&small, &w.params.hydro, None);
        let (b, _, _) = crate::hydro::solve_flow(&big, &w.params.hydro, None);
        assert!(a.band_speed(ROCK_SLABS, ex + 2, ey, None) != b.band_speed(ROCK_SLABS, ex + 2, ey, None));
    }

    #[test]
    fn the_keeper_sets_a_turbine_and_the_water_is_solved_anew() {
        use crate::flow::PumpKind;
        let mut w = crate::testutil::small_world(2);
        let turbines: Vec<usize> =
            (0..w.equip.pumps.len()).filter(|&k| w.equip.pumps[k].kind == PumpKind::Turbine).collect();
        assert_eq!(turbines.len(), 2, "two turbines");
        w.apply(Command::SetTurbine { turbine: 1, turnover_per_h: 12.0 }).unwrap();
        let want = 12.0 * w.cfg.gross_litres() / 1000.0 / 3600.0;
        assert!((w.equip.pumps[turbines[1]].rate_m3_s - want).abs() < 1e-15);
        let job = w.flow_job().expect("a solve is pending");
        assert_eq!(job.0, w.step + 1 + w.params.hydro.apply_after_steps, "within the tank hour");
        assert!((job.1.pumps[turbines[1]].rate_m3_s - want).abs() < 1e-15, "the solve sees the new rate");
        // off is allowed; a turbine the tank has not, or a rate out of range, is refused
        w.apply(Command::SetTurbine { turbine: 0, turnover_per_h: 0.0 }).unwrap();
        assert_eq!(w.equip.pumps[turbines[0]].rate_m3_s, 0.0);
        assert!(matches!(w.apply(Command::SetTurbine { turbine: 2, turnover_per_h: 10.0 }), Err(CommandError::Refused(_))));
        let too_much = crate::equipment::MAX_TURBINE_TURNOVER + 1.0;
        assert!(w.apply(Command::SetTurbine { turbine: 0, turnover_per_h: too_much }).is_err());
        assert!(w.apply(Command::SetTurbine { turbine: 0, turnover_per_h: -1.0 }).is_err());
    }

    #[test]
    fn a_pump_in_new_sand_moves_to_water() {
        let mut w = new_world(2);
        let k = w.equip.pumps.iter().position(|p| p.kind == crate::flow::PumpKind::Turbine).unwrap();
        let (x, y) = (w.equip.pumps[k].x, w.equip.pumps[k].y);
        // the front bed rises over the turbine
        let mut kinds: Vec<CellKind> =
            (0..w.front.w * w.front.h).map(|i| w.front.kind(i % w.front.w, i / w.front.w)).collect();
        for yy in y..w.front.h {
            kinds[yy * w.front.w + x] = CellKind::Sand;
        }
        w.front = Grid::new(w.front.w, w.front.h, kinds);
        w.step = FLOW_AT;
        // (the snapshot alone: the world's slots no longer fit the changed bed)
        w.snapshot_flow();
        let moved = &w.equip.pumps[k];
        assert_eq!(moved.x, x);
        assert_eq!(moved.y, y - 1, "the nearest water of its layer: the cell above");
        assert_eq!(w.front.kind(moved.x, moved.y), CellKind::Water);
        assert!(
            w.events
                .iter()
                .any(|e| matches!(e, Event::PumpMoved { from, to, .. } if *from == (x, y) && *to == (x, y - 1)))
        );
        assert_eq!(w.pending_flow.as_ref().unwrap().input.as_ref().unwrap().pumps[k], *moved);
    }

    /// A pump whose own cell is water but whose solve cell (cells merged by `hydro.cell_merge`)
    /// counts as solid would blow nowhere: it is moved too, to where its jet runs.
    #[test]
    fn a_pump_in_a_solve_cell_that_counts_as_solid_moves() {
        let mut w = new_world(2);
        let k = w.equip.pumps.iter().position(|p| p.kind == crate::flow::PumpKind::Turbine).unwrap();
        let (x, y) = (w.equip.pumps[k].x, w.equip.pumps[k].y);
        let m = w.params.hydro.cell_merge;
        assert_eq!(m, 2);
        // the other cells of the turbine's merged block become sand; its own stays water
        let mut kinds: Vec<CellKind> =
            (0..w.front.w * w.front.h).map(|i| w.front.kind(i % w.front.w, i / w.front.w)).collect();
        for yy in (y / m) * m..(y / m + 1) * m {
            for xx in (x / m) * m..(x / m + 1) * m {
                if (xx, yy) != (x, y) {
                    kinds[yy * w.front.w + xx] = CellKind::Sand;
                }
            }
        }
        w.front = Grid::new(w.front.w, w.front.h, kinds);
        assert_eq!(w.front.kind(x, y), CellKind::Water);
        w.step = FLOW_AT;
        w.snapshot_flow();
        let moved = w.equip.pumps[k].clone();
        assert_ne!((moved.x, moved.y), (x, y), "moved out of the solid solve cell");
        let input = w.pending_flow.as_ref().unwrap().input.clone().unwrap();
        let g = crate::hydro::build(&input, &w.params.hydro);
        assert!(crate::hydro::jet_fits(&g, &moved), "its jet runs where it stands now");
        assert!(w.events.iter().any(|e| matches!(e, Event::PumpMoved { from, .. } if *from == (x, y))));
    }

    #[test]
    fn a_coral_patch_meets_the_water_at_its_own_depth() {
        let w = crate::testutil::coral_world(2);
        let water = w.coral_water(w.volumes().pool_m3, None);
        let c = &w.corals.colonies[0];
        let envs = w.patch_envs(0, &w.face_light(0), &water);
        let half = c.depth_m / 2.0 / w.cfg.depth_m;
        let d = DRAW_DEPTH[c.layer as usize];
        let mut checked = 0;
        for (cell, env) in c.cells.iter().zip(&envs) {
            let (ex, ey) = (cell.x as usize / FINE, cell.y as usize / FINE);
            let want = w.current.span_speed(d - half, d + half, ex, ey) as f64;
            assert_eq!(env.flow_m_s, want);
            checked += usize::from(want > 0.0);
        }
        assert!(checked > 0, "some patch stands in moving water");
    }

    #[test]
    fn a_new_coral_leaves_todays_water_as_it_is() {
        let mut w = new_world(2);
        let (ex, ey) = flowing_cell(&w);
        let (current, before) = (w.current.clone(), w.speeds()[0].clone());
        stand_coral(&mut w, Layer::Rock, ex * FINE, ey * FINE, FINE);
        assert!(w.current == current);
        assert_eq!(w.speeds()[0].speed, before.speed, "the filled cell keeps today's water until the day's solve");
    }

    #[test]
    fn one_fine_cell_does_not_block_the_flow() {
        let mut w = new_world(2);
        let (ex, ey) = flowing_cell(&w);
        let before = w.speeds()[0].clone();
        stand_coral(&mut w, Layer::Rock, ex * FINE, ey * FINE, 1);
        assert_eq!(w.speeds()[0].speed, before.speed, "one of four fine cells leaves the cell open");
        assert!(w.filled(Layer::Rock).iter().all(|f| !f));
    }

    #[test]
    fn a_new_world_has_a_current_in_every_slab() {
        let w = new_world(2);
        assert!(w.current.fits(w.grid.w, w.grid.h));
        for s in 0..crate::current::SLABS {
            let n = w.grid.w * w.grid.h;
            assert!(w.current.v[s * n..(s + 1) * n].iter().any(|v| *v != [0.0; 3]), "slab {s} moves");
        }
        // a layer's speed is the mean over its slabs
        let (ex, ey) = flowing_cell(&w);
        let mean = ROCK_SLABS.map(|s| w.current.speed(s, ex, ey)).sum::<f32>() / 3.0;
        assert!((w.speeds()[0].speed[ey * w.grid.w + ex] - mean).abs() < 1e-7);
        assert_eq!(w.speed_back(ex, ey), w.current.speed(6, ex, ey));
    }

    #[test]
    fn the_current_survives_save_and_load() {
        let w = new_world(2);
        let loaded = World::from_bytes(&w.to_bytes()).unwrap();
        loaded.check_shape().unwrap();
        assert!(loaded.current == w.current);
    }

    #[test]
    fn a_world_whose_current_does_not_fit_is_refused() {
        let mut w = new_world(2);
        w.current.v.pop();
        assert!(w.check_shape().unwrap_err().contains("the current"));
        let mut w = new_world(2);
        w.current.v[7][1] = f32::NAN;
        assert!(w.check_shape().unwrap_err().contains("the current"));
    }

    #[test]
    fn the_front_layer_has_a_current_of_its_own() {
        let w = new_world(2);
        let g = &w.grid;
        let mut checked = 0;
        for ey in 0..g.h {
            for ex in 0..w.front.w {
                if w.front.kind(ex, ey) == CellKind::Water {
                    assert_eq!(w.current_at(Layer::Front, ex, ey), w.current.band_vector(FRONT_SLABS, ex, ey));
                    assert_eq!(w.speed_front(ex, ey), w.current.band_speed(FRONT_SLABS, ex, ey, None));
                    checked += 1;
                } else {
                    assert_eq!(w.current_at(Layer::Front, ex, ey), [0.0; 3]);
                    assert_eq!(w.speed_front(ex, ey), 0.0);
                }
            }
        }
        assert!(checked > 0);
        assert_eq!(w.current_at(Layer::Rock, 3, 4), w.current.band_vector(ROCK_SLABS, 3, 4));
        // all cells of a layer at once, as one by one
        for layer in [Layer::Rock, Layer::Front] {
            let all = w.layer_current(layer);
            assert_eq!(all.len(), g.w * g.h);
            assert!((0..all.len()).step_by(7).all(|i| all[i] == w.current_at(layer, i % g.w, i / g.w)));
        }
    }

    #[test]
    fn a_colony_feels_the_mean_of_the_water_around_it() {
        let w = crate::testutil::coral_world(2);
        let v = w.colony_current(0);
        assert!(v != [0.0; 3]);
        let back = w.colony_current(2);
        assert!(back.iter().all(|c| c.is_finite()));
        // all at once, as one by one
        let all: Vec<[f32; 3]> = (0..w.corals.colonies.len()).map(|i| w.colony_current(i)).collect();
        assert_eq!(w.colony_currents(), all);
        assert!(w.corals.colonies.iter().any(|c| c.layer == Layer::Front));
        assert!(w.corals.colonies.iter().any(|c| c.layer == Layer::Rock));
    }

    #[test]
    fn a_reload_after_a_change_of_shape_continues_exactly() {
        let mut w = new_world(2);
        let (ex, ey) = flowing_cell(&w);
        w.step = FLOW_AT - 3;
        stand_coral(&mut w, Layer::Rock, ex * FINE, ey * FINE, FINE);
        w.step();
        let mut reloaded = World::from_bytes(&w.to_bytes()).unwrap();
        reloaded.check_shape().unwrap();
        for _ in 0..5 {
            w.step();
            reloaded.step();
        }
        assert_eq!(reloaded.to_bytes(), w.to_bytes());
    }

    /// A rock surface whose only water neighbour in the slice is the cell above it: its slot
    /// and cell.
    fn rock_under_water(g: &Grid) -> (usize, usize, usize) {
        let slot = (0..g.n_porous())
            .find(|s| {
                let (x, y) = g.slot_xy(*s);
                g.kind(x, y) == CellKind::Rock && !g.is_inside(*s) && g.water_faces(*s) == 1 && g.open_above(*s)
            })
            .unwrap();
        let (x, y) = g.slot_xy(slot);
        (slot, x, y)
    }

    /// What the slot `slot` exchanges with the open water per step, after a step.
    fn contact_of(w: &mut World, slot: usize) -> f64 {
        w.step();
        let cache = w.cache.as_ref().unwrap();
        cache.contacts.iter().find(|(s, _)| *s as usize == slot).map(|(_, k)| *k).unwrap()
    }

    #[test]
    fn rock_behind_coral_exchanges_less() {
        let mut w = new_world(2);
        let g = w.grid.clone();
        // a rock surface under open water that particles land on (where the water is calm)
        let [flow, _] = w.speeds();
        let landing: Vec<usize> =
            crate::transport::landing_sites_open(&g, &w.filled(Layer::Rock), &flow, &w.volumes(), &w.params)
                .iter()
                .map(|(s, _)| *s as usize)
                .collect();
        let slot = (0..g.n_porous())
            .find(|s| {
                let (x, y) = g.slot_xy(*s);
                g.kind(x, y) == CellKind::Rock
                    && !g.is_inside(*s)
                    && g.water_faces(*s) == 1
                    && g.open_above(*s)
                    && landing.contains(s)
            })
            .unwrap();
        let (x, y) = g.slot_xy(slot);
        let of = |w: &mut World, slot: usize| {
            let contact = contact_of(w, slot);
            let cache = w.cache.as_ref().unwrap();
            let lands = cache.landing.iter().any(|(s, _)| *s as usize == slot);
            let area = cache.surface.iter().find(|(s, _)| *s == slot).map(|(_, a)| *a);
            (contact, lands, area)
        };
        let (open, lands, area) = of(&mut w, slot);
        assert!(lands);
        stand_coral(&mut w, Layer::Rock, x * FINE, (y - 1) * FINE, FINE);
        let (behind, lands_now, area_now) = of(&mut w, slot);
        // the rock's back still meets the water in front of and behind it, and only that: half
        // of its outline less the face to each side, each through the boundary layer of the
        // current there
        let ph = &w.params.physics;
        let vol = w.volumes();
        let layer = |speed: f32| crate::transport::boundary_layer_m(speed as f64, &w.params);
        // (the water in front is the front layer's last slab, still where the front bed stands)
        let before = Flow::of_band(&w.current, FRONT_SLABS.end - 1..FRONT_SLABS.end, &w.front).speed[y * g.w + x];
        let sides = ph.d_solute * (ph.rock_sigma * vol.cell_m3 - vol.face_m2_of_cell) * crate::config::DT_S;
        let per_step = 0.5 * sides * (1.0 / layer(before) + 1.0 / layer(w.speed_back(x, y)));
        // (as the exact approach over one step, which the contact list holds)
        let water = vol.pore_water_m3[slot];
        let want = water * (1.0 - (-per_step / water).exp());
        assert!((behind / want - 1.0).abs() < 1e-12);
        assert!(behind < open, "{behind:?} vs {open:?}");
        assert!(!lands_now, "nothing lands on rock under a coral");
        assert!((area.unwrap() - area_now.unwrap() - 1.0).abs() < 1e-12, "one face less to settle on");
        w.check_finite().unwrap();
    }

    #[test]
    fn a_rock_face_meets_the_front_water() {
        let mut w = new_world(2);
        let g = w.grid.clone();
        let (slot, x, y) = rock_under_water(&g);
        let face = g.face_of(slot).unwrap();
        let (slow, slow_face) = (contact_of(&mut w, slot), contact_of(&mut w, face));
        // the water in front of that rock cell runs ten times as fast
        let i = ((FRONT_SLABS.end - 1) * g.h + y) * g.w + x;
        w.current.v[i] = w.current.v[i].map(|c| c * 10.0);
        assert!(w.current.v[i] != [0.0; 3]);
        w.cache = None;
        let fast = contact_of(&mut w, slot);
        assert!(fast > slow, "a faster current in front thins the boundary layer there: {fast} vs {slow}");
        let fast_face = contact_of(&mut w, face);
        assert!(fast_face > slow_face, "and the face's: {fast_face} vs {slow_face}");
    }

    #[test]
    fn a_front_coral_leaves_todays_water_alone() {
        let mut w = new_world(2);
        let before = w.speeds();
        // a whole cell of the front layer, in open water
        stand_coral(&mut w, Layer::Front, 40, 20, FINE);
        let now = w.speeds();
        assert_eq!(now[0].speed, before[0].speed, "the slice's water does not stand still for it");
        // nor the front layer's: the coral enters the water at the day's solve
        assert_eq!(now[1].speed, before[1].speed);
        assert!(w.speed_front(20, 10) > 0.0);
        // and it is in tomorrow's
        let input = w.flow_input();
        assert!(input.corals.iter().any(|b| b.layer == Layer::Front && (b.ex, b.ey) == (20, 10) && b.share == 1.0));
    }

    #[test]
    fn a_coral_patch_meets_the_speed_of_its_own_layer() {
        let w = new_world(2);
        let pool_m3 = w.volumes().pool_m3;
        let speeds = w.speeds();
        assert_eq!(speeds[0].speed, Flow::of_band(&w.current, ROCK_SLABS, &w.grid).speed);
        assert_eq!(speeds[1].speed, Flow::of_band(&w.current, FRONT_SLABS, &w.front).speed);
        assert!(speeds.iter().all(|f| f.speed.iter().all(|v| v.is_finite() && *v >= 0.0)));
    }

    /// A 4 × 4 block of front-layer fine cells in open water with rock of the slice behind
    /// every one of them, and below that rock's top, so that the face is lit from the side:
    /// its top left fine cell.
    fn front_of_the_rock(w: &World) -> (usize, usize) {
        let fine = w.fine(Layer::Front);
        let rock = |fx: usize, fy: usize| w.grid.kind(fx / FINE, fy / FINE) == CellKind::Rock;
        (0..w.grid.h * FINE - 4)
            .flat_map(|fy| (0..w.grid.w * FINE - 4).map(move |fx| (fx, fy)))
            .find(|&(fx, fy)| {
                fy >= 8
                    && (0..16).all(|i| {
                        let (x, y) = (fx + i % 4, fy + i / 4);
                        fine.is_water(x, y) && rock(x, y) && rock(x, y - 8)
                    })
            })
            .expect("a front face to stand on")
    }

    #[test]
    fn a_coral_on_the_front_of_the_rock_gets_no_more_than_the_face() {
        let mut w = new_world(2);
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        let (x0, y0) = front_of_the_rock(&w);
        stand_coral(&mut w, Layer::Front, x0, y0, 4);
        let i = w.corals.colonies.len() - 1;
        let fine = w.fine(Layer::Front);
        let lit = w.face_light(i);
        let mut capped = 0;
        for (k, cell) in w.corals.colonies[i].cells.iter().enumerate() {
            let (x, y) = (cell.x as usize, cell.y as usize);
            let open = w.light_front.at_face(&fine, &w.light_profile, x, y, &w.params);
            let face = w.faces.on_face(x, y, &w.light_profile[y]).unwrap();
            for b in 0..N_BANDS {
                assert_eq!(lit[k][b], open[b].min(face[b]), "cell {k}, band {b}");
            }
            capped += usize::from(lit[k][3] < open[3]);
        }
        assert!(capped > 0, "the rock shades the coral on its face");
        // the front layer's water itself keeps the open light
        assert_eq!(w.light_front.cell[(y0 - 1) * w.grid.w * FINE + x0], w.light_profile[y0 - 1]);
    }

    #[test]
    fn the_rock_faces_films_get_the_face_share() {
        let mut w = new_world(2);
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        let surface = w.surface_light();
        let rows = w.profile_rows();
        let (mut up, mut down) = (0, 0);
        for slot in 0..w.grid.n_porous() {
            let (x, y) = w.grid.slot_xy(slot);
            if let Some(share) = w.faces.at(x, y) {
                // the drawn face gets its share of the row's light, the back that times back_share
                let lit = (share * rows[y][3] as f64) as f32;
                let face = w.grid.face_of(slot).expect("every rock cell has a face slot");
                assert!(surface[face][3] >= lit, "face {face}: {} < {lit}", surface[face][3]);
                let back = (share * w.params.light.back_share * rows[y][3] as f64) as f32;
                assert!(surface[slot][3] >= back && surface[slot][3] <= surface[face][3], "back {slot}");
                up += usize::from(share > w.params.light.scatter);
                down += usize::from(share < w.params.light.scatter);
            } else {
                assert_ne!(w.grid.kind(x, y), CellKind::Rock, "every rock cell has a face");
            }
        }
        assert!(up > 0 && down > 0, "faces turned up get more than the even share, faces turned down less");
    }

    #[test]
    fn a_face_gets_the_face_light_and_its_back_a_share() {
        let mut w = new_world(2);
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        let (cells, rows, light) = (w.light_cells(), w.profile_rows(), w.surface_light());
        let back_share = w.params.light.back_share;
        let mut lit_more = 0;
        for (back, face) in w.grid.face_pairs() {
            let (back, face) = (back as usize, face as usize);
            let (x, y) = w.grid.slot_xy(back);
            let own = cells.at_slot(&w.grid, back, &w.params);
            let share = w.faces.at(x, y).unwrap();
            for b in 0..N_BANDS {
                assert_eq!(light[face][b], own[b].max((share * rows[y][b] as f64) as f32), "face {face}, band {b}");
                let shaded = (share * back_share * rows[y][b] as f64) as f32;
                assert_eq!(light[back][b], own[b].max(shaded), "back {back}, band {b}");
            }
            lit_more += usize::from(light[face][3] > light[back][3]);
        }
        assert!(lit_more > 0, "faces are lit more than their backs");
    }

    #[test]
    fn a_deep_face_lives() {
        let mut w = new_world(2);
        let diatoms = w.params.live_rock.c.iter().position(|c| *c > 0.0).expect("a seeded strain");
        // a rock cell too deep for live rock on its back
        let back = (0..w.grid.n_porous())
            .find(|&s| is_rock(&w, s) && w.grid.water_faces(s) == 0 && w.reg.strains[diatoms].pore_c[s] == 0.0)
            .expect("rock too deep for live rock");
        let face = w.grid.face_of(back).unwrap();
        let vol = w.volumes();
        let want = w.params.live_rock.c[diatoms] * vol.pore_water_m3[face];
        let got = w.reg.strains[diatoms].pore_c[face];
        assert!(want > 0.0 && (got - want).abs() <= 1e-15 * want, "its face is live rock: {got} vs {want}");
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        assert!(LightField::par(&w.surface_light()[face]) > 0.0, "and lit by day");
        let cache = w.build_cache();
        assert!(cache.contacts.iter().any(|(s, k)| *s as usize == face && *k > 0.0), "and meets the open water");
    }

    #[test]
    fn a_world_with_faces_keeps_its_books_over_twenty_steps() {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(12 * 3600);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        let start = w.inventory();
        let faces = w.grid.n_porous() + w.grid.n_inside()..w.grid.n_slots();
        let film =
            |w: &World| -> f64 { w.reg.strains.iter().map(|s| s.pore_c[faces.clone()].iter().sum::<f64>()).sum() };
        let before = film(&w);
        for _ in 0..20 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        assert!(before > 0.0 && film(&w) != before, "the faces' films live");
    }

    #[test]
    fn the_noon_light_in_front_of_the_rock_is_the_faces() {
        let w = new_world(2);
        let noon = crate::coral::place::NoonLight::of(&w);
        let (x0, y0) = front_of_the_rock(&w);
        let fw = w.grid.w * FINE;
        // the same row in front of open water holds the row's noon light
        let open_x = (0..fw)
            .find(|&x| w.grid.kind(x / FINE, y0 / FINE) == CellKind::Water && w.fine(Layer::Front).is_water(x, y0))
            .expect("open water in the row");
        let row = noon.light[1].cell[y0 * fw + open_x];
        let share = w.faces.at(x0 / FINE, y0 / FINE).unwrap();
        let got = noon.light[1].cell[y0 * fw + x0];
        for b in 0..N_BANDS {
            assert_eq!(got[b], row[b].min((share * row[b] as f64) as f32), "band {b}");
        }
    }

    #[test]
    fn a_lamp_command_relights_at_once() {
        let mut w = new_world(2); // midnight: the programme is dark
        w.equip.moon.levels = vec![0.0; 5];
        for _ in 0..7 {
            w.step();
        }
        assert!(w.light_profile[0].iter().all(|v| *v == 0.0), "dark before");
        let epoch = w.light_epoch;
        let n = w.n_slots();
        // the lamp held at full, between two light steps
        w.apply(Command::SetSchedule(crate::light::Schedule { points: vec![(0, vec![1.0; 5])] })).unwrap();
        assert_eq!(w.light_epoch, epoch + 1);
        assert!(w.light_profile[0][3] > 0.0, "lit at once");
        let after_command = w.light.clone();
        // and the next step's light, a light step or not, is the same light
        w.step();
        assert_eq!(w.light, after_command);
        assert!(w.slot_light(n).iter().any(|v| v[3] > 0.0));
        // a command that is no lamp's leaves the light alone
        let epoch = w.light_epoch;
        w.apply(Command::SetSkimmer { on: false }).unwrap();
        assert_eq!(w.light_epoch, epoch);
    }

    #[test]
    fn a_reloaded_tank_has_the_same_faces() {
        let w = new_world(2);
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.faces, w.faces);
        assert_ne!(w.faces, crate::faces::FaceShares::default());
    }

    #[test]
    fn a_front_coral_is_lit_by_the_front_field() {
        let mut w = new_world(2);
        let (x0, y0) = with_coral_block(&mut w, Layer::Front);
        let fw = w.grid.w * FINE;
        let s = w.params.light.scatter;
        // the front field holds the shadow, the slice's field does not
        let below = (y0 + 10) * fw + x0 + 1;
        assert_eq!(w.light_front.cell[y0 * fw + x0], [0.0; N_BANDS], "nothing inside the coral");
        // below it, in its shadow: more than the front share, less than the row's light
        for b in (0..N_BANDS).filter(|b| w.light_profile[y0 + 10][*b] > 0.0) {
            let (got, row) = (w.light_front.cell[below][b], w.light_profile[y0 + 10][b]);
            assert!(got >= (s * row as f64) as f32 && got < row, "band {b}: {got} vs {row}");
        }
        if w.fine(Layer::Rock).is_water(x0 + 1, y0 + 10) {
            assert_eq!(w.light.cell[below], w.light_profile[y0 + 10], "the slice is not shaded by it");
        }
        // the colony's faces: the top row takes the beam, the inner cells nothing
        let faces = w.face_light(0);
        assert_eq!(faces.len(), 16);
        assert_eq!(faces[1], w.light_profile[y0 - 1]);
        assert_eq!(faces[5], [0.0; N_BANDS]);
        for b in 0..N_BANDS {
            assert_eq!(faces[4][b], (s * w.light_profile[y0 + 1][b] as f64) as f32, "a side cell, band {b}");
        }
        // the step's cache holds the same
        w.step();
        assert_eq!(w.cache.as_ref().unwrap().face_light, vec![w.face_light(0)]);
        // the same block in the slice is lit by the slice's field
        let mut v = new_world(2);
        with_coral_block(&mut v, Layer::Rock);
        assert_eq!(v.light.cell[y0 * fw + x0], [0.0; N_BANDS]);
        assert_eq!(v.light_front.cell[y0 * fw + x0], v.light_profile[y0]);
        assert_eq!(v.face_light(0), faces);
        // a reloaded world has the shadow again
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.light_front.cell[below], w.light_front.cell[below]);
    }

    #[test]
    fn the_open_waters_mean_light_ignores_coral_cells() {
        let mut w = new_world(2);
        let noon = w.equip.lamp.output(&[1.0; 5]);
        w.relight(&noon);
        let before = w.pool_light();
        let (slice_sum, slice_cells) = w.light.sum_free(&w.fine(Layer::Rock));
        let (front_sum, front_cells) = w.light_front.sum_free(&w.fine(Layer::Front));
        let (_, y0) = with_coral_block(&mut w, Layer::Front);
        let (front_sum_now, front_cells_now) = w.light_front.sum_free(&w.fine(Layer::Front));
        assert_eq!(front_cells_now, front_cells - 16, "the block's cells are not open water");
        assert!(front_sum_now[3] < front_sum[3]);
        // the mean by hand: what the layers hold, over the cells that are water
        let rows = w.light_profile.len() as f64;
        let back_cells = BACK_SHARE * (w.grid.w * FINE) as f64;
        let cells = ROCK_SHARE * slice_cells as f64 + FRONT_SHARE * front_cells_now as f64 + back_cells * rows;
        let after = w.pool_light();
        for b in 0..N_BANDS {
            let open: f64 = w.light_profile.iter().map(|r| r[b] as f64).sum();
            let want = (ROCK_SHARE * slice_sum[b] + FRONT_SHARE * front_sum_now[b] + back_cells * open) / cells;
            assert!((after[b] as f64 - want).abs() <= 1e-6 * want, "band {b}");
        }
        // 16 cells high in the tank and their shadow: the mean moves a little, and down
        assert!(after[3] < before[3] && after[3] > 0.99 * before[3], "{} vs {}", after[3], before[3]);
        assert!(y0 < 40);
    }

    #[test]
    fn a_colony_counts_in_the_inventory_and_is_checked() {
        use crate::coral::testutil::{bare_colony, cell};
        let mut w = new_world(2);
        let before = w.inventory();
        let i = (0..w.grid.w * w.grid.h).find(|i| w.grid.kind(i % w.grid.w, i / w.grid.w) == CellKind::Water).unwrap();
        let (x, y) = (i % w.grid.w * FINE, i / w.grid.w * FINE);
        let mut colony = bare_colony(&mut w.corals, crate::config::Layer::Rock);
        colony.cells.push(cell(x, y, 0.5, 0.25));
        colony.skeleton_mol = 2.0;
        w.corals.colonies.push(colony);
        // not marked in the layer yet: the shape check names it
        assert!(w.check_shape().unwrap_err().contains("is marked 0 in its layer"));
        w.corals.occ[0].set(&w.grid, x, y, crate::coral::CORAL);
        w.check_shape().unwrap();
        w.check_finite().unwrap();
        let after = w.inventory();
        assert!((after.c - before.c - 2.75).abs() < 1e-9);
        assert!((after.ca - before.ca - 2.0).abs() < 1e-9);
        assert!(w.drift_since(before) > 0.0, "matter from nowhere shows as drift");
        w.corals.colonies[0].cells[0].sym_c = f64::NAN;
        assert!(w.check_finite().unwrap_err().contains("not a quantity"));
    }

    #[test]
    fn a_new_moon_night_skips_the_light() {
        let mut w = new_world(4);
        // the mean new moon of January 2000 fell at 14:19 UTC; ten hours east it is night
        w.clock = TankClock { start_unix_s: crate::light::NEW_MOON_UNIX_S, utc_offset_min: 600 };
        assert!(w.equip.moon.shines(w.clock.second_of_day(0)));
        assert_eq!(w.lamp_at(0), [0.0; N_BANDS]);
        w.step(); // the first light step puts the dark field in place
        assert!(w.light_profile.iter().all(|row| *row == [0.0; N_BANDS]));
        // a mark that any recomputation would wipe out
        w.light_profile[0][0] = 7.0;
        for _ in 0..2 * LIGHT_EVERY {
            w.step();
        }
        assert_eq!(w.light_profile[0][0], 7.0, "the light was not recomputed");
        assert!(w.light.cell.iter().all(|c| *c == [0.0; N_BANDS]));
        // a night at full moon (08:41 UTC, twelve hours east) is moonlit, and the light is computed
        let mut lit = new_world(4);
        lit.clock = TankClock {
            start_unix_s: crate::light::NEW_MOON_UNIX_S + (crate::light::SYNODIC_DAYS * 43_200.0) as i64,
            utc_offset_min: 720,
        };
        assert!(lit.equip.moon.shines(lit.clock.second_of_day(0)), "a full moon by night");
        lit.step();
        assert!(lit.light_profile[0][1] > 0.0);
    }

    #[test]
    fn a_fast_forward_and_the_clock_going_back_leave_a_sane_lamp() {
        let mut w = new_world(4);
        let phase = crate::light::moon_lit(w.clock.unix_s(w.step));
        w.shift_clock(-10 * 86_400);
        let earlier = crate::light::moon_lit(w.clock.unix_s(w.step));
        assert!((phase - earlier).abs() > 0.05, "ten days change the moon");
        for _ in 0..12 {
            w.step();
        }
        w.check_finite().unwrap();
        // far ahead (a fast forward of a century of steps) the lamp is still within its range
        let far = w.lamp_at(w.step + 100 * 365 * 8640);
        assert!(far.iter().all(|v| v.is_finite() && *v >= 0.0));
        // and a clock before the moon's epoch
        w.shift_clock(-(crate::light::NEW_MOON_UNIX_S + 86_400 * 365 * 40));
        for _ in 0..6 {
            w.step();
        }
        w.check_finite().unwrap();
        assert!(w.lamp_at(w.step).iter().all(|v| v.is_finite() && *v >= 0.0));
    }

    /// What a grazer and a prey strain lose and gain in one place holding `prey_c` of prey,
    /// of which `sheltered_c` is out of reach: (change of the prey, change of the grazer).
    fn grazing(prey_c: f64, sheltered_c: f64) -> (f64, f64) {
        let p = Params::default_params();
        let reg = seed_registry(1, 1.0, &p);
        let absorption: Vec<[f32; N_BANDS]> = reg.strains.iter().map(|s| pigment_absorption(s.pigment, &p)).collect();
        let x = [0.0f32; crate::net::N_IN];
        let present = vec![
            Present { local: 0, idx: 2, bio: prey_c, si: 0.0, expr: reg.strains[2].net.eval(&x) },
            Present { local: 1, idx: 6, bio: 1e-7, si: 0.0, expr: reg.strains[6].net.eval(&x) },
        ];
        let water = 1e-6;
        let mut conc = [0.0; N_FIELDS];
        conc[Field::O2 as usize] = 0.2;
        let env = CellEnv {
            conc,
            water_m3: water,
            light: [0.0; N_BANDS],
            temp_c: 25.0,
            total_c_m3: 0.0,
            prey_c: 0.0,
            sheltered_c,
            grip: 1.0,
        };
        let available = conc.map(|c| c * water);
        let (mut rates_buf, mut results) = (Vec::new(), Vec::new());
        place(&reg.strains, &absorption, &p, env, &available, &present, DT_S, &mut rates_buf, &mut results);
        (results[0].d_bio, results[1].d_bio)
    }

    #[test]
    fn grazers_reach_only_what_stands_out_of_the_shelter() {
        // 60 mol C per m3 of prey in 1e-6 m3 of pore water
        let (prey_open, grazer_open) = grazing(6e-5, 0.0);
        let (prey_part, grazer_part) = grazing(6e-5, 5e-5);
        let (prey_safe, grazer_safe) = grazing(6e-5, 6e-5);
        assert!(grazer_open > 0.0, "with prey in reach the grazer grows");
        assert!(prey_open < prey_part && prey_part < prey_safe, "{prey_open} {prey_part} {prey_safe}");
        assert!(grazer_safe < 0.0, "with all prey sheltered the grazer starves");
        assert!(grazer_part < grazer_open);
    }

    #[test]
    fn grazers_take_less_of_a_strain_that_holds_on() {
        // ammonia oxidisers hold on at 0.8, consumers at 0.5; equal amounts of both
        let losses = |grip: f64| {
            let p = Params::default_params();
            let reg = seed_registry(1, 1.0, &p);
            let absorption: Vec<[f32; N_BANDS]> =
                reg.strains.iter().map(|s| pigment_absorption(s.pigment, &p)).collect();
            let x = [0.0f32; crate::net::N_IN];
            let at = |idx: usize, bio: f64| Present { local: idx, idx, bio, si: 0.0, expr: reg.strains[idx].net.eval(&x) };
            let present = vec![at(0, 3e-5), at(2, 3e-5), at(6, 1e-6)];
            let water = 1e-6;
            let mut conc = [0.0; N_FIELDS];
            conc[Field::O2 as usize] = 0.2;
            let env = CellEnv {
                conc,
                water_m3: water,
                light: [0.0; N_BANDS],
                temp_c: 25.0,
                total_c_m3: 0.0,
                prey_c: 0.0,
                sheltered_c: 0.0,
                grip,
            };
            let (mut rates_buf, mut results) = (Vec::new(), Vec::new());
            place(
                &reg.strains,
                &absorption,
                &p,
                env,
                &conc.map(|c| c * water),
                &present,
                DT_S,
                &mut rates_buf,
                &mut results,
            );
            (results[0].d_bio, results[1].d_bio)
        };
        let (tight_open, loose_open) = losses(0.0);
        let (tight_film, loose_film) = losses(1.0);
        // moving into a film spares the one that holds on more than the loose one
        assert!(tight_film - tight_open > 1.5 * (loose_film - loose_open), "{tight_film} {loose_film}");
        assert!(tight_film > tight_open, "holding on protects");
    }

    #[test]
    fn a_new_world_is_clean_seawater_with_eight_strains() {
        let w = new_world(3);
        assert_eq!(w.step, 0);
        assert_eq!(w.reg.strains.len(), 8);
        let c = w.conc_pool();
        assert!((c[Field::Alk as usize] - 2.5).abs() < 1e-9);
        assert_eq!(c[Field::Tan as usize], 0.0);
        // pore water starts as the same seawater
        let slot = w.grid.n_porous() / 2;
        let pw = w.volumes().pore_water_m3[slot];
        assert!((w.pore.f[Field::Alk as usize][slot] / pw - 2.5).abs() < 1e-9);
        w.check_finite().unwrap();
        assert!(
            World::create(WorldConfig { length_cells: 10, depth_m: 0.3, seed: 1 }, Params::default_params(), 0)
                .is_err()
        );
    }

    /// Fed and by day, 50 -> 66: crosses the light steps at 54 and 60 and the creep step at 59.
    /// (Across a mutation step the thread count is checked by the strains test above.)
    #[test]
    fn thread_count_does_not_change_the_world() {
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| {
                let mut w = at_step(3, 50);
                w.shift_clock(12 * 3600);
                w.apply(Command::Feed { grams: 0.5 }).unwrap();
                for _ in 0..16 {
                    w.step();
                }
                w.to_bytes()
            })
        };
        let one = run(1);
        assert!(one == run(4), "1 and 4 threads differ");
        assert!(one == run(3), "1 and 3 threads differ");
    }

    /// On a poor film a copepod searches widely (design 2026-12-09, section 1): settled with its
    /// heading into the rock, as after swimming down, it still crawls on.
    #[test]
    fn a_copepod_on_a_poor_film_keeps_moving() {
        use crate::animal::rule::DIAL_NIGHT_LIGHT;
        use crate::animal::senses::tests::above_rock;
        let mut w = crate::testutil::small_world(3);
        w.current.v.iter_mut().for_each(|v| *v = [0.0; 3]);
        w.current.nu_t.iter_mut().for_each(|nu| *nu = 0.0);
        let ((rx, ry), _) = above_rock(&w);
        let mut a = crate::animal::tests::animal(0, rx as f32 + 0.5, ry as f32 + 0.5);
        a.on_surface = true;
        a.heading = std::f32::consts::FRAC_PI_2;
        a.dials = crate::animal::rule::starting_dials(&w.animals.defs[0].dials);
        a.dials.0[DIAL_NIGHT_LIGHT] = 0.0;
        w.animals = crate::animal::tests::animals(vec![a]);
        // the way it went, step by step (where it ends depends on the shape of the rock it is on)
        let (mut x, mut y, mut went) = (rx as f32 + 0.5, ry as f32 + 0.5, 0.0f32);
        for _ in 0..30 {
            w.step();
            let g = &w.animals.list[0];
            went += ((g.x - x).powi(2) + (g.y - y).powi(2)).sqrt();
            (x, y) = (g.x, g.y);
        }
        let far = went;
        assert!(far > 15.0, "{far} fine cells crawled in 30 steps");
    }

    /// Copepods turn at random on surfaces (design 2026-12-09): their turns come from their ids
    /// and the step, so the world is the same on any thread count.
    #[test]
    fn copepods_step_the_same_on_any_thread_count() {
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| {
                let mut w = crate::testutil::small_world_with_copepods(3);
                for _ in 0..3 {
                    w.step();
                }
                w.to_bytes()
            })
        };
        assert!(run(1) == run(4), "1 and 4 threads differ");
    }

    /// Each world here is made afresh (not cloned), as making it is part of what is checked.
    #[test]
    fn the_same_seed_gives_the_same_world_and_another_seed_another() {
        let run = |seed: u64| {
            let mut w = crate::testutil::new_small_world(seed);
            for _ in 0..12 {
                w.step();
            }
            w.to_bytes()
        };
        let eight = run(8);
        assert!(eight == run(8));
        assert!(eight != run(9));
    }

    /// Matter is conserved exactly in every step, so a few steps show it: fed and by day,
    /// 350 -> 370 crosses the light steps at 354, 360 and 366, and the creep and mutation step at
    /// 359. Under the default parameters nothing is born at the mutation step; births and culling
    /// are covered by
    /// `strains_are_born_die_out_and_are_culled_across_a_mutation_step_and_the_books_still_close`.
    /// (Over 30 tank days: `gate_conservation_30_days`.)
    #[test]
    fn matter_is_conserved_across_light_creep_and_mutation_steps() {
        let mut w = at_step(5, MUTATE_EVERY - 10);
        w.shift_clock(12 * 3600);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        let start = w.inventory();
        for _ in 0..20 {
            w.step();
        }
        let drift = w.drift_since(start);
        assert!(drift < 1e-12, "drift {drift}: {:?} -> {:?}", start, w.inventory());
        w.check_finite().unwrap();
    }

    /// 350 -> 370: crosses light steps, and the creep and mutation step at 359 with no strain.
    #[test]
    fn a_dead_tank_keeps_running() {
        let mut w = at_step(5, MUTATE_EVERY - 10);
        w.reg.strains.clear();
        let start = w.inventory();
        for _ in 0..20 {
            w.step();
        }
        w.check_finite().unwrap();
        assert_eq!(w.step, MUTATE_EVERY + 10);
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn the_smallest_tank_steps() {
        let mut w = new_world(0);
        for _ in 0..10 {
            w.step();
        }
        w.check_finite().unwrap();
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.60, seed: u64::MAX };
        let mut w = World::create(cfg, Params::default_params(), 0).unwrap();
        for _ in 0..10 {
            w.step();
        }
        w.check_finite().unwrap();
    }

    /// Long only by its making: the flow field of the largest tank takes half a minute.
    #[test]
    #[ignore = "long: the largest tank (834 cells, 0.6 m deep) is made and steps (its flow field alone takes half a minute)"]
    fn long_the_largest_tank_steps() {
        let cfg = WorldConfig { length_cells: 834, depth_m: 0.60, seed: u64::MAX };
        let mut w = World::create(cfg, Params::default_params(), 0).unwrap();
        for _ in 0..10 {
            w.step();
        }
        w.check_finite().unwrap();
    }

    #[test]
    fn rejected_command_leaves_the_world_untouched() {
        let mut w = new_world(1);
        let before = w.to_bytes();
        assert!(w.apply(Command::WaterChange { fraction: 5.0 }).is_err());
        assert!(w.apply(Command::Feed { grams: f64::NAN }).is_err());
        assert!(before == w.to_bytes());
    }

    #[test]
    fn a_water_changer_that_would_replace_all_the_water_every_step_is_refused() {
        let mut w = new_world(1);
        let before = w.to_bytes();
        let absurd = Command::SetWaterChanger { every_days: 0.0001, fraction: 1.0 };
        assert!(w.apply(absurd).is_err());
        assert!(w.apply(Command::SetWaterChanger { every_days: 7.0, fraction: 0.6 }).is_err());
        assert!(before == w.to_bytes());
        w.apply(Command::SetWaterChanger { every_days: 1.0 / 24.0, fraction: 0.1 }).unwrap();
        assert_eq!(w.equip.changer, WaterChanger { every_days: 1.0 / 24.0, fraction: 0.1 });
    }

    #[test]
    fn commands_take_effect_and_are_logged() {
        let mut w = new_world(1);
        w.apply(Command::SetTempTarget { celsius: 27.0 }).unwrap();
        w.apply(Command::SetSkimmer { on: false }).unwrap();
        w.apply(Command::SetLampLevelCap { channel: 3, cap: 0.25 }).unwrap();
        w.apply(Command::SetUtcOffset { minutes: 60 }).unwrap();
        w.apply(Command::SetAlkTarget { eq_m3: 3.0 }).unwrap();
        assert_eq!(w.equip.heater.target_c, 27.0);
        assert!(!w.equip.skimmer.on);
        assert_eq!(w.equip.lamp_caps[3], 0.25);
        assert_eq!(w.clock.utc_offset_min, 60);
        assert_eq!(w.equip.doser.alk_target, 3.0);
        let events = w.drain_events();
        assert_eq!(events.len(), 5);
        assert!(matches!(&events[0], Event::Command { step: 0, text } if text.contains("SetTempTarget")));
        assert!(w.drain_events().is_empty());
    }

    #[test]
    fn the_lamps_strength_is_set_within_its_limits() {
        let mut w = new_world(1);
        w.apply(Command::SetLampStrength { surface_par: 1500.0 }).unwrap();
        assert!((w.equip.lamp.strength() - 1500.0).abs() < 1e-9);
        for bad in [99.0, 2001.0, f64::NAN] {
            assert!(w.apply(Command::SetLampStrength { surface_par: bad }).is_err(), "{bad} was taken");
        }
        assert!((w.equip.lamp.strength() - 1500.0).abs() < 1e-9, "a refused strength changed the lamp");
        // the light follows at once: twice the strength, twice the light at the surface
        let noon = (0..8640u64)
            .step_by(60)
            .max_by(|a, b| w.lamp_at(*a).iter().sum::<f64>().total_cmp(&w.lamp_at(*b).iter().sum::<f64>()))
            .unwrap();
        let before = w.lamp_at(noon).iter().sum::<f64>();
        w.apply(Command::SetLampStrength { surface_par: 750.0 }).unwrap();
        assert!((w.lamp_at(noon).iter().sum::<f64>() * 2.0 - before).abs() < 1e-6 * before);
    }

    #[test]
    fn a_water_change_keeps_the_books() {
        let mut w = new_world(2);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        for _ in 0..10 {
            w.step();
        }
        let before = w.inventory();
        w.apply(Command::WaterChange { fraction: 0.3 }).unwrap();
        assert!(w.drift_since(before) < 1e-12);
        assert!(w.ledger.exported.c > 0.0 && w.ledger.imported.c > 0.0);
    }

    #[test]
    fn light_follows_the_clock() {
        let mut w = new_world(4); // starts at midnight UTC
        w.equip.moon.levels = vec![0.0; 5]; // a night without moonlight
        w.step();
        let dark: f32 = w.light.cell[5 * w.grid.w + 5].iter().sum();
        assert_eq!(dark, 0.0);
        w.apply(Command::SetUtcOffset { minutes: 12 * 60 }).unwrap(); // now it is noon
        for _ in 0..6 {
            w.step();
        }
        let noon: f32 = w.light.cell[5 * w.grid.w + 5].iter().sum();
        assert!(noon > 250.0, "noon light near the surface: {noon}");
    }

    /// Whether a porous slot is rock.
    fn is_rock(w: &World, slot: usize) -> bool {
        let (x, y) = w.grid.slot_xy(slot);
        w.grid.kind(x, y) == CellKind::Rock
    }

    #[test]
    fn surface_light_after_a_reload_in_the_dark_is_zero_then_follows_the_lamp() {
        let mut w = new_world(3); // starts at midnight UTC
        w.equip.moon.levels = vec![0.0; 5]; // a night without moonlight
        for _ in 0..12 {
            w.step();
        }
        let dir = crate::testutil::temp_dir("dark-reload");
        let path = dir.join("midnight.reef");
        crate::save::save(&w, &path).unwrap();
        let mut w = crate::save::load(&path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        let n = w.grid.n_porous();
        let dark = w.surface_light();
        assert_eq!(dark.len(), w.grid.n_slots(), "every slot of the slice, faces included");
        assert!(dark.iter().all(|v| *v == [0.0; N_BANDS]), "the reloaded tank is dark");
        let rock: Vec<usize> = (0..n).filter(|&s| is_rock(&w, s)).collect();
        assert!(rock.iter().any(|&s| w.grid.water_faces(s) == 0), "the tank has hidden rock");
        // morning: the clock's offset is a lamp command, so the light, and the profile with
        // it, follow at once, and stay after the next light step
        w.apply(Command::SetUtcOffset { minutes: 10 * 60 }).unwrap();
        assert!(w.surface_light().iter().any(|v| LightField::par(v) > 0.0), "lit at once");
        for _ in 0..6 {
            w.step();
        }
        let lit = w.surface_light();
        assert!(rock.iter().all(|&s| LightField::par(&lit[s]) > 0.0), "every rock surface is lit");
        assert!((0..n).any(|s| !is_rock(&w, s) && LightField::par(&lit[s]) > 0.0), "the sand bed is lit");
    }

    #[test]
    fn a_reload_in_daylight_off_a_light_step_changes_nothing() {
        // started at step 45, so that the light step at 48 lights the tank before the save at 51
        let mut unbroken = at_step(3, 45);
        unbroken.shift_clock(12 * 3600);
        unbroken.apply(Command::Feed { grams: 0.5 }).unwrap();
        while unbroken.step < 6 * 8 + 3 {
            unbroken.step();
        }
        assert!(unbroken.light_profile.iter().flatten().any(|v| *v > 0.0), "the lamp is on");
        let dir = crate::testutil::temp_dir("daylight-reload");
        let path = dir.join("noon.reef");
        crate::save::save(&unbroken, &path).unwrap();
        let mut reloaded = crate::save::load(&path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        // 51 -> 63: crosses a creep step (step % CREEP_EVERY == CREEP_EVERY - 1) and two light steps
        for _ in 0..12 {
            unbroken.step();
            reloaded.step();
        }
        assert!((51..63).any(|s| s % CREEP_EVERY == CREEP_EVERY - 1), "the run crosses a creep step");
        assert!(unbroken.to_bytes() == reloaded.to_bytes(), "a world reloaded in daylight must continue identically");
    }

    #[test]
    fn hidden_rock_films_photosynthesise_by_day() {
        let mut w = new_world(3);
        w.shift_clock(12 * 3600);
        let algae = 7; // green algae: photosynthesis only
        assert!(w.reg.strains[algae].has(Ability::Photo) && w.reg.strains[algae].n_abilities() == 1);
        // the shallowest rock surface with no water neighbour
        let hidden = (0..w.grid.n_porous())
            .filter(|&s| is_rock(&w, s) && w.grid.water_faces(s) == 0)
            .min_by_key(|&s| w.grid.slot_xy(s).1)
            .expect("the tank has hidden rock");
        let s = &mut w.reg.strains[algae];
        if s.pore_c[hidden] == 0.0 {
            s.pore_c[hidden] = 1e-8;
            s.active[hidden / BLOCK] = true;
        }
        let before = s.pore_c[hidden];
        w.step(); // step 0 computes the light
        let par = LightField::par(&w.surface_light()[hidden]);
        assert!(par > 0.0, "the hidden rock surface is lit after the first light step: PAR {par}");
        for _ in 1..12 {
            w.step();
        }
        let after = w.reg.strains[algae].pore_c[hidden];
        assert!(after > before, "the hidden film went from {before} to {after} mol C");
    }

    #[test]
    #[ignore = "long: over three tank days after a feeding the seeds settle and spread and the food turns into ammonia"]
    fn long_seeds_colonise_and_ammonia_appears_after_feeding() {
        let mut w = new_world(2);
        w.apply(Command::Feed { grams: 0.7 }).unwrap();
        for _ in 0..(3 * 8640) {
            w.step();
        }
        w.check_finite().unwrap();
        assert!(w.reg.strains.iter().any(|s| s.pore_c.iter().sum::<f64>() > 0.0), "nothing settled");
        assert!(w.conc_pool()[Field::Tan as usize] > 0.0, "no ammonia from the food");
        assert!(w.reg.strains.iter().any(|s| s.active.iter().any(|a| *a)));
    }

    #[test]
    fn a_new_world_is_seawater_in_every_layer() {
        let w = new_world(3);
        let vol = w.volumes();
        // the open water of the front, rock and back layers is one pool of seawater
        let all = (w.grid.w * w.grid.h) as f64;
        let cells = ROCK_SHARE * w.grid.n_water() as f64 + FRONT_SHARE * w.front.n_water() as f64 + BACK_SHARE * all;
        let want = CELL_M * CELL_M * w.cfg.depth_m * cells;
        assert!((vol.pool_m3 - want).abs() < 1e-12 * want);
        let pool = w.conc_pool();
        for f in [Field::Dic, Field::Alk, Field::Ca, Field::O2, Field::No3] {
            assert!(pool[f as usize] > 0.0);
            // (a glass tile behind the bed holds no water)
            for slot in (0..w.n_slots()).filter(|&s| vol.pore_water_m3[s] > 0.0) {
                let c = w.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
                assert!((c - pool[f as usize]).abs() <= 1e-12 * pool[f as usize], "{f:?} in slot {slot}");
            }
        }
    }

    #[test]
    fn the_open_waters_mean_light_weighs_the_layers() {
        let mut w = new_world(3);
        // the slice's water at 10, the front layer's at 20, the unshadowed light of every row
        // at 40; what rock and sand cells hold does not count
        let fw = w.grid.w * FINE;
        let paint = |field: &mut LightField, grid: &Grid, v: f32| {
            for (i, cell) in field.cell.iter_mut().enumerate() {
                let water = grid.kind(i % fw / FINE, i / fw / FINE) == CellKind::Water;
                *cell = if water { [v; N_BANDS] } else { [99.0; N_BANDS] };
            }
        };
        paint(&mut w.light, &w.grid, 10.0);
        paint(&mut w.light_front, &w.front, 20.0);
        w.light_profile.iter_mut().for_each(|row| *row = [40.0; N_BANDS]);
        let all = (w.grid.w * w.grid.h) as f64;
        let slice = ROCK_SHARE * w.grid.n_water() as f64;
        let front = FRONT_SHARE * w.front.n_water() as f64;
        let back = BACK_SHARE * all;
        let want = (10.0 * slice + 20.0 * front + 40.0 * back) / (slice + front + back);
        for v in w.pool_light() {
            assert!((v as f64 - want).abs() < 1e-4, "{v} vs {want}");
        }
        // with nothing in the way the three layers are lit alike
        w.light.cell.iter_mut().for_each(|c| *c = [40.0; N_BANDS]);
        w.light_front.cell.iter_mut().for_each(|c| *c = [40.0; N_BANDS]);
        let kinds = vec![CellKind::Water; w.grid.w * w.grid.h];
        w.grid = Grid::new(w.grid.w, w.grid.h, kinds.clone());
        w.front = Grid::new(w.grid.w, w.grid.h, kinds);
        assert_eq!(w.pool_light(), [40.0; N_BANDS]);
    }

    #[test]
    fn glass_slots_follow_the_front_layers() {
        let w = crate::testutil::small_world(7);
        let tiles = crate::glass::n_tiles(w.grid.w, w.grid.h);
        let g = w.glass_base();
        assert_eq!(g, w.grid.n_slots() + w.front.n_slots());
        assert_eq!(w.n_slots(), g + tiles);
        assert_eq!(w.slot_place(0), SlotPlace::Rock(0));
        assert_eq!(w.slot_place(w.grid.n_slots()), SlotPlace::Front(0));
        assert_eq!(w.slot_place(g), SlotPlace::Glass(0));
        assert_eq!(w.slot_place(g + tiles - 1), SlotPlace::Glass(tiles - 1));
        assert_eq!(w.pore.f[0].len(), w.n_slots());
        assert!(w.reg.strains.iter().all(|s| s.pore_c.len() == w.n_slots()));
        // glass starts bare, its water the same seawater as the open water's, without the
        // phosphate and silicate that new rock and sand leach
        assert!(w.reg.strains.iter().all(|s| s.pore_c[g..].iter().all(|&c| c == 0.0)));
        let vol = w.volumes();
        let conc = w.conc_pool();
        let open = (0..tiles).find(|&t| vol.pore_water_m3[g + t] > 0.0).expect("an open tile");
        for f in [Field::O2, Field::Dic, Field::Tan] {
            let held = w.pore.f[f as usize][g + open] / vol.pore_water_m3[g + open];
            assert!((held - conc[f as usize]).abs() <= 1e-9 * conc[f as usize].abs().max(1e-12), "{f:?}");
        }
        w.check_shape().unwrap();
    }

    #[test]
    fn glass_films_are_lit_by_day_and_dark_at_night() {
        let w = lit_world();
        let cache = w.build_cache();
        let (g, tiles) = (w.glass_base(), crate::glass::n_tiles(w.grid.w, w.grid.h));
        let front = w.light_front.coarsen(&w.fine(Layer::Front));
        let share = crate::faces::vertical_share(w.params.light.scatter) as f32;
        let mut lit = 0;
        for t in 0..tiles {
            let open: Vec<(usize, usize)> = crate::glass::tile_cells(t, w.grid.w, w.grid.h)
                .filter(|&(x, y)| w.front.kind(x, y) == CellKind::Water)
                .collect();
            let got = cache.slot_light[g + t];
            if open.is_empty() {
                assert_eq!(got, [0.0; N_BANDS], "a closed tile is dark");
                continue;
            }
            for b in 0..N_BANDS {
                let mean: f32 =
                    open.iter().map(|&(x, y)| front.cell[y * w.grid.w + x][b]).sum::<f32>() / open.len() as f32;
                assert!((got[b] - share * mean).abs() <= 1e-5 * (share * mean).max(1e-6), "tile {t} band {b}");
            }
            lit += usize::from(LightField::par(&got) > 0.0);
        }
        assert!(lit > 0, "the glass is lit by day");
        // with the lamp fully off the glass is dark, and its films still meet the water
        let mut off = w.clone();
        for channel in 0..off.equip.lamp_caps.len() {
            off.apply(Command::SetLampLevelCap { channel, cap: 0.0 }).unwrap();
        }
        let night = off.build_cache();
        assert!(night.slot_light[g..].iter().all(|l| *l == [0.0; N_BANDS]), "and dark with the lamp off");
        assert!(night.contacts.iter().any(|(s, _)| *s as usize >= g));
    }

    #[test]
    fn glass_films_meet_the_water_and_are_settled_on() {
        let w = crate::testutil::small_world(3);
        let cache = w.build_cache();
        let (g, tiles) = (w.glass_base(), crate::glass::n_tiles(w.grid.w, w.grid.h));
        for t in 0..tiles {
            let open = crate::glass::open_share(&w.front, None, t) > 0.0;
            let contacts = cache.contacts.iter().filter(|(s, k)| *s as usize == g + t && *k > 0.0).count();
            assert_eq!(contacts, usize::from(open), "tile {t}");
            assert_eq!(cache.surface.iter().any(|(s, a)| *s == g + t && *a > 0.0), open, "tile {t}");
        }
        let below = |a: u32, b: u32| (a as usize) < g && (b as usize) < g;
        assert!(cache.pairs.iter().all(|&(a, b)| below(a, b)), "no pair reaches the glass");
        assert!(cache.diffusion.iter().chain(&cache.mix).chain(&cache.creep_inside).all(|&(a, b, _)| below(a, b)));
        assert!(cache.landing.iter().chain(&cache.lifting).all(|&(s, _)| (s as usize) < g));
    }

    #[test]
    fn a_film_on_the_glass_grows_and_the_books_close() {
        let mut w = lit_world();
        let g = w.glass_base();
        let t = (0..crate::glass::n_tiles(w.grid.w, w.grid.h))
            .find(|&t| crate::glass::open_share(&w.front, None, t) == 1.0)
            .unwrap();
        let photo = w.reg.strains.iter().position(|s| s.has(crate::strain::Ability::Photo)).unwrap();
        w.reg.strains[photo].pore_c[g + t] = 1e-7;
        w.reg.strains[photo].active.iter_mut().for_each(|a| *a = true);
        let start = w.inventory();
        for _ in 0..12 {
            w.step();
        }
        assert_ne!(w.reg.strains[photo].pore_c[g + t], 1e-7, "the film lives");
        w.check_finite().unwrap();
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn wiping_the_glass_puts_its_film_in_the_water() {
        let mut w = crate::testutil::small_world(7);
        let g = w.glass_base();
        w.reg.strains[0].pore_c[g] = 2e-7;
        w.reg.strains[1].pore_c[g + 1] = 1e-7;
        let water = w.pore.f[Field::O2 as usize][g];
        let (start, pom) = (w.inventory(), w.pool[Field::PomC as usize]);
        w.apply(Command::WipeGlass {}).unwrap();
        assert!(w.reg.strains.iter().all(|s| s.pore_c[g..].iter().all(|&c| c == 0.0)), "the glass is clean");
        assert!((w.pool[Field::PomC as usize] - pom - 3e-7).abs() < 1e-18);
        assert_eq!(w.pore.f[Field::O2 as usize][g], water, "the glass's water stays");
        assert!(w.drift_since(start) < 1e-12);
        assert!(matches!(w.drain_events().last(), Some(Event::Command { .. })));
        // a clean pane gives nothing
        let pool = w.pool;
        w.apply(Command::WipeGlass {}).unwrap();
        assert_eq!(w.pool, pool);
        assert!(w.drift_since(start) < 1e-12);
    }

    // the first `cells_closed` cells of an open front tile with a film turned to rock: the world
    // after, the tile, its water before and the inventory before
    fn close_tile(cells_closed: usize) -> (World, usize, f64, Elements) {
        let mut w = crate::testutil::small_world(3);
        let t = (0..crate::glass::n_tiles(w.grid.w, w.grid.h))
            .find(|&t| crate::glass::open_share(&w.front, None, t) == 1.0)
            .expect("an open tile");
        let g = w.glass_base();
        w.reg.strains[0].pore_c[g + t] = 3e-8;
        let water = w.volumes().pore_water_m3[g + t];
        let start = w.inventory();
        let cells: Vec<(usize, usize)> = crate::glass::tile_cells(t, w.grid.w, w.grid.h).take(cells_closed).collect();
        w.turn_to_rock(Layer::Front, &cells);
        (w, t, water, start)
    }

    #[test]
    fn a_tile_partly_closed_by_rock_keeps_its_concentrations() {
        let before = crate::testutil::small_world(3);
        let (mut w, t, water, start) = close_tile(15);
        let g = w.glass_base();
        let vol = w.volumes();
        assert!((vol.pore_water_m3[g + t] - water / 16.0).abs() < 1e-15 * water, "a sixteenth of the water is left");
        let conc = |w: &World, slot: usize, water: f64| w.pore.f[Field::O2 as usize][slot] / water;
        let was = conc(&before, before.glass_base() + t, water);
        assert!(
            (conc(&w, g + t, vol.pore_water_m3[g + t]) - was).abs() < 1e-9 * was,
            "the oxygen's concentration holds"
        );
        assert_eq!(w.reg.strains[0].pore_c[g + t], 3e-8, "the film stays on what is left open");
        assert!(w.drift_since(start) < 1e-12);
        for _ in 0..3 {
            w.step();
        }
        w.check_finite().unwrap();
    }

    #[test]
    fn a_tile_closed_by_rock_gives_its_film_and_water_to_the_tank() {
        let (mut w, t, _, start) = close_tile(16);
        let g = w.glass_base();
        assert_eq!(w.volumes().pore_water_m3[g + t], 0.0);
        assert!((0..N_DISSOLVED).all(|f| w.pore.f[f][g + t] == 0.0), "nothing is left in no water");
        assert!(w.reg.strains.iter().all(|s| s.pore_c[g + t] == 0.0), "the film went into the water");
        assert!(w.drift_since(start) < 1e-12);
        for _ in 0..3 {
            w.step();
        }
        w.check_finite().unwrap();
    }

    #[test]
    fn front_rock_keeps_the_glass_films() {
        let mut w = crate::testutil::small_world(3);
        let (x, y) = crate::testutil::frag_site(&w, 0, Layer::Front, 0, 0);
        w.add_frag(0, 0, Layer::Front, x, y).unwrap();
        kill(&mut w, 0);
        let tile = 5;
        let g = w.glass_base();
        w.reg.strains[0].pore_c[g + tile] = 3e-8;
        let water = w.pore.f[Field::O2 as usize][g + tile];
        let start = w.inventory();
        assert!(w.skeleton_to_rock());
        let g2 = w.glass_base();
        assert!(g2 > g, "the front layer gained slots");
        assert_eq!(w.reg.strains[0].pore_c[g2 + tile], 3e-8);
        assert_eq!(w.pore.f[Field::O2 as usize][g2 + tile], water);
        assert!(w.drift_since(start) < 1e-12);
        w.check_shape().unwrap();
    }

    #[test]
    fn front_slots_follow_the_rock_layers() {
        let w = new_world(3);
        let (rock, front) = (w.grid.n_slots(), w.front.n_slots());
        assert!(front > 0, "the front layer has a sand bed");
        assert_eq!(w.front, front_bed(&w.grid));
        assert_eq!(w.slot_base(Layer::Rock), 0);
        assert_eq!(w.slot_base(Layer::Front), rock);
        assert_eq!(w.glass_base(), rock + front);
        assert_eq!(w.n_slots(), rock + front + crate::glass::n_tiles(w.grid.w, w.grid.h));
        assert_eq!(w.place_of(0), (Layer::Rock, 0));
        assert_eq!(w.place_of(rock - 1), (Layer::Rock, rock - 1));
        assert_eq!(w.place_of(rock), (Layer::Front, 0));
        assert_eq!(w.place_of(rock + front - 1), (Layer::Front, front - 1));
        assert_eq!(w.layer_grid(Layer::Front), &w.front);
        assert_eq!(w.layer_grid(Layer::Rock), &w.grid);
        // every vector indexed by slot covers both layers and the glass
        let vol = w.volumes();
        let n = w.n_slots();
        assert_eq!(vol.pore_water_m3.len(), n);
        assert!(w.pore.f.iter().all(|f| f.len() == n));
        assert!(w.reg.strains.iter().all(|s| s.pore_c.len() == n));
        w.check_shape().unwrap();
        // the bed starts as the slice's sand starts: seawater with the sand's phosphate and
        // silicate, and no films
        let pool = w.conc_pool();
        let s = &w.params.start;
        for slot in rock..rock + front {
            let c = |f: Field| w.pore.f[f as usize][slot] / vol.pore_water_m3[slot];
            assert!((c(Field::Po4) - s.sand_po4).abs() <= 1e-12 * s.sand_po4);
            assert!((c(Field::Si) - s.sand_si).abs() <= 1e-12 * s.sand_si);
            assert!((c(Field::Ca) - pool[Field::Ca as usize]).abs() <= 1e-12 * pool[Field::Ca as usize]);
            assert!(w.reg.strains.iter().all(|strain| strain.pore_c[slot] == 0.0));
        }
    }

    #[test]
    fn check_shape_names_a_wrong_front_layer() {
        let good = new_world(3);
        let mut w = good.clone();
        w.front = Grid::new(w.grid.w, w.grid.h, vec![CellKind::Water; w.grid.w * w.grid.h]);
        assert!(w.check_shape().unwrap_err().contains("front layer"));
        let mut w = good.clone();
        w.light_front.cell[5][2] = f32::NAN;
        assert!(w.check_finite().unwrap_err().contains("light of the front layer"));
    }

    #[test]
    fn the_pool_counts_the_front_water_only_above_the_bed() {
        let w = new_world(3);
        let all = (w.grid.w * w.grid.h) as f64;
        let bed = w.front.n_porous() as f64;
        let column = CELL_M * CELL_M * w.cfg.depth_m;
        let want = column * (ROCK_SHARE * w.grid.n_water() as f64 + FRONT_SHARE * (all - bed) + BACK_SHARE * all);
        assert!((w.volumes().pool_m3 - want).abs() <= 1e-12 * want);
        // with a bed, less than a front layer of water alone
        let no_bed = Volumes::new(&w.cfg, &w.grid, &w.params, 1.0).pool_m3;
        assert!((no_bed - want - column * FRONT_SHARE * bed).abs() <= 1e-12 * want);
    }

    #[test]
    fn no_pair_joins_the_layers() {
        let w = new_world(3);
        let cache = w.build_cache();
        let base = w.grid.n_slots() as u32;
        let same = |a: u32, b: u32| (a < base) == (b < base);
        assert!(cache.pairs.iter().all(|&(a, b)| same(a, b)));
        assert!(cache.diffusion.iter().all(|&(a, b, _)| same(a, b)));
        assert!(cache.mix.iter().all(|&(a, b, _)| same(a, b)));
        // and each list reaches into the front bed
        let n = w.n_slots() as u32;
        assert!(cache.pairs.iter().any(|&(a, b)| a >= base && b < n));
        assert!(cache.diffusion.iter().any(|&(a, _, _)| a >= base));
        assert!(cache.mix.iter().any(|&(a, _, _)| a >= base));
        assert!(cache.contacts.iter().any(|&(s, _)| s >= base && s < n));
        assert!(cache.landing.iter().any(|&(s, _)| s >= base && s < n));
        assert!(cache.surface.iter().any(|&(s, _)| s >= base as usize && s < n as usize));
        // a front sand top settles over one face of the front layer's depth
        let (top, faces) = *cache.surface.iter().find(|&&(s, _)| s >= base as usize).unwrap();
        let (_, local) = w.place_of(top);
        let want = w.front.water_faces(local) as f64 * FRONT_SHARE / ROCK_SHARE;
        assert!((faces - want).abs() < 1e-12, "{faces} vs {want}");
        // the front bed's diffusion is that of sand over a face as deep as the front layer
        let ph = &w.params.physics;
        let deep = cache
            .diffusion
            .iter()
            .find(|&&(a, b, _)| {
                a >= base
                    && w.front.water_faces((a - base) as usize) == 0
                    && w.front.water_faces((b - base) as usize) == 0
            })
            .unwrap();
        let want = ph.d_solute * ph.porosity_sand * ph.porosity_sand * w.cfg.face_m2_of(Layer::Front) / CELL_M * DT_S;
        assert!((deep.2 - want).abs() <= 1e-12 * want, "{} vs {want}", deep.2);
    }

    #[test]
    fn a_front_sand_cell_takes_oxygen_from_the_pool() {
        let mut p = Params::default_params();
        p.live_rock.c = [0.0; 8];
        p.live_rock.dead_c = 0.0;
        let mut w = World::create(small(3), p, 0).unwrap();
        w.reg.strains.clear();
        let o2 = Field::O2 as usize;
        let base = w.grid.n_slots();
        w.pore.f[o2][base..].iter_mut().for_each(|a| *a = 0.0);
        let top = base + (0..w.front.n_slots()).find(|&s| w.front.open_above(s)).unwrap();
        let buried = base + (0..w.front.n_slots()).find(|&s| w.front.water_faces(s) == 0).unwrap();
        // the exchange alone, as the step does it
        let cache = w.build_cache();
        let pool_before = w.pool[o2];
        let rock_before: f64 = w.pore.f[o2][..base].iter().sum();
        crate::transport::exchange_with(&cache.contacts, &cache.vol, &mut w.pore, &mut w.pool);
        let gained: f64 = w.pore.f[o2][base..].iter().sum();
        let rock_gained = w.pore.f[o2][..base].iter().sum::<f64>() - rock_before;
        assert!(w.pore.f[o2][top] > 0.0, "the bed's top takes oxygen from the water");
        assert_eq!(w.pore.f[o2][buried], 0.0, "a buried cell has no contact");
        let lost = pool_before - w.pool[o2];
        assert!((lost - gained - rock_gained).abs() <= 1e-12 * pool_before, "{lost} vs {gained} + {rock_gained}");
        assert!(gained > 0.0);
    }

    #[test]
    fn films_can_settle_on_the_front_bed() {
        let mut p = Params::default_params();
        p.live_rock.c = [0.0; 8];
        p.live_rock.dead_c = 0.0;
        let mut w = World::create(small(3), p, 0).unwrap();
        let base = w.grid.n_slots();
        assert!(w.reg.strains.iter().all(|s| s.pool_c > 0.0 && s.pore_c.iter().all(|c| *c == 0.0)));
        // fewer steps than a creep interval: only the water can have put cells anywhere
        for _ in 0..30 {
            w.step();
        }
        let top = base + (0..w.front.n_slots()).find(|&s| w.front.open_above(s)).unwrap();
        let buried = base + (0..w.front.n_slots()).find(|&s| w.front.water_faces(s) == 0).unwrap();
        assert!(w.reg.strains.iter().any(|s| s.pore_c[top] > 0.0), "drifting cells attach to the front bed's top");
        assert!(w.reg.strains.iter().all(|s| s.pore_c[buried] == 0.0), "and not below it");
    }

    #[test]
    fn the_front_bed_is_lit_from_above() {
        let mut w = new_world(3);
        w.shift_clock(12 * 3600);
        w.step();
        assert!(w.light_profile[0][5] > 0.0, "the lamp is on");
        let base = w.grid.n_slots();
        let light = w.slot_light(w.n_slots());
        let rows = w.profile_rows();
        let mut tops = 0;
        for s in 0..w.front.n_slots() {
            let (x, y) = w.front.slot_xy(s);
            if w.front.open_above(s) {
                // nothing but the bed's own rise shades the front layer: the water above the
                // bed has its row's light, less the part of the direct light that a
                // higher part of the bed beside it takes
                for b in 0..N_BANDS {
                    let (got, row) = (light[base + s][b], rows[y - 1][b]);
                    assert!(got <= row && got >= 0.7 * row, "front sand at ({x}, {y}), band {b}: {got} vs {row}");
                }
                tops += 1;
            } else if w.front.water_faces(s) == 0 {
                assert_eq!(light[base + s], [0.0; N_BANDS], "buried front sand at ({x}, {y})");
            }
        }
        assert!(tops >= w.grid.w, "every column has a top");
        // and the front layer's water is lit like the back layer's, by the row's light, above
        // the bed's highest point; lower down the bed's rises may take some direct light
        let fw = w.front.w * FINE;
        let crest = (0..w.front.h).find(|&y| (0..w.front.w).any(|x| w.front.kind(x, y) != CellKind::Water)).unwrap();
        for (i, cell) in w.light_front.cell.iter().enumerate() {
            if w.front.kind(i % fw / FINE, i / fw / FINE) == CellKind::Water {
                if i / fw < crest * FINE {
                    assert_eq!(*cell, w.light_profile[i / fw]);
                } else {
                    assert!(cell[3] <= w.light_profile[i / fw][3]);
                }
            }
        }
    }

    #[test]
    fn matter_is_conserved_with_a_front_bed() {
        let mut w = new_world(4);
        w.shift_clock(12 * 3600);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        let start = w.inventory();
        for _ in 0..1000 {
            w.step();
        }
        w.check_finite().unwrap();
        let base = w.grid.n_slots();
        assert!(w.reg.strains.iter().any(|s| s.pore_c[base..].iter().any(|c| *c > 0.0)), "films live on the front bed");
        assert!(w.pore.f[Field::PomC as usize][base..].iter().any(|a| *a > 0.0), "particles land on it");
        let drift = w.drift_since(start);
        assert!(drift < 1e-12, "drift {drift}");
    }

    #[test]
    fn a_new_world_has_seawater_in_its_insides() {
        let w = new_world(3);
        let vol = w.volumes();
        let pool = w.conc_pool();
        assert!(w.grid.n_inside() > 100);
        for inside in w.grid.n_porous()..w.grid.n_slots() {
            for f in [Field::O2, Field::Dic, Field::Ca] {
                let c = w.pore.f[f as usize][inside] / vol.pore_water_m3[inside];
                let want = pool[f as usize];
                assert!((c - want).abs() <= 1e-12 * want, "inside {inside} {}: {c} vs {want}", f.name());
            }
        }
    }

    #[test]
    fn insides_hold_matter_and_the_books_close() {
        let mut w = new_world(5);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        // consumers and dead material in every inside, so that metabolism runs there
        let vol = w.volumes();
        for inside in w.grid.n_porous()..w.grid.n_slots() {
            let water = vol.pore_water_m3[inside];
            w.reg.strains[2].pore_c[inside] = 1.0 * water;
            w.pore.f[Field::PomC as usize][inside] += 10.0 * water;
        }
        refresh_active(&mut w.reg);
        let held = |w: &World| w.reg.strains[2].pore_c[w.grid.n_porous()..w.grid.n_slots()].iter().sum::<f64>();
        let before = held(&w);
        let start = w.inventory();
        // 50 -> 70: crosses the creep step at 59, where films creep between surfaces and insides
        w.step = 50;
        for _ in 0..20 {
            w.step();
        }
        let drift = w.drift_since(start);
        assert!(drift < 1e-12, "drift {drift}");
        w.check_finite().unwrap();
        let after = held(&w);
        assert!(after > 0.0 && after != before, "the insides' consumers live: {before} -> {after}");
    }

    /// Carbon of every strain in every rock inside, by strain and slot.
    fn inside_biomass(w: &World) -> Vec<Vec<f64>> {
        let insides = w.grid.n_porous()..w.grid.n_porous() + w.grid.n_inside();
        w.reg.strains.iter().map(|s| s.pore_c[insides.clone()].to_vec()).collect()
    }

    /// The small world of `seed` at `step`, fed and by day, with consumers, nitrate breathers
    /// and dead material in every rock inside, so that the insides' metabolism has work to do.
    fn busy_insides(seed: u64, step: u64) -> World {
        let mut w = at_step(seed, step);
        w.shift_clock(12 * 3600);
        w.apply(Command::Feed { grams: 0.5 }).unwrap();
        let vol = w.volumes();
        for inside in w.grid.n_porous()..w.grid.n_slots() {
            let water = vol.pore_water_m3[inside];
            w.reg.strains[2].pore_c[inside] = 1.0 * water;
            w.reg.strains[3].pore_c[inside] = 0.5 * water;
            w.pore.f[Field::PomC as usize][inside] += 10.0 * water;
            w.pore.f[Field::DomLC as usize][inside] += 0.05 * water;
        }
        refresh_active(&mut w.reg);
        w
    }

    /// 0 -> 12: the films inside the rock change on the steps 5 and 11 and on no other. (Films
    /// creep between surface and inside only on a creep step, the next at 59; nothing settles
    /// into an inside from the water.)
    #[test]
    fn insides_live_on_every_sixth_step_only() {
        let mut w = busy_insides(3, 0);
        for step in 0..12u64 {
            let before = inside_biomass(&w);
            w.step();
            let changed = inside_biomass(&w) != before;
            assert_eq!(changed, step % INSIDE_EVERY == INSIDE_EVERY - 1, "step {step}");
        }
    }

    /// A strain living in one rock inside alone: the growth of that inside's minute is counted
    /// whole for mutation, and as a sixth of it where the strain's best place is looked for.
    #[test]
    fn an_insides_minute_counts_as_ten_seconds_for_the_best_place() {
        let mut w = at_step(3, INSIDE_EVERY - 1);
        let vol = w.volumes();
        let inside = w.grid.n_porous() + 7;
        let water = vol.pore_water_m3[inside];
        let consumers = 2;
        let s = &mut w.reg.strains[consumers];
        s.pool_c = 0.0;
        s.pore_c.fill(0.0);
        s.pore_c[inside] = 0.1 * water;
        w.pore.f[Field::DomLC as usize][inside] += 0.05 * water;
        refresh_active(&mut w.reg);
        w.step();
        let (grown, best) = (w.growth_c[consumers], w.best_amount[consumers]);
        assert!(grown > 0.0, "the consumers grew");
        assert_eq!(w.best_slot[consumers], Some(inside));
        assert!((best * INSIDE_EVERY as f64 - grown).abs() <= 1e-12 * grown, "{best} against {grown}");
    }

    /// A lone rock inside as one place: consumers, nitrate breathers and ammonia oxidisers in
    /// water with food, a little oxygen, nitrate and ammonia. Advanced `times` times by `dt_s`,
    /// each time from the state the last left; returns the carbon of each strain and the
    /// dissolved food at the end, and what they were at the start.
    fn lone_inside(dt_s: f64, times: usize) -> ([f64; 4], [f64; 4]) {
        let p = Params::default_params();
        let reg = seed_registry(1, 1.0, &p);
        let absorption: Vec<[f32; N_BANDS]> = reg.strains.iter().map(|s| pigment_absorption(s.pigment, &p)).collect();
        let x = [0.0f32; crate::net::N_IN];
        let water = 1.5e-6;
        let mut conc = [0.0; N_FIELDS];
        for (f, c) in [
            (Field::DomLC, 0.05),
            (Field::DomLN, 0.005),
            (Field::DomLP, 0.0005),
            (Field::O2, 0.05),
            (Field::No3, 0.05),
            (Field::Tan, 0.01),
            (Field::Po4, 0.001),
            (Field::Dic, 2.0),
            (Field::Alk, 2.3),
        ] {
            conc[f as usize] = c;
        }
        let mut available = conc.map(|c| c * water);
        // ammonia oxidisers, consumers, nitrate breathers: 0.02, 0.2 and 0.1 mol C per m3,
        // few enough that neither step is held back by the rule of the half
        let mut bio = [0.02 * water, 0.2 * water, 0.1 * water];
        let idx = [0usize, 2, 3];
        let state =
            |bio: &[f64; 3], available: &[f64; N_FIELDS]| [bio[0], bio[1], bio[2], available[Field::DomLC as usize]];
        let start = state(&bio, &available);
        let (mut rates_buf, mut results) = (Vec::new(), Vec::new());
        for _ in 0..times {
            let present: Vec<Present> = (0..3)
                .map(|l| Present { local: l, idx: idx[l], bio: bio[l], si: 0.0, expr: reg.strains[idx[l]].net.eval(&x) })
                .collect();
            let env = CellEnv {
                conc: available.map(|a| a / water),
                water_m3: water,
                light: [0.0; N_BANDS],
                temp_c: 25.0,
                total_c_m3: bio.iter().sum::<f64>() / water,
                prey_c: 0.0,
                sheltered_c: p.microbe.graze_refuge * water,
                grip: 1.0,
            };
            let (d_field, _) =
                place(&reg.strains, &absorption, &p, env, &available, &present, dt_s, &mut rates_buf, &mut results);
            for f in 0..N_FIELDS {
                available[f] += d_field[f];
            }
            for l in 0..3 {
                bio[l] += results[l].d_bio;
            }
        }
        (state(&bio, &available), start)
    }

    /// Six steps of ten seconds against one of a minute: what each strain gained or lost, and
    /// what was taken of the food, agree within 1% (so the carbon itself agrees far closer).
    #[test]
    fn a_strided_inside_matches_one_long_step() {
        let (short, start) = lone_inside(DT_S, INSIDE_EVERY as usize);
        let (long, _) = lone_inside(INSIDE_EVERY as f64 * DT_S, 1);
        for k in 0..4 {
            let (d_short, d_long) = (short[k] - start[k], long[k] - start[k]);
            assert!(d_short != 0.0, "quantity {k} changes");
            assert!((d_long - d_short).abs() <= 0.01 * d_short.abs(), "quantity {k}: {d_short} against {d_long}");
            assert!((long[k] - short[k]).abs() <= 1e-4 * short[k], "quantity {k}: {} against {}", short[k], long[k]);
        }
    }

    /// The rule that no more than half of anything is taken in one step holds for a step of a
    /// minute as for one of ten seconds: a film that ten seconds do not limit, and that would
    /// take more than all the food in a minute, takes half of it and no more.
    #[test]
    fn a_long_step_takes_no_more_than_half_of_anything() {
        let p = Params::default_params();
        let reg = seed_registry(1, 1.0, &p);
        let absorption: Vec<[f32; N_BANDS]> = reg.strains.iter().map(|s| pigment_absorption(s.pigment, &p)).collect();
        let x = [0.0f32; crate::net::N_IN];
        let water = 1.5e-6;
        let mut conc = [0.0; N_FIELDS];
        conc[Field::DomLC as usize] = 1e-3;
        conc[Field::O2 as usize] = 0.2;
        conc[Field::Tan as usize] = 0.01;
        conc[Field::Po4 as usize] = 0.001;
        conc[Field::Dic as usize] = 2.0;
        conc[Field::Alk as usize] = 2.3;
        let available = conc.map(|c| c * water);
        // a film of consumers: 3 mol C per m3
        let present = vec![Present { local: 0, idx: 2, bio: 3.0 * water, si: 0.0, expr: reg.strains[2].net.eval(&x) }];
        let taken = |dt_s: f64| {
            let env = CellEnv {
                conc,
                water_m3: water,
                light: [0.0; N_BANDS],
                temp_c: 25.0,
                total_c_m3: 3.0,
                prey_c: 0.0,
                sheltered_c: 0.0,
                grip: 1.0,
            };
            // lysis returns dissolved food; without it the change of the food is the uptake alone
            let mut p = p.clone();
            p.organic.lysis_labile = 0.0;
            p.organic.lysis_pom += Params::default_params().organic.lysis_labile;
            let (mut rates_buf, mut results) = (Vec::new(), Vec::new());
            let (d_field, _) =
                place(&reg.strains, &absorption, &p, env, &available, &present, dt_s, &mut rates_buf, &mut results);
            for f in 0..N_FIELDS {
                assert!(d_field[f] >= -0.5 * available[f] * (1.0 + 1e-12), "field {f} overdrawn in {dt_s} s");
            }
            -d_field[Field::DomLC as usize] / available[Field::DomLC as usize]
        };
        let (short, long) = (taken(DT_S), taken(INSIDE_EVERY as f64 * DT_S));
        assert!(short > 0.1 && short < 0.5, "ten seconds are not limited: {short}");
        assert!(6.0 * short > 1.0, "a minute unlimited would take more than there is: {short}");
        assert!((long - 0.5).abs() < 1e-9, "a minute takes half: {long}");
    }

    /// Matter is conserved exactly in every step, so 120 steps of the small world show it (fed
    /// and by day, its insides busy), 300 -> 420: 20 steps of the insides, the creep steps at
    /// 359 and 419 and the mutation step at 359. (Over 30 tank days: `gate_conservation_30_days`.)
    #[test]
    fn strides_keep_the_books() {
        let mut w = busy_insides(5, 300);
        let before = inside_biomass(&w);
        let start = w.inventory();
        for _ in 0..120 {
            w.step();
        }
        let drift = w.drift_since(start);
        assert!(drift < 1e-12, "drift {drift}: {:?} -> {:?}", start, w.inventory());
        w.check_finite().unwrap();
        assert!(inside_biomass(&w) != before, "the insides lived");
    }

    /// 2 -> 14, started between two steps of the insides: crosses their steps at 5 and 11 and
    /// the light steps at 6 and 12.
    #[test]
    fn strides_are_repeatable_on_any_thread_count() {
        let run = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| {
                let mut w = busy_insides(3, 2);
                let before = inside_biomass(&w);
                for _ in 0..12 {
                    w.step();
                }
                assert!(inside_biomass(&w) != before, "the insides lived");
                w.to_bytes()
            })
        };
        let one = run(1);
        for threads in [2, 3, 4, 7] {
            assert!(one == run(threads), "1 and {threads} threads differ");
        }
    }

    /// Saved at step 8, between the insides' steps at 5 and 11, and at every other phase of
    /// the six: the reloaded world continues byte for byte. The phase is the step counter's
    /// alone, so nothing of it is in the file.
    #[test]
    fn a_reload_between_two_steps_of_the_insides_changes_nothing() {
        let dir = crate::testutil::temp_dir("stride-reload");
        let path = dir.join("between.reef");
        let mut unbroken = busy_insides(3, 0);
        for saved_at in [8u64, 9, 10, 11, 12, 13] {
            while unbroken.step < saved_at {
                unbroken.step();
            }
            crate::save::save(&unbroken, &path).unwrap();
            let mut reloaded = crate::save::load(&path).unwrap();
            let mut ahead = unbroken.clone();
            for _ in 0..7 {
                ahead.step();
                reloaded.step();
            }
            assert!(ahead.to_bytes() == reloaded.to_bytes(), "saved at step {saved_at}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_film_on_a_back_is_crowded_against_the_cell_water_less_its_face() {
        let w = new_world(3);
        let cache = w.build_cache();
        let p = &w.params;
        // φ·V, a whole rock cell, less the face's crowding water φ·A_face/σ
        let face_crowd = p.physics.porosity_rock * cache.vol.face_m2_of_cell / p.physics.rock_sigma;
        let cell_water = p.physics.porosity_rock * cache.vol.cell_m3 - face_crowd;
        let surface = (0..w.grid.n_porous())
            .find(|&s| is_rock(&w, s) && w.reg.strains.iter().filter(|st| st.pore_c[s] > 0.0).count() > 1)
            .expect("a rock surface with live rock films");
        let b = surface / BLOCK;
        let (s0, n) = w.block_span(b);
        let c = surface - s0;
        let locals = w.block_locals(b);
        let water = &cache.vol.pore_water_m3[s0..s0 + n];
        let crowd = &cache.vol.crowd_m3[s0..s0 + n];
        assert!((crowd[c] - cell_water).abs() <= 1e-15 * cell_water);
        assert!(water[c] < 0.5 * crowd[c], "the surface holds only part of the cell's water");
        let sense = w.block_sense(s0, n, water, crowd, &cache.slot_par[s0..s0 + n], &locals);
        let carbon: f64 = w.reg.strains.iter().map(|st| st.pore_c[surface]).sum();
        assert!((sense.total[c] - carbon).abs() <= 1e-15 * carbon);
        // dissolved matter per the slot's own water
        let o2 = w.pore.f[Field::O2 as usize][surface] / water[c];
        assert_eq!(sense.conc[c][Field::O2 as usize], o2);
        // the network's density inputs: total and own per the whole cell's pore water
        let want = shared_inputs(&sense.conc[c], cache.slot_par[surface], w.temp_c, carbon / cell_water);
        for k in 0..N_IN {
            if k != IN_OWN {
                assert_eq!(sense.x[k][c], want[k], "input {k}");
            }
        }
        let mut x = sense.x.clone();
        let strain = &w.reg.strains[locals[0]];
        let _ = World::block_outputs(strain, s0, n, crowd, &mut x);
        assert_eq!(x[IN_OWN][c], own_density_input(strain.pore_c[surface] / cell_water));
        // what `rates` is handed: room, prey density, grazer crowding and shelter per φ·V
        let env = w.film_env(&cache, surface, sense.conc[c], sense.total[c]);
        assert!((env.total_c_m3 - carbon / cell_water).abs() <= 1e-12 * env.total_c_m3, "{}", env.total_c_m3);
        assert_eq!(env.water_m3, cell_water);
        assert_eq!(env.sheltered_c, p.microbe.graze_refuge * cell_water);
        assert_eq!(env.conc[Field::O2 as usize], o2);
    }

    #[test]
    fn nitrate_breathers_grow_in_an_anoxic_inside() {
        let breathers = 3; // nitrate breathers: oxygen or nitrate
        let mut w = new_world(3);
        assert!(w.reg.strains[breathers].has(Ability::Denit));
        let ki_o2 = w.params.microbe.kin(Ability::Denit as usize).ki_o2;
        let vol = w.volumes();
        // the deepest rock inside (the slots after the insides are the drawn faces)
        let inside = (w.grid.n_porous()..w.grid.n_slots())
            .filter(|&s| w.grid.is_inside(s))
            .max_by_key(|&s| w.grid.cell_of(s).1)
            .unwrap();
        let surface = w.grid.surface_of(inside);
        let face = w.grid.face_inside_pairs().into_iter().find(|&(_, i)| i as usize == inside).map(|(f, _)| f as usize);
        assert!(face.is_some(), "every rock cell has a drawn face");
        let water = vol.pore_water_m3[inside];
        w.pore.f[Field::DomLC as usize][inside] = 1.0 * water;
        w.pore.f[Field::No3 as usize][inside] = 1.0 * water;
        let s = &mut w.reg.strains[breathers];
        if s.pore_c[inside] == 0.0 {
            s.pore_c[inside] = 1e-3 * vol.crowd_m3[inside];
        }
        s.active[inside / BLOCK] = true;
        let before = s.pore_c[inside];
        // Anoxic and free of N2 at the start of every step: the inside and its neighbours, its
        // surface and its drawn face, are emptied of both, so any N2 found in the inside at the
        // end was made in this rock cell by denitrification (the anoxic surface's can diffuse in
        // within the step).
        for _ in 0..20 {
            for slot in [Some(inside), Some(surface), face].into_iter().flatten() {
                w.pore.f[Field::O2 as usize][slot] = 0.0;
                w.pore.f[Field::N2 as usize][slot] = 0.0;
            }
            w.step();
        }
        let after = w.reg.strains[breathers].pore_c[inside];
        let o2 = w.pore.f[Field::O2 as usize][inside] / water;
        let n2 = w.pore.f[Field::N2 as usize][inside];
        assert!(o2 < ki_o2, "the inside stayed anoxic: O2 {o2} mol/m3, ki_o2 {ki_o2}");
        assert!(n2 > 0.0, "nitrate was breathed to N2: {n2} mol");
        assert!(after > before, "the nitrate breathers went from {before} to {after} mol C");
    }

    #[test]
    fn insides_never_receive_cells_from_the_water() {
        let mut p = Params::default_params();
        p.live_rock.c = [0.0; 8];
        p.live_rock.dead_c = 0.0;
        let mut w = World::create(small(3), p, 0).unwrap();
        let cache = w.build_cache();
        assert!(cache.surface.iter().all(|&(s, _)| !w.is_inside(s)), "no inside is listed for settling");
        // fewer steps than a creep interval: only the water can have put cells anywhere
        for _ in 0..59 {
            w.step();
        }
        let porous = w.grid.n_porous();
        let hidden = (0..porous).find(|&s| is_rock(&w, s) && w.grid.water_faces(s) == 0).unwrap();
        assert!(w.reg.strains.iter().any(|s| s.pore_c[hidden] > 0.0), "hidden rock surfaces are settled");
        let insides = porous..porous + w.grid.n_inside();
        for s in &w.reg.strains {
            assert!(s.pore_c[insides.clone()].iter().all(|c| *c == 0.0), "strain {} reached an inside", s.id);
        }
        // the faces are settled from the water in front of the rock
        let faces = porous + w.grid.n_inside()..w.grid.n_slots();
        assert!(w.reg.strains.iter().any(|s| s.pore_c[faces.clone()].iter().any(|c| *c > 0.0)), "faces are settled");
    }

    #[test]
    fn check_shape_names_a_short_inside_list() {
        let good = new_world(3);
        good.check_shape().unwrap();
        let (porous, slots) = (good.grid.n_porous(), good.n_slots());
        let broken = |edit: &dyn Fn(&mut World)| {
            let mut w = good.clone();
            edit(&mut w);
            w.check_shape().expect_err("a world without its insides is refused")
        };
        let err = broken(&|w| w.pore.f[Field::O2 as usize].truncate(porous));
        assert!(err.contains("pore water O2") && err.contains(&slots.to_string()), "{err}");
        let err = broken(&|w| w.reg.strains[3].pore_c.truncate(porous));
        assert!(err.contains("strain 3") && err.contains(&slots.to_string()), "{err}");
        assert_ne!(porous.div_ceil(BLOCK), slots.div_ceil(BLOCK));
        let err = broken(&|w| w.reg.strains[1].active.truncate(porous.div_ceil(BLOCK)));
        assert!(err.contains("strain 1") && err.contains("blocks"), "{err}");
        let err = broken(&|w| w.light_profile.pop().map(|_| ()).unwrap());
        assert!(err.contains("light profile") && err.contains(&HEIGHT_FINE.to_string()), "{err}");
        let err = broken(&|w| w.best_slot[0] = Some(slots));
        assert!(err.contains("best growth"), "{err}");
        let mut inside_best = good.clone();
        inside_best.best_slot[0] = Some(slots - 1);
        inside_best.check_shape().unwrap();
    }

    mod plumes {
        use super::*;
        use crate::plume::{CALLS, Own, PLUME_FIELDS, plume_index};

        fn calls() -> usize {
            CALLS.with(|c| c.get())
        }

        /// A plume of `values` (per plume field) everywhere in both bands, of which colony
        /// `own` (if any) gave all at its own cells.
        fn uniform_plume(w: &World, values: [f32; N_PLUME], own: Option<u32>) -> Plume {
            let (gw, gh) = (w.grid.w, w.grid.h);
            let diff = (0..2 * gw * gh).flat_map(|_| values).collect();
            let own = own
                .map(|id| {
                    let c = w.corals.colonies.iter().find(|c| c.id == id).unwrap();
                    let band = c.layer as usize;
                    let mut cells: Vec<u32> = c
                        .cells
                        .iter()
                        .map(|k| ((band * gh + k.y as usize / FINE) * gw + k.x as usize / FINE) as u32)
                        .collect();
                    cells.sort_unstable();
                    cells.dedup();
                    vec![Own { colony: id, cells: cells.into_iter().map(|c| (c, values)).collect() }]
                })
                .unwrap_or_default();
            Plume { w: gw, h: gh, diff, own }
        }

        /// The plume field values for the pool fields given, 0 elsewhere.
        fn values(of: &[(Field, f32)]) -> [f32; N_PLUME] {
            let mut v = [0.0; N_PLUME];
            for (f, x) in of {
                v[plume_index(*f as usize).unwrap()] = *x;
            }
            v
        }

        /// What every patch of colony `i` meets in the water now.
        fn met(w: &World, i: usize) -> Vec<[f64; N_FIELDS]> {
            let pool_m3 = w.volumes().pool_m3;
            let water = w.coral_water(pool_m3, None);
            w.patch_envs(i, &w.face_light(i), &water).iter().map(|e| e.conc).collect()
        }

        #[test]
        fn a_patch_in_a_calcifying_neighbours_plume_meets_a_lower_saturation() {
            let mut w = before_the_days_end();
            let pool_m3 = w.volumes().pool_m3;
            let omega_of = |w: &World| {
                let water = w.coral_water(pool_m3, None);
                (water.2.open, w.patch_envs(0, &w.face_light(0), &water)[0].omega)
            };
            let (open, met) = omega_of(&w);
            assert_eq!(met, open, "without a plume: the open water's");
            // a neighbour took alkalinity, inorganic carbon and calcium as calcifying does: 2 : 1 : 1
            let conc = |f: Field| w.pool[f as usize] / pool_m3;
            let (alk, dic, ca) = (conc(Field::Alk), conc(Field::Dic), conc(Field::Ca));
            let took = 0.02 * alk;
            w.plume = uniform_plume(
                &w,
                values(&[
                    (Field::Alk, -took as f32),
                    (Field::Dic, -(took / 2.0) as f32),
                    (Field::Ca, -(took / 2.0) as f32),
                ]),
                None,
            );
            let (open_now, met) = omega_of(&w);
            assert_eq!(open_now, open, "the open water is as it was");
            assert!(met < open, "{met} against {open}");
            // and it is what the carbonate system gives for that water, to within the slope's error
            let ph = &w.params.physics;
            let exact = crate::carbonate::solve(
                dic - took / 2.0,
                alk - took,
                ca - took / 2.0,
                w.temp_c,
                ph.salinity,
                ph.rho_sw,
            )
            .omega_arag;
            assert!((met - exact).abs() < 0.02 * (open - exact), "{met} against {exact} (open {open})");
        }

        /// `coral_world` at the fourth step before the end of its first day, a step of the
        /// bodies (`step % COR_EVERY == 2`).
        fn before_the_days_end() -> World {
            let mut w = crate::testutil::coral_world(5);
            w.step = STEPS_PER_DAY - 4;
            assert_eq!(w.step % COR_EVERY, 2);
            w
        }

        #[test]
        fn an_aquarium_with_corals_has_a_plume_after_its_day() {
            let mut w = before_the_days_end();
            assert!(w.plume.is_empty(), "nothing before the first day's end");
            let start = calls();
            for _ in 0..3 {
                w.step();
            }
            assert!(!w.plume_day.sums.is_empty() && w.plume_day.secs > 0.0, "the day is counted");
            assert!(w.plume.is_empty());
            w.step(); // the day's last step
            assert_eq!(calls(), start + 1, "worked out once");
            assert!(!w.plume.is_empty());
            assert!(w.plume.fits(w.grid.w, w.grid.h));
            assert_eq!(w.plume_day, PlumeDay::default(), "the next day counts anew");
            // where the colonies stand their plume differs from the pool's water
            let c = &w.corals.colonies[0];
            let (x, y) = (c.cells[0].x as usize / FINE, c.cells[0].y as usize / FINE);
            assert!(PLUME_FIELDS.iter().any(|f| w.plume.at(c.layer, x, y, *f) != 0.0));
            w.check_shape().unwrap();
            w.check_finite().unwrap();
            // and the plumes are saved
            let back = World::from_bytes(&w.to_bytes()).unwrap();
            assert_eq!(back.plume, w.plume);
        }

        #[test]
        fn no_corals_no_plume() {
            let mut w = crate::testutil::small_world(5);
            w.step = STEPS_PER_DAY - 2;
            let start = calls();
            w.step();
            w.step();
            assert!(w.plume.is_empty());
            assert_eq!(calls(), start, "nothing is worked out");
            // corals that are all dead give none either
            let mut w = before_the_days_end();
            for c in &mut w.corals.colonies {
                c.alive = false;
            }
            w.plume = uniform_plume(&w, values(&[(Field::O2, 1e-3)]), None);
            w.step = STEPS_PER_DAY - 1;
            w.step();
            assert!(w.plume.is_empty(), "yesterday's plume does not outlive its corals");
            assert_eq!(calls(), start);
        }

        #[test]
        fn off_in_the_hatchery() {
            let mut w = before_the_days_end();
            w.plumes = false;
            let water = w.held_water();
            let start = calls();
            for _ in 0..4 {
                w.step_corals_only(&water);
            }
            assert_eq!(w.step % STEPS_PER_DAY, 0, "the day has ended");
            assert!(w.plume.is_empty());
            assert_eq!(w.plume_day, PlumeDay::default(), "nothing is even counted");
            assert_eq!(calls(), start, "nothing is worked out");
        }

        #[test]
        fn a_colony_does_not_meet_its_own_plume() {
            let mut w = crate::testutil::coral_world(5);
            let pool = w.conc_pool();
            let id = w.corals.colonies[0].id;
            w.plume = uniform_plume(&w, values(&[(Field::O2, 1e-2), (Field::Tan, 1e-4)]), Some(id));
            for conc in met(&w, 0) {
                assert_eq!(conc, pool, "colony {id} meets the pool's water only");
            }
            let other = met(&w, 1);
            assert!(!other.is_empty());
            for conc in other {
                assert!((conc[Field::O2 as usize] - pool[Field::O2 as usize] - 1e-2).abs() < 1e-9);
                assert!((conc[Field::Tan as usize] - pool[Field::Tan as usize] - 1e-4).abs() < 1e-9);
                assert_eq!(conc[Field::No2 as usize], pool[Field::No2 as usize]);
            }
        }

        #[test]
        fn films_meet_it() {
            let mut w = crate::testutil::coral_world(5);
            let (o2, po4) = (plume_index(Field::O2 as usize).unwrap(), plume_index(Field::Po4 as usize).unwrap());
            w.plume = uniform_plume(&w, values(&[(Field::O2, 2e-3), (Field::Po4, -1e-5)]), None);
            let cache = w.build_cache();
            assert_eq!(cache.contact_excess.len(), cache.contacts.len());
            // a uniform plume is met as it is by every film that faces water
            let mut faced = 0;
            for e in &cache.contact_excess {
                if e[o2] != 0.0 {
                    faced += 1;
                    assert!((e[o2] - 2e-3).abs() < 1e-9 && (e[po4] + 1e-5).abs() < 1e-12, "{e:?}");
                }
            }
            assert!(faced > cache.contacts.len() / 2, "{faced} of {}", cache.contacts.len());
            // without a plume nothing is laid over the water
            w.plume = Plume::default();
            assert!(w.build_cache().contact_excess.is_empty());
        }

        #[test]
        fn it_never_makes_a_concentration_negative() {
            let mut w = crate::testutil::coral_world(5);
            let pool = w.conc_pool();
            let po4 = pool[Field::Po4 as usize] as f32;
            w.plume = uniform_plume(&w, values(&[(Field::Po4, -10.0 * po4), (Field::Tan, -1.0)]), None);
            for i in 0..w.corals.colonies.len() {
                for conc in met(&w, i) {
                    assert_eq!(conc[Field::Po4 as usize], 0.0);
                    assert_eq!(conc[Field::Tan as usize], 0.0);
                    assert!(conc.iter().all(|c| *c >= 0.0));
                }
            }
            for _ in 0..12 {
                w.step();
            }
            w.check_finite().unwrap();
        }

        /// 30 steps with a strong plume close the books as well as without one.
        #[test]
        fn the_books_do_not_notice() {
            let plain = crate::testutil::coral_world(5);
            let pool = plain.conc_pool();
            let strong = values(&[
                (Field::O2, 0.5 * pool[Field::O2 as usize] as f32),
                (Field::Dic, 0.1 * pool[Field::Dic as usize] as f32),
                (Field::Tan, 3.0 * pool[Field::Tan as usize] as f32),
                (Field::Po4, -0.9 * pool[Field::Po4 as usize] as f32),
                (Field::DomLC, 2.0 * pool[Field::DomLC as usize] as f32),
            ]);
            let drift = |mut w: World| {
                let start = w.inventory();
                for _ in 0..30 {
                    w.step();
                }
                (w.drift_since(start), w)
            };
            let mut with = plain.clone();
            with.plume = uniform_plume(&with, strong, Some(with.corals.colonies[0].id));
            let (d_plain, plain) = drift(plain);
            let (d_with, with) = drift(with);
            assert!(d_plain < 1e-12 && d_with < 1e-12, "drift {d_plain} without, {d_with} with");
            assert_ne!(plain.pool, with.pool, "the plume changed what was exchanged");
        }

        #[test]
        fn a_saved_tank_ends_its_day_as_an_unbroken_run() {
            let mut w = before_the_days_end();
            for _ in 0..2 {
                w.step();
            }
            let mut back = World::from_bytes(&w.to_bytes()).unwrap();
            assert_eq!(back.plume_day, w.plume_day);
            for _ in 0..2 {
                w.step();
                back.step();
            }
            assert!(!w.plume.is_empty());
            assert!(back.to_bytes() == w.to_bytes());
        }

        #[test]
        fn a_plume_that_does_not_fit_is_refused() {
            let mut w = crate::testutil::coral_world(5);
            w.plume = uniform_plume(&w, values(&[(Field::O2, 1e-3)]), None);
            w.check_shape().unwrap();
            w.plume.diff.pop();
            assert!(w.check_shape().unwrap_err().contains("plumes"));
            w.plume = uniform_plume(&w, values(&[(Field::O2, f32::NAN)]), None);
            assert!(w.check_shape().is_err());
            w.plume = Plume::default();
            w.plume_day.secs = f64::NAN;
            assert!(w.check_finite().is_err());
        }
    }

    #[test]
    fn copepods_follow_their_rule() {
        use crate::animal::rule::{DIAL_NIGHT_LIGHT, DIAL_RISE_HEIGHT};
        use crate::animal::senses::tests::above_rock;
        let base = crate::testutil::small_world(3);
        let ((rx, ry), _) = above_rock(&base);
        let start = crate::animal::rule::starting_dials(&base.animals.defs[0].dials);
        // of copepods for whom everything is night, some let go of the rock at any time (`TISBE_P_TURN` a minute)
        let mut night = base.clone();
        let mut a = crate::animal::tests::animal(0, rx as f32 + 0.5, ry as f32 + 0.5);
        a.on_surface = true;
        a.dials = start;
        a.dials.0[DIAL_NIGHT_LIGHT] = 1.0e9;
        night.animals = crate::animal::tests::animals((0..1000).map(|id| crate::animal::Animal { id, ..a.clone() }).collect());
        for _ in 0..3 {
            night.step();
        }
        let off = night.animals.list.iter().filter(|a| !a.on_surface).count();
        assert!((5..80).contains(&off), "{off} of 1000 left the surface at night");
        // in still open water, one for whom everything is day swims down to settle and one for
        // whom it is night swims up
        use crate::animal::senses::{Spot, where_is};
        let mut still = base.clone();
        still.current.v.iter_mut().for_each(|v| *v = [0.0; 3]);
        still.current.nu_t.iter_mut().for_each(|nu| *nu = 0.0);
        let (fw, fh) = (still.grid.w * FINE, still.grid.h * FINE);
        let (sx, sy) = (12..fh - 12)
            .flat_map(|fy| (12..fw - 12).map(move |fx| (fx, fy)))
            .find(|&(fx, fy)| {
                (fy - 12..fy + 12).all(|y| {
                    (fx - 2..fx + 2).all(|x| where_is(&still, crate::animal::Layer3::Rock, x, y) == Spot::Water)
                })
            })
            .expect("open water");
        let after = |night_light: f32, rise_height: f32| {
            let mut w = still.clone();
            let mut b = crate::animal::tests::animal(0, sx as f32 + 0.5, sy as f32 + 0.5);
            b.dials = start;
            b.dials.0[DIAL_NIGHT_LIGHT] = night_light;
            b.dials.0[DIAL_RISE_HEIGHT] = rise_height;
            w.animals = crate::animal::tests::animals(vec![b]);
            w.step();
            w.animals.list[0].y
        };
        let y0 = sy as f32 + 0.5;
        let (day, night) = (after(0.0, 1.0), after(1.0e9, 1.0));
        assert!(day > y0 + 5.0, "down by day: {y0} to {day}");
        assert!(night < y0 - 1.0, "up by night below its height: {y0} to {night}");
        // and with a height below the one it senses, it is carried, not climbing
        let sensed = {
            let mut w = still.clone();
            let b = crate::animal::tests::animal(0, sx as f32 + 0.5, sy as f32 + 0.5);
            w.animals = crate::animal::tests::animals(vec![b.clone()]);
            let cache = w.build_cache();
            crate::animal::senses::sense_rule(&w, &cache, &w.animals.defs[0], &b)[crate::animal::brain::SIN_HEIGHT]
        };
        let carried = after(1.0e9, sensed * 0.5);
        assert!(
            (carried - y0).abs() < 1e-3,
            "above its height at night it is carried, not climbing: {y0} to {carried}"
        );
    }

    /// The rock layer's rock surface (faces to water), m².
    fn rock_area_m2(w: &World) -> f64 {
        let g = &w.grid;
        let faces: f64 = (0..g.n_porous())
            .filter(|&slot| {
                let (x, y) = g.slot_xy(slot);
                g.kind(x, y) == CellKind::Rock
            })
            .map(|slot| g.water_faces(slot) as f64)
            .sum();
        faces * CELL_M * w.cfg.layer_depth_m(Layer::Rock)
    }

    #[test]
    fn copepods_follow_rock_volume_not_surface() {
        let cfg = WorldConfig { length_cells: 75, depth_m: 0.3, seed: 2 };
        // without amphipods, which with the worms would ask more than half of the one-rock
        // tank's dead material and cut every species alike (seed_species)
        let mut params = Params::default_params();
        params.animal.amphipods_per_l_rock = 0.0;
        let made = |rocks: usize| {
            let rocks = crate::layout::Rockwork { rocks, height: 0.6 };
            World::create_with(cfg.clone(), &rocks, params.clone(), 0).unwrap()
        };
        let (one, many) = (made(1), made(12));
        let per_l = one.params.animal.copepods_per_l_rock;
        let surface_per_litre = |w: &World| rock_area_m2(w) / w.rock_litres();
        assert!(
            (surface_per_litre(&many) / surface_per_litre(&one) - 1.0).abs() > 0.1,
            "the two cuts of rock differ in surface per litre"
        );
        for w in [&one, &many] {
            let real = w.animals.heads_of(0);
            assert!(w.rock_litres() > 0.0);
            assert!((real - per_l * w.rock_litres()).abs() <= 1e-9 * real, "{real} against {}", per_l * w.rock_litres());
        }
    }

    #[test]
    fn a_tank_without_rock_gets_no_copepods() {
        let mut w = crate::testutil::small_world_with_copepods(4);
        let g = &w.grid;
        let kinds: Vec<CellKind> = (0..g.h)
            .flat_map(|y| (0..g.w).map(move |x| (x, y)))
            .map(|(x, y)| if g.kind(x, y) == CellKind::Rock { CellKind::Water } else { g.kind(x, y) })
            .collect();
        w.grid = crate::grid::Grid::new(g.w, g.h, kinds);
        w.animals.list.clear();
        w.animals.pools.clear();
        assert_eq!(w.rock_litres(), 0.0);
        let start = w.inventory();
        w.seed_swarms();
        assert!(w.animals.list.is_empty() && w.animals.pools.is_empty());
        assert!(w.drift_since(start) < 1e-12);
    }

    /// The small world of the first seed from 7 up whose live rock brought no trochus: these
    /// tests follow the one snail they put in.
    fn small_world_without_snails() -> World {
        let (sp, chance) = trochus_chance();
        let seed = (7..).find(|&s| rock_brings_forager(s, sp, chance).is_none()).unwrap();
        crate::testutil::small_world(seed)
    }

    /// The small world with a rich phototroph film on the glass tile before an open front fine
    /// cell, the strain active there; that fine cell and the tile's slot.
    fn small_world_with_glass_film() -> (World, (usize, usize), usize) {
        let mut w = small_world_without_snails();
        let (fx, fy) = crate::animal::senses::tests::open_front_cell(&w);
        let slot = crate::animal::senses::glass_slot(&w, fx, fy).unwrap();
        let crowd = w.build_cache().vol.crowd_m3[slot];
        let photo = w.reg.strains.iter().position(|s| s.has(crate::strain::Ability::Photo)).unwrap();
        w.reg.strains[photo].pore_c[slot] = 20.0 * w.params.microbe.graze_refuge * crowd;
        w.reg.strains[photo].active.iter_mut().for_each(|a| *a = true);
        (w, (fx, fy), slot)
    }

    /// Steps `w` until a body step of the animals has been taken.
    fn run_until_body_step(w: &mut World) {
        loop {
            let body = w.step % COR_EVERY == 2;
            w.step();
            if body {
                return;
            }
        }
    }

    /// The first glass tile with water behind it.
    fn first_open_tile(w: &World) -> usize {
        (0..crate::glass::n_tiles(w.grid.w, w.grid.h)).find(|&t| crate::glass::open_share(&w.front, None, t) > 0.0).unwrap()
    }

    #[test]
    fn a_trochus_grazes_the_glass_and_every_mole_is_kept() {
        let (mut w, (fx, fy), slot) = small_world_with_glass_film();
        let mut snail = crate::animal::tests::forager(0, fx as f32 + 0.5, fy as f32 + 0.5);
        (snail.a.layer, snail.a.on_glass) = (crate::animal::Layer3::Front, true);
        let tile_c = |w: &World| w.reg.strains.iter().map(|s| s.pore_c[slot]).sum::<f64>();
        w.animals.foragers.push(snail);
        w.animals.next_id = 1;
        let start = w.inventory();
        let before = tile_c(&w);
        for _ in 0..COR_EVERY {
            w.step();
        }
        assert_eq!(w.animals.foragers.len(), 1);
        assert!(w.animals.foragers[0].a.on_glass, "the naive snail holds on and stands still");
        assert!(tile_c(&w) < before, "the film is grazed");
        assert!(w.animals.today.eaten_c_of(1) > 0.0);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
    }

    #[test]
    fn a_young_forager_grows_up() {
        let mut w = small_world_without_snails();
        let ((x, y), _) = crate::animal::senses::tests::above_rock(&w);
        let mut snail = crate::animal::tests::forager(0, x as f32 + 0.5, y as f32 + 0.5);
        let days = w.animals.defs[1].stages[0].days;
        (snail.a.stage, snail.a.age_s) = (0, (days + 1.0) * 86_400.0);
        w.animals.foragers.push(snail);
        w.animals.next_id = 1;
        run_until_body_step(&mut w);
        assert_eq!(w.animals.foragers[0].a.stage, 1);
    }

    /// An adult trochus of the given sex at (x, y), its reserve full.
    pub(crate) fn spawner(id: u64, x: f32, y: f32, female: bool, def: &crate::animal::species::AnimalDef) -> crate::animal::Forager {
        let mut f = crate::animal::tests::forager(id, x, y);
        f.a.female = female;
        f.a.reserve = def.body.reserve_max * f.a.c;
        f
    }

    fn dark_dim_moon(w: &mut World) {
        w.equip.lamp.channels.iter_mut().for_each(|c| c.max_umol = 0.0);
        w.equip.moon.levels.fill(0.0);
        while crate::light::moon_lit(w.clock.unix_s(w.step)) > 0.05 {
            w.clock.start_unix_s += 3600;
        }
    }

    #[test]
    fn spawning_conserves_matter() {
        let mut w = small_world_without_snails();
        dark_dim_moon(&mut w);
        let ((x, y), _) = crate::animal::senses::tests::above_rock(&w);
        let def = w.animals.defs[1].clone();
        w.animals.foragers.push(spawner(0, x as f32 + 0.5, y as f32 + 0.5, true, &def));
        w.animals.foragers.push(spawner(1, x as f32 + 0.5, y as f32 + 0.5, false, &def));
        w.animals.next_id = 2;
        let start = w.inventory();
        run_until_body_step(&mut w);
        assert_eq!(w.animals.water.cohorts.len(), 1, "the female's eggs");
        assert!(w.animals.water.sperm_of(1) > 0.0, "the male's sperm");
        assert!(w.animals.water.today.eggs > 0.0);
        assert!(w.animals.foragers.iter().all(|f| f.a.brood_s > 0.0), "both rest now");
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
    }

    /// A cohort of trochus larvae old enough to settle, `settled` of them settled already.
    fn settling_cohort(settled: f64, larvae: f64) -> crate::animal::Cohort {
        let def = &crate::animal::species::built_in_animals()[1];
        let days = def.forager.as_ref().unwrap().spawn.as_ref().unwrap().larva_days;
        crate::animal::Cohort {
            age_s: days * 86_400.0,
            settled,
            ..crate::animal::tests::cohort(0.0, larvae, def.body.c_egg / f64::from(def.represents))
        }
    }

    #[test]
    fn settlers_become_young_foragers_with_the_cohorts_dials() {
        use crate::animal::senses::{Spot, fine_cell, where_is};
        let mut w = small_world_without_snails();
        let mut c = settling_cohort(6.0, 0.0);
        c.dials = c.dials.mutated(&w.animals.defs[1].dials, &mut crate::rng::Rng::new(1, 1, 1), 0.1);
        let dials = c.dials;
        w.animals.water.cohorts.push(c);
        let start = w.inventory();
        run_until_body_step(&mut w);
        assert_eq!(w.animals.foragers.len(), 6, "six settled larvae, six snails");
        assert!(w.animals.water.cohorts.is_empty());
        for f in &w.animals.foragers {
            assert_eq!((f.a.stage, f.a.on_glass), (0, false));
            assert_eq!(f.a.dials, dials);
            assert_eq!(f.state, crate::animal::rule::RuleState::default());
            let (fx, fy) = fine_cell(&w, f.a.x, f.a.y);
            assert!(matches!(where_is(&w, f.a.layer, fx, fy), Spot::Surface { .. }), "on a surface");
            assert!(f.a.c > 0.0 && f.a.c < w.animals.defs[1].stages[0].c_share * w.animals.defs[1].body.c_adult);
        }
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.animals.check().unwrap();
    }

    #[test]
    fn larvae_are_skimmed_and_changed_out() {
        let mut w = small_world_without_snails();
        w.equip.skimmer.on = true;
        w.animals.water.cohorts.push(crate::animal::tests::cohort(0.0, 10_000.0, 2.4e-9));
        let start = w.inventory();
        let out = w.ledger.exported.c;
        w.step();
        let left = w.animals.water.cohorts[0].larvae;
        let share = w.params.equipment.skim_cells * DT_S / 86_400.0;
        assert!((10_000.0 - left - 10_000.0 * share).abs() < 1e-6 * 10_000.0 * share, "{left}");
        assert!(w.ledger.exported.c > out);
        assert!(w.drift_since(start) < 1e-12);
        let mut w2 = small_world_without_snails();
        w2.animals.water.cohorts.push(crate::animal::tests::cohort(500.0, 1000.0, 2.4e-9));
        w2.remove_drifting_share(0.25);
        let c = &w2.animals.water.cohorts[0];
        assert_eq!((c.eggs, c.larvae), (375.0, 750.0));
        // a key holder's water change takes its fraction of them too
        let start = w2.inventory();
        w2.apply(crate::equipment::Command::WaterChange { fraction: 0.2 }).unwrap();
        let c = &w2.animals.water.cohorts[0];
        assert!((c.eggs - 300.0).abs() < 1e-9 && (c.larvae - 600.0).abs() < 1e-9, "{} {}", c.eggs, c.larvae);
        assert!(w2.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_lone_female_leaves_only_particles() {
        let mut w = small_world_without_snails();
        dark_dim_moon(&mut w);
        let ((x, y), _) = crate::animal::senses::tests::above_rock(&w);
        let def = w.animals.defs[1].clone();
        w.animals.foragers.push(spawner(0, x as f32 + 0.5, y as f32 + 0.5, true, &def));
        w.animals.next_id = 1;
        let start = w.inventory();
        run_until_body_step(&mut w);
        let eggs = w.animals.water.cohorts[0].eggs;
        let pom = w.pool[Field::PomC as usize];
        for _ in 0..3 {
            run_until_body_step(&mut w);
        }
        let c = &w.animals.water.cohorts[0];
        assert!(c.eggs < eggs && c.larvae == 0.0, "none fertilised");
        assert!(w.pool[Field::PomC as usize] > pom, "the dead became particles");
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn larvae_settle_after_the_last_snail_died() {
        let mut w = small_world_without_snails();
        w.animals.water.cohorts.push(settling_cohort(3.0, 50.0));
        run_until_body_step(&mut w);
        assert_eq!(w.animals.foragers.len(), 3);
    }

    #[test]
    fn no_settling_beyond_max_foragers() {
        let mut w = small_world_without_snails();
        w.params.animal.max_foragers = 0;
        w.animals.water.cohorts.push(settling_cohort(3.0, 0.0));
        let start = w.inventory();
        run_until_body_step(&mut w);
        assert!(w.animals.foragers.is_empty());
        let c = &w.animals.water.cohorts[0];
        assert_eq!(c.settled, 0.0);
        assert!((c.larvae - 3.0).abs() < 1e-9, "back adrift: {}", c.larvae);
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn the_water_turn_conserves_matter() {
        let mut w = small_world_without_snails();
        dark_dim_moon(&mut w);
        w.equip.skimmer.on = true;
        let ((x, y), _) = crate::animal::senses::tests::above_rock(&w);
        let def = w.animals.defs[1].clone();
        w.animals.foragers.push(spawner(0, x as f32 + 0.5, y as f32 + 0.5, true, &def));
        w.animals.foragers.push(spawner(1, x as f32 + 0.5, y as f32 + 0.5, false, &def));
        w.animals.next_id = 2;
        w.animals.water.cohorts.push(settling_cohort(4.0, 300.0));
        let start = w.inventory();
        for _ in 0..3 {
            run_until_body_step(&mut w);
        }
        assert!(w.animals.water.today.fertilised > 0.0);
        assert!(w.animals.foragers.len() >= 3, "a settler joined");
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
    }

    #[test]
    fn a_forager_eats_without_learning() {
        let mut w = small_world_without_snails();
        let ((x, y), slot) = crate::animal::senses::tests::above_rock(&w);
        let crowd = w.build_cache().vol.crowd_m3[slot];
        let photo = w.reg.strains.iter().position(|s| s.has(crate::strain::Ability::Photo)).unwrap();
        w.reg.strains[photo].pore_c[slot] = 20.0 * w.params.microbe.graze_refuge * crowd;
        w.reg.strains[photo].active.iter_mut().for_each(|a| *a = true);
        let snail = crate::animal::tests::forager(0, x as f32 + 0.5, y as f32 + 0.5);
        let dials = snail.a.dials;
        w.animals.foragers.push(snail);
        w.animals.next_id = 1;
        let start = w.inventory();
        for _ in 0..3 {
            run_until_body_step(&mut w);
        }
        let f = &w.animals.foragers[0];
        assert!(w.animals.today.eaten_c_of(1) > 0.0, "it ate");
        assert_eq!(f.a.dials, dials, "eating changes no inherited dial");
        assert!(w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_forager_at_the_overflow_is_exported_and_booked() {
        let mut w = small_world_without_snails();
        w.current = crate::current::Current::still(w.grid.w, w.grid.h);
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let (x, y) = ((over.x * FINE) as f32 + 1.0, (over.y * FINE) as f32 + 1.0);
        let mut snail = crate::animal::tests::forager(0, x, y);
        snail.a.layer = crate::animal::Layer3::Back;
        w.animals.foragers.push(snail);
        w.animals.next_id = 1;
        let start = w.inventory();
        w.step();
        assert!(w.animals.foragers.is_empty());
        assert_eq!(w.animals.today.exported, 1);
        assert!(w.drift_since(start) < 1e-12);
    }
}


#[cfg(test)]
mod keeper_animals {
    use super::*;
    use crate::animal::Layer3;
    use crate::animal::senses::{Spot, fine_cell, glass_slot, where_is};
    use crate::equipment::{BrainChoice, Command};

    fn add(species: &str, layer: Layer3, glass: bool, x: usize, y: usize) -> Command {
        Command::AddAnimal { species: species.into(), brain: BrainChoice::Naive, layer, glass, x, y }
    }

    /// The small world without a rock snail, as the world's forager tests take it.
    fn world() -> World {
        let defs = crate::animal::species::built_in_animals();
        let sp = defs.iter().position(|d| d.name == "trochus").unwrap();
        let chance = defs[sp].forager.as_ref().unwrap().rock_chance;
        let seed = (7..).find(|&s| rock_brings_forager(s, sp, chance).is_none()).unwrap();
        crate::testutil::small_world(seed)
    }

    #[test]
    fn a_bought_snail_stands_on_the_nearest_surface_and_its_matter_is_booked() {
        let mut w = world();
        let start = w.inventory();
        let (fx, fy) = w.rock_sites()[0];
        w.apply(add("trochus", Layer3::Rock, false, fx, fy.saturating_sub(2))).unwrap();
        let f = &w.animals.foragers[0];
        let (gx, gy) = fine_cell(&w, f.a.x, f.a.y);
        assert!(matches!(where_is(&w, Layer3::Rock, gx, gy), Spot::Surface { .. }));
        assert!((gx as f64 - fx as f64).hypot(gy as f64 - fy as f64 + 2.0) <= 4.0, "within 4 fine cells");
        let def = &w.animals.defs[f.a.species as usize];
        assert_eq!((f.a.c, f.a.reserve, f.a.on_glass), (def.body.c_adult, 0.5 * def.body.reserve_max * def.body.c_adult, false));
        assert_eq!(usize::from(f.a.stage), def.stages.len() - 1, "an adult");
        assert_eq!(f.a.female, crate::animal::spawn::female_of(def, w.cfg.seed, f.a.id), "the sex its tank and id draw");
        assert!(w.drift_since(start) < 1e-12, "imported, not made");
        assert!(w.ledger.imported.c > 0.0);
        assert!(w.events.iter().any(|e| matches!(e, Event::AnimalAdded { id: 0, species, .. } if species == "trochus")));
        assert!(w.events.iter().any(|e| matches!(e, Event::Command { .. })));
        w.animals.check().unwrap();
    }

    #[test]
    fn bought_snails_are_of_both_sexes_as_drawn() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        for _ in 0..12 {
            w.apply(add("trochus", Layer3::Rock, false, fx, fy.saturating_sub(2))).unwrap();
        }
        let def = &w.animals.defs[1];
        for f in &w.animals.foragers {
            assert_eq!(f.a.female, crate::animal::spawn::female_of(def, w.cfg.seed, f.a.id));
            assert_eq!(f.a.dials, crate::animal::rule::starting_dials(&def.dials));
            assert_eq!(f.state, crate::animal::rule::RuleState::default());
        }
        let females = w.animals.foragers.iter().filter(|f| f.a.female).count();
        assert!(females > 0 && females < 12, "{females} of 12 female");
    }

    #[test]
    fn a_crab_is_bought_and_seeks_shelter() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        let start = w.inventory();
        for _ in 0..40 {
            w.apply(add("crab", Layer3::Rock, false, fx, fy)).unwrap();
        }
        assert!(w.drift_since(start) < 1e-12, "what was bought is imported");
        let females = w.animals.foragers.iter().filter(|f| f.a.female).count();
        assert!((1..40).contains(&females), "{females} of 40 female");
        let c = w.animals.foragers[0].crab.as_ref().unwrap();
        assert_eq!((c.opt, c.hidden, c.home), (crate::animal::crab_net::Opt::Shelter, false, None));
        w.animals.foragers.truncate(1);
        w.step();
        assert!(w.animals.foragers[0].crab.as_ref().unwrap().home.is_some(), "it is on its way to one");
    }

    #[test]
    fn no_crab_on_the_glass() {
        let mut w = world();
        let (fx, fy) = crate::animal::senses::tests::open_front_cell(&w);
        let e = w.apply(add("crab", Layer3::Front, true, fx, fy)).unwrap_err();
        assert!(e.to_string().contains("a crab cannot stand on the glass"), "{e}");
        assert!(w.animals.foragers.is_empty());
    }

    #[test]
    fn a_snail_bought_onto_the_glass_walks_it() {
        let mut w = world();
        let (fx, fy) = crate::animal::senses::tests::open_front_cell(&w);
        w.apply(add("trochus", Layer3::Front, true, fx, fy)).unwrap();
        let f = &w.animals.foragers[0];
        let (gx, gy) = fine_cell(&w, f.a.x, f.a.y);
        assert!(f.a.on_glass && f.a.layer == Layer3::Front && glass_slot(&w, gx, gy).is_some());
        let id = f.a.id;
        w.apply(Command::RemoveAnimal { id }).unwrap();
        assert!(w.animals.foragers.is_empty());
    }

    #[test]
    fn buying_is_refused_where_it_cannot_be() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        for (species, layer, glass, x, y, why) in [
            ("tisbe", Layer3::Rock, false, fx, fy, "not sold"),
            ("trochus", Layer3::Back, false, fx, fy, "surface"),
            ("trochus", Layer3::Rock, false, 100_000, 4, "surface"),
            ("trochus", Layer3::Rock, true, fx, fy, "front"),
            ("nobody", Layer3::Rock, false, fx, fy, "no animal species"),
        ] {
            let e = w.apply(add(species, layer, glass, x, y)).unwrap_err();
            assert!(e.to_string().contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn the_keeper_can_buy_beyond_max_foragers() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        w.params.animal.max_foragers = 1;
        for _ in 0..3 {
            w.apply(add("trochus", Layer3::Rock, false, fx, fy)).unwrap();
        }
        assert_eq!(w.animals.foragers.len(), 3);
        w.step();
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.animals.foragers.len(), 3);
    }

    #[test]
    fn removing_takes_a_forager_out_and_refuses_a_copepod() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        w.apply(add("trochus", Layer3::Rock, false, fx, fy)).unwrap();
        let start = w.inventory();
        let id = w.animals.foragers[0].a.id;
        let carbon = w.animals.foragers[0].a.carbon() + w.animals.foragers[0].shell_mol;
        let exported = w.ledger.exported.c;
        w.apply(Command::RemoveAnimal { id }).unwrap();
        assert!(w.animals.foragers.is_empty());
        assert!((w.ledger.exported.c - exported - carbon).abs() < 1e-15);
        assert!(w.drift_since(start) < 1e-12, "exported, not lost");
        assert!(w.events.contains(&Event::AnimalRemoved { id, step: w.step }));
        let e = w.apply(Command::RemoveAnimal { id }).unwrap_err();
        assert!(e.to_string().contains("no animal"), "{e}");
        // a copepod is one of a swarm: not taken out singly
        let mut w = crate::testutil::small_world_with_copepods(6);
        let def = w.animals.defs[0].clone();
        let mut rng = crate::rng::Rng::new(1, 0, 0);
        let one = crate::animal::pool::release(&mut w.animals.pools[0], &def, &mut rng, 0.0, 0.0, 77, (0.5, 0.5), crate::animal::Layer3::Rock, false);
        w.animals.list.extend(one);
        let copepod = w.animals.list[0].id;
        let e = w.apply(Command::RemoveAnimal { id: copepod }).unwrap_err();
        assert!(e.to_string().contains("swarm"), "{e}");
    }

    #[test]
    fn trochus_growth_calcifies_shell_and_conserves_ca_c_o_and_alk() {
        let mut w = world();
        w.equip.doser.ca_target = 0.0;
        w.equip.doser.alk_target = 0.0;
        let (fx, fy) = w.rock_sites()[0];
        let def = w.animals.defs[1].clone();
        let mut f = crate::animal::Forager::of(&def, 1, 99);
        f.a.stage = 0;
        f.a.c = 0.01 * def.body.c_adult;
        f.a.reserve = 0.25 * f.a.c;
        f.shell_mol = f.a.c * def.body.shell_mol_per_c;
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        w.animals.foragers.push(f);
        let start = w.inventory();
        let shell0 = w.animals.foragers[0].shell_mol;
        let ca0 = w.pool[crate::fields::Field::Ca as usize];
        let alk0 = w.pool[crate::fields::Field::Alk as usize];
        for _ in 0..6 {
            w.step();
        }
        let d_shell = w.animals.foragers[0].shell_mol - shell0;
        assert!(d_shell > 0.0, "growing trochus should calcify aragonite shell");
        assert!(w.pool[crate::fields::Field::Ca as usize] < ca0, "calcification consumes Ca");
        assert!(w.pool[crate::fields::Field::Alk as usize] < alk0, "calcification consumes Alk");
        assert!(w.drift_since(start) < 1e-11, "drift={}", w.drift_since(start));
    }

    #[test]
    fn low_alk_caps_trochus_calcification_without_negative_alk() {
        let mut w = world();
        w.equip.doser.alk_target = 0.0;
        w.pool[crate::fields::Field::Alk as usize] = 1e-9;
        let (fx, fy) = w.rock_sites()[0];
        let def = w.animals.defs[1].clone();
        let mut f = crate::animal::Forager::of(&def, 1, 100);
        f.a.stage = 0;
        f.a.c = 0.01 * def.body.c_adult;
        f.a.reserve = 0.25 * f.a.c;
        f.shell_mol = f.a.c * def.body.shell_mol_per_c;
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        w.animals.foragers.push(f);
        for _ in 0..6 {
            w.step();
        }
        assert!(w.pool[crate::fields::Field::Alk as usize] >= 0.0, "Alk went negative");
        assert!(w.pool[crate::fields::Field::Ca as usize] >= 0.0, "Ca went negative");
    }

    #[test]
    fn dead_trochus_drops_empty_shell_on_substrate_and_conserves_inventory() {
        let mut w = world();
        let (fx, fy) = w.rock_sites()[0];
        let def = w.animals.defs[1].clone();
        let mut f = crate::animal::Forager::of(&def, 1, 101);
        f.a.c = 0.0;
        f.a.reserve = 0.0;
        f.shell_mol = 0.021;
        (f.a.x, f.a.y) = (fx as f32 + 0.5, (fy.saturating_sub(2)) as f32 + 0.5);
        w.animals.foragers.push(f);
        let start = w.inventory();
        for _ in 0..6 {
            w.step();
        }
        assert!(w.animals.foragers.is_empty(), "trochus should die");
        assert_eq!(w.animals.shells.len(), 1, "dead trochus should leave an empty shell");
        assert!((w.animals.shells[0].shell_mol - 0.021).abs() < 1e-12);
        let sh = w.animals.shells[0];
        assert!(
            matches!(
                crate::animal::senses::where_is(&w, sh.layer, sh.x as usize, sh.y as usize),
                crate::animal::senses::Spot::Surface { .. } | crate::animal::senses::Spot::Water
            ),
            "empty shell should rest on a valid cell"
        );
        assert!(w.drift_since(start) < 1e-11, "drift={}", w.drift_since(start));
        // Under-saturated water (omega < 1) dissolves empty shell conserving Ca/C/O
        w.equip.doser.alk_target = 0.0;
        w.equip.doser.ca_target = 0.0;
        w.pool[crate::fields::Field::Alk as usize] = 0.05;
        w.pool[crate::fields::Field::Dic as usize] = 0.5;
        let start2 = w.inventory();
        let before = w.animals.shells[0].shell_mol;
        for _ in 0..6 {
            w.step();
        }
        assert!(w.animals.shells[0].shell_mol < before, "shell should dissolve when omega < 1");
        assert!(w.drift_since(start2) < 1e-11, "dissolution drift={}", w.drift_since(start2));
    }

    #[test]
    fn water_today_settled_does_not_double_count_at_max_foragers_and_caps_o2() {
        let mut w = world();
        w.params.animal.max_foragers = 0;
        let def = w.animals.defs[1].clone();
        let mut c = crate::animal::tests::cohort(0.0, 100.0, def.body.c_egg);
        c.species = 1;
        c.age_s = 4.0 * 86_400.0; // competent to settle
        w.animals.water.cohorts.push(c);
        w.pool[crate::fields::Field::O2 as usize] = 0.0; // anoxic water must not go negative
        for _ in 0..60 {
            w.step();
        }
        assert_eq!(w.animals.water.today.settled, 0.0, "no settlers placed -> water.today.settled must be 0");
        assert!(w.pool[crate::fields::Field::O2 as usize] >= 0.0, "O2 went negative: {}", w.pool[crate::fields::Field::O2 as usize]);
    }

    #[test]
    fn grazing_skimming_and_enforce_limits_conserve_diatom_silica() {
        let mut w = crate::testutil::coral_world(7);
        let diatom = w.reg.strains.iter().position(|s| s.has(Ability::Shell)).expect("diatom seed");
        // Give the diatom strain frustule silica in both open water and pores.
        let pool_c = w.reg.strains[diatom].pool_c.max(1e-4);
        w.reg.strains[diatom].pool_c = pool_c;
        w.reg.strains[diatom].pool_si = 0.13 * pool_c;
        let pore_si_vec: Vec<f64> = w.reg.strains[diatom].pore_c.iter().map(|&c| 0.13 * c).collect();
        w.reg.strains[diatom].pore_si = pore_si_vec;
        w.equip.skimmer.on = true;
        let start = w.inventory();
        let exported_si_before = w.ledger.exported.si;
        for _ in 0..12 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-11, "6-element drift after stepping: {}", w.drift_since(start));
        assert!(w.ledger.exported.si > exported_si_before, "skimmer exported diatom pool_si");

        // Animal grazing on a diatom slot releases frustule Opal conserving Si and O.
        let slot = w.reg.strains[diatom]
            .pore_c
            .iter()
            .enumerate()
            .find(|(_, c)| **c > 1e-9)
            .map(|(i, _)| i)
            .expect("diatom biofilm slot");
        let start_graze = w.inventory();
        let opal_before = w.pore.f[Field::Opal as usize][slot];
        let take_c = 0.5 * w.reg.strains[diatom].pore_c[slot];
        apply_animal_strains(&mut w.reg, &mut w.pore, &mut w.pool, &[(diatom, Some(slot), -take_c)]);
        // Credit back the eaten biomass C/N/P to pool POM so inventory stays closed for the check.
        w.pool[Field::PomC as usize] += take_c;
        w.pool[Field::PomN as usize] += take_c * BIOMASS_N_PER_C;
        w.pool[Field::PomP as usize] += take_c * BIOMASS_P_PER_C;
        assert!(w.pore.f[Field::Opal as usize][slot] > opal_before, "grazing released frustule Opal");
        assert!(w.drift_since(start_graze) < 1e-12, "graze drift: {}", w.drift_since(start_graze));

        // Culling/extinction via enforce_limits releases all remaining frustule Opal conserving Si and O.
        let start_cull = w.inventory();
        w.params.microbe.extinct_c = 1e9;
        let opal_pool_before = w.pool[Field::Opal as usize];
        let _ = crate::dynamics::enforce_limits(&mut w.reg, w.step, &mut w.pore, &mut w.pool, &w.params);
        assert!(w.pool[Field::Opal as usize] > opal_pool_before, "enforce_limits released pool_si as Opal");
        assert!(w.drift_since(start_cull) < 1e-12, "cull drift: {}", w.drift_since(start_cull));
        w.check_finite().unwrap();
        w.check_shape().unwrap();
    }

    #[test]
    fn pelagic_micro_grazer_eats_drifting_bacteria_in_open_water() {
        let mut w = crate::testutil::small_world(9);
        let het = w.reg.strains.iter().position(|s| s.has(Ability::AerobicHet) && !s.has(Ability::Denit)).unwrap();
        let diatom = w.reg.strains.iter().position(|s| s.has(Ability::Shell)).unwrap();
        let grazer = w.reg.strains.iter().position(|s| s.has(Ability::Graze)).unwrap();
        // Zero all biofilms and keep only drifting het, diatom (with frustule Si), and grazer.
        for (i, s) in w.reg.strains.iter_mut().enumerate() {
            s.pore_c.fill(0.0);
            s.pore_si.fill(0.0);
            s.active.fill(false);
            if i == het || i == diatom {
                s.pool_c = 0.05;
                s.pool_si = if i == diatom { 0.13 * 0.05 } else { 0.0 };
            } else if i == grazer {
                s.pool_c = 0.01;
                s.pool_si = 0.0;
            } else {
                s.pool_c = 0.0;
                s.pool_si = 0.0;
            }
        }
        // Purely pelagic strains (`k_attach = 0`) so all interaction occurs in open water.
        w.params.microbe.k_attach = 0.0;
        w.equip.skimmer.on = false;
        w.pool[Field::O2 as usize] = 10.0;
        w.pool[Field::DomLC as usize] = 0.0; // so het cannot grow faster than grazer eats it
        w.pool[Field::Opal as usize] = 0.0;
        let start = w.inventory();
        let grazer_before = w.reg.strains[grazer].pool_c;
        let het_before = w.reg.strains[het].pool_c;
        for _ in 0..30 {
            w.step();
        }
        assert!(w.reg.strains[grazer].pool_c > grazer_before, "pelagic micro-grazer grew on drifting prey");
        assert!(w.reg.strains[het].pool_c < het_before, "drifting bacteria were grazed");
        assert!(w.pool[Field::Opal as usize] > 0.0, "pelagic grazing of diatoms released Opal");
        assert!(w.drift_since(start) < 1e-11, "pelagic grazing drift: {}", w.drift_since(start));
    }
}
