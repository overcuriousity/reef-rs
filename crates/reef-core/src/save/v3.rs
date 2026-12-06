//! The world as format 3 stored it, read only to carry it over to the current format.
//!
//! A format 3 tank has cells of 3 mm throughout: its grid is `cfg.length_cells` (150 to 834)
//! by 180 of them, and every per-cell and per-slot vector counts those cells. Its types are
//! otherwise stored as they are today, so they are reused. The field order here is the order
//! of the file: do not change it.

use serde::{Deserialize, Serialize};

use super::v5::EquipmentParams;
use crate::config::{BACK_SHARE, FINE, FINE_M, FRONT_SHARE, HEIGHT_CELLS, HEIGHT_FINE, ROCK_SHARE, WorldConfig};
use crate::coral::Corals;
use crate::dynamics::{Event, refresh_active};
use crate::equipment::{Doser, Feeder, Heater, Skimmer, WaterChanger, default_moonlight};
use crate::fields::{Field, N_DISSOLVED, N_FIELDS, PoreFields, Volumes, full_pool_m3};
use crate::flow::{Flow, Pump, compute_flow, default_pumps};
use crate::grid::{CellKind, Grid};
use crate::inventory::{Elements, Ledger, biomass_elements, field_elements};
use crate::layout::{front_bed, merge_fine};
use crate::light::{
    FineOf, Lamp, LightField, Moonlight, N_BANDS, Schedule, TankClock, compute_light, default_schedule, row_profile,
};
use crate::net::BLOCK;
use crate::params::{LightParams, LiveRock, Microbe, Organic, Physics, Start};
use crate::strain::Registry;
use crate::world::LIGHT_EVERY;

/// The parameters as format 3 stored them: without the corals'.
#[derive(Clone, Serialize, Deserialize)]
pub struct Params {
    pub physics: Physics,
    pub organic: Organic,
    pub microbe: Microbe,
    pub live_rock: LiveRock,
    pub start: Start,
    pub light: LightParams,
    pub equipment: EquipmentParams,
}

impl Params {
    /// The current parameters: these values, and the defaults for the corals'.
    pub(crate) fn upgrade(self) -> crate::params::Params {
        crate::params::Params {
            physics: self.physics,
            organic: self.organic,
            microbe: self.microbe,
            live_rock: self.live_rock,
            start: self.start,
            light: self.light,
            equipment: self.equipment.upgrade(),
            coral: crate::params::Params::default_params().coral,
        }
    }

    /// Current parameters as format 3 stored them, dropping the corals'.
    pub(crate) fn from_current(p: &crate::params::Params) -> Params {
        Params {
            physics: p.physics.clone(),
            organic: p.organic.clone(),
            microbe: p.microbe.clone(),
            live_rock: p.live_rock.clone(),
            start: p.start.clone(),
            light: p.light.clone(),
            equipment: EquipmentParams::from_current(&p.equipment),
        }
    }
}

/// The tank lengths format 3 allowed, in cells of 3 mm.
const MIN_LENGTH: usize = 150;
const MAX_LENGTH: usize = 834;

/// The equipment as formats 2 and 3 stored it: without the moonlight, which was part of the
/// lamp's schedule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Equipment {
    pub lamp: Lamp,
    pub lamp_caps: Vec<f64>,
    pub schedule: Schedule,
    pub heater: Heater,
    pub skimmer: Skimmer,
    pub doser: Doser,
    pub feeder: Feeder,
    pub changer: WaterChanger,
    pub pumps: Vec<Pump>,
}

/// The lamp schedule a tank got until format 3: the day's programme, then dim blue moonlight
/// from seven to eleven every evening.
pub(crate) fn default_schedule_v3() -> Schedule {
    const H: u32 = 3600;
    let moon = 0.02;
    Schedule {
        points: vec![
            (0, vec![0.0; 4]),
            (8 * H, vec![0.0; 4]),
            (9 * H, vec![1.0, 1.0, 1.0, 0.5]),
            (10 * H, vec![1.0; 4]),
            (17 * H, vec![1.0; 4]),
            (18 * H, vec![1.0, 1.0, 1.0, 0.0]),
            (19 * H, vec![moon, moon, moon, 0.0]),
            (23 * H, vec![moon, moon, moon, 0.0]),
            (23 * H + 60, vec![0.0; 4]),
        ],
    }
}

