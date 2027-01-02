//! The corpses of the larger animals (design `2027-01-02-corpses-and-decay-design.md`): where a dead
//! forager lies, how its soft tissue rots and is eaten, and how bones and shells wear away.
//!
//! Nothing here decides whether a tank copes with its dead. The tissue leaks by its own enzymes and, much
//! faster, by the bacteria that grow on it; what they give off goes into the water and onto what lies under
//! it, and what the tank does with that is the nitrogen cycle's business.

use serde::{Deserialize, Serialize};

use crate::animal::senses::{Spot, face_spot, where_is};
use crate::animal::species::AnimalDef;
use crate::animal::{Animal, EmptyShell, Forager, Layer3, shell_elements};
use crate::config::{DT_S, FINE, FINE_M};
use crate::coral::body::COR_EVERY;
use crate::fields::Field;
use crate::food::{PARTICLES, food_elements};
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C, Elements};
use crate::strain::Ability;
use crate::world::{Cache, World};

/// An animal of less tissue than this leaves no corpse, mol C: 1 mg of carbon (design).
const LEAST_C: f64 = 1.0e-3 / 12.0;
/// What its own enzymes set free in a day at 25 degrees, share (assumption).
const OWN_PER_DAY: f64 = 0.05;
/// The bacteria on a body when it dies, a share of its carbon: 4e5 cells per g, so that by this growth they are 1e7
/// to 1e8 after a day at 25 degrees, as on stored fish (fao.org/4/v7180e; 30 fg C a cell and 0.11 g C per g
/// wet are assumptions).
const GERMS_FIRST: f64 = 1.0e-7;
/// What they take of it in a day at 25 degrees with all the oxygen they want, mol C per mol C: as the tank's own
/// (`microbe.kin.aerobic_het.vmax`), and the share of it they build themselves of, as those do (479 kJ
/// from a mol burnt, 432 to build one).
const GERMS_TAKE: f64 = 10.0;
const GERMS_BUILD: f64 = 0.5;
/// What they burn of themselves in a day at 25 degrees, share (`microbe.maint`, 4.5 kJ per mol C an hour).
const GERMS_UPKEEP: f64 = 0.225;
/// The most that find room, mol C on a body of a mol C; on others by its surface, the two thirds power of its
/// carbon. 2 % of the carbon of a fish of 5 cm: a film of 0.1 mm at 50 kg of dry matter per m³ on its 13 cm²
/// is 1.7 % (assumptions). What grows beyond is shed.
const GERMS_MOST: f64 = 4.8e-3;
const Q10: f64 = 2.5;
/// Without oxygen bacteria rot it at this share of their speed, and at so much oxygen half way to the
/// full one, mol O2 per m³ (assumptions).
const AIRLESS: f64 = 0.3;
const O2_HALF: f64 = 0.02;
/// The share that leaves dissolved into the open water; the rest crumbles onto what lies under it. Half of
/// the dissolved nitrogen is ammonia, and all of the dissolved phosphorus is phosphate (assumptions: of a
/// lamprey the phosphorus came out within one week, the nitrogen within three).
const DISSOLVED: f64 = 0.7;
const AS_AMMONIA: f64 = 0.5;
/// Less of its first tissue than this is none: bare.
const BARE: f64 = 0.01;
/// How long half of it lasts, days (assumptions: bones months; of crab shells most is gone within two
/// years, digitalcommons.oberlin.edu/faculty_schol/3411; snail shells years).
const BONE_HALF_DAYS: f64 = 120.0;
const CRAB_SHELL_HALF_DAYS: f64 = 180.0;
const SNAIL_SHELL_HALF_DAYS: f64 = 1095.0;
/// A share of shells that dissolves in a day for every unit of saturation below 1 (format 22).
const ACID_PER_DAY: f64 = 0.02;
/// Shell of less than this is sand, mol: 0.5 mg, and bone, mol apatite: 0.5 mg; it dissolves at once.
const GRAIN_MOL: f64 = 5.0e-6;
const SPLINTER_MOL: f64 = 1.0e-6;

/// The body of a dead forager. Format 33.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corpse {
    /// The id the animal had.
    pub id: u64,
    pub species: u16,
    /// Where it lies, fine cells; `face`: on the rock's front face, in the hole it died in.
    pub layer: Layer3,
    pub face: bool,
    pub x: f32,
    pub y: f32,
    /// How far it lies to either side, environment cells.
    pub half: u8,
    /// The surface slots under it, none on a coral or the bare glass.
    pub slots: Vec<u32>,
    pub age_s: f64,
    /// Carbon, nitrogen and phosphorus of its soft tissue, mol, and the carbon it died with.
    pub tissue: [f64; 3],
    pub first_c: f64,
    /// The bacteria on it, mol C.
    pub germs: f64,
    /// Bone, mol apatite, and shell, mol CaCO3.
    pub bone_mol: f64,
    pub shell_mol: f64,
}

