//! How strains move between open water and surfaces, how new strains arise, and how the
//! number of strains is kept in bounds.

use serde::{Deserialize, Serialize};

use crate::config::{CELL_M, DT_S};
use crate::fields::{Field, N_FIELDS, PoreFields, Volumes};
use crate::grid::Grid;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::net::{BLOCK, N_HID, N_IN, N_OUT, Net};
use crate::params::Params;
use crate::rng::{gauss, hash64, unit};
use crate::strain::{Ability, LineageRecord, Pigment, Registry, Strain};

/// Things worth recording in the measurement log when they happen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    /// A mutant strain appeared.
    Born { id: u32, parent: u32, step: u64, abilities: u8 },
    /// A strain dwindled to nothing.
    Extinct { id: u32, step: u64 },
    /// The smallest strain was removed to stay within the limit on living strains.
    Culled { id: u32, step: u64 },
    /// A key holder's command took effect.
    Command { step: u64, text: String },
    /// The day's solve of the water took effect (`crate::hydro`): how many pseudo steps it
    /// took, and whether it came to rest within its cap (if not, its last field is kept).
    FlowRefreshed { step: u64, iterations: u32, converged: bool },
    /// A coral colony died.
    CoralDied { id: u32, step: u64, cause: String },
    /// A colony grew: `cells` fine cells of skeleton (a stony coral's tip advanced) or of
    /// stalk (a soft coral gained a row or a stalk) were added.
    CoralGrew { id: u32, step: u64, cells: u32 },
    /// A soft colony gave up `cells` fine cells of stalk for want of tissue.
    CoralShrank { id: u32, step: u64, cells: u32 },
    /// Dead skeleton became rock: `cells` cells of the environment in `layer`.
    SkeletonBecameRock { step: u64, layer: crate::config::Layer, cells: u32 },
    /// A frag was set in the tank by command.
    CoralAdded { id: u32, step: u64, species: String },
    /// A colony was taken out by command.
    CoralRemoved { id: u32, step: u64 },
    /// A stony colony released a larva that settled as the colony `child`.
    CoralSpawned { parent: u32, child: u32, step: u64 },
    /// A soft colony's stalk that started far from the others became the colony `child`.
    CoralSplit { parent: u32, child: u32, step: u64 },
    /// The colony `attacker` took tissue off the colony `victim`: `lost_c` mol C of host
    /// and symbionts in the coral step at `step`, which went to particles. Raised for a
    /// pair of colonies in the first coral step of a tank hour only; the attack itself
    /// goes on in every coral step.
    CoralAttacked { attacker: u32, victim: u32, step: u64, lost_c: f64 },
    /// A stalk of the soft colony `parent` let go and drifts as the piece `piece`. An
    /// anemone's colony lets go whole and keeps its id: `parent` and `piece` are the same.
    PieceLetGo { parent: u32, piece: u32, step: u64 },
    /// The piece `id` attached at the fine cell (x, y) of `layer` and is a colony of that id.
    PieceAttached { id: u32, step: u64, layer: crate::config::Layer, x: u16, y: u16 },
    /// The piece `id` is no more: it left through the overflow, or died adrift.
    PieceLost { id: u32, step: u64, how: Lost },
    /// A pump's cell became rock or sand (dead skeleton turned to rock, a bed that rose): the
    /// pump was moved to the nearest water cell of its layer, from and to (x, y).
    PumpMoved { kind: crate::flow::PumpKind, from: (usize, usize), to: (usize, usize), step: u64 },
    /// A forager was bought into the tank by command.
    AnimalAdded { id: u64, step: u64, species: String },
    /// A forager was taken out by command.
    AnimalRemoved { id: u64, step: u64 },
    /// The polyp `parent` tore a piece off its foot, the new polyp `piece` (pedal laceration).
    PolypTorn { parent: u64, piece: u64, step: u64 },
    /// The polyp `id` died with its colony.
    PolypDied { id: u64, step: u64 },
    /// The crab `crab` bit the coral `colony`: `lost_c` mol C of host and symbionts, which it ate.
    CoralNipped { crab: u64, colony: u32, step: u64, lost_c: f64 },
}

/// How a piece adrift ended.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Lost {
    Overflow,
    Died,
}

const DAY_S: f64 = 86400.0;

/// One step of settling and release. `attach_pool[i]` is strain i's wish to settle as
/// evaluated in the open water, `attach_slot[i][slot]` as evaluated in each porous slot;
/// a NaN there means "not evaluated this step" and falls back to the open-water wish.
/// `microbe.k_attach` acts as a settling velocity in m/day.
pub fn attach_detach(
    reg: &mut Registry,
    attach_pool: &[f32],
    attach_slot: &[Vec<f32>],
    grid: &Grid,
    vol: &Volumes,
    p: &Params,
) {
    attach_detach_with(reg, attach_pool, attach_slot, &surface_slots(grid, vol, p), vol, p);
}

/// The slots cells settle on from the open water, each with its area in cell faces: in slot
/// order every rock back, with its water faces plus its outline less its face
/// (`(rock_sigma · cell_m3 − A_face) / face_m2`), and every sand slot that touches water, with
/// its water faces; then every face, with `A_face / face_m2`. Rock insides are never listed.
pub fn surface_slots(grid: &Grid, vol: &Volumes, p: &Params) -> Vec<(usize, f64)> {
    surface_slots_open(grid, &[], vol, p)
}

