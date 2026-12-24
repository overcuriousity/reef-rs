//! The rubble crab (design `2026-12-19-stage3-patch5-crab-design.md`): what it is doing, what it
//! senses, its reflexes and what its body does for each choice its network (`crab_net`) makes.

use serde::{Deserialize, Serialize};

use crate::animal::brain::*;
use crate::animal::crab_net::{self, Genome, Mind, N_CIN, Opt, Weights};
use crate::animal::senses::{fine_cell, sense_forager};
use crate::animal::species::{AnimalDef, CrabDef};
use crate::animal::{Animal, Forager, Layer3};
use crate::config::{FINE, Layer};
use crate::coral::species::CORAL_SCENT_LEN;
use crate::coral::{CoralCell, FREE};
use crate::world::{Cache, PoolSite, World};

/// A crab beyond a forager's body. Format 28.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrabState {
    /// What it inherited and passes on.
    pub genome: Genome,
    /// What it learned.
    pub mind: Mind,
    /// What it is doing, for how long, s.
    pub opt: Opt,
    pub opt_s: f64,
    /// The surface slot of its shelter.
    pub home: Option<u32>,
    /// In its shelter: out of sight.
    pub hidden: bool,
    /// Prey and coral tissue swallowed and not yet digested, mol C of biomass.
    pub gut_c: f64,
    /// The coral it has touched and will bite.
    pub bite: Option<Bite>,
    /// Time since its last moult and time its new shell stays soft, s (plan 5b; 0 until then).
    pub moult_s: f64,
    pub soft_s: f64,
    /// A female that would mate, and the broods her stored sperm still lasts for (plan 5b).
    pub receptive: bool,
    pub broods_left: u8,
    /// Reward since the tank day began, and over the whole day before, upkeep days.
    pub reward_today: f64,
    pub reward_yesterday: f64,
    /// Whether it learns; off only in the comparison crabs of the 30-day check.
    pub learning: bool,
}

/// A bite to come: a colony's fine cell and the time left, s.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bite {
    pub colony: u32,
    pub x: u16,
    pub y: u16,
    pub in_s: f64,
}

impl CrabState {
    /// A crab with the network `genome`, nothing learned, looking for a shelter.
    pub fn new(genome: Genome) -> CrabState {
        CrabState {
            mind: Mind::new(&genome),
            genome,
            opt: Opt::Shelter,
            opt_s: 0.0,
            home: None,
            hidden: false,
            gut_c: 0.0,
            bite: None,
            moult_s: 0.0,
            soft_s: 0.0,
            receptive: false,
            broods_left: 0,
            reward_today: 0.0,
            reward_yesterday: 0.0,
            learning: true,
        }
    }

    /// Checks its numbers; names the first fault.
    pub fn check(&self) -> Result<(), String> {
        crab_net::check(&self.genome, &self.mind)?;
        for (what, v) in [
            ("time at its choice", self.opt_s),
            ("gut", self.gut_c),
            ("time since its moult", self.moult_s),
            ("time its shell stays soft", self.soft_s),
            ("time to its bite", self.bite.map_or(0.0, |b| b.in_s.max(0.0))),
        ] {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("a crab's {what} is {v}"));
            }
        }
        if !self.reward_today.is_finite() || !self.reward_yesterday.is_finite() {
            return Err("a crab's reward of the day is not a number".into());
        }
        Ok(())
    }
}

/// The network the first crabs start with, fitted to the behaviour of rubble crabs, and the
/// learning numbers of their species file.
pub fn starting_genome(def: &CrabDef) -> Genome {
    static START: std::sync::OnceLock<Weights> = std::sync::OnceLock::new();
    let start = START.get_or_init(|| {
        postcard::from_bytes(include_bytes!("../../animals/crab/stock.bin")).expect("animals/crab/stock.bin is a network")
    });
    Genome { start: start.clone(), learn: def.seed }
}