/// The elements of `mol` of bone: apatite, Ca5(PO4)3OH (hydrogen is not counted).
pub fn bone_elements(mol: f64) -> Elements {
    if mol == 0.0 { Elements::default() } else { Elements { ca: 5.0 * mol, p: 3.0 * mol, o: 13.0 * mol, ..Elements::default() } }
}

impl Corpse {
    pub fn elements(&self) -> Elements {
        let mut e = food_elements(self.tissue);
        e.add(food_elements(tissue_of(self.germs)));
        e.add(bone_elements(self.bone_mol));
        e.add(shell_elements(self.shell_mol));
        e
    }

    /// The share of its soft tissue that is left.
    pub fn left(&self) -> f64 {
        if self.first_c > 0.0 { self.tissue[0] / self.first_c } else { 0.0 }
    }

    /// Names a number of it that is none.
    pub fn check(&self) -> Result<(), String> {
        let amounts = [self.age_s, self.first_c, self.germs, self.bone_mol, self.shell_mol];
        let sound = amounts.iter().chain(&self.tissue).all(|v| v.is_finite() && *v >= -1e-15) && self.x.is_finite() && self.y.is_finite();
        if sound { Ok(()) } else { Err(format!("the corpse of animal {} has a number that is no quantity", self.id)) }
    }
}

/// How long a body of `c` mol structural carbon is, mm (a snail by the 25 mm of a grown one).
fn length_mm(def: &AnimalDef, c: f64) -> f64 {
    if def.gramma.is_some() {
        crate::animal::gramma::length_mm(def, c)
    } else if def.crab.is_some() {
        crate::animal::crab::girth(def, c).0
    } else {
        25.0 * (c / def.body.c_adult).max(0.0).cbrt()
    }
}

/// The hole the forager `f` hides in.
fn hole_of(f: &Forager) -> Option<u32> {
    let crab = f.crab.as_ref().filter(|c| c.hidden).and_then(|c| c.home);
    let fish = f.fish.as_ref().filter(|c| c.hidden).and_then(|c| c.home);
    let slug = f.slug.as_ref().filter(|c| c.hidden).and_then(|c| c.home);
    crab.or(fish).or(slug)
}

/// Where a body let go at `a` comes to rest: its layer and its fine row. One on the glass or on the
/// rock's face drops through the front layer.
fn falls_to(w: &World, a: &Animal) -> (Layer3, f32) {
    let layer = if a.on_glass || a.on_face { Layer3::Front } else { a.layer };
    let (x, mut y) = (a.x.max(0.0) as usize, a.y.max(0.0) as usize);
    while matches!(where_is(w, layer, x, y + 1), Spot::Water | Spot::Surface { .. }) {
        y += 1;
    }
    (layer, y as f32 + 0.5)
}

/// The slots under `c` as the tank stands now.
fn slots_under(w: &World, c: &Corpse) -> Vec<u32> {
    let (x, y) = (c.x.max(0.0) as i64, c.y.max(0.0) as i64);
    let half = i64::from(c.half);
    let mut slots = Vec::new();
    for dx in -half..=half {
        let at = x + dx * FINE as i64;
        let found = [0, 1, 2, 3, -1, -2, -3].into_iter().find_map(|dy| {
            let (fx, fy) = (usize::try_from(at).ok()?, usize::try_from(y + dy).ok()?);
            match if c.face { face_spot(w, fx, fy) } else { where_is(w, c.layer, fx, fy) } {
                Spot::Surface { slot } => u32::try_from(slot).ok(), // (`usize::MAX`, the bare side pane, is none)
                _ => None,
            }
        });
        slots.extend(found.filter(|s| !slots.contains(s)));
    }
    slots
}

impl World {
    /// The forager `f` has died with `dead_c` mol of body and reserve: with a brooding crab's eggs and the
    /// food in its gut it lies down.
    pub(crate) fn die(&mut self, cache: &Cache, f: &mut Forager, dead_c: f64) {
        let eggs = f.crab.as_mut().and_then(|c| c.brood.take()).map_or(0.0, |b| b.carbon());
        let mut tissue = tissue_of(dead_c + eggs);
        for (have, v) in tissue.iter_mut().zip(f.gut()) {
            *have += v;
        }
        self.lay_down(cache, f, tissue);
    }