/// `surface_slots` around corals: only faces to open water count (`Grid::is_open`; `filled`
/// marks the water cells corals fill, an empty slice none).
pub fn surface_slots_open(grid: &Grid, filled: &[bool], vol: &Volumes, p: &Params) -> Vec<(usize, f64)> {
    let face = vol.face_m2_of_cell / vol.face_m2;
    let outline = p.physics.rock_sigma * vol.cell_m3 / vol.face_m2 - face;
    let mut slots: Vec<(usize, f64)> = (0..grid.n_porous())
        .filter_map(|slot| {
            let faces = grid.water_faces_open(slot, filled) as f64;
            if grid.inside_of(slot).is_some() {
                Some((slot, faces + outline))
            } else {
                (faces > 0.0).then_some((slot, faces))
            }
        })
        .collect();
    slots.extend(grid.face_pairs().into_iter().map(|(_, f)| (f as usize, face)));
    slots
}

/// `attach_detach` with `surface_slots` in hand.
pub fn attach_detach_with(
    reg: &mut Registry,
    attach_pool: &[f32],
    attach_slot: &[Vec<f32>],
    surface: &[(usize, f64)],
    vol: &Volumes,
    p: &Params,
) {
    let dt = DT_S / DAY_S;
    let settle_rate = p.microbe.k_attach * vol.face_m2 / vol.pool_m3 * dt;
    let release_rate = p.microbe.k_detach * dt;
    debug_assert!(
        settle_rate * surface.iter().map(|&(_, w)| w).sum::<f64>() <= 1.0,
        "settling would take more than the open water holds in one step"
    );
    for (i, strain) in reg.strains.iter_mut().enumerate() {
        let drifting = strain.pool_c;
        let drifting_si = strain.pool_si;
        let has_si = drifting_si > 0.0 || !strain.pore_si.is_empty();
        if has_si && strain.pore_si.is_empty() {
            strain.pore_si.resize(strain.pore_c.len(), 0.0);
        }
        let wish = (attach_pool[i] as f64).clamp(0.0, 1.0);
        let mut to_pool = 0.0;
        let mut to_pool_si = 0.0;
        for &(slot, faces) in surface {
            let settling = drifting * settle_rate * wish * faces;
            let here = attach_slot[i][slot];
            let wish_here = if here.is_nan() { wish } else { (here as f64).clamp(0.0, 1.0) };
            let unwilling = 1.0 - wish_here;
            let leaving = strain.pore_c[slot] * release_rate * unwilling;
            strain.pore_c[slot] += settling - leaving;
            to_pool += leaving - settling;
            if has_si {
                let settling_si = drifting_si * settle_rate * wish * faces;
                let leaving_si = strain.pore_si[slot] * release_rate * unwilling;
                strain.pore_si[slot] += settling_si - leaving_si;
                to_pool_si += leaving_si - settling_si;
            }
        }
        strain.pool_c += to_pool;
        if has_si {
            strain.pool_si += to_pool_si;
        }
    }
}

/// Every rock cell's skin–inside pairs for the creep of films, each with its conductance in m³
/// of crowding water per second: (back, inside) in `Grid::inside_pairs` order over the outline
/// less the face, `d_bio · 2σ · (σ·V − A_face)`, then (face, inside) in
/// `Grid::face_inside_pairs` order over the face, `d_bio · 2σ · A_face`: `d_bio · area / L`
/// over the length `L = 1/(2σ)`.
pub fn creep_pairs(grid: &Grid, vol: &Volumes, p: &Params) -> Vec<(u32, u32, f64)> {
    let per_m2 = p.microbe.d_bio * 2.0 * p.physics.rock_sigma;
    let face_m2 = vol.face_m2_of_cell;
    let back = per_m2 * (p.physics.rock_sigma * vol.cell_m3 - face_m2);
    let mut pairs: Vec<(u32, u32, f64)> = grid.inside_pairs().into_iter().map(|(b, i)| (b, i, back)).collect();
    pairs.extend(grid.face_inside_pairs().into_iter().map(|(f, i)| (f, i, per_m2 * face_m2)));
    pairs
}

/// Films creep slowly into neighbouring rock and sand, like a very slow diffusion, and from a
/// rock's back and face into its inside and back out. `pairs` comes from
/// `Grid::porous_pairs`, `skin_pairs` from `creep_pairs`; `crowd_m3` is
/// `Volumes::crowd_m3`; `dt_s` is the time this call covers.
///
/// Between neighbours the flux is `d_bio / CELL_M² · Δ(carbon)`, as it always was. Between a
/// skin slot and its inside it is the pair's conductance times `Δc`, with `c` the carbon per m³
/// of the water each slot's crowding is counted against. Films therefore settle at equal
/// crowding. Every flux is worked out from the amounts at the start of the call and taken from
/// one slot and added to the other, in a fixed order.
pub fn spread(
    reg: &mut Registry,
    pairs: &[(u32, u32)],
    skin_pairs: &[(u32, u32, f64)],
    crowd_m3: &[f64],
    p: &Params,
    dt_s: f64,
) {
    let rate = p.microbe.d_bio / (CELL_M * CELL_M) * dt_s;
    let mut delta: Vec<f64> = Vec::new();
    let mut delta_si: Vec<f64> = Vec::new();
    for strain in &mut reg.strains {
        delta.clear();
        delta.resize(strain.pore_c.len(), 0.0);
        let has_si = !strain.pore_si.is_empty();
        if has_si {
            delta_si.clear();
            delta_si.resize(strain.pore_si.len(), 0.0);
        }
        let mut any = false;
        for &(a, b) in pairs {
            let (a, b) = (a as usize, b as usize);
            let (ca, cb) = (strain.pore_c[a], strain.pore_c[b]);
            if ca == cb {
                continue;
            }
            let flux = rate * (ca - cb);
            delta[a] -= flux;
            delta[b] += flux;
            if has_si {
                let flux_si = if flux > 0.0 && ca > 0.0 {
                    flux * (strain.pore_si[a] / ca)
                } else if flux < 0.0 && cb > 0.0 {
                    flux * (strain.pore_si[b] / cb)
                } else {
                    0.0
                };
                delta_si[a] -= flux_si;
                delta_si[b] += flux_si;
            }
            any = true;
        }
        for &(s, i, k) in skin_pairs {
            let (s, i) = (s as usize, i as usize);
            let (cs, ci) = (strain.pore_c[s], strain.pore_c[i]);
            let flux = k * dt_s * (cs / crowd_m3[s] - ci / crowd_m3[i]);
            if flux == 0.0 {
                continue;
            }
            delta[s] -= flux;
            delta[i] += flux;
            if has_si {
                let flux_si = if flux > 0.0 && cs > 0.0 {
                    flux * (strain.pore_si[s] / cs)
                } else if flux < 0.0 && ci > 0.0 {
                    flux * (strain.pore_si[i] / ci)
                } else {
                    0.0
                };
                delta_si[s] -= flux_si;
                delta_si[i] += flux_si;
            }
            any = true;
        }
        if any {
            for (c, d) in strain.pore_c.iter_mut().zip(&delta) {
                *c += d;
            }
            if has_si {
                for (si, d) in strain.pore_si.iter_mut().zip(&delta_si) {
                    *si += d;
                }
            }
        }
    }
}

