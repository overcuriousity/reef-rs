//! What a coral species is: its body plan, its colour forms and every number of its body.
//! A species is a file (`species/<name>/species.toml`); the two built-in ones are compiled in.

use serde::{Deserialize, Serialize};

use crate::behaviour::DialDef;
use crate::coral::rule::CoralRule;
use crate::coral::sheet::{self, Sheet};
use crate::net::Net;
use crate::params::strip_annotations;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyPlan {
    /// A stony coral that lays down a branching skeleton, with tissue where it meets water.
    StonyBranching,
    /// A soft coral of stalks with a crown of polyps on each.
    SoftStalked,
    /// A stony coral that lays down thin plates: its tips grow as a branching coral's do, but
    /// level out to the side (`Stony::level_deg`), so a fork makes a tier above and one below.
    StonyPlating,
    /// A sea anemone: one polyp of a foot on the rock, a column and a crown of tentacles
    /// (`SpeciesDef::anemone`, `coral::anemone`). Its colony is the tissue half of an animal,
    /// the polyp, which decides for it; it lays down no skeleton.
    Anemone,
}

impl BodyPlan {
    /// Whether the plan lays down a skeleton (`SpeciesDef::stony`).
    pub fn is_stony(self) -> bool {
        matches!(self, BodyPlan::StonyBranching | BodyPlan::StonyPlating)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesDef {
    pub name: String,
    pub latin: String,
    pub origin: String,
    pub plan: BodyPlan,
    pub rule: CoralRule,
    /// The rule's dials; none for an anemone, whose dials are its polyp's.
    #[serde(default, rename = "dial")]
    pub dials: Vec<DialDef>,
    #[serde(rename = "form")]
    pub forms: Vec<ColourForm>,
    pub body: Body,
    #[serde(default)]
    pub stony: Option<Stony>,
    #[serde(default)]
    pub soft: Option<Soft>,
    #[serde(default)]
    pub anemone: Option<Anemone>,
    /// Starter networks from the hatchery, best first. A species file never holds them: the
    /// built-in species get theirs from `species/<name>/stock.bin` (`read_stock`), and a
    /// world file carries the stock it was stocked from.
    #[serde(default)]
    pub stock: Vec<Net>,
    /// What a keeper reads about the species (`species/<name>/sheet.toml`). The program's own
    /// text: never in a species file nor saved with a tank; a tank's species of a known name
    /// get the program's sheet when the tank is read (`World::from_bytes`).
    #[serde(skip)]
    pub sheet: Sheet,
    /// What the species smells of to an animal that can tell corals apart (the crab). In the
    /// species file, but not saved with a tank: refilled by name when one is read
    /// (`Corals::refresh_scents`).
    #[serde(skip)]
    pub scent: [f32; CORAL_SCENT_LEN],
}

/// The length of a coral species' scent.
pub const CORAL_SCENT_LEN: usize = 3;

/// The scent of the program's coral species `name`; none (zeros) for a name it does not know.
pub fn built_in_scent(name: &str) -> [f32; CORAL_SCENT_LEN] {
    static SCENTS: std::sync::OnceLock<Vec<(String, [f32; CORAL_SCENT_LEN])>> = std::sync::OnceLock::new();
    let all = SCENTS.get_or_init(|| built_in().into_iter().map(|d| (d.name, d.scent)).collect());
    all.iter().find(|(n, _)| n == name).map_or([0.0; CORAL_SCENT_LEN], |(_, s)| *s)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourForm {
    pub name: String,
    #[serde(default, rename = "pigment")]
    pub pigments: Vec<HostPigment>,
}

/// A pigment of the host's tissue. It takes light around `absorb_nm` and, if `quantum_yield`
/// is above 0, gives that share of the photons back around `emit_nm`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostPigment {
    pub absorb_nm: f64,
    pub absorb_width_nm: f64,
    pub emit_nm: f64,
    pub emit_width_nm: f64,
    pub quantum_yield: f64,
    /// Absorption at the peak, m² per mol host carbon.
    pub peak_m2_per_mol_c: f64,
}

/// The numbers every coral's body runs on. Units and sources are in the species file.
fn default_coral_temp_min() -> f64 {
    18.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub host_c_m2: f64,
    pub sym_c_m2: f64,
    pub sym_c_m2_max: f64,
    pub area_factor: f64,
    pub depth_min_m: f64,
    pub ext_floor: f64,
    pub extend_s: f64,
    pub retract_s: f64,
    pub ext_cost: f64,
    pub pmax: f64,
    pub o2_excess_max: f64,
    pub maint_sym: f64,
    pub sym_growth_max: f64,
    pub ros_k: f64,
    pub repair: f64,
    pub bleach_at: f64,
    pub bleach_rate: f64,
    #[serde(default = "default_coral_temp_min")]
    pub temp_min: f64,
    pub temp_max: f64,
    pub heat_k: f64,
    pub expel_max: f64,
    pub maint_host: f64,
    pub clearance: f64,
    pub assim: f64,
    pub feed_cost: f64,
    pub mucus_max: f64,
    pub reserve_start: f64,
    pub reserve_keep: f64,
    pub cost_tissue_kj: f64,
    pub starve_rate: f64,
    pub dead_below: f64,
    pub reach_cells: f64,
    /// Share of a victim patch's tissue lost per day to one attacking patch at full attack.
    pub attack_rate: f64,
    /// What attacking costs a patch with a victim in reach, mol C per m² per s at full attack.
    pub attack_cost: f64,
    /// Share of a patch's symbionts lost per day, whatever the conditions.
    pub sym_loss: f64,
    /// The most reserve a colony holds, mol C per mol C of its tissue (host and symbionts).
    /// What comes in beyond it leaves as dissolved organic carbon.
    pub reserve_max: f64,
    /// The symbionts a patch always keeps, as a share of `sym_c_m2`: bleaching, expelling and
    /// the daily loss do not take a patch below it, so a bleached patch can recover.
    pub sym_remnant: f64,
    /// How fast the tissue takes up the water's labile dissolved organic matter, as the speed
    /// of a piston through the water at the tissue, m per day; 0 for a coral that takes none.
    pub dom_uptake_m_per_day: f64,
    /// How many times the reach of molecular diffusion through the boundary layer the
    /// tissue's uptake of phosphate has.
    pub po4_reach: f64,
    /// The water the polyps clear of copepods that touch them, m³ per m² of tissue per s at
    /// full extension (`body::catch_hazard`); 0, or absent from the file, for a coral that
    /// catches none.
    #[serde(default)]
    pub catch_copepods: f64,
}

fn default_brood_cooldown_days() -> f64 {
    29.5
}

/// What a stony coral has besides: calcification and the shape of its branches. Lengths in
/// cells are fine cells of 3 mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stony {
    pub calc_k: f64,
    pub calc_n: f64,
    pub calc_dark: f64,
    pub calc_light_half: f64,
    pub cost_calc_kj: f64,
    pub skel_density: f64,
    pub skel_fill: f64,
    pub branch_radius_cells: f64,
    pub fork_every_cells: f64,
    pub fork_half_angle_deg: f64,
    pub phototropism_deg: f64,
    /// How many times the light passes the symbionts: the skeleton under the tissue
    /// scatters it back.
    pub light_gain: f64,
    /// The cells a colony must have before it broods larvae.
    pub mature_cells: f64,
    /// Minimum days between brooding releases (~1 lunar month for P. damicornis).
    #[serde(default = "default_brood_cooldown_days")]
    pub brood_cooldown_days: f64,
    /// How far a tip turns, degrees per cell, towards its plate's angle (`plate_rise_deg` above
    /// the horizontal, on the side the tip points to). 0 for a branching coral, which does not
    /// level out.
    #[serde(default)]
    pub level_deg: f64,
    /// How far above the horizontal a plate points, degrees.
    #[serde(default)]
    pub plate_rise_deg: f64,
}

/// What a stalked soft coral has besides. Lengths in cells are fine cells of 3 mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Soft {
    pub c_per_m3: f64,
    pub stalk_width_cells: f64,
    pub stalk_max_cells: f64,
    pub polyps_max: f64,
    pub polyp_area_m2: f64,
    pub grow_margin: f64,
    pub shrink_at: f64,
    pub spread_cells: f64,
    pub pulse_gain: f64,
    pub pulse_cost: f64,
    /// How many steps a stalk grows straight out of the surface it stands on before it turns
    /// towards the light.
    pub straight_steps: f64,
    /// The most a stalk turns towards the light in one step, degrees.
    pub steer_deg_per_step: f64,
    /// The chance per day that a well-fed colony with no room to grow lets an outer stalk go.
    pub let_go_per_day: f64,
    /// The chance per tank hour that a piece adrift attaches while it touches rock with room.
    pub attach_per_hour: f64,
    /// How long a piece lives adrift, days.
    pub adrift_max_days: f64,
}

