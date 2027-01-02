//! What an animal species is: its body plan, scent, body numbers, life stages and diet.
//! A species is a file (`animals/<name>/species.toml`); the built-in ones are compiled in.

use serde::Deserialize;

use crate::animal::Stage;
use crate::animal::crab_net::Learning;
use crate::animal::rule::{DialDef, Rule};
use crate::coral::sheet::Sheet;
use crate::params::strip_annotations;
use crate::strain::Ability;

/// The length of a scent: a species' fixed part and an animal's inherited individual part.
pub const SCENT_LEN: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum AnimalPlan {
    /// Many small animals, each run by its species' rule with inherited dials.
    Swarm,
    /// Single animals, each run by its species' rule with inherited dials and explicit state.
    Forager,
    /// An anemone's polyp (`animal::Polyp`): the animal half of a polyp whose tissue is a
    /// colony of the coral species its file names (`AnimalDef::tissue`). It holds no matter
    /// of its own, so its file has no body, stages or food (design
    /// 2026-12-13-stage3-patch4-aiptasia-design.md, section 1).
    Polyp,
}

/// One food source of a diet (cast design, section 2).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Food {
    /// Microbe strains that carry this ability, in films and adrift.
    Strains { ability: Ability },
    /// Particulate organic matter.
    Particles,
    /// Strains drifting in the open water, whatever they carry.
    DriftingCells,
    /// What the keeper feeds (it arrives as particles).
    KeeperFood,
    /// Another animal species, by name.
    Species(String),
}

/// What a species eats, each food with a preference weight from 0 to 1.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Diet {
    pub foods: Vec<(Food, f64)>,
}

fn default_stress_floor() -> f64 {
    0.05
}

fn default_coral_prey() -> bool {
    true
}

fn default_broods_per_mating() -> u8 {
    crate::animal::breed::SPERMATOPHORE_BROODS
}

fn default_female_share() -> f64 {
    0.5
}

/// The numbers every animal of a species runs on. The file gives them per head; an `AnimalDef`
/// holds them per simulated animal (`per_representative`). Units and sources are in the file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimalBody {
    /// Structural carbon of an adult, mol C.
    pub c_adult: f64,
    /// Carbon of one egg, mol C: what a newborn starts with.
    pub c_egg: f64,
    /// The most reserve a head holds, as a share of its structural carbon.
    pub reserve_max: f64,
    /// Respiration at 25 °C, mol O2 per mol C (structure and reserve) per day.
    pub resp_25: f64,
    pub q10: f64,
    /// Share of what is eaten that is taken up; the rest leaves as faeces.
    pub assim: f64,
    /// Water cleared of drifting cells and particles, m³ per head per s.
    pub clearance: f64,
    /// The most film carbon a head grazes at full eating, mol C per head per s.
    pub graze_rate: f64,
    pub speed_swim: f64,
    pub speed_crawl: f64,
    /// How far one escape jump carries it, mm.
    pub jump_mm: f64,
    /// Total ammonia nitrogen at which stress is full, mol per m³.
    pub tan_tol: f64,
    /// Nitrite at which stress is full, mol per m³.
    pub no2_tol: f64,
    /// Share of `tan_tol` and `no2_tol` below which ammonia and nitrite cause no stress.
    #[serde(default = "default_stress_floor")]
    pub stress_floor: f64,
    /// Oxygen below which a head cannot breathe enough, mol per m³.
    pub o2_min: f64,
    pub temp_min: f64,
    pub temp_max: f64,
    pub lifespan_days: f64,
    /// How long a head without reserve lives on, days.
    pub starve_days: f64,
    /// Mean time an animal lives without any oxygen, h.
    pub anoxia_hours: f64,
    /// Harm gained per day at full stress (harm 1 kills at the rate 1 per day).
    pub harm_per_day: f64,
    /// Harm healed per day without stress, as a share of the harm.
    pub heal_per_day: f64,
    /// Share of the kind's living carbon the automatic feeder adds per day (design 9).
    pub feed_share: f64,
    /// Young released per adult and brood.
    pub brood_size: f64,
    /// Reserve share an adult needs to start a brood.
    pub brood_reserve: f64,
    pub brood_days: f64,
    /// How fast it sinks when it lets go of every surface and cannot swim, m/s (0 for an
    /// animal that swims or drifts; read for crawlers only).
    #[serde(default)]
    pub sink_speed: f64,
    /// Aragonite CaCO3 shell built per mol of structural carbon (0 for shell-less species).
    #[serde(default)]
    pub shell_mol_per_c: f64,
    /// Bone built per mol of structural carbon, mol apatite (0 without a skeleton).
    #[serde(default)]
    pub bone_mol_per_c: f64,
    /// How much it likes the soft tissue of corpses, against the foods of its diet, 0 to 1.
    #[serde(default)]
    pub carrion: f64,
    /// Share of individuals born female (0 < female_share < 1).
    #[serde(default = "default_female_share")]
    pub female_share: f64,
    /// Broods a female may carry from one mating (Tisbe's stored spermatophores; an amphipod's
    /// eggs are fertilised at each moult, one brood). Default `breed::SPERMATOPHORE_BROODS`.
    #[serde(default = "default_broods_per_mating")]
    pub broods_per_mating: u8,
}

impl AnimalBody {
    /// The body of a species whose animals hold no matter of their own (a polyp, whose matter
    /// is its colony's): every number 0.
    pub fn none() -> AnimalBody {
        AnimalBody {
            c_adult: 0.0,
            c_egg: 0.0,
            reserve_max: 0.0,
            resp_25: 0.0,
            q10: 0.0,
            assim: 0.0,
            clearance: 0.0,
            graze_rate: 0.0,
            speed_swim: 0.0,
            speed_crawl: 0.0,
            jump_mm: 0.0,
            tan_tol: 0.0,
            no2_tol: 0.0,
            stress_floor: 0.0,
            o2_min: 0.0,
            temp_min: 0.0,
            temp_max: 0.0,
            lifespan_days: 0.0,
            starve_days: 0.0,
            anoxia_hours: 0.0,
            harm_per_day: 0.0,
            heal_per_day: 0.0,
            feed_share: 0.0,
            brood_size: 0.0,
            brood_reserve: 0.0,
            brood_days: 0.0,
            sink_speed: 0.0,
            shell_mol_per_c: 0.0,
            bone_mol_per_c: 0.0,
            carrion: 0.0,
            female_share: 0.0,
            broods_per_mating: 0,
        }
    }

    /// The body of one simulated animal standing for `n` real ones: the numbers that are
    /// amounts or rates per head (structural carbon, egg carbon, grazing, clearance) times `n`;
    /// shares, per-carbon rates, concentrations, speeds, times and the brood size (young per
    /// adult, so per representative of adults young representatives) as they are.
    pub fn per_representative(&self, n: u32) -> AnimalBody {
        self.scaled(f64::from(n))
    }

    /// The body of `n` real animals together, `n` any positive number (a pool of hidden
    /// animals, `animal::pool`): as `per_representative`.
    pub fn scaled(&self, n: f64) -> AnimalBody {
        AnimalBody {
            c_adult: self.c_adult * n,
            c_egg: self.c_egg * n,
            graze_rate: self.graze_rate * n,
            clearance: self.clearance * n,
            ..self.clone()
        }
    }
}

/// One life stage.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDef {
    pub name: String,
    /// How long the stage lasts, days (the last stage lasts until death).
    pub days: f64,
    /// The structural carbon a head grows toward in this stage, as a share of `c_adult`.
    pub c_share: f64,
    pub breeds: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimalDef {
    pub name: String,
    pub latin: String,
    pub origin: String,
    pub plan: AnimalPlan,
    pub scent: [f32; SCENT_LEN],
    /// The rule its animals behave by, and its dials in the rule's order.
    pub rule: Option<Rule>,
    pub dials: Vec<DialDef>,
    /// What only a forager species has: `Some` exactly when `plan` is `Forager`.
    pub forager: Option<ForagerDef>,
    /// What the crab's body can do and the numbers its learning starts with; only with
    /// `Rule::Crab`.
    pub crab: Option<CrabDef>,
    /// What the gramma can do and the numbers its learning starts with; only with `Rule::Gramma`.
    pub gramma: Option<GrammaDef>,
    /// What the slug can do and the numbers its learning starts with; only with `Rule::Berghia`.
    pub berghia: Option<BerghiaDef>,
    /// How it threatens, bites and learns of its rivals; only a gramma has it yet.
    pub fighter: Option<crate::animal::contest::FighterDef>,
    /// The file's `[larva]`: a species whose females carry their eggs and release larvae. Read
    /// both kinds of larvae through `larva()`.
    pub larva: Option<LarvaDef>,
    /// The life stage a prey species is eaten in, for those not eaten at every stage
    /// (`eats_animals` names them all).
    pub prey_stage: Vec<(String, Stage)>,
    /// How a swarm species' animals hide in pools on the rock and sand (design
    /// 2026-12-10-copepod-pools-design.md); `None` for a species that does not hide.
    pub pool: Option<PoolDef>,
    /// How many real animals one simulated animal stands for (design 2026-12-08, section 1).
    pub represents: u32,
    /// The animal species, by name, that its animals eat: their prey sense them coming
    /// (`senses::sense_rule`, the species rules) and flee; empty for one that eats no animal
    /// (owner, 2026-12-09: a predator sense for every species, used where its rule needs it).
    pub eats_animals: Vec<String>,
    /// A deposit feeder (design 2026-12-11-stage3-patch3-detritus-loop-design.md, section 3):
    /// it swallows the film with the sediment, so it does not spare strains that hold on firmly
    /// (`body::reachable_c`); the film's refuge still holds. False for surface grazers.
    pub deposit: bool,
    /// A swarm species that climbs the front glass (the file's top-level `walks_glass`; owner,
    /// 2026-12-11). A forager says so in its own table (`ForagerDef::walks_glass`); read both
    /// through `walks_glass()`.
    pub swarm_walks_glass: bool,
    /// Whether a coral that catches zooplankton (`catch_copepods`) catches its animals in the
    /// water: the file's top-level `coral_prey`, true unless it says otherwise. The worm and the
    /// amphipod are larger than the zooplankton a Pocillopora polyp takes (detritus loop design,
    /// non-goals; review of plan 3b).
    pub coral_prey: bool,
    /// Whether its animals close an anemone's polyp they stand in or beside (design
    /// 2026-12-13-stage3-patch4-aiptasia-design.md, section 4: the larger animals only, the
    /// trochus and the amphipod; copepods are prey, not a closing touch). The file's
    /// `touches_anemones`, false when left out.
    pub touches_anemones: bool,
    /// For a polyp species, the name of the coral species its tissue is (its colony's
    /// species); `None` for every other plan.
    pub tissue: Option<String>,
    /// Per simulated animal: the file's per-head numbers through `per_representative`; a
    /// polyp species' is `AnimalBody::none()`.
    pub body: AnimalBody,
    pub stages: Vec<StageDef>,
    pub diet: Diet,
    pub sheet: Sheet,
}

