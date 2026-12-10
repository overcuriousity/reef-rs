//! Microbial strains: a network, a set of abilities, a pigment, and where the strain lives.

use serde::{Deserialize, Serialize};

use crate::fields::{Field, PoreFields, Volumes};
use crate::grid::{CellKind, Grid};
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::light::{N_BANDS, band_centre_nm};
use crate::net::{BLOCK, N_OUT, Net, OUT_ATTACH, OUT_DORMANT};
use crate::params::Params;

/// The ways of making a living a strain can carry. The index is also the network output
/// that sets how strongly the ability runs.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Ability {
    /// Eats labile organic matter, breathing oxygen.
    AerobicHet = 0,
    /// Oxidises ammonia to nitrite.
    AmmOx = 1,
    /// Oxidises nitrite to nitrate.
    NitOx = 2,
    /// Eats labile organic matter, breathing nitrate where oxygen is gone.
    Denit = 3,
    /// Fixes carbon with light.
    Photo = 4,
    /// Takes nitrogen from dissolved N2.
    NFix = 5,
    /// Eats other strains.
    Graze = 6,
    /// Builds a silica shell, as diatoms do: growth gets cheaper, but needs dissolved silicate.
    Shell = 7,
}

pub const N_ABILITIES: usize = 8;

impl Ability {
    pub const ALL: [Ability; N_ABILITIES] = [
        Ability::AerobicHet,
        Ability::AmmOx,
        Ability::NitOx,
        Ability::Denit,
        Ability::Photo,
        Ability::NFix,
        Ability::Graze,
        Ability::Shell,
    ];

