//! The royal gramma (stage 4, design 2026-12-27-stage4-royal-gramma-design.md): a fish that keeps
//! a hole in the rock (`rock_holes`) it finds by sight, sees falling food, remembers where and when it came (`food_memory`) and
//! chooses what to do by a network of the crab's kind (`crab_net`). It catches small animals outside
//! the rock, and darts to its hole when startled. It sees the person at the glass, is shy of them at first,
//! and comes to them once it has learned that they bring food (`keeper`).

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::animal::body::{o2_stress, speed_scale, tan_stress};
use crate::animal::crab::{SEED_DAY_LIGHT, open_holes, shelter, shelter_for, unfed_s};
use crate::animal::contest::{self, Contest, FighterDef, Rival, Stance};
use crate::animal::crab_life::shelter_of;
use crate::animal::crab_net::{self, Genome, Learning, Mind, N_CIN, Opt, Weights};
use crate::animal::food_memory::FoodMemory;
use crate::animal::keeper::KeeperMemory;
use crate::animal::senses::{Spot, fine_cell, front_light, water_conc, where_is};
use crate::animal::species::{AnimalDef, GrammaDef};
use crate::animal::{Animal, Forager, Layer3};
use crate::config::{CELL_M, DT_S, FINE};
use crate::fields::Field;
use crate::inventory::{BIOMASS_N_PER_C, BIOMASS_P_PER_C};
use crate::rng::Rng;
use crate::world::{Cache, PoolSite, World};

/// What a gramma can choose to do. Its network is the crab's, so each stands at one of the crab's
/// six options; the sixth is `Explore` too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Doing {
    /// In its hole.
    Hide = 0,
    /// Near the hole, close to the rock.
    Hover = 1,
    /// Toward food it sees, or else toward prey.
    Forage = 2,
    /// Where its memory expects food.
    Wait = 3,
    /// To another part of the tank.
    Explore = 4,
}

impl Doing {
    pub const ALL: [Doing; 5] = [Doing::Hide, Doing::Hover, Doing::Forage, Doing::Wait, Doing::Explore];

    pub fn of(opt: Opt) -> Doing {
        Doing::ALL[(opt as usize).min(4)]
    }

    pub fn opt(self) -> Opt {
        Opt::ALL[self as usize]
    }
}

/// An environment cell of the open water a fish swims in: in the front or the rock layer.
pub type Cell = (Layer3, u16, u16);

/// A gramma beyond a forager's body. Format 29.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FishState {
    pub genome: Genome,
    pub mind: Mind,
    pub memory: FoodMemory,
    /// What it is doing, for how long, how long that has found nothing, s, and whether it is done.
    pub doing: Doing,
    pub doing_s: f64,
    pub lack_s: f64,
    pub done: bool,
    /// Where that takes it.
    pub to: Option<Cell>,
    /// How long it has seen no food, and how long since food came into its sight, s (`look`).
    pub unseen_s: f64,
    pub seen_s: f64,
    /// Its harm a step ago, and the lamp's light (`lamp_seen`).
    pub harm_before: f32,
    pub light_before: Option<f32>,
    /// How long it still hides from what startled it, s; counted once it is in its hole.
    pub startled_s: f64,
    /// The slot of its hole, and whether it is in it, out of sight and seeing nothing.
    pub home: Option<u32>,
    pub hidden: bool,
    /// Food swallowed and not yet digested: carbon, nitrogen and phosphorus, mol.
    pub gut: [f64; 3],
    /// Whether it learns from reward, and whether it remembers food; the latter is off only in the
    /// twins of the learning test.
    pub learning: bool,
    pub remembers: bool,
    /// What it knows of the person at the glass. Format 30.
    pub keeper: KeeperMemory,
    /// What it knows of its rivals and does about one. Format 32.
    pub contest: Contest,
    /// Whether it chooses by the written behaviour (`seed_rule`): only while its first network is
    /// fitted (`gramma_fit`).
    #[serde(skip)]
    pub(crate) written: bool,
}

impl FishState {
    /// A fish with the network `genome` in a tank of `long` by `high` fine cells that knows nothing.
    pub fn new(genome: Genome, long: usize, high: usize) -> FishState {
        FishState {
            mind: Mind::new(&genome),
            genome,
            memory: FoodMemory::new(long, high),
            doing: Doing::Hide,
            doing_s: 0.0,
            lack_s: 0.0,
            done: false,
            to: None,
            unseen_s: 0.0,
            seen_s: 0.0,
            harm_before: 0.0,
            light_before: None,
            startled_s: 0.0,
            home: None,
            hidden: false,
            gut: [0.0; 3],
            learning: true,
            remembers: true,
            keeper: KeeperMemory::default(),
            contest: Contest::default(),
            written: false,
        }
    }

    /// `reward` came to it, days of upkeep: both its networks learn from it.
    pub(crate) fn earn(&mut self, reward: f32) {
        self.mind.reward += reward;
        self.contest.reward += reward;
    }

    /// How much it expects to be beaten at (x, y), 0 to 1.
    fn dreads(&self, x: f32, y: f32) -> f32 {
        if self.contest.beaten.is_empty() { 0.0 } else { self.contest.dreads(self.memory.place_of(x, y)) }
    }

    /// Checks its numbers, a fish of a species with `foods` foods; names the first fault.
    pub fn check(&self, foods: usize) -> Result<(), String> {
        crab_net::check(&self.genome, &self.mind, foods)?;
        self.keeper.check()?;
        self.contest.check()?;
        let amounts = [self.doing_s, self.lack_s, self.unseen_s, self.seen_s, self.startled_s, self.gut[0], self.gut[1], self.gut[2]];
        if !amounts.iter().all(|v| v.is_finite() && *v >= 0.0) || !self.harm_before.is_finite() || self.light_before.is_some_and(|l| !l.is_finite()) {
            return Err("a fish's times, gut or harm hold a number that is no quantity".into());
        }
        Ok(())
    }
}

/// The network the first grammas start with, fitted to `seed_rule` (`gramma_fit`).
pub(crate) fn first_network() -> &'static Weights {
    static START: std::sync::OnceLock<Weights> = std::sync::OnceLock::new();
    START.get_or_init(|| {
        postcard::from_bytes(include_bytes!("../../animals/gramma/stock.bin")).expect("animals/gramma/stock.bin is a network")
    })
}

/// What the first grammas inherit.
pub fn starting_genome(def: &AnimalDef, learn: Learning) -> Genome {
    Genome { start: first_network().clone(), learn, diet: def.diet.foods.iter().map(|(_, w)| *w as f32).collect() }
}

/// What the network reads, each from -1 to 1. Distances are in shares of how far it sees.
pub const GIN_LIGHT: usize = 0;
pub const GIN_CLOCK_SIN: usize = 1;
pub const GIN_CLOCK_COS: usize = 2;
pub const GIN_RESERVE: usize = 3;
/// How full its gut is, and how long it has gone unfed, days, 1 at most.
pub const GIN_GUT: usize = 4;
pub const GIN_SINCE_MEAL: usize = 5;
pub const GIN_HARM: usize = 6;
pub const GIN_O2_STRESS: usize = 7;
pub const GIN_TAN_STRESS: usize = 8;
pub const GIN_HIDDEN: usize = 9;
pub const GIN_HOME_DISTANCE: usize = 10;
/// The food in its sight (`much`) and how far the nearest is.
pub const GIN_FOOD: usize = 11;
pub const GIN_FOOD_DISTANCE: usize = 12;
/// The strongest expectation (`Goal`), and the way to its place.
pub const GIN_EXPECT: usize = 13;
pub const GIN_EXPECT_DISTANCE: usize = 14;
pub const GIN_EXPECT_X: usize = 15;
pub const GIN_EXPECT_Y: usize = 16;
pub const GIN_ONE: usize = 17;
/// One entry per `Doing`: 1 for the one it is at.
pub const GIN_DOING: usize = 18;
/// The prey in its sight (`PREY_MUCH_C`).
pub const GIN_PREY: usize = 23;

/// How shy it is of the person at the glass while they are there (`keeper`), 0 with nobody there.
pub const GIN_SHY: usize = 24;

/// Food in sight that counts as much, mol C (`much`; author's call: half a day's need of a 5 cm
/// fish).
const MUCH_C: f64 = 2.5e-4;
/// Prey in sight that counts as much, mol C (author's call: five copepods), and the least worth going
/// for (`GIN_PREY`; author's call: one copepod).
const PREY_MUCH_C: f64 = 1.0e-6;
pub const SEED_PREY: f32 = 0.15;
/// An expectation is read against this one (`read_expected`; author's call).
const EXPECT_HALF: f32 = 0.05;
/// From these on the written behaviour waits, forages, and explores (author's calls): the
/// expectation read, the fullest gut at each, days unfed.
pub const SEED_EXPECT: f32 = 0.3;
pub const SEED_WAIT_GUT: f32 = 0.6;
pub const SEED_FORAGE_GUT: f32 = 0.9;
pub const SEED_UNFED: f32 = 0.25;
/// Shyness of the person there from which on the written behaviour hides (author's call).
pub const SEED_SHY: f32 = 0.3;
/// Food in sight worth going for (`GIN_FOOD`; author's call: about half a morsel).
pub const SEED_FOOD: f32 = 0.05;
/// A choice that finds no food for so long is over, and one that is not to forage is kept so long
/// at least while food is in sight, s (author's calls).
const LACK_S: f64 = 60.0;
const LOOK_AGAIN_S: f64 = 20.0;
/// Harm that rises by more than this in a step startles it (the crab's). Foul water harms far slower, and
/// nothing else hurts a fish yet: this is for what may.
const HARM_JUMP: f32 = 0.05;
/// Food is new to it after so long without any in sight, and it remembers where it was in the first
/// moments, s (author's calls, 2026-12-28: the current spreads a meal within some minutes, and what drifts
/// about later says nothing of where it came from). Those moments count as ten minutes of looking.
const QUIET_S: f64 = 600.0;
const NEW_S: f64 = 30.0;
const NEW_COUNTS_S: f64 = 600.0;
/// A change of the lamp's light in a step that startles it, share of its scale (author's call; the lamp
/// comes and goes over hours).
const LIGHT_JUMP: f32 = 0.2;
const SALT_STRIKE: u64 = 0xF154_0003;
const SALT_CHOOSE: u64 = 0xF154_0001;
const SALT_PLACE: u64 = 0xF154_0002;
const SALT_RIVAL: u64 = 0xF154_0005;
const SALT_BITE: u64 = 0xF154_0006;

/// How much `c` mol C in sight is against `most`, 0 to 1.
fn share_of(c: f64, most: f64) -> f32 {
    (1.0 - (-c / most).exp()) as f32
}

/// How much food `c` mol C in sight is, 0 to 1.
fn much(c: f64) -> f32 {
    share_of(c, MUCH_C)
}

/// An expectation as the network reads it, 0 to 1: a meal is in sight for some minutes of an hour,
/// so the memory's numbers stay small.
pub fn read_expected(v: f32) -> f32 {
    v / (v + EXPECT_HALF)
}

/// The known behaviour of a gramma as a plain rule of its choices, which its first network is
/// fitted to: in the hole in the dark, and while someone it is shy of is at the glass; to food it sees while it has room; to where food is
/// expected soon while it is hungry, else to prey it sees; after a quarter of a day unfed, exploring every second time;
/// else hovering by its hole.
pub fn seed_rule(x: &[f32; N_CIN]) -> Doing {
    if x[GIN_LIGHT] <= SEED_DAY_LIGHT || x[GIN_SHY] > SEED_SHY {
        Doing::Hide
    } else if x[GIN_FOOD] > SEED_FOOD && x[GIN_GUT] < SEED_FORAGE_GUT {
        Doing::Forage
    } else if x[GIN_EXPECT] > SEED_EXPECT && x[GIN_GUT] < SEED_WAIT_GUT {
        Doing::Wait
    } else if x[GIN_PREY] > SEED_PREY && x[GIN_GUT] < SEED_WAIT_GUT {
        Doing::Forage
    } else if x[GIN_SINCE_MEAL] > SEED_UNFED && x[GIN_DOING + Doing::Hover as usize] > 0.5 {
        Doing::Explore
    } else {
        Doing::Hover
    }
}