/// What a forager species has beyond the body: whether it walks the front glass, whether the
/// shop sells it, how many litres of tank keepers give one real animal, and the chance that a
/// new tank's live rock brings one young simulated animal.
#[derive(Clone, Debug, PartialEq)]
pub struct ForagerDef {
    pub walks_glass: bool,
    pub sold: bool,
    /// Litres of tank per real animal in keepers' stocking rules.
    pub stocking_l_per_head: f64,
    /// The chance that a new tank's live rock brings one young simulated animal.
    pub rock_chance: f64,
    /// How it spawns, from the file's `[spawn]` table; a forager without one never spawns.
    pub spawn: Option<SpawnDef>,
}

fn default_larva_mort_per_day() -> f64 {
    1.5
}

fn default_larva_resp_mult() -> f64 {
    15.0
}

/// How a forager species spawns into the open water and how its larvae live (framework
/// design, section 6; patch 2c). Each simulated animal is of one sex.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnDef {
    /// The chance that an animal is female.
    pub female_share: f64,
    /// Carbon of one sperm, mol C.
    pub c_sperm: f64,
    /// Mean life of a sperm's ability to fertilise, h.
    pub sperm_hours: f64,
    /// Mean life of an unfertilised egg, h.
    pub egg_hours: f64,
    /// Diameter of an egg with its jelly coat, the target a sperm meets, µm.
    pub d_jelly_um: f64,
    /// Swimming speed of a sperm, m/s.
    pub sperm_speed: f64,
    /// The share of sperm meeting an egg that fertilise it.
    pub fert_efficiency: f64,
    /// Days from fertilisation until a larva can settle.
    pub larva_days: f64,
    /// Days after which a larva still adrift dies.
    pub larva_days_max: f64,
    /// Hazard of settling for a larva that can settle, per day.
    pub settle_per_day: f64,
    /// Baseline planktonic mortality hazard of larvae adrift, per day.
    #[serde(default = "default_larva_mort_per_day")]
    pub larva_mort_per_day: f64,
    /// Multiplier on adult mass-specific `resp_25` for yolk-fed larvae.
    #[serde(default = "default_larva_resp_mult")]
    pub larva_resp_mult: f64,
}

impl SpawnDef {
    /// The rate constant of fertilisation, m³ per sperm per s: the egg's cross-section, swept
    /// at the sperm's speed, times the share that fertilise (a collision rule after Vogel et
    /// al. 1982).
    pub fn beta_m3_s(&self) -> f64 {
        let r = 0.5 * self.d_jelly_um * 1e-6;
        std::f64::consts::PI * r * r * self.sperm_speed * self.fert_efficiency
    }
}

/// How a species' drifting larvae live, whether they live on their yolk or feed: the crab's
/// file has it as `[larva]`, the trochus's in its `[spawn]` (`AnimalDef::larva`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LarvaDef {
    /// Days until a larva can settle, and after which one still adrift dies.
    pub days: f64,
    pub days_max: f64,
    /// Hazard of settling for a larva that can settle, and of dying adrift, per day.
    pub settle_per_day: f64,
    pub mort_per_day: f64,
    /// How many times an adult's breathing per carbon a larva's is.
    pub resp_mult: f64,
    /// How it feeds; `None`: it lives on its yolk.
    #[serde(default)]
    pub feeding: Option<LarvaFeeding>,
}

/// How a drifting larva feeds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LarvaFeeding {
    /// Water a larva clears of food, m³ per s.
    pub clearance_m3_s: f64,
    /// The most it eats, share of its own carbon per day.
    pub ration_per_day: f64,
    /// The carbon a larva must have to settle, mol.
    pub settle_c: f64,
}

/// What the crab can do beyond a forager's body (design 2026-12-19-stage3-patch5-crab-design.md);
/// units and sources in its file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrabDef {
    /// The longest it keeps to one choice, s.
    pub option_max_s: f64,
    /// How far its claws reach, fine cells.
    pub strike_reach_fine: f32,
    /// The hazard of catching prey in reach, per s.
    pub strike_per_s: f64,
    /// Hidden animals it takes a day from a well filled pool beside its shelter.
    pub pool_take_per_day: f64,
    /// The hazard of cracking a young snail in reach, per s.
    pub crack_per_s: f64,
    /// Host carbon a bite takes from fully extended polyps, mol.
    pub nip_c: f64,
    /// From the touch to the bite, s: least and most.
    pub bite_delay_s: (f64, f64),
    /// How many times its resting breathing it breathes out of its shelter.
    pub active_resp_mult: f64,
    /// Days between two moults of a crab of `c_adult`; in proportion to its width for others.
    pub moult_days_adult: f64,
    /// The most a body grows from one moult to the next, times.
    pub moult_growth: f64,
    /// How long a new shell takes to harden, days.
    pub soft_days: f64,
    /// The organic part of a shed shell, share of the structural carbon.
    pub moult_organic: f64,
    /// The share of a shed shell's carbonate the crab takes back.
    pub moult_reclaim: f64,
    /// How far a male smells a receptive female, fine cells.
    pub mate_scent_fine: f32,
    /// The learning numbers of a tank's first crabs.
    pub seed: Learning,
}

/// What the gramma can do beyond a forager's body (design
/// 2026-12-27-stage4-royal-gramma-design.md); units and sources in its file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrammaDef {
    /// The structural carbon of one the shop sells, mol.
    pub c_bought: f64,
    /// The longest it keeps to one choice, s.
    pub option_max_s: f64,
    /// How far it sees falling food, and how far it strikes, fine cells.
    pub sight_fine: f32,
    pub strike_reach_fine: f32,
    /// How far it sees the small animals it eats, fine cells, and the chance that a strike at one
    /// succeeds, for each species of `[[prey]]` in that order.
    pub prey_sight_fine: f32,
    pub catch: Vec<f64>,
    /// Morsels it takes, or strikes, a second with some in reach.
    pub bites_per_s: f64,
    /// The food its gut holds, share of its structural carbon, and how long it stays there, h.
    pub gut_share: f64,
    pub gut_hours: f64,
    /// The species whose drifting larvae it takes, and the water it searches for them in light, m³ per s.
    pub larvae: Vec<String>,
    pub larva_m3_s: f64,
    /// How far from its hole it hovers, fine cells.
    pub hover_fine: f32,
    /// How long it hides when startled, s, and how many times its cruising speed it darts there.
    pub startled_s: f64,
    pub dart: f64,
    /// How many times its resting breathing it breathes out of its hole.
    pub active_resp_mult: f64,
    /// The learning numbers it starts with.
    pub seed: Learning,
}

/// What the slug can do beyond a forager's body (design 2026-12-30-berghia-design.md); units and
/// sources in its file.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BerghiaDef {
    /// The structural carbon of one the shop will sell, mol.
    pub c_bought: f64,
    /// The longest it keeps to one choice, s.
    pub option_max_s: f64,
    /// How far it smells an anemone, fine cells.
    pub smell_fine: f32,
    /// What it eats at an anemone, share of its structural carbon per hour; what its gut holds, share of
    /// the same, and how long it stays there, h.
    pub bite_per_h: f64,
    pub gut_share: f64,
    pub gut_hours: f64,
    /// Stings per hour of eating at a wide open anemone, and the share of them at a closed one.
    pub stings_per_h: f64,
    pub sting_closed: f64,
    /// How much a sting of an anemone as heavy as the slug hurts, as harm of that size would, and the share of it that is
    /// harm to its body: its slime and the hard bodies in its skin keep the rest out.
    pub sting_pain: f64,
    pub sting_injury: f64,
    /// The pain of one sting (`sting_pain`) from which it flinches and chooses anew, and how long the sting hurts, s.
    pub flinch_harm: f64,
    pub pain_s: f64,
    /// How unpleasant full light is to it, days of upkeep per day.
    pub light_dislike: f64,
    /// How many times its resting breathing it breathes out of its shelter.
    pub active_resp_mult: f64,
    /// The structural carbon from which it can mate and lay, mol, and the days since it was laid itself.
    pub mate_c: f64,
    pub lay_c: f64,
    pub lay_from_days: f64,
    /// Days between two spirals, and the eggs in its first; twice as many in each next one.
    pub spiral_rest_days: f64,
    pub first_eggs: f64,
    /// How far it finds a partner, fine cells, and the days after which it looks for one again.
    pub partner_fine: f32,
    pub remate_days: f64,
    /// The mean share of a spiral that hatches as crawling young instead of larvae; how fast the young crawl, m per s, and
    /// how far before they turn, m.
    pub hatch_crawling: f64,
    pub young_speed: f64,
    pub young_turn_m: f64,
    /// The share of larvae that settle without an anemone near, and how near the others settle, fine
    /// cells, which is also how far the young find food.
    pub settle_alone: f64,
    pub settle_near_fine: f32,
    /// The young until they are slugs of their own (`own_c`, mol C): how many times an adult's breathing per
    /// carbon, their first meal after settling, and the mean time they live without food after it, days.
    pub young_resp_mult: f64,
    pub first_meal_days: f64,
    pub young_starve_days: f64,
    pub own_c: f64,
    /// The stinging cells it carries: how much anemone fills its store, share of its structural carbon, in how long
    /// they wear out by half, days, the share of them it discharges when seized, and how much a full store's
    /// discharge hurts a crab as heavy as it is, as harm of that size would. It does no lasting harm.
    pub store_c: f64,
    pub store_days: f64,
    pub discharge: f64,
    pub crab_pain: f64,
    /// The learning numbers it starts with.
    pub seed: Learning,
}