/// What the network reads, in this order; each from -1 to 1. An open-ended sense `v` (light,
/// taste, current) is read as `v / (1 + v)`.
pub const CIN_LIGHT: usize = 0;
/// The hour, as a clock hand's sine and cosine.
pub const CIN_CLOCK_SIN: usize = 1;
pub const CIN_CLOCK_COS: usize = 2;
/// Reserve as a share of the most it can hold.
pub const CIN_RESERVE: usize = 3;
/// Time since its last meal, days, 1 at most.
pub const CIN_SINCE_MEAL: usize = 4;
pub const CIN_HARM: usize = 5;
pub const CIN_O2_STRESS: usize = 6;
pub const CIN_TAN_STRESS: usize = 7;
pub const CIN_HIDDEN: usize = 8;
/// The way to its shelter, in hundreds of fine cells, 1 at most and with none.
pub const CIN_HOME_DISTANCE: usize = 9;
pub const CIN_FOOD_HERE: usize = 10;
pub const CIN_TASTE_GRADIENT: usize = 11;
/// Prey within twice its reach, in fives, 1 at most.
pub const CIN_PREY: usize = 12;
/// A coral in reach, how far its polyps are out, and its species' scent.
pub const CIN_CORAL: usize = 13;
pub const CIN_CORAL_EXT: usize = 14;
pub const CIN_CORAL_SCENT: usize = 15;
/// A receptive mate near, a soft shell, a brood (0 until plan 5b).
pub const CIN_MATE: usize = 18;
pub const CIN_SOFT: usize = 19;
pub const CIN_BROOD: usize = 20;
pub const CIN_ON_GLASS: usize = 21;
pub const CIN_BLOCKED: usize = 22;
pub const CIN_CURRENT: usize = 23;
pub const CIN_ADULT: usize = 24;
pub const CIN_ONE: usize = 25;
/// One entry per option (`Opt::ALL`): 1 for the one it is doing.
pub const CIN_DOING: usize = 26;

/// The coral cell nearest to a crab within its reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CoralNear {
    pub colony: u32,
    pub x: u16,
    pub y: u16,
    pub ext: f32,
    pub scent: [f32; CORAL_SCENT_LEN],
}

/// What a crab finds about it: a forager's senses, its nearest prey as a way in fine cells and
/// how many there are, and the coral in reach.
pub(crate) struct Around {
    pub s: [f32; S_IN],
    pub prey: Option<(f32, f32)>,
    pub prey_n: u32,
    pub coral: Option<CoralNear>,
}

impl Around {
    /// What the crab `f` finds about it.
    pub(crate) fn look(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> Around {
        let reach = def.crab.as_ref().map_or(0.0, |c| c.strike_reach_fine);
        let mut prey_n = 0;
        let mut nearest: Option<(f32, f32, f32)> = None;
        for a in w.animals.list.iter().chain(w.animals.foragers.iter().map(|f| &f.a)) {
            let (dx, dy) = (a.x - f.a.x, a.y - f.a.y);
            let d2 = dx * dx + dy * dy;
            if d2 <= (2.0 * reach).powi(2) && is_prey(w, def, &f.a, a) {
                prey_n += 1;
                if nearest.is_none_or(|n| d2 < n.0) {
                    nearest = Some((d2, dx, dy));
                }
            }
        }
        Around {
            s: sense_forager(w, cache, def, f),
            prey: nearest.map(|(_, dx, dy)| (dx, dy)),
            prey_n,
            coral: coral_near(w, &f.a, reach),
        }
    }

    /// What the crab's network reads of it (`CIN_*`).
    pub(crate) fn inputs(&self, w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> [f32; N_CIN] {
        let s = &self.s;
        let squash = |v: f32| v.max(0.0) / (1.0 + v.max(0.0));
        let mut x = [0.0f32; N_CIN];
        x[CIN_LIGHT] = squash(s[SIN_LIGHT]);
        let hour = f64::from(w.clock.second_of_day(w.step)) / 86_400.0 * std::f64::consts::TAU;
        (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS]) = (hour.sin() as f32, hour.cos() as f32);
        x[CIN_RESERVE] = s[SIN_RESERVE];
        x[CIN_SINCE_MEAL] = (f.a.since_meal_s / 86_400.0) as f32;
        x[CIN_HARM] = s[SIN_HARM];
        x[CIN_O2_STRESS] = s[SIN_O2_STRESS];
        x[CIN_TAN_STRESS] = s[SIN_TAN_STRESS];
        x[CIN_HOME_DISTANCE] = 1.0;
        if let Some(c) = &f.crab {
            x[CIN_HIDDEN] = f32::from(u8::from(c.hidden));
            if let Some((_, dx, dy)) = c.home.and_then(|slot| way_home(w, cache, slot, &f.a)) {
                x[CIN_HOME_DISTANCE] = (dx * dx + dy * dy).sqrt() / 100.0;
            }
            x[CIN_DOING + c.opt as usize] = 1.0;
        }
        x[CIN_FOOD_HERE] = squash(s[SIN_FOOD_HERE]);
        let (gx, gy) = (s[SIN_TASTE_RIGHT] - s[SIN_TASTE_LEFT], s[SIN_TASTE_DOWN] - s[SIN_TASTE_UP]);
        x[CIN_TASTE_GRADIENT] = squash((gx * gx + gy * gy).sqrt());
        x[CIN_PREY] = self.prey_n as f32 / 5.0;
        if let Some(c) = &self.coral {
            (x[CIN_CORAL], x[CIN_CORAL_EXT]) = (1.0, c.ext);
            x[CIN_CORAL_SCENT..CIN_CORAL_SCENT + CORAL_SCENT_LEN].copy_from_slice(&c.scent);
        }
        x[CIN_ON_GLASS] = s[SIN_ON_GLASS];
        x[CIN_BLOCKED] = s[SIN_BLOCKED];
        x[CIN_CURRENT] = squash(s[SIN_CURRENT]);
        x[CIN_ADULT] = f32::from(u8::from(f.a.stage as usize + 1 == def.stages.len()));
        x[CIN_ONE] = 1.0;
        x.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 })
    }
}

