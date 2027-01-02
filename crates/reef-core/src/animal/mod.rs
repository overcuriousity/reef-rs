//! Animals (stage 3; designs `2026-12-07-stage3-animal-framework-design.md` and
//! `2026-12-08-stage3-swarm-rules-design.md`). Every simulated animal has its own place, body and
//! dials and stands for a fixed number of real animals of its species.

pub mod berghia;
pub mod berghia_fit;
pub mod body;
pub mod brain;
pub mod contest;
pub mod corpse;
pub mod crab;
pub mod food_memory;
pub mod gramma;
pub mod gramma_fit;
pub mod keeper;
pub mod crab_fit;
pub mod crab_life;
pub mod crab_net;
pub mod crawl;
pub mod drift;
pub mod breed;
pub mod larvae;
pub mod motion;
pub mod nursery;
pub mod polyp;
pub mod pool;
pub mod prey_memory;
pub(crate) mod route;
pub mod rule;
pub mod senses;
pub mod spawn;
pub mod species;
pub mod sting_memory;

use serde::{Deserialize, Serialize};

use crate::inventory::{Elements, biomass_elements};
use rule::{Dials, RuleState};
use species::{AnimalDef, AnimalPlan, SCENT_LEN};

/// A life stage, as an index into `AnimalDef::stages` (`Group::stage` holds it as a number).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    Young = 0,
    Adult = 1,
}

/// The three layers of depth. `config::Layer` covers the two with cells; the back layer has no
/// grid: an animal there is in open water, its place kept in the rock layer's coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layer3 {
    Front,
    Rock,
    Back,
}

fn default_true() -> bool {
    true
}

/// One simulated animal of the swarm plan: its place, its body and its dials. It stands for
/// its species' `represents` real animals, whose matter its carbon and reserve hold together
/// (design 2026-12-08); there are no groups that split (owner, 2026-12-07).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animal {
    pub id: u64,
    pub species: u16,
    pub stage: u8,
    pub layer: Layer3,
    /// Place in fine-cell units, continuous: the cell is the integer part.
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    /// Structural carbon, mol C.
    pub c: f64,
    /// Reserve carbon, mol C.
    pub reserve: f64,
    pub age_s: f64,
    pub since_meal_s: f64,
    /// How long the current brood has been carried, s (0 = none).
    pub brood_s: f64,
    pub harm: f32,
    /// The animal's inherited individual part of its scent.
    pub signature: [f32; SCENT_LEN],
    /// The numbers its species' rule runs on, inherited from its parent with mutation.
    pub dials: Dials,
    pub on_surface: bool,
    /// Standing on the rock's front face at its fine cell (`senses::face_spot`), a flag like the
    /// forager's `on_glass` (owner, 2026-12-09: "a flag, not a place of depth of its own");
    /// only ever with `layer` the rock layer. Format 16.
    pub on_face: bool,
    /// Female (true) or male (false). Format 22 (moved from `Forager::female`).
    #[serde(default = "default_true")]
    pub female: bool,
    /// Remaining fertilized broods stored from mating (spermatophores, swarm species). Format 22.
    #[serde(default)]
    pub mated_broods: u8,
    /// Standing on the inside of the front pane before its cell; only ever with `layer` the
    /// front layer (owner, 2026-12-09: a flag, not a place of depth of its own). Moved here from
    /// `Forager` in format 25, when copepods and amphipods came to climb the glass as the snails
    /// do (owner, 2026-12-11).
    pub on_glass: bool,
    /// How readily it hides, inherited with mutation (stage 4, part 4). Format 29.
    pub hiding: crate::behaviour::Hiding,
}

/// One forager: a single animal, its body and place those of the swarm's animals (`a`), run by
/// its species' rule, inherited dials and explicit rule state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forager {
    pub a: Animal,
    pub state: RuleState,
    /// Whether its last move asked for speed and it stayed (`FIN_BLOCKED`).
    pub blocked: bool,
    /// Aragonite CaCO3 held in its shell, mol. Format 22.
    #[serde(default)]
    pub shell_mol: f64,
    /// Bone of a fish, mol apatite. Format 33.
    #[serde(default)]
    pub bone_mol: f64,
    /// A crab's network, what it learned and what it is doing; every forager on the rule
    /// `Crab` has one, no other has. Format 28.
    #[serde(default)]
    pub crab: Option<Box<crab::CrabState>>,
    /// A gramma's network, memory and what it is doing; every forager on the rule `Gramma` has one,
    /// no other has. Format 29.
    #[serde(default)]
    pub fish: Option<Box<gramma::FishState>>,
    /// A slug's network, memory and what it is doing; every forager on the rule `Berghia` has one, no
    /// other has. Format 30.
    #[serde(default)]
    pub slug: Option<Box<berghia::SlugState>>,
    /// What a crab has learned of its prey. Format 30.
    #[serde(default)]
    pub prey: prey_memory::PreyMemory,
}

/// An empty aragonite shell left on the substrate when a shelled animal dies.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmptyShell {
    pub species: u16,
    pub layer: Layer3,
    pub x: f32,
    pub y: f32,
    pub shell_mol: f64,
}

