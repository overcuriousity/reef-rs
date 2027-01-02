//! The slugs' offspring until each is a slug of its own (design 2026-12-30-berghia-design.md, section 4):
//! egg spirals that stay where they were laid, and settled young, kept as groups at a place on the rock.
//! Between the two some drift as a cohort (`larvae`); the others hatch as young that crawl. How many live is no number of its own: it follows
//! from what eats them and what they find to eat.

use serde::{Deserialize, Serialize};

use crate::animal::berghia::{SlugState, coral_layer, shrink, speck_c};
use crate::animal::body::{AnimalOut, Intake, add_at, digest};
use crate::animal::crab_net::{self, Genome};
use crate::animal::species::{AnimalDef, BerghiaDef};
use crate::animal::sting_memory::MIDDLE_C;
use crate::animal::{Cohort, Forager, Layer3};
use crate::config::{FINE_M, Layer};
use crate::coral::body::COR_EVERY;
use crate::fields::{Field, N_FIELDS};
use crate::food::PARTICLES;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::rng::Rng;
use crate::world::{Cache, World};

const DAY_S: f64 = 86_400.0;
const SALT_SETTLE: u64 = 0xBE46_0010;
const SALT_HATCH: u64 = 0xBE46_0013;
const SALT_CRAWL: u64 = 0xBE46_0014;
const SALT_DIE: u64 = 0xBE46_0011;
const SALT_GENES: u64 = 0xBE46_0012;
/// Young of one mother at one place that settled within so long of each other are one group, s (author's
/// call; it keeps the number of groups small).
const ONE_GROUP_S: f64 = DAY_S;
/// What the young leave of an anemone that is less than this share of a torn piece is eaten too (author's call).
const CRUMB: f64 = 0.05;
/// In how many groups the crawling young of a spiral part (author's call; it keeps their number small).
const BUNCHES: u64 = 10;
/// The young's way is taken in pieces of so many body steps: five minutes, in which they get about as far as they smell.
const CRAWL_EVERY: u64 = 5;

/// A place on the rock: its layer, whether on the rock's face, its fine cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub layer: Layer3,
    pub on_face: bool,
    pub x: u16,
    pub y: u16,
}

impl Spot {
    /// How far it is from (x, y), fine cells.
    pub(crate) fn far(&self, x: f32, y: f32) -> f32 {
        (f32::from(self.x) + 0.5 - x).hypot(f32::from(self.y) + 0.5 - y)
    }
}

/// An egg spiral.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spiral {
    pub id: u64,
    pub species: u16,
    pub mother: u64,
    pub at: Spot,
    pub eggs: f64,
    /// Carbon of an egg, mol.
    pub c_each: f64,
    /// Time until it hatches at 25 degrees, s.
    pub left_s: f64,
    /// The networks of the slug that laid it and of its partner.
    pub parents: Box<(Genome, Genome)>,
}

/// Settled young of one mother at one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: u64,
    pub species: u16,
    pub mother: u64,
    pub at: Spot,
    /// How many, a whole number, and the carbon of one, mol.
    pub n: f64,
    pub c_each: f64,
    /// Time since they were laid, since they settled and since they last ate, s.
    pub age_s: f64,
    pub settled_s: f64,
    pub unfed_s: f64,
    /// The mean harm of the stings.
    pub harm: f64,
    pub parents: Box<(Genome, Genome)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Nursery {
    pub spirals: Vec<Spiral>,
    pub groups: Vec<Group>,
}

impl Nursery {
    /// The species and the carbon, mol, of each spiral and group.
    pub fn carbons(&self) -> impl Iterator<Item = (u16, f64)> + '_ {
        let spirals = self.spirals.iter().map(|s| (s.species, s.eggs * s.c_each));
        spirals.chain(self.groups.iter().map(|g| (g.species, g.n * g.c_each)))
    }

    /// Checks its numbers; names the first fault.
    pub fn check(&self, defs: &[AnimalDef]) -> Result<(), String> {
        let of = |id: u64, species: u16, numbers: &[f64], parents: &(Genome, Genome)| {
            let def = defs.get(species as usize).filter(|d| d.berghia.is_some()).ok_or(format!("young {id}: not of a slug species"))?;
            if numbers.iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err(format!("young {id}: a count, time, carbon or harm is no quantity"));
            }
            for g in [&parents.0, &parents.1] {
                crab_net::check_genome(g, def.diet.foods.len()).map_err(|e| format!("young {id}: {e}"))?;
            }
            Ok(())
        };
        for s in &self.spirals {
            of(s.id, s.species, &[s.eggs, s.c_each, s.left_s], &s.parents)?;
        }
        for g in &self.groups {
            of(g.id, g.species, &[g.n, g.c_each, g.age_s, g.settled_s, g.unfed_s, g.harm], &g.parents)?;
        }
        Ok(())
    }
}