/// How a swarm species hides in pools on the surfaces of rock and sand and comes out of them
/// (design 2026-12-10-copepod-pools-design.md): the hidden animals are numbers per surface slot,
/// those outside single animals.
/// Where a swarm species' pools may lie (design 2026-12-11-stage3-patch3-detritus-loop-design.md,
/// section 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Reach {
    /// The surface slots of rock and sand and the rock's face, where an animal can stand (Tisbe).
    #[default]
    Surface,
    /// Those and every rock slot (porous and inside) and sand slot of both layers: a burrowing
    /// animal (the bristle worm). Its pools breathe their slot's pore water.
    Burrow,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolDef {
    /// The hazard of a hidden animal coming out, per day, by day.
    pub emerge_per_day: f64,
    /// The hazard of an animal standing on a pooled surface by day going into hiding, per day.
    pub hide_per_day: f64,
    /// How many times `emerge_per_day` they come out at night.
    pub night_emerge: f64,
    /// The rate hidden animals crawl to one neighbouring pool, per day.
    pub diffuse_per_day: f64,
    /// Where its pools may lie; a plain name in the file, `Surface` when left out.
    #[serde(default)]
    pub reach: Reach,
    /// How much the first animals of a tank differ from one another in how readily they hide (`behaviour::Hiding`;
    /// stage 4, part 4): the spread of the logarithm of each multiple. Above 0 it is inherited with mutation, at 0
    /// (a species whose file does not say) all stay the same.
    #[serde(default)]
    pub first_spread: f64,
}

