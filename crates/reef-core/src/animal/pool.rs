//! Copepods hidden in the rock and sand as numbers (design
//! `2026-12-10-copepod-pools-design.md`). Each surface slot of rock or sand that a swarm
//! species can stand beside may hold a pool: its hidden animals counted by life stage, their
//! carbon, reserve and harm together, and the carbon-weighted mean of their dials. A pool eats,
//! breathes, grows, broods and dies by the same body as a single animal (`body_step_with` with
//! the body of its heads); it releases single animals and takes in those that hide; hidden
//! animals crawl between neighbouring pools.

use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::animal::body::body_step;
use crate::animal::body::{AnimalEnv, Intake, add_at, body_step_with};
#[cfg(test)]
use crate::animal::rule::DIAL_BREED_RESERVE;
use crate::animal::rule::Dials;
use crate::animal::species::AnimalDef;
use crate::animal::{Animal, Layer3, SCENT_LEN};
use crate::fields::{Field, N_FIELDS};
use crate::inventory::{BIOMASS_N_PER_C as RN, BIOMASS_P_PER_C as RP};
use crate::rng::Rng;

const DAY_S: f64 = 86_400.0;
/// A pool with fewer heads than this in all is dropped (author's call, 2026-12-10).
pub const EMPTY_HEADS: f64 = 1e-6;

/// The hidden animals of one life stage in a pool: heads (real animals, a number that need not
/// be whole), their structural and reserve carbon together, mol C, and their mean harm.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Heads {
    pub n: f64,
    pub c: f64,
    pub reserve: f64,
    pub harm: f32,
}

impl Heads {
    /// Carbon of the stage, structure and reserve, mol C.
    pub fn carbon(&self) -> f64 {
        self.c + self.reserve
    }

    /// Takes the share `q` of the stage out and returns it (harm as it is).
    fn take(&mut self, q: f64) -> Heads {
        let out = Heads { n: self.n * q, c: self.c * q, reserve: self.reserve * q, harm: self.harm };
        self.n -= out.n;
        self.c -= out.c;
        self.reserve -= out.reserve;
        out
    }

    /// Adds `h`; harm becomes the mean by heads.
    fn add(&mut self, h: &Heads) {
        let n = self.n + h.n;
        if n > 0.0 {
            self.harm = ((self.harm as f64 * self.n + h.harm as f64 * h.n) / n) as f32;
        }
        self.n = n;
        self.c += h.c;
        self.reserve += h.reserve;
    }
}

/// The hidden animals of one species in one surface slot (a world slot index).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pool {
    pub species: u16,
    pub slot: u32,
    pub young: Heads,
    pub adult: Heads,
    /// The carbon-weighted mean of the hidden animals' dials.
    pub dials: Dials,
    /// Heads due to come out not yet released. The tank's step rounds each step's due heads to
    /// a whole number by chance (`World::pools_turn`), so it is 0 after every step; kept in the
    /// saved form for a later rule that carries a remainder.
    pub waiting: f64,
}

/// What one pool's coral step changed, mol (fields and strains as `AnimalOut`), with the heads
/// that died and were born.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoolOut {
    pub d_pool: [f64; N_FIELDS],
    pub d_pore: Vec<(usize, [f64; N_FIELDS])>,
    pub d_strains: Vec<(usize, Option<usize>, f64)>,
    pub d_h2o: f64,
    pub o2_asked: f64,
    pub ate_c: f64,
    pub died: f64,
    pub born: f64,
}

impl Pool {
    /// An empty pool of `species` in `slot` with `dials`.
    pub fn new(species: u16, slot: u32, dials: Dials) -> Pool {
        Pool { species, slot, young: Heads::default(), adult: Heads::default(), dials, waiting: 0.0 }
    }

    /// Hidden heads of both stages.
    pub fn heads(&self) -> f64 {
        self.young.n + self.adult.n
    }

    /// Carbon of both stages, mol C.
    pub fn carbon(&self) -> f64 {
        self.young.carbon() + self.adult.carbon()
    }

    fn stage_mut(&mut self, stage: usize) -> &mut Heads {
        if stage == 0 { &mut self.young } else { &mut self.adult }
    }
}

/// The share of a step of `dt_s` that a rate of `per_s` turns over: 1 − exp(−per_s × dt_s).
fn share(per_s: f64, dt_s: f64) -> f64 {
    1.0 - (-per_s * dt_s).exp()
}