/// Elements held in `mol` of aragonite shell (CaCO3: 1 Ca, 1 C, 3 O).
pub fn shell_elements(mol: f64) -> Elements {
    if mol == 0.0 {
        Elements::default()
    } else {
        Elements { c: mol, o: 3.0 * mol, ca: mol, ..Elements::default() }
    }
}

/// The eggs and larvae one female spawned at one time, drifting in the open water (framework
/// design, section 6; patch 2c). Counts are of real animals, kept as numbers, not as single
/// animals: a spawning is tens of thousands of eggs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cohort {
    pub species: u16,
    /// The id of the female that spawned them.
    pub mother: u64,
    /// The dials every young of the cohort inherits: the mother's, mutated once.
    pub dials: Dials,
    /// The mother's signature; each settler gets its own noise on it.
    pub signature: [f32; SCENT_LEN],
    /// Eggs not yet fertilised.
    pub eggs: f64,
    /// Fertilised eggs and larvae.
    pub larvae: f64,
    /// Carbon of one egg or larva, mol C.
    pub c_each: f64,
    /// Time since it was spawned, s.
    pub age_s: f64,
    /// Larvae settled but not yet a whole simulated forager (fewer than `represents`).
    pub settled: f64,
    /// A crab's or a slug's young: what the mother and the father pass on, in that order; each settler
    /// draws its own mix. `None` for every other species. Format 28.
    pub parents: Option<Box<(crab_net::Genome, crab_net::Genome)>>,
}

impl Cohort {
    /// Carbon of its eggs, larvae and settled larvae waiting, mol C.
    pub fn carbon(&self) -> f64 {
        (self.eggs + self.larvae + self.settled) * self.c_each
    }
}

/// What spawning did in a tank day, counts of real animals.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpawnDay {
    pub eggs: f64,
    pub fertilised: f64,
    pub settled: f64,
}

/// The open water's gametes and larvae: the active sperm of each species (real sperm, in the
/// order of `Animals::defs`; their carbon was turned to particles when they were spawned) and
/// the drifting cohorts, in the order they were spawned.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpawnWater {
    pub sperm: Vec<f64>,
    pub cohorts: Vec<Cohort>,
    pub today: SpawnDay,
    pub yesterday: SpawnDay,
}

impl SpawnWater {
    /// The active sperm of `species`.
    pub fn sperm_of(&self, species: u16) -> f64 {
        self.sperm.get(usize::from(species)).copied().unwrap_or(0.0)
    }

    /// Adds `count` active sperm of `species`.
    pub fn add_sperm(&mut self, species: u16, count: f64) {
        let i = usize::from(species);
        if self.sperm.len() <= i {
            self.sperm.resize(i + 1, 0.0);
        }
        self.sperm[i] += count;
    }
}

/// Every animal in the tank: the species, the swarm's animals and the foragers, each list in
/// booking order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Animals {
    /// The species, in the order `Animal::species` counts them. Not saved: filled from
    /// `species::built_in_animals` when a tank is made or loaded.
    #[serde(skip)]
    pub defs: Vec<AnimalDef>,
    pub list: Vec<Animal>,
    /// The foragers, booked after the swarm's animals.
    pub foragers: Vec<Forager>,
    pub next_id: u64,
    /// The gametes and larvae in the open water. Format 17.
    pub water: SpawnWater,
    /// The hidden animals of swarm species, one pool per species and surface slot, in slot
    /// order (design 2026-12-10-copepod-pools-design.md). Format 18.
    pub pools: Vec<pool::Pool>,
    /// Empty CaCO3 shells resting on rock or sand. Format 22.
    #[serde(default)]
    pub shells: Vec<EmptyShell>,
    /// The bodies of dead foragers, in the order they died. Format 33.
    #[serde(default)]
    pub corpses: Vec<corpse::Corpse>,
    /// The anemones' polyps, the animal halves whose tissue is a colony each (`polyp`), in
    /// booking order.
    pub polyps: Vec<polyp::Polyp>,
    /// The egg spirals of slugs and their young until each is a slug of its own. Format 30.
    pub nursery: nursery::Nursery,
    /// What happened to the animals since the tank day began, and over the whole day before.
    pub today: AnimalDay,
    pub yesterday: AnimalDay,
    /// Per-species daily totals (not serialized; save format unchanged).
    #[serde(skip)]
    pub today_by_species: Vec<AnimalSpeciesDay>,
    #[serde(skip)]
    pub yesterday_by_species: Vec<AnimalSpeciesDay>,
}

impl PartialEq for Animals {
    fn eq(&self, other: &Self) -> bool {
        self.defs == other.defs
            && self.list == other.list
            && self.foragers == other.foragers
            && self.next_id == other.next_id
            && self.water == other.water
            && self.pools == other.pools
            && self.shells == other.shells
            && self.corpses == other.corpses
            && self.polyps == other.polyps
            && self.nursery == other.nursery
            && self.today == other.today
            && self.yesterday == other.yesterday
    }
}