    /// The forager `id` dies now; whether there was one (for tests and checks).
    pub fn kill(&mut self, id: u64) -> bool {
        let Some(k) = self.animals.foragers.iter().position(|f| f.a.id == id) else { return false };
        let mut f = self.animals.foragers.remove(k);
        let caught = f.crab.as_mut().map_or(0.0, |c| std::mem::take(&mut c.gut_c));
        let cache = self.build_cache();
        let dead_c = f.a.carbon() + caught;
        self.die(&cache, &mut f, dead_c);
        true
    }

    /// The dead forager `f`, whose body, reserve and all it carried are `tissue`, lies down where it died:
    /// in its hole if it hid in one, else on what is below. One too small for a corpse crumbles there.
    pub(crate) fn lay_down(&mut self, cache: &Cache, f: &Forager, tissue: [f64; 3]) {
        let Some(def) = self.animals.defs.get(f.a.species as usize) else { return };
        let half = (length_mm(def, f.a.c) / 2.0 / (FINE as f64 * FINE_M * 1000.0)).round().clamp(0.0, 20.0) as u8;
        let site = hole_of(f).and_then(|slot| crate::animal::crab::shelter(cache, slot)?.cells.first().copied());
        let (face, layer, x, y) = match site {
            Some((x, y)) => (true, Layer3::Rock, f32::from(x) + 0.5, f32::from(y) + 0.5),
            None => {
                let (layer, y) = falls_to(self, &f.a);
                (false, layer, f.a.x, y)
            }
        };
        let mut c = Corpse {
            id: f.a.id,
            species: f.a.species,
            layer,
            face,
            x,
            y,
            half,
            slots: Vec::new(),
            age_s: 0.0,
            tissue,
            first_c: tissue[0],
            germs: 0.0,
            bone_mol: f.bone_mol,
            shell_mol: f.shell_mol,
        };
        c.slots = slots_under(self, &c);
        if tissue[0] < LEAST_C {
            self.crumble(&c.slots, tissue);
            c.tissue = [0.0; 3];
        } else {
            // (they were on it in life, too, where they are not counted)
            c.germs = GERMS_FIRST * tissue[0];
            for (have, v) in c.tissue.iter_mut().zip(tissue_of(c.germs)) {
                *have -= v;
            }
        }
        self.animals.corpses.push(c);
        self.strip_bare();
    }

    /// `amount` of carbon, nitrogen and phosphorus becomes particles on `slots`, or in the open water with
    /// none.
    fn crumble(&mut self, slots: &[u32], amount: [f64; 3]) {
        for (f, v) in PARTICLES.into_iter().zip(amount) {
            if slots.is_empty() {
                self.pool[f as usize] += v;
            }
            for &s in slots {
                self.pore.f[f as usize][s as usize] += v / slots.len() as f64;
            }
        }
    }

    /// What is bare of tissue: a snail's or a crab's is an empty shell from now on, a fish's its bones,
    /// one without hard parts is gone.
    fn strip_bare(&mut self) {
        let mut all = std::mem::take(&mut self.animals.corpses);
        all.retain_mut(|c| {
            if c.tissue[0] > BARE * c.first_c && c.tissue[0] > 0.0 {
                return true;
            }
            self.crumble(&c.slots, std::mem::take(&mut c.tissue));
            self.crumble(&c.slots, tissue_of(std::mem::take(&mut c.germs)));
            if c.shell_mol > 0.0 {
                let shell_mol = std::mem::take(&mut c.shell_mol);
                self.animals.shells.push(EmptyShell { species: c.species, layer: c.layer, x: c.x, y: c.y, shell_mol });
            }
            c.bone_mol > 0.0
        });
        self.animals.corpses = all;
    }

    /// The corpses' share of a coral step: each finds what lies under it, rots and is bare in the end;
    /// bare bones and empty shells wear away.
    pub(crate) fn corpses_turn(&mut self, cache: &Cache) {
        let dt_d = COR_EVERY as f64 * DT_S / 86_400.0;
        if !self.animals.corpses.is_empty() {
            let mut all = std::mem::take(&mut self.animals.corpses);
            for c in &mut all {
                c.age_s += dt_d * 86_400.0;
                c.slots = slots_under(self, c);
                if c.tissue[0] > 0.0 {
                    self.rot(cache, c, dt_d);
                }
            }
            self.animals.corpses = all;
            self.strip_bare();
        }
        self.wear_away(cache.vol.pool_m3, dt_d);
    }