/// One coral step of a pool's body. Its young, then its adults, are each stepped as one body of
/// their heads (`body_step_with`, `AnimalBody::scaled`) on what each stage ate (`ate`, young
/// first), with no death drawn: the share `chance` of their heads dies instead, adults also of
/// old age at 1 / their stage's days, the dead as particles where the pool gives off. Then the
/// share 1 − exp(−dt / young days) of the young become adults, and adults whose reserve is at
/// least the pool's `breed_reserve` dial of their carbon give `brood_size` / `brood_days` young
/// per head per day, paid at `c_egg` each from the reserve above that.
pub fn pool_body(def: &AnimalDef, p: &mut Pool, ate: [&Intake; 2], env: &AnimalEnv, o2_share: f64, dt_s: f64) -> PoolOut {
    let mut out = PoolOut::default();
    let last = def.stages.len().saturating_sub(1);
    let mut dead = [0.0; N_FIELDS];
    for stage in [0usize, last] {
        let h = p.stage_mut(stage).clone();
        if h.n <= 0.0 {
            continue;
        }
        let body = def.body.scaled(h.n);
        let g = Animal {
            id: 0,
            species: p.species,
            stage: stage as u8,
            layer: Layer3::Rock,
            x: 0.0,
            y: 0.0,
            heading: 0.0,
            c: h.c,
            reserve: h.reserve,
            age_s: 0.0,
            since_meal_s: 0.0,
            brood_s: 0.0,
            harm: h.harm,
            signature: [0.0; SCENT_LEN],
            dials: p.dials,
            on_surface: true,
            on_face: false,
            female: true,
            mated_broods: 0,
        };
        let r = body_step_with(def, &body, &g, ate[if stage == 0 { 0 } else { 1 }], env, o2_share, f64::INFINITY, dt_s);
        for f in 0..N_FIELDS {
            out.d_pool[f] += r.d_pool[f];
        }
        for (slot, d) in r.d_pore {
            match out.d_pore.iter().position(|(s, _)| *s == slot) {
                Some(i) => (0..N_FIELDS).for_each(|f| out.d_pore[i].1[f] += d[f]),
                None => out.d_pore.push((slot, d)),
            }
        }
        out.d_strains.extend(r.d_strains);
        out.d_h2o += r.d_h2o;
        out.o2_asked += r.o2_asked;
        out.ate_c += r.ate_c;
        let s = p.stage_mut(stage);
        if r.died {
            // burnt below half an egg a head: all of them died, already given off as particles
            out.died += s.n;
            *s = Heads::default();
            continue;
        }
        s.c += r.d_c;
        s.reserve = (s.reserve + r.d_reserve).max(0.0);
        s.harm = (s.harm + r.d_harm).clamp(0.0, 1.0);
        let old = if stage == last && last > 0 { share(1.0 / (def.stages[last].days * DAY_S), dt_s) } else { 0.0 };
        let q = 1.0 - (1.0 - r.chance) * (1.0 - old);
        if q > 0.0 {
            let gone = s.take(q);
            out.died += gone.n;
            let c = gone.carbon();
            dead[Field::PomC as usize] += c;
            dead[Field::PomN as usize] += c * RN;
            dead[Field::PomP as usize] += c * RP;
        }
    }
    // the dead are given off where the living give off
    let mut tmp = crate::animal::body::AnimalOut { d_pool: out.d_pool, d_pore: out.d_pore, ..Default::default() };
    add_at(&mut tmp, env.slot, &dead);
    (out.d_pool, out.d_pore) = (tmp.d_pool, tmp.d_pore);

    if last > 0 {
        let q = share(1.0 / (def.stages[0].days * DAY_S), dt_s);
        let grown = p.young.take(q);
        p.adult.add(&grown);
        let b = &def.body;
        let breed_res = def.dial_value(&p.dials, "breed_reserve", b.brood_reserve as f32) as f64;
        let threshold = breed_res * p.adult.c;
        if p.adult.n > 0.0 && p.adult.reserve > threshold && b.c_egg > 0.0 {
            let mate_factor = p.adult.n / (p.adult.n + 1.0);
            let want = p.adult.n * b.female_share * mate_factor * b.brood_size / b.brood_days * dt_s / DAY_S;
            let born = want.min((p.adult.reserve - threshold) / b.c_egg).max(0.0);
            p.adult.reserve -= born * b.c_egg;
            p.young.add(&Heads { n: born, c: born * b.c_egg, reserve: 0.0, harm: 0.0 });
            out.born += born;
        }
    }
    out
}

/// Adds animal `a` (of the pool's species) to the pool: its carbon, reserve and harm to its
/// stage, its dials to the pool's carbon-weighted mean.
pub fn hide(p: &mut Pool, a: &Animal, def: &AnimalDef) {
    hide_heads(p, a, 1.0, def);
}