/// What a young one burns in a day at `temp_c`, share of its carbon.
fn burns(def: &AnimalDef, bd: &BerghiaDef, temp_c: f64) -> f64 {
    def.body.resp_25 * bd.young_resp_mult * def.body.q10.powf((temp_c - 25.0) / 10.0)
}

/// Oxygen the groups ask for in `dt_s`, mol.
pub(crate) fn o2_asked(w: &World, dt_s: f64) -> f64 {
    let of = |g: &Group| {
        let def = w.animals.defs.get(g.species as usize)?;
        Some(g.n * g.c_each * burns(def, def.berghia.as_ref()?, w.temp_c) * dt_s / DAY_S)
    };
    w.animals.nursery.groups.iter().filter_map(of).sum()
}

/// `c` mol C of eggs or young become particles of the open water.
fn to_particles(w: &mut World, c: f64) {
    w.pool[Field::PomC as usize] += c;
    w.pool[Field::PomN as usize] += c * BIOMASS_N_PER_C;
    w.pool[Field::PomP as usize] += c * BIOMASS_P_PER_C;
}

/// One body step of `dt_s` of the nursery, after the open water's: spirals hatch, larvae settle, the young live. Returns
/// whether an anemone's shape changed.
pub(crate) fn nursery_turn(w: &mut World, cache: &Cache, o2_share: f64, dt_s: f64) -> bool {
    hatch(w, dt_s);
    settle(w, cache);
    if (w.step / COR_EVERY).is_multiple_of(CRAWL_EVERY) {
        crawl(w, cache, CRAWL_EVERY as f64 * dt_s);
    }
    live(w, o2_share, dt_s)
}

/// The crevices of the rock.
fn crevices(w: &World, cache: &Cache) -> Vec<Spot> {
    let rock = cache.pool_sites.iter().filter(|s| crate::animal::crab::is_rock(w, s.slot));
    rock.filter_map(|s| s.cells.first().map(|&(x, y)| Spot { layer: s.layer, on_face: s.face, x, y })).collect()
}

/// Spirals whose time is up hatch: some of their young have changed in the egg and crawl (`hatch_crawling`), the rest drift as larvae.
fn hatch(w: &mut World, dt_s: f64) {
    for mut s in std::mem::take(&mut w.animals.nursery.spirals) {
        let Some(def) = w.animals.defs.get(s.species as usize).cloned() else { continue };
        s.left_s -= dt_s * def.body.q10.powf((w.temp_c - 25.0) / 10.0);
        if s.left_s > 0.0 {
            w.animals.nursery.spirals.push(s);
            continue;
        }
        let Some(bd) = &def.berghia else { continue };
        let mut rng = Rng::new(w.cfg.seed ^ SALT_HATCH, w.step, s.id);
        // (the share differs much from spiral to spiral: any from none to twice the mean)
        let crawl = (s.eggs * (2.0 * bd.hatch_crawling * rng.unit()).min(1.0)).round();
        if crawl >= 1.0 {
            s.eggs -= crawl;
            let bunches = BUNCHES.min(crawl as u64);
            for k in 0..bunches {
                let n = (crawl * (k + 1) as f64 / bunches as f64).floor() - (crawl * k as f64 / bunches as f64).floor();
                let id = w.animals.next_id;
                w.animals.next_id += 1;
                let (age_s, parents) = (def.body.brood_days * DAY_S, s.parents.clone());
                w.animals.nursery.groups.push(Group { id, species: s.species, mother: s.mother, at: s.at, n, c_each: s.c_each, age_s, settled_s: 0.0, unfed_s: 0.0, harm: 0.0, parents });
            }
            w.animals.water.today.settled += crawl;
            w.animals.today.born += crawl as u64;
            let day = w.animals.species_today_mut(s.species);
            day.born += crawl as u64;
            day.settled += crawl;
        }
        if s.eggs < 1.0 {
            to_particles(w, s.eggs * s.c_each);
            continue;
        }
        let dials = crate::behaviour::starting_dials(&def.dials);
        w.animals.water.cohorts.push(Cohort {
            species: s.species,
            mother: s.mother,
            dials,
            signature: def.scent,
            eggs: 0.0,
            larvae: s.eggs,
            c_each: s.c_each,
            age_s: 0.0,
            settled: 0.0,
            parents: Some(s.parents),
        });
    }
}