/// Per-species animal daily totals (in-memory; logged once per tank day in `species_day`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AnimalSpeciesDay {
    pub eaten_c: f64,
    pub burnt_c: f64,
    pub born: u64,
    pub died: u64,
    pub caught: u64,
    pub exported: u64,
    pub eggs: f64,
    pub settled: f64,
    /// Those of `caught` that crabs took, and their carbon, mol C (the rest went to corals and
    /// anemones).
    pub by_crabs: u64,
    pub by_crabs_c: f64,
    /// The same for what fish took.
    pub by_fish: u64,
    pub by_fish_c: f64,
    /// Reserve its foragers gave off as more than they hold, mol C.
    pub over_c: f64,
}

impl AnimalSpeciesDay {
    /// Counts `heads` of `c` mol C all together that a crab took.
    pub(crate) fn crab_took(&mut self, heads: u64, c: f64) {
        self.caught += heads;
        self.by_crabs += heads;
        self.by_crabs_c += c;
    }

    /// Counts `heads` of `c` mol C all together that a fish took.
    pub(crate) fn fish_took(&mut self, heads: u64, c: f64) {
        self.caught += heads;
        self.by_fish += heads;
        self.by_fish_c += c;
    }
}

/// What happened to the animals of all species in a tank day. Counts are of real animals (each
/// simulated animal stands for its species' `represents`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AnimalDay {
    /// Carbon eaten (films, drifting cells, particles and keeper food), mol C.
    pub eaten_c: f64,
    /// The same per species, in the order of `Animals::defs` (shorter when the last species ate
    /// nothing).
    pub eaten_c_by_species: Vec<f64>,
    /// Young released.
    pub born: u64,
    /// Animals that died of their body (starvation, harm, age, suffocation).
    pub died: u64,
    /// Animals the corals caught, and their carbon, mol C.
    pub caught: u64,
    pub caught_c: f64,
    /// Animals that left through the overflow.
    pub exported: u64,
}

impl AnimalDay {
    /// Counts `c` mol C eaten by an animal of `species`.
    pub fn ate(&mut self, species: u16, c: f64) {
        self.eaten_c += c;
        let i = usize::from(species);
        if self.eaten_c_by_species.len() <= i {
            self.eaten_c_by_species.resize(i + 1, 0.0);
        }
        self.eaten_c_by_species[i] += c;
    }

    /// Carbon eaten by animals of `species`, mol C.
    pub fn eaten_c_of(&self, species: u16) -> f64 {
        self.eaten_c_by_species.get(usize::from(species)).copied().unwrap_or(0.0)
    }
}

impl Animal {
    /// Carbon of the animal, structure and reserve, mol C.
    pub fn carbon(&self) -> f64 {
        self.c + self.reserve
    }
}

impl Forager {
    /// Carbon of the forager, structure, reserve, and a crab's gut and eggs, mol C. The food in a
    /// fish's gut is not of the biomass ratios and is counted apart (`gut_elements`).
    pub fn carbon(&self) -> f64 {
        self.a.carbon() + self.crab.as_ref().map_or(0.0, |c| c.gut_c + c.brood.as_ref().map_or(0.0, crab::Brood::carbon))
    }

    /// The elements of its shell and its bones.
    pub fn hard_elements(&self) -> Elements {
        let mut e = shell_elements(self.shell_mol);
        e.add(corpse::bone_elements(self.bone_mol));
        e
    }

    /// The elements of the food in a fish's or a slug's gut.
    pub fn gut_elements(&self) -> Elements {
        crate::food::food_elements(self.gut())
    }

    /// Carbon, nitrogen and phosphorus in a fish's or a slug's gut, mol.
    pub fn gut(&self) -> [f64; 3] {
        self.fish.as_ref().map(|c| c.gut).or(self.slug.as_ref().map(|c| c.gut)).unwrap_or_default()
    }

    /// An adult forager of species `species` (whose definition is `def`): of the adult's
    /// structural carbon with no reserve, starting dials and default rule state, at the rock
    /// layer's (0, 0), heading 0, its signature the species' scent, holding on, a crab with the
    /// starting network, a fish or a slug without its state (`gramma::add`, `berghia::add`). Callers set its place and body.
    pub fn of(def: &AnimalDef, species: u16, id: u64) -> Forager {
        Forager {
            a: Animal {
                hiding: Default::default(),
                id,
                species,
                stage: def.stages.len().saturating_sub(1) as u8,
                layer: Layer3::Rock,
                x: 0.0,
                y: 0.0,
                heading: 0.0,
                c: def.body.c_adult,
                reserve: 0.0,
                age_s: 0.0,
                since_meal_s: 0.0,
                brood_s: 0.0,
                harm: 0.0,
                signature: [0.0; SCENT_LEN],
                dials: rule::starting_dials(&def.dials),
                on_surface: true,
                on_face: false,
                female: true,
                mated_broods: 0,
                on_glass: false,
            },
            state: RuleState::default(),
            blocked: false,
            shell_mol: def.body.c_adult * def.body.shell_mol_per_c,
            bone_mol: def.body.c_adult * def.body.bone_mol_per_c,
            crab: def.crab.as_ref().map(|c| Box::new(crab::CrabState::new(crab::starting_genome(def, c.seed), def.body.c_adult))),
            fish: None,
            slug: None, prey: Default::default(),
        }
    }
}

