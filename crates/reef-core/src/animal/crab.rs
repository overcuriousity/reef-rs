//! The rubble crab (design `2026-12-19-stage3-patch5-crab-design.md`): what it is doing, what it
//! senses, its reflexes and what its body does for each choice its network (`crab_net`) makes.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::animal::body::{intake_scale, speed_scale};
use crate::animal::brain::*;
use crate::animal::crab_life;
use crate::animal::crab_net::{self, Genome, Learning, Mind, N_CIN, Opt, Weights};
use crate::animal::corpse;
use crate::animal::route::{self, Place, Side};
use crate::animal::senses::{fine_cell, sense_forager};
use crate::animal::species::{AnimalDef, CrabDef};
use crate::animal::{Animal, Forager, Layer3};
use crate::config::{DT_S, FINE_M, Layer};
use crate::coral::body::COR_EVERY;
use crate::coral::species::CORAL_SCENT_LEN;
use crate::coral::{CoralCell, FREE};
use crate::dynamics::Event;
use crate::rng::Rng;
use crate::rock_holes::RockHole;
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
    /// How long that has found nothing, s; whether it is finished; how far it walked since it
    /// chose, fine cells, and where it was last.
    pub lack_s: f64,
    pub done: bool,
    pub walked: f32,
    pub at: (f32, f32),
    /// Its harm a step ago.
    pub harm_before: f32,
    /// The surface slot of its shelter.
    pub home: Option<u32>,
    /// In its shelter: out of sight.
    pub hidden: bool,
    /// Prey and coral tissue swallowed and not yet digested, mol C of biomass.
    pub gut_c: f64,
    /// The coral it has touched and will bite.
    pub bite: Option<Bite>,
    /// The structural carbon its shell was made for, mol; it outgrows it only so far
    /// (`crab_life::growth_limit`).
    pub size_c: f64,
    /// Time since its last moult and time its new shell stays soft, s.
    pub moult_s: f64,
    pub soft_s: f64,
    /// A female that would mate.
    pub receptive: bool,
    /// The genome of the male whose sperm she carries, and the broods it still lasts for.
    pub sperm: Option<Box<Genome>>,
    pub broods_left: u8,
    /// The eggs under her abdomen.
    pub brood: Option<Brood>,
    /// Reward since the tank day began, and over the whole day before, upkeep days.
    pub reward_today: f64,
    pub reward_yesterday: f64,
    /// Whether it learns; off only in the comparison crabs of the 30-day check.
    pub learning: bool,
    /// Whether it chooses by the written behaviour (`seed_rule`) and not by its network: only
    /// in the recording its first network is fitted to (`crab_fit`).
    #[serde(skip)]
    pub(crate) written: bool,
}

/// The eggs a female carries: how many, the carbon of one, mol, the time to their hatching at
/// 25 degrees C, s, and their father's genome (he may be long gone).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brood {
    pub eggs: f64,
    pub c_each: f64,
    pub left_s: f64,
    pub father: Box<Genome>,
}

impl Brood {
    /// The eggs' carbon, mol C.
    pub fn carbon(&self) -> f64 {
        self.eggs * self.c_each
    }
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
    /// A crab of `size_c` structural carbon with the network `genome`, nothing learned, looking
    /// for a shelter.
    pub fn new(genome: Genome, size_c: f64) -> CrabState {
        CrabState {
            mind: Mind::new(&genome),
            genome,
            opt: Opt::Shelter,
            opt_s: 0.0,
            lack_s: 0.0,
            done: false,
            walked: 0.0,
            at: (0.0, 0.0),
            harm_before: 0.0,
            home: None,
            hidden: false,
            gut_c: 0.0,
            bite: None,
            size_c,
            moult_s: 0.0,
            soft_s: 0.0,
            receptive: false,
            sperm: None,
            broods_left: 0,
            brood: None,
            reward_today: 0.0,
            reward_yesterday: 0.0,
            learning: true,
            written: false,
        }
    }

    /// Checks its numbers, a crab of a species with `foods` foods; names the first fault.
    pub fn check(&self, foods: usize) -> Result<(), String> {
        crab_net::check(&self.genome, &self.mind, foods)?;
        let stored = self.sperm.iter().chain(self.brood.iter().map(|b| &b.father));
        for g in stored {
            crab_net::check_genome(g, foods)?;
        }
        let brood = |v: fn(&Brood) -> f64| self.brood.as_ref().map_or(0.0, v);
        // (a bite's time may be a step below 0 in the step it falls due)
        let bite_s = self.bite.map_or(0.0, |b| if b.in_s < 0.0 { 0.0 } else { b.in_s });
        for (what, v) in [
            ("shell's size", self.size_c),
            ("eggs", brood(|b| b.eggs)),
            ("carbon of an egg", brood(|b| b.c_each)),
            ("time to the hatch", brood(|b| b.left_s)),
            ("time at its choice", self.opt_s),
            ("time without finding", self.lack_s),
            ("walk", f64::from(self.walked)),
            ("gut", self.gut_c),
            ("time since its moult", self.moult_s),
            ("time its shell stays soft", self.soft_s),
            ("time to its bite", bite_s),
        ] {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("a crab's {what} is {v}"));
            }
        }
        let plain = [self.at.0, self.at.1, self.harm_before];
        if ![self.reward_today, self.reward_yesterday].iter().all(|v| v.is_finite()) || !plain.iter().all(|v| v.is_finite()) {
            return Err("a crab's reward of the day, place or harm is not a number".into());
        }
        Ok(())
    }
}

/// How long a crab has gone unfed, s, after it ate `ate_c`: the time that has run up, a day at
/// most, less the time its body lives on what it took in. It nibbles all day, in its shelter
/// too, so the time since its last bite would always be nothing.
pub(crate) fn unfed_s(def: &AnimalDef, since_s: f64, ate_c: f64) -> f64 {
    let upkeep_day = def.body.resp_25 * def.body.c_adult;
    (since_s.min(86_400.0) - ate_c * def.body.assim / upkeep_day * 86_400.0).max(0.0)
}

/// It is day where a crab feels more light than this (`CIN_LIGHT`): about 5 µmol photons per m²
/// per s, the light a trochus takes for day (author's call).
pub const SEED_DAY_LIGHT: f32 = 0.05;
/// The lamp's hours a new tank has (`light::default_schedule`), h of the local day.
pub const SEED_LAMP_H: (f64, f64) = (8.0, 19.0);
/// Food worth grazing on (`CIN_FOOD_HERE`).
pub const SEED_FOOD: f32 = 0.2;

/// A young crab with more reserve than this (`CIN_RESERVE`) stays hidden by night too: twice what
/// it takes to drive any crab out by day (author's call).
pub const SEED_YOUNG_FED: f32 = 0.4;

/// How far the clock a crab reads (`CIN_CLOCK_SIN`) is past `hour`, h, -12 to 12.
pub(crate) fn hours_past(x: &[f32; N_CIN], hour: f64) -> f64 {
    let now = f64::from(x[CIN_CLOCK_SIN]).atan2(f64::from(x[CIN_CLOCK_COS])) * 12.0 / std::f64::consts::PI;
    (now - hour + 12.0).rem_euclid(24.0) - 12.0
}

/// The known behaviour of rubble crabs as a plain rule of the choices, which the first crabs'
/// network is fitted to (design, section 4; the numbers are author's calls):
///
/// - Soft after a moult: in the shelter (crabs hide until hard).
/// - By day: in the shelter, unless it starves (small xanthids are nocturnal and hide in rubble).
/// - An adult near a receptive mate goes to it.
/// - In the hour before the lamp comes on: home, unless it starves (they come back at dawn).
/// - A young one with reserve enough: in the shelter (small crabs are what the large ones eat).
/// - Several prey animals near: it hunts.
/// - A coral near, half a day without a meal and little reserve: it nips, which is rare.
/// - Food underfoot: it grazes.
/// - Nothing here: home from far off, else on to another place.
pub fn seed_rule(x: &[f32; N_CIN]) -> Opt {
    let day = x[CIN_LIGHT] > SEED_DAY_LIGHT;
    let starving = x[CIN_RESERVE] <= 0.2;
    let dawn = (-1.0..0.0).contains(&hours_past(x, SEED_LAMP_H.0));
    if x[CIN_SOFT] > 0.5 || (day && !starving) {
        Opt::Shelter
    } else if x[CIN_MATE] > 0.0 && x[CIN_ADULT] > 0.5 {
        Opt::Mate
    } else if (dawn && !starving) || (x[CIN_ADULT] < 0.5 && x[CIN_RESERVE] > SEED_YOUNG_FED) {
        Opt::Shelter
    } else if x[CIN_PREY] > 0.3 {
        Opt::Hunt
    } else if x[CIN_CORAL] > 0.5 && x[CIN_SINCE_MEAL] > 0.5 && x[CIN_RESERVE] < 0.4 {
        Opt::Nip
    } else if x[CIN_FOOD_HERE] > SEED_FOOD {
        Opt::Graze
    } else if x[CIN_HOME_DISTANCE] > 0.5 {
        Opt::Shelter
    } else {
        Opt::Explore
    }
}

/// The network the first crabs start with, fitted to the behaviour of rubble crabs, and the
/// learning numbers and tastes of their species file (`learn`, `def.diet`).
pub fn starting_genome(def: &AnimalDef, learn: Learning) -> Genome {
    static START: std::sync::OnceLock<Weights> = std::sync::OnceLock::new();
    let start = START.get_or_init(|| {
        postcard::from_bytes(include_bytes!("../../animals/crab/stock.bin")).expect("animals/crab/stock.bin is a network")
    });
    Genome { start: start.clone(), learn, diet: def.diet.foods.iter().map(|(_, w)| *w as f32).collect() }
}

/// The species `def` with the tastes of the crab `f` in place of its file's.
pub(crate) fn with_own_taste<'a>(def: &'a AnimalDef, f: &Forager) -> std::borrow::Cow<'a, AnimalDef> {
    use std::borrow::Cow;
    let Some(c) = &f.crab else { return Cow::Borrowed(def) };
    if def.diet.foods.iter().zip(&c.genome.diet).all(|((_, w), own)| *w as f32 == *own) {
        return Cow::Borrowed(def); // the first crabs': the file's
    }
    let mut own = def.clone();
    for ((_, w), taste) in own.diet.foods.iter_mut().zip(&c.genome.diet) {
        *w = f64::from(*taste);
    }
    Cow::Owned(own)
}

/// What the network reads, in this order; each from -1 to 1. An open-ended sense `v` (light,
/// taste, current) is read as `v / (1 + v)`.
pub const CIN_LIGHT: usize = 0;
/// The hour, as a clock hand's sine and cosine.
pub const CIN_CLOCK_SIN: usize = 1;
pub const CIN_CLOCK_COS: usize = 2;
/// Reserve as a share of the most it can hold.
pub const CIN_RESERVE: usize = 3;
/// How long it has gone unfed (`unfed_s`), days, 1 at most.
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
/// A receptive mate near, a soft shell, a brood.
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
/// how many there are, the coral in reach, and for a grown male that is not soft the way to the
/// nearest receptive female he smells and her layer.
pub(crate) struct Around {
    pub s: [f32; S_IN],
    pub prey: Option<(f32, f32)>,
    pub prey_n: u32,
    pub coral: Option<CoralNear>,
    pub mate: Option<(f32, f32, Layer3)>,
    /// The slots under the nearest corpse it smells, and how far off that lies, fine cells.
    pub corpse: Option<(Vec<u32>, f32)>,
}

