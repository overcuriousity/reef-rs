//! The nudibranch Berghia (design 2026-12-30-berghia-design.md): a slug that hides by day, finds
//! glass anemones by smell at night, eats them bite by bite and is stung for it. It remembers which
//! sizes are worth it (`sting_memory`) and chooses what to do by a network of the crab's kind (`crab_net`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::animal::body::{o2_stress, tan_stress};
use crate::animal::brain::{S_OUT, SOUT_HOLD};
use crate::animal::crab::{ESCAPE_STEPS, EXPLORE_FINE, SEED_DAY_LIGHT, SHELTER_WITHIN, Walker, appetite, nearest_shelter, shelter_for, side_of, standing};
use crate::animal::crab_life::held_against;
use crate::animal::crab_net::{self, Genome, Learning, Mind, N_CIN, Opt, Weights};
use crate::animal::gramma::{hour, light_before};
use crate::animal::polyp::STAGE_PIECE;
use crate::animal::route::{self, Place, Side};
use crate::animal::senses::{fine_cell, water_conc};
use crate::animal::species::{AnimalDef, BerghiaDef};
use crate::animal::sting_memory::{SIZES, StingMemory, size_of, worth};
use crate::animal::{Animal, Forager, Layer3};
use crate::config::{DT_S, FINE, Layer};
use crate::dynamics::Event;
use crate::fields::Field;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::rng::Rng;
use crate::world::{Cache, World};

/// What a slug can choose to do. Its network is the crab's, so each stands at one of the crab's six
/// options.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doing {
    /// In its shelter.
    Rest = 0,
    /// Crawling about.
    Search = 1,
    /// To the anemone that draws it most of those it smells.
    Follow = 2,
    /// Eating at the anemone in reach.
    Attack = 3,
    /// To a grown slug nearby, to mate.
    Mate = 4,
    /// To its shelter, to lay a spiral there.
    Lay = 5,
}

impl Doing {
    pub const ALL: [Doing; 6] = [Doing::Rest, Doing::Search, Doing::Follow, Doing::Attack, Doing::Mate, Doing::Lay];

    pub fn of(opt: Opt) -> Doing {
        Doing::ALL[opt as usize]
    }

    pub fn opt(self) -> Opt {
        Opt::ALL[self as usize]
    }
}

/// A slug beyond a forager's body. Format 30.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlugState {
    pub genome: Genome,
    pub mind: Mind,
    pub memory: StingMemory,
    /// What it is doing, for how long, s, whether it is done, how far it walked since it chose, fine
    /// cells, and where it was last.
    pub doing: Doing,
    pub doing_s: f64,
    pub done: bool,
    pub walked: f32,
    pub at: (f32, f32),
    /// The colony of the anemone it eats at.
    pub prey: Option<u32>,
    /// Its harm a step ago, and how much the anemone's stings of the last step hurt.
    pub harm_before: f32,
    pub smart: f32,
    /// How long its last hard sting still hurts, and how long it disregards a
    /// smell it found no way to, s.
    pub pain_s: f64,
    pub no_way_s: f64,
    /// The surface slot of its shelter, and whether it is in it, out of sight.
    pub home: Option<u32>,
    pub hidden: bool,
    /// Eaten and not yet digested: carbon, nitrogen and phosphorus, mol.
    pub gut: [f64; 3],
    /// The stinging cells it carries from its food, share of a full store.
    pub store: f64,
    /// In its life, by the anemone's size (`sting_memory::size_of`): carbon eaten, mol, how much stings hurt, and how many.
    pub ate_c: [f64; SIZES],
    pub stung: [f64; SIZES],
    pub stings: [u32; SIZES],
    /// What its last partner passes on, for how many more spirals its sperm lasts, and how long since it
    /// mated, s (0 before the first time).
    pub sperm: Option<Box<Genome>>,
    pub spirals_left: u8,
    pub since_mated_s: f64,
    /// The spirals it has laid in its life.
    pub spirals: u32,
    /// Whether it learns from reward, and whether it remembers stings; the latter is off only in the
    /// twins of the learning test.
    pub learning: bool,
    pub remembers: bool,
    /// Whether it chooses by the written behaviour (`seed_rule`): only while its first network is
    /// fitted (`berghia_fit`).
    #[serde(skip)]
    pub(crate) written: bool,
}

impl SlugState {
    /// A well fed slug with the network `genome` that knows nothing.
    pub fn new(genome: Genome) -> SlugState {
        SlugState {
            mind: Mind::new(&genome),
            genome,
            memory: StingMemory::default(),
            doing: Doing::Rest,
            doing_s: 0.0,
            done: false,
            walked: 0.0,
            at: (0.0, 0.0),
            prey: None,
            harm_before: 0.0,
            smart: 0.0,
            pain_s: 0.0,
            no_way_s: 0.0,
            home: None,
            hidden: false,
            gut: [0.0; 3],
            store: 1.0,
            ate_c: [0.0; SIZES],
            stung: [0.0; SIZES],
            stings: [0; SIZES],
            sperm: None,
            spirals_left: 0,
            since_mated_s: 0.0,
            spirals: 0,
            learning: true,
            remembers: true,
            written: false,
        }
    }

    /// Checks its numbers, a slug of a species with `foods` foods; names the first fault.
    pub fn check(&self, foods: usize) -> Result<(), String> {
        crab_net::check(&self.genome, &self.mind, foods)?;
        if let Some(g) = &self.sperm {
            crab_net::check_genome(g, foods)?;
        }
        let times = [self.since_mated_s, self.doing_s, self.pain_s, self.no_way_s, self.store, f64::from(self.walked)];
        let amounts = times.iter().chain(&self.gut).chain(&self.ate_c).chain(&self.stung);
        let plain = [self.at.0, self.at.1, self.harm_before, self.smart];
        if !amounts.clone().all(|v| v.is_finite() && *v >= 0.0) || !plain.iter().all(|v| v.is_finite()) || !self.memory.is_valid() {
            return Err("a slug's times, gut, memory, place or harm hold a number that is no quantity".into());
        }
        Ok(())
    }
}

/// The network the first slugs start with, fitted to `seed_rule` (`berghia_fit`).
pub fn starting_genome(def: &AnimalDef, learn: Learning) -> Genome {
    static START: std::sync::OnceLock<Weights> = std::sync::OnceLock::new();
    let start = START.get_or_init(|| {
        postcard::from_bytes(include_bytes!("../../animals/berghia/stock.bin")).expect("animals/berghia/stock.bin is a network")
    });
    Genome { start: start.clone(), learn, diet: def.diet.foods.iter().map(|(_, w)| *w as f32).collect() }
}