    /// The bacteria that eat dead matter on `slots`, mol C per m³ of the films' water, and the oxygen in
    /// their pore water, mol per m³; of the open water with no slots.
    pub(crate) fn rotters(&self, cache: &Cache, slots: &[u32]) -> (f64, f64) {
        let eaters = || self.reg.strains.iter().filter(|s| s.has(Ability::AerobicHet) || s.has(Ability::Denit));
        if slots.is_empty() {
            let m3 = cache.vol.pool_m3;
            return (eaters().map(|s| s.pool_c.max(0.0)).sum::<f64>() / m3, self.pool[Field::O2 as usize].max(0.0) / m3);
        }
        let at = |v: &[f64]| slots.iter().filter_map(|&s| v.get(s as usize)).map(|v| v.max(0.0)).sum::<f64>();
        let c: f64 = eaters().map(|s| at(&s.pore_c)).sum();
        (c / at(&cache.vol.crowd_m3).max(1e-12), at(&self.pore.f[Field::O2 as usize]) / at(&cache.vol.pore_water_m3).max(1e-12))
    }

    /// `rotters` for who looks at the tank from outside.
    pub fn bacteria_and_oxygen(&self, slots: &[u32]) -> (f64, f64) {
        self.rotters(&self.build_cache(), slots)
    }

    /// `dt_d` days of the decay of `c`: what its own enzymes set free, and what the bacteria on it eat.
    fn rot(&mut self, cache: &Cache, c: &mut Corpse, dt_d: f64) {
        let days = dt_d * Q10.powf((self.temp_c - 25.0) / 10.0);
        let free = c.tissue.map(|v| v * (1.0 - (-OWN_PER_DAY * days).exp()));
        for (have, v) in c.tissue.iter_mut().zip(free) {
            *have -= v;
        }
        self.dissolve(free.map(|v| v * DISSOLVED));
        self.crumble(&c.slots, free.map(|v| v * (1.0 - DISSOLVED)));

        let (_, o2) = self.rotters(cache, &c.slots);
        let aired = o2 / (o2 + O2_HALF);
        let share = (c.germs * GERMS_TAKE * (AIRLESS + (1.0 - AIRLESS) * aired) * days / c.tissue[0]).min(0.5);
        let ate = c.tissue.map(|v| v * share);
        for (have, v) in c.tissue.iter_mut().zip(ate) {
            *have -= v;
        }
        let built = GERMS_BUILD * ate[0];
        let mut rest = ate;
        for (v, b) in rest.iter_mut().zip(tissue_of(built)) {
            *v -= b;
        }
        // what they do not build of they burn, as far as there is oxygen; else it leaves half broken down
        self.burn(rest.map(|v| v * aired));
        self.dissolve(rest.map(|v| v * (1.0 - aired)));
        let upkeep = (c.germs * GERMS_UPKEEP * days * aired).min(c.germs);
        self.burn(tissue_of(upkeep));
        c.germs += built - upkeep;
        let shed = (c.germs - GERMS_MOST * c.tissue[0].max(0.0).powf(2.0 / 3.0)).max(0.0);
        c.germs -= shed;
        self.crumble(&c.slots, tissue_of(shed));
    }

    /// `free` carbon, nitrogen and phosphorus goes into the open water dissolved.
    fn dissolve(&mut self, [c, n, p]: [f64; 3]) {
        self.pool[Field::DomLC as usize] += c;
        self.pool[Field::DomLN as usize] += n * (1.0 - AS_AMMONIA);
        self.pool[Field::Tan as usize] += n * AS_AMMONIA;
        self.pool[Field::Po4 as usize] += p;
        // (as where microbes set them free: ammonium brings alkalinity, phosphate takes it)
        self.pool[Field::Alk as usize] += n * AS_AMMONIA - p;
    }

    /// Bacteria breathe `c` away with the open water's oxygen and give off its nitrogen and phosphorus.
    fn burn(&mut self, [c, n, p]: [f64; 3]) {
        self.pool[Field::O2 as usize] -= c;
        self.pool[Field::Dic as usize] += c;
        self.pool[Field::Tan as usize] += n;
        self.pool[Field::Po4 as usize] += p;
        self.pool[Field::Alk as usize] += n - p;
        self.ledger.water_o += c;
    }