impl Around {
    /// What the crab `f` finds about it.
    pub(crate) fn look(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> Around {
        let reach = def.crab.as_ref().map_or(0.0, |c| claws(def, c, &f.a));
        let mut prey_n = 0;
        let mut nearest: Option<(f32, f32, f32)> = None;
        for a in w.animals.list.iter().chain(w.animals.foragers.iter().filter(|f| !in_shelter(f)).map(|f| &f.a)) {
            let (dx, dy) = (a.x - f.a.x, a.y - f.a.y);
            let d2 = dx * dx + dy * dy;
            if d2 <= (2.0 * reach).powi(2) && is_prey(w, def, f, a) {
                prey_n += 1;
                if nearest.is_none_or(|n| d2 < n.0) {
                    nearest = Some((d2, dx, dy));
                }
            }
        }
        Around {
            s: sense_forager(w, cache, &with_own_taste(def, f), f),
            prey: nearest.map(|(_, dx, dy)| (dx, dy)),
            prey_n,
            coral: coral_near(w, &f.a, reach),
            mate: crab_life::mate_near(w, def, f),
            corpse: corpse::smelt(w, &f.a, CORPSE_SCENT).filter(|_| def.body.carrion > 0.0).map(|(c, d)| (c.slots.clone(), d)),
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
            x[CIN_SOFT] = f32::from(u8::from(c.soft_s > 0.0));
            x[CIN_BROOD] = f32::from(u8::from(c.brood.is_some()));
            x[CIN_HIDDEN] = f32::from(u8::from(c.hidden));
            if let Some((_, dx, dy)) = c.home.and_then(|slot| way_home(w, cache, slot, &f.a)) {
                x[CIN_HOME_DISTANCE] = (dx * dx + dy * dy).sqrt() / 100.0;
            }
            x[CIN_DOING + c.opt as usize] = 1.0;
        }
        x[CIN_FOOD_HERE] = squash(s[SIN_FOOD_HERE]);
        if let Some((_, far)) = &self.corpse {
            x[CIN_FOOD_HERE] = x[CIN_FOOD_HERE].max(1.0 - far / CORPSE_SCENT);
        }
        let (gx, gy) = (s[SIN_TASTE_RIGHT] - s[SIN_TASTE_LEFT], s[SIN_TASTE_DOWN] - s[SIN_TASTE_UP]);
        x[CIN_TASTE_GRADIENT] = squash((gx * gx + gy * gy).sqrt());
        x[CIN_PREY] = self.prey_n as f32 / 5.0;
        if let Some(c) = &self.coral {
            (x[CIN_CORAL], x[CIN_CORAL_EXT]) = (1.0, c.ext);
            x[CIN_CORAL_SCENT..CIN_CORAL_SCENT + CORAL_SCENT_LEN].copy_from_slice(&c.scent);
        }
        if let (Some((dx, dy, _)), Some(cd)) = (self.mate, &def.crab) {
            x[CIN_MATE] = 1.0 - (dx * dx + dy * dy).sqrt() / cd.mate_scent_fine;
        }
        x[CIN_ON_GLASS] = s[SIN_ON_GLASS];
        x[CIN_BLOCKED] = s[SIN_BLOCKED];
        x[CIN_CURRENT] = squash(s[SIN_CURRENT]);
        x[CIN_ADULT] = f32::from(u8::from(crate::animal::crab_life::is_adult(def, &f.a)));
        x[CIN_ONE] = 1.0;
        x.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 })
    }
}

/// What the network of the crab `f` reads.
pub(crate) fn sense_crab(w: &World, cache: &Cache, def: &AnimalDef, f: &Forager) -> [f32; N_CIN] {
    Around::look(w, cache, def, f).inputs(w, cache, def, f)
}

/// For what the crab `f` senses now, the chance of each choice by its network as it has learned
/// and as it was born with; all nothing for another animal.
pub fn preferences(w: &World, f: &Forager) -> [(Opt, f32, f32); 6] {
    let (Some(def), Some(c)) = (w.animals.defs.get(f.a.species as usize), &f.crab) else {
        return Opt::ALL.map(|o| (o, 0.0, 0.0));
    };
    let fresh;
    let cache = match &w.cache {
        Some(cache) => cache,
        None => {
            fresh = w.build_cache();
            &fresh
        }
    };
    let x = sense_crab(w, cache, def, f);
    let chances = |of: &Weights| crab_net::forward(of, &x, c.genome.learn.temperature).1;
    let (now, first) = (chances(&c.mind.now), chances(&c.genome.start));
    Opt::ALL.map(|o| (o, now[o as usize], first[o as usize]))
}

/// What a body step of `dt_s` was worth to a crab, in days of its resting upkeep at 25 degrees
/// (`resp_25` of an adult's carbon): the carbon it gained, less new harm and stress by its
/// inherited drives. Healing earns nothing.
pub(crate) fn crab_reward(def: &AnimalDef, drives: &Learning, gained_c: f64, d_harm: f32, stress: f32, dt_s: f64) -> f32 {
    let upkeep = def.body.resp_25 * def.body.c_adult;
    (gained_c / upkeep) as f32 - drives.w_harm * d_harm.max(0.0) - drives.w_stress * stress * (dt_s / 86_400.0) as f32
}

/// How many times its resting breathing the forager `f` breathes: more for a crab, a fish or a slug out of
/// its shelter.
pub(crate) fn resp_mult(def: &AnimalDef, f: &Forager) -> f64 {
    let effort = f.fish.as_ref().map_or(0.0, |c| c.contest.effort_s / (COR_EVERY as f64 * DT_S));
    effort
        + match (&def.crab, &f.crab) {
        (Some(d), Some(c)) if !c.hidden => d.active_resp_mult,
        _ => match (&def.gramma, &f.fish) {
            (Some(d), Some(c)) if !c.hidden => d.active_resp_mult,
            _ => match (&def.berghia, &f.slug) {
                (Some(d), Some(c)) if !c.hidden => d.active_resp_mult,
                _ => 1.0,
            },
        },
    }
}

/// A crab eats as it can up to this share of its fullest reserve; above it its appetite falls
/// evenly, to nothing at the fullest (author's call: animals eat less when full).
const APPETITE_FROM: f64 = 0.8;

/// How much of what it could eat the animal `a` wants, 0 to 1, by its reserve. It scales every
/// way a crab eats: strikes, the pools at its shelter, bites and grazing (a reflex; what a full
/// crab does with its time is its network's choice).
pub(crate) fn appetite(def: &AnimalDef, a: &Animal) -> f64 {
    let most = def.body.reserve_max * a.c;
    if most.is_nan() || most <= 0.0 {
        return 0.0;
    }
    ((1.0 - a.reserve / most) / (1.0 - APPETITE_FROM)).clamp(0.0, 1.0)
}

/// How far the claws of the crab `a` reach, fine cells: its own width, `strike_reach_fine` when
/// grown.
fn claws(def: &AnimalDef, cd: &CrabDef, a: &Animal) -> f32 {
    cd.strike_reach_fine * speed_scale(a.c, def.body.c_adult) as f32
}

/// Whether `f` is a crab or a slug in its shelter, out of the others' reach.
fn in_shelter(f: &Forager) -> bool {
    f.crab.as_ref().is_some_and(|c| c.hidden) || f.slug.as_ref().is_some_and(|c| c.hidden)
}

/// Whether the crab `f` of species `def` would eat `a`, which must be in its layer and not
/// heavier than itself, and of which it expects something good by what it has learned of its kind (`PreyMemory`); only a
/// grown crab eats its own kind.
fn is_prey(w: &World, def: &AnimalDef, f: &Forager, a: &Animal) -> bool {
    let me = &f.a;
    a.id != me.id
        && a.layer == me.layer
        && a.c <= me.c
        && (a.species != me.species || crab_life::is_adult(def, me))
        && w.animals.defs.get(a.species as usize).is_some_and(|d| def.eats(&d.name, a.stage))
        && f.prey.expects(a.species, meal(def, a)) > 0.0
}

/// What eating `a` is worth to a crab, days of its upkeep as `crab_reward` counts them.
fn meal(def: &AnimalDef, a: &Animal) -> f32 {
    (def.body.assim * a.carbon() / (def.body.resp_25 * def.body.c_adult)) as f32
}