/// Whether a fish can be in the environment cell `c`: open water all through.
pub fn open(w: &World, c: Cell) -> bool {
    let (x, y) = (c.1 as usize * FINE, c.2 as usize * FINE);
    (0..FINE * FINE).all(|i| matches!(where_is(w, c.0, x + i % FINE, y + i / FINE), Spot::Water | Spot::Surface { .. }))
}

/// The cell the animal is in; in the front layer for one in the back.
fn cell_of(w: &World, f: &Forager) -> Cell {
    let (x, y) = fine_cell(w, f.a.x, f.a.y);
    let layer = if f.a.layer == Layer3::Rock { Layer3::Rock } else { Layer3::Front };
    (layer, (x / FINE) as u16, (y / FINE) as u16)
}

/// The middle of the cell `c`, fine cells.
fn middle(c: Cell) -> (f32, f32) {
    ((f32::from(c.1) + 0.5) * FINE as f32, (f32::from(c.2) + 0.5) * FINE as f32)
}

/// How far (x, y) is from the middle of `c` along and up the tank, fine cells.
fn far(c: Cell, x: f32, y: f32) -> f32 {
    let (cx, cy) = middle(c);
    (cx - x).hypot(cy - y)
}

/// The shortest open way from `from` to a cell that `goal` takes, without `from` itself (empty where
/// it is the goal): from cell to cell, across corners, and between the two layers.
fn way(w: &World, from: Cell, goal: impl Fn(Cell) -> bool) -> Option<Vec<Cell>> {
    let mut came: HashMap<Cell, Cell> = HashMap::from([(from, from)]);
    let mut todo = VecDeque::from([from]);
    while let Some(at) = todo.pop_front() {
        if goal(at) {
            let mut back = Vec::new();
            let mut c = at;
            while c != from {
                back.push(c);
                c = came[&c];
            }
            back.reverse();
            return Some(back);
        }
        let other = if at.0 == Layer3::Front { Layer3::Rock } else { Layer3::Front };
        let beside = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().filter_map(|(dx, dy)| {
            Some((at.0, u16::try_from(i32::from(at.1) + dx).ok()?, u16::try_from(i32::from(at.2) + dy).ok()?))
        });
        for c in beside.chain([(other, at.1, at.2)]) {
            // (`open` is false beyond the tank)
            if !came.contains_key(&c) && open(w, c) {
                came.insert(c, at);
                todo.push_back(c);
            }
        }
    }
    None
}

/// Whether the straight line from the cell `from` to (x, y) runs through open water of `layer`.
fn clear(w: &World, layer: Layer3, from: Cell, x: f32, y: f32) -> bool {
    let (x0, y0) = middle(from);
    let steps = ((x - x0).abs().max((y - y0).abs()) / FINE as f32).ceil().max(1.0);
    (0..=steps as usize).all(|i| {
        let t = i as f32 / steps;
        let (px, py) = (x0 + t * (x - x0), y0 + t * (y - y0));
        px >= 0.0 && py >= 0.0 && open(w, (layer, (px as usize / FINE) as u16, (py as usize / FINE) as u16))
    })
}

/// Whether a fish at `from` sees the point (x, y) of the front layer: within `reach` fine cells
/// and with no rock, sand or coral between, in the front layer or its own.
fn sees(w: &World, from: Cell, x: f32, y: f32, reach: f32) -> bool {
    far(from, x, y) <= reach && (clear(w, Layer3::Front, from, x, y) || (from.0 == Layer3::Rock && clear(w, Layer3::Rock, from, x, y)))
}

/// Whether a fish at `from` sees the animal `a` within `reach` fine cells: outside the rock, in the
/// layer it is in or stands before, with nothing between.
fn sees_animal(w: &World, from: Cell, a: &Animal, reach: f32) -> bool {
    let layer = layer_of(a);
    layer != Layer3::Back && far(from, a.x, a.y) <= reach && clear(w, layer, from, a.x, a.y)
}

/// The layer whose water the animal `a` is in.
fn layer_of(a: &Animal) -> Layer3 {
    if a.on_face || a.on_glass { Layer3::Front } else { a.layer }
}

/// The chance that a strike at `a` succeeds; `None` for what the fish does not eat.
fn catches(w: &World, def: &AnimalDef, gd: &GrammaDef, a: &Animal) -> Option<f64> {
    let prey = w.animals.defs.get(a.species as usize)?;
    let k = def.eats_animals.iter().position(|n| *n == prey.name)?;
    gd.catch.get(k).copied()
}

/// The lamp's light as the fish feels it in its hole too, 0 to 1: at the surface over the feeding ring,
/// where nothing shades it.
fn lamp_seen(w: &World) -> f32 {
    light_before(w, (Layer3::Front, w.food.ring / FINE as u16, 0))
}

/// The keeper's hand at (x, y), `radius` wide, fine cells: every gramma that sees some of it darts to its
/// hole. One in its hole or in the dark sees nothing.
pub(crate) fn startle(w: &mut World, x: f32, y: f32, radius: f32) {
    let reach = (radius / FINE as f32).ceil() as i32;
    let sees_hand = |f: &Forager| {
        let gd = w.animals.defs.get(f.a.species as usize)?.gramma.as_ref()?;
        let at = cell_of(w, f);
        let looks = !f.fish.as_ref()?.hidden && light_before(w, at) > SEED_DAY_LIGHT;
        let mut hand = (-reach..=reach).flat_map(|i| (-reach..=reach).map(move |j| ((i * FINE as i32) as f32, (j * FINE as i32) as f32)));
        (looks && hand.any(|(i, j)| i.hypot(j) <= radius && sees(w, at, x + i, y + j, gd.sight_fine))).then_some(gd.startled_s)
    };
    let startled: Vec<_> = w.animals.foragers.iter().map(sees_hand).collect();
    for (f, s) in w.animals.foragers.iter_mut().zip(startled) {
        if let (Some(c), Some(s)) = (f.fish.as_deref_mut(), s) {
            c.startled_s = s;
            c.keeper.hand();
        }
    }
}

/// What a fish sees and remembers: the carbon of the food in its sight, mol, the nearest morsel
/// (its place and how far), and where it expects food most.
#[derive(Default)]
struct Around {
    food_c: f64,
    nearest: Option<(f32, f32, f32)>,
    /// The carbon of the prey in its sight, mol, and the nearest: its cell and how far.
    prey_c: f64,
    prey: Option<(Cell, f32)>,
    goal: Option<Goal>,
    /// Whether food came into its sight just now, after a while without.
    new_food: bool,
}

/// Where a fish expects food: at a place of its memory in the next half hour, or before the person at the
/// glass (`by_keeper`), whichever is the stronger.
#[derive(Clone, Copy)]
struct Goal {
    x: f32,
    y: f32,
    /// How strongly, as the network reads it, 0 to 1.
    much: f32,
    by_keeper: bool,
}

/// The local hour, 0 to 24.
pub(crate) fn hour(w: &World) -> f64 {
    f64::from(w.clock.second_of_day(w.step)) / 3600.0
}

/// How light it is in the open water before the fish, from 0 to 1. (In its hole it is dark all
/// day.)
pub(crate) fn light_before(w: &World, at: Cell) -> f32 {
    let l = front_light(w, at.1 as usize * FINE, at.2 as usize * FINE).max(0.0);
    l / (1.0 + l)
}

/// Food where it is sure to be beaten is as good to it as food so much farther off, fine cells (author's call: as far as it
/// notices a rival).
const DREAD_FINE: f32 = 83.0;

/// Looks about from `at`. Of the food and prey in its sight it has the nearest in mind, and rather one where it was not beaten. Where the fish remembers, every place of the memory in its sight is
/// remembered: with its food in the first moments after food came into sight (`NEW_S`), and as empty
/// while there has been none for a while (`QUIET_S`). What drifts about in between is not.
fn look(w: &World, def: &AnimalDef, gd: &GrammaDef, c: &mut FishState, at: Cell, dt_s: f64) -> Around {
    let mut around = Around::default();
    c.unseen_s += dt_s;
    if !c.hidden && light_before(w, at) > SEED_DAY_LIGHT {
        let (mut food_by, mut prey_by) = (f32::MAX, f32::MAX);
        let mut in_place = vec![0.0f64; c.memory.places()];
        for m in &w.food.morsels {
            let d = far(at, m.x, m.y);
            if sees(w, at, m.x, m.y, gd.sight_fine) {
                around.food_c += m.left[0];
                in_place[c.memory.place_of(m.x, m.y)] += m.left[0];
                let felt = d + DREAD_FINE * c.dreads(m.x, m.y);
                if felt < food_by {
                    food_by = felt;
                    around.nearest = Some((m.x, m.y, d));
                }
            }
        }
        for a in &w.animals.list {
            let d = far(at, a.x, a.y);
            if d <= gd.prey_sight_fine && catches(w, def, gd, a).is_some() && sees_animal(w, at, a, gd.prey_sight_fine) {
                around.prey_c += a.carbon();
                let felt = d + DREAD_FINE * c.dreads(a.x, a.y);
                if felt < prey_by {
                    prey_by = felt;
                    around.prey = Some(((layer_of(a), (a.x as usize / FINE) as u16, (a.y as usize / FINE) as u16), d));
                }
            }
        }
        if much(around.food_c) > SEED_FOOD {
            around.new_food = c.unseen_s > QUIET_S;
            c.seen_s = if around.new_food { 0.0 } else { c.seen_s } + dt_s;
            c.unseen_s = 0.0;
        }
        let counts_s = if c.unseen_s > QUIET_S {
            dt_s
        } else if c.unseen_s == 0.0 && c.seen_s <= NEW_S {
            dt_s * NEW_COUNTS_S / NEW_S
        } else {
            0.0
        };
        if c.remembers && counts_s > 0.0 {
            let (long, high) = c.memory.size();
            for (place, food) in in_place.iter().enumerate() {
                let (x, y) = c.memory.middle(place);
                let points = [(0.0, 0.0), (-0.25, 0.0), (0.25, 0.0), (0.0, -0.25), (0.0, 0.25)];
                if *food > 0.0 || points.iter().any(|(px, py)| sees(w, at, x + px * long, y + py * high, gd.sight_fine)) {
                    c.memory.see(place, hour(w), much(*food), counts_s);
                }
            }
        }
    }
    around
}

/// Where the fish expects food most.
fn goal(w: &World, c: &FishState) -> Option<Goal> {
    let remembered = c.memory.best_by(hour(w), |place| 1.0 - c.contest.dreads(place)).map(|(place, v)| {
        let (x, y) = c.memory.middle(place);
        Goal { x, y, much: read_expected(v), by_keeper: false }
    });
    let keeper = c.keeper.expects().map(|((x, y), much)| Goal { x, y, much, by_keeper: true });
    keeper.into_iter().chain(remembered).max_by(|a, b| a.much.total_cmp(&b.much))
}

/// Where a fish at `at` sees the person at the glass: in the light, out of its hole, and with nothing between
/// it and the front glass. How far along the glass they stand does not matter: a person is large.
fn sees_keeper(w: &World, c: &FishState, at: Cell) -> Option<(f32, f32)> {
    let k = w.keeper.filter(|k| w.step <= k.until)?;
    let looks = !c.hidden && light_before(w, at) > SEED_DAY_LIGHT && open(w, (Layer3::Front, at.1, at.2));
    looks.then_some((f32::from(k.x) + 0.5, f32::from(k.y) + 0.5))
}