// Salts that keep the hashed decisions of one mutation independent of each other.
const SALT_PICK: u64 = 0x5EED_0001;
const SALT_DELTA: u64 = 0x5EED_0002;
const SALT_GAIN: u64 = 0x5EED_0003;
const SALT_LOSS: u64 = 0x5EED_0004;

/// Output bias that makes a fresh ability run at a level of 0.1 whatever the inputs are.
const NEW_ABILITY_BIAS: f32 = -4.0;

/// Changes about a fifth of the network's numbers a little. Strains and corals mutate their
/// networks with this.
pub fn perturb_net(net: &mut Net, seed: u64, step: u64, parent_id: u64, p: &Params) {
    let mut k = 0u64;
    let mut touch = |v: &mut f32| {
        if unit(hash64(seed ^ SALT_PICK, step, parent_id, k)) < p.microbe.mut_frac {
            *v += (gauss(seed ^ SALT_DELTA, step, parent_id, k) * p.microbe.mut_sigma) as f32;
        }
        k += 1;
    };
    net.w1.iter_mut().flatten().for_each(&mut touch);
    net.b1.iter_mut().for_each(&mut touch);
    net.w2.iter_mut().flatten().for_each(&mut touch);
    net.b2.iter_mut().for_each(&mut touch);
    debug_assert_eq!(k as usize, N_HID * N_IN + N_HID + N_OUT * N_HID + N_OUT);
}

/// Gives growing strains the chance to throw off a mutant. Call with the biomass each strain
/// built since the last call and the place where it grew most (`None` = open water).
pub fn mutate(
    reg: &mut Registry,
    world_seed: u64,
    step: u64,
    new_c: &[f64],
    best_slot: &[Option<usize>],
    p: &Params,
) -> Vec<Event> {
    let mb = &p.microbe;
    let mut events = Vec::new();
    for i in 0..new_c.len().min(reg.strains.len()) {
        let parent_id = reg.strains[i].id as u64;
        let chance = 1.0 - (-mb.mut_rate * new_c[i].max(0.0)).exp();
        if unit(hash64(world_seed, step, parent_id, 0)) >= chance {
            continue;
        }
        let there = match best_slot[i] {
            Some(slot) => reg.strains[i].pore_c[slot],
            None => reg.strains[i].pool_c,
        };
        let share = there * mb.mutant_share;
        if share < mb.extinct_c {
            continue; // too little biomass there for a mutant to survive
        }
        let mut child = reg.strains[i].clone();
        child.id = reg.next_id;
        child.parent = Some(reg.strains[i].id);
        child.born_step = step;
        child.pool_c = 0.0;
        child.pore_c.iter_mut().for_each(|c| *c = 0.0);
        child.pool_si = 0.0;
        child.pore_si.iter_mut().for_each(|si| *si = 0.0);
        child.active.iter_mut().for_each(|a| *a = false);
        match best_slot[i] {
            Some(slot) => {
                let (_, si_share) = reg.strains[i].take_pore_c(slot, share);
                child.pore_c[slot] = share;
                if si_share > 0.0 {
                    child.add_pore_si(slot, si_share);
                }
                child.active[slot / BLOCK] = true;
            }
            None => {
                let (_, si_share) = reg.strains[i].take_pool_c(share);
                child.pool_c = share;
                child.pool_si = si_share;
            }
        }
        perturb_net(&mut child.net, world_seed, step, parent_id, p);

        let parent_abilities = reg.strains[i].abilities;
        let pick = |salt: u64, k: u64| unit(hash64(world_seed ^ salt, step, parent_id, k));
        if pick(SALT_GAIN, 0) < mb.p_gain {
            let missing: Vec<Ability> = Ability::ALL.into_iter().filter(|a| parent_abilities & a.bit() == 0).collect();
            if !missing.is_empty() {
                let gained = missing[((pick(SALT_GAIN, 1) * missing.len() as f64) as usize).min(missing.len() - 1)];
                child.abilities |= gained.bit();
                child.net.w2[gained as usize] = [0.0; N_HID];
                child.net.b2[gained as usize] = NEW_ABILITY_BIAS;
                if gained == Ability::Photo && child.pigment == Pigment::None {
                    child.pigment =
                        [Pigment::Brown, Pigment::Red, Pigment::Green][((pick(SALT_GAIN, 2) * 3.0) as usize).min(2)];
                }
                if gained == Ability::Shell && child.pore_si.is_empty() {
                    child.pore_si.resize(child.pore_c.len(), 0.0);
                }
            }
        }
        if pick(SALT_LOSS, 0) < mb.p_loss && child.abilities.count_ones() > 1 {
            let carried: Vec<Ability> = Ability::ALL.into_iter().filter(|a| parent_abilities & a.bit() != 0).collect();
            if !carried.is_empty() {
                let lost = carried[((pick(SALT_LOSS, 1) * carried.len() as f64) as usize).min(carried.len() - 1)];
                child.abilities &= !lost.bit();
                if lost == Ability::Photo {
                    child.pigment = Pigment::None;
                }
            }
        }
        debug_assert!(child.abilities != 0);

        reg.next_id += 1;
        reg.ancestors.push(LineageRecord {
            id: child.id,
            parent: child.parent,
            born_step: step,
            abilities: child.abilities,
        });
        events.push(Event::Born { id: child.id, parent: reg.strains[i].id, step, abilities: child.abilities });
        reg.strains.push(child);
    }
    events
}

