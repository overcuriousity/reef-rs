//! The world as format 7 stored it, read only to carry it over to the current format.
//!
//! Format 7 is the tank before the completion of stage 2: a flat current kept as a speed per
//! cell of the slice, recomputed at the end of a day in which a coral's shape changed. Format
//! 8 holds the current in three dimensions, computed once (`crate::current`), and a soft
//! coral's stalk as a path of steps where format 7 had an upright column. The field
//! order here is the order of the file: do not change it. Types that are stored today as they
//! were then are reused; a type that changes its stored form gets its format 7 copy here.

use serde::{Deserialize, Serialize};

use crate::config::WorldConfig;
use crate::config::Layer;
use crate::coral::species::{BodyPlan, ColourForm, Stony, built_in};
use crate::coral::{CoralCell, DayTotals, Occupancy, Tip};
use crate::net::Net;
use crate::current::compute_current;
use crate::dynamics::Event;
use crate::equipment::Equipment;
use crate::fields::{N_FIELDS, PoreFields};
use crate::grid::Grid;
use crate::inventory::Ledger;
use crate::light::{LightField, N_BANDS, TankClock};
use crate::params::{CoralParams, EquipmentParams, LightParams, LiveRock, Microbe, Organic, Physics, PlumeParams, Start};
use crate::strain::Registry;

/// What the upgrade says it changed, for `reef migrate`.
pub const NOTE: &str = "format 7 upgraded to 8: the current computed in three dimensions, once; xenia's stalks as paths; the species' new values; plumes from corals, none yet";

/// What a soft species saved before format 8 gets for the values format 8 added, unless the
/// program knows a species of its name: the values frozen for the built-in xenia (changelog,
/// 2026-12-06, the completion of stage 2).
pub const STRAIGHT_STEPS: f64 = 3.0;
pub const STEER_DEG_PER_STEP: f64 = 10.0;
pub const LET_GO_PER_DAY: f64 = 0.1;
pub const ATTACH_PER_HOUR: f64 = 0.5;
pub const ADRIFT_MAX_DAYS: f64 = 2.0;

/// The plumes' spreading a tank of format 7 gets (changelog, 2026-12-06, plumes from corals).
pub const PLUME_SPREAD_M2_S: f64 = 1e-4;
/// The corals' feeding share format 7 tanks were made with, and the share a tank that still
/// holds it gets (spec 4.4 of the completion of stage 2: the owner set 0.3; the author's call
/// that the migration sets it). A tank whose keeper chose another share keeps it.
pub const OLD_FEED_SHARE: f64 = 0.02;
pub const FEED_SHARE: f64 = 0.3;
/// What the upgrade says when it sets the feeding share.
pub const FEED_NOTE: &str = "the corals' feeding share set from 0.02 to 0.3 of their tissue carbon a day";

/// The parameters as format 7 held them: every section of today but the plumes'.
#[derive(Clone, Serialize, Deserialize)]
pub struct Params {
    pub physics: Physics,
    pub organic: Organic,
    pub microbe: Microbe,
    pub live_rock: LiveRock,
    pub start: Start,
    pub light: LightParams,
    pub equipment: EquipmentParams,
    pub coral: CoralParams,
}

impl Params {
    /// The parameters as format 8 holds them: every value as the tank held it, the feeding
    /// share 0.3 where it was the old 0.02, and the plumes' spreading. Says whether the
    /// feeding share was set.
    fn upgrade(mut self) -> (crate::params::Params, bool) {
        let fed = self.equipment.feed_share_per_day == OLD_FEED_SHARE;
        if fed {
            self.equipment.feed_share_per_day = FEED_SHARE;
        }
        let params = crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment,
            coral: self.coral,
            plume: PlumeParams { spread_m2_s: PLUME_SPREAD_M2_S },
        };
        (params, fed)
    }

    #[cfg(test)]
    fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: p.microbe.clone(),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: p.light.clone(),
            equipment: p.equipment.clone(),
            coral: p.coral.clone(),
        }
    }
}

/// A soft coral's stalk as format 7 held it: its left fine cell, the fine row it stands on,
/// and its height in rows; always an upright column.
#[derive(Clone, Serialize, Deserialize)]
pub struct Stalk {
    pub x: u16,
    pub base_y: u16,
    pub height: u16,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Colony {
    pub id: u32,
    pub species: u16,
    pub form: u8,
    pub parent: Option<u32>,
    pub born_step: u64,
    pub layer: Layer,
    pub net: Net,
    pub cells: Vec<CoralCell>,
    pub tips: Vec<Tip>,
    pub stalks: Vec<Stalk>,
    pub depth_m: f64,
    pub reserve_c: f64,
    pub skeleton_mol: f64,
    pub alive: bool,
}

impl Colony {
    /// The colony in the current format: every cell as it was, each stalk as the path of the
    /// same upright column, `width` cells wide.
    fn upgrade(self, width: usize) -> crate::coral::Colony {
        crate::coral::Colony {
            id: self.id,
            species: self.species,
            form: self.form,
            parent: self.parent,
            born_step: self.born_step,
            layer: self.layer,
            net: self.net,
            cells: self.cells,
            tips: self.tips,
            stalks: self
                .stalks
                .into_iter()
                .map(|s| crate::coral::Stalk::upright(s.x, s.base_y, s.height, width))
                .collect(),
            depth_m: self.depth_m,
            reserve_c: self.reserve_c,
            skeleton_mol: self.skeleton_mol,
            alive: self.alive,
        }
    }