/// What the network reads, each from -1 to 1.
pub const BIN_LIGHT: usize = 0;
pub const BIN_CLOCK_SIN: usize = 1;
pub const BIN_CLOCK_COS: usize = 2;
/// Its reserve and its gut, shares of the fullest.
pub const BIN_RESERVE: usize = 3;
pub const BIN_GUT: usize = 4;
/// How long since it ate, in four days, 1 at most.
pub const BIN_SINCE_MEAL: usize = 5;
/// Harm, `h / (h + HARM_HALF)`.
pub const BIN_HARM: usize = 6;
pub const BIN_O2_STRESS: usize = 7;
pub const BIN_TAN_STRESS: usize = 8;
pub const BIN_HIDDEN: usize = 9;
/// The smell of the anemone that draws it most (`Around`): 1 at it, 0 at `smell_fine` and with none.
pub const BIN_SMELL: usize = 10;
/// An anemone in reach, its size (0, a half, 1), and what the memory says of it (`hurt`, `known`).
pub const BIN_REACH: usize = 11;
pub const BIN_SIZE: usize = 12;
pub const BIN_HURT: usize = 13;
pub const BIN_KNOWN: usize = 14;
/// How much the last hard sting still hurts, 1 to 0.
pub const BIN_PAIN: usize = 15;
pub const BIN_ONE: usize = 16;
/// One entry per `Doing`: 1 for the one it is at.
pub const BIN_DOING: usize = 17;
/// A partner it seeks: 1 beside it, 0 at `partner_fine` and with none.
pub const BIN_PARTNER: usize = 23;
/// The sperm it holds, share of a mating's.
pub const BIN_SPERM: usize = 24;
/// It can lay a spiral now.
pub const BIN_RIPE: usize = 25;
/// What the memory says of the anemone it smells (`hurt`).
pub const BIN_SMELL_HURT: usize = 26;

const HARM_HALF: f32 = 0.02;
const SINCE_MEAL_S: f64 = 4.0 * 86_400.0;
/// The written behaviour goes to rest with a gut or a reserve fuller than this (author's calls).
pub const SEED_GUT: f32 = 0.8;
pub const SEED_FED: f32 = 0.9;
/// It looks for a way to an anemone at most so long, fine cells (author's call: twice as far as it smells).
const SMELL_WAY: usize = 66;
/// It disregards a smell it found no way to for so long, s, and leaves a search for a smell after so long
/// at the earliest (author's calls).
const NO_WAY_S: f64 = 600.0;
const SEARCH_LEAST_S: f64 = 60.0;
/// It goes to a partner at most so far, stops so near, and mates with one so near, fine cells (the crab's).
const PARTNER_WAY: usize = 200;
const PARTNER_AT: f32 = 1.0;
const MATES_WITHIN: f32 = 2.0;
/// The written behaviour looks for a partner with more than this share of its reserve (author's call).
pub const SEED_MATE: f32 = 0.3;
/// An anemone lighter than this share of the slug is no meal for it (author's call).
const CRUMB: f64 = 0.1;
const SALT_CHOOSE: u64 = 0xBE46_0001;
const SALT_STING: u64 = 0xBE46_0002;
const SALT_REST: u64 = 0xBE46_0003;

/// Its hunger, 0 to 1: the empty share of its reserve (`BIN_RESERVE`).
fn hunger(x: &[f32; N_CIN]) -> f32 {
    1.0 - x[BIN_RESERVE]
}

/// The known behaviour of Berghia as a plain rule of its choices, which its first network is
/// fitted to: to its shelter to lay when it can; hidden in light unless it has starved for two days; hidden while its gut or its reserve is full; to a
/// partner it seeks, unless it is hungry; away from a fresh sting, unless it is hungry; at an anemone that is worth it, eating; smelling one
/// that is, to it; else searching. An inherited leaning, no more: the network chooses, and learns.
pub fn seed_rule(x: &[f32; N_CIN]) -> Doing {
    let bold = x[BIN_SINCE_MEAL] >= SEED_BOLD;
    let day = x[BIN_LIGHT] > SEED_DAY_LIGHT && !bold;
    if x[BIN_RIPE] > 0.5 && !day {
        return Doing::Lay;
    }
    if x[BIN_PARTNER] > 0.0 && !day && x[BIN_PAIN] <= 0.5 && x[BIN_RESERVE] > SEED_MATE {
        return Doing::Mate;
    }
    if day || x[BIN_GUT] > SEED_GUT || x[BIN_RESERVE] > SEED_FED {
        Doing::Rest
    } else if x[BIN_PAIN] > 0.5 && x[BIN_RESERVE] > SEED_STAYS {
        Doing::Search
    } else if x[BIN_REACH] > 0.5 && worth(x[BIN_HURT], hunger(x)) {
        Doing::Attack
    } else if x[BIN_SMELL] > 0.0 && worth(x[BIN_SMELL_HURT], hunger(x)) {
        Doing::Follow
    } else {
        Doing::Search
    }
}

/// The written behaviour goes out in light after two days without a meal, as `BIN_SINCE_MEAL` reads it, and with less
/// than this share of its reserve stands a hard sting (author's calls; hungry slugs retreat less, design).
pub const SEED_STAYS: f32 = 0.25;
pub const SEED_BOLD: f32 = 0.5;

/// The coral layer whose colonies an animal can touch, as `World::touch_polyps`.
fn layer_of(a: &Animal) -> Option<Layer> {
    coral_layer(a.layer, a.on_face)
}

/// The coral layer of a place in `layer` or on the rock's face.
pub(crate) fn coral_layer(layer: Layer3, on_face: bool) -> Option<Layer> {
    match (on_face || layer == Layer3::Front, layer) {
        (true, _) => Some(Layer::Front),
        (false, Layer3::Rock) => Some(Layer::Rock),
        _ => None,
    }
}

/// The layer of a place's anemones.
fn layer_at(side: Side) -> Option<Layer> {
    match side {
        Side::Rock => Some(Layer::Rock),
        Side::Face | Side::Front => Some(Layer::Front),
        Side::Glass => None,
    }
}

/// The tissue a piece of a grown anemone's foot has, mol C.
pub(crate) fn speck_c(w: &World, colony: &crate::coral::Colony) -> f64 {
    let an = w.corals.species.get(colony.species as usize).and_then(|s| s.anemone.as_ref());
    an.map_or(0.0, |an| an.piece_share * an.adult_at_c)
}

/// The tissue at or below which an anemone is too small for a slug of `c` mol C to be found: a torn piece's, for a small
/// slug less (author's calls).
fn least_c(w: &World, colony: &crate::coral::Colony, c: f64) -> f64 {
    speck_c(w, colony).min(CRUMB * c)
}

/// Whether the slug `f` can lay a spiral now.
fn ripe(def: &AnimalDef, bd: &BerghiaDef, a: &Animal, c: &SlugState) -> bool {
    let grown = a.c >= bd.lay_c && a.age_s >= bd.lay_from_days * 86_400.0;
    grown && c.sperm.is_some() && a.brood_s <= 0.0 && a.reserve >= def.body.brood_reserve * a.c
}

/// The nearest slug within `reach` fine cells that the slug `f` can mate with.
fn partner(all: &[Forager], bd: &BerghiaDef, f: &Forager, reach: f32) -> Option<usize> {
    let far = |o: &Forager| (o.a.x - f.a.x).hypot(o.a.y - f.a.y);
    let fits = |o: &&Forager| o.a.id != f.a.id && o.a.species == f.a.species && o.slug.is_some() && o.a.c >= bd.mate_c;
    let near = all.iter().enumerate().filter(|(_, o)| fits(o)).map(|(k, o)| (far(o), k)).filter(|(d, _)| *d <= reach);
    near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, k)| k)
}

/// The partner the slug `f` seeks, if it is grown and has no sperm or mated long ago.
fn sought(w: &World, bd: &BerghiaDef, f: &Forager, c: &SlugState) -> Option<usize> {
    let seeks = f.a.c >= bd.mate_c && (c.sperm.is_none() || c.since_mated_s >= bd.remate_days * 86_400.0);
    if seeks { partner(&w.animals.foragers, bd, f, bd.partner_fine) } else { None }
}