/// What the fish's network reads (`GIN_*`).
fn inputs(w: &World, cache: &Cache, def: &AnimalDef, gd: &GrammaDef, f: &Forager, at: Cell, around: &Around) -> [f32; N_CIN] {
    let mut x = [0.0f32; N_CIN];
    let Some(c) = f.fish.as_deref() else { return x };
    let share = |fine: f32| fine / gd.sight_fine;
    x[GIN_LIGHT] = light_before(w, at);
    let turn = hour(w) / 24.0 * std::f64::consts::TAU;
    (x[GIN_CLOCK_SIN], x[GIN_CLOCK_COS]) = (turn.sin() as f32, turn.cos() as f32);
    x[GIN_RESERVE] = (f.a.reserve / (def.body.reserve_max * f.a.c)) as f32;
    x[GIN_GUT] = (c.gut[0] / (gd.gut_share * f.a.c)) as f32;
    x[GIN_SINCE_MEAL] = (f.a.since_meal_s / 86_400.0) as f32;
    x[GIN_HARM] = f.a.harm;
    let conc = water_conc(w, cache, at.0, at.1 as usize, at.2 as usize);
    x[GIN_O2_STRESS] = o2_stress(def, conc[Field::O2 as usize]) as f32;
    x[GIN_TAN_STRESS] = tan_stress(def, conc[Field::Tan as usize]) as f32;
    x[GIN_HIDDEN] = f32::from(u8::from(c.hidden));
    let door = c.home.and_then(|slot| shelter(cache, slot)).and_then(|s| s.cells.first());
    x[GIN_HOME_DISTANCE] = door.map_or(1.0, |&(hx, hy)| share(far(at, f32::from(hx), f32::from(hy))));
    x[GIN_FOOD] = much(around.food_c);
    x[GIN_PREY] = share_of(around.prey_c, PREY_MUCH_C);
    x[GIN_FOOD_DISTANCE] = around.nearest.map_or(1.0, |n| share(n.2));
    x[GIN_EXPECT_DISTANCE] = 1.0;
    if let Some(Goal { x: px, y: py, much, .. }) = around.goal {
        let (cx, cy) = middle(at);
        x[GIN_EXPECT] = much;
        x[GIN_EXPECT_DISTANCE] = share((px - cx).hypot(py - cy));
        (x[GIN_EXPECT_X], x[GIN_EXPECT_Y]) = (share(px - cx), share(py - cy));
    }
    x[GIN_SHY] = c.keeper.alarm();
    x[GIN_ONE] = 1.0;
    x[GIN_DOING + c.doing as usize] = 1.0;
    x.map(|v| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 })
}

/// What the fish `f` would read now; it remembers nothing of this look.
pub(crate) fn sense(w: &World, cache: &Cache, f: &Forager) -> Option<[f32; N_CIN]> {
    let def = w.animals.defs.get(f.a.species as usize)?;
    let gd = def.gramma.as_ref()?;
    let mut c = f.fish.as_deref()?.clone();
    let at = cell_of(w, f);
    c.remembers = false;
    let mut around = look(w, def, gd, &mut c, at, 0.0);
    around.goal = goal(w, &c);
    Some(inputs(w, cache, def, gd, f, at, &around))
}

/// The cells of the hole `site` a fish can be in: the rock's face is reached from the front layer.
fn doors<'a>(w: &'a World, site: &'a PoolSite) -> impl Iterator<Item = Cell> + 'a {
    let layer = if site.face { Layer3::Front } else { site.layer };
    site.cells.iter().map(move |&(x, y)| (layer, x / FINE as u16, y / FINE as u16)).filter(|c| open(w, *c))
}

/// How wide and how high a fish of `c` mol structural carbon is, its fins folded, mm: shares of its
/// length (author's call, by the drawn body).
fn girth(def: &AnimalDef, c: f64) -> (f64, f64) {
    (0.15 * length_mm(def, c), 0.33 * length_mm(def, c))
}

/// It feels a hole in the dark from so near, fine cells (author's call: its own length).
const FEELS_FINE: f32 = 17.0;

/// The hole with the shortest way from `at` of those the fish `f` sees, or feels in the dark: one it fits
/// into, held by no crab and by no other fish.
fn nearest_hole(w: &World, cache: &Cache, def: &AnimalDef, gd: &GrammaDef, f: &Forager, at: Cell) -> Option<u32> {
    let others = w.animals.foragers.iter().filter(|o| o.a.id != f.a.id);
    let taken: Vec<u32> = others.filter_map(|o| shelter_of(o).or_else(|| o.fish.as_ref()?.home)).collect();
    let reach = if light_before(w, at) > SEED_DAY_LIGHT { gd.sight_fine } else { FEELS_FINE };
    let mut holes: HashMap<Cell, u32> = HashMap::new();
    for h in cache.rock_holes.iter().filter(|h| !taken.contains(&h.slot)) {
        let Some(site) = shelter_for(cache, h.slot, girth(def, f.a.c)) else { continue };
        for c in doors(w, site).filter(|c| sees(w, at, middle(*c).0, middle(*c).1, reach)) {
            holes.insert(c, h.slot);
        }
    }
    if holes.is_empty() {
        return None;
    }
    let there = way(w, at, |c| holes.contains_key(&c))?;
    holes.get(there.last().unwrap_or(&at)).copied()
}

/// It tries for a hole another fish holds if it is at least this sure to win it (`Contest::belief`; author's call: it
/// tries against its equals).
const TRIES_FROM: f32 = -0.1;

/// The door of the nearest hole in the fish's sight that it fits into and another fish holds, one it may win it from:
/// where it goes when it finds no free one.
fn held_hole(w: &World, cache: &Cache, def: &AnimalDef, gd: &GrammaDef, f: &Forager, c: &FishState, at: Cell) -> Option<Cell> {
    def.fighter.as_ref()?;
    let reach = if light_before(w, at) > SEED_DAY_LIGHT { gd.sight_fine } else { FEELS_FINE };
    let doors_of = |o: &Forager| {
        let slot = o.fish.as_ref()?.home?;
        let tries = o.a.id != f.a.id && c.contest.belief(o.a.id, contest::heavier(f.a.c, o.a.c)) >= TRIES_FROM;
        let door = shelter_for(cache, slot, girth(def, f.a.c)).filter(|_| tries).and_then(|s| doors(w, s).next())?;
        sees(w, at, middle(door).0, middle(door).1, reach).then_some(door)
    };
    let near = |d: &Cell| far(at, middle(*d).0, middle(*d).1);
    w.animals.foragers.iter().filter_map(doors_of).min_by(|a, b| near(a).total_cmp(&near(b)))
}

/// One of the open cells for which `fits`, by the fish's draw of the step; the more it expects to be beaten at one the less
/// likely.
fn drawn_cell(w: &World, id: u64, c: &FishState, fits: impl Fn(Cell) -> bool) -> Option<Cell> {
    let (gw, gh) = (w.grid.w as u16, w.grid.h as u16);
    let all = [Layer3::Front, Layer3::Rock].into_iter().flat_map(|l| (0..gh).flat_map(move |y| (0..gw).map(move |x| (l, x, y))));
    let cells: Vec<Cell> = all.filter(|k| fits(*k) && open(w, *k)).collect();
    let likely = |k: &Cell| f64::from(1.0 - c.dreads(middle(*k).0, middle(*k).1)).max(0.01);
    let mut left = Rng::new(w.cfg.seed ^ SALT_PLACE, w.step, id).unit() * cells.iter().map(likely).sum::<f64>();
    let drawn = cells.iter().find(|k| {
        left -= likely(k);
        left < 0.0
    });
    drawn.or(cells.last()).copied()
}

/// Whether the cell has rock beside, below, above or (in the front layer) behind it.
fn by_rock(w: &World, c: Cell) -> bool {
    use crate::grid::CellKind::Rock;
    let grid = if c.0 == Layer3::Front { &w.front } else { &w.grid };
    let rock = |g: &crate::grid::Grid, dx: i32, dy: i32| {
        let (x, y) = (i32::from(c.1) + dx, i32::from(c.2) + dy);
        x >= 0 && y >= 0 && (x as usize) < g.w && (y as usize) < g.h && g.kind(x as usize, y as usize) == Rock
    };
    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| rock(grid, dx, dy)) || (c.0 == Layer3::Front && rock(&w.grid, 0, 0))
}

/// The door of the fish's own hole.
fn door_of(w: &World, cache: &Cache, c: &FishState) -> Option<Cell> {
    c.home.and_then(|slot| shelter(cache, slot)).and_then(|s| doors(w, s).next())
}

/// Where the choice `doing` takes the fish. To hide without a hole it goes to one `held` by another fish, else along
/// the rock to look for one, while it is light enough to see.
fn aim(w: &World, cache: &Cache, gd: &GrammaDef, f: &Forager, c: &FishState, at: Cell, around: &Around, held: Option<Cell>) -> Option<Cell> {
    let home = door_of(w, cache, c);
    match c.doing {
        Doing::Hide if held.is_some() => held,
        Doing::Hide if c.home.is_none() && light_before(w, at) > SEED_DAY_LIGHT => drawn_cell(w, f.a.id, c, |k| by_rock(w, k)),
        Doing::Hide => home,
        Doing::Hover => {
            let (hx, hy) = middle(home.unwrap_or(at));
            drawn_cell(w, f.a.id, c, |k| far(k, hx, hy) <= gd.hover_fine && by_rock(w, k))
        }
        Doing::Forage => None, // it follows the food or the prey (`swim`)
        Doing::Wait => {
            let (x, y) = around.goal.map(|g| (g.x, g.y))?;
            let (gw, gh) = (w.grid.w as u16, w.grid.h as u16);
            let front = (0..gh).flat_map(|y| (0..gw).map(move |x| (Layer3::Front, x, y))).filter(|k| open(w, *k));
            front.min_by(|a, b| far(*a, x, y).total_cmp(&far(*b, x, y)))
        }
        Doing::Explore => drawn_cell(w, f.a.id, c, |_| true),
    }
}

/// One step of the fish `f`: it looks and remembers, and while it has no hole it takes the nearest it sees; if what it does is over, its network learns
/// from what came of it and chooses anew; then it swims. In the dark, and startled by a
/// jump of the lamp's light, sharp new harm or the keeper's hand (`startle`), it goes to its hole whatever
/// its network says (reflexes).
pub(crate) fn fish_turn(w: &World, cache: &Cache, def: &AnimalDef, f: &mut Forager, dt_s: f64) {
    let Some(gd) = &def.gramma else { return };
    free(w, f);
    let at = cell_of(w, f);
    let Some(mut c) = f.fish.take() else { return };
    if c.home.is_some_and(|slot| shelter_for(cache, slot, girth(def, f.a.c)).is_none_or(|s| doors(w, s).next().is_none())) {
        (c.home, c.hidden, c.to) = (None, false, None); // grown over, or it has outgrown it
    }
    if c.home.is_none() {
        c.home = nearest_hole(w, cache, def, gd, f, at);
        c.done |= c.home.is_some() && c.doing == Doing::Hide;
    }
    let mut around = look(w, def, gd, &mut c, at, dt_s);
    let visited = c.keeper.visit.is_some();
    let seen = sees_keeper(w, &c, at).filter(|_| c.remembers);
    c.keeper.pass(seen, around.new_food, dt_s);
    around.goal = goal(w, &c);
    // someone has come to the glass, or is gone and it hid from them or waited for them: it chooses anew
    let there = c.keeper.visit.is_some();
    c.done |= (there && !visited) || (visited && !there && matches!(c.doing, Doing::Hide | Doing::Wait));
    f.fish = Some(c);
    let x = inputs(w, cache, def, gd, f, at, &around);
    let Some(mut c) = f.fish.take() else { return };
    let busy = def.fighter.as_ref().is_some_and(|d| rival_turn(w, cache, def, gd, d, f, &mut c, at, &around, dt_s));
    let dark = x[GIN_LIGHT] <= SEED_DAY_LIGHT;
    c.lack_s = if around.nearest.is_some() || around.prey.is_some() { 0.0 } else { c.lack_s + dt_s };
    let hurt = f.a.harm - c.harm_before > HARM_JUMP;
    c.harm_before = f.a.harm;
    let lamp = lamp_seen(w);
    if hurt || c.light_before.is_some_and(|l| (lamp - l).abs() > LIGHT_JUMP) {
        c.startled_s = gd.startled_s;
    }
    c.light_before = Some(lamp);
    let must_hide = dark || c.startled_s > 0.0;
    let room = x[GIN_GUT] < SEED_FORAGE_GUT;
    // the person is what it expects food from most, and it does something else
    let called = |c: &FishState| !matches!(c.doing, Doing::Wait | Doing::Hide) && around.goal.is_some_and(|g| g.by_keeper);
    let over = match c.doing {
        Doing::Forage => c.lack_s >= LACK_S || x[GIN_GUT] >= 1.0,
        _ => !dark && c.doing_s >= LOOK_AGAIN_S && ((room && x[GIN_FOOD] > SEED_FOOD) || called(&c)),
    };
    if hurt || over || c.done || (must_hide && c.doing != Doing::Hide) || c.doing_s >= gd.option_max_s || c.doing_s == 0.0 {
        let days = c.doing_s / 86_400.0;
        crab_net::learn(&c.genome, &mut c.mind, &x, days, c.learning);
        // (the option drawn is the one that is credited, the sixth too)
        let opt = if must_hide {
            Opt::ALL[Doing::Hide as usize]
        } else if c.written {
            seed_rule(&x).opt()
        } else {
            crab_net::choose(&c.genome, &c.mind, &x, Rng::new(w.cfg.seed ^ SALT_CHOOSE, w.step, f.a.id).unit())
        };
        c.doing = Doing::of(opt);
        crab_net::note_choice(&c.genome, &mut c.mind, &x, opt, days);
        (c.doing_s, c.lack_s, c.done) = (0.0, 0.0, false);
        let held = if c.doing == Doing::Hide && c.home.is_none() { held_hole(w, cache, def, gd, f, &c, at) } else { None };
        c.to = aim(w, cache, gd, f, &c, at, &around, held);
    } else if c.doing == Doing::Wait && around.goal.is_some_and(|g| g.by_keeper) {
        c.to = aim(w, cache, gd, f, &c, at, &around, None); // it follows them along the glass
    }
    c.doing_s += dt_s;
    if !busy {
        swim(w, def, f, &mut c, at, &around, dt_s);
    }
    if c.startled_s > 0.0 && (c.hidden || c.home.is_none() || c.to.is_none()) {
        c.startled_s = (c.startled_s - dt_s).max(0.0);
        c.done |= c.startled_s == 0.0;
    }
    f.fish = Some(c);
}