impl PoolDef {
    /// How the first animals of a tank hide: at the species' rates on average, with `first_spread` among them.
    pub fn first_hiding(&self) -> crate::behaviour::HidingSpread {
        crate::behaviour::HidingSpread { mean: [0.0; 2], var: [self.first_spread * self.first_spread; 2] }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForagerFile {
    walks_glass: bool,
    sold: bool,
    stocking_l_per_head: f64,
    rock_chance: f64,
}

/// An animal a species eats, and the only life stage it is eaten in if not at every one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreyEntry {
    species: String,
    #[serde(default)]
    stage: Option<Stage>,
}

/// The file's shape once every `{ value, unit, source }` is replaced by its value.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimalFile {
    name: String,
    latin: String,
    origin: String,
    plan: AnimalPlan,
    scent: [f32; SCENT_LEN],
    #[serde(default)]
    rule: Option<Rule>,
    represents: u32,
    #[serde(rename = "dial", default)]
    dials: Vec<DialFile>,
    #[serde(default)]
    forager: Option<ForagerFile>,
    #[serde(default)]
    crab: Option<CrabDef>,
    #[serde(default)]
    gramma: Option<GrammaDef>,
    #[serde(default)]
    berghia: Option<BerghiaDef>,
    #[serde(default)]
    fighter: Option<crate::animal::contest::FighterDef>,
    #[serde(default)]
    larva: Option<LarvaDef>,
    #[serde(rename = "prey", default)]
    prey: Vec<PreyEntry>,
    #[serde(default)]
    spawn: Option<SpawnDef>,
    #[serde(default)]
    pool: Option<PoolDef>,
    #[serde(default)]
    eats_animals: Vec<String>,
    #[serde(default)]
    deposit: bool,
    #[serde(default)]
    walks_glass: bool,
    #[serde(default = "default_coral_prey")]
    coral_prey: bool,
    #[serde(default)]
    touches_anemones: bool,
    #[serde(default)]
    tissue: Option<String>,
    #[serde(default)]
    body: Option<AnimalBody>,
    #[serde(rename = "stage", default)]
    stages: Vec<StageDef>,
    #[serde(rename = "food", default)]
    foods: Vec<FoodEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DialFile {
    name: String,
    start: f32,
    min: f32,
    max: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FoodEntry {
    food: Food,
    weight: f64,
}

/// Replaces the annotated entries `keys` of `t` by their values.
fn plain_keys(t: &mut toml::Table, keys: &[&str], at: &str) -> Result<(), String> {
    for key in keys {
        if let Some(v) = t.get(*key) {
            let path = if at.is_empty() { key.to_string() } else { format!("{at}.{key}") };
            let stripped = strip_annotations(v, &path)?;
            t.insert(key.to_string(), stripped);
        }
    }
    Ok(())
}

/// Replaces every annotated entry of `t` but `except` by its value.
fn plain_all(t: &mut toml::Table, except: &[&str], at: &str) -> Result<(), String> {
    let keys: Vec<String> = t.keys().filter(|k| !except.contains(&k.as_str())).cloned().collect();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    plain_keys(t, &keys, at)
}

impl AnimalDef {
    /// The one life stage it eats `species` in; `None` when it eats it at every stage, or not
    /// at all.
    pub fn crab_prey_stage(&self, species: &str) -> Option<Stage> {
        self.prey_stage.iter().find(|(n, _)| n == species).map(|(_, s)| *s)
    }

    /// How its drifting larvae live: the trochus's by `[spawn]`, the crab's by `[larva]`.
    pub fn larva(&self) -> Option<LarvaDef> {
        self.larva.or_else(|| {
            let sp = self.forager.as_ref()?.spawn.as_ref()?;
            Some(LarvaDef {
                days: sp.larva_days,
                days_max: sp.larva_days_max,
                settle_per_day: sp.settle_per_day,
                mort_per_day: sp.larva_mort_per_day,
                resp_mult: sp.larva_resp_mult,
                feeding: None,
            })
        })
    }

    /// Whether it eats an animal of `species` in life stage `stage`.
    pub fn eats(&self, species: &str, stage: u8) -> bool {
        self.eats_animals.iter().any(|n| n == species)
            && self.crab_prey_stage(species).is_none_or(|s| s as u8 == stage)
    }

    /// Looks up a dial's value by name in `dials`, returning `fallback` if this species has no
    /// dial of that name.
    pub fn dial_value(&self, dials: &crate::behaviour::Dials, name: &str, fallback: f32) -> f32 {
        self.dials
            .iter()
            .position(|d| d.name == name)
            .and_then(|i| dials.0.get(i).copied())
            .unwrap_or(fallback)
    }

    /// A species from the text of its file. Names, the plan, a stage's name and whether it
    /// breeds, and a food's kind are plain; every number is `{ value, unit, source }`, and one
    /// without a unit or a source is refused. Checked with `validate`. The sheet is not in the
    /// file; `built_in_animals` adds it.
    pub fn from_toml(s: &str) -> Result<AnimalDef, String> {
        let mut table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        if table.contains_key("stock") {
            return Err("a species file holds no stock: an animal species runs on its rule and dials".into());
        }
        let name = table.get("name").and_then(|v| v.as_str()).unwrap_or("a species").to_string();
        match table.get("plan").and_then(|v| v.as_str()) {
            Some("Forager") => {
                if table.contains_key("pool") {
                    return Err(format!("{name}: only a swarm species has a [pool] table"));
                }
            }
            Some("Polyp") => {
                for (key, what) in [
                    ("forager", "[forager]"),
                    ("spawn", "[spawn]"),
                    ("pool", "[pool]"),
                    ("body", "[body]: its matter is its colony's"),
                    ("stage", "[[stage]]: its stage is a piece, young or adult polyp"),
                    ("food", "[[food]]: its colony feeds"),
                ] {
                    if table.contains_key(key) {
                        return Err(format!("{name}: a polyp species has no {what}"));
                    }
                }
            }
            Some(_) => {
                if table.contains_key("forager") {
                    return Err(format!("{name}: only a forager species has a [forager] table"));
                }
                if table.contains_key("spawn") {
                    return Err(format!("{name}: only a forager species has a [spawn] table"));
                }
            }
            None => {}
        }
        plain_keys(&mut table, &["scent", "body", "represents", "touches_anemones", "tissue"], "")?;
        if let Some(toml::Value::Table(t)) = table.get_mut("forager") {
            plain_keys(t, &["stocking_l_per_head", "rock_chance"], "forager")?;
        }
        for at in ["crab", "gramma", "berghia", "fighter"] {
            if let Some(toml::Value::Table(t)) = table.get_mut(at) {
                if let Some(toml::Value::Table(seed)) = t.get_mut("seed") {
                    plain_all(seed, &[], &format!("{at}.seed"))?;
                }
                plain_all(t, &["seed"], at)?;
            }
        }
        if let Some(toml::Value::Table(t)) = table.get_mut("larva") {
            if let Some(toml::Value::Table(feeding)) = t.get_mut("feeding") {
                plain_all(feeding, &[], "larva.feeding")?;
            }
            plain_all(t, &["feeding"], "larva")?;
        }
        for at in ["spawn", "pool"] {
            if let Some(toml::Value::Table(t)) = table.get_mut(at) {
                plain_all(t, &["reach"], at)?;
            }
        }
        for (list, keys) in
            [("stage", &["days", "c_share"][..]), ("food", &["weight"][..]), ("dial", &["start", "min", "max"][..])]
        {
            if let Some(toml::Value::Array(items)) = table.get_mut(list) {
                for (i, item) in items.iter_mut().enumerate() {
                    let Some(t) = item.as_table_mut() else {
                        return Err(format!("{list} {i} must be a table"));
                    };
                    plain_keys(t, keys, &format!("{list} {i}"))?;
                }
            }
        }
        let f = toml::Value::Table(table).try_into::<AnimalFile>().map_err(|e| e.to_string())?;
        if f.represents == 0 {
            return Err(format!("{}: represents must be at least 1", f.name));
        }
        let body = match (f.plan, f.body) {
            (AnimalPlan::Polyp, _) => AnimalBody::none(),
            (_, Some(b)) => b.per_representative(f.represents),
            (_, None) => return Err(format!("{}: missing [body]", f.name)),
        };
        if !f.prey.is_empty() && !f.eats_animals.is_empty() {
            return Err(format!("{}: name the animals it eats in [[prey]] or in eats_animals, not both", f.name));
        }
        let mut eats_animals = f.eats_animals;
        eats_animals.extend(f.prey.iter().map(|p| p.species.clone()));
        let prey_stage = f.prey.into_iter().filter_map(|p| p.stage.map(|s| (p.species, s))).collect();
        let def = AnimalDef {
            name: f.name,
            latin: f.latin,
            origin: f.origin,
            plan: f.plan,
            scent: f.scent,
            rule: f.rule,
            dials: f
                .dials
                .into_iter()
                .map(|d| DialDef { name: d.name, start: d.start, min: d.min, max: d.max })
                .collect(),
            forager: f.forager.map(|t| ForagerDef {
                walks_glass: t.walks_glass,
                sold: t.sold,
                stocking_l_per_head: t.stocking_l_per_head,
                rock_chance: t.rock_chance,
                spawn: f.spawn,
            }),
            crab: f.crab,
            gramma: f.gramma,
            berghia: f.berghia,
            fighter: f.fighter,
            larva: f.larva,
            prey_stage,
            pool: f.pool,
            represents: f.represents,
            eats_animals,
            deposit: f.deposit,
            swarm_walks_glass: f.walks_glass,
            coral_prey: f.coral_prey,
            touches_anemones: f.touches_anemones,
            tissue: f.tissue,
            body,
            stages: f.stages,
            diet: Diet { foods: f.foods.into_iter().map(|e| (e.food, e.weight)).collect() },
            sheet: Sheet::default(),
        };
        def.validate().map_err(|e| format!("{}: {e}", def.name))?;
        Ok(def)
    }

    /// Whether its animals climb the front glass: a forager's `walks_glass`, or a swarm
    /// species' top-level key.
    pub fn walks_glass(&self) -> bool {
        self.forager.as_ref().map_or(self.swarm_walks_glass, |f| f.walks_glass)
    }

    /// Checks that an animal can live on these values: every number finite and not negative,
    /// shares between 0 and 1, whatever the code divides by above 0, at least one stage, the
    /// last one breeding, a diet. Names the first fault.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty() || !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err("the name must be lower-case letters, digits and underscores".into());
        }
        let number = |what: &str, v: f64| {
            if v.is_finite() && v >= 0.0 { Ok(()) } else { Err(format!("{what} is {v}")) }
        };
        let above_zero = |what: &str, v: f64| {
            if v.is_finite() && v > 0.0 { Ok(()) } else { Err(format!("{what} must be above 0, is {v}")) }
        };
        let share = |what: &str, v: f64| {
            if (0.0..=1.0).contains(&v) { Ok(()) } else { Err(format!("{what} must be between 0 and 1, is {v}")) }
        };
        if self.forager.is_some() && self.swarm_walks_glass {
            return Err("a forager says walks_glass in its [forager] table, not at the top".into());
        }
        if !self.scent.iter().all(|v| v.is_finite()) {
            return Err("scent holds a value that is no number".into());
        }
        if self.represents == 0 {
            return Err("represents must be at least 1".into());
        }
        if self.plan == AnimalPlan::Polyp {
            return self.validate_polyp();
        }
        if self.tissue.is_some() || self.rule == Some(Rule::Aiptasia) {
            return Err("only a polyp species names a tissue or runs on the polyp's rule".into());
        }
        let b = &self.body;
        for (what, v) in [
            ("body.c_adult", b.c_adult),
            ("body.c_egg", b.c_egg),
            ("body.resp_25", b.resp_25),
            ("body.q10", b.q10),
            ("body.clearance", b.clearance),
            ("body.graze_rate", b.graze_rate),
            ("body.speed_crawl", b.speed_crawl),
            ("body.tan_tol", b.tan_tol),
            ("body.no2_tol", b.no2_tol),
            ("body.lifespan_days", b.lifespan_days),
            ("body.starve_days", b.starve_days),
            ("body.anoxia_hours", b.anoxia_hours),
            ("body.brood_size", b.brood_size),
            ("body.brood_days", b.brood_days),
        ] {
            above_zero(what, v)?;
        }
        for (what, v) in [
            ("body.reserve_max", b.reserve_max),
            ("body.o2_min", b.o2_min),
            ("body.harm_per_day", b.harm_per_day),
            ("body.heal_per_day", b.heal_per_day),
            ("body.feed_share", b.feed_share),
            ("body.temp_min", b.temp_min),
            ("body.temp_max", b.temp_max),
            ("body.sink_speed", b.sink_speed),
            ("body.speed_swim", b.speed_swim),
            ("body.shell_mol_per_c", b.shell_mol_per_c),
            ("body.bone_mol_per_c", b.bone_mol_per_c),
            ("body.carrion", b.carrion),
        ] {
            number(what, v)?;
        }
        // a swarm's rule jumps; a forager's network has no jump (a snail does not jump)
        if self.plan == AnimalPlan::Swarm {
            above_zero("body.jump_mm", b.jump_mm)?;
        } else {
            number("body.jump_mm", b.jump_mm)?;
        }
        share("body.assim", b.assim)?;
        share("body.brood_reserve", b.brood_reserve)?;
        if !b.stress_floor.is_finite() || b.stress_floor < 0.0 || b.stress_floor >= 1.0 {
            return Err(format!("body.stress_floor must be in [0, 1), is {}", b.stress_floor));
        }
        if !b.female_share.is_finite() || b.female_share <= 0.0 || b.female_share >= 1.0 {
            return Err(format!("body.female_share must be in (0, 1), is {}", b.female_share));
        }
        if b.temp_max <= b.temp_min {
            return Err("body.temp_max must be above body.temp_min".into());
        }
        if b.c_egg >= b.c_adult {
            return Err("body.c_egg must be below body.c_adult".into());
        }
        if b.brood_reserve > b.reserve_max {
            return Err("body.brood_reserve is above body.reserve_max".into());
        }
        if self.stages.is_empty() || self.stages.len() > u8::MAX as usize {
            return Err("an animal needs at least one stage (and at most 255)".into());
        }
        for (i, st) in self.stages.iter().enumerate() {
            if st.name.is_empty() {
                return Err(format!("stage {i} has no name"));
            }
            above_zero(&format!("stage {}.days", st.name), st.days)?;
            above_zero(&format!("stage {}.c_share", st.name), st.c_share)?;
            share(&format!("stage {}.c_share", st.name), st.c_share)?;
        }
        if !self.stages.last().is_some_and(|s| s.breeds) {
            return Err("the last stage must breed".into());
        }
        if self.rule.is_none() {
            return Err("an animal species needs a rule".into());
        }
        match (self.plan, &self.forager) {
            (AnimalPlan::Forager, None) => return Err("a forager species needs its [forager] table".into()),
            (AnimalPlan::Swarm, Some(_)) => return Err("only a forager species has a [forager] table".into()),
            (_, Some(f)) => {
                above_zero("forager.stocking_l_per_head", f.stocking_l_per_head)?;
                share("forager.rock_chance", f.rock_chance)?;
                if let Some(sp) = &f.spawn {
                    share("spawn.female_share", sp.female_share)?;
                    share("spawn.fert_efficiency", sp.fert_efficiency)?;
                    for (what, v) in [
                        ("spawn.c_sperm", sp.c_sperm),
                        ("spawn.sperm_hours", sp.sperm_hours),
                        ("spawn.egg_hours", sp.egg_hours),
                        ("spawn.d_jelly_um", sp.d_jelly_um),
                        ("spawn.sperm_speed", sp.sperm_speed),
                        ("spawn.larva_days", sp.larva_days),
                        ("spawn.larva_days_max", sp.larva_days_max),
                        ("spawn.settle_per_day", sp.settle_per_day),
                        ("spawn.larva_resp_mult", sp.larva_resp_mult),
                    ] {
                        above_zero(what, v)?;
                    }
                    number("spawn.larva_mort_per_day", sp.larva_mort_per_day)?;
                    if sp.female_share <= 0.0 || sp.female_share >= 1.0 {
                        return Err(format!("spawn.female_share must be between 0 and 1, is {}", sp.female_share));
                    }
                    if sp.larva_days_max <= sp.larva_days {
                        return Err("spawn.larva_days_max must be above spawn.larva_days".into());
                    }
                }
            }
            _ => {}
        }
        match (&self.crab, self.rule == Some(Rule::Crab)) {
            (None, true) => return Err("a species on the rule Crab needs its [crab] table".into()),
            (Some(_), false) => return Err("only a species on the rule Crab has a [crab] table".into()),
            (Some(c), true) => {
                if self.plan != AnimalPlan::Forager {
                    return Err("the rule Crab is a forager's".into());
                }
                for (what, v) in [
                    ("crab.option_max_s", c.option_max_s),
                    ("crab.strike_reach_fine", f64::from(c.strike_reach_fine)),
                    ("crab.nip_c", c.nip_c),
                    ("crab.active_resp_mult", c.active_resp_mult),
                    ("crab.moult_days_adult", c.moult_days_adult),
                    ("crab.soft_days", c.soft_days),
                    ("crab.mate_scent_fine", f64::from(c.mate_scent_fine)),
                    ("crab.seed.temperature", f64::from(c.seed.temperature)),
                ] {
                    above_zero(what, v)?;
                }
                for (what, v) in [
                    ("crab.strike_per_s", c.strike_per_s),
                    ("crab.pool_take_per_day", c.pool_take_per_day),
                    ("crab.crack_per_s", c.crack_per_s),
                    ("crab.bite_delay_s", c.bite_delay_s.0),
                    ("crab.seed.w_harm", f64::from(c.seed.w_harm)),
                    ("crab.seed.w_stress", f64::from(c.seed.w_stress)),
                    ("crab.seed.w_mate", f64::from(c.seed.w_mate)),
                ] {
                    number(what, v)?;
                }
                for (what, v) in [
                    ("crab.seed.lr_policy", c.seed.lr_policy),
                    ("crab.seed.lr_value", c.seed.lr_value),
                    ("crab.seed.discount_per_day", c.seed.discount_per_day),
                    ("crab.seed.trace_decay", c.seed.trace_decay),
                ] {
                    share(what, f64::from(v))?;
                }
                share("crab.moult_organic", c.moult_organic)?;
                share("crab.moult_reclaim", c.moult_reclaim)?;
                if !c.moult_growth.is_finite() || c.moult_growth <= 1.0 {
                    return Err(format!("crab.moult_growth must be above 1, is {}", c.moult_growth));
                }
                if self.larva.is_none() {
                    return Err("a species on the rule Crab needs its [larva] table".into());
                }
                if !c.bite_delay_s.1.is_finite() || c.bite_delay_s.1 < c.bite_delay_s.0 {
                    return Err("crab.bite_delay_s must be the least and the most seconds, in that order".into());
                }
            }
            (None, false) => {}
        }
        match (&self.gramma, self.rule == Some(Rule::Gramma)) {
            (None, true) => return Err("a species on the rule Gramma needs its [gramma] table".into()),
            (Some(_), false) => return Err("only a species on the rule Gramma has a [gramma] table".into()),
            (Some(g), true) => {
                if self.plan != AnimalPlan::Forager {
                    return Err("the rule Gramma is a forager's".into());
                }
                for (what, v) in [
                    ("gramma.c_bought", g.c_bought),
                    ("gramma.option_max_s", g.option_max_s),
                    ("gramma.sight_fine", f64::from(g.sight_fine)),
                    ("gramma.strike_reach_fine", f64::from(g.strike_reach_fine)),
                    ("gramma.prey_sight_fine", f64::from(g.prey_sight_fine)),
                    ("gramma.startled_s", g.startled_s),
                    ("gramma.dart", g.dart),
                    ("gramma.bites_per_s", g.bites_per_s),
                    ("gramma.gut_share", g.gut_share),
                    ("gramma.gut_hours", g.gut_hours),
                    ("gramma.larva_m3_s", g.larva_m3_s),
                    ("gramma.hover_fine", f64::from(g.hover_fine)),
                    ("gramma.active_resp_mult", g.active_resp_mult),
                    ("gramma.seed.temperature", f64::from(g.seed.temperature)),
                ] {
                    above_zero(what, v)?;
                }
                if g.catch.len() != self.eats_animals.len() {
                    return Err("gramma.catch needs one chance for each [[prey]]".into());
                }
                for v in &g.catch {
                    share("gramma.catch", *v)?;
                }
                for (what, v) in [
                    ("gramma.seed.lr_policy", g.seed.lr_policy),
                    ("gramma.seed.lr_value", g.seed.lr_value),
                    ("gramma.seed.discount_per_day", g.seed.discount_per_day),
                    ("gramma.seed.trace_decay", g.seed.trace_decay),
                ] {
                    share(what, f64::from(v))?;
                }
                for (what, v) in [("gramma.seed.w_harm", g.seed.w_harm), ("gramma.seed.w_stress", g.seed.w_stress)] {
                    number(what, f64::from(v))?;
                }
            }
            (None, false) => {}
        }
        if let Some(d) = &self.fighter {
            if self.gramma.is_none() {
                return Err("only a species on the rule Gramma has a [fighter] table".into());
            }
            for (what, v) in d.numbers() {
                above_zero(what, v)?;
            }
            for (what, v) in &d.numbers()[2..6] {
                share(what, *v)?;
            }
            for (what, v) in &d.numbers()[11..] {
                share(what, *v)?;
            }
        }
        match (&self.berghia, self.rule == Some(Rule::Berghia)) {
            (None, true) => return Err("a species on the rule Berghia needs its [berghia] table".into()),
            (Some(_), false) => return Err("only a species on the rule Berghia has a [berghia] table".into()),
            (Some(g), true) => {
                if self.plan != AnimalPlan::Forager {
                    return Err("the rule Berghia is a forager's".into());
                }
                for (what, v) in [
                    ("berghia.c_bought", g.c_bought),
                    ("berghia.option_max_s", g.option_max_s),
                    ("berghia.smell_fine", f64::from(g.smell_fine)),
                    ("berghia.bite_per_h", g.bite_per_h),
                    ("berghia.gut_share", g.gut_share),
                    ("berghia.gut_hours", g.gut_hours),
                    ("berghia.flinch_harm", g.flinch_harm),
                    ("berghia.pain_s", g.pain_s),
                    ("berghia.store_c", g.store_c),
                    ("berghia.store_days", g.store_days),
                    ("berghia.mate_c", g.mate_c),
                    ("berghia.lay_c", g.lay_c),
                    ("berghia.spiral_rest_days", g.spiral_rest_days),
                    ("berghia.first_eggs", g.first_eggs),
                    ("berghia.partner_fine", f64::from(g.partner_fine)),
                    ("berghia.young_speed", g.young_speed),
                    ("berghia.young_turn_m", g.young_turn_m),
                    ("berghia.settle_near_fine", f64::from(g.settle_near_fine)),
                    ("berghia.young_resp_mult", g.young_resp_mult),
                    ("berghia.young_starve_days", g.young_starve_days),
                    ("berghia.own_c", g.own_c),
                    ("berghia.active_resp_mult", g.active_resp_mult),
                    ("berghia.seed.temperature", f64::from(g.seed.temperature)),
                ] {
                    above_zero(what, v)?;
                }
                for (what, v) in [
                    ("berghia.stings_per_h", g.stings_per_h),
                    ("berghia.sting_pain", g.sting_pain),
                    ("berghia.light_dislike", g.light_dislike),
                    ("berghia.crab_pain", g.crab_pain),
                    ("berghia.lay_from_days", g.lay_from_days),
                    ("berghia.remate_days", g.remate_days),
                    ("berghia.first_meal_days", g.first_meal_days),
                    ("berghia.seed.w_mate", f64::from(g.seed.w_mate)),
                    ("berghia.seed.w_harm", f64::from(g.seed.w_harm)),
                    ("berghia.seed.w_stress", f64::from(g.seed.w_stress)),
                ] {
                    number(what, v)?;
                }
                for (what, v) in [
                    ("berghia.sting_closed", g.sting_closed),
                    ("berghia.sting_injury", g.sting_injury),
                    ("berghia.hatch_crawling", g.hatch_crawling),
                    ("berghia.settle_alone", g.settle_alone),
                    ("berghia.discharge", g.discharge),
                    ("berghia.seed.lr_policy", f64::from(g.seed.lr_policy)),
                    ("berghia.seed.lr_value", f64::from(g.seed.lr_value)),
                    ("berghia.seed.discount_per_day", f64::from(g.seed.discount_per_day)),
                    ("berghia.seed.trace_decay", f64::from(g.seed.trace_decay)),
                ] {
                    share(what, v)?;
                }
            }
            (None, false) => {}
        }
        if self.berghia.is_some() && self.larva.is_none() {
            return Err("a species on the rule Berghia needs its [larva] table".into());
        }
        if let Some(l) = &self.larva {
            if self.crab.is_none() && self.berghia.is_none() {
                return Err("only a species on the rule Crab or Berghia has a [larva] table".into());
            }
            for (what, v) in [("larva.days", l.days), ("larva.settle_per_day", l.settle_per_day), ("larva.resp_mult", l.resp_mult)] {
                above_zero(what, v)?;
            }
            number("larva.mort_per_day", l.mort_per_day)?;
            if !l.days_max.is_finite() || l.days_max <= l.days {
                return Err("larva.days_max must be above larva.days".into());
            }
            if let Some(f) = &l.feeding {
                for (what, v) in [
                    ("larva.feeding.clearance_m3_s", f.clearance_m3_s),
                    ("larva.feeding.ration_per_day", f.ration_per_day),
                    ("larva.feeding.settle_c", f.settle_c),
                ] {
                    above_zero(what, v)?;
                }
            }
        }
        if let Some(p) = &self.pool {
            if self.plan != AnimalPlan::Swarm {
                return Err("only a swarm species has a [pool] table".into());
            }
            for (what, v) in [
                ("pool.emerge_per_day", p.emerge_per_day),
                ("pool.hide_per_day", p.hide_per_day),
                ("pool.night_emerge", p.night_emerge),
                ("pool.diffuse_per_day", p.diffuse_per_day),
            ] {
                above_zero(what, v)?;
            }
            // (beyond 1 the bounds of `HIDING_RANGE` would cut off many)
            share("pool.first_spread", p.first_spread)?;
        }
        self.validate_dials()?;
        if self.diet.foods.is_empty() {
            return Err("diet: an animal needs at least one food".into());
        }
        for (food, w) in &self.diet.foods {
            share(&format!("diet: the weight of {food:?}"), *w)?;
        }
        Ok(())
    }
}