/// The nearest living coral cell within `reach` fine cells of `a` in its layer, from the rock's
/// face in the front and the rock layer (an anemone is
/// none: nothing says the crab eats it), ties to the first.
fn coral_near(w: &World, a: &Animal, reach: f32) -> Option<CoralNear> {
    let layers: &[Layer] = match (a.layer, a.on_face) {
        (_, true) => &[Layer::Front, Layer::Rock],
        (Layer3::Front, _) => &[Layer::Front],
        (Layer3::Rock, _) => &[Layer::Rock],
        (Layer3::Back, _) => return None,
    };
    // most crabs are near none: the window about it is looked at before the colonies
    let (fx, fy) = fine_cell(w, a.x, a.y);
    let r = reach.ceil() as usize;
    let any = |layer: &Layer| {
        let occ = &w.corals.occ[*layer as usize];
        (fy.saturating_sub(r)..=(fy + r).min(occ.h.saturating_sub(1)))
            .any(|y| (fx.saturating_sub(r)..=(fx + r).min(occ.w.saturating_sub(1))).any(|x| occ.get(x, y) != FREE))
    };
    if !layers.iter().any(any) {
        return None;
    }
    let far = |c: &CoralCell| (f32::from(c.x) + 0.5 - a.x).powi(2) + (f32::from(c.y) + 0.5 - a.y).powi(2);
    w.corals
        .colonies
        .iter()
        .filter(|c| c.alive && layers.contains(&c.layer) && !w.corals.is_anemone(c))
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
pub(crate) fn is_rock(w: &World, slot: u32) -> bool {
    let (slot, n) = (slot as usize, w.grid.n_slots());
    let (grid, at) = if slot < n { (&w.grid, slot) } else { (&w.front, slot - n) };
    let (x, y) = grid.cell_of(at);
    grid.kind(x, y) == crate::grid::CellKind::Rock
}

/// Every shelter of the tank, a hole in the rock that no coral covers: its layer, whether on the rock's
/// face, and its first fine cell.
pub fn shelters(w: &World) -> Vec<(Layer3, bool, u16, u16)> {
    open_holes(w).iter().filter_map(|(_, s)| s.cells.first().map(|&(x, y)| (s.layer, s.face, x, y))).collect()
}

/// The holes in the rock an animal can still stand at, with their places.
pub(crate) fn open_holes(w: &World) -> Vec<(RockHole, PoolSite)> {
    let (mut sites, _, _) = w.pool_sites();
    sites.retain(|s| s.face && !s.cells.is_empty());
    let site = |h: &RockHole| sites.binary_search_by_key(&h.slot, |s| s.slot).ok().map(|i| sites[i].clone());
    w.rock_holes().iter().filter_map(|h| Some((*h, site(h)?))).collect()
}

/// How wide and how high a crab of `c` mol structural carbon is, mm: as wide as its claws reach
/// (`claws`), half as high (author's call: a xanthid is flat). A slug by its own rule.
pub(crate) fn girth(def: &AnimalDef, c: f64) -> (f64, f64) {
    if def.berghia.is_some() {
        return crate::animal::berghia::girth(def, c);
    }
    let wide = def.crab.as_ref().map_or(0.0, |cd| f64::from(cd.strike_reach_fine)) * speed_scale(c, def.body.c_adult) * FINE_M * 1000.0;
    (wide, wide / 2.0)
}

/// What every crab's network would read now, by its id.
pub(crate) fn sense_all(w: &World) -> Vec<(u64, [f32; N_CIN])> {
    let fresh;
    let cache = match &w.cache {
        Some(c) => c,
        None => {
            fresh = w.build_cache();
            &fresh
        }
    };
    let crabs = w.animals.foragers.iter().filter(|f| f.crab.is_some());
    crabs.map(|f| (f.a.id, sense_crab(w, cache, &w.animals.defs[f.a.species as usize], f))).collect()
}

/// The shelter at `slot`, if there is a hole that lets a body of `girth` in (mm, wide and high) and an
/// animal can still stand at it.
pub(crate) fn shelter_for(cache: &Cache, slot: u32, girth: (f64, f64)) -> Option<&PoolSite> {
    let i = cache.rock_holes.binary_search_by_key(&slot, |h| h.slot).ok()?;
    shelter(cache, slot).filter(|_| cache.rock_holes[i].fits(girth))
}

/// The place at `slot`, if an animal can still stand at it.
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

/// Where an animal in the shelter `site` stands.
pub(crate) fn side_of(site: &PoolSite) -> Side {
    match (site.face, site.layer) {
        (true, _) => Side::Face,
        (_, Layer3::Front) => Side::Front,
        _ => Side::Rock,
    }
}

/// The shelter the crab `a` has the shortest way to over the surfaces, and that way
/// (`route::way`, at most `HOME_FAR` long): a hole in the rock
/// (`World::rock_holes`) it fits into, at most `within` fine cells away, that is none of `taken`.
pub(crate) fn nearest_shelter(w: &World, cache: &Cache, a: &Animal, within: usize, taken: &[u32]) -> Option<(u32, Vec<Place>)> {
    let from = Place::of(w, a)?;
    let mut doors = HashMap::new();
    let girth = girth(w.animals.defs.get(a.species as usize)?, a.c);
    for s in cache.rock_holes.iter().filter(|h| !taken.contains(&h.slot)).filter_map(|h| shelter_for(cache, h.slot, girth)) {
        let near = s.cells.iter().filter(|c| c.0.abs_diff(from.x).pow(2) as usize + c.1.abs_diff(from.y).pow(2) as usize <= within * within);
        for &(x, y) in near {
            doors.insert(Place { side: side_of(s), x, y }, s.slot);
        }
    }
    if doors.is_empty() {
        return None;
    }
    let way = route::way(w, from, HOME_FAR, |p| doors.contains_key(&p))?;
    Some((doors[way.last()?], way))
}

/// After so many steps held back it lets go and falls free (author's call, the trochus's
/// `blocked_escape_steps`).
pub(crate) const ESCAPE_STEPS: u32 = 12;
/// Harm that rises by more than this in a step makes it drop what it does (author's call).
const HARM_JUMP: f32 = 0.05;
/// A choice that finds nothing for so long is over, s (author's call).
const LACK_S: f64 = 60.0;
/// Less food than this (`CIN_FOOD_HERE`) is none (author's call).
const NO_FOOD: f32 = 0.05;
/// It explores so far before it chooses again, fine cells (author's call: 9 cm).
pub(crate) const EXPLORE_FINE: f32 = 30.0;
/// It looks for a shelter so far about it, and gives up a home farther than `HOME_FAR` for one
/// near it, fine cells (author's calls: 12 and 30 cm).
pub(crate) const SHELTER_WITHIN: usize = 40;
pub(crate) const HOME_FAR: usize = 100;
/// The spread of its turns while it explores, radians a step (author's call).
const EXPLORE_TURN: f64 = 0.35;
/// How often it tries to cross between the front and the rock layer while it explores
/// (author's call).
const EXPLORE_CROSS: f64 = 0.1;
/// It stops so near to a coral, a prey animal or a mate, fine cells (author's calls): beside the
/// first and the last, and at a distance at which prey does not flee yet
/// (`senses::PREDATOR_REACH_FINE`).
const NIP_AT: f32 = 1.5;
const HUNT_AT: f32 = 3.0;
const MATE_AT: f32 = 1.0;
/// The longest way he goes to her, fine cells (author's call: twice as far as he smells her).
const MATE_WAY: usize = 200;
/// It smells a corpse from so far, and goes at most so long a way to it, fine cells (assumptions: 30 and
/// 60 cm).
const CORPSE_SCENT: f32 = 100.0;
const CORPSE_WAY: usize = 200;
const SALT_CHOOSE: u64 = 0xC4AB_0001;
const SALT_WALK: u64 = 0xC4AB_0002;
const SALT_STRIKE: u64 = 0xC4AB_0003;
const SALT_BITE: u64 = 0xC4AB_0004;
/// A coral so near can be touched, fine cells (author's call); one held back on its way reaches
/// as far as its claws do.
const TOUCH_FINE: f32 = 2.0;

/// One step of the crab `f`: it senses; if what it does is over (`is_over`), its network learns
/// from what came of it and chooses anew; then its reflexes and the program of its choice say
/// how it moves. A forager's outputs (`move_forager`).
pub(crate) fn crab_decide(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, dt_s: f64) -> [f32; S_OUT] {
    let around = Around::look(w, cache, def, f);
    let x = around.inputs(w, cache, def, f);
    let (Some(cd), Some(c)) = (&def.crab, f.crab.as_deref_mut()) else { return standing() };
    if c.opt_s > 0.0 {
        c.walked += ((f.a.x - c.at.0).powi(2) + (f.a.y - c.at.1).powi(2)).sqrt();
    }
    c.at = (f.a.x, f.a.y);
    let finds = match c.opt {
        Opt::Graze => x[CIN_FOOD_HERE] >= NO_FOOD,
        Opt::Hunt => around.prey.is_some(),
        _ => true,
    };
    c.lack_s = if finds { 0.0 } else { c.lack_s + dt_s };
    let hurt = f.a.harm - c.harm_before > HARM_JUMP;
    c.harm_before = f.a.harm;
    let exposed = c.soft_s > 0.0 && c.opt != Opt::Shelter;
    if c.done && c.gut_c > 0.0 && matches!(c.opt, Opt::Hunt | Opt::Nip) && !hurt && !exposed {
        // it eats what it caught before it chooses again (until the next body step), so that
        // the meal is counted to the hunt or the bite that brought it
        c.opt_s += dt_s;
        return standing();
    }
    if hurt || exposed || c.opt_s >= cd.option_max_s || is_over(c, &around) {
        choose_anew(w, c, &x, f.a.id);
    }
    c.opt_s += dt_s;
    crab_outputs(w, cache, def, f, &around)
}

/// Whether what the crab does has ended by itself: a strike or bite is done, the food or prey is
/// gone, the walk is over, no coral or no mate is there. Sheltering only
/// ends by the clock.
fn is_over(c: &CrabState, around: &Around) -> bool {
    c.done
        || match c.opt {
            Opt::Shelter => false,
            Opt::Graze | Opt::Hunt => c.lack_s >= LACK_S,
            Opt::Nip => around.coral.is_none(),
            Opt::Explore => c.walked >= EXPLORE_FINE,
            Opt::Mate => around.mate.is_none(),
        }
}

/// The network of the crab `id` learns from what came of its last choice and makes the next, by
/// the crab's own draw of the step. A soft crab goes to its shelter whatever its network says (a
/// reflex; design, section 2).
fn choose_anew(w: &World, c: &mut CrabState, x: &[f32; N_CIN], id: u64) {
    if c.opt == Opt::Shelter && !c.hidden {
        c.home = None; // it could not get there
    }
    let dt_days = c.opt_s / 86_400.0;
    crab_net::learn(&c.genome, &mut c.mind, x, dt_days, c.learning);
    c.opt = if c.soft_s > 0.0 {
        Opt::Shelter
    } else if c.written {
        seed_rule(x)
    } else {
        crab_net::choose(&c.genome, &c.mind, x, Rng::new(w.cfg.seed ^ SALT_CHOOSE, w.step, id).unit())
    };
    crab_net::note_choice(&c.genome, &mut c.mind, x, c.opt, dt_days);
    (c.opt_s, c.lack_s, c.walked, c.done, c.bite) = (0.0, 0.0, 0.0, false, None);
}

/// Holding still, eating nothing.
pub(crate) fn standing() -> [f32; S_OUT] {
    let mut o = [0.5; S_OUT];
    (o[SOUT_SPEED], o[SOUT_HOLD], o[SOUT_EAT], o[SOUT_JUMP], o[SOUT_BREED]) = (0.0, 1.0, 0.0, 0.0, 0.0);
    o
}

/// The outputs of the crab `f` for what it does now: getting free when held back too long, else
/// its choice's program. Going into its shelter hides it, any other program brings it out.
fn crab_outputs(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, around: &Around) -> [f32; S_OUT] {
    f.state.blocked_steps = if f.blocked { f.state.blocked_steps + 1 } else { 0 };
    let Some(c) = f.crab.as_deref_mut() else { return standing() };
    if f.state.blocked_steps >= ESCAPE_STEPS {
        f.state.blocked_steps = 0;
        c.hidden = false;
        let mut o = standing();
        o[SOUT_HOLD] = 0.0;
        return o;
    }
    let walker = Walker { w, def, a: &f.a, blocked: f.blocked };
    let mut o = match c.opt {
        Opt::Shelter => return to_shelter(cache, c, &walker),
        Opt::Graze => {
            let corpse = around.corpse.as_ref().and_then(|(slots, _)| walker.to_slots(slots));
            let mut o = corpse.unwrap_or_else(|| walker.graze(&around.s));
            o[SOUT_EAT] = 1.0;
            o
        }
        Opt::Hunt => around.prey.map_or_else(|| walker.explore(), |(dx, dy)| walker.go(dx, dy, HUNT_AT)),
        Opt::Nip => around.coral.map_or_else(standing, |k| {
            walker.go(f32::from(k.x) + 0.5 - f.a.x, f32::from(k.y) + 0.5 - f.a.y, NIP_AT)
        }),
        Opt::Explore => walker.explore(),
        Opt::Mate => around.mate.map_or_else(standing, |(dx, dy, layer)| {
            if let Some(o) = route::landing(w, &f.a) {
                return o;
            }
            let (x, y) = (f.a.x + dx, f.a.y + dy);
            let by_her = |p: Place| p.layer() == layer && (f32::from(p.x) + 0.5 - x).hypot(f32::from(p.y) + 0.5 - y) <= MATE_AT;
            let way = Place::of(w, &f.a).and_then(|from| route::way(w, from, MATE_WAY, by_her));
            way.map_or_else(|| walker.explore(), |way| route::follow(w, &f.a, &way))
        }),
    };
    c.hidden = false;
    if around.s[SIN_AT_WATER_SURFACE] > 0.5 {
        (o[SOUT_DIR_X], o[SOUT_DIR_Y]) = (0.5, 1.0); // never out of the water
    }
    o
}

/// The way to the crab's shelter over the surfaces, and hiding in it. With none, one that is gone,
/// or one it has no way to or too long a one, it takes the nearest it can get to that no crab
/// holds which it would not drive out (`crab_life::drives_out`); where there is none it explores.
fn to_shelter(cache: &Cache, c: &mut CrabState, walker: &Walker) -> [f32; S_OUT] {
    let (w, a) = (walker.w, walker.a);
    c.hidden = false;
    if let Some(o) = route::landing(w, a) {
        return o;
    }
    let known = c.home.and_then(|slot| {
        let site = shelter_for(cache, slot, girth(walker.def, a.c))?;
        let there = |p: Place| p.side == side_of(site) && site.cells.contains(&(p.x, p.y));
        route::way(w, Place::of(w, a)?, HOME_FAR, there)
    });
    let way = known.or_else(|| {
        let (slot, way) = nearest_shelter(w, cache, a, SHELTER_WITHIN, &crab_life::held_against(w, a)).unzip();
        c.home = slot;
        way
    });
    let Some(way) = way else { return walker.explore() };
    c.hidden = way.len() == 1;
    route::follow(w, a, &way)
}

/// A crab or a slug about to walk.
pub(crate) struct Walker<'a> {
    pub w: &'a World,
    pub def: &'a AnimalDef,
    pub a: &'a Animal,
    pub blocked: bool,
}