/// Two fish that took the same hole in one step: the one nearest to its door has it, the first at a tie; the other chooses
/// anew. (One that wants a hole another holds has to win it: `rival_turn`.)
pub(crate) fn one_fish_a_hole(w: &World, cache: &Cache, foragers: &mut [Forager]) {
    let way_to = |f: &Forager| {
        let door = door_of(w, cache, f.fish.as_ref()?)?;
        Some(far(door, f.a.x, f.a.y))
    };
    let mut order: Vec<(f32, usize)> = foragers.iter().enumerate().filter_map(|(k, f)| Some((way_to(f)?, k))).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0)); // (stable: forager order at a tie)
    // (who had it before the step keeps it)
    let had = |f: &Forager| w.animals.foragers.iter().any(|o| o.a.id == f.a.id && o.fish.as_ref().map(|c| c.home) == f.fish.as_ref().map(|c| c.home));
    order.sort_by_key(|(_, k)| !had(&foragers[*k]));
    let mut taken = Vec::new();
    for (_, k) in order {
        let Some(c) = foragers[k].fish.as_deref_mut() else { continue };
        let Some(slot) = c.home else { continue };
        if taken.contains(&slot) {
            (c.home, c.hidden, c.done) = (None, false, true);
        } else {
            taken.push(slot);
        }
    }
}

/// The rival the fish `f` notices: one that is busy with it before all others, else the nearest. In the dark, and from or in a
/// hole, only one so near that it feels it. What both want is what it would take of the food in sight, by the room of a
/// gut of its size, and a hole: its own with the other at its door, or the one it wants with its holder there.
fn notice(w: &World, cache: &Cache, def: &AnimalDef, gd: &GrammaDef, d: &FighterDef, f: &Forager, c: &FishState, at: Cell, around: &Around) -> Option<Rival> {
    let dark = light_before(w, at) <= SEED_DAY_LIGHT;
    let to_me = |o: &Forager| {
        let t = &o.fish.as_ref()?.contest;
        (t.with == Some(f.a.id)).then_some(t.stance)
    };
    let sees_it = |o: &&Forager| {
        let hidden = o.fish.as_ref().is_some_and(|k| k.hidden);
        let reach = if dark || c.hidden || hidden { FEELS_FINE } else { d.notice_fine };
        o.a.id != f.a.id && o.fish.is_some() && sees_animal(w, at, &o.a, reach)
    };
    let (o, d2) = w.animals.foragers.iter().filter(sees_it).map(|o| (o, far(at, o.a.x, o.a.y))).min_by(|a, b| {
        let busy = |o: &Forager| to_me(o).is_none_or(|s| s == Stance::LetBe);
        busy(a.0).cmp(&busy(b.0)).then(a.1.total_cmp(&b.1))
    })?;
    let room = (gd.gut_share * f.a.c - c.gut[0]).max(0.0);
    let (mine, its) = (door_of(w, cache, c), o.fish.as_ref().and_then(|k| door_of(w, cache, k)));
    let at_door = |door: Option<Cell>, a: &Animal| door.is_some_and(|k| far(k, a.x, a.y) <= FEELS_FINE);
    // (one in its own hole beside it is a neighbour)
    let hole = if mine.is_some() { at_door(mine, &o.a) && !o.fish.as_ref().is_some_and(|k| k.hidden) } else { c.doing == Doing::Hide && c.to == its && at_door(its, &f.a) };
    Some(Rival {
        id: o.a.id,
        heavier: contest::heavier(f.a.c, o.a.c),
        near: 1.0 - d2 / d.notice_fine,
        to_me: to_me(o),
        food: (contest::loss(around.food_c + around.prey_c, room, gd.gut_share * o.a.c) * def.body.assim / upkeep(def, f.a.c)) as f32,
        hole,
    })
}

/// What the fish does about a rival in this step; whether that keeps it from what it was doing. It threatens where it is,
/// darts at it (the bite comes when all have moved: `fish_bite`), or darts out of its sight, and then it has lost a hole they were both
/// at. Startled, it thinks of nothing but its hole.
#[allow(clippy::too_many_arguments)]
fn rival_turn(w: &World, cache: &Cache, def: &AnimalDef, gd: &GrammaDef, d: &FighterDef, f: &mut Forager, c: &mut FishState, at: Cell, around: &Around, dt_s: f64) -> bool {
    if let Some(o) = c.contest.with.and_then(|id| w.animals.foragers.iter().find(|o| o.a.id == id)) {
        if o.fish.as_ref().is_some_and(|k| k.contest.with == Some(f.a.id) && k.contest.stance == Stance::GiveWay) {
            c.contest.it_gave_way(contest::heavier(f.a.c, o.a.c));
        }
    }
    let rival = if c.startled_s > 0.0 { None } else { notice(w, cache, def, gd, d, f, c, at, around) };
    let u = Rng::new(w.cfg.seed ^ SALT_RIVAL, w.step, f.a.id).unit();
    let was_decided = rival.as_ref().is_some_and(|r| c.contest.decided_with(r.id));
    let stance = c.contest.meet(d, rival.as_ref(), f.a.harm, u, dt_s, c.learning);
    let here = c.memory.place_of(f.a.x, f.a.y);
    if stance == Stance::GiveWay && !was_decided && rival.as_ref().is_some_and(|r| c.contest.decided_with(r.id)) {
        c.contest.beaten_at(here);
    } else if !c.hidden && rival.as_ref().is_none_or(|r| !matches!(r.to_me, Some(Stance::Threaten | Stance::Attack))) {
        c.contest.in_peace_at(here, dt_s);
    }
    c.contest.strain(d, if c.hidden { 1.0 } else { gd.active_resp_mult }, length_mm(def, f.a.c) / ADULT_MM, dt_s);
    let Some(r) = rival.filter(|_| stance != Stance::LetBe) else { return false };
    let Some(o) = w.animals.foragers.iter().find(|o| o.a.id == r.id) else { return false };
    let its = cell_of(w, o);
    let to = match stance {
        Stance::Attack => way(w, at, |k| k == its),
        Stance::GiveWay => {
            if r.hole && c.home.is_some() {
                c.home = None;
            }
            let home = door_of(w, cache, c).filter(|k| far(*k, o.a.x, o.a.y) > FEELS_FINE);
            let unseen = |k: Cell| Some(k) == home || !(sees(w, its, middle(k).0, middle(k).1, d.notice_fine));
            // where nothing is out of its sight it goes as far as it can
            way(w, at, unseen).or_else(|| {
                let (gw, gh) = (w.grid.w as u16, w.grid.h as u16);
                let all = (0..gh).flat_map(|y| (0..gw).map(move |x| (Layer3::Front, x, y))).filter(|k| open(w, *k));
                let away = all.max_by(|a, b| far(*a, o.a.x, o.a.y).total_cmp(&far(*b, o.a.x, o.a.y)))?;
                way(w, at, |k| k == away)
            })
        }
        _ => {
            f.a.heading = if o.a.x >= f.a.x { 0.0 } else { std::f32::consts::PI };
            None
        }
    };
    if stance != Stance::Threaten {
        (c.hidden, c.done, c.to) = (false, true, None);
        let reach = def.body.speed_swim * speed_scale(f.a.c, def.body.c_adult) * gd.dart * dt_s / CELL_M * (1.0 - 0.5 * f64::from(c.contest.tired));
        follow(f, at, &to.unwrap_or_default(), reach);
    }
    true
}

/// The bites of a step, in forager order, after all have moved: one that attacks strikes at its rival if it is in its
/// reach, or still in its sight, for then it kept after it. The bite hurts; part of it is harm, which heals, or kills (`animal::body`).
pub(crate) fn fish_bite(w: &World, foragers: &mut [Forager]) {
    for k in 0..foragers.len() {
        let me = &foragers[k];
        let Some((def, c)) = w.animals.defs.get(me.a.species as usize).zip(me.fish.as_deref()) else { continue };
        let Some(d) = &def.fighter else { continue };
        let Some(j) = c.contest.with.filter(|_| c.contest.stance == Stance::Attack).and_then(|id| foragers.iter().position(|o| o.a.id == id)) else {
            continue;
        };
        let (o, from) = (&foragers[j], cell_of(w, me));
        let Some(oc) = o.fish.as_deref().filter(|oc| !oc.hidden || far(from, o.a.x, o.a.y) <= d.reach_fine) else { continue };
        if !sees_animal(w, from, &o.a, d.notice_fine) {
            continue;
        }
        let stands = oc.contest.with == Some(me.a.id) && matches!(oc.contest.stance, Stance::Threaten | Stance::Attack);
        let by = me.a.c;
        let id = me.a.id;
        let beside = cell_of(w, o);
        if Rng::new(w.cfg.seed ^ SALT_BITE, w.step, id).unit() < if stands { d.hit } else { d.hit_chase } * (1.0 - f64::from(c.contest.tired)) {
            let o = &mut foragers[j];
            let pain = contest::bite_pain(d, by, o.a.c);
            let harm = (d.bite_injury * f64::from(pain)) as f32;
            let (x, y) = (o.a.x, o.a.y);
            o.a.harm = (o.a.harm + harm).min(1.0);
            if let Some(oc) = o.fish.as_deref_mut() {
                // (what it does about a bite it chooses; it is no fright)
                oc.harm_before += harm;
                let w_harm = oc.genome.learn.w_harm;
                oc.contest.bitten(pain, w_harm);
                oc.contest.beaten_at(oc.memory.place_of(x, y));
                oc.mind.reward -= w_harm * pain;
            }
        }
        if far(from, foragers[j].a.x, foragers[j].a.y) > d.reach_fine {
            place(&mut foragers[k], beside);
        }
    }
}