impl Animals {
    /// How many real animals one simulated animal of `species` stands for (1 for a species the
    /// program does not know).
    pub fn represented(&self, species: u16) -> u64 {
        self.defs.get(usize::from(species)).map_or(1, |d| u64::from(d.represents))
    }

    /// The real animals of `species`: its simulated animals times `represents`, and the heads
    /// hidden in its pools.
    pub fn heads_of(&self, species: u16) -> f64 {
        let single = self.list.iter().chain(self.foragers.iter().map(|f| &f.a)).filter(|a| a.species == species).count();
        single as f64 * self.represented(species) as f64
            + self.pools.iter().filter(|p| p.species == species).map(pool::Pool::heads).sum::<f64>()
    }

    /// Mutable entry for species `species` in `today_by_species`.
    pub fn species_today_mut(&mut self, species: u16) -> &mut AnimalSpeciesDay {
        let i = usize::from(species);
        if self.today_by_species.len() <= i {
            self.today_by_species.resize(i + 1, AnimalSpeciesDay::default());
        }
        &mut self.today_by_species[i]
    }

    /// Yesterday's daily totals for animal species `species`.
    pub fn species_yesterday(&self, species: usize) -> AnimalSpeciesDay {
        self.yesterday_by_species.get(species).copied().unwrap_or_default()
    }

    /// No animals, the built-in species.
    pub fn new() -> Animals {
        Animals {
            defs: species::built_in_animals(),
            list: Vec::new(),
            foragers: Vec::new(),
            next_id: 0,
            water: SpawnWater::default(),
            pools: Vec::new(),
            shells: Vec::new(),
            corpses: Vec::new(),
            polyps: Vec::new(),
            nursery: Default::default(),
            today: AnimalDay::default(),
            yesterday: AnimalDay::default(),
            today_by_species: Vec::new(),
            yesterday_by_species: Vec::new(),
        }
    }

    /// Gives the copepods and amphipods of a tank that comes from an older format their first differences in how
    /// readily they hide (`PoolDef::first_spread`), as a new tank's have.
    pub fn first_differences(&mut self, seed: u64) {
        let of = |defs: &[AnimalDef], sp: u16| {
            defs.get(usize::from(sp)).and_then(|d| d.pool.as_ref()).map_or_else(Default::default, |p| p.first_hiding())
        };
        for p in &mut self.pools {
            p.hiding = of(&self.defs, p.species);
        }
        let rng = crate::rng::Rng::new(seed ^ 0xF154_0011, 0, 0);
        for a in &mut self.list {
            a.hiding = of(&self.defs, a.species).one(&rng, a.id);
        }
    }

    /// The carbon of every species' animals, mol C, in the order of `defs` (at least as many
    /// entries as `defs`, more if an animal names a species beyond them).
    pub fn carbon_by_species(&self) -> Vec<f64> {
        let all = || self.list.iter().chain(self.foragers.iter().map(|f| &f.a));
        let n = all().map(|a| a.species as usize + 1).max().unwrap_or(0).max(self.defs.len());
        let n = self.water.cohorts.iter().map(|c| c.species as usize + 1).max().unwrap_or(0).max(n);
        let n = self.pools.iter().map(|p| p.species as usize + 1).max().unwrap_or(0).max(n);
        let n = self.nursery.carbons().map(|(sp, _)| sp as usize + 1).max().unwrap_or(0).max(n);
        let mut out = vec![0.0; n];
        for p in &self.pools {
            out[p.species as usize] += p.carbon();
        }
        for a in all() {
            out[a.species as usize] += a.carbon();
        }
        for c in &self.water.cohorts {
            out[c.species as usize] += c.carbon();
        }
        self.nursery.carbons().for_each(|(sp, c)| out[sp as usize] += c);
        out
    }

    /// The living foragers, or with `walks_glass` only those of a species that walks the glass.
    pub fn forager_count(&self, walks_glass: bool) -> usize {
        self.foragers
            .iter()
            .filter(|f| {
                !walks_glass
                    || self
                        .defs
                        .get(f.a.species as usize)
                        .and_then(|d| d.forager.as_ref())
                        .is_some_and(|fd| fd.walks_glass)
            })
            .count()
    }

    /// The elements held in every animal: all biomass has one composition
    /// (`inventory::biomass_elements`), reserve and a crab's gut included.
    pub fn elements(&self) -> Elements {
        let c: f64 =
            self.list.iter().map(Animal::carbon).sum::<f64>()
                + self.foragers.iter().map(Forager::carbon).sum::<f64>()
                + self.water.cohorts.iter().map(Cohort::carbon).sum::<f64>()
                + self.pools.iter().map(pool::Pool::carbon).sum::<f64>()
                + self.nursery.carbons().map(|(_, c)| c).sum::<f64>();
        let mut e = if c == 0.0 { Elements::default() } else { biomass_elements().scaled(c) };
        let shell: f64 = self.foragers.iter().map(|f| f.shell_mol).sum::<f64>()
            + self.shells.iter().map(|s| s.shell_mol).sum::<f64>();
        e.add(shell_elements(shell));
        self.foragers.iter().for_each(|f| e.add(f.gut_elements()));
        self.foragers.iter().filter(|f| f.bone_mol > 0.0).for_each(|f| e.add(corpse::bone_elements(f.bone_mol)));
        self.corpses.iter().for_each(|c| e.add(c.elements()));
        e
    }