/// The slugs' larvae that are ready settle in crevices of the rock (any: they are under a millimetre): most beside an anemone, drawn among those with a
/// crevice within `settle_near_fine`, the share `settle_alone` anywhere. One that finds no place drifts on.
fn settle(w: &mut World, cache: &Cache) {
    let ready = |c: &Cohort| c.settled >= 1.0 && w.animals.defs.get(c.species as usize).is_some_and(|d| d.berghia.is_some());
    if !w.animals.water.cohorts.iter().any(ready) {
        return;
    }
    let all = crevices(w, cache);
    for i in 0..w.animals.water.cohorts.len() {
        let c = &w.animals.water.cohorts[i];
        let Some(def) = w.animals.defs.get(c.species as usize).cloned() else { continue };
        let (Some(bd), Some(parents)) = (&def.berghia, c.parents.clone()) else { continue };
        let (species, mother, c_each, drifted_s, n) = (c.species, c.mother, c.c_each, c.age_s, c.settled.floor() as u64);
        if n == 0 {
            continue;
        }
        let near: Vec<Spot> = w
            .corals
            .colonies
            .iter()
            .filter(|k| k.alive && w.corals.is_anemone(k))
            .filter_map(|k| {
                let foot = k.cells.first()?;
                let far = |s: &Spot| s.far(f32::from(foot.x) + 0.5, f32::from(foot.y) + 0.5);
                let beside = all.iter().filter(|s| coral_layer(s.layer, s.on_face) == Some(k.layer) && far(s) <= bd.settle_near_fine);
                beside.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
            })
            .collect();
        let mut rng = Rng::new(w.cfg.seed ^ SALT_SETTLE, w.step, i as u64);
        let age_s = def.body.brood_days * DAY_S + drifted_s;
        let mut found = 0.0;
        for _ in 0..n {
            let places = if rng.unit() < bd.settle_alone { &all } else { &near };
            let Some(&at) = places.get((rng.unit() * places.len() as f64) as usize) else { continue };
            found += 1.0;
            let same = |g: &&mut Group| g.mother == mother && g.at == at && (g.age_s - age_s).abs() <= ONE_GROUP_S && g.settled_s <= ONE_GROUP_S;
            if let Some(g) = w.animals.nursery.groups.iter_mut().find(same) {
                let part = 1.0 / (g.n + 1.0);
                g.c_each += (c_each - g.c_each) * part;
                g.age_s += (age_s - g.age_s) * part;
                g.settled_s -= g.settled_s * part;
                g.unfed_s -= g.unfed_s * part;
                g.n += 1.0;
                continue;
            }
            let id = w.animals.next_id;
            w.animals.next_id += 1;
            let parents = parents.clone();
            w.animals.nursery.groups.push(Group { id, species, mother, at, n: 1.0, c_each, age_s, settled_s: 0.0, unfed_s: 0.0, harm: 0.0, parents });
        }
        let c = &mut w.animals.water.cohorts[i];
        c.settled -= n as f64;
        c.larvae += n as f64 - found;
        w.animals.water.today.settled += found;
        w.animals.today.born += found as u64;
        let day = w.animals.species_today_mut(species);
        day.born += found as u64;
        day.settled += found;
    }
    crate::animal::larvae::drop_empty(&mut w.animals.water);
}

/// `dt_s` of the young's way: a group that smells no anemone it can eat crawls on at random, from crevice to crevice; one
/// that does stays there. Turning every `young_turn_m`, they spread as far as the crevice drawn lies on average.
fn crawl(w: &mut World, cache: &Cache, dt_s: f64) {
    if w.animals.nursery.groups.is_empty() {
        return;
    }
    let all = crevices(w, cache);
    for i in 0..w.animals.nursery.groups.len() {
        let g = &w.animals.nursery.groups[i];
        let Some(bd) = w.animals.defs.get(g.species as usize).and_then(|d| d.berghia.as_ref()) else { continue };
        if food_of(w, bd, &g.at).is_some() {
            continue;
        }
        let reach = (2.0 * (bd.young_turn_m * bd.young_speed * dt_s).sqrt() / FINE_M) as f32;
        let (x, y) = (f32::from(g.at.x) + 0.5, f32::from(g.at.y) + 0.5);
        let near: Vec<&Spot> = all.iter().filter(|s| s.far(x, y) <= reach).collect();
        let mut rng = Rng::new(w.cfg.seed ^ SALT_CRAWL, w.step, g.id);
        if let Some(&&at) = near.get((rng.unit() * near.len() as f64) as usize) {
            w.animals.nursery.groups[i].at = at;
        }
    }
}

