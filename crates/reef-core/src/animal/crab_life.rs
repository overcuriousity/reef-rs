//! The crab's life beyond its choices (design `2026-12-19-stage3-patch5-crab-design.md`, section
//! 6): moults, mating, the brood under the female's abdomen, and what crabs do to each other.

use crate::animal::species::{AnimalDef, CrabDef};
use crate::animal::crab::Brood;
use crate::animal::crab_net::Opt;
use crate::animal::{Animal, Cohort, Forager, Layer3};
use crate::fields::Field;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::world::World;

/// The time from one moult to the next of a crab whose shell was made for `size_c` structural
/// carbon, s: in proportion to its width, the cube root of its carbon.
pub fn moult_due_s(def: &AnimalDef, cd: &CrabDef, size_c: f64) -> f64 {
    cd.moult_days_adult * 86_400.0 * (size_c / def.body.c_adult).max(0.0).cbrt()
}

/// The structural carbon the forager `f` can grow to in the shell it has, mol: a crab's stage's
/// size, at most `moult_growth` times what its shell was made for; no limit for the others.
pub fn growth_limit(def: &AnimalDef, f: &Forager) -> f64 {
    match (&def.crab, &f.crab) {
        (Some(cd), Some(c)) => {
            let stage = def.stages.get(f.a.stage as usize).map_or(f64::INFINITY, |s| s.c_share * def.body.c_adult);
            (c.size_c * cd.moult_growth).min(stage)
        }
        _ if f.fish.is_some() || f.slug.is_some() => crate::animal::gramma::growth_limit(def, f),
        _ => f64::INFINITY,
    }
}

/// Whether `a` of the species `def` is grown.
pub(crate) fn is_adult(def: &AnimalDef, a: &Animal) -> bool {
    a.stage as usize + 1 == def.stages.len()
}

/// The way from the crab `f` to the nearest receptive female within `mate_scent_fine`, fine
/// cells, and her layer; only for a grown male whose shell is hard.
pub(crate) fn mate_near(w: &World, def: &AnimalDef, f: &Forager) -> Option<(f32, f32, Layer3)> {
    let (cd, c) = (def.crab.as_ref()?, f.crab.as_ref()?);
    if f.a.female || !is_adult(def, &f.a) || c.soft_s > 0.0 {
        return None;
    }
    nearest_receptive(&w.animals.foragers, f, cd.mate_scent_fine).map(|k| {
        let her = &w.animals.foragers[k].a;
        (her.x - f.a.x, her.y - f.a.y, her.layer)
    })
}

/// The nearest receptive female of the species of `f` within `reach` fine cells, in any layer,
/// ties to the first.
fn nearest_receptive(all: &[Forager], f: &Forager, reach: f32) -> Option<usize> {
    let far = |a: &Animal| (a.x - f.a.x).powi(2) + (a.y - f.a.y).powi(2);
    all.iter()
        .enumerate()
        .filter(|(_, o)| o.a.species == f.a.species && o.crab.as_ref().is_some_and(|c| c.receptive))
        .map(|(k, o)| (far(&o.a), k))
        .filter(|(d2, _)| *d2 <= reach * reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, k)| k)
}

/// Whether the crab `me` drives the crab `holder` out of its shelter: the one with more
/// structural carbon wins, the holder at a tie. A male never fights a soft female, his mate or one
/// that would be.
fn drives_out(me: &Animal, holder: &Forager) -> bool {
    let soft_female = holder.a.female && holder.crab.as_ref().is_some_and(|c| c.soft_s > 0.0);
    me.c > holder.a.c && (me.female || !soft_female)
}

/// The shelters held by crabs that the crab `me` would not drive out, and the holes of fish.
pub(crate) fn held_against(w: &World, me: &Animal) -> Vec<u32> {
    let others = w.animals.foragers.iter().filter(|f| f.a.id != me.id);
    let holes = w.animals.foragers.iter().filter_map(|f| f.fish.as_ref()?.home);
    others.filter(|f| !drives_out(me, f)).filter_map(shelter_of).chain(holes).collect()
}

/// The shelter the crab `f` hides in.
pub(crate) fn shelter_of(f: &Forager) -> Option<u32> {
    f.crab.as_ref().filter(|c| c.hidden)?.home
}

/// The crabs' contests for shelters of a step, after all have moved: a shelter holds one crab.
/// `held` names those that were in their shelter before the step, by id and slot; they hold it.
/// Then the others that came to hide are settled one after another, in forager order: one that
/// comes to a held shelter drives the holder out or is sent off (`drives_out`). Who loses has no
/// home, stands outside and chooses anew.
pub(crate) fn crabs_contest(foragers: &mut [Forager], held: &[(u64, u32)]) {
    let was_in = |f: &Forager| shelter_of(f).is_some_and(|slot| held.contains(&(f.a.id, slot)));
    let mut order: Vec<usize> = (0..foragers.len()).filter(|&k| shelter_of(&foragers[k]).is_some()).collect();
    order.sort_by_key(|&k| !was_in(&foragers[k])); // (stable: forager order within both)
    let mut holders: Vec<(u32, usize)> = Vec::new();
    for k in order {
        let Some(slot) = shelter_of(&foragers[k]) else { continue };
        let Some(at) = holders.iter().position(|h| h.0 == slot) else {
            holders.push((slot, k));
            continue;
        };
        let loser = if drives_out(&foragers[k].a, &foragers[holders[at].1]) { std::mem::replace(&mut holders[at].1, k) } else { k };
        if let Some(c) = foragers[loser].crab.as_deref_mut() {
            (c.home, c.hidden, c.done) = (None, false, true);
        }
    }
}