/// `hide` for an animal standing for `n` real animals (a representative of an older format).
pub fn hide_heads(p: &mut Pool, a: &Animal, n: f64, def: &AnimalDef) {
    let (pc, ac) = (p.carbon(), a.carbon());
    if pc + ac > 0.0 {
        for (d, v) in p.dials.0.iter_mut().zip(a.dials.0) {
            *d = ((*d as f64 * pc + v as f64 * ac) / (pc + ac)) as f32;
        }
    }
    let last = def.stages.len().saturating_sub(1);
    let stage = if (a.stage as usize) < last { 0 } else { last };
    p.stage_mut(stage).add(&Heads { n, c: a.c, reserve: a.reserve, harm: a.harm });
}

/// The animals of `list` whose species hides in pools (`AnimalDef::pool`), each standing for
/// `factor` real animals, put into the pool of the slot `find` names for it: its heads, carbon,
/// reserve, harm and dials (`hide_heads`). One for which `find` names none stays as `factor`
/// single animals at its place, each a `factor`th of its carbon and reserve, the first keeping
/// its id, the others numbered from `next_id`. Returns the animals left outside, in list order,
/// and the pools in slot order.
pub fn merge_into_pools(
    list: Vec<Animal>,
    defs: &[AnimalDef],
    factor: u32,
    next_id: &mut u64,
    find: impl Fn(&Animal) -> Option<u32>,
) -> (Vec<Animal>, Vec<Pool>) {
    let mut singles = Vec::new();
    let mut pools: std::collections::BTreeMap<(u32, u16), Pool> = Default::default();
    for a in list {
        let Some(def) = defs.get(a.species as usize).filter(|d| d.pool.is_some()) else {
            singles.push(a);
            continue;
        };
        match find(&a) {
            Some(slot) => {
                let p = pools.entry((slot, a.species)).or_insert_with(|| Pool::new(a.species, slot, a.dials));
                hide_heads(p, &a, f64::from(factor), def);
            }
            None => {
                let k = f64::from(factor.max(1));
                for i in 0..factor.max(1) {
                    let mut one = Animal { c: a.c / k, reserve: a.reserve / k, ..a.clone() };
                    if i > 0 {
                        one.id = *next_id;
                        *next_id += 1;
                    }
                    singles.push(one);
                }
            }
        }
    }
    (singles, pools.into_values().collect())
}

/// The fine cells of `layer` where an animal stands on rock or sand (`where_is`), with the
/// world slot of that surface: `(fx, fy, slot)`, row by row. The back layer has none.
pub(crate) fn surface_cells(w: &crate::world::World, layer: Layer3) -> Vec<(u16, u16, u32)> {
    use crate::animal::senses::{Spot, where_is};
    let (fw, fh) = (w.grid.w * crate::config::FINE, w.grid.h * crate::config::FINE);
    let mut out = Vec::new();
    if layer == Layer3::Back {
        return out;
    }
    for fy in 0..fh {
        for fx in 0..fw {
            if let Spot::Surface { slot } = where_is(w, layer, fx, fy)
                && slot != usize::MAX
            {
                out.push((fx as u16, fy as u16, slot as u32));
            }
        }
    }
    out
}

/// The fine cells where an animal stands on the rock's face (`face_spot`), with the face slot.
pub(crate) fn face_cells(w: &crate::world::World) -> Vec<(u16, u16, u32)> {
    use crate::animal::senses::{Spot, face_spot};
    let (fw, fh) = (w.grid.w * crate::config::FINE, w.grid.h * crate::config::FINE);
    let mut out = Vec::new();
    for fy in 0..fh {
        for fx in 0..fw {
            if let Spot::Surface { slot } = face_spot(w, fx, fy) {
                out.push((fx as u16, fy as u16, slot as u32));
            }
        }
    }
    out
}

/// The slot of the cell of `cells` nearest to fine cell (fx, fy), the first of equals.
pub(crate) fn nearest_slot(cells: &[(u16, u16, u32)], fx: f32, fy: f32) -> Option<u32> {
    cells
        .iter()
        .map(|&(x, y, s)| {
            let (dx, dy) = (x as f32 + 0.5 - fx, y as f32 + 0.5 - fy);
            (dx * dx + dy * dy, s)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, s)| s)
}