/// An anemone a slug finds: where its colony is in `Corals::colonies`, and its size for it.
#[derive(Clone, Copy, Debug)]
struct Found {
    i: usize,
    size: usize,
}

/// What a slug finds about it: the anemone in its reach (that of which it remembers the least hurt), and of those it smells
/// the size that draws it most (the nearer and the less it remembers of hurt, the more): all of that size, and how far the
/// nearest is, fine cells.
#[derive(Default)]
struct Around {
    here: Option<Found>,
    smelled: Vec<Found>,
    nearest: Option<f32>,
}

/// Whether the colony has a cell beside or at the animal's (`World::touch_polyps`).
fn in_reach(w: &World, a: &Animal, colony: &crate::coral::Colony) -> bool {
    let (fx, fy) = fine_cell(w, a.x, a.y);
    layer_of(a) == Some(colony.layer)
        && colony.cells.iter().any(|k| usize::from(k.x).abs_diff(fx) <= 1 && usize::from(k.y).abs_diff(fy) <= 1)
}

fn look(w: &World, bd: &BerghiaDef, f: &Forager, c: &SlugState) -> Around {
    let mut here: Option<(f32, f64, Found)> = None;
    let mut smelled = Vec::new();
    for (i, colony) in w.corals.colonies.iter().enumerate().filter(|(_, k)| k.alive && w.corals.is_anemone(k)) {
        let Some(foot) = colony.cells.first() else { continue };
        let d = (f32::from(foot.x) + 0.5 - f.a.x).hypot(f32::from(foot.y) + 0.5 - f.a.y);
        let tissue = colony.tissue_c();
        if d > bd.smell_fine || tissue <= least_c(w, colony, f.a.c) {
            continue;
        }
        let found = Found { i, size: size_of(tissue) };
        let hurt = c.memory.hurt(found.size);
        if in_reach(w, &f.a, colony) && here.is_none_or(|h| (hurt, tissue) < (h.0, h.1)) {
            here = Some((hurt, tissue, found));
        }
        if c.no_way_s <= 0.0 {
            smelled.push((d, found));
        }
    }
    let draw = |(d, s): &(f32, Found)| (1.0 - d / bd.smell_fine) * (1.0 - c.memory.hurt(s.size));
    let size = smelled.iter().max_by(|a, b| draw(a).total_cmp(&draw(b))).map(|(_, s)| s.size);
    smelled.retain(|(_, s)| Some(s.size) == size);
    Around {
        here: here.map(|h| h.2),
        nearest: smelled.iter().map(|(d, _)| *d).min_by(f32::total_cmp),
        smelled: smelled.into_iter().map(|(_, s)| s).collect(),
    }
}

/// What the slug's network reads (`BIN_*`).
fn inputs(w: &World, cache: &Cache, def: &AnimalDef, bd: &BerghiaDef, f: &Forager, c: &SlugState, around: &Around) -> [f32; N_CIN] {
    let mut x = [0.0f32; N_CIN];
    let (fx, fy) = fine_cell(w, f.a.x, f.a.y);
    // (in its shelter too it feels whether it is day outside; in the dark it keeps the hours by itself, SICB
    // abstract P2-85, which the clock below stands for)
    x[BIN_LIGHT] = light_before(w, (Layer3::Front, (fx / FINE) as u16, (fy / FINE) as u16));
    let turn = hour(w) / 24.0 * std::f64::consts::TAU;
    (x[BIN_CLOCK_SIN], x[BIN_CLOCK_COS]) = (turn.sin() as f32, turn.cos() as f32);
    x[BIN_RESERVE] = (f.a.reserve / (def.body.reserve_max * f.a.c)) as f32;
    x[BIN_GUT] = (c.gut[0] / (bd.gut_share * f.a.c)) as f32;
    x[BIN_SINCE_MEAL] = (f.a.since_meal_s / SINCE_MEAL_S) as f32;
    x[BIN_HARM] = f.a.harm / (f.a.harm + HARM_HALF);
    let layer = if layer_of(&f.a) == Some(Layer::Front) { Layer3::Front } else { f.a.layer };
    let conc = water_conc(w, cache, layer, fx / FINE, fy / FINE);
    x[BIN_O2_STRESS] = o2_stress(def, conc[Field::O2 as usize]) as f32;
    x[BIN_TAN_STRESS] = tan_stress(def, conc[Field::Tan as usize]) as f32;
    x[BIN_HIDDEN] = f32::from(u8::from(c.hidden));
    x[BIN_SMELL] = around.nearest.map_or(0.0, |d| 1.0 - d / bd.smell_fine);
    if let Some(here) = around.here {
        x[BIN_REACH] = 1.0;
        x[BIN_SIZE] = here.size as f32 / (SIZES - 1) as f32;
        (x[BIN_HURT], x[BIN_KNOWN]) = (c.memory.hurt(here.size), c.memory.known(here.size));
    }
    x[BIN_SMELL_HURT] = around.smelled.first().map_or(0.0, |s| c.memory.hurt(s.size));
    x[BIN_PAIN] = (c.pain_s / bd.pain_s) as f32;
    x[BIN_ONE] = 1.0;
    x[BIN_DOING + c.doing as usize] = 1.0;
    if let Some(k) = sought(w, bd, f, c) {
        let o = &w.animals.foragers[k].a;
        x[BIN_PARTNER] = (1.0 - (o.x - f.a.x).hypot(o.y - f.a.y) / bd.partner_fine).max(0.01);
    }
    x[BIN_SPERM] = f32::from(c.spirals_left) / f32::from(def.body.broods_per_mating.max(1));
    x[BIN_RIPE] = f32::from(u8::from(ripe(def, bd, &f.a, c)));
    x.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 })
}

/// What the slug `f` would read now.
pub(crate) fn sense(w: &World, cache: &Cache, f: &Forager) -> Option<[f32; N_CIN]> {
    let def = w.animals.defs.get(f.a.species as usize)?;
    let (bd, c) = (def.berghia.as_ref()?, f.slug.as_deref()?);
    Some(inputs(w, cache, def, bd, f, c, &look(w, bd, f, c)))
}