impl AnimalDef {
    /// The dials: the rule's names in its order, each `0 <= min <= start <= max` with a start
    /// above 0 (mutation multiplies, so a dial at 0 would never move; a gain whose range
    /// reaches 0, as the polyp's `hunger_move`, may still mutate down toward it).
    fn validate_dials(&self) -> Result<(), String> {
        let names = self.rule.map_or(&[][..], |r| r.dial_names());
        if self.dials.len() != names.len() || self.dials.iter().zip(names).any(|(d, n)| d.name != *n) {
            return Err(format!("the dials must be, in this order: {}", names.join(", ")));
        }
        for d in &self.dials {
            let ok = [d.start, d.min, d.max].iter().all(|v| v.is_finite())
                && d.min >= 0.0
                && d.start > 0.0
                && d.min <= d.start
                && d.start <= d.max;
            if !ok {
                return Err(format!(
                    "dial {}: needs 0 <= min <= start <= max and start above 0, has {} <= {} <= {}",
                    d.name, d.min, d.start, d.max
                ));
            }
        }
        Ok(())
    }

    /// `validate` for a polyp species: the rule `Aiptasia` and its dials, a tissue named, and
    /// none of what a polyp does not have (a body of its own, stages, food, a forager's or a
    /// swarm's tables).
    fn validate_polyp(&self) -> Result<(), String> {
        if self.rule != Some(Rule::Aiptasia) {
            return Err("a polyp species runs on the rule Aiptasia".into());
        }
        if self.tissue.as_deref().is_none_or(str::is_empty) {
            return Err("a polyp species needs its tissue: the coral species of its colony".into());
        }
        if self.body != AnimalBody::none() || !self.stages.is_empty() || !self.diet.foods.is_empty() {
            return Err("a polyp has no body, stages or food of its own: its colony has".into());
        }
        if self.forager.is_some() || self.pool.is_some() || self.swarm_walks_glass || self.deposit {
            return Err("a polyp species has no [forager] or [pool] table and neither walks glass nor burrows".into());
        }
        if !self.eats_animals.is_empty() {
            return Err("a polyp's colony catches what it eats; the polyp names no animal".into());
        }
        self.validate_dials()
    }
}