/// The smallest anemone a group finds, its index in `Corals::colonies`: a small one within `settle_near_fine`.
fn food_of(w: &World, bd: &BerghiaDef, at: &Spot) -> Option<usize> {
    let layer = coral_layer(at.layer, at.on_face)?;
    let small = |k: &crate::coral::Colony| {
        let foot = k.cells.first()?;
        let near = k.layer == layer && at.far(f32::from(foot.x) + 0.5, f32::from(foot.y) + 0.5) <= bd.settle_near_fine;
        let tissue = k.tissue_c();
        (near && tissue > 0.0 && tissue < MIDDLE_C).then_some(tissue)
    };
    let all = w.corals.colonies.iter().enumerate().filter(|(_, k)| k.alive && w.corals.is_anemone(k));
    all.filter_map(|(i, k)| Some((i, small(k)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// The groups burn, eat, are stung, die and, grown to `own_c`, become slugs.
fn live(w: &mut World, o2_share: f64, dt_s: f64) -> bool {
    let dt_d = dt_s / DAY_S;
    let mut changed = false;
    for mut g in std::mem::take(&mut w.animals.nursery.groups) {
        let Some(def) = w.animals.defs.get(g.species as usize).cloned() else { continue };
        let Some(bd) = &def.berghia else { continue };
        g.age_s += dt_s;
        g.settled_s += dt_s;
        g.unfed_s += dt_s;
        let burnt = g.n * g.c_each * (1.0 - (-burns(&def, bd, w.temp_c) * dt_d * o2_share).exp());
        g.c_each -= burnt / g.n;
        w.pool[Field::O2 as usize] -= burnt;
        w.pool[Field::Dic as usize] += burnt;
        w.pool[Field::Tan as usize] += burnt * BIOMASS_N_PER_C;
        w.pool[Field::Po4 as usize] += burnt * BIOMASS_P_PER_C;
        w.ledger.water_o += burnt;
        w.animals.species_today_mut(g.species).burnt_c += burnt;
        let eats = g.settled_s >= bd.first_meal_days * DAY_S;
        if let Some(i) = food_of(w, bd, &g.at).filter(|_| eats) {
            changed |= eat(w, &def, bd, &mut g, i, dt_d);
        }
        g.harm *= (-def.body.heal_per_day * dt_d).exp();
        // (they starve from their first missed meal on)
        let starve = if eats && g.unfed_s > dt_s { 1.0 / bd.young_starve_days } else { 0.0 };
        let hazard = g.harm + starve + (1.0 - o2_share.clamp(0.0, 1.0)) * 24.0 / def.body.anoxia_hours;
        let u = Rng::new(w.cfg.seed ^ SALT_DIE, w.step, g.id).unit();
        let mut dead = (g.n * (1.0 - (-hazard * dt_d).exp()) + u).floor().min(g.n);
        if g.c_each < 0.25 * def.body.c_egg {
            dead = g.n; // the yolk is used up
        }
        g.n -= dead;
        to_particles(w, dead * g.c_each);
        w.animals.today.died += dead as u64;
        w.animals.species_today_mut(g.species).died += dead as u64;
        while g.n >= 1.0 && g.c_each >= bd.own_c && w.animals.foragers.len() < w.params.animal.max_foragers {
            g.n -= 1.0;
            grown(w, &def, &g);
        }
        if g.n >= 1.0 {
            w.animals.nursery.groups.push(g);
        }
    }
    if changed {
        w.shape_changed(Layer::Rock, &[]);
    }
    changed
}

/// The group `g` eats of the anemone `i` for `dt_d` days and is stung by the grown slug's rule. Whether its shape changed.
fn eat(w: &mut World, def: &AnimalDef, bd: &BerghiaDef, g: &mut Group, i: usize, dt_d: f64) -> bool {
    let colony = &w.corals.colonies[i];
    let (tissue, reserve) = (colony.tissue_c(), colony.reserve_c);
    // as much of its body a day as a grown slug's gut lets through
    let per_day = bd.gut_share * 24.0 / bd.gut_hours;
    // (as the grown slug, it cannot hold more than a full reserve: a group that waits for room in the tank stops)
    let want = if g.c_each < 1.1 * bd.own_c { per_day * dt_d * g.n * g.c_each } else { 0.0 };
    g.unfed_s = 0.0;
    if want <= 0.0 {
        return false;
    }
    let mut share = (want / (tissue + reserve)).min(1.0);
    let whole = tissue * (1.0 - share) < CRUMB * speck_c(w, colony);
    if whole {
        share = 1.0;
    }
    let taken = [share * (tissue + reserve), share * tissue * BIOMASS_N_PER_C, share * tissue * BIOMASS_P_PER_C];
    for (field, v) in PARTICLES.into_iter().zip(taken) {
        w.pool[field as usize] += v;
    }
    let fits = (want / taken[0]).min(1.0);
    let ate = Intake { particles: vec![(None, taken.map(|v| v * fits))], ..Intake::default() };
    let (mut out, mut here) = (AnimalOut::default(), [0.0; N_FIELDS]);
    let built = digest(&ate, def.body.assim, &mut out, &mut here);
    add_at(&mut out, None, &here);
    w.book_animal_out(&out);
    w.animals.today.ate(g.species, out.ate_c);
    w.animals.species_today_mut(g.species).eaten_c += out.ate_c;
    let hours = fits * taken[0] / (bd.bite_per_h * g.n * g.c_each);
    let sting = bd.sting_injury * (bd.sting_pain * (tissue / g.c_each).powf(2.0 / 3.0)).min(1.0);
    g.harm = (g.harm + bd.stings_per_h * bd.sting_closed * hours * sting).min(1.0);
    g.c_each += built / g.n;
    shrink(w, i, share, whole)
}

/// One of the group `g` becomes a slug of its own, its network a mix of both parents'.
fn grown(w: &mut World, def: &AnimalDef, g: &Group) {
    let id = w.animals.next_id;
    w.animals.next_id += 1;
    let mut f = Forager::of(def, g.species, id);
    let half_full = 0.5 * def.body.reserve_max;
    f.a.c = g.c_each / (1.0 + half_full);
    f.a.reserve = g.c_each - f.a.c;
    (f.a.age_s, f.a.since_meal_s, f.a.harm) = (g.age_s, g.unfed_s, g.harm as f32);
    (f.a.layer, f.a.on_face, f.a.x, f.a.y) = (g.at.layer, g.at.on_face, f32::from(g.at.x) + 0.5, f32::from(g.at.y) + 0.5);
    let mut rng = Rng::new(w.cfg.seed ^ SALT_GENES, w.step, id);
    f.a.heading = (rng.unit() * std::f64::consts::TAU) as f32;
    let genome = crab_net::crossover(&g.parents.0, &g.parents.1, &mut rng, w.params.animal.mutation_sigma as f32);
    f.slug = Some(Box::new(SlugState::new(genome)));
    w.animals.foragers.push(f);
}

/// What the claws of a crab at (x, y) of a coral layer, `reach` fine cells long, take in a step, mol C: of the nearest spiral
/// with the chance `strikes` as many eggs as it has `room` for, and of every group at most `per_day` heads a day.
pub(crate) fn clawed(w: &mut World, prey: &[String], layer: Option<Layer>, at: (f32, f32), reach: f32, room: f64, strikes: f64, per_day: f64, rng: &mut Rng) -> f64 {
    if w.animals.nursery == Nursery::default() {
        return 0.0;
    }
    let defs = &w.animals.defs;
    let near = |s: &Spot, species: u16| {
        let d = s.far(at.0, at.1);
        let eaten = coral_layer(s.layer, s.on_face) == layer && d <= reach && prey.contains(&defs[species as usize].name);
        eaten.then_some(d)
    };
    let nursery = &mut w.animals.nursery;
    let mut took: Vec<(u16, f64, f64)> = Vec::new();
    let spirals = nursery.spirals.iter().enumerate().filter_map(|(i, s)| Some((near(&s.at, s.species)?, i)));
    if let Some((_, i)) = spirals.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|_| rng.unit() < strikes) {
        let s = &mut nursery.spirals[i];
        let n = (room / s.c_each).floor().clamp(0.0, s.eggs);
        s.eggs -= n;
        // (eggs are not counted among the animals caught)
        took.push((s.species, 0.0, n * s.c_each));
    }
    for g in &mut nursery.groups {
        if near(&g.at, g.species).is_some() {
            let n = (per_day * g.n / (g.n + 1.0) * crate::config::DT_S / DAY_S + rng.unit()).floor().min(g.n);
            g.n -= n;
            took.push((g.species, n, n * g.c_each));
        }
    }
    nursery.spirals.retain(|s| s.eggs >= 1.0);
    nursery.groups.retain(|g| g.n >= 1.0);
    for &(species, n, c) in &took {
        w.animals.species_today_mut(species).crab_took(n as u64, c);
    }
    took.iter().map(|t| t.2).sum()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::berghia::starting_genome;
    use crate::animal::berghia_fit::{feet, lay_out};
    use crate::grid::CellKind;

    const MINUTE: f64 = 60.0;

    fn def_of(w: &World) -> (u16, AnimalDef) {
        let i = w.animals.defs.iter().position(|d| d.berghia.is_some()).unwrap();
        (i as u16, w.animals.defs[i].clone())
    }

    fn parents(def: &AnimalDef) -> Box<(Genome, Genome)> {
        let g = starting_genome(def, def.berghia.as_ref().unwrap().seed);
        Box::new((g.clone(), g))
    }

    /// The small world without foragers, with one small anemone, and a crevice beside it.
    fn with_anemone() -> (World, Cache, Spot) {
        let mut w = crate::testutil::small_world(3);
        w.step();
        w.animals.foragers.clear();
        for foot in feet(&w, 9) {
            assert_eq!(lay_out(&mut w, &[foot]), 1);
            let cache = w.build_cache();
            let rock = cache.pool_sites.iter().filter(|s| crate::animal::crab::is_rock(&w, s.slot) && coral_layer(s.layer, s.face) == Some(Layer::Rock));
            let spot = |s: &crate::world::PoolSite| s.cells.first().map(|&(x, y)| Spot { layer: s.layer, on_face: s.face, x, y });
            let near = rock.filter_map(spot).find(|s| s.far(foot.0.0 as f32, foot.0.1 as f32) < 6.0);
            if let Some(at) = near {
                return (w, cache, at);
            }
        }
        panic!("no anemone beside a crevice");
    }

    /// Books what a test put in or took out by hand.
    fn start(w: &World) -> crate::inventory::Elements {
        w.inventory()
    }

    pub(crate) fn group(w: &mut World, at: Spot, n: f64, c_each: f64) {
        let (species, def) = def_of(w);
        let bd = def.berghia.as_ref().unwrap();
        let settled_s = bd.first_meal_days * DAY_S;
        let parents = parents(&def);
        w.animals.nursery.groups.push(Group { id: 900, species, mother: 1, at, n, c_each, age_s: 20.0 * DAY_S, settled_s, unfed_s: 0.0, harm: 0.0, parents });
    }

    pub(crate) fn spiral(w: &mut World, at: Spot, eggs: f64, left_s: f64) {
        let (species, def) = def_of(w);
        let parents = parents(&def);
        w.animals.nursery.spirals.push(Spiral { id: 901, species, mother: 1, at, eggs, c_each: def.body.c_egg, left_s, parents });
    }

    #[test]
    fn a_spiral_hatches_when_its_time_is_up() {
        let (mut w, _, at) = with_anemone();
        let (species, _) = def_of(&w);
        w.animals.defs[species as usize].berghia.as_mut().unwrap().hatch_crawling = 0.0;
        spiral(&mut w, at, 300.0, 1e6);
        let before = start(&w);
        hatch(&mut w, MINUTE);
        assert_eq!((w.animals.nursery.spirals.len(), w.animals.water.cohorts.len()), (1, 0));
        w.animals.nursery.spirals[0].left_s = 1.0;
        hatch(&mut w, MINUTE);
        assert_eq!((w.animals.nursery.spirals.len(), w.animals.water.cohorts[0].larvae), (0, 300.0));
        assert!(w.drift_since(before) < 1e-15);
        w.animals.check().unwrap();
    }

    #[test]
    fn some_of_a_spiral_hatch_as_crawling_young() {
        let (w, _, at) = with_anemone();
        let mut shares = Vec::new();
        for id in 0..40 {
            let mut w = w.clone();
            spiral(&mut w, at, 300.0, 1.0);
            w.animals.nursery.spirals[0].id = id;
            let before = start(&w);
            hatch(&mut w, MINUTE);
            let groups = &w.animals.nursery.groups;
            let crawl: f64 = groups.iter().map(|g| g.n).sum();
            let drift: f64 = w.animals.water.cohorts.iter().map(|c| c.larvae).sum();
            assert_eq!(crawl + drift, 300.0);
            assert!(groups.len() <= 10 && groups.iter().all(|g| g.n >= 1.0 && g.at == at));
            assert!(w.drift_since(before) < 1e-15);
            w.animals.check().unwrap();
            shares.push(crawl / 300.0);
        }
        let mean = shares.iter().sum::<f64>() / 40.0;
        assert!((mean - 0.5).abs() < 0.15, "{mean}");
        assert!(shares.iter().any(|s| *s < 0.25) && shares.iter().any(|s| *s > 0.75), "it differs from spiral to spiral");
    }

    #[test]
    fn young_crawl_until_they_smell_an_anemone_they_can_eat() {
        let (mut w, cache, at) = with_anemone();
        group(&mut w, at, 20.0, 1.0e-6);
        crawl(&mut w, &cache, 300.0);
        assert_eq!(w.animals.nursery.groups[0].at, at, "beside one it stays");
        // from elsewhere, out of its smell, some find it
        let bd = def_of(&w).1.berghia.unwrap();
        let places = crevices(&w, &cache);
        let start = *places.iter().find(|s| food_of(&w, &bd, s).is_none()).expect("a crevice without food");
        let found = (0..20)
            .filter(|&k| {
                let mut w = w.clone();
                w.cfg.seed = k;
                w.animals.nursery.groups[0].at = start;
                for _ in 0..288 {
                    w.step += CRAWL_EVERY * COR_EVERY;
                    let before = w.animals.nursery.groups[0].at;
                    crawl(&mut w, &cache, 300.0);
                    let now = w.animals.nursery.groups[0].at;
                    assert!(now.far(f32::from(before.x) + 0.5, f32::from(before.y) + 0.5) <= 17.0, "five minutes take it 5 cm at most");
                }
                food_of(&w, &bd, &w.animals.nursery.groups[0].at).is_some()
            })
            .count();
        assert!(found >= 5, "{found} of 20 in a day");
        // with none it crawls on
        lay_out(&mut w, &[]);
        let moved = (0..10).filter(|_| {
            w.step += CRAWL_EVERY * COR_EVERY;
            let before = w.animals.nursery.groups[0].at;
            crawl(&mut w, &cache, 300.0);
            w.animals.nursery.groups[0].at != before
        });
        assert!(moved.count() >= 5);
    }

    #[test]
    fn larvae_settle_by_anemones_and_most_drift_on_without() {
        let (mut w, cache, _) = with_anemone();
        let (species, _) = def_of(&w);
        w.animals.defs[species as usize].berghia.as_mut().unwrap().hatch_crawling = 0.0;
        spiral(&mut w, Spot { layer: Layer3::Rock, on_face: false, x: 0, y: 0 }, 400.0, 1.0);
        hatch(&mut w, MINUTE);
        let c = &mut w.animals.water.cohorts[0];
        (c.settled, c.larvae) = (200.0, 200.0);
        let mut bare = w.clone();
        let before = start(&w);
        settle(&mut w, &cache);
        assert!(w.animals.water.cohorts[0].settled == 0.0 && w.animals.water.cohorts[0].larvae == 200.0);
        let groups = &w.animals.nursery.groups;
        assert_eq!(groups.iter().map(|g| g.n).sum::<f64>(), 200.0);
        let largest = groups.iter().map(|g| g.n).fold(0.0, f64::max);
        assert!((120.0..=180.0).contains(&largest), "three quarters as one group at the anemone: {largest}");
        assert!(w.drift_since(before) < 1e-15);
        w.animals.check().unwrap();
        // no anemone: a quarter settles
        lay_out(&mut bare, &[]);
        settle(&mut bare, &cache);
        let n: f64 = bare.animals.nursery.groups.iter().map(|g| g.n).sum();
        assert!((30.0..=75.0).contains(&n) && bare.animals.water.cohorts[0].larvae == 400.0 - n, "{n}");
    }

    #[test]
    fn a_group_eats_grows_and_the_books_close() {
        let (mut w, _, at) = with_anemone();
        group(&mut w, at, 20.0, 1.0e-6);
        let (before, tissue) = (start(&w), w.corals.colonies.iter().map(|c| c.tissue_c()).sum::<f64>());
        for _ in 0..60 {
            live(&mut w, 1.0, MINUTE);
        }
        let g = &w.animals.nursery.groups[0];
        assert!(g.c_each > 1.005e-6 && g.harm > 0.0 && g.unfed_s == 0.0 && g.n == 20.0, "{g:?}");
        assert!(w.corals.colonies.iter().map(|c| c.tissue_c()).sum::<f64>() < tissue);
        assert!(w.drift_since(before) < 1e-12, "{}", w.drift_since(before));
        // an hour's stings of a closed anemone, as long as they eat (a tenth of their
        // body an hour, 0.6 a day), a little healed
        let want = 4.0 * 0.5 * (0.6 / 24.0 / 0.1) * 0.02 * 0.002 * (tissue / 1.0e-6).powf(2.0 / 3.0);
        assert!((g.harm / want - 0.96).abs() < 0.02, "{} {want}", g.harm);
    }

    #[test]
    fn a_group_eats_an_anemone_up() {
        let (mut w, _, at) = with_anemone();
        group(&mut w, at, 100.0, 1.9e-6);
        let before = start(&w);
        let gone = (0..60).any(|_| {
            live(&mut w, 1.0, 10.0 * MINUTE);
            w.animals.polyps.is_empty()
        });
        assert!(gone && !w.corals.colonies.iter().any(|c| w.corals.is_anemone(c)));
        assert!(w.drift_since(before) < 1e-12, "{}", w.drift_since(before));
        w.check_shape().unwrap();
    }

    #[test]
    fn a_group_without_food_starves_within_days() {
        let (mut w, _, at) = with_anemone();
        lay_out(&mut w, &[]);
        group(&mut w, at, 200.0, 1.0e-7);
        // not yet hungry
        w.animals.nursery.groups[0].settled_s = 0.0;
        let before = start(&w);
        live(&mut w, 1.0, DAY_S);
        assert_eq!(w.animals.nursery.groups[0].n, 200.0);
        w.animals.nursery.groups[0].settled_s = 4.0 * DAY_S;
        for _ in 0..3 {
            live(&mut w, 1.0, DAY_S);
        }
        let left = w.animals.nursery.groups[0].n;
        assert!((50.0..=100.0).contains(&left), "{left}");
        for _ in 0..30 {
            live(&mut w, 1.0, DAY_S);
        }
        assert!(w.animals.nursery.groups.is_empty());
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn at_three_millimetres_each_is_a_slug_as_far_as_the_tank_has_room() {
        let (mut w, _, at) = with_anemone();
        group(&mut w, at, 5.0, 2.11e-6);
        w.params.animal.max_foragers = 3;
        let before = start(&w);
        live(&mut w, 1.0, MINUTE);
        assert_eq!((w.animals.foragers.len(), w.animals.nursery.groups[0].n), (3, 2.0));
        assert!(w.drift_since(before) < 1e-12);
        w.animals.check().unwrap();
        let f = &w.animals.foragers[0];
        assert!(f.a.reserve > 0.0 && (f.a.carbon() - 2.11e-6).abs() < 1e-8 && f.a.age_s > 20.0 * DAY_S);
        let genes = |k: usize| w.animals.foragers[k].slug.as_ref().unwrap().genome.clone();
        assert_ne!(genes(0), genes(1), "each its own mix");
        // they live on as slugs
        (0..13).for_each(|_| w.step());
        assert_eq!(w.animals.foragers.len(), 3);
        assert!(w.grid.kind(usize::from(at.x) / 2, usize::from(at.y) / 2) == CellKind::Water);
    }

    #[test]
    fn claws_take_eggs_and_young_in_reach_only() {
        let (mut w, _, at) = with_anemone();
        spiral(&mut w, at, 300.0, 1e6);
        group(&mut w, at, 40.0, 1.0e-6);
        let (species, _) = def_of(&w);
        let prey = vec!["berghia".to_string()];
        let mut rng = Rng::new(1, 2, 3);
        let layer = coral_layer(at.layer, at.on_face);
        let (x, y) = (f32::from(at.x) + 1.0, f32::from(at.y));
        let mut take = |w: &mut World, prey: &[String], x: f32, room: f64| clawed(w, prey, layer, (x, y), 4.0, room, 1.0, 8640.0, &mut rng);
        assert_eq!(take(&mut w, &prey, x + 20.0, 1.0), 0.0);
        assert_eq!(take(&mut w, &[], x, 1.0), 0.0);
        let took = take(&mut w, &prey, x, 100.5 * 2.7e-8);
        assert_eq!(w.animals.nursery.spirals[0].eggs, 200.0);
        let gone = 40.0 - w.animals.nursery.groups[0].n;
        assert!((took - 100.0 * 2.7e-8 - gone * 1.0e-6).abs() < 1e-15);
        assert_eq!(w.animals.species_today_mut(species).by_crabs, gone as u64);
        take(&mut w, &prey, x, 1.0);
        assert!(w.animals.nursery.spirals.is_empty());
    }
}