/// One step of the slug `f`: it looks; if what it does is over, its network learns from what came of
/// it and chooses anew; then it moves. A forager's outputs (`move_forager`). Light is unpleasant to it, a sting hurts; what it
/// does about either is its network's choice. Its one reflex is the crab's: hurt hard, it turns and chooses anew.
pub(crate) fn slug_decide(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, dt_s: f64) -> [f32; S_OUT] {
    let (Some(bd), Some(mut c)) = (&def.berghia, f.slug.take()) else { return standing() };
    c.no_way_s = (c.no_way_s - dt_s).max(0.0);
    c.pain_s = (c.pain_s - dt_s).max(0.0);
    c.memory.fade(dt_s);
    if c.sperm.is_some() {
        c.since_mated_s += dt_s;
    }
    c.store *= (-std::f64::consts::LN_2 * dt_s / (bd.store_days * 86_400.0)).exp();
    let hurt = f64::from((f.a.harm - c.harm_before).max(std::mem::take(&mut c.smart))) > bd.flinch_harm;
    c.harm_before = f.a.harm;
    if hurt {
        c.pain_s = bd.pain_s;
        f.a.heading += std::f32::consts::PI;
    }
    if c.doing_s > 0.0 {
        c.walked += (f.a.x - c.at.0).hypot(f.a.y - c.at.1);
    }
    c.at = (f.a.x, f.a.y);
    let around = look(w, bd, f, &c);
    let x = inputs(w, cache, def, bd, f, &c, &around);
    if !c.hidden {
        c.mind.reward -= bd.light_dislike as f32 * x[BIN_LIGHT] * (dt_s / 86_400.0) as f32;
    }
    let over = c.done
        || match c.doing {
            Doing::Rest => false,
            Doing::Search => c.walked >= EXPLORE_FINE || (c.doing_s >= SEARCH_LEAST_S && (around.here.is_some() || !around.smelled.is_empty())),
            Doing::Follow => around.smelled.is_empty(),
            Doing::Attack => around.here.is_none() || x[BIN_GUT] >= 1.0,
            Doing::Mate => x[BIN_PARTNER] <= 0.0,
            Doing::Lay => x[BIN_RIPE] <= 0.5,
        };
    if hurt || over || c.doing_s >= bd.option_max_s || c.doing_s == 0.0 {
        if matches!(c.doing, Doing::Rest | Doing::Lay) && !c.hidden {
            c.home = None; // it could not get there
        }
        let days = c.doing_s / 86_400.0;
        crab_net::learn(&c.genome, &mut c.mind, &x, days, c.learning);
        let opt = if c.written {
            seed_rule(&x).opt()
        } else {
            crab_net::choose(&c.genome, &c.mind, &x, Rng::new(w.cfg.seed ^ SALT_CHOOSE, w.step, f.a.id).unit())
        };
        c.doing = Doing::of(opt);
        crab_net::note_choice(&c.genome, &mut c.mind, &x, opt, days);
        (c.doing_s, c.walked, c.done, c.prey) = (0.0, 0.0, false, None);
    }
    c.doing_s += dt_s;
    if c.doing == Doing::Attack {
        c.prey = around.here.map(|h| w.corals.colonies[h.i].id);
        c.done |= c.prey.is_none();
    }
    let o = moves(w, cache, def, f, &mut c, &around);
    f.slug = Some(c);
    o
}

/// How it moves for what it does now; getting free when held back too long.
fn moves(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, c: &mut SlugState, around: &Around) -> [f32; S_OUT] {
    c.hidden = false;
    f.state.blocked_steps = if f.blocked { f.state.blocked_steps + 1 } else { 0 };
    if f.state.blocked_steps >= ESCAPE_STEPS {
        f.state.blocked_steps = 0;
        let mut o = standing();
        o[SOUT_HOLD] = 0.0;
        return o;
    }
    if let Some(o) = route::landing(w, &f.a) {
        return o;
    }
    let walker = Walker { w, def, a: &f.a, blocked: f.blocked };
    match c.doing {
        Doing::Rest | Doing::Lay => to_shelter(cache, c, &walker),
        Doing::Mate => {
            let bd = def.berghia.as_ref();
            let Some(o) = bd.and_then(|bd| sought(w, bd, f, c)).map(|k| &w.animals.foragers[k].a) else { return walker.explore() };
            let beside = |p: Place| p.layer() == o.layer && (f32::from(p.x) + 0.5 - o.x).hypot(f32::from(p.y) + 0.5 - o.y) <= PARTNER_AT;
            match Place::of(w, &f.a).and_then(|from| route::way(w, from, PARTNER_WAY, beside)) {
                Some(way) => route::follow(w, &f.a, &way),
                None => {
                    c.done = true;
                    walker.explore()
                }
            }
        }
        Doing::Search => walker.explore(),
        Doing::Attack => standing(),
        Doing::Follow => {
            let mut beside = HashSet::new();
            for colony in around.smelled.iter().map(|s| &w.corals.colonies[s.i]) {
                for k in &colony.cells {
                    for (dx, dy) in (0..9).map(|i| (i % 3, i / 3)) {
                        beside.insert((colony.layer as usize, k.x + dx, k.y + dy)); // (one more each way)
                    }
                }
            }
            let there = |p: Place| layer_at(p.side).is_some_and(|l| beside.contains(&(l as usize, p.x + 1, p.y + 1)));
            match Place::of(w, &f.a).and_then(|from| route::way(w, from, SMELL_WAY, there)) {
                Some(way) => {
                    c.done = way.len() == 1;
                    route::follow(w, &f.a, &way)
                }
                None => {
                    (c.no_way_s, c.done) = (NO_WAY_S, true);
                    walker.explore()
                }
            }
        }
    }
}

/// It feels a hole in the rock from so near, fine cells (author's call: 2 cm; it is nearly blind).
const FEELS_FINE: usize = 7;

/// How wide and how high a slug of `c` mol structural carbon is with its appendages, mm (author's call: a share of its
/// length, by the drawn body).
pub(crate) fn girth(def: &AnimalDef, c: f64) -> (f64, f64) {
    (0.3 * length_mm(def, c), 0.3 * length_mm(def, c))
}

/// The way to its hole in the rock over the surfaces, and hiding in it: the one it knows (back along its own slime), else the nearest it feels and fits into that no
/// crab or fish holds; several slugs can share one. Where it feels none it crawls on.
fn to_shelter(cache: &Cache, c: &mut SlugState, walker: &Walker) -> [f32; S_OUT] {
    let (w, a) = (walker.w, walker.a);
    let held = held_against(w, a);
    let known = c.home.filter(|slot| !held.contains(slot)).and_then(|slot| {
        let site = shelter_for(cache, slot, girth(walker.def, a.c))?;
        let there = |p: Place| p.side == side_of(site) && site.cells.contains(&(p.x, p.y));
        // (one far off is given up for one near)
        route::way(w, Place::of(w, a)?, SHELTER_WITHIN, there)
    });
    let way = known.or_else(|| {
        let (slot, way) = nearest_shelter(w, cache, a, FEELS_FINE, &held).unzip();
        c.home = slot;
        way
    });
    let Some(way) = way else { return walker.explore() };
    c.hidden = way.len() == 1;
    route::follow(w, a, &way)
}

/// The slugs' matings of a step, in forager order, after all have moved: one that seeks a partner and has come to it mates
/// with it. Each is both sexes: both keep the other's sperm in place of any they had. Both are rewarded by their own `w_mate`.
pub(crate) fn slugs_mate(w: &World, foragers: &mut [Forager]) {
    for k in 0..foragers.len() {
        let me = &foragers[k];
        let Some(def) = w.animals.defs.get(me.a.species as usize) else { continue };
        let (Some(bd), Some(c)) = (&def.berghia, &me.slug) else { continue };
        if c.doing != Doing::Mate || c.done || me.a.c < bd.mate_c {
            continue;
        }
        let Some(j) = partner(foragers, bd, me, MATES_WITHIN).filter(|&j| foragers[j].a.layer == me.a.layer) else { continue };
        for (to, from) in [(k, j), (j, k)] {
            let sperm = foragers[from].slug.as_ref().map(|c| Box::new(c.genome.clone()));
            let Some(c) = foragers[to].slug.as_deref_mut() else { continue };
            (c.sperm, c.spirals_left, c.since_mated_s) = (sperm, def.body.broods_per_mating, 0.0);
            c.mind.reward += c.genome.learn.w_mate;
        }
        if let Some(c) = foragers[k].slug.as_deref_mut() {
            c.done = true;
        }
    }
}

