//! The crab's life beyond its choices (design `2026-12-19-stage3-patch5-crab-design.md`, section
//! 6): moults, mating, the brood under the female's abdomen, and what crabs do to each other.

use crate::animal::species::{AnimalDef, CrabDef};
use crate::animal::{Animal, Forager};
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
        _ => f64::INFINITY,
    }
}

/// Whether `a` of the species `def` is grown.
pub(crate) fn is_adult(def: &AnimalDef, a: &Animal) -> bool {
    a.stage as usize + 1 == def.stages.len()
}

impl World {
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
        if c.moult_s < moult_due_s(def, cd, c.size_c) {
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
}