/// Whether every animal a species of `defs` eats (`AnimalDef::eats_animals`) is a species of
/// `defs`, not itself; names the first that is not.
pub fn check_eaten(defs: &[AnimalDef]) -> Result<(), String> {
    for d in defs {
        for prey in &d.eats_animals {
            if prey == &d.name && d.crab_prey_stage(prey) != Some(Stage::Young) {
                return Err(format!("{} eats its own kind, grown ones too", d.name));
            }
            if !defs.iter().any(|o| &o.name == prey) {
                return Err(format!("{} eats {prey:?}, which is no animal species of the tank", d.name));
            }
        }
    }
    Ok(())
}

/// The animal species compiled into the program, with their sheets: the copepod Tisbe, the
/// trochus snail, the bristle worm Capitella, the amphipod Elasmopus, the glass anemone's
/// polyp Aiptasia, the rubble crab, the royal gramma and the nudibranch Berghia, in that order (the order `Animal::species` and `Polyp::species` count them;
/// a tank file stores those indices, so a new species comes last). A file that does not fit
/// stops the program here, named.
pub fn built_in_animals() -> Vec<AnimalDef> {
    let files: [(&str, &str); 8] = [
        (include_str!("../../animals/tisbe/species.toml"), include_str!("../../animals/tisbe/sheet.toml")),
        (include_str!("../../animals/trochus/species.toml"), include_str!("../../animals/trochus/sheet.toml")),
        (include_str!("../../animals/capitella/species.toml"), include_str!("../../animals/capitella/sheet.toml")),
        (include_str!("../../animals/elasmopus/species.toml"), include_str!("../../animals/elasmopus/sheet.toml")),
        (include_str!("../../animals/aiptasia/species.toml"), include_str!("../../animals/aiptasia/sheet.toml")),
        (include_str!("../../animals/crab/species.toml"), include_str!("../../animals/crab/sheet.toml")),
        (include_str!("../../animals/gramma/species.toml"), include_str!("../../animals/gramma/sheet.toml")),
        (include_str!("../../animals/berghia/species.toml"), include_str!("../../animals/berghia/sheet.toml")),
    ];
    let defs = files
        .iter()
        .map(|(text, sheet)| {
            let mut def = AnimalDef::from_toml(text).unwrap_or_else(|e| panic!("{e}"));
            def.sheet = Sheet::from_toml(sheet).unwrap_or_else(|e| panic!("{}: sheet.toml: {e}", def.name));
            def
        })
        .collect::<Vec<_>>();
    check_eaten(&defs).unwrap_or_else(|e| panic!("{e}"));
    defs
}

#[cfg(test)]
pub(crate) fn tisbe_of(represents: u32) -> AnimalDef {
    let text = include_str!("../../animals/tisbe/species.toml").replacen(
        "represents = { value = 1,",
        &format!("represents = {{ value = {represents},"),
        1,
    );
    let mut def = AnimalDef::from_toml(&text).unwrap();
    def.sheet = built_in_animals().remove(0).sheet;
    def
}

#[cfg(test)]
mod tests {
    use super::*;

    const TISBE: &str = include_str!("../../animals/tisbe/species.toml");

    #[test]
    fn every_rule_fits_its_dials_in_the_saved_dials() {
        for rule in [Rule::Tisbe, Rule::Trochus, Rule::Capitella, Rule::Amphipod, Rule::Aiptasia, Rule::Crab, Rule::Gramma, Rule::Berghia] {
            assert!(rule.dial_names().len() <= crate::behaviour::N_DIALS, "{rule:?}");
        }
        let mut d = built_in_animals()[0].clone();
        d.dials.push(d.dials[0].clone());
        assert!(d.validate().is_err(), "a seventh dial would be dropped on the way into an animal");
    }

    #[test]
    fn the_built_in_animals_keep_their_order() {
        let names: Vec<String> = built_in_animals().into_iter().map(|d| d.name).collect();
        assert_eq!(names, ["tisbe", "trochus", "capitella", "elasmopus", "aiptasia", "crab", "gramma", "berghia"]);
    }