/// The slugs' spirals of a step: one that lays and has come to its shelter leaves a spiral there, paid from its reserve, of as
/// many eggs as its size and its age at laying allow (`first_eggs`), at most half its reserve.
pub(crate) fn slugs_lay(w: &mut World, foragers: &mut [Forager]) {
    for f in foragers {
        let Some(def) = w.animals.defs.get(f.a.species as usize).cloned() else { continue };
        let (Some(bd), Some(c)) = (&def.berghia, f.slug.as_deref_mut()) else { continue };
        if c.doing != Doing::Lay || c.done || !c.hidden || !ripe(&def, bd, &f.a, c) {
            continue;
        }
        let b = &def.body;
        let young = bd.first_eggs * 2.0f64.powi(c.spirals.min(30) as i32);
        let eggs = (b.brood_size * f.a.c / b.c_adult).min(young).min(0.5 * f.a.reserve / b.c_egg).floor();
        let Some(father) = c.sperm.clone().filter(|_| eggs >= 1.0) else { continue };
        f.a.reserve -= eggs * b.c_egg;
        f.a.brood_s = bd.spiral_rest_days * 86_400.0;
        c.spirals += 1;
        c.spirals_left = c.spirals_left.saturating_sub(1);
        if c.spirals_left == 0 {
            c.sperm = None;
        }
        c.mind.reward += c.genome.learn.w_mate;
        c.done = true;
        let (x, y) = fine_cell(w, f.a.x, f.a.y);
        let id = w.animals.next_id;
        w.animals.next_id += 1;
        w.animals.nursery.spirals.push(crate::animal::nursery::Spiral {
            id,
            species: f.a.species,
            mother: f.a.id,
            at: crate::animal::nursery::Spot { layer: f.a.layer, on_face: f.a.on_face, x: x as u16, y: y as u16 },
            eggs,
            c_each: b.c_egg,
            left_s: b.brood_days * 86_400.0,
            parents: Box::new((c.genome.clone(), *father)),
        });
        w.animals.water.today.eggs += eggs;
        w.animals.water.today.fertilised += eggs;
        w.animals.species_today_mut(f.a.species).eggs += eggs;
    }
}

/// What a slug of `c` mol structural carbon burns at rest in a day at 25 degrees, mol C.
fn upkeep(def: &AnimalDef, c: f64) -> f64 {
    def.body.resp_25 * c
}

/// The slugs' bites of a step, in forager order, after all have moved: each that attacks takes tissue and
/// reserve from its anemone, in proportion, as fast as `bite_per_h`, as it has room in its gut and by its appetite, and may be
/// stung. An anemone eaten down to a speck stays as one with its species' `regrow_chance`, else it is
/// eaten up. Returns whether an anemone's shape changed.
pub(crate) fn slugs_eat(w: &mut World, foragers: &mut [Forager]) -> bool {
    let mut changed = false;
    for f in foragers.iter_mut() {
        let Some(c) = f.slug.as_deref_mut() else { continue };
        if c.doing != Doing::Attack || c.done {
            continue;
        }
        let Some(def) = w.animals.defs.get(f.a.species as usize).cloned() else { continue };
        let Some(bd) = &def.berghia else { continue };
        let prey = c.prey.and_then(|id| w.corals.colonies.iter().position(|k| k.id == id && k.alive));
        let Some(i) = prey.filter(|&i| in_reach(w, &f.a, &w.corals.colonies[i])) else {
            c.done = true;
            continue;
        };
        let colony = &w.corals.colonies[i];
        let (tissue, reserve) = (colony.tissue_c(), colony.reserve_c);
        let room = (bd.gut_share * f.a.c - c.gut[0]).max(0.0);
        let want = (bd.bite_per_h * f.a.c * DT_S / 3600.0 * appetite(&def, &f.a)).min(room);
        if want <= 0.0 || tissue <= 0.0 {
            c.done = true;
            continue;
        }
        let ext = colony.cells.iter().map(|k| f64::from(k.ext)).fold(0.0, f64::max).clamp(0.0, 1.0);
        let speck = least_c(w, colony, f.a.c);
        let regrow = w.corals.species[colony.species as usize].anemone.as_ref().map_or(0.0, |an| an.regrow_chance);
        let mut rng = Rng::new(w.cfg.seed ^ SALT_STING, w.step, f.a.id);
        // the bite
        let mut share = (want / (tissue + reserve)).min(1.0);
        let mut last = tissue * (1.0 - share) <= speck;
        if last {
            let stays = Rng::new(w.cfg.seed ^ SALT_REST, w.step, f.a.id).unit() < regrow;
            share = if stays { (1.0 - speck / tissue).max(0.0) } else { 1.0 };
            c.done = true;
            if stays {
                last = false;
                if let Some(p) = w.animals.polyps.iter_mut().find(|p| p.colony == colony.id) {
                    (p.stage, p.age_s) = (STAGE_PIECE, 0.0);
                }
            }
        }
        let taken = [share * (tissue + reserve), share * tissue * BIOMASS_N_PER_C, share * tissue * BIOMASS_P_PER_C];
        // (of a last bite that is more than its gut holds, the rest is lost to the water)
        let fits = (room / taken[0]).min(1.0);
        for (k, field) in crate::food::PARTICLES.into_iter().enumerate() {
            c.gut[k] += fits * taken[k];
            w.pool[field as usize] += (1.0 - fits) * taken[k];
        }
        let ate = fits * taken[0];
        // the sting
        let chance = bd.stings_per_h * DT_S / 3600.0 * (bd.sting_closed + (1.0 - bd.sting_closed) * ext);
        let pain = if rng.unit() < chance { (bd.sting_pain * (tissue / f.a.c).powf(2.0 / 3.0)).min(1.0) } else { 0.0 };
        let size = size_of(tissue);
        f.a.harm = (f.a.harm + (bd.sting_injury * pain) as f32).min(1.0);
        c.smart += pain as f32;
        c.ate_c[size] += ate;
        c.stung[size] += pain;
        c.stings[size] += u32::from(pain > 0.0);
        let got = ate / upkeep(&def, f.a.c);
        if c.remembers {
            c.memory.met(size, pain as f32, got as f32);
        }
        c.mind.reward += (got * def.body.assim) as f32 - c.genome.learn.w_harm * pain as f32;
        f.a.since_meal_s = 0.0;
        c.store = (c.store + ate / (bd.store_c * f.a.c)).min(1.0);
        changed |= shrink(w, i, share, last);
    }
    if changed {
        w.shape_changed(Layer::Rock, &[]);
    }
    changed
}

/// Takes `share` of all its tissue and reserve from the anemone `i` of `Corals::colonies`, and with `whole` the anemone out
/// of the tank. Its matter is the caller's to book. Whether its shape changed.
pub(crate) fn shrink(w: &mut World, i: usize, share: f64, whole: bool) -> bool {
    let id = w.corals.colonies[i].id;
    if whole {
        w.corals.remove([&w.grid, &w.front], id);
        if let Some(k) = w.animals.polyps.iter().position(|p| p.colony == id) {
            let p = w.animals.polyps.remove(k);
            let real = w.animals.represented(p.species);
            w.animals.today.died += real;
            w.animals.species_today_mut(p.species).died += real;
            w.events.push(Event::PolypDied { id: p.id, step: w.step });
        }
        return true;
    }
    let colony = &mut w.corals.colonies[i];
    for k in &mut colony.cells {
        k.host_c *= 1.0 - share;
        k.sym_c *= 1.0 - share;
    }
    colony.reserve_c *= 1.0 - share;
    let sp = &w.corals.species[colony.species as usize];
    if crate::coral::anemone::cells_for(colony.tissue_c(), sp) == colony.cells.len() {
        return false;
    }
    let Some(p) = w.animals.polyps.iter().find(|p| p.colony == id) else { return false };
    let foot = (p.foot.0 as usize, p.foot.1 as usize);
    let (freed, taken) = crate::coral::anemone::reshape(&mut w.corals, i, [&w.grid, &w.front], foot, p.normal);
    !freed.is_empty() || !taken.is_empty()
}