/// Puts a fish whose cell was closed by rock or coral into the nearest open one of either layer.
fn free(w: &World, f: &mut Forager) {
    let at = cell_of(w, f);
    if f.a.layer != Layer3::Back && open(w, at) {
        return;
    }
    let (x, y) = middle(at);
    let (gw, gh) = (w.grid.w as u16, w.grid.h as u16);
    let all = [Layer3::Front, Layer3::Rock].into_iter().flat_map(|l| (0..gh).flat_map(move |y| (0..gw).map(move |x| (l, x, y))));
    if let Some(c) = all.filter(|c| open(w, *c)).min_by(|a, b| far(*a, x, y).total_cmp(&far(*b, x, y))) {
        place(f, c);
    }
}

/// Puts the fish into the middle of `c`.
fn place(f: &mut Forager, c: Cell) {
    f.a.layer = c.0;
    (f.a.x, f.a.y) = middle(c);
    (f.a.on_surface, f.a.on_face, f.a.on_glass) = (false, false, false);
}

/// Takes the fish along the `way` from `at` as far as `left` cells bring it; the cell it comes to.
fn follow(f: &mut Forager, at: Cell, way: &[Cell], mut left: f64) -> Cell {
    let mut now = at;
    for &next in way {
        left -= f64::from(next.1.abs_diff(now.1)).hypot(f64::from(next.2.abs_diff(now.2)));
        if left < 0.0 {
            break;
        }
        if next.1 != now.1 {
            f.a.heading = if next.1 > now.1 { 0.0 } else { std::f32::consts::PI };
        }
        now = next;
    }
    place(f, now);
    now
}

/// Swims along the open way to where it is going, as far as it comes in `dt_s`; it holds its place
/// against the current (author's call: its cruising is below the strongest currents, but it rests in the
/// lee of the rock and darts faster). Startled, it darts. At its hole's door it hides.
fn swim(w: &World, def: &AnimalDef, f: &mut Forager, c: &mut FishState, at: Cell, around: &Around, dt_s: f64) {
    if c.doing == Doing::Forage {
        let food = around.nearest.map(|(x, y, _)| (Layer3::Front, (x as usize / FINE) as u16, (y as usize / FINE) as u16));
        c.to = food.or(around.prey.map(|p| p.0));
    }
    let mut now = at;
    if let Some(to) = c.to.filter(|to| *to != at) {
        c.hidden = false;
        let mut left = def.body.speed_swim * speed_scale(f.a.c, def.body.c_adult) * dt_s / CELL_M;
        // startled it darts, and the faster the shyer it is of who it hides from
        let haste = if c.startled_s > 0.0 { 1.0 } else if c.doing == Doing::Hide { f64::from(c.keeper.alarm()) } else { 0.0 };
        left *= 1.0 + haste * (def.gramma.as_ref().map_or(1.0, |gd| gd.dart) - 1.0);
        let found = way(w, at, |k| k == to);
        if found.is_none() {
            // no way leads there any more: it stays, and one shut out of its hole looks for another
            c.to = None;
            if c.doing == Doing::Hide {
                (c.home, c.done) = (None, true);
            }
        }
        now = follow(f, at, &found.unwrap_or_default(), left);
    }
    let there = c.to == Some(now);
    c.hidden = c.doing == Doing::Hide && there && c.home.is_some();
    c.done |= c.doing == Doing::Explore && (there || c.to.is_none());
    c.done |= c.doing == Doing::Hide && there && c.home.is_none(); // no hole in sight here: it looks elsewhere
}

/// The fish eat after all have moved, in forager order: each that is out in the light takes the
/// nearest morsels it can reach and see, as many as it has time and room for, and with none in reach
/// strikes at the nearest prey it has room for, by the chance of its species. What is caught is gone before
/// the corals catch.
pub(crate) fn fish_eat(w: &mut World, foragers: &mut [Forager]) {
    for f in foragers.iter_mut().filter(|f| f.fish.is_some()) {
        let Some(def) = w.animals.defs.get(f.a.species as usize).cloned() else { continue };
        let Some(gd) = def.gramma.clone() else { continue };
        let at = cell_of(w, f);
        let worth = def.body.assim / upkeep(&def, f.a.c);
        let mut rng = Rng::new(w.cfg.seed ^ SALT_STRIKE, w.step, f.a.id);
        let most = gd.gut_share * f.a.c;
        let Some(c) = f.fish.as_deref_mut() else { continue };
        if c.hidden || c.contest.stance != Stance::LetBe || light_before(w, at) <= SEED_DAY_LIGHT {
            continue;
        }
        let room = (most - c.gut[0]).max(0.0);
        let ate = take_larvae(w, &gd, room);
        if ate > 0.0 {
            for (g, per_c) in c.gut.iter_mut().zip([1.0, BIOMASS_N_PER_C, BIOMASS_P_PER_C]) {
                *g += ate * per_c;
            }
            c.earn((ate * worth) as f32);
        }
        for _ in 0..(gd.bites_per_s * DT_S).round() as usize {
            let room = most - c.gut[0];
            if room <= 1e-3 * most {
                break;
            }
            let reach = |m: &crate::food::Morsel| sees(w, at, m.x, m.y, gd.strike_reach_fine).then(|| far(at, m.x, m.y));
            let near = w.food.morsels.iter().enumerate().filter_map(|(i, m)| Some((i, reach(m)?))).min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((i, _)) = near else {
                let prey = w.animals.list.iter().enumerate().filter_map(|(i, a)| {
                    let d = far(at, a.x, a.y);
                    let fits = d <= gd.strike_reach_fine && a.carbon() <= room;
                    let chance = fits.then(|| catches(w, &def, &gd, a)).flatten()?;
                    sees_animal(w, at, a, gd.strike_reach_fine).then_some((i, d, chance))
                });
                let Some((i, _, chance)) = prey.min_by(|a, b| a.1.total_cmp(&b.1)) else { break };
                if rng.unit() < chance {
                    let a = w.animals.list.remove(i);
                    let ate = a.carbon();
                    let rep = w.animals.represented(a.species);
                    w.animals.species_today_mut(a.species).fish_took(rep, ate);
                    for (g, per_c) in c.gut.iter_mut().zip([1.0, BIOMASS_N_PER_C, BIOMASS_P_PER_C]) {
                        *g += ate * per_c;
                    }
                    c.earn((ate * worth) as f32);
                    f.a.since_meal_s = unfed_s(&def, f.a.since_meal_s, ate);
                }
                continue;
            };
            let m = &mut w.food.morsels[i];
            let share = (room / m.left[0]).min(1.0);
            for k in 0..3 {
                c.gut[k] += share * m.left[k];
            }
            c.earn((share * m.left[0] * worth) as f32);
            f.a.since_meal_s = 0.0;
            if share < 1.0 {
                m.left = m.left.map(|v| v * (1.0 - share));
            } else {
                w.food.morsels.remove(i);
            }
        }
    }
}

/// The drifting larvae a fish takes in a step: of each cohort of a species of `larvae` the share its searched water is of the
/// open water, together at most `room`, mol C.
fn take_larvae(w: &mut World, gd: &GrammaDef, room: f64) -> f64 {
    if w.animals.water.cohorts.is_empty() {
        return 0.0;
    }
    let full = w.full_pool_m3();
    let a = &mut w.animals;
    let pool_m3 = full * w.volume_factor;
    let eaten = |sp: u16| a.defs.get(sp as usize).is_some_and(|d| gd.larvae.contains(&d.name));
    let there: f64 = a.water.cohorts.iter().filter(|c| eaten(c.species)).map(|c| c.larvae * c.c_each).sum();
    if there <= 0.0 || pool_m3 <= 0.0 {
        return 0.0;
    }
    let share = (1.0 - (-gd.larva_m3_s * DT_S / pool_m3).exp()).min(room / there);
    for i in 0..a.water.cohorts.len() {
        let c = &mut a.water.cohorts[i];
        let (species, n) = (c.species, c.larvae * share);
        if !a.defs.get(species as usize).is_some_and(|d| gd.larvae.contains(&d.name)) {
            continue;
        }
        c.larvae -= n;
        let c_mol = n * c.c_each;
        a.species_today_mut(species).fish_took(0, c_mol);
    }
    there * share
}

/// The length of the grown fish of its species' `c_adult`, mm (species file).
const ADULT_MM: f64 = 80.0;

/// How long a fish of `c` mol structural carbon is, mm.
pub fn length_mm(def: &AnimalDef, c: f64) -> f64 {
    ADULT_MM * (c / def.body.c_adult).max(0.0).cbrt()
}

/// What a fish of `c` mol structural carbon burns at rest in a day at 25 degrees, mol C.
fn upkeep(def: &AnimalDef, c: f64) -> f64 {
    def.body.resp_25 * c
}

/// Takes what the fish digests in `dt_s` out of its gut: carbon, nitrogen and phosphorus, mol.
pub(crate) fn digested(gd: &GrammaDef, c: &mut FishState, dt_s: f64) -> [f64; 3] {
    let share = 1.0 - (-dt_s / (gd.gut_hours * 3600.0)).exp();
    let out = c.gut.map(|v| v * share);
    for k in 0..3 {
        c.gut[k] -= out[k];
    }
    out
}

/// What a body step cost the fish `f`, a negative reward in days of its resting upkeep: what it burnt,
/// new harm and stress. (Its meals were rewarded when it ate them.)
pub(crate) fn body_reward(def: &AnimalDef, learn: &Learning, c: f64, burnt: f64, d_harm: f32, stress: f32, dt_s: f64) -> f32 {
    -(burnt / upkeep(def, c)) as f32 - learn.w_harm * d_harm.max(0.0) - learn.w_stress * stress * (dt_s / 86_400.0) as f32
}

/// The structural carbon the fish `f` can grow to now, mol: it grows from more than half of its fullest
/// reserve only (author's call).
pub(crate) fn growth_limit(def: &AnimalDef, f: &Forager) -> f64 {
    if f.a.reserve > 0.5 * def.body.reserve_max * f.a.c { f64::INFINITY } else { f.a.c }
}

/// Every hole of the tank a gramma of the size the shop sells fits into: its slot and first open cell.
pub fn holes(w: &World) -> Vec<(u32, Cell)> {
    let Some(def) = w.animals.defs.iter().find(|d| d.gramma.is_some()) else { return Vec::new() };
    let girth = girth(def, def.gramma.as_ref().map_or(0.0, |gd| gd.c_bought));
    open_holes(w).iter().filter(|(h, _)| h.fits(girth)).filter_map(|(h, s)| Some((h.slot, doors(w, s).next()?))).collect()
}

/// Puts a gramma of the size the shop sells into the hole at `slot`; booked as imported. Its id, or
/// `None` where there is no such hole or no gramma species.
pub fn add(w: &mut World, slot: u32) -> Option<u64> {
    let door = holes(w).into_iter().find(|h| h.0 == slot)?.1;
    let id = put(w, door)?;
    let c = w.animals.foragers.last_mut()?.fish.as_deref_mut()?;
    (c.home, c.hidden, c.to) = (Some(slot), true, Some(door));
    Some(id)
}

/// How far from the asked place the shop's fish may be let in, fine cells (author's call: 10 cm).
const LET_IN_FINE: f32 = 33.0;

/// `Command::AddAnimal` of a gramma: let into the open water of `layer` nearest to the fine cell (x, y);
/// it finds a hole by itself. Neither another gramma nor foul water stops the keeper (owner's rule,
/// 2027-01-01).
pub(crate) fn buy(w: &mut World, layer: Layer3, x: usize, y: usize) -> Result<u64, String> {
    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
    let cells = (0..w.grid.h as u16).flat_map(|cy| (0..w.grid.w as u16).map(move |cx| (layer, cx, cy)));
    let near = cells.filter(|c| layer != Layer3::Back && far(*c, x, y) <= LET_IN_FINE && open(w, *c));
    let at = near.min_by(|a, b| far(*a, x, y).total_cmp(&far(*b, x, y))).ok_or("there is no open water there")?;
    put(w, at).ok_or_else(|| "it is no gramma".into())
}