impl Walker<'_> {
    /// Walking its heading's way at full speed.
    fn ahead(&self, turn: f32) -> [f32; S_OUT] {
        let mut o = standing();
        let h = self.a.heading + turn;
        (o[SOUT_DIR_X], o[SOUT_DIR_Y], o[SOUT_SPEED]) = (0.5 + 0.5 * h.cos(), 0.5 + 0.5 * h.sin(), 1.0);
        o
    }

    /// Towards the place (dx, dy) fine cells away, stopping `short` of it. Held back, it goes
    /// the way the surface turned it (`motion::move_animal`).
    fn go(&self, dx: f32, dy: f32, short: f32) -> [f32; S_OUT] {
        let d = (dx * dx + dy * dy).sqrt();
        if d <= short || d == 0.0 {
            return standing();
        }
        if self.blocked {
            return self.ahead(0.0);
        }
        let body = &self.def.body;
        let most = crate::animal::body::speed_scale(self.a.c, body.c_adult) * body.speed_crawl * DT_S / FINE_M;
        let mut o = standing();
        (o[SOUT_DIR_X], o[SOUT_DIR_Y]) = (0.5 + 0.5 * dx / d, 0.5 + 0.5 * dy / d);
        o[SOUT_SPEED] = ((d - short) / most as f32).min(1.0);
        o
    }

    /// On with small turns, now and then trying the other layer. It does not climb the glass.
    pub(crate) fn explore(&self) -> [f32; S_OUT] {
        let mut rng = Rng::new(self.w.cfg.seed ^ SALT_WALK, self.w.step, self.a.id);
        let mut o = self.ahead((EXPLORE_TURN * rng.gauss()) as f32);
        if rng.unit() < EXPLORE_CROSS {
            o[SOUT_CROSS] = if self.a.layer == Layer3::Rock { 1.0 } else { 0.0 };
        }
        o
    }

    /// The way over the surfaces to the nearest of `slots`, standing still on it; `None` where none leads
    /// there.
    fn to_slots(&self, slots: &[u32]) -> Option<[f32; S_OUT]> {
        if let Some(o) = route::landing(self.w, self.a) {
            return Some(o);
        }
        let on = |p: Place| p.slot(self.w).is_some_and(|s| slots.contains(&s));
        let way = route::way(self.w, Place::of(self.w, self.a)?, CORPSE_WAY, on)?;
        Some(route::follow(self.w, self.a, &way))
    }

    /// Up the taste of its food, slower where there is much, as the trochus's rule does with its
    /// starting dials; on with small turns where all tastes alike.
    fn graze(&self, s: &[f32; S_IN]) -> [f32; S_OUT] {
        const FOOD_HALF: f32 = 0.05;
        const LEAST_SPEED: f32 = 0.2;
        const GRADIENT_MIN: f32 = 0.01;
        const CROSS_GAIN: f32 = 0.1;
        let (gx, gy) = (s[SIN_TASTE_RIGHT] - s[SIN_TASTE_LEFT], s[SIN_TASTE_DOWN] - s[SIN_TASTE_UP]);
        let len = (gx * gx + gy * gy).sqrt();
        let mut o = self.explore();
        o[SOUT_CROSS] = 0.5;
        if len > GRADIENT_MIN && !self.blocked {
            (o[SOUT_DIR_X], o[SOUT_DIR_Y]) = (0.5 + 0.5 * gx / len, 0.5 + 0.5 * gy / len);
        }
        o[SOUT_SPEED] = (1.0 / (1.0 + s[SIN_FOOD_HERE].max(0.0) / FOOD_HALF)).max(LEAST_SPEED);
        if self.a.layer == Layer3::Rock && s[SIN_TASTE_FRONT] > CROSS_GAIN {
            o[SOUT_CROSS] = 1.0;
        } else if self.a.layer == Layer3::Front && s[SIN_TASTE_BACK] > CROSS_GAIN {
            o[SOUT_CROSS] = 0.0;
        }
        o
    }
}

/// The crabs' strikes of a step, in forager order, after all have moved: each takes at most one
/// animal, so none is caught twice, and what is caught is gone before the corals catch.
///
/// - A crab that hunts tries the nearest prey within its reach: a swarm animal by the hazard
///   `strike_per_s` (once its appetite falls, only one it has room for in its reserve), a young snail, or for a grown crab a young crab outside its shelter, by
///   `crack_per_s` (its shell is left where it was). A catch ends the hunt.
/// - A crab in its shelter takes from the pools of its prey there and at the neighbouring
///   sites `pool_take_per_day × heads / (heads + 1)` heads a day each, a small crab fewer.
///
/// Each by its appetite (`appetite`), a full crab nothing. The prey's carbon goes into its gut. `outs` goes with `foragers`.
pub(crate) fn crabs_hunt(w: &mut World, cache: &Cache, foragers: &mut Vec<Forager>, outs: &mut Vec<[f32; S_OUT]>) {
    let ids: Vec<u64> = foragers.iter().filter(|f| f.crab.is_some()).map(|f| f.a.id).collect();
    for id in ids {
        let Some(k) = foragers.iter().position(|f| f.a.id == id) else { continue };
        let Some(def) = w.animals.defs.get(foragers[k].a.species as usize).cloned() else { continue };
        foragers[k].prey.fade(DT_S);
        let (Some(cd), Some(c)) = (&def.crab, &foragers[k].crab) else { continue };
        let mut rng = Rng::new(w.cfg.seed ^ SALT_STRIKE, w.step, id);
        let wants = appetite(&def, &foragers[k].a);
        let caught_c = if c.hidden {
            c.home.map_or(0.0, |home| take_from_pools(w, cache, &def, wants * cd.pool_take_per_day * intake_scale(foragers[k].a.c, def.body.c_adult), home, &mut rng))
        } else if c.opt == Opt::Hunt && !c.done {
            strike(w, &def, cd, wants, k, foragers, outs, &mut rng)
        } else {
            0.0
        };
        let Some(k) = foragers.iter().position(|f| f.a.id == id) else { continue };
        let (me, hunts) = (&foragers[k].a, foragers[k].crab.as_ref().is_some_and(|c| c.opt == Opt::Hunt && !c.done && !c.hidden));
        // the slugs' eggs and young its claws reach, where it caught nothing else
        let strikes = if hunts && caught_c == 0.0 { 1.0 - (-wants * cd.strike_per_s * DT_S).exp() } else { 0.0 };
        let room = (def.body.reserve_max * me.c - me.reserve).max(0.0) / def.body.assim;
        let at = (crate::animal::berghia::coral_layer(me.layer, me.on_face), (me.x, me.y), claws(&def, cd, me));
        let caught_c = caught_c + crate::animal::nursery::clawed(w, &def.eats_animals, at.0, at.1, at.2, room, strikes, wants * cd.pool_take_per_day, &mut rng);
        if caught_c <= 0.0 {
            continue;
        }
        if let Some(c) = foragers.iter_mut().find(|f| f.a.id == id).and_then(|f| f.crab.as_mut()) {
            c.gut_c += caught_c;
            c.done = !c.hidden;
        }
    }
}