/// What an anemone has besides: the shape of its body on the fine grid, how it creeps and how
/// pieces of it come and go. Lengths in cells are fine cells of 3 mm. Units and sources are in
/// the species file (`species/exaiptasia_diaphana/species.toml`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anemone {
    /// The name of the animal species whose polyps this tissue belongs to.
    pub polyp: String,
    pub foot_cells: f64,
    pub column_cells: f64,
    pub crown_cells: f64,
    /// The tentacles' tissue area on each crown cell, m², besides the cell's own.
    pub crown_m2_per_cell: f64,
    /// Days from a torn piece to a young polyp with tentacles.
    pub young_at_days: f64,
    /// The tissue carbon of the full adult shape, mol.
    pub adult_at_c: f64,
    /// The share of its parent's host, symbionts and reserve a torn piece takes.
    pub piece_share: f64,
    pub creep_cells_per_h: f64,
    pub blue_move_gain: f64,
    pub light_move_cut: f64,
    pub move_cells_fed: f64,
    pub move_cells_starved: f64,
    pub tear_hunger: f64,
    pub regrow_chance: f64,
    pub let_go_per_day: f64,
    /// Adult polyps a new tank's live rock brings.
    pub rock_brings: f64,
    pub attach_per_hour: f64,
    pub adrift_max_days: f64,
}