    #[cfg(test)]
    fn from_current(c: &crate::coral::Colony, width: usize) -> Colony {
        Colony {
            id: c.id,
            species: c.species,
            form: c.form,
            parent: c.parent,
            born_step: c.born_step,
            layer: c.layer,
            net: c.net.clone(),
            cells: c.cells.clone(),
            tips: c.tips.clone(),
            stalks: c
                .stalks
                .iter()
                .map(|s| {
                    assert!(s.steps.iter().all(|step| step.upright && step.x == s.foot().0), "format 7 knows upright stalks only");
                    Stalk { x: s.foot().0 - (width / 2) as u16, base_y: s.foot().1, height: s.height() as u16 }
                })
                .collect(),
            depth_m: c.depth_m,
            reserve_c: c.reserve_c,
            skeleton_mol: c.skeleton_mol,
            alive: c.alive,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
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
    pub k_tan: f64,
    pub k_no3: f64,
    pub k_po4: f64,
    pub ros_k: f64,
    pub repair: f64,
    pub bleach_at: f64,
    pub bleach_rate: f64,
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
    pub attack_rate: f64,
    pub attack_cost: f64,
    pub sym_loss: f64,
    pub reserve_max: f64,
    pub sym_remnant: f64,
}

impl Body {
    /// The body as format 8 holds it: every value as the tank held it, and the uptake of
    /// dissolved organic matter `dom_uptake_m_per_day` and the reach of phosphate uptake
    /// `po4_reach` added.
    fn upgrade(self, dom_uptake_m_per_day: f64, po4_reach: f64) -> crate::coral::species::Body {
        crate::coral::species::Body {
            host_c_m2: self.host_c_m2,
            sym_c_m2: self.sym_c_m2,
            sym_c_m2_max: self.sym_c_m2_max,
            area_factor: self.area_factor,
            depth_min_m: self.depth_min_m,
            ext_floor: self.ext_floor,
            extend_s: self.extend_s,
            retract_s: self.retract_s,
            ext_cost: self.ext_cost,
            pmax: self.pmax,
            o2_excess_max: self.o2_excess_max,
            maint_sym: self.maint_sym,
            sym_growth_max: self.sym_growth_max,
            k_tan: self.k_tan,
            k_no3: self.k_no3,
            k_po4: self.k_po4,
            ros_k: self.ros_k,
            repair: self.repair,
            bleach_at: self.bleach_at,
            bleach_rate: self.bleach_rate,
            temp_max: self.temp_max,
            heat_k: self.heat_k,
            expel_max: self.expel_max,
            maint_host: self.maint_host,
            clearance: self.clearance,
            assim: self.assim,
            feed_cost: self.feed_cost,
            mucus_max: self.mucus_max,
            reserve_start: self.reserve_start,
            reserve_keep: self.reserve_keep,
            cost_tissue_kj: self.cost_tissue_kj,
            starve_rate: self.starve_rate,
            dead_below: self.dead_below,
            reach_cells: self.reach_cells,
            attack_rate: self.attack_rate,
            attack_cost: self.attack_cost,
            sym_loss: self.sym_loss,
            reserve_max: self.reserve_max,
            sym_remnant: self.sym_remnant,
            dom_uptake_m_per_day,
            po4_reach,
        }
    }

    #[cfg(test)]
    fn from_current(b: &crate::coral::species::Body) -> Body {
        Body {
            host_c_m2: b.host_c_m2,
            sym_c_m2: b.sym_c_m2,
            sym_c_m2_max: b.sym_c_m2_max,
            area_factor: b.area_factor,
            depth_min_m: b.depth_min_m,
            ext_floor: b.ext_floor,
            extend_s: b.extend_s,
            retract_s: b.retract_s,
            ext_cost: b.ext_cost,
            pmax: b.pmax,
            o2_excess_max: b.o2_excess_max,
            maint_sym: b.maint_sym,
            sym_growth_max: b.sym_growth_max,
            k_tan: b.k_tan,
            k_no3: b.k_no3,
            k_po4: b.k_po4,
            ros_k: b.ros_k,
            repair: b.repair,
            bleach_at: b.bleach_at,
            bleach_rate: b.bleach_rate,
            temp_max: b.temp_max,
            heat_k: b.heat_k,
            expel_max: b.expel_max,
            maint_host: b.maint_host,
            clearance: b.clearance,
            assim: b.assim,
            feed_cost: b.feed_cost,
            mucus_max: b.mucus_max,
            reserve_start: b.reserve_start,
            reserve_keep: b.reserve_keep,
            cost_tissue_kj: b.cost_tissue_kj,
            starve_rate: b.starve_rate,
            dead_below: b.dead_below,
            reach_cells: b.reach_cells,
            attack_rate: b.attack_rate,
            attack_cost: b.attack_cost,
            sym_loss: b.sym_loss,
            reserve_max: b.reserve_max,
            sym_remnant: b.sym_remnant,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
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
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SpeciesDef {
    pub name: String,
    pub latin: String,
    pub origin: String,
    pub plan: BodyPlan,
    pub forms: Vec<ColourForm>,
    pub body: Body,
    pub stony: Option<Stony>,
    pub soft: Option<Soft>,
    pub stock: Vec<Net>,
}

impl SpeciesDef {
    /// The species as format 8 holds it: every value as the tank held it, and what format 8
    /// added from the built-in species of the same name, or the frozen values.
    fn upgrade(self, built_in: &[crate::coral::species::SpeciesDef]) -> crate::coral::species::SpeciesDef {
        let program = built_in.iter().find(|b| b.name == self.name);
        let known = program.and_then(|b| b.soft.as_ref());
        // a species the program does not know takes up no dissolved organic matter
        let dom_uptake = program.map_or(0.0, |b| b.body.dom_uptake_m_per_day);
        // nor reaches further for phosphate than diffusion brings
        let po4_reach = program.map_or(1.0, |b| b.body.po4_reach);
        crate::coral::species::SpeciesDef {
            name: self.name,
            latin: self.latin,
            origin: self.origin,
            plan: self.plan,
            forms: self.forms,
            body: self.body.upgrade(dom_uptake, po4_reach),
            stony: self.stony,
            soft: self.soft.map(|s| crate::coral::species::Soft {
                c_per_m3: s.c_per_m3,
                stalk_width_cells: s.stalk_width_cells,
                stalk_max_cells: s.stalk_max_cells,
                polyps_max: s.polyps_max,
                polyp_area_m2: s.polyp_area_m2,
                grow_margin: s.grow_margin,
                shrink_at: s.shrink_at,
                spread_cells: s.spread_cells,
                pulse_gain: s.pulse_gain,
                pulse_cost: s.pulse_cost,
                straight_steps: known.map_or(STRAIGHT_STEPS, |k| k.straight_steps),
                steer_deg_per_step: known.map_or(STEER_DEG_PER_STEP, |k| k.steer_deg_per_step),
                let_go_per_day: known.map_or(LET_GO_PER_DAY, |k| k.let_go_per_day),
                attach_per_hour: known.map_or(ATTACH_PER_HOUR, |k| k.attach_per_hour),
                adrift_max_days: known.map_or(ADRIFT_MAX_DAYS, |k| k.adrift_max_days),
            }),
            stock: self.stock,
            // not saved: the program's sheet comes when the tank is read
            sheet: Default::default(),
        }
    }

    #[cfg(test)]
    fn from_current(d: &crate::coral::species::SpeciesDef) -> SpeciesDef {
        SpeciesDef {
            name: d.name.clone(),
            latin: d.latin.clone(),
            origin: d.origin.clone(),
            plan: d.plan,
            forms: d.forms.clone(),
            body: Body::from_current(&d.body),
            stony: d.stony.clone(),
            soft: d.soft.as_ref().map(|s| Soft {
                c_per_m3: s.c_per_m3,
                stalk_width_cells: s.stalk_width_cells,
                stalk_max_cells: s.stalk_max_cells,
                polyps_max: s.polyps_max,
                polyp_area_m2: s.polyp_area_m2,
                grow_margin: s.grow_margin,
                shrink_at: s.shrink_at,
                spread_cells: s.spread_cells,
                pulse_gain: s.pulse_gain,
                pulse_cost: s.pulse_cost,
            }),
            stock: d.stock.clone(),
        }
    }
}

/// How wide the stalks of species `i` are, fine cells (3 for a species without stalks).
fn stalk_width(species: &[SpeciesDef], i: u16) -> usize {
    species.get(i as usize).and_then(|s| s.soft.as_ref()).map_or(3, |s| s.stalk_width_cells.round() as usize)
}

/// The flat current of format 7: the speed in m/s of every cell of the slice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    pub speed: Vec<f32>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Corals {
    pub species: Vec<SpeciesDef>,
    pub colonies: Vec<Colony>,
    pub next_id: u32,
    pub flow_stale: bool,
    pub occ: [Occupancy; 2],
    pub today: DayTotals,
    pub yesterday: DayTotals,
}

/// The saved fields of a format 7 world, in the file's order (the light, the current's
/// direction and the cache were never saved).
#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub front: Grid,
    pub flow: Flow,
    pub pool: [f64; N_FIELDS],
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    pub(crate) growth_c: Vec<f64>,
    pub(crate) best_amount: Vec<f64>,
    pub(crate) best_slot: Vec<Option<usize>>,
    pub(crate) events: Vec<Event>,
    pub corals: Corals,
}

impl World {
    /// What must hold before the upgrade can compute on the tank: grids that fit their own
    /// size and each other.
    pub(crate) fn check(&self) -> Result<(), String> {
        self.grid.check()?;
        self.front.check()?;
        if self.front.w != self.grid.w || self.front.h != self.grid.h {
            return Err("the front layer's grid is not the slice's size".into());
        }
        if !(self.cfg.depth_m.is_finite() && self.cfg.depth_m > 0.0) {
            return Err("the tank's depth is not a positive number".into());
        }
        if self.equip.pumps.iter().any(|p| p.x >= self.grid.w || p.y >= self.grid.h) {
            return Err("a pump stands outside the tank".into());
        }
        Ok(())
    }

    /// The tank in the current format: everything as it is, the current computed from rock
    /// and sand alone, the feeding share as `Params::upgrade` sets it, no plumes yet; with what
    /// the upgrade says it changed (`NOTE`, and `FEED_NOTE` if the feeding share was set). The
    /// light is not set: `World::from_bytes` rebuilds it from the row profile.
    pub(crate) fn upgrade(self) -> (crate::world::World, Vec<String>) {
        let ph = &self.params.physics;
        let current =
            compute_current(&self.grid, &self.front, self.cfg.depth_m, &self.equip.pumps, ph.return_flow, ph.mean_flow);
        let c = self.corals;
        let known = built_in();
        let widths: Vec<usize> = c.colonies.iter().map(|k| stalk_width(&c.species, k.species)).collect();
        let (params, fed) = self.params.upgrade();
        let mut notes = vec![NOTE.to_string()];
        if fed {
            notes.push(FEED_NOTE.to_string());
        }
        let world = crate::world::World {
            cfg: self.cfg,
            step: self.step,
            clock: self.clock,
            grid: self.grid,
            front: self.front,
            current,
            pool: self.pool,
            pore: self.pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg: self.reg,
            equip: self.equip,
            ledger: self.ledger,
            light: LightField::default(),
            light_front: LightField::default(),
            light_profile: self.light_profile,
            params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot: self.best_slot,
            events: self.events,
            corals: crate::coral::Corals {
                species: c.species.into_iter().map(|s| s.upgrade(&known)).collect(),
                colonies: c.colonies.into_iter().zip(widths).map(|(k, w)| k.upgrade(w)).collect(),
                next_id: c.next_id,
                adrift: Vec::new(),
                occ: c.occ,
                today: c.today,
                yesterday: c.yesterday,
            },
            // a tank is an aquarium, whose plumes start at nothing and are worked out at the
            // end of its first day with corals
            plumes: true,
            plume: Default::default(),
            plume_day: Default::default(),
            cache: None,
        };
        (world, notes)
    }

    /// A current tank as format 7 stored it, for tests of the upgrade: the flat speeds are
    /// left at nothing (the upgrade does not read them) and no shape counts as changed.
    #[cfg(test)]
    pub(crate) fn from_current(w: &crate::world::World) -> World {
        World {
            cfg: w.cfg.clone(),
            step: w.step,
            clock: w.clock.clone(),
            grid: w.grid.clone(),
            front: w.front.clone(),
            flow: Flow { speed: vec![0.0; w.grid.w * w.grid.h] },
            pool: w.pool,
            pore: w.pore.clone(),
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg: w.reg.clone(),
            equip: w.equip.clone(),
            ledger: w.ledger,
            light_profile: w.light_profile.clone(),
            params: Params::from_current(&w.params),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            best_slot: w.best_slot.clone(),
            events: w.events.clone(),
            corals: Corals {
                species: w.corals.species.iter().map(SpeciesDef::from_current).collect(),
                colonies: w
                    .corals
                    .colonies
                    .iter()
                    .map(|k| {
                        let width = w.corals.species[k.species as usize].soft.as_ref().map_or(3, |s| s.stalk_width_cells.round() as usize);
                        Colony::from_current(k, width)
                    })
                    .collect(),
                next_id: w.corals.next_id,
                flow_stale: false,
                occ: w.corals.occ.clone(),
                today: w.corals.today,
                yesterday: w.corals.yesterday,
            },
        }
    }
}