/// A male so near to a receptive female mates with her, fine cells (author's call).
const MATES_WITHIN: f32 = 2.0;

/// The crabs' matings of a step, in forager order, after all have moved: a grown male that seeks
/// a mate and has come to a receptive female in his layer, hidden or not, mates with her. She
/// keeps his genome with the sperm for `broods_per_mating` broods in place of any she had, and
/// is receptive no more, so no other mates with her. Both are rewarded by their own `w_mate`,
/// and his choice is done.
pub(crate) fn crabs_mate(w: &World, foragers: &mut [Forager]) {
    for k in 0..foragers.len() {
        let him = &foragers[k];
        let Some(def) = w.animals.defs.get(him.a.species as usize) else { continue };
        let seeks = |f: &Forager| f.crab.as_ref().is_some_and(|c| c.opt == Opt::Mate && !c.done && c.soft_s <= 0.0);
        if him.a.female || !is_adult(def, &him.a) || !seeks(him) {
            continue;
        }
        let Some(j) = nearest_receptive(foragers, him, MATES_WITHIN).filter(|&j| foragers[j].a.layer == him.a.layer) else { continue };
        let genome = him.crab.as_ref().map(|c| Box::new(c.genome.clone()));
        if let Some(c) = foragers[j].crab.as_deref_mut() {
            (c.sperm, c.broods_left, c.receptive) = (genome, def.body.broods_per_mating, false);
        }
        for i in [j, k] {
            if let Some(c) = foragers[i].crab.as_deref_mut() {
                let worth = c.genome.learn.w_mate;
                c.mind.reward += worth;
                c.reward_today += f64::from(worth);
            }
        }
        if let Some(c) = foragers[k].crab.as_deref_mut() {
            c.done = true;
        }
    }
}

/// How long ago the hatchery's crab at most last ate, s: 11 of the 12 crabs in the three tanks of
/// the whole-fish check (2026-12-30) had eaten within about the hour.
const HATCHERY_MEAL_S: f64 = 3600.0;

/// The reserve the hatchery's crab is kept at, mol C.
fn hatchery_reserve(def: &AnimalDef, f: &Forager) -> f64 {
    0.5 * def.body.reserve_max * f.a.c
}

impl World {
    /// Puts one grown male crab with the starting network, nothing learned, into the shelter of
    /// the rock layer (or its face) nearest the fine cell `at`, for the corals' hatchery; booked
    /// as imported. False where there is no crab species or no shelter.
    pub fn add_hatchery_crab(&mut self, at: (usize, usize)) -> bool {
        let Some(sp) = self.animals.defs.iter().position(|d| d.crab.is_some()) else { return false };
        let def = self.animals.defs[sp].clone();
        let (sites, _, _) = self.pool_sites();
        let far = |s: &crate::world::PoolSite| {
            s.cells.first().map(|&(x, y)| (i64::from(x) - at.0 as i64).pow(2) + (i64::from(y) - at.1 as i64).pow(2))
        };
        let near = sites
            .iter()
            .filter(|s| (s.layer == Layer3::Rock || s.face) && crate::animal::crab::is_rock(self, s.slot))
            .filter_map(|s| Some((far(s)?, s)))
            .min_by_key(|(d2, s)| (*d2, s.slot));
        let Some((_, site)) = near else { return false };
        let mut f = Forager::of(&def, sp as u16, self.animals.next_id);
        self.animals.next_id += 1;
        f.a.female = false;
        (f.a.layer, f.a.on_face, f.a.on_surface) = (site.layer, site.face, true);
        (f.a.x, f.a.y) = (f32::from(site.cells[0].0) + 0.5, f32::from(site.cells[0].1) + 0.5);
        f.a.reserve = hatchery_reserve(&def, &f);
        f.a.age_s = def.stages.iter().rev().skip(1).map(|s| s.days).sum::<f64>() * 86_400.0;
        if let Some(c) = &mut f.crab {
            (c.home, c.hidden) = (Some(site.slot), true);
        }
        self.ledger.imported.add(crate::inventory::biomass_elements().scaled(f.a.carbon()));
        self.ledger.imported.add(crate::animal::shell_elements(f.shell_mol));
        self.animals.foragers.push(f);
        true
    }

    /// Puts the hatchery's crab (`add_hatchery_crab`) back to half its fullest reserve and to no
    /// harm; what that gives or takes is booked as imported. To the crab its last meal is never
    /// longer ago than `HATCHERY_MEAL_S`: with nothing else to eat beside the frag it would nip
    /// all night, as a crab in a tank with films and prey does not.
    pub fn keep_hatchery_crab(&mut self) {
        for f in self.animals.foragers.iter_mut().filter(|f| f.crab.is_some()) {
            let Some(def) = self.animals.defs.get(f.a.species as usize) else { continue };
            let to = hatchery_reserve(def, f);
            self.ledger.imported.add(crate::inventory::biomass_elements().scaled(to - f.a.reserve));
            (f.a.reserve, f.a.harm) = (to, 0.0);
            f.a.since_meal_s = f.a.since_meal_s.min(HATCHERY_MEAL_S);
        }
    }