/// Returns a removed strain's biomass (and frustule silica) to the water as particulate matter, where it was.
fn bury(strain: &Strain, pore: &mut PoreFields, pool: &mut [f64; N_FIELDS]) {
    let (c, n, ph, op) =
        (Field::PomC as usize, Field::PomN as usize, Field::PomP as usize, Field::Opal as usize);
    pool[c] += strain.pool_c;
    pool[n] += strain.pool_c * BIOMASS_N_PER_C;
    pool[ph] += strain.pool_c * BIOMASS_P_PER_C;
    if strain.pool_si > 0.0 {
        pool[op] += strain.pool_si;
    }
    for (slot, &amount) in strain.pore_c.iter().enumerate() {
        if amount != 0.0 {
            pore.f[c][slot] += amount;
            pore.f[n][slot] += amount * BIOMASS_N_PER_C;
            pore.f[ph][slot] += amount * BIOMASS_P_PER_C;
        }
    }
    for (slot, &si) in strain.pore_si.iter().enumerate() {
        if si != 0.0 {
            pore.f[op][slot] += si;
        }
    }
}

/// Removes strains that have dwindled away, then the smallest ones while more than the
/// allowed number remain. Their matter stays in the tank as detritus.
pub fn enforce_limits(
    reg: &mut Registry,
    step: u64,
    pore: &mut PoreFields,
    pool: &mut [f64; N_FIELDS],
    p: &Params,
) -> Vec<Event> {
    let mut events = Vec::new();
    let mut kept = Vec::with_capacity(reg.strains.len());
    for strain in std::mem::take(&mut reg.strains) {
        if strain.total_c() < p.microbe.extinct_c {
            bury(&strain, pore, pool);
            events.push(Event::Extinct { id: strain.id, step });
        } else {
            kept.push(strain);
        }
    }
    reg.strains = kept;
    while reg.strains.len() > p.microbe.max_strains {
        // the smallest; on a tie the lowest id, which is the earliest in the list
        let mut smallest = 0;
        let mut least = f64::INFINITY;
        for (i, s) in reg.strains.iter().enumerate() {
            let total = s.total_c();
            if total < least {
                least = total;
                smallest = i;
            }
        }
        let strain = reg.strains.remove(smallest);
        bury(&strain, pore, pool);
        events.push(Event::Culled { id: strain.id, step });
    }
    prune_ancestors(reg);
    events
}

/// Keeps the lineage records of living strains and of everything they descend from.
fn prune_ancestors(reg: &mut Registry) {
    let parent_of: std::collections::BTreeMap<u32, Option<u32>> =
        reg.ancestors.iter().map(|a| (a.id, a.parent)).collect();
    let mut keep = std::collections::BTreeSet::new();
    for strain in &reg.strains {
        let mut id = Some(strain.id);
        while let Some(current) = id {
            if !keep.insert(current) {
                break;
            }
            id = parent_of.get(&current).copied().flatten();
        }
    }
    reg.ancestors.retain(|a| keep.contains(&a.id));
}