/// The crab `foragers[k]`, of the appetite `wants`, strikes at the nearest prey in reach; the
/// carbon it caught, mol.
fn strike(
    w: &mut World,
    def: &AnimalDef,
    cd: &CrabDef,
    wants: f64,
    k: usize,
    foragers: &mut Vec<Forager>,
    outs: &mut Vec<[f32; S_OUT]>,
    rng: &mut Rng,
) -> f64 {
    let me = &foragers[k].a;
    let reach = claws(def, cd, me);
    // one that is no longer hungry leaves what its body has no room for
    let room = def.body.reserve_max * me.c - me.reserve;
    let near = |a: &Animal| {
        let d2 = (a.x - me.x).powi(2) + (a.y - me.y).powi(2);
        (d2 <= reach.powi(2) && is_prey(w, def, &foragers[k], a) && (wants >= 1.0 || def.body.assim * a.carbon() <= room)).then_some(d2)
    };
    let nearest = |all: &mut dyn Iterator<Item = (usize, &Animal)>| {
        all.filter_map(|(i, a)| Some((near(a)?, i))).min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let swarm = nearest(&mut w.animals.list.iter().enumerate());
    let snail = nearest(&mut foragers.iter().enumerate().filter(|(_, f)| !in_shelter(f)).map(|(i, f)| (i, &f.a)));
    let chance = |per_s: f64| 1.0 - (-per_s * DT_S).exp();
    let u = rng.unit();
    match (swarm, snail) {
        (Some(s), other) if other.is_none_or(|o| s.0 <= o.0) => {
            if u >= chance(wants * cd.strike_per_s) {
                return 0.0;
            }
            let a = w.animals.list.remove(s.1);
            let rep = w.animals.represented(a.species);
            w.animals.species_today_mut(a.species).crab_took(rep, a.carbon());
            a.carbon()
        }
        (_, Some((_, i))) => {
            // a slug has no shell to crack
            let soft = foragers[i].slug.is_some();
            if u >= chance(wants * if soft { cd.strike_per_s } else { cd.crack_per_s }) {
                return 0.0;
            }
            // seized, a slug discharges some of the stinging cells it carries
            let my_c = foragers[k].a.c;
            let bd = w.animals.defs.get(foragers[i].a.species as usize).and_then(|d| d.berghia.as_ref());
            let pain = bd.map_or(0.0, |bd| crate::animal::berghia::seized(bd, &mut foragers[i], my_c));
            let (species, meal) = (foragers[i].a.species, meal(def, &foragers[i].a));
            // (hurt so much by anything, it drops what it does, as in `crab_decide`)
            let lets_go = pain > HARM_JUMP;
            let me = &mut foragers[k];
            if let Some(c) = me.crab.as_mut() {
                let cost = c.genome.learn.w_harm * pain;
                c.mind.reward -= cost;
                c.done |= lets_go;
                me.prey.met(species, meal, if lets_go { 0.0 } else { meal } - cost);
            }
            if lets_go {
                return 0.0;
            }
            let prey = foragers.remove(i);
            outs.remove(i);
            w.leave_shell(&prey);
            for (field, v) in crate::food::PARTICLES.into_iter().zip(prey.gut()) {
                w.pool[field as usize] += v;
            }
            let rep = w.animals.represented(prey.a.species);
            w.animals.species_today_mut(prey.a.species).crab_took(rep, prey.carbon());
            prey.carbon()
        }
        _ => 0.0,
    }
}

/// What a crab in its shelter at the slot `home` takes from the pools of its prey there and at
/// the neighbouring sites in a step, at most `per_day` heads a day from each, mol C.
fn take_from_pools(w: &mut World, cache: &Cache, def: &AnimalDef, per_day: f64, home: u32, rng: &mut Rng) -> f64 {
    let mut slots = vec![home];
    slots.extend(cache.pool_pairs.iter().filter_map(|&(a, b)| match home {
        h if h == a => Some(b),
        h if h == b => Some(a),
        _ => None,
    }));
    let mut c = 0.0;
    for i in 0..w.animals.pools.len() {
        let (species, slot) = (w.animals.pools[i].species, w.animals.pools[i].slot);
        let eaten = |d: &AnimalDef| def.eats_animals.contains(&d.name);
        if !slots.contains(&slot) || !w.animals.defs.get(species as usize).is_some_and(eaten) {
            continue;
        }
        let heads = w.animals.pools[i].heads().max(0.0);
        let n = (per_day * heads / (heads + 1.0) * DT_S / 86_400.0).min(heads);
        let took = w.animals.pools[i].take_heads(n);
        c += took;
        // whole animals in the day's count, by chance
        w.animals.species_today_mut(species).crab_took((n + rng.unit()).floor() as u64, took);
    }
    c
}

/// The crabs' bites of a step, in forager order: a crab that nips and has come to a coral
/// touches it (the cell and those of its colony beside it, whose polyps then pull in by the
/// coral's own rule) and bites after a delay drawn in `bite_delay_s`. The bite takes `nip_c`
/// (less for a small crab) times the mean extension of the living cells touched, from each by its extension, of host
/// carbon, and the same share of each cell's symbionts down to `sym_remnant`; it goes into the
/// crab's gut. A colony or cell that is gone or dead by then gives nothing. The bite ends the
/// choice.
pub(crate) fn crabs_nip(w: &mut World, foragers: &mut [Forager]) {
    for f in foragers {
        let Some(def) = w.animals.defs.get(f.a.species as usize) else { continue };
        let Some(cd) = &def.crab else { continue };
        let Some(c) = f.crab.as_deref_mut().filter(|c| c.opt == Opt::Nip && !c.done) else { continue };
        match &mut c.bite {
            None => {
                let reach = if f.blocked { claws(def, cd, &f.a) } else { TOUCH_FINE };
                let Some(k) = coral_near(w, &f.a, reach) else { continue };
                let (least, most) = cd.bite_delay_s;
                let u = Rng::new(w.cfg.seed ^ SALT_BITE, w.step, f.a.id).unit();
                c.bite = Some(Bite { colony: k.colony, x: k.x, y: k.y, in_s: least + u * (most - least) });
                if let Some((i, cells)) = bitten(w, k.colony, k.x, k.y) {
                    for kc in cells {
                        w.corals.colonies[i].cells[kc].touch = 1.0;
                    }
                }
            }
            Some(b) => {
                b.in_s -= DT_S;
                if b.in_s <= 0.0 {
                    // a claw's bite grows with its area
                    let nip_c = appetite(def, &f.a) * cd.nip_c * speed_scale(f.a.c, def.body.c_adult).powi(2);
                    let b = *b;
                    let lost_c = bite(w, &b, nip_c);
                    (c.done, c.bite) = (true, None);
                    c.gut_c += lost_c;
                    if lost_c > 0.0 {
                        w.events.push(Event::CoralNipped { crab: f.a.id, colony: b.colony, step: w.step, lost_c });
                    }
                }
            }
        }
    }
}

/// The living cells a bite at (x, y) of the colony `id` takes from, that cell and those beside
/// it, with the colony's index; `None` where that cell is no more.
fn bitten(w: &World, id: u32, x: u16, y: u16) -> Option<(usize, Vec<usize>)> {
    let i = w.corals.colonies.iter().position(|c| c.id == id && c.alive)?;
    let cells = &w.corals.colonies[i].cells;
    cells.iter().find(|k| (k.x, k.y) == (x, y) && k.host_c > 0.0)?;
    let near = |k: &CoralCell| k.host_c > 0.0 && k.x.abs_diff(x) + k.y.abs_diff(y) <= 1;
    Some((i, (0..cells.len()).filter(|&kc| near(&cells[kc])).collect()))
}

/// Takes the bite `b` out of its colony (`crabs_nip`); what it took, mol C.
fn bite(w: &mut World, b: &Bite, nip_c: f64) -> f64 {
    let Some((i, cells)) = bitten(w, b.colony, b.x, b.y) else { return 0.0 };
    let colony = &mut w.corals.colonies[i];
    let Some(sp) = w.corals.species.get(colony.species as usize) else { return 0.0 };
    let sym_floor = sp.body.sym_remnant * sp.body.sym_c_m2 * colony.patch_area_m2(sp);
    let mut lost = 0.0;
    for &kc in &cells {
        let cell = &mut colony.cells[kc];
        let host = (nip_c * f64::from(cell.ext) / cells.len() as f64).min(cell.host_c);
        let sym = (cell.sym_c * host / cell.host_c).min((cell.sym_c - sym_floor).max(0.0));
        cell.host_c -= host;
        cell.sym_c -= sym;
        lost += host + sym;
    }
    lost
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::senses::tests::above_rock;
    use crate::config::FINE;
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
        let (slot, way) = nearest_shelter(&w, &cache, &f.a, 40, &[]).unwrap();
        let (x, y) = way.last().map(|p| (f32::from(p.x) + 0.5, f32::from(p.y) + 0.5)).unwrap();
        w.animals.foragers[0].crab.as_mut().unwrap().home = Some(slot);
        (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y) = (x, y);
        assert_eq!(senses(&w, id)[CIN_HOME_DISTANCE], 0.0);
        w.animals.foragers[0].a.x += 10.0;
        assert!((senses(&w, id)[CIN_HOME_DISTANCE] - 0.1).abs() < 0.02);
    }

    /// A grown crab standing at `p`.
    fn crab_at(w: &World, p: Place) -> Forager {
        let def = &w.animals.defs[5];
        let mut f = Forager::of(def, 5, 9_000);
        (f.a.x, f.a.y, f.a.layer) = (f32::from(p.x) + 0.5, f32::from(p.y) + 0.5, p.layer());
        (f.a.on_face, f.a.on_glass, f.a.on_surface) = (p.side == Side::Face, p.side == Side::Glass, true);
        f.a.reserve = 0.5 * def.body.reserve_max * def.body.c_adult;
        f
    }

    /// The places on the sand of the side `side`.
    fn on_sand(w: &World, side: Side) -> Vec<Place> {
        let layer = if side == Side::Rock { Layer3::Rock } else { Layer3::Front };
        let (fw, fh) = (w.grid.w * FINE, w.grid.h * FINE);
        let sand = |&(x, y): &(usize, usize)| matches!(where_is(w, layer, x, y), Spot::Surface { slot } if slot != usize::MAX && !is_rock(w, slot as u32));
        (0..fw * fh).map(|i| (i % fw, i / fw)).filter(sand).map(|(x, y)| Place { side, x: x as u16, y: y as u16 }).collect()
    }

    #[test]
    fn a_shelter_is_rock_in_reach_and_free() {
        let w = crate::testutil::small_world(3);
        let cache = w.build_cache();
        let found = on_sand(&w, Side::Rock).into_iter().find_map(|p| {
            let f = crab_at(&w, p);
            nearest_shelter(&w, &cache, &f.a, SHELTER_WITHIN, &[]).filter(|(_, way)| way.len() > 5).map(|s| (f, s))
        });
        let (f, (slot, way)) = found.expect("a shelter some way off");
        assert!(is_rock(&w, slot) && way.len() <= HOME_FAR + 1);
        assert_eq!(nearest_shelter(&w, &cache, &f.a, 1, &[]), None, "none so near");
        assert_ne!(nearest_shelter(&w, &cache, &f.a, SHELTER_WITHIN, &[slot]).map(|s| s.0), Some(slot), "another where that is taken");
    }

    // (both in a small world whose sand has steps of a cell, at which a crab heading straight stays)
    #[test]
    fn a_crab_gets_over_ledges_to_its_shelter() {
        let w = crate::testutil::small_world(8);
        let cache = w.build_cache();
        let mut tried = 0;
        for size in [1.0, 0.01] {
            for p in [Side::Rock, Side::Front].into_iter().flat_map(|side| on_sand(&w, side)).step_by(7) {
                let mut f = crab_at(&w, p);
                f.a.c *= size;
                if nearest_shelter(&w, &cache, &f.a, SHELTER_WITHIN, &[]).is_none() {
                    continue;
                }
                tried += 1;
                for _ in 0..if size < 1.0 { 60 } else { 30 } {
                    let o = crab_decide(&w, &cache, &w.animals.defs[5], &mut f, 0.0);
                    if f.crab.as_ref().unwrap().hidden {
                        break;
                    }
                    crate::animal::crawl::move_forager(&w, &mut f, &o, DT_S);
                }
                assert!(f.crab.as_ref().unwrap().hidden, "size {size}: from {p:?} it came to {:?}", Place::of(&w, &f.a));
            }
        }
        assert!(tried > 20, "{tried}");
    }

    #[test]
    fn a_male_gets_over_ledges_to_a_female() {
        let mut w = crate::testutil::small_world(8);
        w.animals.foragers.clear();
        let cache = w.build_cache();
        let sand = on_sand(&w, Side::Rock);
        let site = shelters(&w).into_iter().find(|s| s.1).expect("a shelter in the face");
        let mut her = crab_at(&w, Place { side: Side::Face, x: site.2, y: site.3 });
        her.crab.as_mut().unwrap().receptive = true;
        let (x, y) = (her.a.x, her.a.y);
        w.animals.foragers.push(her);
        let near: Vec<Place> = sand.into_iter().filter(|p| (f32::from(p.x) - x).hypot(f32::from(p.y) - y) < 90.0).step_by(7).collect();
        assert!(near.len() > 1, "{}", near.len());
        for p in near {
            let mut f = crab_at(&w, p);
            (f.a.id, f.a.female, f.a.stage) = (9_001, false, w.animals.defs[5].stages.len() as u8 - 1);
            let met = (0..60).any(|_| {
                f.crab.as_mut().unwrap().opt = Opt::Mate;
                let o = crab_decide(&w, &cache, &w.animals.defs[5], &mut f, 0.0);
                crate::animal::crawl::move_forager(&w, &mut f, &o, DT_S);
                f.a.layer == Layer3::Rock && (f.a.x - x).hypot(f.a.y - y) <= 2.0
            });
            assert!(met, "from {p:?} it came to {:?}", Place::of(&w, &f.a));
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

    /// The crab does `opt`, chosen just now.
    pub(crate) fn set_to(w: &mut World, id: u64, opt: Opt) {
        let c = w.animals.foragers.iter_mut().find(|f| f.a.id == id).unwrap().crab.as_mut().unwrap();
        (c.opt, c.opt_s) = (opt, 0.0);
    }

    /// `n` steps of the crab alone in the still world.
    pub(crate) fn walk(w: &mut World, id: u64, n: usize) -> [f32; S_OUT] {
        let cache = w.build_cache();
        let k = w.animals.foragers.iter().position(|f| f.a.id == id).unwrap();
        let mut o = [0.0; S_OUT];
        for _ in 0..n {
            let mut f = w.animals.foragers[k].clone();
            o = crab_decide(w, &cache, &w.animals.defs[5], &mut f, DT_S);
            crate::animal::crawl::move_forager(w, &mut f, &o, DT_S);
            w.animals.foragers[k] = f;
            w.step += 1;
        }
        o
    }

    #[test]
    fn a_crab_with_the_shelter_option_goes_home_and_hides() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        let cache = w.build_cache();
        let (near, _) = nearest_shelter(&w, &cache, &w.animals.foragers[0].a, 60, &[]).expect("a hole near it");
        let (home, way) = nearest_shelter(&w, &cache, &w.animals.foragers[0].a, 60, &[near]).expect("another");
        assert!(way.len() > 5, "some way off");
        w.animals.foragers[0].crab.as_mut().unwrap().home = Some(home);
        assert!(!crab(&w, id).crab.as_ref().unwrap().hidden);
        walk(&mut w, id, 60);
        let c = crab(&w, id).crab.as_ref().unwrap();
        assert!(c.hidden && c.home == Some(home), "{:?} {:?}", c.hidden, c.home);
        assert_eq!(senses(&w, id)[CIN_HOME_DISTANCE], 0.0);
        // coming out it is seen again
        set_to(&mut w, id, Opt::Explore);
        walk(&mut w, id, 1);
        assert!(!crab(&w, id).crab.as_ref().unwrap().hidden);
    }

    #[test]
    fn a_crab_takes_a_new_home_when_its_own_is_gone() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        w.animals.foragers[0].crab.as_mut().unwrap().home = Some(u32::MAX);
        walk(&mut w, id, 1);
        let home = crab(&w, id).crab.as_ref().unwrap().home.expect("rock is near");
        assert!(shelter(&w.build_cache(), home).is_some() && is_rock(&w, home));
    }

    #[test]
    fn a_blocked_crab_lets_go_after_12_steps() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        set_to(&mut w, id, Opt::Explore);
        let cache = w.build_cache();
        let mut f = w.animals.foragers[0].clone();
        for i in 1..=12 {
            f.blocked = true;
            let o = crab_decide(&w, &cache, &w.animals.defs[5], &mut f, DT_S);
            assert_eq!(o[SOUT_HOLD], if i < 12 { 1.0 } else { 0.0 }, "step {i}");
        }
        assert_eq!(f.state.blocked_steps, 0);
    }

    #[test]
    fn a_harmed_crab_drops_what_it_does() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        set_to(&mut w, id, Opt::Explore);
        let at = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        let c = w.animals.foragers[0].crab.as_mut().unwrap();
        (c.opt_s, c.at) = (50.0, at);
        let cache = w.build_cache();
        let after = |harm: f32| {
            let mut f = w.animals.foragers[0].clone();
            f.a.harm = harm;
            crab_decide(&w, &cache, &w.animals.defs[5], &mut f, DT_S);
            f.crab.unwrap().opt_s
        };
        assert_eq!(after(0.04), 60.0, "a scratch");
        assert_eq!(after(0.06), 10.0, "it chose anew");
    }

    #[test]
    fn a_choice_holds_until_it_ends() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        // particles in all the rock's and sand's pores: a new tank's film is too thin
        let water = w.build_cache().vol.pore_water_m3.clone();
        for (c, v) in w.pore.f[crate::fields::Field::PomC as usize].iter_mut().zip(water) {
            *c = v;
        }
        let x = senses(&w, id);
        assert!(x[CIN_FOOD_HERE] > NO_FOOD, "food: {}", x[CIN_FOOD_HERE]);
        set_to(&mut w, id, Opt::Graze);
        let o = walk(&mut w, id, 5);
        let c = crab(&w, id).crab.as_ref().unwrap();
        assert_eq!((c.opt, c.opt_s, o[SOUT_EAT]), (Opt::Graze, 50.0, 1.0));
        // the longest a choice holds
        w.animals.foragers[0].crab.as_mut().unwrap().opt_s = 600.0;
        walk(&mut w, id, 1);
        assert_eq!(crab(&w, id).crab.as_ref().unwrap().opt_s, 10.0);
        // no prey: the hunt is over after a minute
        w.animals.list.clear();
        set_to(&mut w, id, Opt::Hunt);
        w.animals.foragers[0].crab.as_mut().unwrap().lack_s = 0.0;
        walk(&mut w, id, 5);
        assert_eq!(crab(&w, id).crab.as_ref().unwrap().opt_s, 50.0);
        walk(&mut w, id, 1);
        assert_eq!(crab(&w, id).crab.as_ref().unwrap().opt_s, 10.0);
        // nothing to nip: over at once
        set_to(&mut w, id, Opt::Nip);
        w.animals.foragers[0].crab.as_mut().unwrap().opt_s = 20.0;
        walk(&mut w, id, 1);
        assert_eq!(crab(&w, id).crab.as_ref().unwrap().opt_s, 10.0);
    }

    #[test]
    fn crab_choices_do_not_depend_on_the_thread_count() {
        let mut start = crate::testutil::small_world_with_copepods(3);
        let id = settle_crab(&mut start);
        set_to(&mut start, id, Opt::Explore);
        let run = |threads: usize| {
            let mut w = start.clone();
            rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| {
                for _ in 0..20 {
                    w.step();
                }
            });
            w
        };
        let (one, four) = (run(1), run(4));
        assert!(one.to_bytes() == four.to_bytes());
        let (was, is) = (crab(&start, id), crab(&one, id));
        assert!((was.a.x, was.a.y) != (is.a.x, is.a.y), "it walked");
        assert!(is.crab.as_ref().unwrap().opt_s > 0.0, "its own rule ran");
    }

    /// One body step of the crab in the world, by itself.
    pub(crate) fn digest(w: &mut World) -> bool {
        let cache = w.build_cache();
        let mut f = w.animals.foragers.remove(0);
        let lives = w.forager_body(&cache, &mut f, 0.0, 0.0, 1.0, 60.0);
        w.animals.foragers.insert(0, f);
        lives
    }

    #[test]
    fn a_meal_is_digested_rewarded_and_conserved() {
        let mut w = crate::testutil::small_world(3);
        settle_crab(&mut w);
        w.animals.foragers[0].crab.as_mut().unwrap().gut_c = 1.0e-5;
        let (before, reserve) = (w.inventory(), w.animals.foragers[0].a.reserve);
        assert!(digest(&mut w));
        let f = &w.animals.foragers[0];
        let c = f.crab.as_ref().unwrap();
        assert_eq!(c.gut_c, 0.0);
        // 0.7 of it assimilated, less a minute's breathing
        assert!((f.a.reserve - reserve - 0.7e-5).abs() < 0.05e-5, "{}", f.a.reserve - reserve);
        assert!(c.mind.reward > 0.0 && c.reward_today == f64::from(c.mind.reward));
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn being_out_costs_more_than_sheltering() {
        let after = |hidden: bool| {
            let mut w = crate::testutil::small_world(3);
            settle_crab(&mut w);
            w.animals.foragers[0].crab.as_mut().unwrap().hidden = hidden;
            for _ in 0..12 {
                digest(&mut w);
            }
            (w.animals.foragers[0].a.reserve, w.animals.foragers[0].crab.as_ref().unwrap().mind.reward)
        };
        let ((r_in, v_in), (r_out, v_out)) = (after(true), after(false));
        assert!(r_out < r_in && v_out < v_in && v_in < 0.0);
        assert!((v_out / v_in - 2.0).abs() < 0.01, "twice as fast: {v_out} {v_in}");
    }

    #[test]
    fn reward_counts_gain_harm_and_stress_in_days_of_upkeep() {
        let def = &crate::animal::species::built_in_animals()[5];
        let drives = def.crab.as_ref().unwrap().seed;
        let day = def.body.resp_25 * def.body.c_adult;
        let v = |c: f64, harm: f32, stress: f32| crab_reward(def, &drives, c, harm, stress, 86_400.0);
        assert!((v(2.0 * day, 0.0, 0.0) - 2.0).abs() < 1e-6);
        assert!((v(0.0, 0.1, 0.0) + 0.1 * drives.w_harm).abs() < 1e-6);
        assert!((v(0.0, 0.0, 0.5) + 0.5 * drives.w_stress).abs() < 1e-6);
        assert_eq!(v(0.0, -0.1, 0.0), 0.0, "healing is no reward");
    }

    #[test]
    fn a_crab_eats_by_its_own_taste() {
        let meal = |particles: f32| {
            let mut w = crate::testutil::small_world(3);
            settle_crab(&mut w);
            for s in &mut w.reg.strains {
                s.pore_c.fill(0.0);
                s.pool_c = 0.0;
            }
            let water = w.build_cache().vol.pore_water_m3.clone();
            for (f, share) in [(crate::fields::Field::PomC, 1.0), (crate::fields::Field::PomN, 0.15), (crate::fields::Field::PomP, 0.01)] {
                for (c, v) in w.pore.f[f as usize].iter_mut().zip(&water) {
                    *c = v * share;
                }
            }
            let c = w.animals.foragers[0].crab.as_mut().unwrap();
            (c.genome.diet[2], c.genome.diet[3]) = (particles, particles);
            let tasted = {
                let f = &w.animals.foragers[0];
                sense_crab(&w, &w.build_cache(), &w.animals.defs[5], f)[CIN_FOOD_HERE]
            };
            let cache = w.build_cache();
            let mut f = w.animals.foragers.remove(0);
            w.forager_body(&cache, &mut f, 1.0, 0.0, 1.0, 60.0);
            (w.animals.today.eaten_c, tasted)
        };
        assert_eq!(meal(0.0), (0.0, 0.0));
        let (ate, tasted) = meal(1.0);
        assert!(ate > 0.0 && tasted > 0.0, "{ate} {tasted}");
    }

    #[test]
    fn a_crab_taken_out_takes_its_gut_with_it() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        w.animals.foragers[0].crab.as_mut().unwrap().gut_c = 1.0e-4;
        let before = w.inventory();
        w.apply(crate::equipment::Command::RemoveAnimal { id }).unwrap();
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn a_crab_on_the_rock_s_face_reaches_corals_of_both_layers() {
        let mut w = crate::testutil::coral_world(3);
        let id = settle_crab(&mut w);
        for k in 0..w.corals.colonies.len() {
            let c = &w.corals.colonies[k];
            let cell = c.cells.iter().find(|k| k.host_c > 0.0).unwrap();
            let (at, colony) = ((f32::from(cell.x) + 0.5, f32::from(cell.y) + 0.5), c.id);
            let a = &mut w.animals.foragers[0].a;
            (a.x, a.y, a.layer, a.on_face) = (at.0, at.1, Layer3::Rock, true);
            assert_eq!(coral_near(&w, &crab(&w, id).a, 4.0).unwrap().colony, colony);
        }
    }

    /// A small world with one hunting crab whose every strike lands, and its place.
    pub(crate) fn sure_hunter() -> (World, f32, f32) {
        let mut w = crate::testutil::small_world(3);
        w.animals.list.clear();
        w.animals.foragers.clear();
        let id = settle_crab(&mut w);
        set_to(&mut w, id, Opt::Hunt);
        let cd = w.animals.defs[5].crab.as_mut().unwrap();
        (cd.strike_per_s, cd.crack_per_s) = (1.0e3, 1.0e3);
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        (w, x, y)
    }

    pub(crate) fn hunt(w: &mut World) {
        let cache = w.build_cache();
        let mut all = std::mem::take(&mut w.animals.foragers);
        let mut outs = vec![[0.0; S_OUT]; all.len()];
        crabs_hunt(w, &cache, &mut all, &mut outs);
        assert_eq!(all.len(), outs.len());
        w.animals.foragers = all;
    }

    #[test]
    fn a_strike_takes_the_nearest_and_books_it() {
        let (mut w, x, y) = sure_hunter();
        w.animals.list.push(crate::animal::tests::animal(900, x + 3.5, y));
        w.animals.list.push(crate::animal::tests::animal(901, x + 1.0, y));
        w.animals.list.push(crate::animal::tests::animal(902, x + 4.5, y));
        let (before, c) = (w.inventory(), w.animals.list[1].carbon());
        hunt(&mut w);
        assert_eq!(w.animals.list.iter().map(|a| a.id).collect::<Vec<_>>(), [900, 902], "the nearest, one a step");
        let crab = w.animals.foragers[0].crab.as_ref().unwrap();
        assert!(crab.done && crab.gut_c == c);
        let real = w.animals.represented(0);
        let day = *w.animals.species_today_mut(0);
        assert_eq!((day.caught, day.by_crabs, day.by_crabs_c), (real, real, c), "told apart from the corals' catch");
        assert!(w.drift_since(before) < 1e-15);
        // the hunt is over: it takes no second one
        hunt(&mut w);
        assert_eq!(w.animals.list.len(), 2);
        // out of reach, or not hunting: nothing
        w.animals.list.remove(0);
        w.animals.foragers[0].crab.as_mut().unwrap().done = false;
        hunt(&mut w);
        assert_eq!(w.animals.list.len(), 1);
    }

    #[test]
    fn prey_is_never_booked_twice() {
        // copepods that touch a coral that surely catches, in reach of a crab that surely strikes
        let mut w = crate::testutil::coral_world(3);
        w.animals.list.clear();
        w.animals.foragers.clear();
        let id = settle_crab(&mut w);
        set_to(&mut w, id, Opt::Hunt);
        w.animals.defs[5].crab.as_mut().unwrap().strike_per_s = 1.0e3;
        w.corals.species[0].body.catch_copepods = 1.0e9;
        w.corals.colonies.truncate(1);
        for c in &mut w.corals.colonies[0].cells {
            c.ext = 1.0;
        }
        let ((x, y), _) = beside_a_coral(&w);
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y) = (x, y);
        for id in 900..903 {
            w.animals.list.push(crate::animal::tests::animal(id, x, y));
        }
        let before = w.inventory();
        let alive = [0];
        let env = crate::coral::body::PatchEnv {
            light: [0.0; crate::light::N_BANDS],
            flow_m_s: 0.0,
            conc: [0.0; crate::fields::N_FIELDS],
            drift_c: 0.0,
            temp_c: 25.0,
            omega: 1.0,
            area_m2: 1.0e-5,
            crown_m2: 0.0,
            in_reach: false,
            prey_c: 0.0,
        };
        let envs = vec![vec![env; w.corals.colonies[0].cells.len()]];
        hunt(&mut w);
        let gut = w.animals.foragers[0].crab.as_ref().unwrap().gut_c;
        let coral: f64 = w.catch_animals(&alive, &envs, 60.0)[0].iter().map(|p| p.1).sum();
        let one = crate::animal::tests::animal(0, x, y).carbon();
        assert!((gut - one).abs() < 1e-18 && (coral - 2.0 * one).abs() < 1e-18, "{gut} {coral} {one}");
        assert!(w.animals.list.is_empty());
        // what the coral caught is on its way into its tissue: counted here by hand
        let mut now = w.inventory();
        now.add(crate::inventory::biomass_elements().scaled(coral));
        assert!(now.rel_diff(before) < 1e-12);
    }

    #[test]
    fn a_hidden_crab_eats_from_its_pools() {
        let (mut w, ..) = sure_hunter();
        w.animals.pools.clear();
        let id = w.animals.foragers[0].a.id;
        set_to(&mut w, id, Opt::Shelter);
        walk(&mut w, id, 60);
        let c = w.animals.foragers[0].crab.as_ref().unwrap();
        let home = c.home.unwrap();
        assert!(c.hidden);
        let cache = w.build_cache();
        let beside = cache.pool_pairs.iter().find_map(|&(a, b)| (a == home).then_some(b).or((b == home).then_some(a))).unwrap();
        let far = cache.pool_sites.iter().map(|s| s.slot).find(|s| *s != home && !cache.pool_pairs.iter().any(|&p| p == (home.min(*s), home.max(*s)))).unwrap();
        for slot in [home, beside, far] {
            let mut p = crate::animal::pool::Pool::new(0, slot, crate::animal::rule::starting_dials(&w.animals.defs[0].dials));
            p.adult = crate::animal::pool::Heads { n: 9.0, c: 9.0e-8, reserve: 0.0, harm: 0.0 };
            w.animals.pools.push(p);
        }
        w.animals.pools.sort_by_key(|p| p.slot);
        let before = w.inventory();
        hunt(&mut w);
        // 2 a day × 9/10, for ten seconds
        let want = 2.0 * 0.9 * DT_S / 86_400.0;
        for p in &w.animals.pools {
            let took = 9.0 - p.heads();
            assert!((took - if p.slot == far { 0.0 } else { want }).abs() < 1e-9, "{took} at {}", p.slot);
        }
        let c = w.animals.foragers[0].crab.as_ref().unwrap();
        assert!((c.gut_c - 2.0 * want * 1.0e-8).abs() < 1e-16 && !c.done, "it goes on sheltering");
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn a_young_snail_can_be_cracked_a_grown_one_not() {
        let (mut w, x, y) = sure_hunter();
        w.animals.foragers.insert(0, crate::animal::tests::forager(900, x + 1.0, y));
        hunt(&mut w);
        assert_eq!(w.animals.foragers.len(), 2, "a grown snail is safe");
        w.animals.foragers[0].a.stage = 0;
        let (before, snail) = (w.inventory(), w.animals.foragers[0].clone());
        hunt(&mut w);
        assert_eq!(w.animals.foragers.len(), 1);
        assert_eq!(w.animals.foragers[0].crab.as_ref().unwrap().gut_c, snail.a.carbon());
        let shell = w.animals.shells.last().unwrap();
        assert_eq!((shell.shell_mol, shell.species, shell.x), (snail.shell_mol, 1, snail.a.x));
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn the_catch_is_digested_in_the_world_s_step() {
        let (mut w, x, y) = sure_hunter();
        // (a snail: a copepod in the water drifts out of reach within a step)
        w.animals.foragers.push(crate::animal::tests::forager(900, x, y));
        w.animals.foragers[1].a.stage = 0;
        w.animals.foragers[1].a.c *= 1.0e-3;
        let before = w.inventory();
        let mut ate = 0.0;
        for _ in 0..7 {
            w.step();
            ate += f64::from(u8::from(w.animals.species_today_mut(5).eaten_c > 0.0));
        }
        assert_eq!(w.animals.foragers.len(), 1, "cracked");
        assert!(ate > 0.0);
        assert!(w.drift_since(before) < 1e-9);
    }

    /// A crab that nips beside the only coral, all of whose polyps are out to `ext`.
    fn nipper(ext: f32) -> World {
        let mut w = crate::testutil::coral_world(3);
        w.corals.colonies.truncate(1);
        w.animals.foragers.clear();
        let id = settle_crab(&mut w);
        set_to(&mut w, id, Opt::Nip);
        let ((x, y), _) = beside_a_coral(&w);
        (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y) = (x as f32 + 0.5, y as f32 + 0.5);
        for c in &mut w.corals.colonies[0].cells {
            c.ext = ext;
        }
        w
    }

    fn nip(w: &mut World) {
        let mut all = std::mem::take(&mut w.animals.foragers);
        crabs_nip(w, &mut all);
        w.animals.foragers = all;
        w.step += 1;
    }

    /// The crab's state, touching.
    fn state(w: &World) -> &CrabState {
        w.animals.foragers[0].crab.as_ref().unwrap()
    }
    fn state_mut(w: &mut World) -> &mut CrabState {
        w.animals.foragers[0].crab.as_mut().unwrap()
    }

    #[test]
    fn the_bite_comes_after_the_delay_and_is_conserved() {
        let mut w = nipper(1.0);
        let (before, tissue) = (w.inventory(), w.corals.colonies[0].tissue_c());
        nip(&mut w);
        let b = state(&w).bite.expect("it touched the coral");
        assert!((10.0..=30.0).contains(&b.in_s), "{}", b.in_s);
        let touched = w.corals.colonies[0].cells.iter().filter(|c| c.touch == 1.0).count();
        assert!((1..=5).contains(&touched), "{touched} cells feel it");
        let mut steps = 0;
        while !state(&w).done {
            assert_eq!(w.corals.colonies[0].tissue_c(), tissue, "no loss before");
            nip(&mut w);
            steps += 1;
        }
        assert_eq!(steps, (b.in_s / DT_S).ceil() as i32);
        let (gut, nip_c) = (state(&w).gut_c, w.animals.defs[5].crab.as_ref().unwrap().nip_c);
        assert!(gut > nip_c * (1.0 - 1e-9), "host and symbionts: {gut}");
        assert!((tissue - w.corals.colonies[0].tissue_c() - gut).abs() < 1e-15);
        assert!(w.drift_since(before) < 1e-12);
        let id = w.animals.foragers[0].a.id;
        assert!(matches!(w.events.last(), Some(Event::CoralNipped { crab, lost_c, .. }) if *crab == id && *lost_c == gut));
        nip(&mut w);
        assert_eq!(state(&w).gut_c, gut, "one bite a choice");
    }

    /// The first crab's reserve set to `share` of the fullest.
    fn fill(w: &mut World, share: f64) {
        let most = w.animals.defs[5].body.reserve_max;
        let a = &mut w.animals.foragers[0].a;
        a.reserve = share * most * a.c;
    }

    #[test]
    fn appetite_falls_as_the_reserve_fills() {
        let mut w = crate::testutil::small_world(3);
        settle_crab(&mut w);
        for (share, want) in [(0.0, 1.0), (0.8, 1.0), (0.9, 0.5), (1.0, 0.0), (1.2, 0.0)] {
            fill(&mut w, share);
            let got = appetite(&w.animals.defs[5], &w.animals.foragers[0].a);
            assert!((got - want).abs() < 1e-9 && (0.0..=1.0).contains(&got), "{share}: {got}");
        }
        (w.animals.foragers[0].a.c, w.animals.foragers[0].a.reserve) = (0.0, 0.0);
        assert_eq!(appetite(&w.animals.defs[5], &w.animals.foragers[0].a), 0.0);
    }

    #[test]
    fn a_full_crab_catches_nothing() {
        let (mut w, x, y) = sure_hunter();
        w.animals.list.push(crate::animal::tests::animal(900, x + 1.0, y));
        fill(&mut w, 1.0);
        hunt(&mut w);
        assert_eq!(w.animals.list.len(), 1);
        assert!(state(&w).gut_c == 0.0 && !state(&w).done);
        assert_eq!(w.animals.species_today_mut(0).by_crabs, 0);
        fill(&mut w, 0.5);
        hunt(&mut w);
        assert!(w.animals.list.is_empty() && state(&w).done);
    }

    #[test]
    fn a_nearly_full_crab_leaves_what_it_has_no_room_for() {
        let caught = |share: f64, prey: &[(u64, f32, f64)]| {
            let (mut w, x, y) = sure_hunter();
            for &(id, off, c) in prey {
                let mut a = crate::animal::tests::animal(id, x + off, y);
                (a.c, a.reserve) = (c, 0.0);
                w.animals.list.push(a);
            }
            fill(&mut w, share);
            hunt(&mut w);
            let left: Vec<u64> = w.animals.list.iter().map(|a| a.id).collect();
            prey.iter().map(|p| p.0).filter(|id| !left.contains(id)).collect::<Vec<_>>()
        };
        // of 1.2e-3 mol C it lacks 3.6e-5; 0.7 of what it eats is built in
        let (large, small) = ((900, 1.0, 7.0e-5), (901, 2.0, 2.0e-7));
        assert!(caught(0.97, &[large]).is_empty());
        assert_eq!(caught(0.97, &[large, small]), [901], "the nearest it has room for");
        assert_eq!(caught(0.5, &[large, small]), [900], "a hungry one takes the nearest");
    }

    /// A crab that is sure to strike, and a bought slug beside it with `store` of its stinging cells.
    fn hunter_and_slug(store: f64) -> World {
        let (mut w, x, y) = sure_hunter();
        crate::animal::berghia::add(&mut w, Layer3::Rock, false, x as u16 + 1, y as u16).unwrap();
        let c = w.animals.foragers.last_mut().unwrap().slug.as_mut().unwrap();
        (c.gut, c.store) = ([1e-6, 1e-7, 1e-8], store);
        w.ledger.imported.add(crate::food::food_elements([1e-6, 1e-7, 1e-8]));
        w
    }

    #[test]
    fn a_crab_lets_go_of_a_slug_full_of_stinging_cells_and_eats_an_empty_one() {
        for (store, eaten) in [(1.0, false), (0.1, true)] {
            let mut w = hunter_and_slug(store);
            let before = w.inventory();
            // (in its shelter it is safe)
            w.animals.foragers[1].slug.as_mut().unwrap().hidden = true;
            hunt(&mut w);
            assert!(w.animals.foragers.len() == 2 && w.animals.foragers[0].a.harm == 0.0);
            w.animals.foragers[1].slug.as_mut().unwrap().hidden = false;
            hunt(&mut w);
            assert_eq!(w.animals.foragers.len(), if eaten { 1 } else { 2 });
            assert!(state(&w).done && state(&w).mind.reward < 0.0);
            assert_eq!((w.animals.foragers[0].a.harm, state(&w).gut_c > 0.0), (0.0, eaten));
            if !eaten {
                assert!((w.animals.foragers[1].slug.as_ref().unwrap().store - 0.75).abs() < 1e-12);
            }
            assert!(w.drift_since(before) < 1e-12);
        }
    }

    #[test]
    fn a_stung_crab_learns_to_leave_slugs_and_still_takes_other_prey() {
        let mut w = hunter_and_slug(1.0);
        let mut tries = 0;
        for _ in 0..10 {
            state_mut(&mut w).done = false;
            hunt(&mut w);
            tries += u32::from(state(&w).done);
        }
        assert!((1..=2).contains(&tries) && w.animals.foragers.len() == 2, "{tries}");
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        w.animals.list.push(crate::animal::tests::animal(900, x + 1.5, y));
        state_mut(&mut w).done = false;
        hunt(&mut w);
        assert!(w.animals.list.is_empty());
        // days later it has half forgotten
        w.animals.foragers[0].prey.fade(6.0 * 86_400.0);
        (state_mut(&mut w).done, state_mut(&mut w).gut_c) = (false, 0.0);
        hunt(&mut w);
        assert!(state(&w).done && state(&w).gut_c == 0.0);
    }

    #[test]
    fn a_hunting_crab_eats_a_spiral_in_reach() {
        let (mut w, x, y) = sure_hunter();
        let at = crate::animal::nursery::Spot { layer: Layer3::Rock, on_face: false, x: x as u16 + 1, y: y as u16 };
        crate::animal::nursery::tests::spiral(&mut w, at, 500.0, 1e6);
        w.ledger.imported.add(crate::inventory::biomass_elements().scaled(500.0 * 2.7e-8));
        let before = w.inventory();
        hunt(&mut w);
        assert!(w.animals.nursery.spirals.is_empty() && state(&w).done && (state(&w).gut_c - 1.35e-5).abs() < 1e-12);
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn a_full_crab_takes_nothing_from_the_pools() {
        let taken = |share: f64| {
            let (mut w, ..) = sure_hunter();
            let id = w.animals.foragers[0].a.id;
            set_to(&mut w, id, Opt::Shelter);
            walk(&mut w, id, 60);
            assert!(state(&w).hidden);
            let mut p = crate::animal::pool::Pool::new(0, state(&w).home.unwrap(), crate::animal::rule::starting_dials(&w.animals.defs[0].dials));
            p.adult = crate::animal::pool::Heads { n: 9.0, c: 9.0e-8, reserve: 0.0, harm: 0.0 };
            w.animals.pools = vec![p];
            w.animals.foragers[0].crab.as_mut().unwrap().gut_c = 0.0;
            fill(&mut w, share);
            let heads = |w: &World| w.animals.pools.iter().map(|p| p.heads()).sum::<f64>();
            let before = heads(&w);
            hunt(&mut w);
            (before - heads(&w), state(&w).gut_c)
        };
        assert_eq!(taken(1.0), (0.0, 0.0));
        let (heads, gut) = taken(0.5);
        assert!(heads > 0.0 && gut > 0.0, "{heads} {gut}");
    }

    #[test]
    fn a_full_crab_bites_without_taking() {
        let mut w = nipper(1.0);
        fill(&mut w, 1.0);
        let (before, tissue) = (w.inventory(), w.corals.colonies[0].tissue_c());
        (0..5).for_each(|_| nip(&mut w));
        assert!(w.corals.colonies[0].cells.iter().any(|c| c.touch == 1.0), "it feels the touch");
        assert_eq!(w.corals.colonies[0].tissue_c(), tissue);
        assert!(state(&w).done && state(&w).gut_c == 0.0);
        assert!(!w.events.iter().any(|e| matches!(e, Event::CoralNipped { .. })));
        assert!(w.drift_since(before) < 1e-12);
    }

    #[test]
    fn a_full_crab_grazes_nothing() {
        use crate::fields::Field;
        let eaten = |share: f64| {
            let mut w = crate::testutil::small_world(3);
            settle_crab(&mut w);
            w.animals.foragers[0].a.on_surface = true;
            for (f, c) in [(Field::PomC, 1.0e-3), (Field::PomN, 1.5e-4), (Field::PomP, 1.0e-5)] {
                w.pore.f[f as usize].iter_mut().for_each(|v| *v += c);
                w.pool[f as usize] += c;
            }
            fill(&mut w, share);
            let (cache, before) = (w.build_cache(), w.inventory());
            let mut f = w.animals.foragers.remove(0);
            assert!(w.forager_body(&cache, &mut f, 1.0, 0.0, 1.0, 60.0));
            w.animals.foragers.insert(0, f);
            assert!(w.drift_since(before) < 1e-12);
            w.animals.species_today_mut(5).eaten_c
        };
        assert_eq!(eaten(1.0), 0.0);
        assert!(eaten(0.5) > 0.0);
        assert!((eaten(0.9) / eaten(0.5) - 0.5).abs() < 1e-6, "half the appetite, half the meal");
    }

    #[test]
    fn a_closed_coral_loses_little() {
        let gut = |ext: f32| {
            let mut w = nipper(ext);
            for c in &mut w.corals.colonies[0].cells {
                c.sym_c = 0.0;
            }
            (0..5).for_each(|_| nip(&mut w));
            state(&w).gut_c
        };
        let ratio = gut(1.0) / gut(0.1);
        assert!((ratio - 10.0).abs() < 1e-6, "{ratio}");
    }

    #[test]
    fn a_bite_at_what_is_dead_or_gone_takes_nothing() {
        let gone: [fn(&mut World); 3] = [
            |w| w.corals.colonies[0].alive = false,
            |w| w.corals.colonies.clear(),
            |w| w.corals.colonies[0].cells.iter_mut().for_each(|c| c.host_c = 0.0),
        ];
        for go in gone {
            let mut w = nipper(1.0);
            nip(&mut w);
            assert!(state(&w).bite.is_some());
            go(&mut w);
            (0..4).for_each(|_| nip(&mut w));
            assert!(state(&w).done && state(&w).bite.is_none() && state(&w).gut_c == 0.0);
        }
    }

    #[test]
    fn a_coral_pulls_in_when_a_crab_touches_it() {
        // the corals' answers to a touch, of a network that has learnt to pull in
        let ext_after = |touch: bool| {
            let mut w = nipper(1.0);
            w.corals.colonies[0].behaviour = crate::coral::controller::CoralBehaviour::Network(crate::coral::brain::seeded_net(true));
            if touch {
                nip(&mut w);
            }
            let b = state(&w).bite;
            w.animals.foragers.clear();
            w.step = 0;
            for _ in 0..4 {
                w.step();
            }
            let mean = |w: &World| {
                let c = &w.corals.colonies[0].cells;
                c.iter().map(|k| k.ext).sum::<f32>() / c.len() as f32
            };
            (mean(&w), b.is_some())
        };
        let ((still, _), (touched, bit)) = (ext_after(false), ext_after(true));
        assert!(bit && touched < still, "{touched} against {still}");
    }

    /// A crab's senses at `hour` with half its reserve, near home, by day in the light.
    fn at_hour(hour: f64) -> [f32; N_CIN] {
        let mut x = [0.0; N_CIN];
        let a = hour / 12.0 * std::f64::consts::PI;
        (x[CIN_CLOCK_SIN], x[CIN_CLOCK_COS]) = (a.sin() as f32, a.cos() as f32);
        x[CIN_LIGHT] = if (9.0..18.5).contains(&hour) { 0.4 } else { 0.0 };
        (x[CIN_RESERVE], x[CIN_ADULT], x[CIN_ONE], x[CIN_FOOD_HERE]) = (0.5, 1.0, 1.0, 0.5);
        x
    }

    fn with(mut x: [f32; N_CIN], set: &[(usize, f32)]) -> [f32; N_CIN] {
        set.iter().for_each(|&(i, v)| x[i] = v);
        x
    }

    #[test]
    fn the_seed_rule_hides_by_day() {
        let noon = at_hour(12.0);
        assert_eq!(seed_rule(&noon), Opt::Shelter);
        assert_eq!(seed_rule(&with(noon, &[(CIN_PREY, 1.0), (CIN_MATE, 1.0)])), Opt::Shelter);
        assert_eq!(seed_rule(&with(noon, &[(CIN_RESERVE, 0.1)])), Opt::Graze, "unless it starves");
        assert_eq!(seed_rule(&at_hour(7.5)), Opt::Shelter, "home before the light");
        assert_eq!(seed_rule(&with(at_hour(23.0), &[(CIN_SOFT, 1.0)])), Opt::Shelter);
    }

    #[test]
    fn the_seed_rule_forages_by_night() {
        let night = at_hour(23.0);
        assert_eq!(seed_rule(&night), Opt::Graze);
        assert_eq!(seed_rule(&with(night, &[(CIN_PREY, 0.4)])), Opt::Hunt);
        assert_eq!(seed_rule(&with(night, &[(CIN_MATE, 1.0)])), Opt::Mate);
        let hungry = [(CIN_CORAL, 1.0), (CIN_SINCE_MEAL, 0.6), (CIN_RESERVE, 0.3)];
        assert_eq!(seed_rule(&with(night, &hungry)), Opt::Nip);
        assert_eq!(seed_rule(&with(night, &hungry[..1])), Opt::Graze, "a fed crab leaves corals alone");
        let bare = with(night, &[(CIN_FOOD_HERE, 0.0)]);
        assert_eq!(seed_rule(&bare), Opt::Explore);
        assert_eq!(seed_rule(&with(bare, &[(CIN_HOME_DISTANCE, 0.8)])), Opt::Shelter);
    }

    #[test]
    fn a_fed_young_crab_stays_in_at_night() {
        let young = with(at_hour(23.0), &[(CIN_ADULT, 0.0), (CIN_RESERVE, 0.7)]);
        assert_eq!(seed_rule(&young), Opt::Shelter);
        assert_eq!(seed_rule(&with(young, &[(CIN_PREY, 1.0), (CIN_RESERVE, 0.41)])), Opt::Shelter);
        assert_eq!(seed_rule(&with(young, &[(CIN_ADULT, 1.0)])), Opt::Graze, "a grown one forages");
    }

    #[test]
    fn a_hungry_young_crab_goes_out() {
        let young = with(at_hour(23.0), &[(CIN_ADULT, 0.0), (CIN_RESERVE, 0.4)]);
        assert_eq!(seed_rule(&young), Opt::Graze);
        assert_eq!(seed_rule(&with(young, &[(CIN_RESERVE, 0.0), (CIN_PREY, 0.4)])), Opt::Hunt);
        assert_eq!(seed_rule(&with(at_hour(12.0), &[(CIN_ADULT, 0.0), (CIN_RESERVE, 0.4)])), Opt::Shelter, "not by day");
    }

    #[test]
    fn an_adult_is_as_before() {
        // the rule as the first network was fitted to it in plan 5b
        let before = |x: &[f32; N_CIN]| {
            let starving = x[CIN_RESERVE] <= 0.2;
            let dawn = (-1.0..0.0).contains(&hours_past(x, SEED_LAMP_H.0));
            match () {
                () if x[CIN_SOFT] > 0.5 || (x[CIN_LIGHT] > SEED_DAY_LIGHT && !starving) => Opt::Shelter,
                () if x[CIN_MATE] > 0.0 => Opt::Mate,
                () if dawn && !starving => Opt::Shelter,
                () if x[CIN_PREY] > 0.3 => Opt::Hunt,
                () if x[CIN_CORAL] > 0.5 && x[CIN_SINCE_MEAL] > 0.5 && x[CIN_RESERVE] < 0.4 => Opt::Nip,
                () if x[CIN_FOOD_HERE] > SEED_FOOD => Opt::Graze,
                () if x[CIN_HOME_DISTANCE] > 0.5 => Opt::Shelter,
                () => Opt::Explore,
            }
        };
        let mut rng = Rng::new(9, 0, 0);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let mut x = at_hour(24.0 * rng.unit());
            for i in [CIN_RESERVE, CIN_SINCE_MEAL, CIN_PREY, CIN_CORAL, CIN_FOOD_HERE, CIN_HOME_DISTANCE] {
                x[i] = rng.unit() as f32;
            }
            x[CIN_MATE] = (rng.unit() as f32 - 0.8).max(0.0);
            assert_eq!(seed_rule(&x), before(&x));
            seen.insert(seed_rule(&x) as u8);
        }
        assert!(seen.len() >= 5, "the samples meet most of the rule: {seen:?}");
    }

    #[test]
    fn nibbling_in_its_shelter_does_not_feed_a_crab() {
        let mut w = crate::testutil::small_world_with_copepods(3);
        w.animals.foragers.clear(); // (the rock's own)
        let id = settle_crab(&mut w);
        w.animals.foragers[0].a.since_meal_s = 80_000.0;
        for _ in 0..24 {
            set_to(&mut w, id, Opt::Shelter);
            w.step();
        }
        let since = crab(&w, id).a.since_meal_s;
        assert!((79_000.0..=80_240.0).contains(&since), "{since}");
        assert!(senses(&w, id)[CIN_SINCE_MEAL] > 0.9);
    }

    #[test]
    fn a_crab_is_fed_by_as_much_time_as_its_food_lasts() {
        let mut w = crate::testutil::small_world(3);
        settle_crab(&mut w);
        let def = w.animals.defs[5].clone();
        // assimilated, it lasts a quarter of a day
        let meal = 0.25 * def.body.resp_25 * def.body.c_adult / def.body.assim;
        for (since, left) in [(80_000.0, 58_400.0), (300_000.0, 64_800.0), (3_600.0, 0.0)] {
            let f = &mut w.animals.foragers[0];
            f.a.since_meal_s = since;
            f.crab.as_mut().unwrap().gut_c = meal;
            assert!(digest(&mut w));
            assert!((w.animals.foragers[0].a.since_meal_s - left).abs() < 1.0, "{}", w.animals.foragers[0].a.since_meal_s);
        }
    }

    #[test]
    fn a_crab_in_front_of_the_rock_finds_a_shelter_in_it() {
        let mut w = crate::testutil::small_world(3);
        let id = settle_crab(&mut w);
        let f = &mut w.animals.foragers[0];
        (f.a.layer, f.a.on_glass, f.a.on_surface) = (Layer3::Front, true, false);
        set_to(&mut w, id, Opt::Shelter);
        walk(&mut w, id, 1);
        assert!(crab(&w, id).crab.as_ref().unwrap().home.is_some_and(|slot| is_rock(&w, slot)));
        walk(&mut w, id, 40);
        let f = crab(&w, id);
        assert!(f.crab.as_ref().unwrap().hidden, "{:?} {} {} glass {}", f.a.layer, f.a.x, f.a.y, f.a.on_glass);
    }
}