    /// Checks every animal's numbers and dials: finite, amounts not negative, a known species
    /// and stage, swarm species in the swarm's list and forager species among the foragers.
    /// Names the first fault.
    pub fn check(&self) -> Result<(), String> {
        let swarm = self.list.iter().map(|a| (a, AnimalPlan::Swarm));
        let foragers = self.foragers.iter().map(|f| (&f.a, AnimalPlan::Forager));
        for (a, plan) in swarm.chain(foragers) {
            let at = |what: &str| format!("animal {}: {what}", a.id);
            let Some(def) = self.defs.get(a.species as usize) else {
                return Err(at("unknown species"));
            };
            if def.plan != plan {
                return Err(at(&format!("a {:?} species kept as a {plan:?} animal", def.plan)));
            }
            if a.stage as usize >= def.stages.len() {
                return Err(at("unknown stage"));
            }
            for (what, v) in [
                ("carbon", a.c),
                ("reserve", a.reserve),
                ("age", a.age_s),
                ("time since its last meal", a.since_meal_s),
                ("brood time", a.brood_s),
            ] {
                if !v.is_finite() || v < -1e-12 {
                    return Err(at(&format!("{what} is {v}")));
                }
            }
            let place = [a.x, a.y, a.heading, a.harm];
            if place.iter().chain(&a.signature).any(|v| !v.is_finite()) {
                return Err(at("place, heading, harm or signature is not a number"));
            }
            if !a.dials.is_finite() {
                return Err(at("a dial is not a number"));
            }
        }
        for a in self.list.iter().chain(self.foragers.iter().map(|f| &f.a)) {
            if a.on_glass && a.layer != Layer3::Front {
                return Err(format!("animal {}: on the glass but not in the front layer", a.id));
            }
        }
        self.corpses.iter().try_for_each(corpse::Corpse::check)?;
        for f in &self.foragers {
            let at = |what: &str| format!("animal {}: {what}", f.a.id);
            let is_crab = self.defs[f.a.species as usize].rule == Some(rule::Rule::Crab);
            match &f.crab {
                Some(c) if is_crab => c.check(self.defs[f.a.species as usize].diet.foods.len()).map_err(|e| at(&e))?,
                None if !is_crab => {}
                _ => return Err(at("a crab without its network, or another animal with one")),
            }
            let is_fish = self.defs[f.a.species as usize].rule == Some(rule::Rule::Gramma);
            match &f.fish {
                Some(c) if is_fish => c.check(self.defs[f.a.species as usize].diet.foods.len()).map_err(|e| at(&e))?,
                None if !is_fish => {}
                _ => return Err(at("a fish without its state, or another animal with one")),
            }
            if !f.prey.is_valid(self.defs.len()) {
                return Err(at("what it has learned of its prey is no number, or of no species"));
            }
            let is_slug = self.defs[f.a.species as usize].rule == Some(rule::Rule::Berghia);
            match &f.slug {
                Some(c) if is_slug => c.check(self.defs[f.a.species as usize].diet.foods.len()).map_err(|e| at(&e))?,
                None if !is_slug => {}
                _ => return Err(at("a slug without its state, or another animal with one")),
            }
        }
        if let Some(s) = self.water.sperm.iter().find(|s| !s.is_finite() || **s < 0.0) {
            return Err(format!("the water's sperm count is {s}"));
        }
        for (i, c) in self.water.cohorts.iter().enumerate() {
            let at = |what: &str| format!("cohort {i}: {what}");
            if self.defs.get(c.species as usize).is_none_or(|d| d.plan != AnimalPlan::Forager) {
                return Err(at("not of a forager species"));
            }
            for (what, v) in
                [("eggs", c.eggs), ("larvae", c.larvae), ("carbon of one", c.c_each), ("age", c.age_s), ("settled", c.settled)]
            {
                if !v.is_finite() || v < 0.0 {
                    return Err(at(&format!("{what} is {v}")));
                }
            }
            let def = &self.defs[c.species as usize];
            match &c.parents {
                Some(p) if def.crab.is_some() || def.berghia.is_some() => {
                    for g in [&p.0, &p.1] {
                        crab_net::check_genome(g, def.diet.foods.len()).map_err(|e| at(&e))?;
                    }
                }
                None if def.crab.is_none() && def.berghia.is_none() => {}
                _ => return Err(at("a crab's or slug's young without their parents, or another animal's with them")),
            }
            if !c.dials.is_finite() || !c.signature.iter().all(|v| v.is_finite()) {
                return Err(at("its dials or signature have a number that is no number"));
            }
        }
        self.nursery.check(&self.defs)?;
        for p in &self.polyps {
            let at = |what: &str| format!("polyp {}: {what}", p.id);
            if self.defs.get(p.species as usize).is_none_or(|d| d.plan != AnimalPlan::Polyp) {
                return Err(at("not of a polyp species"));
            }
            if p.stage > polyp::STAGE_ADULT {
                return Err(at("unknown stage"));
            }
            if !p.age_s.is_finite() || p.age_s < 0.0 || !p.normal.is_finite() {
                return Err(at(&format!("age {} or normal {} is not a quantity", p.age_s, p.normal)));
            }
            if !p.dials.is_finite() || !p.state.is_valid() {
                return Err(at("a dial or its rule's state is not a number, or an output is outside 0 to 1"));
            }
        }
        for (i, p) in self.pools.iter().enumerate() {
            let at = |what: &str| format!("pool {i} (slot {}): {what}", p.slot);
            if self.defs.get(p.species as usize).is_none_or(|d| d.pool.is_none()) {
                return Err(at("not of a species that hides in pools"));
            }
            if i > 0 && (self.pools[i - 1].slot, self.pools[i - 1].species) >= (p.slot, p.species) {
                return Err(at("pools out of slot order or twice"));
            }
            for (what, v) in [
                ("young", p.young.n),
                ("young carbon", p.young.c),
                ("young reserve", p.young.reserve),
                ("adults", p.adult.n),
                ("adult carbon", p.adult.c),
                ("adult reserve", p.adult.reserve),
                ("waiting", p.waiting),
            ] {
                if !v.is_finite() || v < -1e-12 {
                    return Err(at(&format!("{what} is {v}")));
                }
            }
            if !p.dials.is_finite() || !p.young.harm.is_finite() || !p.adult.harm.is_finite() {
                return Err(at("a dial or harm is not a number"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An adult of the first built-in species at fine cell (x, y) of the rock layer.
    pub(crate) fn animal(id: u64, x: f32, y: f32) -> Animal {
        let def = &species::built_in_animals()[0];
        Animal {
            hiding: Default::default(),
            id,
            species: 0,
            stage: Stage::Adult as u8,
            layer: Layer3::Rock,
            x,
            y,
            heading: 0.0,
            c: def.body.c_adult,
            reserve: 0.2 * def.body.c_adult,
            age_s: 0.0,
            since_meal_s: 0.0,
            brood_s: 0.0,
            harm: 0.0,
            signature: [0.0; SCENT_LEN],
            dials: rule::starting_dials(&def.dials),
            on_surface: false,
            on_face: false,
            female: true,
            mated_broods: crate::animal::breed::SPERMATOPHORE_BROODS,
            on_glass: false,
        }
    }

    /// An adult trochus (species 1) at fine cell (x, y) of the rock layer, with starting dials.
    pub(crate) fn forager(id: u64, x: f32, y: f32) -> Forager {
        let def = &species::built_in_animals()[1];
        Forager {
            a: Animal {
                species: 1,
                c: def.body.c_adult,
                reserve: 0.5 * def.body.reserve_max * def.body.c_adult,
                signature: [0.0; SCENT_LEN],
                dials: rule::starting_dials(&def.dials),
                on_surface: true,
                female: id.is_multiple_of(2),
                mated_broods: 0,
                ..animal(id, x, y)
            },
            state: RuleState::default(),
            blocked: false,
            shell_mol: def.body.c_adult * def.body.shell_mol_per_c,
            bone_mol: def.body.c_adult * def.body.bone_mol_per_c,
            crab: None,
            fish: None,
            slug: None, prey: Default::default(),
        }
    }

    pub(crate) fn animals(list: Vec<Animal>) -> Animals {
        let next_id = list.iter().map(|a| a.id + 1).max().unwrap_or(0);
        Animals { defs: species::built_in_animals(), list, next_id, ..Animals::default() }
    }

    /// A cohort of trochus in the water: `eggs` eggs and `larvae` larvae of `c_each` mol C.
    pub(crate) fn cohort(eggs: f64, larvae: f64, c_each: f64) -> Cohort {
        Cohort {
            species: 1,
            mother: 7,
            dials: rule::starting_dials(&species::built_in_animals()[1].dials),
            signature: [0.0; SCENT_LEN],
            eggs,
            larvae,
            c_each,
            age_s: 0.0,
            settled: 0.0,
            parents: None,
        }
    }

    #[test]
    fn cohorts_count_in_the_elements() {
        let mut a = Animals::new();
        let c_each = 7.2e-9;
        a.water.cohorts.push(cohort(1000.0, 500.0, c_each));
        assert!(a.elements().rel_diff(biomass_elements().scaled(1500.0 * c_each)) < 1e-12);
        assert!((a.carbon_by_species()[1] - 1500.0 * c_each).abs() < 1e-18);
        a.check().unwrap();
    }

    #[test]
    fn check_names_a_bad_cohort() {
        let bad = |edit: &dyn Fn(&mut Cohort)| {
            let mut a = Animals::new();
            let mut c = cohort(10.0, 10.0, 1e-9);
            edit(&mut c);
            a.water.cohorts.push(c);
            a.check().unwrap_err()
        };
        assert!(bad(&|c| c.larvae = -1.0).contains("cohort"));
        assert!(bad(&|c| c.c_each = f64::NAN).contains("cohort"));
        assert!(bad(&|c| c.dials.0[0] = f32::NAN).contains("cohort"));
        assert!(bad(&|c| c.species = 0).contains("cohort"), "a swarm species spawns no cohort");
        let mut a = Animals::new();
        a.water.sperm = vec![0.0, -5.0];
        assert!(a.check().unwrap_err().contains("sperm"));
    }

    #[test]
    fn a_day_counts_what_each_species_ate() {
        let mut day = AnimalDay::default();
        day.ate(1, 0.5);
        day.ate(0, 0.25);
        day.ate(1, 0.5);
        assert_eq!(day.eaten_c, 1.25);
        assert_eq!((day.eaten_c_of(0), day.eaten_c_of(1), day.eaten_c_of(7)), (0.25, 1.0, 0.0));
    }

    #[test]
    fn elements_add_up_over_the_animals() {
        let one = animals(vec![animal(0, 1.0, 1.0)]);
        let many = animals((0..40).map(|i| animal(i, 1.0, 1.0)).collect());
        let a = &one.list[0];
        let each = biomass_elements().scaled(a.c + a.reserve);
        assert!(one.elements().rel_diff(each) < 1e-12);
        assert!(many.elements().rel_diff(each.scaled(40.0)) < 1e-12);
        assert!((many.carbon_by_species()[0] - 40.0 * a.carbon()).abs() < 1e-18);
        assert_eq!(Animals::default().elements(), Elements::default());
        assert_eq!(Animals::new().carbon_by_species(), [0.0; 8]);
    }

    #[test]
    fn a_crab_s_gut_is_counted() {
        let mut a = Animals::new();
        a.foragers.push(Forager::of(&a.defs[5], 5, 1));
        let before = a.elements();
        a.foragers[0].crab.as_mut().unwrap().gut_c = 1.0e-4;
        let mut want = before;
        want.add(biomass_elements().scaled(1.0e-4));
        assert!(a.elements().rel_diff(want) < 1e-12 && a.elements() != before);
    }

    #[test]
    fn only_crabs_have_a_crab_s_state_and_it_is_checked() {
        let mut a = Animals::new();
        a.foragers.push(Forager::of(&a.defs[5], 5, 1));
        a.foragers.push(Forager::of(&a.defs[1], 1, 2));
        a.check().unwrap();
        let mut bad = a.clone();
        bad.foragers[0].crab = None;
        assert!(bad.check().unwrap_err().contains("network"));
        let mut bad = a.clone();
        bad.foragers[1].crab = a.foragers[0].crab.clone();
        assert!(bad.check().unwrap_err().contains("network"));
        let mut bad = a.clone();
        bad.foragers[0].crab.as_mut().unwrap().gut_c = -1.0;
        assert!(bad.check().unwrap_err().contains("gut"));
        let mut bad = a.clone();
        bad.foragers[0].crab.as_mut().unwrap().mind.now.0[0] = f32::NAN;
        assert!(bad.check().unwrap_err().contains("weight"));
    }

    #[test]
    fn a_broken_life_state_is_refused() {
        let mut a = Animals::new();
        a.foragers.push(Forager::of(&a.defs[5], 5, 1));
        let c = a.foragers[0].crab.as_mut().unwrap();
        assert_eq!(c.size_c, a.defs[5].body.c_adult, "its shell was made for the body it has");
        c.sperm = Some(Box::new(c.genome.clone()));
        c.brood = Some(crab::Brood { eggs: 100.0, c_each: 2.5e-7, left_s: 60.0, father: Box::new(c.genome.clone()) });
        c.bite = Some(crab::Bite { colony: 1, x: 1, y: 1, in_s: 5.0 });
        a.check().unwrap();
        type Edit<'a> = &'a dyn Fn(&mut crab::CrabState);
        let edits: [(&str, Edit); 9] = [
            ("shell", &|c| c.size_c = f64::NAN),
            ("shell", &|c| c.size_c = -1.0),
            ("eggs", &|c| c.brood.as_mut().unwrap().eggs = -1.0),
            ("egg", &|c| c.brood.as_mut().unwrap().c_each = f64::INFINITY),
            ("hatch", &|c| c.brood.as_mut().unwrap().left_s = f64::NAN),
            ("taste", &|c| c.genome.diet.truncate(1)),
            ("taste", &|c| c.sperm.as_mut().unwrap().diet[0] = f32::NAN),
            ("weight", &|c| c.brood.as_mut().unwrap().father.start.0[0] = f32::NAN),
            ("bite", &|c| c.bite.as_mut().unwrap().in_s = f64::NAN),
        ];
        for (what, edit) in edits {
            let mut bad = a.clone();
            edit(bad.foragers[0].crab.as_mut().unwrap());
            let e = bad.check().expect_err(what);
            assert!(e.contains(what), "{what}: {e}");
        }
        // a cohort with parents
        let g = a.foragers[0].crab.as_ref().unwrap().genome.clone();
        let mut zoeae = Cohort { species: 5, parents: Some(Box::new((g.clone(), g))), ..tests::cohort(0.0, 10.0, 2.5e-7) };
        a.water.cohorts.push(zoeae.clone());
        a.check().unwrap();
        zoeae.parents.as_mut().unwrap().1.diet[1] = 2.0;
        a.water.cohorts[0] = zoeae;
        assert!(a.check().unwrap_err().contains("cohort"));
        a.water.cohorts[0].parents = None;
        assert!(a.check().unwrap_err().contains("cohort"), "a crab's young without parents");
    }

    #[test]
    fn a_brood_is_counted() {
        let mut a = Animals::new();
        a.foragers.push(Forager::of(&a.defs[5], 5, 1));
        let before = a.elements();
        let c = a.foragers[0].crab.as_mut().unwrap();
        c.brood = Some(crab::Brood { eggs: 100.0, c_each: 2.5e-7, left_s: 60.0, father: Box::new(c.genome.clone()) });
        let mut want = before;
        want.add(biomass_elements().scaled(2.5e-5));
        assert!(a.elements().rel_diff(want) < 1e-12 && a.elements() != before);
    }

    #[test]
    fn a_polyp_s_numbers_are_checked() {
        let mut a = Animals::new();
        let sp = a.defs.iter().position(|d| d.plan == AnimalPlan::Polyp).unwrap() as u16;
        let good = polyp::Polyp {
            id: 0,
            species: sp,
            colony: 1,
            layer: crate::config::Layer::Rock,
            foot: (3, 4),
            normal: 0.0,
            stage: polyp::STAGE_PIECE,
            age_s: 0.0,
            dials: rule::starting_dials(&a.defs[sp as usize].dials),
            state: polyp::PolypState::default(),
            adrift: false,
        };
        a.polyps.push(good.clone());
        a.check().unwrap();
        assert_eq!(a.elements(), Elements::default(), "a polyp holds no matter");
        let broken = |edit: &dyn Fn(&mut polyp::Polyp)| {
            let mut b = a.clone();
            edit(&mut b.polyps[0]);
            b.check().unwrap_err()
        };
        assert!(broken(&|p| p.species = 1).contains("not of a polyp species"));
        assert!(broken(&|p| p.stage = 3).contains("stage"));
        assert!(broken(&|p| p.age_s = f64::NAN).contains("age"));
        assert!(broken(&|p| p.dials.0[0] = f32::INFINITY).contains("dial"));
        assert!(broken(&|p| p.state.out[0] = 1.5).contains("output"));
        assert!(broken(&|p| p.state.creep_left = -1.0).contains("state"));
    }

    #[test]
    fn foragers_are_counted_in_the_elements_and_checked() {
        let mut animals = animals(vec![animal(0, 1.0, 1.0)]);
        let snail = forager(1, 4.0, 4.0);
        let c = snail.a.carbon();
        let shell = shell_elements(snail.shell_mol);
        animals.foragers.push(snail);
        let mut expected = biomass_elements().scaled(animals.list[0].carbon() + c);
        expected.add(shell);
        assert!(animals.elements().rel_diff(expected) < 1e-12);
        assert!((animals.carbon_by_species()[1] - c).abs() < 1e-18);
        assert_eq!((animals.forager_count(false), animals.forager_count(true)), (1, 1));
        animals.check().unwrap();
        animals.foragers[0].a.dials.0[0] = f32::NAN;
        assert!(animals.check().unwrap_err().contains("animal 1"));
        let mut glass_in_rock = forager(4, 4.0, 4.0);
        glass_in_rock.a.on_glass = true;
        animals.foragers = vec![glass_in_rock];
        assert!(animals.check().unwrap_err().contains("animal 4"));
        let mut copepod_as_forager = forager(2, 4.0, 4.0);
        copepod_as_forager.a.species = 0;
        animals.foragers = vec![copepod_as_forager];
        assert!(animals.check().unwrap_err().contains("animal 2"));
        let mut a = Animals::new();
        a.list.push(Animal { species: 1, ..animal(3, 1.0, 1.0) });
        assert!(a.check().unwrap_err().contains("animal 3"), "a forager species in the swarm's list");
    }

    #[test]
    fn pools_are_counted_in_elements_and_checked() {
        let def = &species::built_in_animals()[0];
        let mut a = Animals::new();
        let mut p = pool::Pool::new(0, 3, rule::starting_dials(&def.dials));
        p.adult = pool::Heads { n: 5.0, c: 5.0 * def.body.c_adult, reserve: 0.0, harm: 0.0 };
        a.pools.push(p.clone());
        assert!((a.elements().c - p.carbon()).abs() <= 1e-18);
        assert_eq!(a.carbon_by_species()[0], p.carbon());
        assert_eq!(a.heads_of(0), 5.0);
        assert!(a.check().is_ok());
        a.pools[0].adult.n = -1.0;
        assert!(a.check().unwrap_err().contains("pool"));
    }

}
#[cfg(test)]
mod snail_check;