/// What the network of the crab `f` reads.
pub(crate) fn sense_crab(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> [f32; N_CIN] {
    Around::look(w, cache, def, f).inputs(w, cache, def, f)
}

/// Whether the crab `me` of species `def` would eat `a`, which must be in its layer.
fn is_prey(w: &World, def: &AnimalDef, me: &Animal, a: &Animal) -> bool {
    a.id != me.id
        && a.layer == me.layer
        && w.animals.defs.get(a.species as usize).is_some_and(|d| def.eats(&d.name, a.stage))
}

/// The nearest living coral cell within `reach` fine cells of `a` in its layer (an anemone is
/// none: nothing says the crab eats it), ties to the first.
fn coral_near(w: &World, a: &Animal, reach: f32) -> Option<CoralNear> {
    let layer = match a.layer {
        Layer3::Front => Layer::Front,
        Layer3::Rock => Layer::Rock,
        Layer3::Back => return None,
    };
    // most crabs are near none: the window about it is looked at before the colonies
    let occ = &w.corals.occ[layer as usize];
    let (fx, fy) = fine_cell(w, a.x, a.y);
    let r = reach.ceil() as usize;
    let any = (fy.saturating_sub(r)..=(fy + r).min(occ.h.saturating_sub(1)))
        .any(|y| (fx.saturating_sub(r)..=(fx + r).min(occ.w.saturating_sub(1))).any(|x| occ.get(x, y) != FREE));
    if !any {
        return None;
    }
    let far = |c: &CoralCell| (f32::from(c.x) + 0.5 - a.x).powi(2) + (f32::from(c.y) + 0.5 - a.y).powi(2);
    w.corals
        .colonies
        .iter()
        .filter(|c| c.alive && c.layer == layer && !w.corals.is_anemone(c))
        .flat_map(|c| c.cells.iter().filter(|k| k.host_c > 0.0).map(move |k| (far(k), c, k)))
        .filter(|(d2, ..)| *d2 <= reach * reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c, k)| CoralNear {
            colony: c.id,
            x: k.x,
            y: k.y,
            ext: k.ext,
            scent: w.corals.species.get(c.species as usize).map_or([0.0; CORAL_SCENT_LEN], |s| s.scent),
        })
}

/// Whether a slot is live rock (its outline or its face), not sand.
fn is_rock(w: &World, slot: u32) -> bool {
    let (slot, n) = (slot as usize, w.grid.n_slots());
    let (grid, at) = if slot < n { (&w.grid, slot) } else { (&w.front, slot - n) };
    let (x, y) = grid.cell_of(at);
    grid.kind(x, y) == crate::grid::CellKind::Rock
}

/// The shelter at `slot`, if an animal can still stand at it.
pub(crate) fn shelter(cache: &Cache, slot: u32) -> Option<&PoolSite> {
    let i = cache.pool_sites.binary_search_by_key(&slot, |s| s.slot).ok()?;
    Some(&cache.pool_sites[i]).filter(|s| !s.cells.is_empty())
}

/// The shelter at `slot` and the way from `a` to its nearest cell, fine cells (0 in it).
fn way_home<'a>(w: &World, cache: &'a Cache, slot: u32, a: &Animal) -> Option<(&'a PoolSite, f32, f32)> {
    let site = shelter(cache, slot)?;
    let (fx, fy) = fine_cell(w, a.x, a.y);
    let way = |&(x, y): &(u16, u16)| (f32::from(x) - fx as f32, f32::from(y) - fy as f32);
    let (dx, dy) = site.cells.iter().map(way).min_by(|a, b| (a.0 * a.0 + a.1 * a.1).total_cmp(&(b.0 * b.0 + b.1 * b.1)))?;
    Some((site, dx, dy))
}