    pub const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Light-harvesting pigment; decides which colours a strain can use and how its films look.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pigment {
    None,
    /// Diatom-like: absorbs blue to green.
    Brown,
    /// Red cyanobacteria-like: also absorbs green to yellow.
    Red,
    /// Green algae-like: absorbs blue and red, reflects green.
    Green,
}

/// Light absorption per band, in m² per mol of biomass carbon.
pub fn pigment_absorption(pigment: Pigment, p: &Params) -> [f32; N_BANDS] {
    pigment_absorption_peaking(pigment, p.light.pigment_peak)
}

/// `pigment_absorption` with the peak given, m² per mol C.
pub fn pigment_absorption_peaking(pigment: Pigment, peak: f64) -> [f32; N_BANDS] {
    // (centre nm, width nm, weight) of each absorption peak
    let peaks: &[(f64, f64, f64)] = match pigment {
        Pigment::None => return [0.0; N_BANDS],
        Pigment::Brown => &[(440.0, 30.0, 1.0), (500.0, 30.0, 0.6), (675.0, 12.0, 0.5)],
        Pigment::Red => &[(440.0, 25.0, 0.8), (560.0, 25.0, 0.9), (675.0, 12.0, 0.5)],
        Pigment::Green => &[(440.0, 20.0, 1.0), (470.0, 20.0, 0.6), (660.0, 15.0, 0.6)],
    };
    let shape: [f64; N_BANDS] = std::array::from_fn(|b| {
        let nm = band_centre_nm(b);
        peaks.iter().map(|(c, s, w)| w * (-0.5 * ((nm - c) / s).powi(2)).exp()).sum()
    });
    let max = shape.iter().cloned().fold(0.0, f64::max);
    shape.map(|v| (v / max * peak) as f32)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strain {
    pub id: u32,
    pub parent: Option<u32>,
    pub born_step: u64,
    /// Bit set of `Ability`.
    pub abilities: u8,
    pub pigment: Pigment,
    pub net: Net,
    /// Biomass drifting in the open water, mol C.
    pub pool_c: f64,
    /// Biomass in each porous slot, mol C.
    pub pore_c: Vec<f64>,
    /// Silica frustules carried by drifting biomass in open water, mol Si (SiO2).
    #[serde(default)]
    pub pool_si: f64,
    /// Silica frustules carried by biofilm biomass per porous slot, mol Si (SiO2).
    /// Empty when this strain holds no silica in pores; length `pore_c.len()` when allocated.
    #[serde(default)]
    pub pore_si: Vec<f64>,
    /// Per block of `BLOCK` slots: whether the strain is present there at all.
    pub active: Vec<bool>,
}

impl Strain {
    pub fn has(&self, a: Ability) -> bool {
        self.abilities & a.bit() != 0
    }

    pub fn n_abilities(&self) -> u32 {
        self.abilities.count_ones()
    }

    pub fn total_c(&self) -> f64 {
        self.pool_c + self.pore_c.iter().sum::<f64>()
    }

    pub fn total_si(&self) -> f64 {
        self.pool_si + self.pore_si.iter().sum::<f64>()
    }

    pub fn pore_si_at(&self, slot: usize) -> f64 {
        self.pore_si.get(slot).copied().unwrap_or(0.0)
    }

    pub fn add_pore_si(&mut self, slot: usize, d_si: f64) {
        if d_si == 0.0 {
            return;
        }
        if self.pore_si.is_empty() {
            if d_si <= 0.0 {
                return;
            }
            self.pore_si.resize(self.pore_c.len(), 0.0);
        }
        if let Some(v) = self.pore_si.get_mut(slot) {
            *v = (*v + d_si).max(0.0);
        }
    }

    /// Removes up to `amount_c` mol C from `pool_c` and the proportional frustule silica from
    /// `pool_si`, returning `(taken_c, taken_si)`. If `pool_c` reaches 0, all remaining
    /// `pool_si` is released with it so no silica is orphaned on zero biomass.
    pub fn take_pool_c(&mut self, amount_c: f64) -> (f64, f64) {
        let have_c = self.pool_c.max(0.0);
        let taken_c = amount_c.clamp(0.0, have_c);
        let taken_si = if have_c > 0.0 && self.pool_si > 0.0 {
            if taken_c >= have_c {
                let s = self.pool_si;
                self.pool_si = 0.0;
                s
            } else {
                let s = (self.pool_si * (taken_c / have_c)).clamp(0.0, self.pool_si);
                self.pool_si -= s;
                s
            }
        } else {
            0.0
        };
        self.pool_c = (self.pool_c - taken_c).max(0.0);
        (taken_c, taken_si)
    }

    /// Removes up to `amount_c` mol C from `pore_c[slot]` and the proportional frustule silica
    /// from `pore_si[slot]`, returning `(taken_c, taken_si)`.
    pub fn take_pore_c(&mut self, slot: usize, amount_c: f64) -> (f64, f64) {
        let have_c = self.pore_c.get(slot).copied().unwrap_or(0.0).max(0.0);
        let taken_c = amount_c.clamp(0.0, have_c);
        let taken_si = if have_c > 0.0 {
            if let Some(si_slot) = self.pore_si.get_mut(slot) {
                if *si_slot > 0.0 {
                    if taken_c >= have_c {
                        let s = *si_slot;
                        *si_slot = 0.0;
                        s
                    } else {
                        let s = (*si_slot * (taken_c / have_c)).clamp(0.0, *si_slot);
                        *si_slot -= s;
                        s
                    }
                } else {
                    0.0
                }
            } else {
                0.0
            }
        } else {
            0.0
        };
        if let Some(c_slot) = self.pore_c.get_mut(slot) {
            *c_slot = (*c_slot - taken_c).max(0.0);
        }
        (taken_c, taken_si)
    }
}

/// Who descends from whom. Kept for living strains and all their ancestors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineageRecord {
    pub id: u32,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub abilities: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    pub strains: Vec<Strain>,
    pub next_id: u32,
    pub ancestors: Vec<LineageRecord>,
}

/// The most strains a split may leave alive: the design's limit on strains (section 6.4).
pub const SPLIT_LIMIT: usize = 200;

/// Divides `amount` into `k` parts: `k - 1` equal shares and a remainder at least as large.
/// Every share is a whole multiple of the spacing of floating-point numbers at `amount`, so
/// the parts, added in any order, give back exactly `amount`.
fn divide(amount: f64, k: usize) -> (f64, f64) {
    let size = amount.abs();
    let spacing = f64::from_bits(size.to_bits() + 1) - size;
    // `size` is a whole number of spacings, fewer than 2^53, so this count is exact
    let units = (size / spacing) as u64;
    let share = ((units / k as u64) as f64 * spacing).copysign(amount);
    (amount - (k - 1) as f64 * share, share)
}

impl Registry {
    /// Splits a strain into itself and one new strain per network in `parts`. Its biomass in the
    /// open water and in every slot is divided evenly; the original keeps the remainder, so the
    /// parts sum exactly to what was there. Each new strain carries the original's abilities,
    /// pigment and map of blocks, the given network, a fresh id and a lineage record. Refuses,
    /// changing nothing, an unknown id or a split that would leave more than `SPLIT_LIMIT`
    /// strains. Returns the new ids in the order of `parts`.
    ///
    /// `SPLIT_LIMIT` equals the default `microbe.max_strains`; a caller whose world carries a
    /// lower limit must check that itself, or the twins are culled at the next hourly limit.
    /// The step after a split starts every strain's hourly growth tally afresh, as after a
    /// mutation, so a split run is not comparable step for step with an unsplit one.
    pub fn split_strain(&mut self, id: u32, parts: &[Net], step: u64) -> Result<Vec<u32>, String> {
        let i = self.strains.iter().position(|s| s.id == id).ok_or_else(|| format!("no living strain {id}"))?;
        let after = self.strains.len() + parts.len();
        if after > SPLIT_LIMIT {
            return Err(format!("the split would leave {after} strains, more than the limit of {SPLIT_LIMIT}"));
        }
        let k = parts.len() + 1;
        let original = &mut self.strains[i];
        let (rest, pool_share) = divide(original.pool_c, k);
        original.pool_c = rest;
        let (rest_si, pool_si_share) = divide(original.pool_si, k);
        original.pool_si = rest_si;
        let mut pore_share = vec![0.0; original.pore_c.len()];
        for (c, share) in original.pore_c.iter_mut().zip(&mut pore_share) {
            let (rest, s) = divide(*c, k);
            *c = rest;
            *share = s;
        }
        let mut pore_si_share = vec![0.0; original.pore_si.len()];
        for (si, share) in original.pore_si.iter_mut().zip(&mut pore_si_share) {
            let (rest, s) = divide(*si, k);
            *si = rest;
            *share = s;
        }
        let template = original.clone();
        let mut ids = Vec::with_capacity(parts.len());
        for net in parts {
            let twin = Strain {
                id: self.next_id,
                parent: Some(id),
                born_step: step,
                net: net.clone(),
                pool_c: pool_share,
                pore_c: pore_share.clone(),
                pool_si: pool_si_share,
                pore_si: pore_si_share.clone(),
                ..template.clone()
            };
            self.next_id += 1;
            self.ancestors.push(LineageRecord {
                id: twin.id,
                parent: Some(id),
                born_step: step,
                abilities: twin.abilities,
            });
            ids.push(twin.id);
            self.strains.push(twin);
        }
        Ok(ids)
    }
}

/// How strongly a seed runs each of its abilities. Close to full strength, but far enough
/// from it that a mutation can still move the level either way.
pub const SEED_LEVEL: f32 = 0.9;

/// The eight seed strains, modelled on real groups, drifting in the open water.
///
/// They carry abilities but no regulation: each runs its abilities at a constant level, so
/// any responsiveness found later was evolved.
/// `n_slots` is the number of slots, rock insides included.
pub fn seed_registry(n_slots: usize, pool_m3: f64, p: &Params) -> Registry {
    use Ability::*;
    // (abilities, pigment, tendency to settle on surfaces)
    let seeds: [(&[Ability], Pigment, f32); 8] = [
        (&[AmmOx], Pigment::None, 0.8),             // ammonia-oxidising archaea
        (&[NitOx], Pigment::None, 0.8),             // nitrite oxidisers
        (&[AerobicHet], Pigment::None, 0.5),        // oxygen-using consumers
        (&[AerobicHet, Denit], Pigment::None, 0.8), // nitrate breathers
        (&[Photo, Shell], Pigment::Brown, 0.8),     // diatoms
        (&[Photo, NFix], Pigment::Red, 0.8),        // cyanobacteria
        (&[Graze], Pigment::None, 0.5),             // single-celled grazers
        (&[Photo], Pigment::Green, 0.8),            // green algae
    ];
    let strains: Vec<Strain> = seeds
        .iter()
        .enumerate()
        .map(|(id, (abilities, pigment, attach))| {
            let mut levels = [0.02f32; N_OUT];
            let mut bits = 0u8;
            for a in abilities.iter() {
                levels[*a as usize] = SEED_LEVEL;
                bits |= a.bit();
            }
            levels[OUT_ATTACH] = *attach;
            levels[OUT_DORMANT] = 0.02;
            Strain {
                id: id as u32,
                parent: None,
                born_step: 0,
                abilities: bits,
                pigment: *pigment,
                net: Net::flat(levels),
                pool_c: p.microbe.seed_c * pool_m3,
                pore_c: vec![0.0; n_slots],
                pool_si: 0.0,
                pore_si: if bits & Ability::Shell.bit() != 0 { vec![0.0; n_slots] } else { Vec::new() },
                active: vec![false; n_slots.div_ceil(BLOCK)],
            }
        })
        .collect();
    let ancestors = strains
        .iter()
        .map(|s| LineageRecord { id: s.id, parent: None, born_step: 0, abilities: s.abilities })
        .collect();
    Registry { next_id: strains.len() as u32, strains, ancestors }
}

/// Live rock: rock that comes out of a running tank with its films in place. Every seed
/// strain is put into the rock cells within `live_rock.depth` cells of open water, at the
/// density the parameters give for it per m³ of pore water, on the back and in the inside
/// alike, and into every rock cell's face, wherever it lies, in full. The dead material that breaks down over the first weeks (`live_rock.dead_c` per m³
/// of the cell's pore water) is all put inside. Sand starts bare. Densities of zero give dry
/// rock.
pub fn place_live_rock(reg: &mut Registry, pore: &mut PoreFields, grid: &Grid, vol: &Volumes, p: &Params) {
    let lr = &p.live_rock;
    // `live_rock.depth` counts fine cells of 3 mm (3 = 9 mm). In environment cells that is 1.5:
    // the first layer is live rock in full, the second holds half the films and half the dead
    // material, so the tank starts with the amounts it had on 3 mm cells. `share_of` gives a
    // layer's share.
    let depth_cells = lr.depth as f64 * crate::config::FINE_M / crate::config::CELL_M;
    let share_of = |layer: usize| (depth_cells - (layer as f64 - 1.0)).clamp(0.0, 1.0);
    // steps from open water, through rock only
    let mut depth = vec![usize::MAX; grid.n_porous()];
    let mut queue = std::collections::VecDeque::new();
    let is_rock = |slot: usize| {
        let (x, y) = grid.slot_xy(slot);
        grid.kind(x, y) == CellKind::Rock
    };
    for slot in 0..grid.n_porous() {
        if is_rock(slot) && grid.water_faces(slot) > 0 {
            depth[slot] = 1;
            queue.push_back(slot);
        }
    }
    while let Some(slot) = queue.pop_front() {
        if share_of(depth[slot] + 1) <= 0.0 {
            continue;
        }
        let (x, y) = grid.slot_xy(slot);
        for (nx, ny) in grid.neighbours(x, y) {
            if let Some(n) = grid.slot(nx, ny)
                && is_rock(n)
                && depth[n] == usize::MAX
            {
                depth[n] = depth[slot] + 1;
                queue.push_back(n);
            }
        }
    }
    // the live rock cells: (surface, inside), in slot order
    let live: Vec<(usize, usize, f64)> = grid
        .inside_pairs()
        .iter()
        .map(|&(s, i)| (s as usize, i as usize))
        .filter(|&(s, _)| depth[s] != usize::MAX)
        .map(|(s, i)| (s, i, share_of(depth[s])))
        .collect();
    // the dead material live rock brings along, all of the cell's inside: per m³ of the
    // cell's pore water, which back and face together count crowding against
    for &(surface, inside, share) in &live {
        let face = grid.face_of(surface).expect("a rock cell has a face");
        let dead = lr.dead_c * (vol.crowd_m3[surface] + vol.crowd_m3[face]) * share;
        pore.f[Field::PomC as usize][inside] += dead;
        pore.f[Field::PomN as usize][inside] += dead * BIOMASS_N_PER_C;
        pore.f[Field::PomP as usize][inside] += dead * BIOMASS_P_PER_C;
    }
    for (strain, density) in reg.strains.iter_mut().zip(&lr.c) {
        if *density <= 0.0 {
            continue;
        }
        for &(surface, inside, share) in &live {
            for slot in [surface, inside] {
                strain.pore_c[slot] = density * vol.pore_water_m3[slot] * share;
                strain.active[slot / BLOCK] = true;
            }
        }
        // every face is an outer surface of the rock, live in full wherever it lies
        for (_, face) in grid.face_pairs() {
            let face = face as usize;
            strain.pore_c[face] = density * vol.pore_water_m3[face];
            strain.active[face / BLOCK] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_limit_is_the_default_strain_limit() {
        assert_eq!(SPLIT_LIMIT, crate::params::Params::default_params().microbe.max_strains);
    }
    use crate::light::N_BANDS;
    use crate::net::{BLOCK, N_OUT, OUT_ATTACH, OUT_DORMANT};
    use crate::params::Params;

    #[test]
    fn eight_seeds() {
        let p = Params::default_params();
        let r = seed_registry(1000, 0.3, &p);
        assert_eq!(r.strains.len(), 8);
        assert_eq!(r.next_id, 8);
        for (i, s) in r.strains.iter().enumerate() {
            assert_eq!(s.id, i as u32);
            assert_eq!(s.parent, None);
            assert_eq!(s.born_step, 0);
            assert!((s.pool_c - 1.0e-6 * 0.3).abs() < 1e-18);
            assert_eq!(s.pore_c.len(), 1000);
            assert!(s.pore_c.iter().all(|c| *c == 0.0));
            assert_eq!(s.active.len(), 1000usize.div_ceil(BLOCK));
            assert!(s.net.w1.iter().flatten().all(|w| *w == 0.0), "seeds have no regulation");
        }
        assert!(r.strains[0].has(Ability::AmmOx) && r.strains[0].n_abilities() == 1);
        assert!(r.strains[1].has(Ability::NitOx));
        assert!(r.strains[2].has(Ability::AerobicHet) && !r.strains[2].has(Ability::Denit));
        assert!(r.strains[3].has(Ability::Denit) && r.strains[3].has(Ability::AerobicHet));
        assert!(r.strains[4].has(Ability::Photo) && r.strains[4].pigment == Pigment::Brown);
        assert!(r.strains[5].has(Ability::Photo) && r.strains[5].has(Ability::NFix));
        assert_eq!(r.strains[5].pigment, Pigment::Red);
        assert!(r.strains[6].has(Ability::Graze));
        assert_eq!(r.ancestors.len(), 8);
    }

    #[test]
    fn seeds_run_their_abilities_at_a_constant_level() {
        let p = Params::default_params();
        let r = seed_registry(10, 0.3, &p);
        let x = [3.0f32; crate::net::N_IN];
        let out: [f32; N_OUT] = r.strains[3].net.eval(&x);
        assert!((out[Ability::AerobicHet as usize] - SEED_LEVEL).abs() < 1e-6);
        assert!((out[Ability::Denit as usize] - SEED_LEVEL).abs() < 1e-6);
        assert!((out[OUT_ATTACH] - 0.8).abs() < 1e-6);
        assert!((out[OUT_DORMANT] - 0.02).abs() < 1e-6);
        let free = r.strains[2].net.eval(&x); // consumers drift more than they settle
        assert!((free[OUT_ATTACH] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn live_rock_carries_every_seed_near_its_surface_only() {
        let cfg = crate::config::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 11 };
        let g = crate::layout::generate_layout(&cfg);
        let p = Params::default_params();
        let vol = Volumes::new(&cfg, &g, &p, 1.0);
        let mut r = seed_registry(g.n_slots(), vol.pool_m3, &p);
        let mut pore = PoreFields::new(g.n_slots());
        place_live_rock(&mut r, &mut pore, &g, &vol, &p);
        for (s, density) in r.strains.iter().zip(&p.live_rock.c) {
            let mut filled = 0;
            for slot in 0..g.n_porous() {
                let (x, y) = g.slot_xy(slot);
                let here = s.pore_c[slot];
                if g.kind(x, y) == CellKind::Sand {
                    assert_eq!(here, 0.0, "sand starts bare");
                } else if g.water_faces(slot) > 0 {
                    assert!((here - density * vol.pore_water_m3[slot]).abs() < 1e-18);
                }
                if here > 0.0 {
                    filled += 1;
                    assert!(s.active[slot / BLOCK]);
                }
            }
            let rock = (0..g.n_porous()).filter(|s| g.kind(g.slot_xy(*s).0, g.slot_xy(*s).1) == CellKind::Rock).count();
            assert!(filled > 0 && filled < rock, "{filled} of {rock} rock cells filled");
        }
    }

    /// A small tank with live rock placed: grid, volumes, parameters, registry and pores.
    fn live_rock_tank() -> (Grid, Volumes, Params, Registry, PoreFields) {
        let cfg = crate::config::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 11 };
        let g = crate::layout::generate_layout(&cfg);
        let p = Params::default_params();
        let vol = Volumes::new(&cfg, &g, &p, 1.0);
        let mut r = seed_registry(g.n_slots(), vol.pool_m3, &p);
        let mut pore = PoreFields::new(g.n_slots());
        place_live_rock(&mut r, &mut pore, &g, &vol, &p);
        (g, vol, p, r, pore)
    }

    #[test]
    fn dead_material_is_placed_inside() {
        let (g, vol, p, r, pore) = live_rock_tank();
        let pom = |f: Field, slot: usize| pore.f[f as usize][slot];
        let mut selected = 0;
        for (surface, inside) in g.inside_pairs() {
            let (surface, inside) = (surface as usize, inside as usize);
            assert_eq!(pom(Field::PomC, surface), 0.0, "rock surfaces start without dead material");
            let has_film = r.strains[0].pore_c[surface] > 0.0;
            // the cell at the water in full, the cell behind it at half (9 mm of live rock)
            let share = if g.water_faces(surface) > 0 { 1.0 } else { 0.5 };
            let want = if has_film { p.live_rock.dead_c * p.physics.porosity_rock * vol.cell_m3 * share } else { 0.0 };
            assert!((pom(Field::PomC, inside) - want).abs() <= 1e-15 * want, "inside {inside}");
            assert!((pom(Field::PomN, inside) - want * BIOMASS_N_PER_C).abs() <= 1e-15 * want);
            assert!((pom(Field::PomP, inside) - want * BIOMASS_P_PER_C).abs() <= 1e-15 * want);
            selected += has_film as usize;
        }
        assert!(selected > 0);
        for slot in 0..g.n_porous() {
            if g.inside_of(slot).is_none() {
                assert_eq!(pom(Field::PomC, slot), 0.0, "sand starts without dead material");
            }
        }
    }

    #[test]
    fn live_rock_films_sit_on_surface_and_inside() {
        let (g, vol, p, r, _) = live_rock_tank();
        for (s, density) in r.strains.iter().zip(&p.live_rock.c) {
            let mut selected = 0;
            for (surface, inside) in g.inside_pairs() {
                let (surface, inside) = (surface as usize, inside as usize);
                let on_surface = s.pore_c[surface];
                if g.water_faces(surface) > 0 {
                    assert!(on_surface > 0.0, "rock touching water is live");
                }
                if on_surface > 0.0 {
                    selected += 1;
                    let share = if g.water_faces(surface) > 0 { 1.0 } else { 0.5 };
                    let want = density * vol.pore_water_m3[surface] * share;
                    assert!((on_surface - want).abs() <= 1e-15 * on_surface);
                    let want = density * vol.pore_water_m3[inside] * share;
                    assert!((s.pore_c[inside] - want).abs() <= 1e-15 * want, "inside {inside}");
                    assert!(s.active[surface / BLOCK] && s.active[inside / BLOCK]);
                } else {
                    assert_eq!(s.pore_c[inside], 0.0, "rock too deep stays bare inside too");
                }
            }
            assert!(selected > 0 && selected < g.n_inside(), "{selected} of {} rock cells", g.n_inside());
            // per rock cell at the water, back, inside and face hold the same carbon as one film
            // over the cell's whole pore water
            let (surface, inside) = g
                .inside_pairs()
                .into_iter()
                .find(|&(su, _)| g.water_faces(su as usize) > 0)
                .expect("a rock cell at the water");
            let face = g.face_of(surface as usize).unwrap();
            let cell = s.pore_c[surface as usize] + s.pore_c[inside as usize] + s.pore_c[face];
            let want = density * p.physics.porosity_rock * vol.cell_m3;
            assert!((cell - want).abs() <= 1e-14 * want, "{cell} vs {want}");
            // every face is live in full, however deep its cell lies
            for (_, face) in g.face_pairs() {
                let (face, want) = (face as usize, density * vol.pore_water_m3[face as usize]);
                assert!((s.pore_c[face] - want).abs() <= 1e-15 * want, "face {face}");
                assert!(s.active[face / BLOCK]);
            }
        }
    }

    #[test]
    fn live_rock_starts_with_the_same_amounts_per_rock_face() {
        // Films reach 9 mm into the rock: on 6 mm cells the cell at the water is live in full
        // and the cell behind it at half, which is the 9 mm that three cells of 3 mm held.
        let (g, vol, p, r, _) = live_rock_tank();
        let (s, density) = (&r.strains[2], p.live_rock.c[2]);
        let (mut at_water, mut behind) = (0, 0);
        for (surface, inside) in g.inside_pairs() {
            // back and inside; the face is live in full everywhere
            let full = density * (vol.pore_water_m3[surface as usize] + vol.pore_water_m3[inside as usize]);
            let cell = s.pore_c[surface as usize] + s.pore_c[inside as usize];
            if g.water_faces(surface as usize) > 0 {
                at_water += 1;
                assert!((cell - full).abs() <= 1e-14 * full);
            } else if cell > 0.0 {
                behind += 1;
                assert!((cell - 0.5 * full).abs() <= 1e-14 * full);
                let (x, y) = g.slot_xy(surface as usize);
                let beside_live = g.neighbours(x, y).into_iter().any(|(nx, ny)| {
                    g.slot(nx, ny).is_some_and(|n| g.kind(nx, ny) == CellKind::Rock && g.water_faces(n) > 0)
                });
                assert!(beside_live, "a half cell lies directly behind a cell at the water");
            }
        }
        assert!(at_water > 0 && behind > 0, "{at_water} at the water, {behind} behind");
    }

    #[test]
    fn dry_rock_when_the_densities_are_zero() {
        let cfg = crate::config::WorldConfig { length_cells: 75, depth_m: 0.3, seed: 11 };
        let g = crate::layout::generate_layout(&cfg);
        let mut p = Params::default_params();
        p.live_rock.c = [0.0; 8];
        p.live_rock.dead_c = 0.0;
        let vol = Volumes::new(&cfg, &g, &p, 1.0);
        let mut r = seed_registry(g.n_slots(), vol.pool_m3, &p);
        let mut pore = PoreFields::new(g.n_slots());
        place_live_rock(&mut r, &mut pore, &g, &vol, &p);
        assert!(r.strains.iter().all(|s| s.pore_c.iter().all(|c| *c == 0.0)));
        assert!(pore.f[Field::PomC as usize].iter().all(|c| *c == 0.0));
    }

    #[test]
    fn total_carbon_sums_pool_and_pores() {
        let p = Params::default_params();
        let mut r = seed_registry(4, 1.0, &p);
        r.strains[0].pore_c = vec![1.0, 2.0, 0.0, 0.5];
        assert!((r.strains[0].total_c() - (3.5 + 1.0e-6)).abs() < 1e-12);
    }

    /// A seed registry whose diatom strain (id 4) holds awkward amounts: thirds, tenths, a
    /// subnormal, zero, and hashed values over many orders of magnitude.
    fn awkward_registry() -> Registry {
        let p = Params::default_params();
        let mut r = seed_registry(600, 0.3, &p);
        let s = &mut r.strains[4];
        s.pool_c = 1.0 / 3.0;
        for (slot, c) in s.pore_c.iter_mut().enumerate() {
            let u = crate::rng::unit(crate::rng::hash64(9, slot as u64, 0, 0));
            *c = match slot % 6 {
                0 => 0.0,
                1 => 0.1 * slot as f64,
                2 => f64::from_bits(slot as u64), // subnormal
                _ => u * 10f64.powi(-((slot % 13) as i32)),
            };
        }
        s.active = vec![true, false, true];
        r
    }

    fn twin_nets() -> Vec<Net> {
        let mut levels = [0.3f32; N_OUT];
        levels[OUT_ATTACH] = 0.6;
        let mut other = Net::flat([0.5; N_OUT]);
        other.w1[2][4] = 0.75;
        vec![Net::flat(levels), other]
    }

    #[test]
    fn a_split_keeps_every_amount() {
        let mut r = awkward_registry();
        let before = r.strains[4].clone();
        let ids = r.split_strain(4, &twin_nets(), 1234).unwrap();
        let find = |id: u32| r.strains.iter().find(|s| s.id == id).unwrap();
        let (orig, a, b) = (find(4), find(ids[0]), find(ids[1]));
        let places = std::iter::once((before.pool_c, orig.pool_c, a.pool_c, b.pool_c))
            .chain((0..600).map(|slot| (before.pore_c[slot], orig.pore_c[slot], a.pore_c[slot], b.pore_c[slot])));
        for (was, o, x, y) in places {
            assert_eq!(o + x + y, was, "{o} + {x} + {y}");
            assert_eq!(x + y + o, was, "in any order");
            assert_eq!(x, y, "the twins get equal shares");
            let spacing = f64::from_bits(was.to_bits() + 1) - was;
            assert!(x >= 0.0 && o >= x && o - x <= 2.0 * spacing, "evenly divided: {was} into {o}, {x}");
        }
        assert!(a.pool_c > 0.0 && a.pore_c[1] > 0.0);
    }

    #[test]
    fn the_twins_carry_the_same_abilities_and_the_given_networks() {
        let mut r = awkward_registry();
        let before = r.strains[4].clone();
        let nets = twin_nets();
        let ids = r.split_strain(4, &nets, 1234).unwrap();
        assert_eq!(ids, vec![8, 9]);
        assert_eq!(r.next_id, 10);
        assert_eq!(r.strains.len(), 10);
        assert_eq!(r.strains[4].net, before.net, "the original keeps its network");
        assert_eq!(r.strains[4].id, 4);
        for (id, net) in ids.iter().zip(&nets) {
            let t = r.strains.iter().find(|s| s.id == *id).unwrap();
            assert_eq!(t.parent, Some(4));
            assert_eq!(t.born_step, 1234);
            assert_eq!(t.abilities, before.abilities);
            assert_eq!(t.pigment, before.pigment);
            assert_eq!(&t.net, net);
            assert_eq!(t.active, before.active);
            let record = r.ancestors.iter().find(|a| a.id == *id).expect("a lineage record");
            assert_eq!(
                *record,
                LineageRecord { id: *id, parent: Some(4), born_step: 1234, abilities: before.abilities }
            );
        }
    }

    #[test]
    fn a_split_past_the_limit_is_refused_and_changes_nothing() {
        let mut r = awkward_registry();
        let add_one = |r: &mut Registry| {
            let mut s = r.strains[0].clone();
            s.id = r.next_id;
            r.next_id += 1;
            r.strains.push(s);
        };
        while r.strains.len() < 198 {
            add_one(&mut r);
        }
        let mut fits = r.clone();
        assert_eq!(fits.split_strain(4, &twin_nets(), 5).unwrap().len(), 2);
        assert_eq!(fits.strains.len(), 200);
        add_one(&mut r);
        let before = r.clone();
        let err = r.split_strain(4, &twin_nets(), 5).unwrap_err();
        assert!(err.contains("201") && err.contains("200"), "{err}");
        assert_eq!(r, before);
    }

    #[test]
    fn splitting_an_unknown_strain_is_an_error() {
        let mut r = awkward_registry();
        let before = r.clone();
        let err = r.split_strain(99, &twin_nets(), 5).unwrap_err();
        assert!(err.contains("99"), "{err}");
        assert_eq!(r, before);
    }

    #[test]
    fn pigments_absorb_where_they_should() {
        let p = Params::default_params();
        assert_eq!(pigment_absorption(Pigment::None, &p), [0.0; N_BANDS]);
        for pig in [Pigment::Brown, Pigment::Red, Pigment::Green] {
            let a = pigment_absorption(pig, &p);
            let max = a.iter().cloned().fold(0.0f32, f32::max);
            assert!((max as f64 - p.light.pigment_peak).abs() < 1e-5, "{pig:?} peaks at {max}");
            assert!(a.iter().all(|v| *v >= 0.0));
        }
        let (brown, red, green) = (
            pigment_absorption(Pigment::Brown, &p),
            pigment_absorption(Pigment::Red, &p),
            pigment_absorption(Pigment::Green, &p),
        );
        // band 8 is 540..560 nm: red pigment absorbs there, green pigment lets it through
        assert!(red[8] > 2.0 * green[8]);
        // band 5 is 480..500 nm: brown pigment still absorbs strongly
        assert!(brown[5] > green[5]);
        // every pigment has the chlorophyll peak near 670 nm (band 14)
        assert!(brown[14] > brown[11] && red[14] > red[11]);
    }
}