    /// `dt_d` days of the boring microbes on bare bones and empty shells, which water short of carbonate
    /// helps; what they dissolve goes back into the open water.
    fn wear_away(&mut self, pool_m3: f64, dt_d: f64) {
        let bare = self.animals.corpses.iter().any(|c| c.tissue[0] <= 0.0);
        if pool_m3.is_nan() || pool_m3 <= 0.0 || (self.animals.shells.is_empty() && !bare) {
            return;
        }
        let ph = &self.params.physics;
        let [dic, alk, ca] = [Field::Dic, Field::Alk, Field::Ca].map(|f| self.pool[f as usize] / pool_m3);
        let omega = crate::carbonate::solve(dic, alk, ca, self.temp_c, ph.salinity, ph.rho_sw).omega_arag;
        let acid = if omega < 1.0 { (1.0 - omega) * ACID_PER_DAY } else { 0.0 };
        let share = |half_days: f64| 1.0 - (-(std::f64::consts::LN_2 / half_days + acid) * dt_d).exp();
        let wear = |mol: &mut f64, half_days: f64, least: f64| {
            let gone = if *mol < least { *mol } else { *mol * share(half_days) };
            *mol -= gone;
            gone
        };
        let (mut shell, mut bone) = (0.0, 0.0);
        let defs = &self.animals.defs;
        for s in &mut self.animals.shells {
            let crab = defs.get(s.species as usize).is_some_and(|d| d.crab.is_some());
            shell += wear(&mut s.shell_mol, if crab { CRAB_SHELL_HALF_DAYS } else { SNAIL_SHELL_HALF_DAYS }, GRAIN_MOL);
        }
        self.animals.shells.retain(|s| s.shell_mol > 0.0);
        for c in self.animals.corpses.iter_mut().filter(|c| c.tissue[0] <= 0.0) {
            bone += wear(&mut c.bone_mol, BONE_HALF_DAYS, SPLINTER_MOL);
        }
        self.animals.corpses.retain(|c| c.tissue[0] > 0.0 || c.bone_mol > 0.0);
        self.pool[Field::Ca as usize] += shell + 5.0 * bone;
        self.pool[Field::Dic as usize] += shell;
        self.pool[Field::Po4 as usize] += 3.0 * bone;
        self.pool[Field::Alk as usize] += 2.0 * shell + BONE_ALK * bone;
        self.ledger.water_o += shell + bone;
    }

    /// The bones of the fish `f` grow after its body, as far as the phosphate it gave off in this step,
    /// `given_po4`, and the water's calcium go.
    pub(crate) fn grow_bone(&mut self, f: &mut Forager, given_po4: f64) {
        let per_c = self.animals.defs.get(f.a.species as usize).map_or(0.0, |d| d.body.bone_mol_per_c);
        let most = (given_po4 / 3.0).min(self.pool[Field::Po4 as usize] / 6.0).min(self.pool[Field::Ca as usize] / 20.0);
        let made = (per_c * f.a.c - f.bone_mol).min(most).max(0.0);
        f.bone_mol += made;
        self.pool[Field::Ca as usize] -= 5.0 * made;
        self.pool[Field::Po4 as usize] -= 3.0 * made;
        self.pool[Field::Alk as usize] -= BONE_ALK * made;
        self.ledger.water_o -= made;
    }
}

/// Takes what an animal ate of `corpses` out of them.
pub(crate) fn eat_of(corpses: &mut [Corpse], ate: &[(u64, [f64; 3])]) {
    for (id, amount) in ate {
        if let Some(c) = corpses.iter_mut().find(|c| c.id == *id) {
            // its bacteria go along with it
            let germs = c.germs * amount[0] / (c.tissue[0] + c.germs);
            c.germs -= germs;
            for ((have, v), g) in c.tissue.iter_mut().zip(amount).zip(tissue_of(germs)) {
                *have = (*have - (v - g)).max(0.0);
            }
        }
    }
}

/// Alkalinity of a mol of apatite: ten charges of calcium, less one for each phosphate.
const BONE_ALK: f64 = 7.0;

/// The tissue of corpses in reach at `slot`, with the bacteria on it: whose, and [C, N, P], mol.
pub(crate) fn at_slot(w: &World, slot: usize) -> impl Iterator<Item = (u64, [f64; 3])> + '_ {
    let here = move |c: &&Corpse| c.tissue[0] > 0.0 && c.slots.iter().any(|&s| s as usize == slot);
    w.animals.corpses.iter().filter(here).map(|c| {
        let mut all = tissue_of(c.germs);
        for (v, t) in all.iter_mut().zip(c.tissue) {
            *v = (*v + t) / c.slots.len() as f64;
        }
        (c.id, all)
    })
}