/// Puts every animal of `w` whose species hides in pools, each a representative of `factor`,
/// into the pool of the nearest surface of its layer (the face's slot for one on the face; the
/// rock layer's for one in the back layer), or keeps it as single animals where its layer has
/// no surface (`merge_into_pools`). The upgrade from format 17 does this.
pub(crate) fn merge_world(w: &mut crate::world::World, factor: u32) {
    let rock = surface_cells(w, Layer3::Rock);
    let front = surface_cells(w, Layer3::Front);
    let face = face_cells(w);
    let list = std::mem::take(&mut w.animals.list);
    let mut next_id = w.animals.next_id;
    let (singles, pools) = merge_into_pools(list, &w.animals.defs, factor, &mut next_id, |a| {
        let cells = if a.on_face && !face.is_empty() {
            &face
        } else {
            match a.layer {
                Layer3::Front if !front.is_empty() => &front,
                _ => &rock,
            }
        };
        nearest_slot(cells, a.x, a.y)
    });
    w.animals.list = singles;
    w.animals.next_id = next_id;
    let mut all = std::mem::take(&mut w.animals.pools);
    all.extend(pools);
    all.sort_by_key(|p| (p.slot, p.species));
    w.animals.pools = all;
}

/// One whole head out of the pool as a single animal of id `id` at fine-cell place `at` of
/// `layer` (on the rock's face when `on_face`), or `None` when no stage holds a whole head. Its
/// stage is drawn by the stages' heads; it gets that stage's mean carbon, reserve and harm per
/// head, the pool's dials mutated once, an age uniform over its stage, a brood timer of 0, a
/// random heading and the species scent with `scent_sigma` noise.
#[allow(clippy::too_many_arguments)]
pub fn release(
    p: &mut Pool,
    def: &AnimalDef,
    rng: &mut Rng,
    sigma: f32,
    scent_sigma: f32,
    id: u64,
    at: (f32, f32),
    layer: Layer3,
    on_face: bool,
) -> Option<Animal> {
    let last = def.stages.len().saturating_sub(1);
    let (ny, na) = (if p.young.n >= 1.0 { p.young.n } else { 0.0 }, if p.adult.n >= 1.0 { p.adult.n } else { 0.0 });
    if ny + na <= 0.0 {
        return None;
    }
    let stage = if rng.unit() * (ny + na) < ny { 0 } else { last };
    let s = p.stage_mut(stage);
    let (c, reserve, harm) = (s.c / s.n, s.reserve / s.n, s.harm);
    s.n -= 1.0;
    s.c -= c;
    s.reserve -= reserve;
    let young_days = def.stages[0].days;
    let adult_span = (def.body.lifespan_days - young_days).max(0.0);
    let age_d = if stage == 0 {
        young_days * rng.unit()
    } else {
        (young_days + adult_span * rng.unit()).min(def.body.lifespan_days)
    };
    let signature = std::array::from_fn(|_| scent_sigma * rng.gauss() as f32);
    let female = rng.unit() < def.body.female_share;
    let mated_broods = if stage == last && female && p.adult.n >= 1.0 {
        crate::animal::breed::SPERMATOPHORE_BROODS
    } else {
        0
    };
    Some(Animal {
        id,
        species: p.species,
        stage: stage as u8,
        layer,
        x: at.0,
        y: at.1,
        heading: (rng.unit() * std::f64::consts::TAU) as f32,
        c,
        reserve,
        age_s: age_d * DAY_S,
        since_meal_s: 0.0,
        brood_s: 0.0,
        harm,
        signature,
        dials: p.dials.mutated(&def.dials, rng, sigma),
        on_surface: true,
        on_face,
        female,
        mated_broods,
    })
}

/// Brings up to `n` hidden animals out of `w`'s pools as single animals (`release`, with no
/// mutation), one from each pool with a whole head and a cell to stand on in turn, in slot
/// order, at the first cell of its site. Matter is conserved. For tests and probes that need
/// copepods outside at once; the tank's own step releases them by `emerge_per_day`.
pub fn bring_out(w: &mut crate::world::World, n: usize) {
    let (sites, _, _) = w.pool_sites();
    let mut rng = Rng::new(w.cfg.seed ^ 0xA41E_0004, w.step, 0);
    let scent_sigma = w.params.animal.scent_individual as f32;
    let mut out = 0;
    while out < n {
        let before = out;
        for p in w.animals.pools.iter_mut() {
            if out == n {
                break;
            }
            let Some(def) = w.animals.defs.get(p.species as usize) else { continue };
            let Ok(i) = sites.binary_search_by_key(&p.slot, |s| s.slot) else { continue };
            let Some(&(fx, fy)) = sites[i].cells.first() else { continue };
            let at = (fx as f32 + 0.5, fy as f32 + 0.5);
            if let Some(a) = release(p, def, &mut rng, 0.0, scent_sigma, w.animals.next_id, at, sites[i].layer, sites[i].face) {
                w.animals.next_id += 1;
                w.animals.list.push(a);
                out += 1;
            }
        }
        if out == before {
            break;
        }
    }
}