/// Puts a gramma of the size the shop sells, half its reserve full, into the cell `at`.
fn put(w: &mut World, at: Cell) -> Option<u64> {
    let sp = w.animals.defs.iter().position(|d| d.gramma.is_some())?;
    let def = w.animals.defs[sp].clone();
    let gd = def.gramma.as_ref()?;
    let id = w.animals.next_id;
    w.animals.next_id += 1;
    let mut f = Forager::of(&def, sp as u16, id);
    f.a.c = gd.c_bought;
    f.a.reserve = 0.5 * def.body.reserve_max * f.a.c;
    place(&mut f, at);
    let c = FishState::new(starting_genome(&def, gd.seed), w.grid.w * FINE, w.grid.h * FINE);
    f.fish = Some(Box::new(c));
    w.ledger.imported.add(crate::inventory::biomass_elements().scaled(f.a.carbon()));
    w.animals.foragers.push(f);
    Some(id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::equipment::Command;

    /// The small world at `hour` with a gramma on the written behaviour in the hole nearest to the
    /// feeding ring that is at least 60 fine cells away.
    fn with_fish(hour: i64) -> World {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(hour * 3600);
        w.step();
        let ring = f32::from(w.food.ring);
        let near = holes(&w).into_iter().filter(|h| far(h.1, ring, 0.0) >= 60.0);
        let slot = near.min_by(|a, b| far(a.1, ring, 0.0).total_cmp(&far(b.1, ring, 0.0))).expect("a hole").0;
        add(&mut w, slot).expect("a fish");
        fish(&mut w).written = true;
        w
    }

    fn fish(w: &mut World) -> &mut FishState {
        w.animals.foragers.last_mut().unwrap().fish.as_mut().unwrap()
    }

    fn steps(w: &mut World, n: usize) {
        for _ in 0..n {
            w.step();
            let f = w.animals.foragers.last().unwrap();
            assert!(open(w, cell_of(w, f)), "never inside rock or coral");
        }
    }

    #[test]
    fn by_day_it_hovers_near_its_hole_and_in_the_dark_it_hides() {
        let mut w = with_fish(12);
        steps(&mut w, 65);
        assert!(!fish(&mut w).hidden);
        assert_eq!(fish(&mut w).doing, Doing::Hover);
        let f = w.animals.foragers.last().unwrap();
        let home = holes(&w).into_iter().find(|h| Some(h.0) == f.fish.as_ref().unwrap().home).unwrap().1;
        assert!(far(home, f.a.x, f.a.y) <= 68.0);
        w.shift_clock(10 * 3600);
        steps(&mut w, 8);
        assert!(fish(&mut w).hidden && fish(&mut w).doing == Doing::Hide);
        w.check_finite().unwrap();
        w.animals.check().unwrap();
    }

    #[test]
    fn it_eats_falling_food_until_it_is_full_and_the_books_close() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        let before = w.inventory();
        w.apply(Command::Feed { grams: 0.03 }).unwrap();
        steps(&mut w, 40);
        let f = w.animals.foragers.last().unwrap();
        let most = 0.02 * f.a.c;
        let gut = f.fish.as_ref().unwrap().gut[0];
        assert!(gut > 0.8 * most && gut <= most * (1.0 + 1e-9), "{gut} of {most}");
        assert!(w.drift_since(before) < 1e-9, "{}", w.drift_since(before));
    }

    #[test]
    fn it_remembers_where_food_came_from_and_not_where_it_drifts() {
        let mut w = with_fish(12);
        steps(&mut w, 65);
        w.apply(Command::Feed { grams: 0.03 }).unwrap();
        steps(&mut w, 4);
        let ring = f32::from(w.food.ring);
        let place = fish(&mut w).memory.place_of(ring, 0.0);
        let memory = fish(&mut w).memory.clone();
        assert_eq!(memory.best(12.2).unwrap().0, place);
        steps(&mut w, 30);
        let away = w.food.morsels.iter().filter(|m| (m.x - ring).abs() > 15.0 || m.y > 20.0).count();
        assert!(away > w.food.morsels.len() / 2, "most of it has drifted off");
        assert_eq!(fish(&mut w).memory, memory, "what drifts about is not remembered");
    }

    #[test]
    fn it_waits_where_it_remembers_food() {
        let mut w = with_fish(12);
        let place = {
            let ring = f32::from(w.food.ring);
            fish(&mut w).memory.place_of(ring, 0.0)
        };
        (0..30).for_each(|_| fish(&mut w).memory.see(place, 12.0, 0.9, 60.0));
        steps(&mut w, 5);
        assert_eq!(fish(&mut w).doing, Doing::Wait);
        let f = w.animals.foragers.last().unwrap();
        assert_eq!(f.fish.as_ref().unwrap().memory.place_of(f.a.x, f.a.y), place);
    }

    /// A fish hovering at noon and a copepod `dx` fine cells beside it, every strike landing (or none).
    fn with_prey(dx: f32, chance: f64) -> World {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        w.animals.list.clear();
        w.animals.defs[6].gramma.as_mut().unwrap().catch = vec![chance; 3];
        let f = w.animals.foragers.last().unwrap();
        let at = cell_of(&w, f);
        let (x, y) = middle(at);
        let mut a = crate::animal::tests::animal(900, x + dx, y);
        a.layer = at.0;
        w.animals.list.push(a);
        w
    }

    fn eat(w: &mut World) {
        let mut all = std::mem::take(&mut w.animals.foragers);
        fish_eat(w, &mut all);
        w.animals.foragers = all;
    }

    #[test]
    fn it_catches_prey_in_reach_and_the_books_close() {
        let mut w = with_prey(1.0, 1.0);
        let (before, c) = (w.inventory(), w.animals.list[0].carbon());
        eat(&mut w);
        assert!(w.animals.list.is_empty());
        assert_eq!(fish(&mut w).gut[0], c);
        let day = *w.animals.species_today_mut(0);
        assert_eq!((day.caught, day.by_fish, day.by_fish_c), (1, 1, c));
        assert!(w.drift_since(before) < 1e-15, "{}", w.drift_since(before));
    }

    #[test]
    fn by_day_it_takes_the_slugs_larvae_and_no_others() {
        for hour in [12, 0] {
            let mut w = with_fish(hour);
            w.step();
            fish(&mut w).hidden = false;
            let at = crate::animal::nursery::Spot { layer: Layer3::Rock, on_face: false, x: 1, y: 1 };
            crate::animal::nursery::tests::spiral(&mut w, at, 1000.0, 1e6);
            let s = w.animals.nursery.spirals.pop().unwrap();
            let mut slugs = crate::animal::tests::cohort(0.0, 1000.0, s.c_each);
            (slugs.species, slugs.parents) = (s.species, Some(s.parents));
            w.animals.water.cohorts = vec![crate::animal::tests::cohort(0.0, 1000.0, 2.4e-9), slugs];
            let (before, gut) = (w.inventory(), fish(&mut w).gut[0]);
            eat(&mut w);
            let left = w.animals.water.cohorts[1].larvae;
            assert_eq!(w.animals.water.cohorts[0].larvae, 1000.0);
            assert_eq!(left < 1000.0, hour == 12, "{left}");
            assert!((fish(&mut w).gut[0] - gut - (1000.0 - left) * s.c_each).abs() < 1e-15);
            assert!(w.drift_since(before) < 1e-12);
        }
    }

    #[test]
    fn a_strike_can_miss() {
        let mut w = with_prey(1.0, 0.0);
        eat(&mut w);
        assert!(w.animals.list.len() == 1 && fish(&mut w).gut[0] == 0.0);
    }

    #[test]
    fn it_takes_no_prey_out_of_reach_behind_the_tank_or_beyond_its_room() {
        let mut w = with_prey(21.0, 1.0);
        eat(&mut w);
        assert_eq!(w.animals.list.len(), 1, "out of reach");
        w = with_prey(1.0, 1.0);
        w.animals.list[0].layer = Layer3::Back;
        eat(&mut w);
        assert_eq!(w.animals.list.len(), 1, "behind the rock");
        w = with_prey(1.0, 1.0);
        let most = 0.02 * w.animals.foragers.last().unwrap().a.c;
        fish(&mut w).gut[0] = most * (1.0 - 1e-4);
        eat(&mut w);
        assert_eq!(w.animals.list.len(), 1, "it is full");
    }

    #[test]
    fn it_goes_for_prey_it_sees() {
        let mut w = with_prey(0.0, 0.0);
        let (at, def) = (cell_of(&w, w.animals.foragers.last().unwrap()), w.animals.defs[6].clone());
        let cache = w.build_cache();
        let target = (0..w.grid.w as u16).map(|x| (at.0, x, at.2)).filter(|c| {
            let (x, y) = middle(*c);
            open(&w, *c) && c.1.abs_diff(at.1) >= 4 && far(at, x, y) < 60.0 && clear(&w, at.0, at, x, y)
        });
        let target = target.last().expect("open water beside it");
        (w.animals.list[0].x, w.animals.list[0].y) = middle(target);
        let mut f = w.animals.foragers.last().unwrap().clone();
        let c = f.fish.as_mut().unwrap();
        (c.done, c.gut) = (true, [0.0; 3]);
        fish_turn(&w, &cache, &def, &mut f, DT_S);
        assert_eq!(f.fish.as_ref().unwrap().doing, Doing::Forage);
        let (x, y) = middle(target);
        assert!(far(cell_of(&w, &f), x, y) < far(at, x, y));
    }

    #[test]
    fn startled_it_darts_home_and_comes_out_again() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        w.apply(Command::Disturb { layer: crate::config::Layer::Front, x: 20, y: 20, radius_cells: 2 }).unwrap();
        assert_eq!(fish(&mut w).startled_s, 180.0);
        steps(&mut w, 3);
        assert!(fish(&mut w).hidden && fish(&mut w).doing == Doing::Hide);
        steps(&mut w, 22);
        assert!(!fish(&mut w).hidden && fish(&mut w).startled_s == 0.0, "{:?}", fish(&mut w).doing);
    }

    #[test]
    fn only_a_sudden_light_and_sharp_harm_startle() {
        let mut w = with_fish(12);
        steps(&mut w, 14);
        assert_eq!(fish(&mut w).startled_s, 0.0, "the lamp's own course does not");
        fish(&mut w).light_before = Some(0.0);
        steps(&mut w, 1);
        assert!(fish(&mut w).startled_s > 0.0);
        fish(&mut w).startled_s = 0.0;
        w.animals.foragers.last_mut().unwrap().a.harm = 0.3;
        steps(&mut w, 1);
        assert!(fish(&mut w).startled_s > 0.0);
    }

    #[test]
    fn sunrise_does_not_startle() {
        let mut w = with_fish(8);
        let dark = lamp_seen(&w);
        for _ in 0..90 {
            w.step();
            assert_eq!(fish(&mut w).startled_s, 0.0);
        }
        assert!(lamp_seen(&w) > dark, "the lamp comes on");
    }

    #[test]
    fn the_keepers_hand_startles_only_what_sees_it() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        let at = cell_of(&w, w.animals.foragers.last().unwrap());
        let (x, y) = middle(at);
        let sight = w.animals.defs[6].gramma.as_ref().unwrap().sight_fine;
        let cells = (0..w.grid.h as u16).flat_map(|y| (0..w.grid.w as u16).map(move |x| (x, y)));
        let behind = cells.map(|(x, y)| middle((Layer3::Front, x, y))).find(|p| far(at, p.0, p.1) < sight && !sees(&w, at, p.0, p.1, sight));
        let behind = behind.expect("a place it does not see");
        startle(&mut w, behind.0, behind.1, 0.0);
        assert_eq!(fish(&mut w).startled_s, 0.0, "behind the rock");
        fish(&mut w).hidden = true;
        startle(&mut w, x, y, 2.0);
        assert_eq!(fish(&mut w).startled_s, 0.0, "in its hole");
        fish(&mut w).hidden = false;
        startle(&mut w, x, y, 2.0);
        assert_eq!(fish(&mut w).startled_s, 180.0);
    }

    /// The keeper stands before the fine cell (x, y) for `n` steps.
    fn stand(w: &mut World, x: usize, y: usize, n: usize) {
        for _ in 0..n {
            w.apply(Command::Presence { x, y }).unwrap();
            steps(w, 1);
        }
    }

    #[test]
    fn a_new_fish_hides_from_the_person_at_the_glass_and_one_used_to_them_does_not() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        stand(&mut w, 40, 20, 4);
        assert!(fish(&mut w).hidden && fish(&mut w).startled_s == 0.0, "its choice, not a reflex");
        let mut w = with_fish(12);
        fish(&mut w).keeper.shy = 0.0;
        steps(&mut w, 3);
        stand(&mut w, 40, 20, 4);
        assert!(!fish(&mut w).hidden);
    }

    #[test]
    fn it_learns_that_food_follows_the_person() {
        let mut w = with_fish(12);
        fish(&mut w).keeper.shy = 0.0;
        steps(&mut w, 65);
        stand(&mut w, 40, 20, 2);
        w.apply(Command::Feed { grams: 0.03 }).unwrap();
        steps(&mut w, 4);
        assert!(fish(&mut w).keeper.trust > 0.05, "{:?}", fish(&mut w).keeper);
    }

    #[test]
    fn hungry_it_comes_to_who_feeds_it_follows_them_and_leaves_when_they_go() {
        let mut w = with_fish(12);
        fish(&mut w).keeper = KeeperMemory { trust: 0.5, shy: 0.0, visit: None };
        steps(&mut w, 3);
        let ends = [2 * FINE, w.grid.w * FINE - 2 * FINE];
        for x in ends {
            stand(&mut w, x, 3 * FINE, 14);
            let f = w.animals.foragers.last().unwrap();
            assert_eq!(f.fish.as_ref().unwrap().doing, Doing::Wait);
            assert!(f.a.layer == Layer3::Front && (f.a.x - x as f32).abs() <= 2.0 * FINE as f32, "{} at {x}", f.a.x);
        }
        steps(&mut w, 16);
        assert!(fish(&mut w).keeper.visit.is_none() && fish(&mut w).doing != Doing::Wait, "they are gone");
        // full, it does not come
        let mut w = with_fish(12);
        fish(&mut w).keeper = KeeperMemory { trust: 0.5, shy: 0.0, visit: None };
        steps(&mut w, 3);
        fish(&mut w).gut[0] = 0.02 * w.animals.foragers.last().unwrap().a.c;
        stand(&mut w, ends[0], 3 * FINE, 10);
        assert_ne!(fish(&mut w).doing, Doing::Wait);
    }

    #[test]
    fn it_sees_nobody_from_its_hole_or_in_the_dark_or_once_they_left() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        w.apply(Command::Presence { x: 40, y: 20 }).unwrap();
        let at = cell_of(&w, w.animals.foragers.last().unwrap());
        let mut c = fish(&mut w).clone();
        assert_eq!(sees_keeper(&w, &c, at), Some((40.5, 20.5)));
        c.hidden = true;
        assert!(sees_keeper(&w, &c, at).is_none(), "in its hole");
        c.hidden = false;
        w.keeper.as_mut().unwrap().until = w.step - 1;
        assert!(sees_keeper(&w, &c, at).is_none(), "they left");
        w.shift_clock(10 * 3600);
        steps(&mut w, 8);
        w.apply(Command::Presence { x: 40, y: 20 }).unwrap();
        assert!(sees_keeper(&w, &c, at).is_none(), "in the dark");
    }

    #[test]
    fn it_does_not_see_prey_through_rock() {
        let mut w = with_prey(1.0, 1.0);
        let at = cell_of(&w, w.animals.foragers.last().unwrap());
        let reach = w.animals.defs[6].gramma.as_ref().unwrap().prey_sight_fine;
        assert!(sees_animal(&w, at, &w.animals.list[0], reach));
        let water: Vec<Cell> = (0..w.grid.h as u16)
            .flat_map(|y| (0..w.grid.w as u16).map(move |x| (Layer3::Rock, x, y)))
            .filter(|c| open(&w, *c))
            .collect();
        let parted = water.iter().find_map(|a| {
            let b = water.iter().map(|b| middle(*b)).find(|b| far(*a, b.0, b.1) < reach && !clear(&w, Layer3::Rock, *a, b.0, b.1))?;
            Some((*a, b))
        });
        let (from, there) = parted.expect("water on both sides of a rock");
        let prey = &mut w.animals.list[0];
        (prey.layer, prey.x, prey.y) = (Layer3::Rock, there.0, there.1);
        assert!(!sees_animal(&w, from, &w.animals.list[0], reach));
    }

    #[test]
    fn it_starves_without_food() {
        let mut w = with_fish(12);
        w.animals.defs[6].body.starve_days = 1.0e-9;
        let before = w.inventory();
        steps(&mut w, 2);
        assert_eq!(w.animals.foragers.iter().filter(|f| f.fish.is_some()).count(), 1, "it lives on its reserve");
        let f = w.animals.foragers.last_mut().unwrap();
        f.a.reserve = 0.0;
        f.fish.as_mut().unwrap().gut = [0.0; 3];
        let spent = w.inventory();
        (0..7).for_each(|_| w.step()); // (its body steps once a minute)
        assert!(w.animals.foragers.iter().all(|f| f.fish.is_none()), "it has starved");
        assert!(w.drift_since(spent) < 1e-9 && before != spent);
    }

    /// What `nearest_hole` finds for the last fish of `w`.
    fn finds(w: &World) -> Option<u32> {
        let f = w.animals.foragers.last().unwrap();
        let def = &w.animals.defs[f.a.species as usize];
        nearest_hole(w, &w.build_cache(), def, def.gramma.as_ref().unwrap(), f, cell_of(w, f))
    }

    #[test]
    fn it_takes_only_a_hole_it_sees_and_fits_into() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        let slot = finds(&w).expect("a hole in sight");
        let hole = |w: &World, slot| *w.rock_holes().iter().find(|h| h.slot == slot).unwrap();
        assert!(hole(&w, slot).high_mm >= 16.5, "5 cm of fish need 16.5 mm");
        w.animals.foragers.last_mut().unwrap().a.c = 5.9e-2; // grown, 8 cm
        assert!(finds(&w).is_none_or(|s| hole(&w, s).high_mm >= 26.4));
        w.animals.foragers.last_mut().unwrap().a.c = 1.4e-2;
        w.animals.defs[6].gramma.as_mut().unwrap().sight_fine = 0.5;
        let at = cell_of(&w, w.animals.foragers.last().unwrap());
        assert!(finds(&w).is_none_or(|s| (hole(&w, s).x, hole(&w, s).y) == (at.1, at.2)), "it knows of none it does not see");
    }

    #[test]
    fn one_that_has_outgrown_its_hole_looks_for_another() {
        let mut w = with_fish(12);
        let home = fish(&mut w).home.unwrap();
        let high = w.rock_holes().iter().find(|h| h.slot == home).unwrap().high_mm;
        let f = w.animals.foragers.last_mut().unwrap();
        f.a.c = 5.9e-2 * (f64::from(high) / 0.33 / 80.0 * 1.05).powi(3);
        steps(&mut w, 1);
        assert_ne!(fish(&mut w).home, Some(home));
    }

    #[test]
    fn the_shop_sells_a_gramma_into_any_water_and_beside_another() {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(12 * 3600);
        w.animals.foragers.clear();
        let buy = |w: &mut World| {
            let brain = crate::equipment::BrainChoice::Naive;
            w.apply(Command::AddAnimal { species: "gramma".into(), brain, layer: Layer3::Front, glass: false, x: 20, y: 20 })
        };
        let before = w.inventory();
        buy(&mut w).unwrap();
        assert!(w.drift_since(before) < 1e-12);
        let f = w.animals.foragers.last().unwrap();
        assert_eq!(f.a.c, 1.4e-2);
        assert!((f.a.x - 20.0).hypot(f.a.y - 20.0) < 33.0 && f.a.layer == Layer3::Front);
        buy(&mut w).unwrap();
        steps(&mut w, 3); // (they choose the same hole at first; one of them chooses anew)
        let homes: Vec<_> = w.animals.foragers.iter().map(|f| f.fish.as_ref().unwrap().home).collect();
        assert!(homes.len() == 2 && homes[0].is_some() && homes[1].is_some(), "{homes:?}");
        assert_ne!(homes[0], homes[1], "each has a hole of its own");
        // foul water does not stop the keeper: it harms the fish
        (w.pool[Field::Tan as usize], w.pool[Field::No2 as usize]) = (1.0e3, 1.0e3);
        buy(&mut w).unwrap();
        steps(&mut w, 7); // (its body steps once a minute)
        assert!(w.animals.foragers.iter().all(|f| f.a.harm > 0.0));
    }

    /// The small world at noon with fish of these weights, shares of the bought one's, on the written behaviour, each in a
    /// hole of its own, and a step gone.
    fn with_rivals(weights: &[f64]) -> World {
        let mut w = crate::testutil::small_world(3);
        w.shift_clock(12 * 3600);
        w.step();
        let slots: Vec<u32> = holes(&w).iter().map(|h| h.0).collect();
        for (i, by) in weights.iter().enumerate() {
            add(&mut w, slots[i * slots.len() / weights.len()]).expect("a fish");
            let f = w.animals.foragers.last_mut().unwrap();
            (f.a.c, f.a.reserve) = (f.a.c * by, f.a.reserve * by);
            f.fish.as_mut().unwrap().written = true;
            w.ledger.imported.add(crate::inventory::biomass_elements().scaled(f.a.carbon() * (1.0 - 1.0 / by)));
        }
        w
    }

    /// Puts the last two fish beside each other, out of their holes.
    fn beside(w: &mut World) {
        let n = w.animals.foragers.len();
        let cell = (0..w.grid.w as u16).map(|x| (Layer3::Front, x, 4)).find(|c| open(w, *c) && open(w, (c.0, c.1 + 1, c.2))).unwrap();
        for (k, c) in [(n - 2, cell), (n - 1, (cell.0, cell.1 + 1, cell.2))] {
            place(&mut w.animals.foragers[k], c);
            w.animals.foragers[k].fish.as_mut().unwrap().hidden = false;
        }
    }

    fn contest_of(w: &mut World, k: usize) -> &mut Contest {
        &mut w.animals.foragers[k].fish.as_mut().unwrap().contest
    }

    #[test]
    fn of_two_fish_that_took_one_hole_the_nearer_has_it_and_who_had_it_keeps_it() {
        let mut w = with_rivals(&[1.0, 2.0]);
        let cache = w.build_cache();
        let (slot, door) = holes(&w)[0];
        let n = w.animals.foragers.len();
        let mut both = w.animals.foragers.clone();
        both.iter_mut().for_each(|f| f.fish.as_mut().unwrap().home = Some(slot));
        place(&mut both[n - 2], door);
        w.animals.foragers.iter_mut().for_each(|f| f.fish.as_mut().unwrap().home = None);
        let homes = |all: &[Forager]| all.iter().map(|f| f.fish.as_ref().unwrap().home).collect::<Vec<_>>();
        let mut new = both.clone();
        one_fish_a_hole(&w, &cache, &mut new);
        assert_eq!(homes(&new), [Some(slot), None], "weight does not decide it");
        w.animals.foragers[n - 1].fish.as_mut().unwrap().home = Some(slot);
        one_fish_a_hole(&w, &cache, &mut both);
        assert_eq!(homes(&both), [None, Some(slot)]);
    }

    #[test]
    fn a_fish_notices_who_is_near_it_and_what_both_want() {
        let mut w = with_rivals(&[1.0, 2.0]);
        beside(&mut w);
        let cache = w.build_cache();
        let (f, o) = (w.animals.foragers[0].clone(), w.animals.foragers[1].a.id);
        let def = w.animals.defs[f.a.species as usize].clone();
        let (gd, d) = (def.gramma.as_ref().unwrap(), def.fighter.as_ref().unwrap());
        let c = f.fish.as_deref().unwrap();
        let at = cell_of(&w, &f);
        let see = |w: &World, c: &FishState, around: &Around| notice(w, &cache, &def, gd, d, &f, c, at, around);
        let r = see(&w, c, &Around::default()).expect("the other");
        assert!(r.id == o && (r.heavier + 1.0 / 3.0).abs() < 1e-6 && r.near > 0.9 && r.to_me.is_none() && r.food == 0.0 && !r.hole);
        let some = Around { food_c: 1e-4, ..Around::default() };
        assert!(see(&w, c, &some).unwrap().food > 0.1);
        let full = FishState { gut: [1.0; 3], ..c.clone() };
        assert_eq!(see(&w, &full, &some).unwrap().food, 0.0);
        let home = holes(&w).into_iter().find(|h| far(h.1, f.a.x, f.a.y) > 60.0).unwrap();
        let away = FishState { home: Some(home.0), ..c.clone() };
        assert!(!see(&w, &away, &some).unwrap().hole);
        place(&mut w.animals.foragers[1], (Layer3::Front, at.1, at.2 + 12));
        let _ = see(&w, c, &some); // (behind rock or not, no fault)
        w.animals.foragers.pop();
        assert!(see(&w, c, &some).is_none());
    }

    #[test]
    fn a_bite_hurts_the_smaller_more_and_frightens_nobody_into_its_hole() {
        let mut w = with_rivals(&[1.0, 2.0]);
        beside(&mut w);
        let ids: Vec<u64> = w.animals.foragers.iter().map(|f| f.a.id).collect();
        let d = w.animals.defs[w.animals.foragers[0].a.species as usize].fighter.as_mut().unwrap();
        (d.hit, d.hit_chase) = (1.0, 1.0);
        for k in 0..2 {
            (contest_of(&mut w, k).with, contest_of(&mut w, k).stance) = (Some(ids[1 - k]), Stance::Attack);
        }
        let mut all = w.animals.foragers.clone();
        fish_bite(&w, &mut all);
        let c = |k: usize| all[k].fish.as_ref().unwrap();
        assert!(all[0].a.harm > all[1].a.harm && all[1].a.harm > 0.0);
        assert_eq!(c(0).harm_before, all[0].a.harm, "no fright");
        assert!(c(0).mind.reward < 0.0 && c(0).contest.pain > 0.0 && c(0).contest.reward == c(0).mind.reward);
        // out of sight, or not attacked, nobody is bitten
        contest_of(&mut w, 0).stance = Stance::Threaten;
        contest_of(&mut w, 1).stance = Stance::GiveWay;
        let mut all = w.animals.foragers.clone();
        fish_bite(&w, &mut all);
        assert!(all.iter().all(|f| f.a.harm == 0.0));
    }

    #[test]
    fn a_weaker_fish_that_is_attacked_makes_off_out_of_sight_and_remembers() {
        let mut w = with_rivals(&[1.0, 3.0]);
        beside(&mut w);
        let big = w.animals.foragers[1].a.id;
        (contest_of(&mut w, 1).with, contest_of(&mut w, 1).stance) = (Some(w.animals.foragers[0].a.id), Stance::Attack);
        let cache = w.build_cache();
        let def = w.animals.defs[w.animals.foragers[0].a.species as usize].clone();
        let mut f = w.animals.foragers[0].clone();
        fish_turn(&w, &cache, &def, &mut f, DT_S);
        let c = f.fish.as_ref().unwrap();
        assert_eq!((c.contest.with, c.contest.stance), (Some(big), Stance::GiveWay));
        let (its, a) = (cell_of(&w, &w.animals.foragers[1]), &f.a);
        assert!(!sees(&w, its, a.x, a.y, def.fighter.as_ref().unwrap().notice_fine));
        assert!(open(&w, cell_of(&w, &f)) && c.contest.effort_s > 0.0);
        // (it expected to lose, so there is nothing to learn of that one)
        assert!(c.contest.belief(big, -0.5) <= -1.0);
    }

    #[test]
    fn who_holds_a_hole_is_challenged_there_by_one_without_and_one_of_them_ends_up_with_it() {
        let mut w = with_rivals(&[1.0, 1.3]);
        let slot = w.animals.foragers[0].fish.as_ref().unwrap().home.unwrap();
        let door = holes(&w).into_iter().find(|h| h.0 == slot).unwrap().1;
        // (the second has just lost its own and takes no other: all others are too small for it)
        place(&mut w.animals.foragers[1], door);
        let cache = w.build_cache();
        let def = w.animals.defs[w.animals.foragers[0].a.species as usize].clone();
        let gd = def.gramma.as_ref().unwrap();
        let f = w.animals.foragers[1].clone();
        let c = FishState { home: None, doing: Doing::Hide, to: Some(door), ..f.fish.as_deref().unwrap().clone() };
        assert_eq!(held_hole(&w, &cache, &def, gd, &f, &c, door), Some(door));
        let r = notice(&w, &cache, &def, gd, def.fighter.as_ref().unwrap(), &f, &c, door, &Around::default()).unwrap();
        assert!(r.hole);
        // one that is no heavier and has lost before does not try; its lost fights do not outweigh 30 % more weight
        let mut meek = c.clone();
        meek.contest.of_itself = -0.3;
        assert_eq!(held_hole(&w, &cache, &def, gd, &f, &meek, door), Some(door));
        let mut even = f.clone();
        even.a.c = w.animals.foragers[0].a.c;
        assert_eq!(held_hole(&w, &cache, &def, gd, &even, &meek, door), None);
    }

    #[test]
    fn it_goes_less_to_where_it_was_beaten() {
        let mut w = with_fish(12);
        let mut c = fish(&mut w).clone();
        let id = w.animals.foragers.last().unwrap().a.id;
        let all: Vec<Cell> = (0..300).filter_map(|k| {
            w.step = k;
            drawn_cell(&w, id, &c, |_| true)
        }).collect();
        let place = |k: &Cell| c.memory.place_of(middle(*k).0, middle(*k).1);
        let bad = place(&all[0]);
        let before = all.iter().filter(|k| place(k) == bad).count();
        let mut after = c.clone();
        (0..6).for_each(|_| after.contest.beaten_at(bad));
        let there = (0..300).filter_map(|k| {
            w.step = k;
            drawn_cell(&w, id, &after, |_| true)
        });
        let after_n = there.filter(|k| place(k) == bad).count();
        assert!(before > 2 && after_n < before / 2, "{before} {after_n}");
        // and it waits for food elsewhere, if it expects some there
        let other = (bad + 1) % c.memory.places();
        c.memory.see(bad, 10.0, 1.0, 1200.0);
        c.memory.see(other, 10.0, 0.5, 1200.0);
        let goal = |c: &FishState| c.memory.best_by(10.0, |p| 1.0 - c.contest.dreads(p)).unwrap().0;
        assert_eq!(goal(&c), bad);
        c.contest = after.contest;
        assert_eq!(goal(&c), other);
    }

    #[test]
    fn a_tank_of_rivals_runs_and_its_books_close() {
        let mut w = with_rivals(&[1.0, 1.1, 2.0]);
        beside(&mut w);
        w.apply(Command::Feed { grams: 0.01 }).unwrap();
        let before = w.inventory();
        let mut met = false;
        for _ in 0..60 {
            w.step();
            met |= (0..w.animals.foragers.len()).any(|k| contest_of(&mut w, k).with.is_some());
        }
        assert!(met && w.drift_since(before) < 1e-9);
        w.animals.check().unwrap();
        w.animals.foragers.iter_mut().for_each(|f| f.fish.as_mut().unwrap().written = false); // (not saved)
        assert!(World::from_bytes(&w.to_bytes()).unwrap().animals.foragers == w.animals.foragers);
    }

    #[test]
    fn alone_a_fish_lives_as_if_it_could_not_fight() {
        let mut w = with_fish(12);
        let mut peaceful = w.clone();
        peaceful.animals.defs.iter_mut().for_each(|d| d.fighter = None);
        for _ in 0..40 {
            w.step();
            peaceful.step();
        }
        let plain = |w: &World| {
            let mut f = w.animals.foragers.last().unwrap().clone();
            f.fish.as_mut().unwrap().contest = Contest::default();
            f
        };
        assert!(plain(&w) == plain(&peaceful) && w.pool == peaceful.pool);
    }

    #[test]
    fn a_twin_remembers_nothing() {
        let mut w = with_fish(12);
        fish(&mut w).remembers = false;
        w.apply(Command::Feed { grams: 0.03 }).unwrap();
        steps(&mut w, 20);
        assert!(fish(&mut w).gut[0] > 0.0 && fish(&mut w).memory.best(12.0).is_none());
    }

    #[test]
    fn without_a_hole_it_stays_out_and_nothing_fails() {
        let mut w = with_fish(22);
        // no shelter is left: every one is another fish's
        let all = holes(&w);
        for (slot, _) in all {
            let mut other = w.animals.foragers.last().unwrap().clone();
            other.a.id = 1_000_000 + u64::from(slot);
            other.fish.as_mut().unwrap().home = Some(slot);
            w.animals.foragers.insert(0, other);
        }
        let cache = w.build_cache();
        assert_eq!(finds(&w), None);
        let mut f = w.animals.foragers.last().unwrap().clone();
        (f.fish.as_mut().unwrap().home, f.fish.as_mut().unwrap().hidden) = (None, false);
        let def = w.animals.defs[f.a.species as usize].clone();
        fish_turn(&w, &cache, &def, &mut f, DT_S);
        assert!(!f.fish.unwrap().hidden && f.a.x.is_finite());
    }

    #[test]
    fn a_hole_no_way_leads_to_is_given_up() {
        let mut w = with_fish(12);
        steps(&mut w, 3);
        let mut f = w.animals.foragers.last().unwrap().clone();
        let mut c = f.fish.take().unwrap();
        let rock = (0..w.grid.w * w.grid.h).map(|i| (i % w.grid.w, i / w.grid.w)).find(|&(x, y)| w.grid.kind(x, y) == crate::grid::CellKind::Rock).unwrap();
        (c.doing, c.done, c.to) = (Doing::Hide, false, Some((Layer3::Rock, rock.0 as u16, rock.1 as u16)));
        let (def, at) = (w.animals.defs[f.a.species as usize].clone(), cell_of(&w, &f));
        swim(&w, &def, &mut f, &mut c, at, &Around::default(), DT_S);
        assert!(c.home.is_none() && c.done && !c.hidden && cell_of(&w, &f) == at);
    }

    #[test]
    fn a_crab_leaves_a_fish_its_hole() {
        let mut w = with_fish(12);
        let home = fish(&mut w).home.unwrap();
        let crab = Forager::of(&w.animals.defs[5].clone(), 5, 77);
        assert!(crate::animal::crab_life::held_against(&w, &crab.a).contains(&home));
    }

    #[test]
    fn a_closed_cell_lets_it_go() {
        let w = with_fish(12);
        let mut f = w.animals.foragers.last().unwrap().clone();
        let rock = (0..w.grid.w * w.grid.h).map(|i| (i % w.grid.w, i / w.grid.w)).find(|&(x, y)| w.grid.kind(x, y) == crate::grid::CellKind::Rock).unwrap();
        place(&mut f, (Layer3::Rock, rock.0 as u16, rock.1 as u16));
        free(&w, &mut f);
        assert!(open(&w, cell_of(&w, &f)));
    }

    #[test]
    fn it_goes_on_the_same_after_a_save() {
        let mut w = with_fish(12);
        w.apply(Command::Feed { grams: 0.03 }).unwrap();
        fish(&mut w).written = false; // (not saved)
        steps(&mut w, 5);
        let mut back = World::from_bytes(&w.to_bytes()).unwrap();
        steps(&mut w, 5);
        steps(&mut back, 5);
        assert!(back.to_bytes() == w.to_bytes());
    }

    #[test]
    fn a_wrong_fish_is_named() {
        let mut w = with_fish(12);
        w.animals.check().unwrap();
        w.check_shape().unwrap();
        let good = w.clone();
        fish(&mut w).gut[1] = f64::NAN;
        assert!(w.animals.check().unwrap_err().contains("fish"));
        let mut w = good.clone();
        w.animals.foragers.last_mut().unwrap().fish = None;
        assert!(w.animals.check().is_err());
        let mut w = good;
        fish(&mut w).memory = FoodMemory::new(20, 20);
        assert!(w.check_shape().unwrap_err().contains("memory"));
    }
}