/// The shelter nearest to the fine cell (fx, fy) of `layer`, at most `within` fine cells away:
/// a rock slot small animals can hide in (`World::pool_sites`) and its cell nearest to that
/// place; ties to the first slot.
pub(crate) fn nearest_shelter(
    w: &World,
    cache: &Cache,
    layer: Layer3,
    fx: usize,
    fy: usize,
    within: usize,
) -> Option<(u32, usize, usize)> {
    let mut best: Option<(usize, u32, usize, usize)> = None;
    for s in cache.pool_sites.iter().filter(|s| s.layer == layer) {
        for &(x, y) in &s.cells {
            let (x, y) = (x as usize, y as usize);
            let d2 = x.abs_diff(fx).pow(2) + y.abs_diff(fy).pow(2);
            if d2 <= within * within && best.is_none_or(|b| d2 < b.0) && is_rock(w, s.slot) {
                best = Some((d2, s.slot, x, y));
            }
        }
    }
    best.map(|(_, slot, x, y)| (slot, x, y))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::senses::tests::above_rock;
    use crate::animal::senses::{Spot, sense_rule, where_is};

    /// An adult crab on the rock's top, half its reserve filled; its id.
    pub(crate) fn settle_crab(w: &mut World) -> u64 {
        let ((fx, fy), _) = above_rock(w);
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        let def = w.animals.defs[5].clone();
        let mut f = Forager::of(&def, 5, id);
        (f.a.x, f.a.y) = (fx as f32 + 0.5, fy as f32 + 0.5);
        f.a.reserve = 0.5 * def.body.reserve_max * def.body.c_adult;
        w.animals.foragers.push(f);
        id
    }

    #[test]
    fn a_bought_crab_gets_its_network() {
        use crate::equipment::{BrainChoice, Command};
        let mut w = crate::testutil::small_world(7);
        let ((fx, fy), _) = above_rock(&w);
        w.apply(Command::AddAnimal {
            species: "crab".into(),
            brain: BrainChoice::Naive,
            layer: crate::animal::Layer3::Rock,
            glass: false,
            x: fx,
            y: fy,
        })
        .unwrap();
        let c = w.animals.foragers.last().unwrap().crab.as_ref().unwrap();
        assert_eq!(c.mind.now, c.genome.start);
        assert!(c.learning && c.home.is_none());
        w.animals.check().unwrap();
    }

    fn crab(w: &World, id: u64) -> &Forager {
        w.animals.foragers.iter().find(|f| f.a.id == id).unwrap()
    }

    fn senses(w: &World, id: u64) -> [f32; N_CIN] {
        let f = crab(w, id);
        sense_crab(w, &w.build_cache(), &w.animals.defs[5], f)
    }

    #[test]
    fn crab_senses_are_finite_and_bounded() {
        let mut w = crate::testutil::small_world_with_copepods(3);
        let id = settle_crab(&mut w);
        w.step();
        for noon in [0, 4320] {
            w.step = noon;
            w.step();
            let x = senses(&w, id);
            assert!(x.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{x:?}");
            assert_eq!((x[CIN_ONE], x[CIN_ADULT]), (1.0, 1.0));
            assert_eq!(x[CIN_DOING..], [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], "a new crab looks for a shelter");
        }
    }

    #[test]
    fn a_crab_s_clock_turns_with_the_day() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        let hand = |w: &World| {
            let x = senses(w, id);
            (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS])
        };
        let (s0, c0) = hand(&w);
        w.step += 2160;
        let (s1, c1) = hand(&w);
        // a quarter of a turn on
        assert!((s1 - c0).abs() < 1e-5 && (c1 + s0).abs() < 1e-5, "{s0} {c0} {s1} {c1}");
        assert!((s0 * s0 + c0 * c0 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn home_distance_is_one_without_a_home_and_nothing_in_it() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        assert_eq!(senses(&w, id)[CIN_HOME_DISTANCE], 1.0);
        let cache = w.build_cache();
        let f = crab(&w, id);
        let (fx, fy) = fine_cell(&w, f.a.x, f.a.y);
        let (slot, hx, hy) = nearest_shelter(&w, &cache, Layer3::Rock, fx, fy, 40).unwrap();
        assert_eq!((hx, hy), (fx, fy), "it stands on rock");
        w.animals.foragers[0].crab.as_mut().unwrap().home = Some(slot);
        assert_eq!(senses(&w, id)[CIN_HOME_DISTANCE], 0.0);
        w.animals.foragers[0].a.x += 10.0;
        assert!((senses(&w, id)[CIN_HOME_DISTANCE] - 0.1).abs() < 0.02);
    }

    #[test]
    fn a_shelter_is_rock_and_in_reach() {
        let w = crate::testutil::small_world(3);
        let cache = w.build_cache();
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        // over the sand at the far side the nearest is still rock
        let (slot, x, y) = nearest_shelter(&w, &cache, Layer3::Rock, fw - 1, fh / 2, fw).unwrap();
        assert!(is_rock(&w, slot));
        let d2 = (fw - 1).abs_diff(x).pow(2) + (fh / 2).abs_diff(y).pow(2);
        let within = (d2 as f64).sqrt().floor() as usize;
        if within > 0 {
            assert_eq!(nearest_shelter(&w, &cache, Layer3::Rock, fw - 1, fh / 2, within - 1), None);
        }
    }

    /// A free cell of the rock layer beside living coral that is no anemone, and that colony's
    /// species.
    pub(crate) fn beside_a_coral(w: &World) -> ((usize, usize), u16) {
        for c in w.corals.colonies.iter().filter(|c| c.layer == Layer::Rock && !w.corals.is_anemone(c)) {
            for k in c.cells.iter().filter(|k| k.host_c > 0.0) {
                for (x, y) in [(k.x as usize + 1, k.y as usize), (k.x as usize - 1, k.y as usize)] {
                    if matches!(where_is(w, Layer3::Rock, x, y), Spot::Water | Spot::Surface { .. }) {
                        return ((x, y), c.species);
                    }
                }
            }
        }
        panic!("no coral to stand beside")
    }

    #[test]
    fn a_crab_smells_which_coral_it_is_beside() {
        let mut w = crate::testutil::coral_world(3);
        w.corals.colonies.truncate(1);
        let id = settle_crab(&mut w);
        let ((x, y), species) = beside_a_coral(&w);
        (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y) = (x as f32 + 0.5, y as f32 + 0.5);
        for c in &mut w.corals.colonies[0].cells {
            c.ext = 0.7;
        }
        let s = senses(&w, id);
        assert_eq!((s[CIN_CORAL], s[CIN_CORAL_EXT]), (1.0, 0.7));
        assert_eq!(s[CIN_CORAL_SCENT..CIN_CORAL_SCENT + 3], w.corals.species[species as usize].scent);
        w.corals.colonies[0].alive = false;
        assert_eq!(senses(&w, id)[CIN_CORAL..CIN_MATE], [0.0; 5], "a dead coral has no scent");
    }

    #[test]
    fn a_crab_senses_its_prey_and_only_that() {
        let mut w = crate::testutil::small_world(3);
        w.animals.list.clear();
        let id = settle_crab(&mut w);
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        assert_eq!(senses(&w, id)[CIN_PREY], 0.0);
        w.animals.list.push(crate::animal::tests::animal(900, x + 3.0, y));
        assert!((senses(&w, id)[CIN_PREY] - 0.2).abs() < 1e-6, "a copepod");
        // a grown snail is too hard, a young one is not; another crab is no prey
        w.animals.foragers.push(crate::animal::tests::forager(901, x + 1.0, y));
        assert!((senses(&w, id)[CIN_PREY] - 0.2).abs() < 1e-6);
        w.animals.foragers[1].a.stage = 0;
        assert!((senses(&w, id)[CIN_PREY] - 0.4).abs() < 1e-6);
        w.animals.list[0].x = x + 9.0;
        assert!((senses(&w, id)[CIN_PREY] - 0.2).abs() < 1e-6, "out of its scent");
    }

    #[test]
    fn a_hidden_crab_frightens_no_copepod() {
        let mut w = crate::testutil::small_world(3);
        w.animals.list.clear();
        settle_crab(&mut w);
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        let me = crate::animal::tests::animal(900, x + 1.0, y);
        let fear = |w: &World| sense_rule(w, &w.build_cache(), &w.animals.defs[0], &me)[SIN_PREDATOR];
        assert_eq!(fear(&w), 1.0);
        w.animals.foragers[0].crab.as_mut().unwrap().hidden = true;
        assert_eq!(fear(&w), 0.0);
    }
}