/// What a pool sends each neighbour in a step: young, adults, carbon, dials × carbon.
type Sent = (Heads, Heads, f64, [f64; 6]);

/// Hidden animals crawling between neighbouring pools for `dt_s`: each pool moves the share
/// 1 − exp(−k_per_s × n × dt_s) of each stage, split equally among its n neighbours (`pairs`,
/// indices into `pools`, each pair once). Heads, carbon and reserve are conserved; harm mixes by
/// heads, dials by carbon. Moves are taken from the pools as they were before the step.
pub fn diffuse(pools: &mut [Pool], pairs: &[(u32, u32)], k_per_s: f64, dt_s: f64) {
    let mut nb = vec![0u32; pools.len()];
    for &(a, b) in pairs {
        nb[a as usize] += 1;
        nb[b as usize] += 1;
    }
    // what each pool sends to each of its neighbours: (young, adult, carbon, dials × carbon)
    let parts: Vec<Option<Sent>> = pools
        .iter()
        .zip(&nb)
        .map(|(p, &n)| {
            if n == 0 || p.heads() <= 0.0 {
                return None;
            }
            let each = share(k_per_s * n as f64, dt_s) / n as f64;
            let y = Heads { n: p.young.n * each, c: p.young.c * each, reserve: p.young.reserve * each, harm: p.young.harm };
            let a = Heads { n: p.adult.n * each, c: p.adult.c * each, reserve: p.adult.reserve * each, harm: p.adult.harm };
            let c = y.carbon() + a.carbon();
            let d = std::array::from_fn(|k| p.dials.0.get(k).copied().unwrap_or(0.0) as f64 * c);
            Some((y, a, c, d))
        })
        .collect();
    // dials × carbon of every pool, kept as sums while the carbon moves
    let mut dc: Vec<[f64; 6]> = pools
        .iter()
        .map(|p| std::array::from_fn(|k| p.dials.0.get(k).copied().unwrap_or(0.0) as f64 * p.carbon()))
        .collect();
    for &(a, b) in pairs {
        for (from, to) in [(a as usize, b as usize), (b as usize, a as usize)] {
            let Some((y, ad, c, d)) = &parts[from] else { continue };
            let src = &mut pools[from];
            src.young.n -= y.n;
            src.young.c -= y.c;
            src.young.reserve -= y.reserve;
            src.adult.n -= ad.n;
            src.adult.c -= ad.c;
            src.adult.reserve -= ad.reserve;
            let dst = &mut pools[to];
            dst.young.add(y);
            dst.adult.add(ad);
            for k in 0..6 {
                dc[from][k] -= d[k];
                dc[to][k] += d[k];
            }
            let _ = c;
        }
    }
    for (p, d) in pools.iter_mut().zip(dc) {
        let c = p.carbon();
        if c > 0.0 {
            for (k, v) in p.dials.0.iter_mut().enumerate() {
                if k < 6 {
                    *v = (d[k] / c) as f32;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::species::{built_in_animals, tisbe_of};
    use crate::inventory::{Elements, biomass_elements, field_elements};

    const COR_S: f64 = 60.0;

    fn env(o2: f64) -> AnimalEnv {
        let mut conc = [0.0; N_FIELDS];
        conc[Field::O2 as usize] = o2;
        AnimalEnv { temp_c: 25.0, conc, slot: None }
    }

    fn meal(def: &AnimalDef, heads: f64) -> Intake {
        let c = def.body.graze_rate * heads * COR_S;
        let n = c * RN;
        Intake { films: vec![(0, 3, c)], cells: vec![(1, 0.2 * c)], particles: vec![(None, [0.3 * c, 0.5 * n, 0.0])] }
    }

    fn adults(def: &AnimalDef, n: f64, reserve_share: f64) -> Pool {
        let mut p = Pool::new(0, 3, crate::animal::rule::starting_dials(&def.dials));
        let c = n * def.body.c_adult;
        p.adult = Heads { n, c, reserve: reserve_share * c, harm: 0.0 };
        p
    }

    /// Everything a pool's step moved, as elements, with the pool's own change of carbon.
    fn balance(out: &PoolOut, d_carbon: f64) -> Elements {
        let mut e = Elements::default();
        for f in Field::ALL {
            e.add(field_elements(f).scaled(out.d_pool[f as usize]));
            for (_, d) in &out.d_pore {
                e.add(field_elements(f).scaled(d[f as usize]));
            }
        }
        let strains: f64 = out.d_strains.iter().map(|(_, _, c)| c).sum();
        e.add(biomass_elements().scaled(strains + d_carbon));
        e.o += out.d_h2o;
        e
    }

    #[test]
    fn a_pool_books_as_a_representative_of_its_heads() {
        let def = &built_in_animals()[0];
        let forty = tisbe_of(40);
        let mut p = adults(def, 40.0, 0.2);
        let a = Animal { c: p.adult.c, reserve: p.adult.reserve, ..crate::animal::tests::animal(0, 1.0, 1.0) };
        let ate = meal(def, 40.0);
        let r = body_step(&forty, &a, &ate, &env(0.2), 1.0, 1.0, COR_S);
        let out = pool_body(def, &mut p, [&Intake::default(), &ate], &env(0.2), 1.0, COR_S);
        assert!((out.ate_c - r.ate_c).abs() <= 1e-12 * r.ate_c);
        for f in [Field::O2, Field::Dic, Field::Tan, Field::Po4] {
            let (x, y) = (out.d_pool[f as usize], r.d_pool[f as usize]);
            assert!((x - y).abs() <= 1e-12 * y.abs().max(1e-30), "{f:?}: {x} against {y}");
        }
        let old = share(1.0 / (def.stages[1].days * DAY_S), COR_S);
        let q = 1.0 - (1.0 - r.chance) * (1.0 - old);
        assert!((out.died - 40.0 * q).abs() <= 1e-12 * 40.0, "{} against {}", out.died, 40.0 * q);
    }

    #[test]
    fn pool_deaths_are_particles_and_the_books_close() {
        let def = &built_in_animals()[0];
        let mut p = adults(def, 500.0, 0.3);
        p.adult.harm = 1.0;
        let before = p.carbon();
        let out = pool_body(def, &mut p, [&Intake::default(), &meal(def, 500.0)], &env(0.2), 1.0, COR_S);
        assert!(out.died > 0.0);
        assert!(out.d_pool[Field::PomC as usize] > 0.0);
        let e = balance(&out, p.carbon() - before);
        for (what, v) in [("c", e.c), ("n", e.n), ("p", e.p), ("o", e.o)] {
            assert!(v.abs() < 1e-15, "{what}: {v}");
        }
    }

    #[test]
    fn young_mature_at_their_rate() {
        let def = &built_in_animals()[0];
        let mut p = Pool::new(0, 3, crate::animal::rule::starting_dials(&def.dials));
        let c = 1000.0 * def.stages[0].c_share * def.body.c_adult;
        p.young = Heads { n: 1000.0, c, reserve: def.body.reserve_max * c, harm: 0.0 };
        let dt = 3600.0;
        let out = pool_body(def, &mut p, [&Intake::default(), &Intake::default()], &env(0.2), 1.0, dt);
        assert_eq!(out.died, 0.0);
        let want = 1000.0 * share(1.0 / (def.stages[0].days * DAY_S), dt);
        assert!((p.adult.n - want).abs() <= 1e-9, "{} against {want}", p.adult.n);
        assert!((p.heads() - 1000.0 - out.born).abs() <= 1e-9, "only births add heads");
    }

    #[test]
    fn adults_with_reserve_give_young_paid_from_the_reserve() {
        let def = &built_in_animals()[0];
        let mut p = adults(def, 100.0, 0.62);
        let out = pool_body(def, &mut p, [&Intake::default(), &Intake::default()], &env(0.2), 1.0, COR_S);
        let n_after = 100.0 * (1.0 - share(1.0 / (def.stages[1].days * DAY_S), COR_S));
        let mate_factor = n_after / (n_after + 1.0);
        let want = n_after * def.body.female_share * mate_factor * def.body.brood_size / def.body.brood_days * COR_S / DAY_S;
        assert!((out.born - want).abs() <= 1e-9 * want, "{} against {want}", out.born);
        assert!((p.young.c - out.born * def.body.c_egg).abs() <= 1e-12 * p.young.c);
        // a reserve just above the threshold pays only what lies above it
        let mut thin = adults(def, 100.0, 0.0);
        let thr = def.dials[DIAL_BREED_RESERVE].start as f64 * thin.adult.c;
        thin.adult.reserve = thr * 1.0001 + 1e-3 * thin.adult.c;
        let before = thin.adult.reserve;
        let out = pool_body(def, &mut thin, [&Intake::default(), &Intake::default()], &env(0.2), 1.0, COR_S);
        assert!(out.born * def.body.c_egg <= before - thr);
        assert!(thin.adult.reserve >= 0.0);
    }

    #[test]
    fn release_takes_one_whole_head_with_the_means() {
        let def = &built_in_animals()[0];
        let mut p = adults(def, 10.0, 0.2);
        let (c, r) = (p.adult.c, p.adult.reserve);
        let mut rng = Rng::new(1, 2, 3);
        let a = release(&mut p, def, &mut rng, 0.05, 0.05, 77, (4.5, 6.5), Layer3::Rock, false).unwrap();
        assert_eq!((a.id, a.stage, a.on_surface), (77, 1, true));
        assert!((a.c - c / 10.0).abs() <= 1e-18 && (a.reserve - r / 10.0).abs() <= 1e-18);
        assert!((p.adult.n - 9.0).abs() < 1e-12);
        let young_days = def.stages[0].days * DAY_S;
        assert!(a.age_s >= young_days && a.age_s <= young_days + def.stages[1].days * DAY_S);
        let mut few = adults(def, 0.7, 0.2);
        assert!(release(&mut few, def, &mut rng, 0.05, 0.05, 78, (0.0, 0.0), Layer3::Rock, false).is_none());
    }

    #[test]
    fn hide_returns_it_exactly() {
        let def = &built_in_animals()[0];
        let mut p = adults(def, 10.0, 0.2);
        let (c0, r0, n0) = (p.adult.c, p.adult.reserve, p.adult.n);
        let mut rng = Rng::new(1, 2, 3);
        let mut a = release(&mut p, def, &mut rng, 0.05, 0.05, 1, (0.0, 0.0), Layer3::Rock, false).unwrap();
        a.dials.0[0] = 2.0 * p.dials.0[0];
        let (pc, ac, d0) = (p.carbon(), a.carbon(), p.dials.0[0]);
        hide(&mut p, &a, def);
        assert!((p.adult.c - c0).abs() <= 1e-15 * c0 && (p.adult.reserve - r0).abs() <= 1e-15 * r0);
        assert!((p.adult.n - n0).abs() < 1e-12);
        let want = (d0 as f64 * pc + a.dials.0[0] as f64 * ac) / (pc + ac);
        assert!((p.dials.0[0] as f64 - want).abs() <= 1e-6 * want);
    }

    #[test]
    fn diffusion_conserves_heads_and_carbon() {
        let def = &built_in_animals()[0];
        let mut pools = vec![adults(def, 1000.0, 0.2), adults(def, 10.0, 0.4), Pool::new(0, 5, crate::animal::rule::starting_dials(&def.dials))];
        pools[1].young = Heads { n: 50.0, c: 50.0 * def.body.c_egg, reserve: 0.0, harm: 0.5 };
        let total = |ps: &[Pool]| (ps.iter().map(Pool::heads).sum::<f64>(), ps.iter().map(Pool::carbon).sum::<f64>());
        let (n0, c0) = total(&pools);
        for _ in 0..10 {
            diffuse(&mut pools, &[(0, 1), (1, 2)], 300.0 / DAY_S, COR_S);
        }
        let (n1, c1) = total(&pools);
        assert!((n1 - n0).abs() <= 1e-12 * n0 && (c1 - c0).abs() <= 1e-12 * c0);
        assert!(pools[2].heads() > 0.0, "the empty pool was reached");
        assert!(pools.iter().all(|p| p.young.n >= 0.0 && p.adult.n >= 0.0));
    }

    #[test]
    fn a_pool_never_overdraws_a_bare_film() {
        use crate::animal::body::{film_weight, graze_heads};
        let mut w = crate::testutil::small_world(5);
        let mut cache = Box::new(w.build_cache());
        let def = built_in_animals().remove(0);
        cache.attach_slot = vec![vec![0.0; w.n_slots()]; w.reg.strains.len()];
        let slot = (0..w.grid.n_porous())
            .find(|&slot| w.reg.strains.iter().any(|s| s.pore_c[slot] > 1e-9 && film_weight(&def.diet, s) > 0.0))
            .expect("some film the copepod eats");
        let i = w.reg.strains.iter().position(|s| s.pore_c[slot] > 1e-9 && film_weight(&def.diet, s) > 0.0).unwrap();
        w.reg.strains[i].pore_c[slot] = 1.5 * w.params.microbe.graze_refuge * cache.vol.crowd_m3[slot];
        let mut p = adults(&def, 1.0e6, 0.3);
        let r0 = p.adult.reserve;
        for _ in 0..50 {
            let ate = graze_heads(&w, &cache, &def, slot, 1.0, COR_S, p.adult.n, 0.5);
            let out = pool_body(&def, &mut p, [&Intake::default(), &ate], &env(0.2), 1.0, COR_S);
            for (strain, at, c) in out.d_strains {
                let v = &mut w.reg.strains[strain].pore_c[at.unwrap()];
                *v += c;
                assert!(*v >= 0.0, "film overdrawn: {v}");
            }
        }
        assert!(p.adult.reserve < r0, "it starves rather than overdraws");
    }


    #[test]
    fn a_tank_without_pool_sites_keeps_them_single() {
        let def = &built_in_animals()[0];
        let a = crate::animal::tests::animal(5, 3.5, 4.5);
        let mut next_id = 100;
        let (singles, pools) = merge_into_pools(vec![a.clone()], std::slice::from_ref(def), 10, &mut next_id, |_| None);
        assert!(pools.is_empty());
        assert_eq!(singles.len(), 10);
        let c: f64 = singles.iter().map(Animal::carbon).sum();
        assert!((c - a.carbon()).abs() <= 1e-15 * a.carbon());
        assert!(singles.iter().all(|s| (s.x, s.y, s.stage) == (a.x, a.y, a.stage)));
        assert_eq!(next_id, 109, "the first keeps its id");
    }

    #[test]
    fn merging_puts_ten_heads_per_representative_in_its_pool() {
        let def = &built_in_animals()[0];
        let list = vec![crate::animal::tests::animal(0, 1.0, 1.0), crate::animal::tests::animal(1, 2.0, 1.0)];
        let c: f64 = list.iter().map(Animal::carbon).sum();
        let mut next_id = 2;
        let (singles, pools) = merge_into_pools(list, std::slice::from_ref(def), 10, &mut next_id, |a| Some(if a.x < 1.5 { 7 } else { 9 }));
        assert!(singles.is_empty());
        assert_eq!(pools.iter().map(|p| p.slot).collect::<Vec<_>>(), vec![7, 9], "sorted by slot");
        assert!(pools.iter().all(|p| (p.adult.n - 10.0).abs() < 1e-12));
        assert!((pools.iter().map(Pool::carbon).sum::<f64>() - c).abs() <= 1e-15 * c);
    }

    #[test]
    fn solitary_pool_copepod_does_not_clone_at_full_rate() {
        let def = &built_in_animals()[0];
        let env = AnimalEnv { temp_c: 25.0, conc: [0.2; N_FIELDS], slot: Some(0) };
        let mk = |n: f64| {
            let mut p = Pool::new(0, 0, crate::animal::rule::starting_dials(&def.dials));
            p.adult = Heads { n, c: n * def.body.c_adult, reserve: n * 0.64 * def.body.c_adult, harm: 0.0 };
            p
        };
        let mut p1 = mk(1.0);
        let mut p100 = mk(100.0);
        let r1 = pool_body(def, &mut p1, [&Intake::default(), &Intake::default()], &env, 1.0, 60.0);
        let r100 = pool_body(def, &mut p100, [&Intake::default(), &Intake::default()], &env, 1.0, 60.0);
        let per_head_1 = r1.born / 1.0;
        let per_head_100 = r100.born / 100.0;
        assert!(per_head_1 < 0.6 * per_head_100, "solitary copepod per-head birth {per_head_1} should be strongly reduced vs dense {per_head_100}");
    }

    #[test]
    fn released_pool_adult_never_exceeds_lifespan_and_starving_pool_young_decay_gradually() {
        let def = &built_in_animals()[0];
        let mut p = adults(def, 2000.0, 0.2);
        let mut rng = Rng::new(42, 1, 2);
        let max_age_s = def.body.lifespan_days * DAY_S;
        for id in 0..1000 {
            let a = release(&mut p, def, &mut rng, 0.0, 0.0, id, (1.0, 1.0), Layer3::Rock, false).unwrap();
            assert!(a.age_s <= max_age_s + 1e-6, "released age {} exceeds lifespan {}", a.age_s / DAY_S, def.body.lifespan_days);
        }
        // Starving pool young with c just below 0.5 * c_egg * n should NOT wipe out 100% in 1 minute
        let mut py = Pool::new(0, 0, crate::animal::rule::starting_dials(&def.dials));
        py.young = Heads { n: 100.0, c: 100.0 * 0.4 * def.body.c_egg, reserve: 0.0, harm: 0.0 };
        let env = AnimalEnv { temp_c: 25.0, conc: [0.2; N_FIELDS], slot: Some(0) };
        let out = pool_body(def, &mut py, [&Intake::default(), &Intake::default()], &env, 1.0, 60.0);
        assert!(py.young.n > 50.0, "young should decay gradually via starvation, not wipe out 100%: left={}, died={}", py.young.n, out.died);
    }
}