    /// `dt_s` of the shell of the crab `f`, after its body step. A soft shell hardens evenly
    /// over the time it has left, towards its body's `shell_mol_per_c`, from the open water
    /// (`build_shell`). When the time since its last moult is up (`moult_due_s`) it moults:
    ///
    /// - The new shell is made for the body it has, never for less than the old one was: a
    ///   starved crab gets no smaller shell.
    /// - The old shell's organic part, `moult_organic` of its structural carbon, becomes
    ///   particles; of its carbonate the crab keeps `moult_reclaim`, the rest is left as an
    ///   empty shell.
    /// - It is soft for `soft_days`; a grown female is receptive as long.
    ///
    /// A female with a brood does not moult: the eggs hang on the shell she would shed.
    pub(crate) fn crab_moult(&mut self, f: &mut Forager, pool_m3: f64, dt_s: f64) {
        let Some(def) = self.animals.defs.get(f.a.species as usize) else { return };
        let (Some(cd), Some(c)) = (&def.crab, f.crab.as_deref_mut()) else { return };
        c.moult_s += dt_s;
        if c.soft_s > 0.0 {
            let want = (f.a.c * def.body.shell_mol_per_c - f.shell_mol) * (dt_s / c.soft_s).min(1.0);
            c.soft_s = (c.soft_s - dt_s).max(0.0);
            c.receptive &= c.soft_s > 0.0;
            f.shell_mol += self.build_shell(pool_m3, want);
            return;
        }
        if c.brood.is_some() || c.moult_s < moult_due_s(def, cd, c.size_c) {
            return;
        }
        c.size_c = c.size_c.max(f.a.c);
        (c.moult_s, c.soft_s) = (0.0, cd.soft_days * 86_400.0);
        c.receptive = f.a.female && is_adult(def, &f.a);
        let (organic, left) = (cd.moult_organic * f.a.c, (1.0 - cd.moult_reclaim) * f.shell_mol);
        f.a.c -= organic;
        f.shell_mol -= left;
        self.pool[Field::PomC as usize] += organic;
        self.pool[Field::PomN as usize] += organic * BIOMASS_N_PER_C;
        self.pool[Field::PomP as usize] += organic * BIOMASS_P_PER_C;
        self.leave_shell_of(f, left);
    }