/// The nearest corpse with tissue on it that an animal at `a` smells from `reach` fine cells.
pub(crate) fn smelt<'a>(w: &'a World, a: &Animal, reach: f32) -> Option<(&'a Corpse, f32)> {
    let far = |c: &Corpse| (c.x - a.x).hypot(c.y - a.y);
    let near = w.animals.corpses.iter().filter(|c| c.tissue[0] > 0.0 && !c.slots.is_empty()).map(|c| (c, far(c)));
    near.filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The tissue of `c` mol of biomass.
pub(crate) fn tissue_of(c: f64) -> [f64; 3] {
    [c, c * BIOMASS_N_PER_C, c * BIOMASS_P_PER_C]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animal::body::graze_heads;
    use crate::equipment::Command;
    use crate::testutil::small_world;

    fn species(w: &World, name: &str) -> u16 {
        w.animals.defs.iter().position(|d| d.name == name).unwrap() as u16
    }

    /// A small tank in which a forager of `name` with `c` mol of body died over the rock, and its books then.
    fn with_dead(name: &str, c: f64) -> (World, Elements) {
        let mut w = small_world(3);
        w.animals.foragers.clear();
        let (x, y) = w.rock_sites()[0];
        let sp = species(&w, name);
        let def = w.animals.defs[sp as usize].clone();
        let mut f = Forager::of(&def, sp, 900);
        (f.a.c, f.a.reserve, f.a.layer, f.a.x, f.a.y) = (c, 0.0, Layer3::Rock, x as f32 + 0.5, y as f32 - 1.5);
        (f.shell_mol, f.bone_mol) = (c * def.body.shell_mol_per_c, c * def.body.bone_mol_per_c);
        w.animals.foragers.push(f);
        let start = w.inventory();
        assert!(w.kill(900));
        (w, start)
    }

    #[test]
    fn a_dead_fish_lies_on_the_surface_below_and_the_books_close() {
        let (mut w, start) = with_dead("gramma", 1.4e-2);
        let c = &w.animals.corpses[0];
        assert!(matches!(where_is(&w, c.layer, c.x as usize, c.y as usize), Spot::Surface { .. }), "{c:?}");
        assert!(!c.slots.is_empty() && (c.tissue[0] + c.germs - 1.4e-2).abs() < 1e-15 && c.germs > 0.0 && c.bone_mol > 0.0);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        for _ in 0..12 {
            w.step();
        }
        let c = &w.animals.corpses[0];
        assert!(c.age_s > 0.0 && c.left() < 1.0 && c.check().is_ok());
        assert!(w.drift_since(start) < 1e-11, "{}", w.drift_since(start));
    }

    #[test]
    fn a_forager_that_dies_in_its_body_step_leaves_its_corpse_once() {
        let mut w = small_world(3);
        w.animals.foragers.clear();
        let (x, y) = w.rock_sites()[0];
        let sp = species(&w, "gramma");
        let mut def = w.animals.defs[sp as usize].clone();
        let mut f = Forager::of(&def, sp, 900);
        (f.a.reserve, f.a.x, f.a.y) = (1e-3, x as f32 + 0.5, y as f32 - 1.5);
        def.body.c_egg = 1.0; // less than half an egg is dead
        w.animals.defs[sp as usize] = def;
        w.animals.foragers.push(f);
        let start = w.inventory();
        for _ in 0..6 {
            w.step();
        }
        assert_eq!((w.animals.foragers.len(), w.animals.corpses.len()), (0, 1));
        assert!(w.drift_since(start) < 1e-11, "{}", w.drift_since(start));
    }

    #[test]
    fn one_that_hid_lies_in_its_hole() {
        let mut w = small_world(3);
        w.animals.foragers.clear();
        let cache = w.build_cache();
        let (slot, (x, y)) = crate::animal::crab::open_holes(&w).iter().find_map(|(h, s)| Some((h.slot, *s.cells.first()?))).unwrap();
        let sp = species(&w, "crab");
        let mut f = Forager::of(&w.animals.defs[sp as usize], sp, 900);
        let c = f.crab.as_mut().unwrap();
        (c.home, c.hidden) = (Some(slot), true);
        (f.a.x, f.a.y) = (f32::from(x) + 3.0, f32::from(y) + 3.0);
        w.lay_down(&cache, &f, tissue_of(f.a.c));
        let c = &w.animals.corpses[0];
        assert!(c.face && c.slots.contains(&slot), "{c:?}");
    }

    #[test]
    fn bacteria_multiply_on_it_and_rot_it_by_warmth_and_oxygen() {
        let (w, _) = with_dead("gramma", 1.4e-2);
        let cache = w.build_cache();
        // after `days` in quarter hours: what is left of it and its bacteria, as shares
        let after = |days: f64, o2: f64, temp_c: f64| {
            let mut w = w.clone();
            w.temp_c = temp_c;
            let mut c = w.animals.corpses.remove(0);
            for &s in &c.slots {
                w.pore.f[Field::O2 as usize][s as usize] = o2 * cache.vol.pore_water_m3[s as usize];
            }
            w.animals.corpses.push(c.clone());
            let start = w.inventory();
            for _ in 0..(days * 96.0) as usize {
                w.rot(&cache, &mut c, 1.0 / 96.0);
            }
            w.animals.corpses[0] = c.clone();
            assert!(c.check().is_ok() && w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
            (c.left(), c.germs / 1.4e-2)
        };
        let (one, three, five) = (after(1.0, 0.2, 25.0), after(3.0, 0.2, 25.0), after(5.0, 0.2, 25.0));
        // (1e7 to 1e8 cells per g after a day are 2.7e-6 to 2.7e-5 of its carbon)
        assert!((2.7e-6..2.7e-5).contains(&one.1), "{one:?}");
        assert!((one.0 - (-0.05f64).exp()).abs() < 1e-3, "the first day only its own enzymes: {one:?}");
        assert!(three.1 > 5e-3 && three.1 < 0.02 && (0.15..0.25).contains(&(1.0 - (five.0 / three.0).sqrt())), "{three:?} {five:?}");
        assert!(after(3.0, 0.0, 25.0).0 > three.0 && after(3.0, 0.2, 20.0).0 > three.0);
    }

    #[test]
    fn what_eats_the_dead_takes_it_and_others_leave_it() {
        let (mut w, _) = with_dead("gramma", 1.4e-2);
        let cache = w.build_cache();
        let slot = w.animals.corpses[0].slots[0] as usize;
        for (name, eats) in [("elasmopus", true), ("capitella", true), ("tisbe", true), ("crab", true), ("trochus", false)] {
            let def = &w.animals.defs[species(&w, name) as usize];
            let ate = graze_heads(&w, &cache, def, slot, 1.0, 60.0, 1.0, 0.5);
            assert_eq!(!ate.corpses.is_empty(), eats, "{name}");
        }
        let def = w.animals.defs[species(&w, "elasmopus") as usize].clone();
        let ate = graze_heads(&w, &cache, &def, slot, 1.0, 60.0, 50.0, 0.5);
        let eaten = ate.corpses[0].1[0];
        eat_of(&mut w.animals.corpses, &ate.corpses);
        assert!(eaten > 0.0 && (w.animals.corpses[0].tissue[0] + w.animals.corpses[0].germs - (1.4e-2 - eaten)).abs() < 1e-15);
        // amphipods hidden beside it in whole steps
        let mut p = crate::animal::pool::Pool::new(species(&w, "elasmopus"), slot as u32, crate::animal::Forager::of(&def, 3, 1).a.dials);
        (p.adult.n, p.adult.c, p.adult.reserve) = (40.0, 40.0 * def.body.c_adult, 4.0 * def.body.c_adult);
        w.animals.pools.push(p);
        // and one of the swarm on top of it
        let c = w.animals.corpses[0].clone();
        let mut a = crate::animal::tests::animal(902, c.x, c.y);
        (a.species, a.layer, a.on_surface, a.c) = (species(&w, "elasmopus"), c.layer, true, def.body.c_adult);
        w.animals.list.push(a);
        let start = w.inventory();
        for _ in 0..12 {
            w.step();
        }
        assert!(w.drift_since(start) < 1e-11, "{}", w.drift_since(start));
    }

    #[test]
    fn a_grazing_crab_smells_a_corpse_and_goes_to_eat() {
        use crate::animal::crab::{CIN_FOOD_HERE, crab_decide, sense_crab};
        use crate::animal::crab_net::Opt;
        use crate::config::DT_S;
        let (mut w, _) = with_dead("gramma", 1.4e-2);
        let c = w.animals.corpses[0].clone();
        let sp = species(&w, "crab");
        let def = w.animals.defs[sp as usize].clone();
        let sites = w.rock_sites();
        let &(x, y) = sites.iter().find(|s| (15.0..40.0).contains(&(s.0 as f32 - c.x).hypot(s.1 as f32 - c.y))).unwrap();
        let mut f = Forager::of(&def, sp, 901);
        (f.a.layer, f.a.x, f.a.y, f.a.on_surface) = (Layer3::Rock, x as f32 + 0.5, y as f32 + 0.5, true);
        let cache = w.build_cache();
        let smell = sense_crab(&w, &cache, &def, &f)[CIN_FOOD_HERE];
        let gone = std::mem::take(&mut w.animals.corpses);
        assert!(smell > 0.5 && smell > sense_crab(&w, &cache, &def, &f)[CIN_FOOD_HERE]);
        w.animals.corpses = gone;
        let at = |f: &Forager| matches!(crate::animal::senses::spot_of_animal(&w, &f.a), Spot::Surface { slot } if c.slots.contains(&(slot as u32)));
        let there = (0..120).any(|_| {
            f.crab.as_mut().unwrap().opt = Opt::Graze;
            let o = crab_decide(&w, &cache, &def, &mut f, 0.0);
            crate::animal::crawl::move_forager(&w, &mut f, &o, DT_S);
            at(&f)
        });
        assert!(there, "it came to {}, {}; the corpse lies at {}, {}", f.a.x, f.a.y, c.x, c.y);
        assert!(!crate::animal::body::intake(&w, &cache, &def, &f.a, 1.0, 60.0).corpses.is_empty());
    }

    #[test]
    fn bare_they_leave_shells_bones_or_nothing() {
        for (name, shells, corpses) in [("trochus", 1, 0), ("crab", 1, 0), ("gramma", 0, 1), ("berghia", 0, 0)] {
            let (mut w, _) = with_dead(name, 6e-4);
            (w.animals.corpses[0].tissue, w.animals.corpses[0].germs) = ([0.0; 3], 0.0);
            let start = w.inventory();
            w.strip_bare();
            assert_eq!((w.animals.shells.len(), w.animals.corpses.len()), (shells, corpses), "{name}");
            assert!(w.drift_since(start) < 1e-12);
        }
        // and one too small for a corpse is crumbs at once
        let (w, start) = with_dead("berghia", 1e-5);
        assert!(w.animals.corpses.is_empty() && w.drift_since(start) < 1e-12);
    }

    #[test]
    fn bones_and_shells_wear_away_by_halves() {
        let (mut w, _) = with_dead("gramma", 1.4e-2);
        (w.animals.corpses[0].tissue, w.animals.corpses[0].germs) = ([0.0; 3], 0.0);
        let shell = |sp| EmptyShell { species: sp, layer: Layer3::Rock, x: 1.0, y: 1.0, shell_mol: 0.01 };
        w.animals.shells = vec![shell(species(&w, "crab")), shell(species(&w, "trochus"))];
        let (start, bone) = (w.inventory(), w.animals.corpses[0].bone_mol);
        w.wear_away(w.volumes().pool_m3, 120.0);
        let left = (w.animals.corpses[0].bone_mol / bone, w.animals.shells[0].shell_mol / 0.01, w.animals.shells[1].shell_mol / 0.01);
        assert!((left.0 - 0.5).abs() < 1e-9 && (left.1 - 0.5f64.powf(120.0 / 180.0)).abs() < 1e-9 && left.2 > 0.92, "{left:?}");
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
        w.wear_away(w.volumes().pool_m3, 1e5);
        w.wear_away(w.volumes().pool_m3, 1.0);
        assert!(w.animals.corpses.is_empty() && w.animals.shells.is_empty() && w.drift_since(start) < 1e-12);
    }

    #[test]
    fn a_fish_s_bones_grow_with_it() {
        let mut w = small_world(3);
        let sp = species(&w, "gramma");
        let def = w.animals.defs[sp as usize].clone();
        let mut f = Forager::of(&def, sp, 900);
        let want = f.bone_mol;
        f.bone_mol = want - 1e-9;
        w.pool[Field::Po4 as usize] += 1e-6;
        w.grow_bone(&mut f, 3e-10);
        assert!((f.bone_mol - (want - 9e-10)).abs() < 1e-15, "no more than its phosphate gives");
        let start = { w.animals.foragers.push(f); w.inventory() };
        let mut f = w.animals.foragers.pop().unwrap();
        w.grow_bone(&mut f, 1e-6);
        assert!((f.bone_mol - want).abs() < 1e-15);
        w.animals.foragers.push(f);
        assert!(w.drift_since(start) < 1e-12, "{}", w.drift_since(start));
    }

    #[test]
    fn the_keeper_takes_a_corpse_out() {
        let (mut w, start) = with_dead("gramma", 1.4e-2);
        w.apply(Command::RemoveAnimal { id: 900 }).unwrap();
        assert!(w.animals.corpses.is_empty() && w.drift_since(start) < 1e-12);
        assert!(w.apply(Command::RemoveAnimal { id: 900 }).is_err());
    }

    #[test]
    fn a_corpse_is_saved() {
        let (w, _) = with_dead("gramma", 1.4e-2);
        let back = World::from_bytes(&w.to_bytes()).unwrap();
        assert!(back.animals == w.animals && back.animals.corpses.len() == 1);
    }
}