    #[test]
    fn aiptasia_loads_as_a_polyp() {
        let a = built_in_animals().into_iter().find(|d| d.name == "aiptasia").unwrap();
        assert_eq!((a.plan, a.rule, a.represents), (AnimalPlan::Polyp, Some(Rule::Aiptasia), 1));
        assert_eq!(a.tissue.as_deref(), Some("exaiptasia_diaphana"));
        let names: Vec<&str> = a.dials.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["ext_lit", "ext_dark", "touch_ext", "move_per_h", "hunger_move", "tear_per_h"]);
        assert_eq!(names, Rule::Aiptasia.dial_names());
        // the sources' starts (docs/tasks/2026-12-13-aiptasia-sources.md, section 3.3)
        let starts: Vec<f32> = a.dials.iter().map(|d| d.start).collect();
        assert_eq!(starts, [0.95, 0.5, 0.05, 0.00363, 2.33, 0.0097]);
        // a polyp holds no matter of its own: its colony does
        assert_eq!(a.body, AnimalBody::none());
        assert!(a.stages.is_empty() && a.diet.foods.is_empty() && a.forager.is_none() && a.pool.is_none());
        assert!(!a.touches_anemones, "polyps do not close on polyps");
        assert!(!a.sheet.summary.is_empty());
        a.validate().unwrap();
        // its tissue is an anemone that names it back
        let tissue = crate::coral::species::built_in().into_iter().find(|d| d.name == "exaiptasia_diaphana").unwrap();
        assert_eq!(tissue.plan, crate::coral::BodyPlan::Anemone);
        assert_eq!(tissue.anemone.unwrap().polyp, "aiptasia");
    }

    #[test]
    fn a_polyp_file_has_no_body_stages_or_food_and_names_its_tissue() {
        const AIP: &str = include_str!("../../animals/aiptasia/species.toml");
        let troch = include_str!("../../animals/trochus/species.toml");
        let body = &troch[troch.find("[body]").unwrap()..troch.find("[forager]").unwrap()];
        for extra in [body, "[[stage]]\nname = \"x\"\n", "[[food]]\nfood = \"Particles\"\n"] {
            let e = AnimalDef::from_toml(&format!("{AIP}\n{extra}")).unwrap_err();
            assert!(e.contains("polyp"), "{e}");
        }
        let without: String = AIP.lines().filter(|l| !l.starts_with("tissue =")).map(|l| format!("{l}\n")).collect();
        let e = AnimalDef::from_toml(&without).unwrap_err();
        assert!(e.contains("tissue"), "{e}");
        let named = "plan = \"Forager\"\ntissue = { value = \"x\", unit = \"-\", source = \"s\" }";
        let e = AnimalDef::from_toml(&troch.replacen("plan = \"Forager\"", named, 1)).unwrap_err();
        assert!(e.contains("tissue"), "{e}");
    }

    #[test]
    fn larger_animals_touch_anemones_copepods_and_worms_do_not() {
        let touch: Vec<(String, bool)> = built_in_animals().into_iter().map(|d| (d.name, d.touches_anemones)).collect();
        let want = [("tisbe", false), ("trochus", true), ("capitella", false), ("elasmopus", true), ("aiptasia", false), ("crab", true), ("gramma", false), ("berghia", true)];
        assert_eq!(touch, want.map(|(n, t)| (n.to_string(), t)));
    }

    #[test]
    fn elasmopus_loads_and_validates() {
        let all = built_in_animals();
        let e = all.iter().find(|d| d.name == "elasmopus").unwrap();
        assert_eq!(e.latin, "Elasmopus pectenicrus");
        assert_eq!((e.plan, e.rule, e.represents, e.deposit), (AnimalPlan::Swarm, Some(Rule::Amphipod), 1, false));
        assert!(e.walks_glass());
        assert_eq!(e.pool.as_ref().unwrap().reach, Reach::Surface);
        // owner, 2026-12-11: about 1 % out at noon, 5 % at midnight (back within the hour by day)
        let p = e.pool.as_ref().unwrap();
        assert_eq!((p.emerge_per_day, p.hide_per_day, p.night_emerge), (0.169, 24.0, 1.22));
        let names: Vec<&str> = e.dials.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["night_light", "food_half", "turn_most", "light_shun", "swim_share", "swim_height"]);
        assert_eq!(names, Rule::Amphipod.dial_names());
        assert_eq!(e.body.broods_per_mating, 1);
        let b = &e.body;
        for (what, v) in [
            ("c_adult", b.c_adult),
            ("c_egg", b.c_egg),
            ("resp_25", b.resp_25),
            ("graze_rate", b.graze_rate),
            ("clearance", b.clearance),
            ("speed_crawl", b.speed_crawl),
            ("speed_swim", b.speed_swim),
            ("brood_size", b.brood_size),
            ("brood_days", b.brood_days),
        ] {
            assert!(v > 0.0, "{what} is {v}");
        }
        assert!(e.diet.foods.iter().any(|(f, _)| matches!(f, Food::Particles)));
        assert_eq!(all[0].body.broods_per_mating, crate::animal::breed::SPERMATOPHORE_BROODS);
    }

    #[test]
    fn tisbe_and_the_snail_walk_the_glass_and_the_worm_does_not() {
        let all = built_in_animals();
        let walks = |n: &str| all.iter().find(|d| d.name == n).unwrap().walks_glass();
        assert!(walks("tisbe") && walks("trochus") && !walks("capitella"));
    }

    #[test]
    fn a_forager_file_takes_the_glass_key_in_its_own_table_only() {
        let snail = include_str!("../../animals/trochus/species.toml");
        let e = AnimalDef::from_toml(&format!("walks_glass = true\n{snail}")).unwrap_err();
        assert!(e.contains("walks_glass"), "{e}");
    }

    #[test]
    fn tisbe_loads_and_validates() {
        let all = built_in_animals();
        let t = &all[0];
        assert_eq!(t.name, "tisbe");
        assert_eq!(t.plan, AnimalPlan::Swarm);
        assert_eq!(t.stages.len(), 2);
        assert_eq!((t.stages[0].name.as_str(), t.stages[0].breeds), ("young", false));
        assert_eq!((t.stages[1].name.as_str(), t.stages[1].breeds), ("adult", true));
        let b = &t.body;
        for (what, v) in [
            ("c_adult", b.c_adult),
            ("c_egg", b.c_egg),
            ("resp_25", b.resp_25),
            ("q10", b.q10),
            ("assim", b.assim),
            ("clearance", b.clearance),
            ("graze_rate", b.graze_rate),
            ("speed_swim", b.speed_swim),
            ("speed_crawl", b.speed_crawl),
            ("jump_mm", b.jump_mm),
            ("lifespan_days", b.lifespan_days),
            ("starve_days", b.starve_days),
            ("brood_size", b.brood_size),
            ("brood_days", b.brood_days),
        ] {
            assert!(v.is_finite() && v > 0.0, "{what} = {v}");
        }
        assert!(!t.diet.foods.is_empty());
        assert!(t.scent.iter().all(|s| s.is_finite()));
        assert!(!t.sheet.summary.is_empty());
        t.validate().unwrap();
    }

    #[test]
    fn a_number_without_source_is_refused() {
        let line = TISBE.lines().find(|l| l.starts_with("resp_25 = ")).unwrap();
        let start = line.find("source = \"").unwrap() + "source = \"".len();
        let end = start + line[start..].find('"').unwrap();
        let bare = TISBE.replace(line, &format!("{}{}", &line[..start], &line[end..]));
        let err = AnimalDef::from_toml(&bare).unwrap_err();
        assert!(err.contains("body.resp_25 has no source"), "{err}");
    }

    #[test]
    fn capitella_loads_and_validates() {
        let all = built_in_animals();
        let c = all.iter().find(|d| d.name == "capitella").expect("built in");
        assert_eq!((c.plan, c.represents, c.rule, c.deposit), (AnimalPlan::Swarm, 1, Some(Rule::Capitella), true));
        assert_eq!(c.latin, "Capitella sp.");
        assert_eq!(c.pool.as_ref().map(|p| p.reach), Some(Reach::Burrow));
        let names: Vec<&str> = c.dials.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, Rule::Capitella.dial_names());
        assert_eq!(names, ["night_light", "food_half", "turn_most", "light_shun", "breed_reserve"]);
        c.validate().unwrap();
        assert_eq!(c.body.speed_swim, 0.0, "it does not swim");
        assert!(c.body.sink_speed > 0.0);
        let graze = c.diet.foods.iter().find(|(f, _)| *f == Food::Strains { ability: Ability::Graze }).map(|(_, w)| *w);
        assert!(graze.is_some_and(|w| w >= 0.5), "it eats the grazer strains (the stand-in's place)");
        assert!(c.diet.foods.iter().any(|(f, w)| *f == Food::Particles && *w > 0.0));
        assert!(c.eats_animals.is_empty());
        assert!(!c.sheet.summary.is_empty());
    }

    #[test]
    fn trochus_loads_as_a_forager() {
        let all = built_in_animals();
        assert_eq!(all.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["tisbe", "trochus", "capitella", "elasmopus", "aiptasia", "crab", "gramma", "berghia"]);
        let t = &all[1];
        assert_eq!((t.plan, t.represents, t.rule), (AnimalPlan::Forager, 1, Some(Rule::Trochus)));
        assert_eq!(t.body.c_adult, 2.0e-3);
        assert_eq!(t.body.c_egg, 7.2e-9);
        assert_eq!(t.body.graze_rate, 2.8e-9);
        assert_eq!(t.body.clearance, 1.0e-12);
        assert_eq!(t.body.resp_25, 0.027);
        let names: Vec<&str> = t.dials.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, Rule::Trochus.dial_names());
        assert_eq!(names, ["food_half", "least_speed", "gradient_min", "cross_gain", "blocked_escape_steps", "day_speed"]);
        let want = [
            (0.5, 0.05, 5.0),
            (0.2, 0.05, 1.0),
            (0.05, 0.005, 0.5),
            (0.1, 0.01, 1.0),
            (12.0, 1.0, 120.0),
            (0.65, 0.1, 1.0),
        ];
        for (d, (start, min, max)) in t.dials.iter().zip(want) {
            assert_eq!((d.start, d.min, d.max), (start, min, max), "{}", d.name);
        }
        let f = t.forager.as_ref().unwrap();
        assert!(f.walks_glass && f.sold);
        assert!(f.stocking_l_per_head > 0.0 && (f.rock_chance - 1.0 / 3.0).abs() < 1e-9);
        assert!(t.body.speed_crawl > 0.0 && t.body.sink_speed > 0.0);
        assert!(t.diet.foods.iter().all(|(f, _)| !matches!(f, Food::KeeperFood)), "trochus grazes films only");
        assert_eq!(t.body.feed_share, 0.0);
        assert!(!t.sheet.summary.is_empty());
        t.validate().unwrap();
    }

    #[test]
    fn crab_file_reads() {
        let all = built_in_animals();
        let c = &all[5];
        assert_eq!((c.name.as_str(), c.plan, c.rule, c.represents), ("crab", AnimalPlan::Forager, Some(Rule::Crab), 1));
        assert!(c.touches_anemones && !c.coral_prey && c.dials.is_empty());
        assert_eq!(c.eats_animals, ["tisbe", "elasmopus", "capitella", "trochus", "crab", "berghia"]);
        assert!(c.forager.as_ref().unwrap().sold && !c.walks_glass());
        let k = c.crab.as_ref().unwrap();
        assert_eq!(k.bite_delay_s, (10.0, 30.0));
        assert_eq!((k.option_max_s, k.strike_reach_fine), (600.0, 4.0));
        assert_eq!((k.seed.lr_policy, k.seed.temperature, k.seed.w_harm), (0.01, 1.0, 5.0));
        assert!(!c.sheet.summary.is_empty());
        c.validate().unwrap();
    }

    #[test]
    fn crab_file_has_a_life_cycle() {
        let c = built_in_animals().remove(5);
        let k = c.crab.as_ref().unwrap();
        assert_eq!((k.moult_days_adult, k.moult_growth, k.soft_days), (60.0, 1.64, 1.5));
        assert_eq!((k.moult_organic, k.moult_reclaim, k.mate_scent_fine), (0.05, 0.5, 100.0));
        assert_eq!(c.body.broods_per_mating, 2);
        let z = c.larva().unwrap();
        assert_eq!((z.days, z.days_max, z.settle_per_day, z.mort_per_day, z.resp_mult), (15.0, 30.0, 0.5, 0.1, 11.0));
        assert_eq!(z.feeding, Some(LarvaFeeding { clearance_m3_s: 2.3e-10, ration_per_day: 1.0, settle_c: 1.2e-6 }));
        // the trochus's larvae live on their yolk, by its [spawn] table
        let t = built_in_animals().remove(1);
        let sp = t.forager.as_ref().unwrap().spawn.clone().unwrap();
        let l = t.larva().unwrap();
        assert_eq!((l.days, l.days_max, l.settle_per_day, l.mort_per_day, l.resp_mult), (sp.larva_days, sp.larva_days_max, sp.settle_per_day, sp.larva_mort_per_day, sp.larva_resp_mult));
        assert_eq!(l.feeding, None);
        assert!(built_in_animals()[0].larva().is_none());
    }

    #[test]
    fn a_crab_s_larva_numbers_are_checked() {
        let bad = |edit: &dyn Fn(&mut LarvaDef)| {
            let mut d = built_in_animals().remove(5);
            edit(d.larva.as_mut().unwrap());
            d.validate().unwrap_err()
        };
        assert!(bad(&|l| l.days_max = 15.0).contains("larva.days_max"));
        assert!(bad(&|l| l.resp_mult = f64::NAN).contains("larva.resp_mult"));
        assert!(bad(&|l| l.feeding.as_mut().unwrap().settle_c = 0.0).contains("settle_c"));
        let mut d = built_in_animals().remove(5);
        d.crab.as_mut().unwrap().moult_growth = 1.0;
        assert!(d.validate().unwrap_err().contains("moult_growth"));
    }

    #[test]
    fn crab_eats_only_young_trochus() {
        let c = &built_in_animals()[5];
        assert_eq!(c.crab_prey_stage("trochus"), Some(Stage::Young));
        assert_eq!(c.crab_prey_stage("tisbe"), None);
        assert!(c.eats("trochus", Stage::Young as u8) && !c.eats("trochus", Stage::Adult as u8));
        assert!(c.eats("tisbe", Stage::Adult as u8) && c.eats("tisbe", Stage::Young as u8));
        assert!(!c.eats("aiptasia", Stage::Young as u8));
    }

    #[test]
    fn only_a_crab_has_a_crab_section_and_it_must() {
        let all = built_in_animals();
        assert!(all[1].crab.is_none(), "the trochus has none");
        let mut c = all[5].clone();
        c.crab = None;
        assert!(c.validate().unwrap_err().contains("[crab]"));
        let mut t = all[1].clone();
        t.crab = all[5].crab.clone();
        assert!(t.validate().unwrap_err().contains("[crab]"));
    }

    #[test]
    fn a_crab_s_numbers_are_checked() {
        let good = built_in_animals().remove(5);
        let broken = |edit: &dyn Fn(&mut CrabDef)| {
            let mut d = good.clone();
            edit(d.crab.as_mut().unwrap());
            d.validate().unwrap_err()
        };
        assert!(broken(&|c| c.option_max_s = 0.0).contains("option_max_s"));
        assert!(broken(&|c| c.bite_delay_s = (30.0, 10.0)).contains("bite_delay_s"));
        assert!(broken(&|c| c.nip_c = f64::NAN).contains("nip_c"));
        assert!(broken(&|c| c.seed.temperature = 0.0).contains("temperature"));
        assert!(broken(&|c| c.seed.discount_per_day = 1.5).contains("discount_per_day"));
    }

    #[test]
    fn plans_refuse_each_others_parts() {
        let troch = include_str!("../../animals/trochus/species.toml");
        let without_rule = troch.replacen("rule = \"Trochus\"\n", "", 1);
        let e = AnimalDef::from_toml(&without_rule).unwrap_err();
        assert!(e.contains("needs a rule"), "{e}");
        let wrong_dials = troch.replacen("name = \"food_half\"", "name = \"wrong\"", 1);
        let e = AnimalDef::from_toml(&wrong_dials).unwrap_err();
        assert!(e.contains("dials"), "{e}");
        let e = AnimalDef::from_toml(&format!("{TISBE}\n[forager]\nwalks_glass = true\nsold = true\n")).unwrap_err();
        assert!(e.contains("forager"), "{e}");
        assert_eq!(built_in_animals()[0].body.sink_speed, 0.0);
    }

    #[test]
    fn a_species_may_name_the_animals_it_eats() {
        let defs = built_in_animals();
        assert!(defs[..5].iter().all(|d| d.eats_animals.is_empty()), "only the crab eats animals");
        check_eaten(&defs).unwrap();
        let mut more = defs.clone();
        more[1].eats_animals = vec!["tisbe".into()];
        check_eaten(&more).unwrap();
        more[1].eats_animals = vec!["nobody".into()];
        assert!(check_eaten(&more).unwrap_err().contains("nobody"));
        let mut more = defs.clone();
        more[5].prey_stage.retain(|(n, _)| n != "crab");
        assert!(check_eaten(&more).unwrap_err().contains("own kind"), "only its young");
        let text = include_str!("../../animals/trochus/species.toml").replace("plan = \"Forager\"", "plan = \"Forager\"\neats_animals = [\"tisbe\"]");
        assert_eq!(AnimalDef::from_toml(&text).unwrap().eats_animals, ["tisbe"]);
    }

    #[test]
    fn a_forager_s_numbers_are_checked() {
        let good = built_in_animals().remove(1);
        let broken = |edit: &dyn Fn(&mut ForagerDef)| {
            let mut d = good.clone();
            edit(d.forager.as_mut().unwrap());
            d.validate().unwrap_err()
        };
        assert!(broken(&|f| f.stocking_l_per_head = 0.0).contains("stocking_l_per_head"));
        assert!(broken(&|f| f.rock_chance = 1.5).contains("rock_chance"));
        let mut d = good.clone();
        d.forager = None;
        assert!(d.validate().unwrap_err().contains("forager"));
        let mut d = good.clone();
        d.body.sink_speed = f64::NAN;
        assert!(d.validate().unwrap_err().contains("sink_speed"));
        // a forager does not jump: 0 is allowed, a negative jump is not
        assert_eq!(good.body.jump_mm, 0.0);
        let mut d = good.clone();
        d.body.jump_mm = -1.0;
        assert!(d.validate().unwrap_err().contains("jump_mm"));
    }

    #[test]
    fn the_trochus_spawns_by_its_file() {
        let t = built_in_animals().remove(1);
        let s = t.forager.as_ref().unwrap().spawn.as_ref().expect("trochus spawns");
        assert_eq!((s.female_share, s.larva_days), (0.5, 3.5));
        let beta = std::f64::consts::PI * 115e-6_f64.powi(2) * 1e-4 * 0.1;
        assert!((s.beta_m3_s() - beta).abs() <= 1e-9 * beta, "{} against {beta}", s.beta_m3_s());
        assert!(s.larva_days_max > s.larva_days && s.c_sperm > 0.0);
    }

    #[test]
    fn a_spawn_table_needs_sources() {
        let troch = include_str!("../../animals/trochus/species.toml");
        let line = troch.lines().find(|l| l.starts_with("egg_hours = ")).unwrap();
        let start = line.find("source = \"").unwrap() + "source = \"".len();
        let end = start + line[start..].find('"').unwrap();
        let bare = troch.replace(line, &format!("{}{}", &line[..start], &line[end..]));
        let err = AnimalDef::from_toml(&bare).unwrap_err();
        assert!(err.contains("spawn.egg_hours has no source"), "{err}");
    }

    #[test]
    fn spawn_only_for_foragers() {
        let troch = include_str!("../../animals/trochus/species.toml");
        let at = troch.find("[spawn]").unwrap();
        let table: String = troch[at..].lines().take_while(|l| !l.starts_with("[[")).collect::<Vec<_>>().join("\n");
        let e = AnimalDef::from_toml(&format!("{TISBE}\n{table}\n")).unwrap_err();
        assert!(e.contains("spawn"), "{e}");
    }

    #[test]
    fn tisbe_has_pools_and_stands_for_one() {
        let d = AnimalDef::from_toml(TISBE).unwrap();
        assert_eq!(d.represents, 1);
        let p = d.pool.as_ref().expect("tisbe hides in pools");
        assert_eq!(p.emerge_per_day, 0.169);
        assert_eq!(p.hide_per_day, 29.0);
        assert_eq!(p.night_emerge, 1.22);
        assert_eq!(p.diffuse_per_day, 300.0);
    }

    #[test]
    fn a_pool_table_only_for_swarm_species() {
        let troch = include_str!("../../animals/trochus/species.toml");
        let at = TISBE.find("[pool]").unwrap();
        let table: String = TISBE[at..].lines().take_while(|l| !l.starts_with("[")  || l.starts_with("[pool]")).collect::<Vec<_>>().join("\n");
        let e = AnimalDef::from_toml(&format!("{troch}\n{table}\n")).unwrap_err();
        assert!(e.contains("pool"), "{e}");
    }

    #[test]
    fn pool_numbers_need_sources() {
        let line = TISBE.lines().find(|l| l.starts_with("hide_per_day = ")).unwrap();
        let start = line.find("source = \"").unwrap() + "source = \"".len();
        let end = start + line[start..].find('"').unwrap();
        let bare = TISBE.replace(line, &format!("{}{}", &line[..start], &line[end..]));
        let err = AnimalDef::from_toml(&bare).unwrap_err();
        assert!(err.contains("pool.hide_per_day has no source"), "{err}");
    }

    #[test]
    fn scaled_equals_per_representative() {
        let b = &AnimalDef::from_toml(TISBE).unwrap().body;
        assert_eq!(b.scaled(10.0), b.per_representative(10));
    }

    #[test]
    fn larva_days_max_must_exceed_larva_days() {
        let mut d = built_in_animals().remove(1);
        let s = d.forager.as_mut().unwrap().spawn.as_mut().unwrap();
        s.larva_days_max = s.larva_days;
        assert!(d.validate().unwrap_err().contains("larva_days_max"));
        let mut d = built_in_animals().remove(1);
        d.forager.as_mut().unwrap().spawn.as_mut().unwrap().female_share = 1.5;
        assert!(d.validate().unwrap_err().contains("female_share"));
    }

    #[test]
    fn validate_names_what_is_wrong() {
        let good = built_in_animals().remove(0);
        let broken = |edit: &dyn Fn(&mut AnimalDef)| {
            let mut d = good.clone();
            edit(&mut d);
            d.validate().unwrap_err()
        };
        assert!(broken(&|d| d.body.assim = 1.5).contains("body.assim"));
        assert!(broken(&|d| d.body.c_adult = 0.0).contains("body.c_adult"));
        assert!(broken(&|d| d.body.q10 = f64::NAN).contains("body.q10"));
        assert!(broken(&|d| d.stages.clear()).contains("stage"));
        assert!(broken(&|d| d.diet.foods[0].1 = 2.0).contains("diet"));
        assert!(broken(&|d| d.body.temp_max = d.body.temp_min - 1.0).contains("temp"));
        assert!(broken(&|d| d.body.jump_mm = 0.0).contains("body.jump_mm"));
    }

    #[test]
    fn a_tisbe_of_ten_has_its_body_scaled() {
        use crate::animal::rule::Rule;
        assert_eq!(built_in_animals()[0].represents, 1, "one simulated copepod is one real one");
        let t = &tisbe_of(10);
        assert_eq!((t.represents, t.rule), (10, Some(Rule::Tisbe)));
        let names: Vec<&str> = t.dials.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, Rule::Tisbe.dial_names());
        let want = [
            (0.05, 0.005, 0.5),
            (9.2e-3, 9.2e-4, 9.2e-2),
            (std::f32::consts::FRAC_PI_2, 0.2, std::f32::consts::PI),
            (0.3, 0.05, 1.0),
            (0.15, 0.05, 1.0),
            (0.55, 0.55, 0.65),
        ];
        for (d, (start, min, max)) in t.dials.iter().zip(want) {
            assert_eq!((d.start, d.min, d.max), (start, min, max), "{}", d.name);
        }
        assert_eq!(
            t.dials[5].start as f64, t.body.brood_reserve as f32 as f64,
            "breeding starts at the body's own check"
        );
        assert_eq!(t.body.jump_mm, 8.0, "a jump is the same for one head and for ten");
        let one = tisbe_of(1);
        let (b, h) = (&t.body, &one.body);
        for (what, ten, head) in [
            ("c_adult", b.c_adult, h.c_adult),
            ("c_egg", b.c_egg, h.c_egg),
            ("graze_rate", b.graze_rate, h.graze_rate),
            ("clearance", b.clearance, h.clearance),
        ] {
            assert!((ten - 10.0 * head).abs() <= 1e-12 * ten, "{what}: {ten} against {head}");
        }
        let unscaled =
            |b: &AnimalBody| AnimalBody { c_adult: 0.0, c_egg: 0.0, graze_rate: 0.0, clearance: 0.0, ..b.clone() };
        assert_eq!(unscaled(b), unscaled(h), "every other body number as the file has it");
    }

    #[test]
    fn representation_and_dials_are_checked() {
        let refused = |from: &str, to: &str| {
            let text = TISBE.replacen(from, to, 1);
            assert_ne!(text, TISBE, "{from}");
            AnimalDef::from_toml(&text).unwrap_err()
        };
        assert!(refused("represents = { value = 1,", "represents = { value = 0,").contains("represents"));
        let e = refused("name = \"food_half\"", "name = \"turn_most\"");
        assert!(e.contains("dial"), "{e}");
        let e = refused("start = { value = 0.3,", "start = { value = 2.0,");
        assert!(e.contains("rise_speed"), "{e}");
        let good = built_in_animals().remove(0);
        let mut d = good.clone();
        d.dials[0].min = 1.0;
        assert!(d.validate().unwrap_err().contains("night_light"));
        let mut d = good.clone();
        d.dials.pop();
        assert!(d.validate().unwrap_err().contains("dial"));
    }
}