/// Marks, per block of slots, whether each strain is present there at all.
pub fn refresh_active(reg: &mut Registry) {
    for strain in &mut reg.strains {
        for (block, flag) in strain.active.iter_mut().enumerate() {
            let start = block * BLOCK;
            let end = (start + BLOCK).min(strain.pore_c.len());
            *flag = strain.pore_c[start..end].iter().any(|c| *c > 1e-18);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{Field, N_FIELDS, PoreFields};
    use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
    use crate::net::{BLOCK, N_HID, N_IN, N_OUT};
    use crate::strain::{Ability, Pigment, Registry, Strain, seed_registry};
    use crate::testutil::{Fixture, fixture};

    fn seeded(fx: &Fixture) -> Registry {
        seed_registry(fx.grid.n_slots(), fx.vol.pool_m3, &fx.p)
    }

    fn totals(reg: &Registry) -> Vec<f64> {
        reg.strains.iter().map(|s| s.total_c()).collect()
    }

    fn n_params() -> usize {
        N_HID * N_IN + N_HID + N_OUT * N_HID + N_OUT
    }

    fn differing_params(a: &Strain, b: &Strain) -> usize {
        let flat = |s: &Strain| -> Vec<f32> {
            s.net
                .w1
                .iter()
                .flatten()
                .chain(&s.net.b1)
                .chain(s.net.w2.iter().flatten())
                .chain(&s.net.b2)
                .cloned()
                .collect()
        };
        flat(a).iter().zip(flat(b)).filter(|(x, y)| **x != *y).count()
    }

    #[test]
    fn settling_and_release_conserve_biomass() {
        let fx = fixture();
        let mut reg = seeded(&fx);
        for (i, s) in reg.strains.iter_mut().enumerate() {
            for slot in 0..s.pore_c.len() {
                s.pore_c[slot] = 1e-9 * ((slot + i) % 7) as f64;
            }
        }
        let before = totals(&reg);
        let attach_pool = vec![0.8f32; reg.strains.len()];
        let attach_slot = vec![vec![0.3f32; fx.grid.n_slots()]; reg.strains.len()];
        attach_detach(&mut reg, &attach_pool, &attach_slot, &fx.grid, &fx.vol, &fx.p);
        spread(
            &mut reg,
            &fx.grid.porous_pairs(),
            &creep_pairs(&fx.grid, &fx.vol, &fx.p),
            &fx.vol.crowd_m3,
            &fx.p,
            600.0,
        );
        for (a, b) in before.iter().zip(totals(&reg)) {
            assert!((a - b).abs() / a < 1e-13);
        }
    }

    #[test]
    fn pool_cells_settle_on_surfaces_only() {
        let fx = fixture();
        let mut reg = seeded(&fx);
        let attach_pool = vec![1.0f32; reg.strains.len()];
        let attach_slot = vec![vec![1.0f32; fx.grid.n_slots()]; reg.strains.len()];
        let pool_before = reg.strains[0].pool_c;
        attach_detach(&mut reg, &attach_pool, &attach_slot, &fx.grid, &fx.vol, &fx.p);
        for slot in 0..fx.grid.n_slots() {
            let (x, y) = fx.grid.cell_of(slot);
            // every rock back and face, and sand that touches water
            let rock_skin = !fx.grid.is_inside(slot) && fx.grid.kind(x, y) == crate::grid::CellKind::Rock;
            let surface = rock_skin || fx.grid.water_faces(slot) > 0;
            assert_eq!(reg.strains[0].pore_c[slot] > 0.0, surface, "slot {slot}");
        }
        assert!(reg.strains[0].pool_c < pool_before);
    }

    #[test]
    fn a_strain_that_does_not_want_to_attach_stays_in_the_water() {
        let fx = fixture();
        let mut reg = seeded(&fx);
        let attach_pool = vec![0.0f32; reg.strains.len()];
        let attach_slot = vec![vec![0.0f32; fx.grid.n_slots()]; reg.strains.len()];
        let surface = (0..fx.grid.n_porous()).find(|s| fx.grid.water_faces(*s) > 0).unwrap();
        reg.strains[0].pore_c[surface] = 1e-6;
        let pool_before = reg.strains[0].pool_c;
        attach_detach(&mut reg, &attach_pool, &attach_slot, &fx.grid, &fx.vol, &fx.p);
        assert!(reg.strains[0].pore_c[surface] < 1e-6, "an unwilling film lets go");
        assert!(reg.strains[0].pool_c > pool_before);
        assert_eq!(reg.strains[1].pore_c.iter().sum::<f64>(), 0.0);
    }

    #[test]
    fn unevaluated_slots_fall_back_to_the_open_water_wish() {
        let fx = fixture();
        let surface = (0..fx.grid.n_porous()).find(|s| fx.grid.water_faces(*s) > 0).unwrap();
        let run = |slot_value: f32| {
            let mut reg = seeded(&fx);
            reg.strains[0].pool_c = 0.0;
            reg.strains[0].pore_c[surface] = 1e-6;
            let attach_pool = vec![0.25f32; reg.strains.len()];
            let attach_slot = vec![vec![slot_value; fx.grid.n_slots()]; reg.strains.len()];
            attach_detach(&mut reg, &attach_pool, &attach_slot, &fx.grid, &fx.vol, &fx.p);
            reg.strains[0].pore_c[surface]
        };
        assert_eq!(run(f32::NAN), run(0.25));
        assert!(run(f32::NAN) < run(0.9));
    }

    #[test]
    fn films_creep_into_neighbouring_rock() {
        let fx = fixture();
        let mut reg = seeded(&fx);
        let centre = fx.grid.slot(30, 38).unwrap();
        reg.strains[0].pore_c[centre] = 1e-6;
        spread(&mut reg, &fx.grid.porous_pairs(), &[], &fx.vol.crowd_m3, &fx.p, 600.0);
        let below = fx.grid.slot(30, 39).unwrap();
        let far = fx.grid.slot(10, 39).unwrap();
        assert!(reg.strains[0].pore_c[below] > 0.0);
        assert_eq!(reg.strains[0].pore_c[far], 0.0);
    }

    /// Whether a slot is a rock cell's back (the porous slot of a rock cell).
    fn is_rock_surface(fx: &Fixture, slot: usize) -> bool {
        let (x, y) = fx.grid.cell_of(slot);
        !fx.grid.is_hidden(slot) && fx.grid.kind(x, y) == crate::grid::CellKind::Rock
    }

    #[test]
    fn hidden_rock_surfaces_are_settled_from_the_water() {
        let fx = fixture();
        let (g, p) = (&fx.grid, &fx.p);
        // the whole outline σ·cell_m3/face_m2 = σ·CELL_M = 150 · 0.006 = 0.9 faces, whatever
        // the depth; the drawn face takes A_face/face_m2 of it, the back the rest
        let outline = p.physics.rock_sigma * fx.vol.cell_m3 / fx.vol.face_m2;
        assert!((outline - 150.0 * CELL_M).abs() < 1e-12 && (outline - 0.9).abs() < 1e-12, "{outline}");
        let face = fx.vol.face_m2_of_cell / fx.vol.face_m2;
        let front = outline - face;
        let listed = surface_slots(g, &fx.vol, p);
        for &(slot, weight) in &listed {
            assert!(!g.is_inside(slot));
            let want = if g.is_face(slot) {
                face
            } else if is_rock_surface(&fx, slot) {
                g.water_faces(slot) as f64 + front
            } else {
                g.water_faces(slot) as f64
            };
            assert!((weight - want).abs() <= 1e-12 * want, "slot {slot}: {weight} vs {want}");
        }
        let hidden = (0..g.n_porous()).find(|&s| is_rock_surface(&fx, s) && g.water_faces(s) == 0).unwrap();
        let sand = (0..g.n_porous()).find(|&s| !is_rock_surface(&fx, s) && g.water_faces(s) == 1).unwrap();
        assert!(listed.iter().any(|&(s, _)| s == hidden), "a hidden rock surface is listed");
        let n_rock = (0..g.n_porous()).filter(|&s| is_rock_surface(&fx, s)).count();
        let n_wet_sand = (0..g.n_porous()).filter(|&s| !is_rock_surface(&fx, s) && g.water_faces(s) > 0).count();
        assert_eq!(listed.len(), n_rock + n_wet_sand + g.n_face());
        // what settles is in proportion to the weight
        let mut reg = seeded(&fx);
        let attach_pool = vec![1.0f32; reg.strains.len()];
        let attach_slot = vec![vec![1.0f32; g.n_slots()]; reg.strains.len()];
        attach_detach(&mut reg, &attach_pool, &attach_slot, g, &fx.vol, p);
        let s = &reg.strains[0];
        let ratio = s.pore_c[hidden] / s.pore_c[sand];
        assert!((ratio - front).abs() < 1e-12 * front, "hidden rock against one sand face: {ratio}");
        assert_eq!(s.pore_c[g.inside_of(hidden).unwrap()], 0.0, "its inside gets nothing");
    }

    /// One rock cell of the fixture after `calls` calls of `spread` over `dt_s` each, with
    /// only one of its skin–inside pairs (`creep_pairs`, `which`: 0 the back's, 1 the face's):
    /// (skin carbon, inside carbon).
    fn creep_one(fx: &Fixture, which: usize, skin_c: f64, inside_c: f64, calls: usize, dt_s: f64) -> (f64, f64) {
        let pairs = creep_pairs(&fx.grid, &fx.vol, &fx.p);
        let pair = pairs[which * fx.grid.n_inside()];
        let (skin, inside) = (pair.0 as usize, pair.1 as usize);
        let mut reg = seeded(fx);
        reg.strains[0].pore_c[skin] = skin_c;
        reg.strains[0].pore_c[inside] = inside_c;
        for _ in 0..calls {
            spread(&mut reg, &[], &[pair], &fx.vol.crowd_m3, &fx.p, dt_s);
        }
        (reg.strains[0].pore_c[skin], reg.strains[0].pore_c[inside])
    }

    fn creep_one_cell(fx: &Fixture, surface_c: f64, inside_c: f64, calls: usize, dt_s: f64) -> (f64, f64) {
        creep_one(fx, 0, surface_c, inside_c, calls, dt_s)
    }

    /// The share of a rock cell's outline that is its back, not its face.
    fn back_share(fx: &Fixture) -> f64 {
        1.0 - fx.vol.face_m2_of_cell / (fx.p.physics.rock_sigma * fx.vol.cell_m3)
    }

    #[test]
    fn creep_reaches_the_inside_slowly() {
        let fx = fixture();
        // an hour in creep steps of 600 s
        let (calls, dt_s) = (6, 600.0);
        let days = calls as f64 * dt_s / 86400.0;
        // surface to inside: d_bio·2σ²/φ = 1e-12·45000/0.4 per s = 0.97% of the surface's film a day
        let (surface, gained) = creep_one_cell(&fx, 1e-6, 0.0, calls, dt_s);
        let rate = gained / 1e-6 / days;
        assert!((rate / 0.00972 - 1.0).abs() < 0.05, "surface to inside {rate} /day");
        assert!((surface + gained - 1e-6).abs() < 1e-21);
        // inside to back: d_bio·2σ²/((1 − f)·φ) = 1.22% of the inside's film a day over the
        // whole outline, of which the back is all but the face
        let (gained, _) = creep_one_cell(&fx, 0.0, 1e-6, calls, dt_s);
        let rate = gained / 1e-6 / days;
        assert!((rate / (0.01215 * back_share(&fx)) - 1.0).abs() < 0.05, "inside to back {rate} /day");
        // face to inside: the same 0.97% a day of the face's film as from the back
        let (face, gained) = creep_one(&fx, 1, 1e-9, 0.0, calls, dt_s);
        let rate = gained / 1e-9 / days;
        assert!((rate / 0.00972 - 1.0).abs() < 0.05, "face to inside {rate} /day");
        assert!((face + gained - 1e-9).abs() < 1e-24);
    }

    #[test]
    fn creep_settles_at_equal_crowding() {
        let fx = fixture();
        // 400 days in steps of a day; the share approaches its end at 2.2% a day
        let (surface, inside) = creep_one_cell(&fx, 1e-6, 0.0, 400, 86400.0);
        let share = surface / (surface + inside);
        // equal C/crowd_m3: the back holds its share of the two's crowding water; without a
        // face (φ·V against 0.8·φ·V) that was 1.25/2.25 = 0.556
        let (back, inner) = fx.grid.inside_pairs()[0];
        let (cb, ci) = (fx.vol.crowd_m3[back as usize], fx.vol.crowd_m3[inner as usize]);
        assert!((share - cb / (cb + ci)).abs() < 0.01, "back share {share}");
        assert!(share < 0.556 && share > 0.5, "{share}");
        assert!((surface + inside - 1e-6).abs() < 1e-20);
    }

    #[test]
    fn creep_conserves_carbon() {
        let fx = fixture();
        let g = &fx.grid;
        let mut reg = seeded(&fx);
        for (i, s) in reg.strains.iter_mut().enumerate() {
            for slot in 0..s.pore_c.len() {
                s.pore_c[slot] = 1e-9 * ((slot * 7 + i * 3) % 11) as f64;
            }
        }
        // between a cell's back, face and inside alone: each cell keeps its carbon
        let cell_c = |reg: &Registry| -> Vec<f64> {
            g.inside_pairs()
                .iter()
                .map(|&(s, i)| {
                    let f = g.face_of(s as usize).unwrap();
                    reg.strains[0].pore_c[s as usize] + reg.strains[0].pore_c[i as usize] + reg.strains[0].pore_c[f]
                })
                .collect()
        };
        let skins = creep_pairs(g, &fx.vol, &fx.p);
        let before_cells = cell_c(&reg);
        let before = totals(&reg);
        let start = reg.strains[0].pore_c.clone();
        for _ in 0..100 {
            spread(&mut reg, &[], &skins, &fx.vol.crowd_m3, &fx.p, 600.0);
        }
        for (a, b) in before_cells.iter().zip(cell_c(&reg)) {
            assert!((a - b).abs() <= 1e-14 * a.max(1e-30), "{a} -> {b}");
        }
        assert!(reg.strains[0].pore_c != start, "something moved");
        // with the in-plane pairs too
        for _ in 0..100 {
            spread(&mut reg, &g.porous_pairs(), &skins, &fx.vol.crowd_m3, &fx.p, 600.0);
        }
        for (a, b) in before.iter().zip(totals(&reg)) {
            assert!((a - b).abs() / a < 1e-13, "{a} -> {b}");
        }
    }

    fn mutate_once(reg: &mut Registry, step: u64, p: &crate::params::Params) -> Vec<Event> {
        let new_c: Vec<f64> = (0..reg.strains.len()).map(|i| if i == 0 { 1e9 } else { 0.0 }).collect();
        let best = vec![Some(0usize); reg.strains.len()];
        mutate(reg, 42, step, &new_c, &best, p)
    }

    fn three_ability_parent(p: &crate::params::Params) -> Registry {
        let mut reg = seed_registry(4, 1.0, p);
        reg.strains.truncate(1);
        reg.ancestors.truncate(1);
        reg.next_id = 1;
        reg.strains[0].abilities = Ability::AerobicHet.bit() | Ability::Denit.bit() | Ability::AmmOx.bit();
        reg.strains[0].pore_c[0] = 1e-3;
        reg
    }

    #[test]
    fn mutation_is_deterministic_and_keeps_biomass() {
        let p = crate::params::Params::default_params();
        let mut a = three_ability_parent(&p);
        let mut b = a.clone();
        let ea = mutate_once(&mut a, 7, &p);
        let eb = mutate_once(&mut b, 7, &p);
        assert_eq!(a, b);
        assert_eq!(ea.len(), 1);
        assert_eq!(format!("{ea:?}"), format!("{eb:?}"));
        assert_eq!(a.strains.len(), 2);
        let (parent, child) = (&a.strains[0], &a.strains[1]);
        assert_eq!(child.parent, Some(parent.id));
        assert_eq!(child.born_step, 7);
        assert!((child.pore_c[0] - 1e-6).abs() < 1e-18, "a thousandth of the parent's biomass there");
        assert!((parent.pore_c[0] + child.pore_c[0] - 1e-3).abs() < 1e-18);
        assert!(child.active[0]);
        assert_eq!(a.ancestors.len(), 2);
        // a different step gives a different mutant
        let mut c = three_ability_parent(&p);
        mutate_once(&mut c, 8, &p);
        assert_ne!(c.strains[1].net, child.net);
    }

    /// The mutant's network, hashed. The values were taken before `perturb_net` was given the
    /// network alone (stage 2, for the corals' networks): the refactoring changed no number.
    #[test]
    fn mutating_strains_is_unchanged() {
        let p = crate::params::Params::default_params();
        let hash = |step: u64| {
            let mut reg = three_ability_parent(&p);
            mutate_once(&mut reg, step, &p);
            let n = &reg.strains[1].net;
            let bytes: Vec<u8> =
                n.w1.iter()
                    .flatten()
                    .chain(&n.b1)
                    .chain(n.w2.iter().flatten())
                    .chain(&n.b2)
                    .flat_map(|v| v.to_le_bytes())
                    .collect();
            crc32fast::hash(&bytes)
        };
        assert_eq!([hash(7), hash(8), hash(9)], [4092642098, 2644684586, 653499977]);
    }

    #[test]
    fn no_growth_no_mutants() {
        let p = crate::params::Params::default_params();
        let mut reg = three_ability_parent(&p);
        let events = mutate(&mut reg, 42, 3, &[0.0], &[Some(0)], &p);
        assert!(events.is_empty() && reg.strains.len() == 1);
    }

    #[test]
    fn mutation_statistics() {
        let p = crate::params::Params::default_params();
        let (mut changed, mut gains, mut losses) = (0usize, 0usize, 0usize);
        let n = 10_000;
        for step in 0..n {
            let mut reg = three_ability_parent(&p);
            mutate_once(&mut reg, step as u64, &p);
            let (parent, child) = (&reg.strains[0], &reg.strains[1]);
            changed += differing_params(parent, child);
            assert!(child.abilities != 0, "a mutant never loses its last ability");
            if child.abilities & !parent.abilities != 0 {
                gains += 1;
            }
            if parent.abilities & !child.abilities != 0 {
                losses += 1;
            }
        }
        let share = changed as f64 / (n * n_params()) as f64;
        assert!((share - 0.20).abs() < 0.01, "share of weights changed: {share}");
        assert!((gains as f64 / n as f64 - 0.02).abs() < 0.005, "gains: {gains}");
        assert!((losses as f64 / n as f64 - 0.02).abs() < 0.005, "losses: {losses}");
    }

    #[test]
    fn a_strain_with_one_ability_cannot_lose_it() {
        let p = crate::params::Params::default_params();
        for step in 0..3000 {
            let mut reg = three_ability_parent(&p);
            reg.strains[0].abilities = Ability::Graze.bit();
            mutate_once(&mut reg, step, &p);
            assert_ne!(reg.strains[1].abilities, 0);
        }
    }

    #[test]
    fn gaining_photosynthesis_brings_a_pigment() {
        let p = crate::params::Params::default_params();
        let mut seen = false;
        for step in 0..20_000 {
            let mut reg = three_ability_parent(&p);
            mutate_once(&mut reg, step, &p);
            let child = &reg.strains[1];
            if child.has(Ability::Photo) {
                assert_ne!(child.pigment, Pigment::None);
                seen = true;
            }
        }
        assert!(seen, "no mutant gained photosynthesis in 20 000 tries");
    }

    fn many_strains(fx: &Fixture, n: usize) -> Registry {
        let mut reg = seeded(fx);
        let template = reg.strains[0].clone();
        reg.strains.clear();
        reg.ancestors.clear();
        for i in 0..n {
            let mut s = template.clone();
            s.id = i as u32;
            s.pool_c = 1e-6 * (i + 1) as f64;
            s.pore_c[5] = 2e-6 * (i + 1) as f64;
            reg.ancestors.push(crate::strain::LineageRecord {
                id: s.id,
                parent: None,
                born_step: 0,
                abilities: s.abilities,
            });
            reg.strains.push(s);
        }
        reg.next_id = n as u32;
        reg
    }

    #[test]
    fn cap_removes_the_smallest_and_returns_its_matter() {
        let fx = fixture();
        let mut reg = many_strains(&fx, 201);
        let mut pore = PoreFields::new(fx.grid.n_porous());
        let mut pool = [0.0; N_FIELDS];
        let events = enforce_limits(&mut reg, 99, &mut pore, &mut pool, &fx.p);
        assert_eq!(reg.strains.len(), 200);
        assert!(reg.strains.iter().all(|s| s.id != 0), "strain 0 was the smallest");
        assert!(matches!(events.as_slice(), [Event::Culled { id: 0, step: 99 }]));
        assert!((pool[Field::PomC as usize] - 1e-6).abs() < 1e-20);
        assert!((pool[Field::PomN as usize] - 1e-6 * BIOMASS_N_PER_C).abs() < 1e-20);
        assert!((pore.f[Field::PomC as usize][5] - 2e-6).abs() < 1e-20);
        assert!((pore.f[Field::PomP as usize][5] - 2e-6 * BIOMASS_P_PER_C).abs() < 1e-20);
        assert_eq!(reg.ancestors.len(), 200);
    }

    #[test]
    fn a_vanished_strain_is_removed() {
        let fx = fixture();
        let mut reg = many_strains(&fx, 3);
        reg.strains[1].pool_c = 1e-14;
        reg.strains[1].pore_c[5] = 1e-14;
        let mut pore = PoreFields::new(fx.grid.n_porous());
        let mut pool = [0.0; N_FIELDS];
        let events = enforce_limits(&mut reg, 5, &mut pore, &mut pool, &fx.p);
        assert!(matches!(events.as_slice(), [Event::Extinct { id: 1, step: 5 }]));
        assert_eq!(reg.strains.iter().map(|s| s.id).collect::<Vec<_>>(), vec![0, 2]);
        assert!((pool[Field::PomC as usize] - 1e-14).abs() < 1e-28, "even its last traces are kept");
    }

    #[test]
    fn ancestors_are_pruned_to_living_lines() {
        let fx = fixture();
        let mut reg = many_strains(&fx, 4); // ids 0 (A), 1 (B), 2 (C), 3 (D)
        reg.strains[1].parent = Some(0);
        reg.strains[2].parent = Some(1);
        reg.ancestors[1].parent = Some(0);
        reg.ancestors[2].parent = Some(1);
        for dead in [1usize, 3] {
            reg.strains[dead].pool_c = 0.0;
            reg.strains[dead].pore_c[5] = 0.0;
        }
        let mut pore = PoreFields::new(fx.grid.n_porous());
        let mut pool = [0.0; N_FIELDS];
        enforce_limits(&mut reg, 1, &mut pore, &mut pool, &fx.p);
        let mut kept: Vec<u32> = reg.ancestors.iter().map(|a| a.id).collect();
        kept.sort();
        assert_eq!(kept, vec![0, 1, 2], "B is dead but still an ancestor of C; D left no line");
    }

    #[test]
    fn active_flags_follow_the_biomass() {
        let fx = fixture();
        let mut reg = seeded(&fx);
        let slot = BLOCK + 3;
        reg.strains[0].pore_c[slot] = 1e-9;
        refresh_active(&mut reg);
        assert!(!reg.strains[0].active[0] && reg.strains[0].active[1]);
        assert!(reg.strains[1].active.iter().all(|a| !a));
    }
}