/// The table `key` of `t` with every `{ value, unit, source }` entry replaced by its value.
fn plain(t: &mut toml::Table, key: &str) -> Result<(), String> {
    if let Some(v) = t.get(key) {
        let stripped = strip_annotations(v, key)?;
        t.insert(key.to_string(), stripped);
    }
    Ok(())
}

impl SpeciesDef {
    /// A species from the text of its file. The names and the body plan are plain text; every
    /// number is an entry `{ value, unit, source }`, and one without a unit or a source is
    /// refused. Checked with `validate`.
    pub fn from_toml(s: &str) -> Result<SpeciesDef, String> {
        let mut table: toml::Table = s.parse().map_err(|e: toml::de::Error| e.to_string())?;
        if table.contains_key("stock") {
            return Err("a species file holds no stock: the stock is the file stock.bin beside it".into());
        }
        for key in ["body", "stony", "soft", "anemone"] {
            plain(&mut table, key)?;
        }
        if let Some(toml::Value::Array(forms)) = table.get_mut("form") {
            for (i, form) in forms.iter_mut().enumerate() {
                let Some(form) = form.as_table_mut() else {
                    return Err(format!("form {i} must be a table"));
                };
                if let Some(toml::Value::Array(pigments)) = form.get_mut("pigment") {
                    for (j, pigment) in pigments.iter_mut().enumerate() {
                        *pigment = strip_annotations(pigment, &format!("form {i}, pigment {j}"))?;
                    }
                }
            }
        }
        if let Some(toml::Value::Array(dials)) = table.get_mut("dial") {
            for (i, dial) in dials.iter_mut().enumerate() {
                let Some(dial) = dial.as_table_mut() else { return Err(format!("dial {i} must be a table")) };
                for key in ["start", "min", "max"] {
                    if let Some(v) = dial.get(key) {
                        let stripped = strip_annotations(v, &format!("dial {i}.{key}"))?;
                        dial.insert(key.into(), stripped);
                    }
                }
            }
        }
        // (not a field serde reads: a tank's file does not hold it)
        let scent = match table.remove("scent") {
            Some(v) => strip_annotations(&v, "scent")?.try_into().map_err(|e: toml::de::Error| format!("scent: {e}"))?,
            None => [0.0; CORAL_SCENT_LEN],
        };
        let mut def = toml::Value::Table(table).try_into::<SpeciesDef>().map_err(|e| e.to_string())?;
        def.scent = scent;
        def.validate().map_err(|e| format!("{}: {e}", def.name))?;
        Ok(def)
    }

