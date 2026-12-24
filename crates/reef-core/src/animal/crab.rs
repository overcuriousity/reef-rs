//! The rubble crab (design `2026-12-19-stage3-patch5-crab-design.md`): what it is doing, what it
//! senses, its reflexes and what its body does for each choice its network (`crab_net`) makes.

use serde::{Deserialize, Serialize};

use crate::animal::crab_net::{self, Genome, Mind, Opt, Weights};
use crate::animal::species::CrabDef;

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

#[cfg(test)]
pub(crate) mod tests {
    use crate::animal::Forager;
    use crate::animal::senses::tests::above_rock;
    use crate::world::World;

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
}