impl Equipment {
    /// The equipment of today. A lamp still on the schedule every tank got takes today's
    /// default schedule and the default moonlight, which follows the moon. Any other schedule
    /// was set by the key holder and is kept as it is, moonlight included if it has any; the
    /// lunar moonlight is then off (all levels zero) until it is set, and the note says so.
    pub(crate) fn upgrade(self) -> (crate::equipment::Equipment, Option<String>) {
        let was_default = self.schedule == default_schedule_v3();
        let (schedule, moon, note) = if was_default {
            (default_schedule(), default_moonlight(), None)
        } else {
            let off = Moonlight { lunar: false, levels: vec![0.0; self.lamp.channels.len()], ..default_moonlight() };
            let note = "the lamp schedule was changed by the key holder and is kept; the lunar moonlight is off until it is set";
            (self.schedule, off, Some(note.to_string()))
        };
        let equip = crate::equipment::Equipment {
            lamp: self.lamp,
            lamp_caps: self.lamp_caps,
            schedule,
            heater: self.heater,
            skimmer: self.skimmer,
            doser: self.doser,
            feeder: self.feeder,
            changer: self.changer,
            pumps: self.pumps,
            moon,
        };
        (equip, note)
    }

    /// Today's equipment as format 3 stored it, so that `upgrade` gives it back: the default
    /// schedule with the default moonlight becomes format 3's default schedule; any other
    /// schedule is written as it is (its moonlight is lost).
    #[cfg(test)]
    pub(crate) fn from_current(e: &crate::equipment::Equipment) -> Equipment {
        let is_default = e.schedule == default_schedule() && e.moon == default_moonlight();
        Equipment {
            lamp: e.lamp.clone(),
            lamp_caps: e.lamp_caps.clone(),
            schedule: if is_default { default_schedule_v3() } else { e.schedule.clone() },
            heater: e.heater.clone(),
            skimmer: e.skimmer.clone(),
            doser: e.doser.clone(),
            feeder: e.feeder.clone(),
            changer: e.changer.clone(),
            pumps: e.pumps.clone(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    /// `length_cells` counts cells of 3 mm.
    pub cfg: WorldConfig,
    pub step: u64,
    pub clock: TankClock,
    pub grid: Grid,
    pub flow: Flow,
    pub pool: [f64; N_FIELDS],
    pub pore: PoreFields,
    pub temp_c: f64,
    pub volume_factor: f64,
    pub reg: Registry,
    pub equip: Equipment,
    pub ledger: Ledger,
    pub light: LightField,
    pub light_profile: Vec<[f32; N_BANDS]>,
    pub params: Params,
    pub growth_c: Vec<f64>,
    pub best_amount: Vec<f64>,
    pub best_slot: Vec<Option<usize>>,
    pub events: Vec<Event>,
}

impl World {
    /// Checks what the upgrade relies on: the tank's size, the grid's numbering and the length
    /// of everything that is read by slot or by cell. Names the first fault.
    pub(crate) fn check(&self) -> Result<(), String> {
        let g = &self.grid;
        g.check()?;
        if g.h != HEIGHT_FINE || g.w != self.cfg.length_cells || !(MIN_LENGTH..=MAX_LENGTH).contains(&g.w) {
            return Err(format!(
                "a format 3 grid of {} x {} cells for a tank {} long (wanted {MIN_LENGTH} to {MAX_LENGTH} x {HEIGHT_FINE})",
                g.w, g.h, self.cfg.length_cells
            ));
        }
        let n = g.n_slots();
        let wrong = |what: &str, got: usize, want: usize| {
            if got == want { Ok(()) } else { Err(format!("{what} has {got} entries, not {want}")) }
        };
        wrong("the light", self.light.cell.len(), g.w * g.h)?;
        for f in Field::ALL {
            wrong(&format!("pore water {}", f.name()), self.pore.f[f as usize].len(), n)?;
        }
        for s in &self.reg.strains {
            wrong(&format!("strain {} in rock and sand", s.id), s.pore_c.len(), n)?;
        }
        if let Some(slot) = self.best_slot.iter().flatten().find(|slot| **slot >= n) {
            return Err(format!("best growth is recorded in slot {slot} of {n}"));
        }
        if !(self.volume_factor.is_finite() && self.volume_factor > 0.0) {
            return Err(format!("the water level is {}", self.volume_factor));
        }
        Ok(())
    }

    /// The tank on environment cells of 6 mm, and what the notes of `reef migrate` say about it.
    ///
    /// 1. The grid's kinds are merged 2 x 2 by the layout's rule (`merge_fine`). A tank of odd
    ///    length gets its last column of cells doubled first, so it grows by 3 mm.
    /// 2. Every cell's matter goes to the 6 mm cell it lies in: what was on a rock surface or in
    ///    sand to the cell's surface or sand slot, what was in a rock inside to its inside (to
    ///    the sand slot where the cell is now sand). Where the 6 mm cell is water, to the nearest
    ///    rock or sand cell (smallest squared distance, ties to the lower slot). This holds for
    ///    every field of the pore water and every strain. Amounts are summed, nothing is scaled.
    /// 3. The open water's amounts, the strains, the ledger, the events, the clock, the
    ///    parameters and the equipment's settings are kept. Pumps at their default places move
    ///    to the new default places, others to the cell they lie in. A best growth recorded in
    ///    a slot follows that slot's matter.
    /// 4. The tank's depth is divided into three layers (`config::ROCK_SHARE` and the others):
    ///    rock and sand are now only as deep as the rock layer, so every amount in them (pore
    ///    water, particles, strains) is multiplied by `ROCK_SHARE` and the rest is booked as
    ///    exported. The open water is larger; its amounts, the strains' free cells among
    ///    them, are scaled to keep the concentrations the saved tank had in its own open
    ///    water, and the difference is booked as imported. Concentrations stay everywhere.
    /// 5. The lamp's moonlight leaves the schedule (`Equipment::upgrade`).
    /// 6. The flow is computed anew. The light and its profile are computed from the lamp at the
    ///    last light step and the open water as saved (all zero if the saved light is).
    pub(crate) fn upgrade(self) -> Result<(crate::world::World, Vec<String>), String> {
        let old = &self.grid;
        let odd = old.w % FINE == 1;
        let fine_w = old.w + odd as usize;
        let fine: Vec<CellKind> =
            (0..fine_w * HEIGHT_FINE).map(|i| old.kind((i % fine_w).min(old.w - 1), i / fine_w)).collect();
        let grid = Grid::new(fine_w / FINE, HEIGHT_CELLS, merge_fine(&fine, fine_w));
        if grid.n_porous() == 0 {
            return Err("the merged tank has neither rock nor sand to hold what the old cells held".into());
        }

        // where each old slot's matter goes
        let mut nearest: Vec<Option<usize>> = vec![None; grid.w * grid.h];
        let mut home_of = |ex: usize, ey: usize| -> usize {
            if let Some(slot) = grid.slot(ex, ey) {
                return slot;
            }
            *nearest[ey * grid.w + ex].get_or_insert_with(|| {
                let dist = |slot: usize| {
                    let (x, y) = grid.slot_xy(slot);
                    (x as i64 - ex as i64).pow(2) + (y as i64 - ey as i64).pow(2)
                };
                (0..grid.n_porous()).min_by_key(|&slot| (dist(slot), slot)).expect("a rock or sand cell")
            })
        };
        let target: Vec<usize> = (0..old.n_slots())
            .map(|slot| {
                let (x, y) = old.cell_of(slot);
                let home = home_of(x / FINE, y / FINE);
                if old.is_inside(slot) { grid.inside_of(home).unwrap_or(home) } else { home }
            })
            .collect();
        let n = grid.n_slots();
        let merged = |amounts: &[f64]| {
            let mut out = vec![0.0; n];
            for (slot, amount) in amounts.iter().enumerate() {
                out[target[slot]] += amount;
            }
            out
        };
        let mut pore = PoreFields { f: std::array::from_fn(|f| merged(&self.pore.f[f])) };
        let mut reg = self.reg;
        for strain in &mut reg.strains {
            strain.pore_c = merged(&strain.pore_c);
            strain.active = vec![false; n.div_ceil(BLOCK)];
        }
        let cfg = WorldConfig { length_cells: grid.w, ..self.cfg };

        // the layers: rock and sand keep `ROCK_SHARE` of what they held
        let mut ledger = self.ledger;
        let mut taken = Elements::default();
        for f in Field::ALL {
            let mut out = 0.0;
            for amount in &mut pore.f[f as usize] {
                let kept = *amount * ROCK_SHARE;
                out += *amount - kept;
                *amount = kept;
            }
            taken.add(field_elements(f).scaled(out));
        }
        for strain in &mut reg.strains {
            let mut out = 0.0;
            for amount in &mut strain.pore_c {
                let kept = *amount * ROCK_SHARE;
                out += *amount - kept;
                *amount = kept;
            }
            taken.add(biomass_elements().scaled(out));
        }
        ledger.exported.add(taken);
        // the open water keeps its concentrations in its new volume
        // and gives the front layer's sand bed its room
        let front = front_bed(&grid);
        let pool_before = old.n_water() as f64 * FINE_M * FINE_M * cfg.depth_m;
        let pool_after = full_pool_m3(&cfg, &grid, front.n_porous());
        let gain = pool_after / pool_before;
        let mut pool = self.pool;
        let mut added = Elements::default();
        for f in Field::ALL {
            let now = pool[f as usize] * gain;
            added.add(field_elements(f).scaled(now - pool[f as usize]));
            pool[f as usize] = now;
        }
        for strain in &mut reg.strains {
            let now = strain.pool_c * gain;
            added.add(biomass_elements().scaled(now - strain.pool_c));
            strain.pool_c = now;
        }
        if gain >= 1.0 {
            ledger.imported.add(added);
        } else {
            ledger.exported.add(added.scaled(-1.0));
        }
        // the front bed comes in as new sand: its pore water is the tank's own water, with the
        // phosphate and silicate new sand starts with; no films
        let params = self.params.upgrade();
        let front_vol = Volumes::of_front(&cfg, &front, &params);
        let conc = pool.map(|a| a / (pool_after * self.volume_factor));
        let mut bed = Elements::default();
        for f in Field::ALL {
            let c = match f {
                Field::Po4 => params.start.sand_po4,
                Field::Si => params.start.sand_si,
                _ if (f as usize) < N_DISSOLVED => conc[f as usize],
                _ => 0.0,
            };
            let amounts = front_vol.pore_water_m3.iter().map(|water| c * water);
            bed.add(field_elements(f).scaled(amounts.clone().sum()));
            pore.f[f as usize].extend(amounts);
        }
        ledger.imported.add(bed);
        let n = n + front.n_slots();
        for strain in &mut reg.strains {
            strain.pore_c.resize(n, 0.0);
            strain.active = vec![false; n.div_ceil(BLOCK)];
        }
        refresh_active(&mut reg);
        let best_slot = self.best_slot.iter().map(|slot| slot.map(|s| target[s])).collect();

        let mut equip = self.equip;
        if equip.pumps == default_pumps(old) {
            equip.pumps = default_pumps(&grid);
        } else {
            for pump in &mut equip.pumps {
                pump.x = (pump.x / FINE).min(grid.w - 1);
                pump.y = (pump.y / FINE).min(grid.h - 1);
            }
        }
        let (equip, schedule_note) = equip.upgrade();
        let flow = compute_flow(&grid, &equip.pumps, params.physics.return_flow, params.physics.mean_flow);

        let dark = self.light.cell.iter().flatten().all(|v| *v == 0.0);
        let (light, light_front, light_profile) = if dark {
            let none = LightField { cell: vec![[0.0; N_BANDS]; grid.w * grid.h * FINE * FINE] };
            (none.clone(), none, vec![[0.0; N_BANDS]; HEIGHT_FINE])
        } else {
            let light_step = self.step.saturating_sub(1) / LIGHT_EVERY * LIGHT_EVERY;
            let top = equip.lamp_output(self.clock.second_of_day(light_step), self.clock.unix_s(light_step));
            let pool_m3 = pool_after * self.volume_factor;
            let conc = pool.map(|a| a / pool_m3);
            (
                compute_light(&FineOf(&grid), &top, &conc, &params),
                compute_light(&FineOf(&front), &top, &conc, &params),
                row_profile(HEIGHT_FINE, &top, &conc, &params),
            )
        };

        let count = |g: &Grid, kind: CellKind| {
            (0..g.n_porous()).filter(|&s| g.kind(g.slot_xy(s).0, g.slot_xy(s).1) == kind).count()
        };
        let mut notes = vec![format!(
            "cells of 3 mm merged into cells of 6 mm: {} rock and {} sand cells became {} rock and {} sand cells",
            count(old, CellKind::Rock),
            count(old, CellKind::Sand),
            count(&grid, CellKind::Rock),
            count(&grid, CellKind::Sand)
        )];
        notes.push(format!(
            "the tank's depth is now divided into front water ({:.0}%), rock ({:.0}%) and back water ({:.0}%): \
             rock and sand hold {} of what they held; the water gained {:.1} litres at its own concentrations; \
             the front layer got a bed of {} sand cells, as new sand in the tank's water",
            FRONT_SHARE * 100.0,
            ROCK_SHARE * 100.0,
            BACK_SHARE * 100.0,
            ROCK_SHARE,
            (pool_after - pool_before) * self.volume_factor * 1000.0,
            front.n_porous()
        ));
        notes.extend(schedule_note);
        if odd {
            notes.push(format!(
                "the tank was {} cells of 3 mm long, an odd number: its last column was doubled and it is 3 mm longer",
                old.w
            ));
        }
        let corals = Corals::new(&cfg);
        let world = crate::world::World {
            cfg,
            step: self.step,
            clock: self.clock,
            grid,
            front,
            flow,
            current: Vec::new(),
            pool,
            pore,
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg,
            equip,
            ledger,
            light,
            light_front,
            light_profile,
            params,
            growth_c: self.growth_c,
            best_amount: self.best_amount,
            best_slot,
            events: self.events,
            corals,
            cache: None,
        };
        Ok((world, notes))
    }

    /// A world of today as a format 3 tank that upgrades back into it: every 6 mm cell split
    /// into four 3 mm cells of its kind as deep as the whole tank, so each quarter holds
    /// `1 / ROCK_SHARE` times a quarter of the slot's amounts; the open water's amounts at the
    /// same concentrations in the old tank's open water. Rock and sand come back exactly, the
    /// open water to rounding; the ledger is copied, so the upgrade's bookings come on top.
    /// Format 3 had no front bed: what `w` holds there is left out, and the upgrade brings a
    /// new bed.
    /// The flow is left at rest (the upgrade computes it anew). Tests write format 3 files
    /// with it.
    #[cfg(test)]
    pub(crate) fn split_from(w: &crate::world::World) -> World {
        let g = &w.grid;
        let fine_w = g.w * FINE;
        let kinds = (0..fine_w * HEIGHT_FINE).map(|i| g.kind(i % fine_w / FINE, i / fine_w / FINE)).collect();
        let fine = Grid::new(fine_w, HEIGHT_FINE, kinds);
        // the 6 mm slot each fine slot is a quarter of
        let whole: Vec<usize> = (0..fine.n_slots())
            .map(|slot| {
                let (x, y) = fine.cell_of(slot);
                let s = g.slot(x / FINE, y / FINE).expect("a quarter of a rock or sand cell");
                if fine.is_inside(slot) { g.inside_of(s).expect("a rock cell") } else { s }
            })
            .collect();
        let quarter = |amounts: &[f64]| {
            whole.iter().map(|&s| amounts[s] / ROCK_SHARE / (FINE * FINE) as f64).collect::<Vec<f64>>()
        };
        let shrink =
            fine.n_water() as f64 * FINE_M * FINE_M * w.cfg.depth_m / full_pool_m3(&w.cfg, g, w.front.n_porous());
        let mut reg = w.reg.clone();
        for strain in &mut reg.strains {
            strain.pool_c *= shrink;
            strain.pore_c = quarter(&strain.pore_c);
            strain.active = vec![false; fine.n_slots().div_ceil(BLOCK)];
        }
        refresh_active(&mut reg);
        // a best growth in a slot is recorded in the first of its quarters
        let first = |s: usize| whole.iter().position(|&q| q == s).expect("every slot has quarters");
        let mut equip = Equipment::from_current(&w.equip);
        equip.pumps = default_pumps(&fine);
        World {
            cfg: WorldConfig { length_cells: fine_w, ..w.cfg.clone() },
            step: w.step,
            clock: w.clock.clone(),
            flow: Flow { speed: vec![0.0; fine_w * HEIGHT_FINE] },
            pool: w.pool.map(|a| a * shrink),
            pore: PoreFields { f: std::array::from_fn(|f| quarter(&w.pore.f[f])) },
            temp_c: w.temp_c,
            volume_factor: w.volume_factor,
            reg,
            equip,
            ledger: w.ledger,
            light: LightField { cell: (0..fine_w * HEIGHT_FINE).map(|i| w.light.cell[i]).collect() },
            light_profile: w.light_profile.clone(),
            params: Params::from_current(&w.params),
            growth_c: w.growth_c.clone(),
            best_amount: w.best_amount.clone(),
            // (format 3 had no front bed: a best growth there is not carried)
            best_slot: w.best_slot.iter().map(|slot| slot.filter(|s| *s < g.n_slots()).map(first)).collect(),
            events: w.events.clone(),
            grid: fine,
        }
    }

    /// This tank as format 2 stored it: each rock cell's inside merged back into its slot.
    /// Tests write format 2 files with it.
    #[cfg(test)]
    pub(crate) fn to_v2(&self) -> super::v2::World {
        let n = self.grid.n_porous();
        let pairs = self.grid.inside_pairs();
        let merged = |v: &[f64]| {
            let mut out = v[..n].to_vec();
            for &(surface, inside) in &pairs {
                out[surface as usize] += v[inside as usize];
            }
            out
        };
        let mut reg = self.reg.clone();
        for strain in &mut reg.strains {
            strain.pore_c = merged(&strain.pore_c);
            strain.active = vec![false; n.div_ceil(BLOCK)];
        }
        refresh_active(&mut reg);
        super::v2::World {
            cfg: self.cfg.clone(),
            step: self.step,
            clock: self.clock.clone(),
            grid: self.grid.to_v2(),
            flow: self.flow.clone(),
            pool: self.pool,
            pore: PoreFields { f: std::array::from_fn(|f| merged(&self.pore.f[f])) },
            temp_c: self.temp_c,
            volume_factor: self.volume_factor,
            reg,
            equip: self.equip.clone(),
            ledger: self.ledger,
            light: self.light.clone(),
            params: (&self.params.clone().upgrade()).into(),
            growth_c: self.growth_c.clone(),
            best_amount: self.best_amount.clone(),
            // a best growth in an inside was, in format 2, in its rock cell's one slot
            best_slot: self.best_slot.iter().map(|slot| slot.map(|s| self.grid.surface_of(s))).collect(),
            events: self.events.clone(),
        }
    }
}