    /// Checks that a coral can live on these values: every number finite and not negative,
    /// shares between 0 and 1, whatever the code divides by above 0, and the table of its
    /// body plan present (and the other one absent). Names the first fault.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty() || !self.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err("the name must be lower-case letters, digits and underscores".into());
        }
        if !self.scent.iter().all(|v| v.is_finite()) {
            return Err("scent holds a value that is no number".into());
        }
        if self.forms.is_empty() {
            return Err("a species needs at least one colour form".into());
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
        for form in &self.forms {
            if form.name.is_empty() {
                return Err("a colour form has no name".into());
            }
            for g in &form.pigments {
                let at = |what: &str| format!("form {}: {what}", form.name);
                above_zero(&at("absorb_nm"), g.absorb_nm)?;
                above_zero(&at("absorb_width_nm"), g.absorb_width_nm)?;
                number(&at("peak_m2_per_mol_c"), g.peak_m2_per_mol_c)?;
                share(&at("quantum_yield"), g.quantum_yield)?;
                if g.quantum_yield > 0.0 {
                    above_zero(&at("emit_width_nm"), g.emit_width_nm)?;
                    if g.emit_nm <= g.absorb_nm {
                        return Err(at("a pigment glows at a longer wavelength than it absorbs"));
                    }
                } else {
                    number(&at("emit_nm"), g.emit_nm)?;
                    number(&at("emit_width_nm"), g.emit_width_nm)?;
                }
            }
        }
        let names = self.rule.dial_names();
        if self.dials.len() != names.len() || self.dials.iter().zip(names).any(|(d, n)| d.name != *n) {
            return Err(format!("the dials must be, in this order: {}", names.join(", ")));
        }
        for d in &self.dials {
            if ![d.start, d.min, d.max].iter().all(|v| v.is_finite())
                || d.min <= 0.0 || d.min > d.start || d.start > d.max
            {
                return Err(format!("dial {} needs 0 < min <= start <= max", d.name));
            }
        }
        let b = &self.body;
        for (what, v) in [
            ("body.host_c_m2", b.host_c_m2),
            ("body.sym_c_m2", b.sym_c_m2),
            ("body.sym_c_m2_max", b.sym_c_m2_max),
            ("body.area_factor", b.area_factor),
            ("body.depth_min_m", b.depth_min_m),
            ("body.extend_s", b.extend_s),
            ("body.retract_s", b.retract_s),
            ("body.pmax", b.pmax),
            ("body.o2_excess_max", b.o2_excess_max),
            ("body.ros_k", b.ros_k),
            ("body.bleach_at", b.bleach_at),
            ("body.cost_tissue_kj", b.cost_tissue_kj),
            ("body.po4_reach", b.po4_reach),
        ] {
            above_zero(what, v)?;
        }
        for (what, v) in [
            ("body.ext_cost", b.ext_cost),
            ("body.maint_sym", b.maint_sym),
            ("body.sym_growth_max", b.sym_growth_max),
            ("body.repair", b.repair),
            ("body.bleach_rate", b.bleach_rate),
            ("body.temp_min", b.temp_min),
            ("body.temp_max", b.temp_max),
            ("body.heat_k", b.heat_k),
            ("body.expel_max", b.expel_max),
            ("body.maint_host", b.maint_host),
            ("body.clearance", b.clearance),
            ("body.feed_cost", b.feed_cost),
            ("body.reserve_start", b.reserve_start),
            ("body.reserve_keep", b.reserve_keep),
            ("body.starve_rate", b.starve_rate),
            ("body.reach_cells", b.reach_cells),
            ("body.attack_rate", b.attack_rate),
            ("body.attack_cost", b.attack_cost),
            ("body.sym_loss", b.sym_loss),
            ("body.reserve_max", b.reserve_max),
            ("body.dom_uptake_m_per_day", b.dom_uptake_m_per_day),
            ("body.catch_copepods", b.catch_copepods),
        ] {
            number(what, v)?;
        }
        for (what, v) in [
            ("body.ext_floor", b.ext_floor),
            ("body.assim", b.assim),
            ("body.mucus_max", b.mucus_max),
            ("body.dead_below", b.dead_below),
            ("body.sym_remnant", b.sym_remnant),
        ] {
            share(what, v)?;
        }
        if b.reserve_max < b.reserve_keep.max(b.reserve_start) {
            return Err("body.reserve_max is below body.reserve_keep or body.reserve_start".into());
        }
        if b.temp_min >= b.temp_max {
            return Err(format!("body.temp_min ({}) must be below body.temp_max ({})", b.temp_min, b.temp_max));
        }
        if b.sym_c_m2_max < b.sym_c_m2 {
            return Err("body.sym_c_m2_max is below body.sym_c_m2".into());
        }
        if (self.plan == BodyPlan::Anemone) != self.anemone.is_some() {
            return Err("an anemone needs [anemone], and only an anemone has one".into());
        }
        if (self.plan == BodyPlan::Anemone) != (self.rule == CoralRule::Anemone) {
            return Err("an anemone takes the rule Anemone, and only an anemone does".into());
        }
        match (self.plan, &self.stony, &self.soft) {
            (BodyPlan::Anemone, None, None) => {
                let a = self.anemone.as_ref().expect("checked above");
                if a.polyp.is_empty() {
                    return Err("anemone.polyp must name the polyp's animal species".into());
                }
                let whole = |what: &str, v: f64| {
                    if v.is_finite() && v >= 0.0 && v.fract() == 0.0 {
                        Ok(())
                    } else {
                        Err(format!("{what} must be a whole number of cells, is {v}"))
                    }
                };
                whole("anemone.foot_cells", a.foot_cells)?;
                whole("anemone.column_cells", a.column_cells)?;
                whole("anemone.crown_cells", a.crown_cells)?;
                if a.foot_cells != 1.0 {
                    return Err(format!("anemone.foot_cells must be 1, is {}", a.foot_cells));
                }
                for (what, v) in [
                    ("anemone.young_at_days", a.young_at_days),
                    ("anemone.adult_at_c", a.adult_at_c),
                    ("anemone.piece_share", a.piece_share),
                    ("anemone.creep_cells_per_h", a.creep_cells_per_h),
                    ("anemone.move_cells_fed", a.move_cells_fed),
                    ("anemone.move_cells_starved", a.move_cells_starved),
                    ("anemone.adrift_max_days", a.adrift_max_days),
                ] {
                    above_zero(what, v)?;
                }
                for (what, v) in [
                    ("anemone.crown_m2_per_cell", a.crown_m2_per_cell),
                    ("anemone.blue_move_gain", a.blue_move_gain),
                    ("anemone.light_move_cut", a.light_move_cut),
                    ("anemone.tear_hunger", a.tear_hunger),
                    ("anemone.rock_brings", a.rock_brings),
                ] {
                    number(what, v)?;
                }
                share("anemone.piece_share", a.piece_share)?;
                share("anemone.regrow_chance", a.regrow_chance)?;
                share("anemone.let_go_per_day", a.let_go_per_day)?;
                share("anemone.attach_per_hour", a.attach_per_hour)
            }
            (BodyPlan::Anemone, _, _) => Err("an anemone has no [stony] and no [soft]".into()),
            (plan @ (BodyPlan::StonyBranching | BodyPlan::StonyPlating), Some(s), None) => {
                number("stony.level_deg", s.level_deg)?;
                number("stony.plate_rise_deg", s.plate_rise_deg)?;
                if s.plate_rise_deg >= 90.0 {
                    return Err("stony.plate_rise_deg must be below 90".into());
                }
                match plan {
                    BodyPlan::StonyPlating if s.level_deg <= 0.0 => {
                        return Err("a plating coral needs stony.level_deg above 0".into());
                    }
                    BodyPlan::StonyBranching if s.level_deg != 0.0 || s.plate_rise_deg != 0.0 => {
                        return Err("a branching coral has stony.level_deg and stony.plate_rise_deg 0".into());
                    }
                    BodyPlan::StonyPlating | BodyPlan::StonyBranching => {}
                    BodyPlan::SoftStalked | BodyPlan::Anemone => unreachable!("a stony plan"),
                }
                for (what, v) in [
                    ("stony.calc_n", s.calc_n),
                    ("stony.calc_light_half", s.calc_light_half),
                    ("stony.skel_density", s.skel_density),
                    ("stony.skel_fill", s.skel_fill),
                    ("stony.branch_radius_cells", s.branch_radius_cells),
                    ("stony.fork_every_cells", s.fork_every_cells),
                    ("stony.light_gain", s.light_gain),
                ] {
                    above_zero(what, v)?;
                }
                for (what, v) in [
                    ("stony.calc_k", s.calc_k),
                    ("stony.cost_calc_kj", s.cost_calc_kj),
                    ("stony.fork_half_angle_deg", s.fork_half_angle_deg),
                    ("stony.phototropism_deg", s.phototropism_deg),
                    ("stony.mature_cells", s.mature_cells),
                    ("stony.brood_cooldown_days", s.brood_cooldown_days),
                ] {
                    number(what, v)?;
                }
                share("stony.calc_dark", s.calc_dark)?;
                share("stony.skel_fill", s.skel_fill)
            }
            (BodyPlan::SoftStalked, None, Some(s)) => {
                for (what, v) in [
                    ("soft.c_per_m3", s.c_per_m3),
                    ("soft.stalk_width_cells", s.stalk_width_cells),
                    ("soft.stalk_max_cells", s.stalk_max_cells),
                    ("soft.polyps_max", s.polyps_max),
                    ("soft.polyp_area_m2", s.polyp_area_m2),
                    ("soft.spread_cells", s.spread_cells),
                ] {
                    above_zero(what, v)?;
                }
                number("soft.pulse_gain", s.pulse_gain)?;
                number("soft.pulse_cost", s.pulse_cost)?;
                number("soft.straight_steps", s.straight_steps)?;
                number("soft.steer_deg_per_step", s.steer_deg_per_step)?;
                share("soft.let_go_per_day", s.let_go_per_day)?;
                share("soft.attach_per_hour", s.attach_per_hour)?;
                above_zero("soft.adrift_max_days", s.adrift_max_days)?;
                share("soft.grow_margin", s.grow_margin)?;
                share("soft.shrink_at", s.shrink_at)
            }
            (BodyPlan::StonyBranching | BodyPlan::StonyPlating, _, _) => {
                Err("a stony coral needs [stony] and no [soft]".into())
            }
            (BodyPlan::SoftStalked, _, _) => Err("a soft coral needs [soft] and no [stony]".into()),
        }
    }
}