/// The slug `f` is seized by an animal of `by_c` mol structural carbon and discharges some of the stinging cells it
/// carries: how much that hurts that animal, as harm of that size would; it does it no lasting harm.
pub(crate) fn seized(bd: &BerghiaDef, f: &mut Forager, by_c: f64) -> f32 {
    let Some(c) = f.slug.as_deref_mut() else { return 0.0 };
    let pain = bd.crab_pain * c.store * (f.a.c / by_c).powf(2.0 / 3.0);
    c.store *= 1.0 - bd.discharge;
    pain.min(1.0) as f32
}

/// Takes what the slug digests in `dt_s` out of its gut: carbon, nitrogen and phosphorus, mol.
pub(crate) fn digested(bd: &BerghiaDef, c: &mut SlugState, dt_s: f64) -> [f64; 3] {
    let share = 1.0 - (-dt_s / (bd.gut_hours * 3600.0)).exp();
    let out = c.gut.map(|v| v * share);
    for k in 0..3 {
        c.gut[k] -= out[k];
    }
    out
}

/// How long a grown slug is, mm (the design: `c_adult` is that of 20 mm).
const ADULT_MM: f64 = 20.0;
/// How long its brown lasts without food, s (design: two to three days; it is digested anemone in its appendages).
const BROWN_S: f64 = 2.5 * 86_400.0;

/// How long a slug of `c` mol structural carbon is, mm.
pub fn length_mm(def: &AnimalDef, c: f64) -> f64 {
    ADULT_MM * (c / def.body.c_adult).max(0.0).cbrt()
}

/// How brown its appendages still are `since_meal_s` after its last meal, 1 to 0.
pub fn brown(since_meal_s: f64) -> f64 {
    (1.0 - since_meal_s / BROWN_S).clamp(0.0, 1.0)
}

/// `Command::AddAnimal` of a slug: set down at the fine cell (x, y) of `layer`, where it has something to stand on.
/// Foul water and a tank without anemones are the keeper's affair.
pub(crate) fn buy(w: &mut World, layer: Layer3, x: usize, y: usize) -> Result<u64, String> {
    add(w, layer, false, x as u16, y as u16).ok_or_else(|| "it is no slug".into())
}