    /// `dt_s` of the brood of the crab `f`, after its moult. A grown female that has sperm, no
    /// brood, a hard shell and a reserve of at least `brood_reserve` of her structure lays
    /// `brood_size` eggs, or as many as her reserve pays for; the sperm lasts for one brood
    /// less, and is gone after the last. She carries them for `brood_days` at 25 degrees,
    /// shorter or longer by `q10`; then they hatch as a cohort in the open water that keeps her
    /// genome and the father's. The step of a hatch lays no new eggs, so that an overdue moult
    /// comes first.
    ///
    /// The eggs' own breathing is not modelled (author's call: over nine days it is a small
    /// part of their carbon).
    pub(crate) fn crab_brood(&mut self, f: &mut Forager, dt_s: f64) {
        let Some(def) = self.animals.defs.get(f.a.species as usize) else { return };
        let Some(c) = f.crab.as_deref_mut() else { return };
        let b = &def.body;
        if let Some(brood) = &mut c.brood {
            brood.left_s = (brood.left_s - dt_s * b.q10.powf((self.temp_c - 25.0) / 10.0)).max(0.0);
            if brood.left_s > 0.0 {
                return;
            }
            let Some(brood) = c.brood.take() else { return };
            let zoeae = Cohort {
                species: f.a.species,
                mother: f.a.id,
                dials: f.a.dials,
                signature: f.a.signature,
                eggs: 0.0,
                larvae: brood.eggs,
                c_each: brood.c_each,
                age_s: 0.0,
                settled: 0.0,
                parents: Some(Box::new((c.genome.clone(), *brood.father))),
            };
            self.animals.water.today.eggs += brood.eggs;
            self.animals.water.today.fertilised += brood.eggs;
            self.animals.species_today_mut(f.a.species).eggs += brood.eggs;
            self.animals.water.cohorts.push(zoeae);
            return;
        }
        let ready = f.a.female && is_adult(def, &f.a) && c.soft_s <= 0.0 && f.a.reserve >= b.brood_reserve * f.a.c;
        if !ready || c.broods_left == 0 {
            return;
        }
        let eggs = b.brood_size.min((f.a.reserve / b.c_egg).floor());
        let Some(father) = c.sperm.clone().filter(|_| eggs >= 1.0) else { return };
        f.a.reserve = (f.a.reserve - eggs * b.c_egg).max(0.0);
        c.brood = Some(Brood { eggs, c_each: b.c_egg, left_s: b.brood_days * 86_400.0, father });
        c.broods_left -= 1;
        if c.broods_left == 0 {
            c.sperm = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::crab::CrabState;
    use crate::animal::crab::tests::{digest, set_to, settle_crab, walk};
    use crate::animal::crab_net::Opt;
    use crate::animal::species::built_in_animals;

    const DAY: f64 = 86_400.0;

    fn of(w: &mut World) -> &mut CrabState {
        w.animals.foragers[0].crab.as_mut().unwrap()
    }

    /// A small world with one crab, a minute before its moult.
    fn moulting() -> World {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        settle_crab(&mut w);
        of(&mut w).moult_s = 60.0 * DAY - 60.0;
        w
    }

    #[test]
    fn a_moult_comes_by_size() {
        let def = built_in_animals().remove(5);
        let cd = def.crab.as_ref().unwrap();
        let days = |share: f64| moult_due_s(&def, cd, share * def.body.c_adult) / DAY;
        assert!((days(1.0) - 60.0).abs() < 1e-9 && (days(0.125) - 30.0).abs() < 1e-9);
        assert_eq!(days(0.0), 0.0);
    }

    #[test]
    fn growth_waits_for_the_moult() {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        settle_crab(&mut w);
        let c_adult = w.animals.defs[5].body.c_adult;
        let grow = |c: f64, w: &World| {
            let mut w = w.clone();
            let f = &mut w.animals.foragers[0];
            (f.a.c, f.crab.as_mut().unwrap().size_c) = (c * c_adult, 0.5 * c_adult);
            f.a.reserve = 0.2 * c_adult;
            assert!(digest(&mut w));
            w.animals.foragers[0].a.c / c_adult
        };
        assert!(grow(0.7, &w) > 0.7, "there is room in its shell");
        assert_eq!(grow(0.5 * 1.64, &w), 0.5 * 1.64, "none left");
        let def = &w.animals.defs[5];
        let mut f = w.animals.foragers[0].clone();
        assert_eq!(growth_limit(def, &f), c_adult, "its stage's size");
        f.crab = None;
        assert_eq!(growth_limit(def, &f), f64::INFINITY);
    }

    #[test]
    fn a_moult_is_conserved() {
        let mut w = moulting();
        let (before, shells) = (w.inventory(), w.animals.shells.len());
        let (c, shell) = (w.animals.foragers[0].a.c, w.animals.foragers[0].shell_mol);
        assert!(shell > 0.0 && digest(&mut w));
        assert!(w.drift_since(before) < 1e-12, "{:e}", w.drift_since(before));
        let f = &w.animals.foragers[0];
        assert!((f.a.c / c - 0.95).abs() < 1e-3 && (f.shell_mol / shell - 0.5).abs() < 1e-12);
        assert_eq!(w.animals.shells.len(), shells + 1);
        let left = w.animals.shells.last().unwrap();
        assert!((left.shell_mol / shell - 0.5).abs() < 1e-12 && left.species == 5);
        let s = f.crab.as_ref().unwrap();
        assert_eq!((s.moult_s, s.soft_s), (0.0, 1.5 * DAY));
        // the next step is no moult
        digest(&mut w);
        assert_eq!(w.animals.shells.len(), shells + 1);
    }

    #[test]
    fn a_starved_crab_moults_no_smaller() {
        let mut w = moulting();
        let c_adult = w.animals.defs[5].body.c_adult;
        w.animals.foragers[0].a.c = 0.6 * c_adult;
        digest(&mut w);
        assert_eq!(of(&mut w).size_c, c_adult);
        assert!(of(&mut w).soft_s > 0.0 && w.animals.foragers[0].a.c < 0.6 * c_adult);
        // one that grew gets a larger one
        let mut w = moulting();
        w.animals.foragers[0].a.c = 0.6 * c_adult;
        (of(&mut w).size_c, of(&mut w).moult_s) = (0.4 * c_adult, 60.0 * DAY);
        w.animals.foragers[0].a.reserve = 0.0;
        digest(&mut w);
        assert!((of(&mut w).size_c / c_adult - 0.6).abs() < 1e-3);
    }

    #[test]
    fn a_soft_crab_stays_in_its_shelter() {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        let id = settle_crab(&mut w);
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        for k in 0..5 {
            w.animals.list.push(crate::animal::tests::animal(900 + k, x + 2.0, y));
        }
        set_to(&mut w, id, Opt::Hunt);
        let bite = crate::animal::crab::Bite { colony: 1, x: 1, y: 1, in_s: 20.0 };
        (of(&mut w).soft_s, of(&mut w).bite) = (1.0 * DAY, Some(bite));
        walk(&mut w, id, 1);
        let c = of(&mut w);
        assert_eq!((c.opt, c.bite), (Opt::Shelter, None), "it drops what it does");
        for _ in 0..3 {
            of(&mut w).opt_s = 600.0; // the longest a choice holds: it chooses again
            walk(&mut w, id, 2);
            assert_eq!(of(&mut w).opt, Opt::Shelter);
        }
        assert!(of(&mut w).hidden);
        let f = &w.animals.foragers[0];
        let x = crate::animal::crab::sense_crab(&w, &w.build_cache(), &w.animals.defs[5], f);
        assert_eq!(x[crate::animal::crab::CIN_SOFT], 1.0);
    }

    #[test]
    fn a_soft_crab_hardens() {
        let mut w = moulting();
        digest(&mut w);
        let before = w.inventory();
        let full = |w: &World| w.animals.foragers[0].a.c * w.animals.defs[5].body.shell_mol_per_c;
        let f = &mut w.animals.foragers[0];
        f.crab.as_mut().unwrap().soft_s = 600.0;
        for k in 1..=10 {
            digest(&mut w);
            let share = w.animals.foragers[0].shell_mol / full(&w);
            let want = 0.526 + 0.474 * f64::from(k) / 10.0; // (half the old shell on 0.95 of the body)
            assert!((share - want).abs() < 0.01, "{share} {want}");
        }
        assert_eq!(of(&mut w).soft_s, 0.0);
        assert!(w.drift_since(before) < 1e-12);
        // a hard shell does not grow
        let shell = w.animals.foragers[0].shell_mol;
        digest(&mut w);
        assert_eq!(w.animals.foragers[0].shell_mol, shell);
    }

    #[test]
    fn only_a_soft_grown_female_is_receptive() {
        let after = |female: bool, stage: u8, soft_s: f64| {
            let mut w = moulting();
            let f = &mut w.animals.foragers[0];
            (f.a.female, f.a.stage) = (female, stage);
            digest(&mut w);
            let at_first = of(&mut w).receptive;
            of(&mut w).soft_s = soft_s;
            digest(&mut w);
            (at_first, of(&mut w).receptive)
        };
        assert_eq!(after(true, 1, 600.0), (true, true));
        assert_eq!(after(true, 1, 60.0), (true, false), "hard again");
        assert_eq!(after(false, 1, 600.0), (false, false));
        assert_eq!(after(true, 0, 600.0), (false, false));
    }

    /// A small world with a receptive female in a shelter and `males` grown males about ten fine
    /// cells from her in her layer, set to look for a mate.
    fn courting(males: usize) -> World {
        let mut w = crate::testutil::small_world(3);
        w.animals.list.clear();
        w.animals.foragers.clear();
        let sites = crate::animal::crab::shelters(&w);
        let at = |s: &(Layer3, bool, u16, u16)| (f32::from(s.2) + 0.5, f32::from(s.3) + 0.5);
        let far = |a: &(Layer3, bool, u16, u16), b: &(Layer3, bool, u16, u16)| {
            let ((x, y), (u, v)) = (at(a), at(b));
            (a.0, a.1) == (b.0, b.1) && (8.0..=12.0).contains(&((x - u).powi(2) + (y - v).powi(2)).sqrt())
        };
        let (her, him) = sites
            .iter()
            .filter(|s| s.0 == Layer3::Rock && !s.1)
            .find_map(|a| sites.iter().find(|b| far(a, b)).map(|b| (*a, *b)))
            .expect("two shelters ten cells apart");
        for k in 0..=males {
            settle_crab(&mut w);
            let f = &mut w.animals.foragers[k];
            let site = if k == 0 { &her } else { &him };
            (f.a.x, f.a.y, f.a.layer) = (at(site).0, at(site).1, site.0);
            f.a.female = k == 0;
            let c = f.crab.as_mut().unwrap();
            if k == 0 {
                (c.receptive, c.soft_s) = (true, DAY);
            } else {
                c.opt = Opt::Mate;
                c.genome.learn.w_mate = 2.0 + k as f32;
            }
        }
        w
    }

    /// The mate sense of the second crab, `far` fine cells from the first.
    fn smells(w: &World, far: f32) -> f32 {
        let mut f = w.animals.foragers[1].clone();
        f.a.x = w.animals.foragers[0].a.x + far;
        f.a.y = w.animals.foragers[0].a.y;
        crate::animal::crab::sense_crab(w, &w.build_cache(), &w.animals.defs[5], &f)[crate::animal::crab::CIN_MATE]
    }

    #[test]
    fn a_male_smells_a_receptive_female() {
        let w = courting(1);
        assert!((smells(&w, 50.0) - 0.5).abs() < 1e-5 && (smells(&w, 5.0) - 0.95).abs() < 1e-5);
        assert_eq!(smells(&w, 101.0), 0.0, "too far");
        type Edit<'a> = &'a dyn Fn(&mut Vec<Forager>);
        let edits: [(&str, Edit); 4] = [
            ("a female smells none", &|f| f[1].a.female = true),
            ("a young one", &|f| f[1].a.stage = 0),
            ("a soft one", &|f| f[1].crab.as_mut().unwrap().soft_s = 60.0),
            ("she is not receptive", &|f| f[0].crab.as_mut().unwrap().receptive = false),
        ];
        for (what, edit) in edits {
            let mut w = w.clone();
            edit(&mut w.animals.foragers);
            assert_eq!(smells(&w, 50.0), 0.0, "{what}");
        }
    }

    #[test]
    fn a_male_goes_to_her_and_mates() {
        let mut w = courting(1);
        let mated = (0..60).find(|_| {
            w.step();
            w.animals.foragers[0].crab.as_ref().unwrap().sperm.is_some()
        });
        assert!(mated.is_some(), "{:?} {:?}", w.animals.foragers[0].a, w.animals.foragers[1].a);
        let (her, him) = (w.animals.foragers[0].crab.clone().unwrap(), w.animals.foragers[1].crab.clone().unwrap());
        assert_eq!(her.sperm, Some(Box::new(him.genome.clone())));
        assert_eq!((her.broods_left, her.receptive, him.done), (2, false, true));
        // two days of upkeep for her, three for him, less a few minutes' living
        assert!((her.reward_today - 2.0).abs() < 0.05 && (him.reward_today - 3.0).abs() < 0.05, "{} {}", her.reward_today, him.reward_today);
        w.step();
        assert!(w.animals.foragers[1].crab.as_ref().unwrap().reward_today <= 3.0, "rewarded once");
        w.animals.check().unwrap();
    }

    #[test]
    fn a_male_doing_something_else_does_not_mate() {
        let beside = |edit: &dyn Fn(&mut Forager)| {
            let mut w = courting(1);
            let mut all = std::mem::take(&mut w.animals.foragers);
            (all[1].a.x, all[1].a.y) = (all[0].a.x + 1.0, all[0].a.y);
            edit(&mut all[1]);
            crabs_mate(&w, &mut all);
            all[0].crab.as_ref().unwrap().sperm.is_some()
        };
        assert!(beside(&|_| {}));
        assert!(!beside(&|f| f.crab.as_mut().unwrap().opt = Opt::Graze));
        assert!(!beside(&|f| f.crab.as_mut().unwrap().done = true));
        assert!(!beside(&|f| f.a.female = true));
        assert!(!beside(&|f| f.a.layer = Layer3::Front), "she is in the other layer");
        assert!(!beside(&|f| f.a.x += 3.0), "not there yet");
    }

    #[test]
    fn two_males_one_mating() {
        let mut w = courting(2);
        let mut all = std::mem::take(&mut w.animals.foragers);
        for k in [1, 2] {
            // the second is nearer: the first in order mates all the same
            (all[k].a.x, all[k].a.y) = (all[0].a.x + 2.0 - k as f32 * 0.5, all[0].a.y);
        }
        crabs_mate(&w, &mut all);
        let c = |k: usize| all[k].crab.as_ref().unwrap();
        assert_eq!(c(0).sperm.as_ref().unwrap().learn.w_mate, 3.0);
        assert_eq!((c(0).reward_today, c(1).reward_today, c(2).reward_today), (2.0, 3.0, 0.0));
        assert_eq!((c(1).done, c(2).done), (true, false));
    }

    /// A small world with one mated, well fed female, and the genome of her mate.
    fn mated() -> (World, crate::animal::crab_net::Genome) {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        settle_crab(&mut w);
        w.temp_c = 25.0;
        let f = &mut w.animals.foragers[0];
        f.a.reserve = 0.25 * f.a.c;
        let c = f.crab.as_mut().unwrap();
        let mut father = c.genome.clone();
        father.learn.w_mate = 7.0;
        (c.sperm, c.broods_left) = (Some(Box::new(father.clone())), 2);
        (w, father)
    }

    fn egg_c(w: &World) -> f64 {
        w.animals.defs[5].body.c_egg
    }

    #[test]
    fn a_mated_female_lays_and_releases() {
        let (mut w, _) = mated();
        let reserve = w.animals.foragers[0].a.reserve;
        digest(&mut w);
        let c_egg = egg_c(&w);
        let b = of(&mut w).brood.clone().expect("she laid");
        assert_eq!((b.eggs, b.c_each, b.left_s, of(&mut w).broods_left), (1300.0, c_egg, 9.0 * DAY, 1));
        assert!((reserve - w.animals.foragers[0].a.reserve - 1300.0 * c_egg).abs() < 0.01 * 1300.0 * c_egg);
        let f = &w.animals.foragers[0];
        assert_eq!(crate::animal::crab::sense_crab(&w, &w.build_cache(), &w.animals.defs[5], f)[crate::animal::crab::CIN_BROOD], 1.0);
        digest(&mut w);
        assert!((of(&mut w).brood.as_ref().unwrap().left_s - (9.0 * DAY - 60.0)).abs() < 1e-6);
        // warmer water hatches them sooner
        w.temp_c = 35.0;
        digest(&mut w);
        assert!((of(&mut w).brood.as_ref().unwrap().left_s - (9.0 * DAY - 60.0 - 1.48 * 60.0)).abs() < 1e-6);
        w.temp_c = 25.0;
        of(&mut w).brood.as_mut().unwrap().left_s = 60.0;
        digest(&mut w);
        assert!(of(&mut w).brood.is_none(), "hatched, and no new eggs in that step");
        let z = &w.animals.water.cohorts[0];
        assert_eq!((z.species, z.eggs, z.larvae, z.c_each, z.age_s, z.settled), (5, 0.0, 1300.0, c_egg, 0.0, 0.0));
        assert_eq!(w.animals.water.today.eggs, 1300.0);
        // a second brood from the same mating, and no third
        w.animals.foragers[0].a.reserve = 1.0e-3;
        digest(&mut w);
        assert!(of(&mut w).brood.is_some() && of(&mut w).broods_left == 0 && of(&mut w).sperm.is_none());
        of(&mut w).brood.as_mut().unwrap().left_s = 60.0;
        digest(&mut w);
        w.animals.foragers[0].a.reserve = 1.0e-3;
        digest(&mut w);
        assert!(of(&mut w).brood.is_none() && w.animals.water.cohorts.len() == 2);
        w.animals.check().unwrap();
    }

    #[test]
    fn a_thin_female_waits() {
        let lays = |edit: &dyn Fn(&mut World)| {
            let (mut w, _) = mated();
            edit(&mut w);
            digest(&mut w);
            of(&mut w).brood.as_ref().map(|b| b.eggs)
        };
        assert_eq!(lays(&|_| {}), Some(1300.0));
        assert_eq!(lays(&|w| w.animals.foragers[0].a.reserve = 0.11 * w.animals.foragers[0].a.c), None, "thin");
        assert_eq!(lays(&|w| of(w).soft_s = DAY), None, "soft");
        assert_eq!(lays(&|w| w.animals.foragers[0].a.stage = 0), None, "young");
        assert_eq!(lays(&|w| of(w).sperm = None), None, "not mated");
        // a small female lays what she can pay for
        let few = lays(&|w| {
            let f = &mut w.animals.foragers[0];
            f.a.c *= 0.3;
            f.a.reserve = 0.2 * f.a.c;
        });
        assert!(few.is_some_and(|n| n > 900.0 && n < 1000.0 && n.fract() == 0.0), "{few:?}");
    }

    #[test]
    fn the_brood_is_booked() {
        let (mut w, _) = mated();
        let before = w.inventory();
        digest(&mut w);
        assert!(of(&mut w).brood.is_some());
        assert!(w.drift_since(before) < 1e-12, "laid: {:e}", w.drift_since(before));
        of(&mut w).brood.as_mut().unwrap().left_s = 60.0;
        digest(&mut w);
        assert_eq!(w.animals.water.cohorts.len(), 1);
        assert!(w.drift_since(before) < 1e-12, "hatched: {:e}", w.drift_since(before));
    }

    #[test]
    fn a_dead_mothers_eggs_go_with_her() {
        let brooding = || {
            let (mut w, _) = mated();
            digest(&mut w);
            let c = of(&mut w).brood.as_ref().unwrap().carbon();
            assert!(c > 3.0e-4);
            (w, c)
        };
        // she dies: her eggs become particles
        let (mut w, eggs_c) = brooding();
        w.animals.foragers[0].a.c = 1.0e-9; // (below half an egg)
        let (before, pom) = (w.inventory(), w.pool[Field::PomC as usize]);
        assert!(!digest(&mut w));
        w.animals.foragers.clear();
        assert!(w.pool[Field::PomC as usize] - pom > eggs_c);
        assert!(w.drift_since(before) < 1e-12, "died: {:e}", w.drift_since(before));
        // she is taken out
        let (mut w, _) = brooding();
        let before = w.inventory();
        let id = w.animals.foragers[0].a.id;
        w.apply(crate::equipment::Command::RemoveAnimal { id }).unwrap();
        assert!(w.drift_since(before) < 1e-12 && w.animals.foragers.is_empty(), "removed");
        // she is carried over the overflow
        let (mut w, _) = brooding();
        w.current = crate::current::Current::still(w.grid.w, w.grid.h);
        let over = w.equip.pumps.iter().find(|p| p.kind == crate::flow::PumpKind::Overflow).unwrap();
        let fine = crate::config::FINE;
        let (gx, gy) = ((over.x * fine) as f32 + 1.0, (over.y * fine) as f32 + 1.0);
        let a = &mut w.animals.foragers[0].a;
        (a.x, a.y, a.layer, a.on_surface) = (gx, gy, Layer3::Back, false);
        let before = w.inventory();
        w.step();
        assert!(w.animals.foragers.is_empty(), "exported");
        assert!(w.drift_since(before) < 1e-12, "exported: {:e}", w.drift_since(before));
    }

    #[test]
    fn a_brood_keeps_its_fathers_genes() {
        let mut w = courting(1);
        while w.animals.foragers[0].crab.as_ref().unwrap().sperm.is_none() {
            w.step();
            assert!(w.step < 60);
        }
        let father = w.animals.foragers[1].crab.as_ref().unwrap().genome.clone();
        w.apply(crate::equipment::Command::RemoveAnimal { id: w.animals.foragers[1].a.id }).unwrap();
        let mother = of(&mut w).genome.clone();
        assert_ne!(mother, father);
        of(&mut w).soft_s = 0.0;
        w.animals.foragers[0].a.reserve = 1.0e-3;
        digest(&mut w);
        of(&mut w).brood.as_mut().unwrap().left_s = 1.0;
        digest(&mut w);
        assert_eq!(w.animals.water.cohorts[0].parents, Some(Box::new((mother, father))));
    }

    #[test]
    fn a_brooding_female_does_not_moult() {
        let (mut w, _) = mated();
        digest(&mut w);
        of(&mut w).moult_s = 61.0 * DAY;
        digest(&mut w);
        assert_eq!(of(&mut w).soft_s, 0.0);
        of(&mut w).brood.as_mut().unwrap().left_s = 60.0;
        digest(&mut w);
        w.animals.foragers[0].a.reserve = 1.0e-3;
        digest(&mut w);
        let c = of(&mut w);
        assert!(c.soft_s > 0.0 && c.receptive && c.brood.is_none(), "the overdue moult comes before the second brood");
    }

    #[test]
    fn a_brood_survives_a_save() {
        let (mut w, father) = mated();
        digest(&mut w);
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.animals, w.animals);
        assert_eq!(*back.animals.foragers[0].crab.as_ref().unwrap().brood.as_ref().unwrap().father, father);
    }

    /// Two grown crabs of `sizes` (shares of `c_adult`), both in the shelter 7, the ids in `held`
    /// there before; who is still in it.
    fn contest(sizes: [f64; 2], held: &[u64], edit: &dyn Fn(&mut [Forager])) -> [bool; 2] {
        let def = built_in_animals().remove(5);
        let mut all: Vec<Forager> = (0..2).map(|k| Forager::of(&def, 5, k)).collect();
        for (f, size) in all.iter_mut().zip(sizes) {
            f.a.c *= size;
            let c = f.crab.as_mut().unwrap();
            (c.home, c.hidden) = (Some(7), true);
        }
        edit(&mut all);
        crabs_contest(&mut all, &held.iter().map(|id| (*id, 7)).collect::<Vec<_>>());
        for f in &all {
            let c = f.crab.as_ref().unwrap();
            assert_eq!((c.home.is_some(), c.done), (c.hidden, !c.hidden), "who loses has no home and chooses anew");
        }
        [0, 1].map(|k| all[k].crab.as_ref().unwrap().hidden)
    }

    #[test]
    fn the_larger_crab_takes_the_shelter() {
        assert_eq!(contest([0.9, 1.0], &[0], &|_| {}), [false, true]);
        assert_eq!(contest([1.0, 0.9], &[0], &|_| {}), [true, false]);
        assert_eq!(contest([1.0, 0.9], &[1], &|_| {}), [true, false]);
        // in different shelters nobody loses
        let apart = contest([0.9, 1.0], &[], &|f| f[1].crab.as_mut().unwrap().home = Some(8));
        assert_eq!(apart, [true, true]);
    }

    #[test]
    fn the_holder_keeps_it_at_a_tie() {
        assert_eq!(contest([1.0, 1.0], &[0], &|_| {}), [true, false]);
        assert_eq!(contest([1.0, 1.0], &[1], &|_| {}), [false, true]);
    }

    #[test]
    fn two_arrivals_one_holder() {
        assert_eq!(contest([1.0, 1.0], &[], &|_| {}), [true, false], "the first in order");
        assert_eq!(contest([0.9, 1.0], &[], &|_| {}), [false, true]);
    }

    #[test]
    fn a_male_does_not_fight_his_mate() {
        let pair = |f: &mut [Forager]| {
            (f[0].a.female, f[1].a.female) = (true, false);
            f[0].crab.as_mut().unwrap().soft_s = 60.0;
        };
        assert_eq!(contest([0.5, 1.0], &[0], &pair), [true, false], "he leaves the soft female alone");
        assert_eq!(contest([0.5, 1.0], &[0], &|f| f[0].crab.as_mut().unwrap().soft_s = 60.0), [false, true], "a female does not");
        // seeking a mate he does not hide, so he is in no contest at all
        let mut w = courting(1);
        for _ in 0..30 {
            w.step();
            assert!(w.animals.foragers[0].crab.as_ref().unwrap().home.is_some(), "she keeps her shelter");
        }
        assert!(of(&mut w).sperm.is_some() && of(&mut w).hidden);
    }

    #[test]
    fn a_crab_looks_for_a_free_shelter() {
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        settle_crab(&mut w);
        let id = settle_crab(&mut w);
        w.animals.foragers[0].crab.as_mut().unwrap().opt = Opt::Shelter;
        let first = w.animals.foragers[0].a.id;
        walk(&mut w, first, 2);
        let taken = shelter_of(&w.animals.foragers[0]).expect("hidden");
        walk(&mut w, id, 1);
        let home = w.animals.foragers[1].crab.as_ref().unwrap().home.unwrap();
        assert_ne!(home, taken);
        // a larger one goes for the nearest all the same
        w.animals.foragers[0].a.c *= 0.5;
        w.animals.foragers[1].crab.as_mut().unwrap().home = None;
        w.animals.foragers[0].crab.as_mut().unwrap().soft_s = 0.0;
        let there = w.animals.foragers[0].a.clone();
        let a = &mut w.animals.foragers[1].a;
        (a.x, a.y, a.layer, a.on_face, a.on_surface) = (there.x, there.y, there.layer, there.on_face, there.on_surface);
        walk(&mut w, id, 1);
        assert_eq!(w.animals.foragers[1].crab.as_ref().unwrap().home, Some(taken));
    }

    #[test]
    fn a_grown_crab_eats_a_young_one_outside() {
        use crate::animal::crab::tests::{hunt, sure_hunter};
        let meet = |edit: &dyn Fn(&mut World)| {
            let (mut w, x, y) = sure_hunter();
            settle_crab(&mut w);
            let young = &mut w.animals.foragers[1];
            (young.a.x, young.a.y, young.a.stage) = (x + 1.0, y, 0);
            young.a.c *= 0.01;
            young.a.reserve = 0.0;
            young.shell_mol *= 0.01;
            edit(&mut w);
            let before = w.inventory();
            let prey = crate::animal::crab::sense_crab(&w, &w.build_cache(), &w.animals.defs[5], &w.animals.foragers[0])[crate::animal::crab::CIN_PREY];
            hunt(&mut w);
            assert!(w.drift_since(before) < 1e-12);
            assert_eq!(prey > 0.0, w.animals.foragers.len() == 1, "it senses what it can eat");
            w.animals.foragers.len()
        };
        assert_eq!(meet(&|_| {}), 1);
        assert_eq!(meet(&|w| w.animals.foragers[1].crab.as_mut().unwrap().hidden = true), 2, "safe in its shelter");
        assert_eq!(meet(&|w| w.animals.foragers[1].a.stage = 1), 2, "grown");
        assert_eq!(meet(&|w| w.animals.foragers[0].a.stage = 0), 2, "a young crab eats none");
    }

    #[test]
    fn a_small_crab_hunts_small() {
        use crate::animal::crab::tests::{hunt, sure_hunter};
        let caught = |size: f64, far: f32, prey_c: f64| {
            let (mut w, x, y) = sure_hunter();
            w.animals.foragers[0].a.c *= size;
            w.animals.foragers[0].a.reserve *= size; // as hungry as the grown one
            let mut a = crate::animal::tests::animal(900, x + far, y);
            a.c = prey_c;
            w.animals.list.push(a);
            hunt(&mut w);
            w.animals.list.is_empty()
        };
        assert!(caught(1.0, 3.5, 2.0e-7) && !caught(0.125, 3.5, 2.0e-7), "its claws are half as long");
        assert!(caught(0.125, 1.9, 2.0e-7));
        assert!(!caught(1.0e-3, 0.5, 6.6e-5), "an amphipod is larger than it is");
    }

    #[test]
    fn a_hunt_is_paid_before_the_next_choice() {
        use crate::animal::crab::tests::sure_hunter;
        for phase in 0..6 {
            let (mut w, x, y) = sure_hunter();
            while w.step % 6 != phase {
                w.step += 1;
            }
            let mut snail = crate::animal::tests::forager(900, x + 1.0, y);
            snail.a.stage = 0;
            w.animals.foragers.push(snail);
            w.step();
            let c = of(&mut w);
            assert!(c.done && w.animals.foragers.len() == 1, "phase {phase}: caught at once");
            let steps = (0..7).find(|_| {
                let (gut, reward) = (of(&mut w).gut_c, of(&mut w).mind.reward);
                w.step();
                let chose = !of(&mut w).done;
                assert!(!chose || (gut == 0.0 && reward > 1.0), "phase {phase}: {gut} {reward}");
                chose
            });
            assert!(steps.is_some_and(|n| n <= 5), "phase {phase}: {steps:?}");
        }
    }
}