/// The stock of a species from the bytes of its `stock.bin`: exactly the networks
/// `write_stock` wrote, every weight a number. Anything else is refused by the species' name.
pub fn read_stock(name: &str, bytes: &[u8]) -> Result<Vec<Net>, String> {
    let refused = || format!("{name}: stock.bin is damaged or made for another program");
    let (nets, rest) = postcard::take_from_bytes::<Vec<Net>>(bytes).map_err(|_| refused())?;
    let finite =
        |n: &Net| n.w1.iter().flatten().chain(&n.b1).chain(n.w2.iter().flatten()).chain(&n.b2).all(|v| v.is_finite());
    if !rest.is_empty() || !nets.iter().all(finite) {
        return Err(refused());
    }
    Ok(nets)
}

/// The bytes of a `stock.bin` holding these networks, in this order.
pub fn write_stock(nets: &[Net]) -> Vec<u8> {
    postcard::to_allocvec(nets).expect("serialising to memory cannot fail")
}

/// The species compiled into the program: Pocillopora damicornis, pulsing xenia, the plating
/// Montipora capricornis (added 2026-12-12), then the glass anemone Exaiptasia diaphana (added
/// 2026-12-18), each after the others so a tank's species keep their places. Each comes with
/// its stock and its sheet; the anemone has no stock (its polyps decide for it, and nothing
/// reads a stock for it). A species file, a stock or a sheet that does not fit the program
/// stops it here, named.
pub fn built_in() -> Vec<SpeciesDef> {
    let files: [(&str, Option<&[u8]>); 4] = [
        (
            include_str!("../../species/pocillopora_damicornis/species.toml"),
            Some(include_bytes!("../../species/pocillopora_damicornis/stock.bin")),
        ),
        (
            include_str!("../../species/pulsing_xenia/species.toml"),
            Some(include_bytes!("../../species/pulsing_xenia/stock.bin")),
        ),
        (
            include_str!("../../species/montipora_capricornis/species.toml"),
            Some(include_bytes!("../../species/montipora_capricornis/stock.bin")),
        ),
        (include_str!("../../species/exaiptasia_diaphana/species.toml"), None),
    ];
    files
        .iter()
        .map(|(text, stock)| {
            let mut def = SpeciesDef::from_toml(text).expect("a built-in species file is valid");
            if let Some(stock) = stock {
                def.stock = read_stock(&def.name, stock).unwrap_or_else(|e| panic!("{e}"));
            }
            def.sheet = sheet::built_in(&def.name).unwrap_or_else(|| panic!("{}: no sheet", def.name));
            def
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const POCILLOPORA: &str = include_str!("../../species/pocillopora_damicornis/species.toml");

    #[test]
    fn every_coral_species_has_a_scent_of_its_own() {
        let all = built_in();
        for (i, a) in all.iter().enumerate() {
            assert!(a.scent.iter().any(|v| *v != 0.0) && a.scent.iter().all(|v| v.abs() <= 1.0), "{}", a.name);
            assert!(all[..i].iter().all(|b| b.scent != a.scent), "{}", a.name);
        }
    }

    #[test]
    fn the_scents_are_refilled_after_load() {
        let mut w = crate::testutil::small_world(7);
        w.corals.species = built_in();
        w.corals.species[1].name = "unknown_coral".into();
        let back = crate::world::World::from_bytes(&w.to_bytes()).unwrap();
        assert_eq!(back.corals.species[0].scent, built_in()[0].scent);
        assert_eq!(back.corals.species[1].scent, [0.0; CORAL_SCENT_LEN]);
    }

    #[test]
    fn the_built_in_species_load_and_validate() {
        let all = built_in();
        assert_eq!(all.len(), 4);
        let (poc, xen) = (&all[0], &all[1]);
        assert_eq!(poc.name, "pocillopora_damicornis");
        assert_eq!(xen.name, "pulsing_xenia");
        assert_eq!(poc.plan, BodyPlan::StonyBranching);
        assert_eq!(xen.plan, BodyPlan::SoftStalked);
        let names = |d: &SpeciesDef| d.forms.iter().map(|f| f.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(poc), ["pink", "green", "brown"]);
        assert_eq!(names(xen), ["cream"]);
        assert!(poc.stony.is_some() && poc.soft.is_none());
        assert!(xen.soft.is_some() && xen.stony.is_none());
        // the pink form has a chromoprotein that does not glow and a red protein that does
        assert_eq!(poc.forms[0].pigments.len(), 2);
        assert_eq!(poc.forms[0].pigments[0].quantum_yield, 0.0);
        assert!(poc.forms[0].pigments[1].quantum_yield > 0.0);
        assert_eq!(poc.forms[1].pigments.len(), 1);
        assert!(xen.forms[0].pigments.is_empty(), "no glow is simulated for xenia");
        // the two species differ in the tissue a face carries
        assert_eq!((poc.body.area_factor, xen.body.area_factor), (3.0, 1.5));
        assert_eq!(poc.stony.as_ref().unwrap().calc_n, 0.3, "weakly dependent on the saturation (2026-12-06)");
        for d in &all {
            d.validate().unwrap();
        }
    }

    const AIPTASIA: &str = include_str!("../../species/exaiptasia_diaphana/species.toml");

    #[test]
    fn the_anemone_species_loads_and_validates() {
        let all = built_in();
        let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["pocillopora_damicornis", "pulsing_xenia", "montipora_capricornis", "exaiptasia_diaphana"]);
        let an = &all[3];
        assert_eq!((an.plan, an.rule), (BodyPlan::Anemone, CoralRule::Anemone));
        assert!(!an.plan.is_stony());
        assert!(an.stony.is_none() && an.soft.is_none());
        assert!(an.dials.is_empty() && CoralRule::Anemone.dial_names().is_empty());
        assert!(an.stock.is_empty(), "an anemone has no stock");
        let a = an.anemone.as_ref().unwrap();
        assert_eq!(a.polyp, "aiptasia");
        // the sources' values (docs/tasks/2026-12-13-aiptasia-sources.md, 3.1 and 3.2)
        assert_eq!((an.body.host_c_m2, an.body.sym_c_m2, an.body.reach_cells), (0.3, 0.085, 1.0));
        assert_eq!((a.foot_cells, a.column_cells, a.crown_cells, a.crown_m2_per_cell), (1.0, 6.0, 5.0, 2.2e-4));
        assert_eq!((a.young_at_days, a.adult_at_c, a.piece_share, a.tear_hunger), (7.0, 6.3e-4, 0.0056, 0.55));
        assert_eq!((a.attach_per_hour, a.adrift_max_days), (0.7, 2.0));
        assert_eq!(an.forms.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["brown"]);
        assert!(an.forms[0].pigments.is_empty());
        assert!(!an.sheet.summary.is_empty());
        an.validate().unwrap();
    }

    #[test]
    fn an_anemone_plan_needs_an_anemone_table() {
        let cut = AIPTASIA.find("\n[anemone]").unwrap();
        let end = AIPTASIA.find("\n[[form]]").unwrap();
        let without = format!("{}{}", &AIPTASIA[..cut], &AIPTASIA[end..]);
        let err = SpeciesDef::from_toml(&without).unwrap_err();
        assert!(err.contains("an anemone needs [anemone]"), "{err}");
        // and only an anemone has one; nor does it have a stony or a soft table
        let all = built_in();
        let mut poc = all[0].clone();
        poc.anemone = all[3].anemone.clone();
        assert!(poc.validate().unwrap_err().contains("[anemone]"));
        let mut an = all[3].clone();
        an.soft = all[1].soft.clone();
        assert!(an.validate().unwrap_err().contains("no [soft]"));
        let mut an = all[3].clone();
        an.anemone.as_mut().unwrap().column_cells = 2.5;
        assert!(an.validate().unwrap_err().contains("anemone.column_cells"));
        let mut an = all[3].clone();
        an.anemone.as_mut().unwrap().piece_share = 1.5;
        assert!(an.validate().unwrap_err().contains("anemone.piece_share"));
        let mut an = all[3].clone();
        an.dials = all[0].dials.clone();
        assert!(an.validate().unwrap_err().contains("dials"));
        let mut mont = all[2].clone();
        (mont.rule, mont.dials) = (CoralRule::Anemone, Vec::new());
        assert!(mont.validate().unwrap_err().contains("rule Anemone"));
    }

    #[test]
    fn montipora_is_a_plating_stony_coral_with_three_forms_and_a_hatched_stock() {
        let mont = &built_in()[2];
        assert_eq!((mont.name.as_str(), mont.plan, mont.rule), ("montipora_capricornis", BodyPlan::StonyPlating, CoralRule::Montipora));
        assert!(mont.plan.is_stony() && mont.soft.is_none());
        let st = mont.stony.as_ref().unwrap();
        assert!(st.level_deg > 0.0 && st.plate_rise_deg < 90.0);
        assert_eq!(mont.forms.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["orange", "green", "purple"]);
        assert_eq!(mont.stock.len(), 16, "the hatch of 2026-12-13 keeps 16 networks");
        assert_eq!((mont.body.reach_cells, mont.body.attack_rate), (0.0, 0.0));
        assert!(mont.body.catch_copepods > 0.0);
    }

    #[test]
    fn a_plan_and_its_plate_numbers_must_agree() {
        let all = built_in();
        let mut poc = all[0].clone();
        poc.stony.as_mut().unwrap().level_deg = 5.0;
        assert!(poc.validate().unwrap_err().contains("branching"));
        let mut mont = all[2].clone();
        mont.stony.as_mut().unwrap().level_deg = 0.0;
        assert!(mont.validate().unwrap_err().contains("plating"));
        let mut mont = all[2].clone();
        mont.stony.as_mut().unwrap().plate_rise_deg = 90.0;
        assert!(mont.validate().is_err());
        let mut mont = all[2].clone();
        mont.stony = None;
        assert!(mont.validate().is_err());
    }

    #[test]
    fn coral_rule_dials_have_the_frozen_order_starts_and_ranges() {
        let all = built_in();
        for (def, rule, want) in [
            (&all[0], CoralRule::Pocillopora, &[(0.95, 0.05, 1.0), (0.95, 0.05, 1.0), (0.05, 0.001, 0.5), (0.5, 0.05, 1.0)][..]),
            (&all[1], CoralRule::Xenia, &[(0.95, 0.05, 1.0), (0.95, 0.05, 1.0), (0.05, 0.001, 0.5), (0.5, 0.05, 1.0), (0.95, 0.05, 1.0), (0.05, 0.05, 1.0)][..]),
        ] {
            assert_eq!(def.rule, rule);
            assert_eq!(def.dials.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), rule.dial_names());
            for (d, &(start, min, max)) in def.dials.iter().zip(want) {
                assert_eq!((d.start, d.min, d.max), (start, min, max));
            }
        }
    }

    #[test]
    fn a_species_value_without_a_source_is_refused() {
        let line = POCILLOPORA.lines().find(|l| l.starts_with("pmax = ")).unwrap();
        let bare = POCILLOPORA.replace(line, "pmax = { value = 2.5, unit = \"per day\" }");
        let err = SpeciesDef::from_toml(&bare).unwrap_err();
        assert!(err.contains("body.pmax has no source"), "{err}");
        let naked = POCILLOPORA.replace(line, "pmax = 2.5");
        assert!(SpeciesDef::from_toml(&naked).is_err());
        // a pigment's numbers too
        let line = POCILLOPORA.lines().find(|l| l.starts_with("quantum_yield = ")).unwrap();
        let bare = POCILLOPORA.replacen(line, "quantum_yield = { value = 0.0, unit = \"-\", source = \" \" }", 1);
        let err = SpeciesDef::from_toml(&bare).unwrap_err();
        assert!(err.contains("has no source"), "{err}");
    }

    #[test]
    fn a_stony_species_without_its_stony_table_is_refused() {
        let cut = POCILLOPORA.find("[stony]").unwrap();
        let end = POCILLOPORA.find("[[form]]").unwrap();
        assert!(cut < end, "the test cuts the stony table out from before the forms");
        let without = format!("{}{}", &POCILLOPORA[..cut], &POCILLOPORA[end..]);
        let err = SpeciesDef::from_toml(&without).unwrap_err();
        assert!(err.contains("a stony coral needs [stony]"), "{err}");
    }

    #[test]
    fn validate_names_what_is_wrong() {
        let good = built_in().remove(0);
        let broken = |edit: &dyn Fn(&mut SpeciesDef)| {
            let mut d = good.clone();
            edit(&mut d);
            d.validate().unwrap_err()
        };
        assert!(broken(&|d| d.body.assim = 1.2).contains("body.assim"));
        assert!(broken(&|d| d.body.host_c_m2 = 0.0).contains("body.host_c_m2"));
        assert!(broken(&|d| d.body.pmax = f64::NAN).contains("body.pmax"));
        assert!(broken(&|d| d.forms.clear()).contains("colour form"));
        assert!(broken(&|d| d.stony.as_mut().unwrap().skel_fill = 0.0).contains("stony.skel_fill"));
        assert!(broken(&|d| d.forms[1].pigments[0].emit_nm = 400.0).contains("longer wavelength"));
        assert!(broken(&|d| d.name = "Pocillopora damicornis".into()).contains("name"));
        assert!(broken(&|d| d.soft = built_in().remove(1).soft).contains("no [soft]"));
    }

    #[test]
    fn a_damaged_stock_is_refused_by_name() {
        use crate::coral::brain::naive_net;
        let err = read_stock("x", &[5, 1, 2]).unwrap_err();
        assert!(err.contains("x: stock.bin is damaged or made for another program"), "{err}");
        assert_eq!(read_stock("x", &write_stock(&[naive_net()])).unwrap(), [naive_net()]);
        assert!(read_stock("x", &[0]).unwrap().is_empty());
        // bytes after the last network, a network cut short, and a weight that is no number
        let mut long = write_stock(&[naive_net()]);
        long.push(0);
        assert!(read_stock("x", &long).is_err());
        let good = write_stock(&[naive_net(), naive_net()]);
        assert!(read_stock("x", &good[..good.len() - 1]).is_err());
        let mut nan = naive_net();
        nan.b1[0] = f32::NAN;
        assert!(read_stock("x", &write_stock(&[nan])).is_err());
        assert!(read_stock("x", &[]).is_err(), "an empty file is not an empty stock");
    }

    #[test]
    fn the_built_in_species_carry_their_stock() {
        let files: [&[u8]; 2] = [
            include_bytes!("../../species/pocillopora_damicornis/stock.bin"),
            include_bytes!("../../species/pulsing_xenia/stock.bin"),
        ];
        for (sp, bytes) in built_in().iter().zip(files) {
            assert_eq!(sp.stock, read_stock(&sp.name, bytes).unwrap());
        }
    }

    #[test]
    fn a_species_file_holds_no_stock_and_names_the_new_values() {
        let err = SpeciesDef::from_toml(&format!("stock = []\n{POCILLOPORA}")).unwrap_err();
        assert!(err.contains("stock"), "{err}");
        let all = built_in();
        assert_eq!(all[0].stony.as_ref().unwrap().mature_cells, 60.0);
        assert_eq!((all[0].body.attack_rate, all[0].body.attack_cost), (0.2, 2.0e-7));
        assert_eq!((all[1].body.attack_rate, all[1].body.attack_cost), (0.0, 0.0));
        let mut bad = all[0].clone();
        bad.body.attack_rate = -1.0;
        assert!(bad.validate().unwrap_err().contains("body.attack_rate"));
        bad = all[0].clone();
        bad.stony.as_mut().unwrap().mature_cells = f64::NAN;
        assert!(bad.validate().unwrap_err().contains("stony.mature_cells"));
    }
}