/// Puts a slug of the size the shop sells, half its reserve full, at the fine cell (x, y) of `layer` or of the rock's
/// face; booked as imported. Its id, or `None` where there is no slug species.
pub fn add(w: &mut World, layer: Layer3, on_face: bool, x: u16, y: u16) -> Option<u64> {
    let sp = w.animals.defs.iter().position(|d| d.berghia.is_some())?;
    let def = w.animals.defs[sp].clone();
    let bd = def.berghia.as_ref()?;
    let id = w.animals.next_id;
    w.animals.next_id += 1;
    let mut f = Forager::of(&def, sp as u16, id);
    f.a.c = bd.c_bought;
    f.a.reserve = 0.5 * def.body.reserve_max * f.a.c;
    f.a.age_s = bd.lay_from_days * 86_400.0;
    (f.a.layer, f.a.on_face, f.a.x, f.a.y) = (layer, on_face, f32::from(x) + 0.5, f32::from(y) + 0.5);
    f.slug = Some(Box::new(SlugState::new(starting_genome(&def, bd.seed))));
    w.ledger.imported.add(crate::inventory::biomass_elements().scaled(f.a.carbon()));
    w.animals.foragers.push(f);
    Some(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::animal::berghia_fit::{TISSUE_C, feet, lay_out};
    use crate::animal::crab::is_rock;

    fn slug(w: &mut World) -> &mut SlugState {
        w.animals.foragers.last_mut().unwrap().slug.as_mut().unwrap()
    }

    fn def_of(w: &World) -> AnimalDef {
        w.animals.defs[w.animals.foragers.last().unwrap().a.species as usize].clone()
    }

    /// The small world at `hour` with one anemone of `TISSUE_C[size]` and a slug on the written behaviour `away` fine
    /// cells or more from it, as near as there is a place.
    fn with_slug(hour: i64, size: usize, away: f32) -> World {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(hour * 3600);
        w.step();
        w.animals.foragers.clear();
        let foot = feet(&w, 1)[0];
        // (`lay_out` puts small, middle and large in turn: the others have no free foot)
        let mut at = vec![((0, 0), 0.0); size];
        at.push(foot);
        assert_eq!(lay_out(&mut w, &at), 1);
        let far = |s: &(usize, usize)| (s.0 as f32 - foot.0.0 as f32).hypot(s.1 as f32 - foot.0.1 as f32);
        let sites = w.rock_sites().into_iter().filter(|s| far(s) >= away);
        let (x, y) = sites.min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        add(&mut w, Layer3::Rock, false, x as u16, y as u16).unwrap();
        slug(&mut w).written = true;
        w
    }

    fn anemone(w: &World) -> Option<&crate::coral::Colony> {
        w.corals.colonies.iter().find(|c| w.corals.is_anemone(c))
    }

    #[test]
    fn the_shop_sells_slugs_with_or_without_anemones() {
        use crate::equipment::{BrainChoice, Command};
        let mut w = crate::testutil::small_world(3);
        w.animals.foragers.clear();
        let (x, y) = w.rock_sites()[0];
        let buy = |w: &mut World| {
            let species = "berghia".into();
            w.apply(Command::AddAnimal { species, brain: BrainChoice::Naive, layer: Layer3::Rock, glass: false, x, y })
        };
        let before = w.inventory();
        buy(&mut w).unwrap();
        buy(&mut w).unwrap();
        assert!(w.drift_since(before) < 1e-12);
        let f = w.animals.foragers.last().unwrap();
        let def = &w.animals.defs[usize::from(f.a.species)];
        assert!((length_mm(def, f.a.c) - 12.0).abs() < 0.1 && f.slug.is_some());
        assert!((f.a.x - x as f32).hypot(f.a.y - y as f32) < 5.0);
        assert_eq!((brown(0.0), brown(1.25 * 86_400.0), brown(3.0 * 86_400.0)), (1.0, 0.5, 0.0));
        w.step();
        assert_eq!(w.animals.foragers.len(), 2);
    }

    #[test]
    fn by_day_it_hides_unless_it_starves() {
        let mut w = with_slug(12, 1, 20.0);
        (0..40).for_each(|_| w.step());
        assert!(slug(&mut w).hidden && slug(&mut w).doing == Doing::Rest);
        let home = slug(&mut w).home.unwrap();
        assert!(is_rock(&w, home));
        // light is unpleasant outside its shelter, and only there
        let felt = |hidden: bool| {
            let (mut f, cache) = (w.animals.foragers.last().unwrap().clone(), w.build_cache());
            let c = f.slug.as_mut().unwrap();
            (c.hidden, c.mind.reward, c.doing_s) = (hidden, 0.0, 10.0);
            slug_decide(&w, &cache, &def_of(&w), &mut f, DT_S);
            f.slug.unwrap().mind.reward
        };
        assert!(felt(true) == 0.0 && felt(false) < 0.0);
        w.animals.foragers.last_mut().unwrap().a.since_meal_s = 3.0 * 86_400.0;
        let out = (0..62).any(|_| {
            w.step();
            slug(&mut w).doing != Doing::Rest
        });
        assert!(out, "it goes out once its rest is over");
    }

    #[test]
    fn at_night_it_follows_the_smell_eats_and_the_books_close() {
        let mut w = with_slug(0, 1, 15.0);
        let start = w.inventory();
        let before = anemone(&w).unwrap().tissue_c();
        for _ in 0..120 {
            w.step();
        }
        let c = slug(&mut w).clone();
        assert_eq!(c.doing, Doing::Attack);
        assert!(c.gut[0] > 0.0 && c.ate_c[1] > 0.0 && c.gut[1] < c.gut[0] * BIOMASS_N_PER_C, "{c:?}");
        assert!(anemone(&w).unwrap().tissue_c() < before);
        assert!(anemone(&w).unwrap().cells.iter().all(|k| k.ext < 0.2), "it has closed");
        assert!(w.drift_since(start) < 1e-9, "{}", w.drift_since(start));
        assert!(w.animals.foragers.last().unwrap().a.since_meal_s < 60.0);
    }

    /// The slug at once at the anemone, attacking.
    fn at_table(size: usize) -> World {
        let mut w = with_slug(0, size, 0.0);
        let k = anemone(&w).unwrap().cells[0].clone();
        let (kx, ky) = (usize::from(k.x), usize::from(k.y));
        let (x, y) = w.rock_sites().into_iter().find(|s| s.0.abs_diff(kx) <= 1 && s.1.abs_diff(ky) <= 1).unwrap();
        let a = &mut w.animals.foragers.last_mut().unwrap().a;
        (a.x, a.y) = (x as f32 + 0.5, y as f32 + 0.5);
        let id = anemone(&w).unwrap().id;
        let c = slug(&mut w);
        (c.doing, c.doing_s, c.prey) = (Doing::Attack, 10.0, Some(id));
        w
    }

    /// `slugs_eat` alone.
    fn bite(w: &mut World) {
        let mut all = std::mem::take(&mut w.animals.foragers);
        slugs_eat(w, &mut all);
        w.animals.foragers = all;
    }

    #[test]
    fn stings_are_harder_from_larger_anemones_and_are_remembered() {
        let mut hurts = Vec::new();
        for (size, tissue) in TISSUE_C.into_iter().enumerate() {
            let mut w = at_table(size);
            let i = w.animals.defs.iter().position(|d| d.berghia.is_some()).unwrap();
            w.animals.defs[i].berghia.as_mut().unwrap().stings_per_h = 1e9;
            bite(&mut w);
            let f = w.animals.foragers.last().unwrap().clone();
            let c = f.slug.unwrap();
            let want = 0.002 * (tissue / f.a.c).powf(2.0 / 3.0);
            assert!((f64::from(c.smart) / want - 1.0).abs() < 1e-4 && (f64::from(f.a.harm) / want - 0.02).abs() < 1e-4 && c.stings[size_of(tissue)] == 1);
            assert!(c.memory.hurt(size_of(tissue)) > 0.0 && c.mind.reward < 0.05);
            hurts.push(c.smart);
        }
        assert!(hurts[0] < hurts[1] && hurts[1] < hurts[2] && hurts[2] > 0.005, "{hurts:?}");
        // the twin of the learning test remembers nothing
        let mut w = at_table(2);
        slug(&mut w).remembers = false;
        (0..50).for_each(|_| bite(&mut w));
        assert_eq!(slug(&mut w).memory, StingMemory::default());
        assert!(slug(&mut w).ate_c[2] > 0.0);
    }

    #[test]
    fn a_hard_sting_makes_it_choose_anew_a_hungry_one_stays() {
        for (share, now) in [(0.5, Doing::Search), (0.0, Doing::Attack)] {
            let mut w = at_table(2);
            let def = def_of(&w);
            let f = w.animals.foragers.last_mut().unwrap();
            f.a.reserve = share * def.body.reserve_max * f.a.c;
            f.slug.as_mut().unwrap().smart = 0.006;
            let cache = w.build_cache();
            let mut f = w.animals.foragers.pop().unwrap();
            slug_decide(&w, &cache, &def, &mut f, DT_S);
            let c = f.slug.unwrap();
            assert_eq!((c.pain_s > 0.0, c.doing_s <= DT_S, c.doing), (true, true, now), "reserve {share}");
        }
    }

    #[test]
    fn it_leaves_an_anemone_that_hurt_until_it_is_hungry() {
        let mut w = with_slug(0, 2, 15.0);
        w.step();
        assert_eq!(slug(&mut w).doing, Doing::Follow);
        slug(&mut w).memory.met(2, 0.02, 1.0);
        slug(&mut w).done = true;
        w.step();
        assert_eq!(slug(&mut w).doing, Doing::Search, "it knows by the smell that it is a large one");
        w.animals.foragers.last_mut().unwrap().a.reserve = 0.0;
        slug(&mut w).done = true;
        w.step();
        assert_eq!(slug(&mut w).doing, Doing::Follow);
    }

    #[test]
    fn an_anemone_eaten_up_goes_or_leaves_a_speck_it_does_not_find() {
        let mut ends = [0, 0];
        for step in 0..40 {
            let mut w = at_table(0);
            w.step += step;
            let speck = speck_c(&w, anemone(&w).unwrap());
            let i = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
            let share = 1.0 - 1.001 * speck / w.corals.colonies[i].tissue_c();
            let left = w.corals.colonies[i].elements();
            shrink(&mut w, i, share, false);
            let now = w.corals.colonies[i].elements();
            w.ledger.exported.add(left);
            w.ledger.imported.add(now);
            let start = w.inventory();
            bite(&mut w);
            assert!(w.drift_since(start) < 1e-12);
            w.check_shape().unwrap();
            assert!(slug(&mut w).done);
            ends[usize::from(anemone(&w).is_some())] += 1;
            assert_eq!(w.animals.polyps.len(), usize::from(anemone(&w).is_some()));
            let f = w.animals.foragers.last().unwrap().clone();
            let around = look(&w, def_of(&w).berghia.as_ref().unwrap(), &f, f.slug.as_ref().unwrap());
            assert!(around.here.is_none() && around.smelled.is_empty());
        }
        assert!(ends[0] >= 18 && ends[1] >= 4, "gone, a speck left: {ends:?}");
    }

    #[test]
    fn a_full_slug_stops_and_two_share_one_anemone() {
        let mut w = at_table(2);
        let second = w.animals.foragers.last().unwrap().clone();
        w.animals.foragers.push(second);
        w.animals.foragers[1].a.id = w.animals.next_id;
        w.animals.next_id += 1;
        let full = 0.15 * w.animals.foragers[0].a.c;
        w.animals.foragers[1].slug.as_mut().unwrap().gut = [full, 0.0, 0.0];
        let start = w.inventory();
        bite(&mut w);
        assert!(!w.animals.foragers[0].slug.as_ref().unwrap().done && w.animals.foragers[0].slug.as_ref().unwrap().gut[0] > 0.0);
        assert!(w.animals.foragers[1].slug.as_ref().unwrap().done);
        assert_eq!(w.animals.foragers[1].slug.as_ref().unwrap().gut[0], full);
        w.animals.foragers[1].slug.as_mut().unwrap().gut = [0.0; 3];
        w.animals.foragers[1].slug.as_mut().unwrap().done = false;
        w.ledger.exported.add(crate::food::food_elements([full, 0.0, 0.0]));
        bite(&mut w);
        assert!(w.animals.foragers.iter().all(|f| f.slug.as_ref().unwrap().gut[0] > 0.0));
        assert!(w.drift_since(start) < 1e-12);
        // the anemone goes while they are at it
        let id = anemone(&w).unwrap().id;
        let (_, _, e) = w.corals.remove([&w.grid, &w.front], id).unwrap();
        w.animals.polyps.clear();
        w.ledger.exported.add(e);
        w.shape_changed(Layer::Rock, &[]);
        w.step();
        assert!(w.animals.foragers.iter().all(|f| f.slug.as_ref().unwrap().doing != Doing::Attack));
        // and they die with full guts
        for f in &mut w.animals.foragers {
            (f.a.age_s, f.a.harm) = (1e12, 1.0);
        }
        let i = w.animals.defs.iter().position(|d| d.berghia.is_some()).unwrap();
        w.animals.defs[i].body.starve_days = 1e-9;
        w.animals.foragers.iter_mut().for_each(|f| f.a.reserve = 0.0);
        let start = w.inventory();
        (0..7).for_each(|_| w.step());
        assert!(w.animals.foragers.is_empty() && w.drift_since(start) < 1e-9);
    }

    #[test]
    fn a_smell_without_a_way_is_given_up_for_a_while() {
        let mut w = with_slug(0, 1, 15.0);
        // an anemone in the open water under the surface, smelled from afar
        let i = w.corals.colonies.iter().position(|c| w.corals.is_anemone(c)).unwrap();
        w.corals.colonies[i].cells.iter_mut().for_each(|k| k.y = 1);
        let mut def = def_of(&w);
        def.berghia.as_mut().unwrap().smell_fine = 500.0;
        let cache = w.build_cache();
        let mut f = w.animals.foragers.pop().unwrap();
        slug_decide(&w, &cache, &def, &mut f, DT_S);
        let c = f.slug.as_ref().unwrap();
        assert!(c.doing == Doing::Follow && c.done && c.no_way_s > 0.0, "{c:?}");
        slug_decide(&w, &cache, &def, &mut f, DT_S);
        assert_eq!(f.slug.unwrap().doing, Doing::Search);
    }

    /// At night a slug on the written behaviour, half full, and a second one eight or more fine cells from it, no anemone near.
    fn pair() -> World {
        let mut w = with_slug(0, 1, 0.0);
        let id = anemone(&w).unwrap().id;
        let (_, _, e) = w.corals.remove([&w.grid, &w.front], id).unwrap();
        w.ledger.exported.add(e);
        w.animals.polyps.clear();
        w.shape_changed(Layer::Rock, &[]);
        let (x, y) = (w.animals.foragers[0].a.x, w.animals.foragers[0].a.y);
        let far = |s: &(usize, usize)| (s.0 as f32 - x).hypot(s.1 as f32 - y);
        let (x, y) = w.rock_sites().into_iter().filter(|s| far(s) >= 8.0).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
        add(&mut w, Layer3::Rock, false, x as u16, y as u16).unwrap();
        slug(&mut w).written = true;
        for (k, f) in w.animals.foragers.iter_mut().enumerate() {
            f.a.reserve *= 0.8; // (too little to lay)
            f.slug.as_mut().unwrap().genome.diet[0] = 0.5 + 0.1 * k as f32;
        }
        w.ledger.exported = crate::inventory::Elements::default();
        w
    }

    #[test]
    fn two_grown_slugs_meet_and_both_keep_sperm() {
        let mut w = pair();
        let met = (0..90).any(|_| {
            w.step();
            w.animals.foragers.iter().all(|f| f.slug.as_ref().unwrap().sperm.is_some())
        });
        assert!(met, "{:?}", w.animals.foragers.iter().map(|f| (f.a.x, f.a.y, f.slug.as_ref().unwrap().doing)).collect::<Vec<_>>());
        for (k, f) in w.animals.foragers.iter().enumerate() {
            let c = f.slug.as_ref().unwrap();
            assert_eq!((c.sperm.as_ref().unwrap().diet[0], c.spirals_left), (0.5 + 0.1 * (1 - k) as f32, 14));
            assert!(c.mind.reward > 1.0 || c.doing_s <= DT_S, "rewarded");
        }
        // satisfied: neither seeks the other for a week, then both do
        let bd = def_of(&w).berghia.unwrap();
        let f = w.animals.foragers[0].clone();
        let mut c = f.slug.clone().unwrap();
        assert!(sought(&w, &bd, &f, &c).is_none());
        c.since_mated_s = 7.0 * 86_400.0;
        assert_eq!(sought(&w, &bd, &f, &c), Some(1));
        w.animals.check().unwrap();
        // one that has gone is sought no more
        w.animals.foragers.truncate(1);
        assert!(sought(&w, &bd, &f, &c).is_none());
    }

    #[test]
    fn a_small_slug_neither_mates_nor_is_sought() {
        let mut w = pair();
        w.animals.foragers[1].a.c = 5.0e-5;
        let bd = def_of(&w).berghia.unwrap();
        for f in &w.animals.foragers {
            assert!(sought(&w, &bd, f, f.slug.as_ref().unwrap()).is_none());
        }
    }

    #[test]
    fn a_ripe_slug_lays_in_its_shelter_and_pays() {
        let mut w = pair();
        w.animals.foragers.truncate(1);
        let def = def_of(&w);
        let f = &mut w.animals.foragers[0];
        f.a.reserve = 0.25 * f.a.c;
        let c = f.slug.as_mut().unwrap();
        (c.sperm, c.spirals_left) = (Some(Box::new(c.genome.clone())), 2);
        let start = w.inventory();
        let laid = (0..60).any(|_| {
            w.step();
            !w.animals.nursery.spirals.is_empty()
        });
        assert!(laid, "{:?}", slug(&mut w).doing);
        assert!(w.drift_since(start) < 1e-9, "{}", w.drift_since(start));
        w.animals.check().unwrap();
        let s = w.animals.nursery.spirals[0].clone();
        assert_eq!((s.eggs, s.c_each, slug(&mut w).spirals, slug(&mut w).spirals_left), (70.0, def.body.c_egg, 1, 1));
        assert!(slug(&mut w).hidden);
        // it rests; each later spiral is twice as large up to its size's, and the last sperm is gone with the second
        let mut all = std::mem::take(&mut w.animals.foragers);
        slugs_lay(&mut w, &mut all);
        assert_eq!(w.animals.nursery.spirals.len(), 1);
        for (spirals, want) in [(1, 140.0), (9, 1500.0 * all[0].a.c / def.body.c_adult)] {
            let f = &mut all[0];
            f.a.brood_s = 0.0;
            let c = f.slug.as_mut().unwrap();
            (c.doing, c.done, c.spirals, c.sperm) = (Doing::Lay, false, spirals, Some(Box::new(c.genome.clone())));
            slugs_lay(&mut w, &mut all);
            assert_eq!(w.animals.nursery.spirals.last().unwrap().eggs, f64::floor(want));
        }
        assert!(all[0].slug.as_ref().unwrap().sperm.is_none());
    }

    #[test]
    fn a_small_slug_finds_pieces_a_grown_one_does_not() {
        let w = with_slug(0, 0, 0.0);
        let k = anemone(&w).unwrap();
        assert_eq!(least_c(&w, k, 1.33e-4), speck_c(&w, k));
        assert!(least_c(&w, k, 2.1e-6) < 0.1 * speck_c(&w, k));
    }
}
