//! What viewers are sent: built from a world without changing it.

use std::sync::Arc;

use reef_core::carbonate::solve;
use reef_core::config::{DT_S, Layer, STEPS_PER_DAY};
use reef_core::current::{SLABS, slab_shares};
use reef_core::fields::Field;
use reef_core::light::{N_BANDS, band_centre_nm, moon_lit};
use reef_core::strain::{Pigment, pigment_absorption};
use reef_core::{Event, World, WorldConfig};
use serde::Serialize;

use super::corals::{self, ColonyRow, FLOW_FULL_M_S, SpeciesRow};
use super::pictures::{
    Pictures, TAG_ANIMALS, TAG_CORAL_STATE, TAG_CURRENT, TAG_FILMS, TAG_GLASS, TAG_KINDS, TAG_FOOD, TAG_LIGHT, TAG_POLYPS, TAG_SHAPES,
    WIRE_ORDER,
};
use super::wire::PROTOCOL;

/// Films are sent every ten minutes of tank time: when a multiple of this many steps is crossed.
const FILMS_EVERY: u64 = 60;
/// Light is compared with what viewers hold, and sent, at most once a minute of tank time.
const LIGHT_EVERY: u64 = 6;
/// How far one byte of the light must move before the light is sent again (about 1%).
const LIGHT_MOVED: u8 = 2;
/// The largest gain of the light picture: moonlight's brightest bytes (about 5 of 255) are
/// lifted to the top of the range, the darkest night stays dark.
const LIGHT_GAIN_MOST: f64 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Mode {
    Live,
    FastForward {
        done: u32,
        total: u32,
    },
    /// A new tank's run-in (`serve::runin`): the day it is in, the rule's days, the last ended
    /// day's means of ammonia and nitrite in mol/m³ (not a number before the first day ends,
    /// `null` on the wire), the clear days in a row so far and those needed, whether it
    /// ended without success (the tank then stands still), and the diatoms' brown film on the
    /// rock faces at the last ended day and at its most, mg C/m², with the share of its peak it
    /// must have fallen to (`null` on the wire when the rule has no such condition).
    RunIn {
        day: u32,
        min_days: u32,
        max_days: u32,
        tan: f64,
        no2: f64,
        clear_days: u32,
        need_clear_days: u32,
        failed: bool,
        brown: f64,
        brown_peak: f64,
        bloom_fall: f64,
    },
}

/// The state of the tank after one step, as viewers see it.
#[derive(Clone, Debug)]
pub struct Frame {
    pub step: u64,
    /// Tank time of the step.
    pub unix_s: i64,
    pub mode: Mode,
    pub readings: Readings,
    pub strains: Vec<StrainRow>,
    /// The coral colonies, in the order the tank keeps them; the shapes picture's colony
    /// indices point into this list.
    pub colonies: Vec<ColonyRow>,
    /// Channel levels 0..1, after the caps, at `step`: the levels the next step runs with.
    pub lamp: Vec<f64>,
    /// Since the previous frame.
    pub events: Vec<Event>,
    /// Each settled polyp's id (its low 32 bits, as the polyps picture names it) and the id of
    /// its colony, in the order of the polyps picture: an event naming a colony (a sting's
    /// `CoralAttacked`) is so told to be a polyp's.
    pub polyp_colonies: Vec<(u32, u32)>,
    /// The pictures this frame carries and those viewers hold. Kinds: `corals::kinds`. Films:
    /// transmission of the film per band, 255 = clear, slot-major: the 16 bands of slot 0 in the
    /// order of `Hello::band_centres_nm`, then slot 1, and so on; slot `i` is the `i`-th cell of
    /// the rock layer's kinds that is not water (0), counted in row-major order, then slot
    /// `porous + j` the `j`-th of the front layer's kinds that is not water. Light: photon
    /// flux per band, 255 = that band's value at the surface under full lamp. Water: the light in
    /// the cell; rock: the light its surface receives (`World::surface_light`); sand: the light
    /// its film receives (`LightField::at_slot`, 0 with no water beside or above); every byte
    /// times `light_gain`. Cell-major: the 16 bands of cell 0, then cell 1, ...; cell
    /// `y * width + x`, with `y` from the surface (0) down. Shapes, coral state and current:
    /// `corals::shapes`, `corals::state`, `corals::current`.
    pub pictures: Pictures,
    pub storage_error: Option<String>,
    /// Whole seconds the tank is behind real time while it catches up in mode `Live`; 0 on
    /// pace (less than a step behind) and during a fast forward. Set by the simulation thread.
    pub behind_s: u64,
    /// The tank's local time, minutes east of UTC, at this step.
    pub utc_offset_minutes: i32,
    /// When the light was last compared with what viewers hold.
    pub light_checked: u64,
    /// The world's `light_epoch` when the light was last compared: a world that computed its
    /// light anew since (a light step, or a lamp command) has its light compared at once.
    pub light_epoch: u64,
    /// The world's `glass_epoch` when the glass picture was last built: a wipe since sends it
    /// anew at once.
    pub glass_epoch: u64,
    /// The gain of the light picture viewers hold (`light`): its bytes are the light against
    /// the full lamp times this, so that byte / gain is the light on the 0..255 scale.
    pub light_gain: f32,
}

/// Open water readings: `alk` (total alkalinity) in eq/m³, the other dissolved fields in
/// mol/m³, `temp_c` in °C, `ph` on the total scale, `salinity` in PSU. `pom_c` (particles) and
/// `drift_c` (drifting microbes, as the corals' food counts them) in mol C per m³,
/// `omega_arag` the aragonite saturation, `moon_lit` the lit share of the moon's disc, 0 to 1,
/// `larvae_n` the drifting eggs and larvae of all cohorts per m³ of open water.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Readings {
    pub temp_c: f64,
    pub ph: f64,
    pub o2: f64,
    pub tan: f64,
    pub no2: f64,
    pub no3: f64,
    pub po4: f64,
    pub si: f64,
    pub alk: f64,
    pub ca: f64,
    pub mg: f64,
    pub salinity: f64,
    pub pom_c: f64,
    pub drift_c: f64,
    pub omega_arag: f64,
    pub moon_lit: f64,
    pub larvae_n: f64,
    /// Total living coral carbon (tissue + reserve, mol C), additive under protocol 11.
    pub corals_c: f64,
    /// Total living animal carbon (visible, hidden pools, cohorts, mol C), additive under protocol 11.
    pub animals_c: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StrainRow {
    pub id: u32,
    pub parent: Option<u32>,
    pub abilities: u8,
    pub pigment: Pigment,
    /// mol C.
    pub total_c: f64,
    pub born_step: u64,
}

/// An animal species as hello tells it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AnimalSpeciesRow {
    pub name: String,
    pub latin: String,
    /// The body plan's name (`"Swarm"`).
    pub plan: String,
    /// The life stages' names, in the order of the animals picture's `stage`.
    pub stages: Vec<String>,
    /// Whether the shop sells it (a forager whose file says so).
    pub sold: bool,
    /// Kept for wire compatibility; rule species have no starter networks, so always 0.
    pub stock: usize,
    /// Real animals per simulated animal.
    pub represents: u32,
    /// How many simulated animals suit this tank (a sold species: the tank's gross litres over
    /// its litres per head times `represents`, rounded); null for one not sold.
    pub suggested: Option<u32>,
}

/// What a viewer is told once, on connecting.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hello {
    pub protocol: u32,
    pub cfg: WorldConfig,
    pub width: usize,
    pub height: usize,
    /// The edge of a cell in millimetres.
    pub cell_mm: u32,
    /// The coral species of the tank, in the order the tank keeps them.
    pub species: Vec<SpeciesRow>,
    /// The animal species of the tank, in the order the tank keeps them (the animals picture's
    /// `species`).
    pub animal_species: Vec<AnimalSpeciesRow>,
    /// What a current byte of 127 stands for, m/s.
    pub flow_full_m_s: f64,
    /// The slabs the depth is cut into for the current (`reef_core::current::SLABS`).
    pub slabs: usize,
    /// Each slab's share of the depth, from the front glass back; they sum to 1.
    pub slab_share: [f32; SLABS],
    pub band_centres_nm: [f64; N_BANDS],
    /// The edge of a glass tile, environment cells (`reef_core::glass::GLASS_TILE`).
    pub glass_tile: usize,
    /// The holes in the rock: the cell each is centred on, and how wide and how high it is, mm, and
    /// how far its long way leans from level, radians, its right end down.
    pub holes: Vec<(u16, u16, f32, f32, f32)>,
    pub lamp_channels: Vec<String>,
    pub max_viewers: usize,
    /// Seconds of tank time per step.
    pub step_s: u32,
    /// Steps per tank day; a tank day number is `step / steps_per_day`.
    pub steps_per_day: u64,
    /// Photon flux per band at the water surface under the full lamp (all channels at level 1,
    /// caps not applied), µmol/m²/s: what a light byte of 255 stands for.
    pub band_full_umol: [f64; N_BANDS],
    /// `params.light.scatter` and `scatter_reach`, as `LightField::at_slot`, the rock surfaces'
    /// light and the light field use them for light that reaches around rock.
    pub scatter: f64,
    pub scatter_reach: f64,
    /// The tank's local time, minutes east of UTC, when the server started; the current one is
    /// in every frame.
    pub utc_offset_minutes: i32,
}

impl Frame {
    /// The frame for the world as it is now. `previous` is the last frame built, if any.
    pub fn of(world: &World, previous: Option<&Frame>, mode: Mode, events: Vec<Event>) -> Frame {
        Frame::build(world, previous, previous, mode, events)
    }

    /// The frame for the world as it is now, with every picture built anew rather than against
    /// a previous frame (after a rollback, or the first frame on pace after a catch-up or a fast
    /// forward), for viewers who hold `held`'s pictures. The current, which comes with the
    /// aquarium, is sent only if it is not the one they hold.
    pub fn anew(world: &World, held: &Frame, mode: Mode, events: Vec<Event>) -> Frame {
        Frame::build(world, None, Some(held), mode, events)
    }

    /// The frame against `previous`; `held` is the frame whose pictures viewers hold.
    fn build(world: &World, previous: Option<&Frame>, held: Option<&Frame>, mode: Mode, events: Vec<Event>) -> Frame {
        let step = world.step;
        let mut pictures = Pictures::none();
        // a step before the previous frame's means a different run, as after a rollback
        let previous = previous.filter(|p| step >= p.step);
        // Pictures this function does not build are held as before.
        if let Some(p) = previous {
            for tag in WIRE_ORDER {
                pictures.keep(tag, &p.pictures);
            }
        }
        // The kinds change seldom (dead skeleton becoming rock), so they are compared with what
        // viewers hold on every frame that may carry pictures.
        let kinds = corals::kinds(world);
        let kinds_changed = previous.is_none_or(|p| **p.pictures.held(TAG_KINDS) != kinds);
        if kinds_changed {
            pictures.set(TAG_KINDS, Arc::new(kinds));
        }
        // Frames may come at any step (a fast forward, a catch-up), so films come whenever a
        // multiple of sixty was crossed since the previous frame, and again when the step went
        // back, as after a stopped fast forward, and with new kinds, which number them.
        let films_due = previous.is_none_or(|p| step / FILMS_EVERY != p.step / FILMS_EVERY);
        if films_due || kinds_changed {
            pictures.set(TAG_FILMS, Arc::new(films(world)));
        }
        // the glass with the films, and at once after a wipe
        if films_due || kinds_changed || previous.is_some_and(|p| p.glass_epoch != world.glass_epoch) {
            pictures.set(TAG_GLASS, Arc::new(glass(world)));
        }
        // The world recomputes its light field every light step and at once after a lamp
        // command (`World::light_epoch` counts both); the light is compared whenever it was
        // recomputed, and otherwise every LIGHT_EVERY steps (the films on the surfaces change
        // what a surface receives), and judged by what it is, not by the lamp's levels.
        // The gain is that of the light viewers hold, and changes only with a light sent; a
        // gain that moved as much as a byte would (the lamp halved: the same bytes at twice the
        // gain) is a moved light too.
        let (light_checked, light_gain) = match previous {
            Some(p) => {
                if step < p.light_checked + LIGHT_EVERY && world.light_epoch == p.light_epoch {
                    (p.light_checked, p.light_gain)
                } else {
                    let (now, gain) = light(world);
                    let held = p.pictures.held(TAG_LIGHT);
                    let moved = now.len() != held.len()
                        || now.iter().zip(held.iter()).any(|(a, b)| a.abs_diff(*b) >= LIGHT_MOVED)
                        || (gain / p.light_gain - 1.0).abs() >= f32::from(LIGHT_MOVED) / 255.0;
                    if moved {
                        pictures.set(TAG_LIGHT, Arc::new(now));
                        (step, gain)
                    } else {
                        (step, p.light_gain)
                    }
                }
            }
            None => {
                let (now, gain) = light(world);
                pictures.set(TAG_LIGHT, Arc::new(now));
                (step, gain)
            }
        };
        // The corals' pictures are compared with what viewers hold on every frame that may
        // carry pictures, so that a polyp that draws in is seen within a step. The state is
        // read in the order of the shapes, so it comes with new shapes.
        let differs = |tag: u8, bytes: &Vec<u8>| previous.is_none_or(|p| **p.pictures.held(tag) != *bytes);
        let shapes = corals::shapes(world);
        let shapes_changed = differs(TAG_SHAPES, &shapes);
        if shapes_changed {
            pictures.set(TAG_SHAPES, Arc::new(shapes));
        }
        let state = corals::state(world, &full_lamp(world));
        if shapes_changed || differs(TAG_CORAL_STATE, &state) {
            pictures.set(TAG_CORAL_STATE, Arc::new(state));
        }
        // The animals move every step; their picture is compared like the corals'.
        let animals = super::animals::picture(world);
        if differs(TAG_ANIMALS, &animals) {
            pictures.set(TAG_ANIMALS, Arc::new(animals));
        }
        // the polyps are compared the same way
        let polyps = super::polyps::picture(world);
        if differs(TAG_POLYPS, &polyps) {
            pictures.set(TAG_POLYPS, Arc::new(polyps));
        }
        // and the falling food
        let food = super::animals::food_picture(world);
        if differs(TAG_FOOD, &food) {
            pictures.set(TAG_FOOD, Arc::new(food));
        }
        // The current changes once a tank day, when the day's solve of the water takes effect
        // (`World::pending_flow`). It is compared with what viewers hold on every frame that may
        // carry pictures and sent only if it differs: after that step, or when viewers hold
        // another (the step went back, frames started over). A new aquarium, an import or a
        // restore build the server's inner parts anew, so their first frame sends it; a viewer
        // that connects is sent the pictures last sent, the current among them.
        let current = corals::current(world);
        match held {
            Some(h) if **h.pictures.held(TAG_CURRENT) == current => pictures.keep(TAG_CURRENT, &h.pictures),
            _ => pictures.set(TAG_CURRENT, Arc::new(current)),
        }
        Frame::assemble(world, mode, events, pictures, light_checked, light_gain, world.light_epoch, world.glass_epoch)
    }

    /// The frame for the world as it is now, carrying no pictures and computing none: viewers
    /// keep what `held` says they hold (its held pictures, `light_checked` and `light_gain`).
    /// The next frame with pictures is to be built against `held`, so that a films boundary
    /// crossed meanwhile is still sent.
    pub fn without_pictures(world: &World, mode: Mode, events: Vec<Event>, held: &Frame) -> Frame {
        let mut pictures = Pictures::none();
        for tag in WIRE_ORDER {
            pictures.keep(tag, &held.pictures);
        }
        Frame::assemble(
            world,
            mode,
            events,
            pictures,
            held.light_checked,
            held.light_gain,
            held.light_epoch,
            held.glass_epoch,
        )
    }

    fn assemble(
        world: &World,
        mode: Mode,
        events: Vec<Event>,
        pictures: Pictures,
        light_checked: u64,
        light_gain: f32,
        light_epoch: u64,
        glass_epoch: u64,
    ) -> Frame {
        let step = world.step;
        let equip = &world.equip;
        let lamp = equip.lamp_levels(world.clock.second_of_day(step), world.clock.unix_s(step));
        Frame {
            step,
            unix_s: world.clock.start_unix_s + step as i64 * DT_S as i64,
            mode,
            readings: readings(world),
            strains: world
                .reg
                .strains
                .iter()
                .map(|s| StrainRow {
                    id: s.id,
                    parent: s.parent,
                    abilities: s.abilities,
                    pigment: s.pigment,
                    total_c: s.total_c(),
                    born_step: s.born_step,
                })
                .collect(),
            colonies: corals::colonies(world),
            lamp,
            events,
            polyp_colonies: world.animals.polyps.iter().filter(|p| !p.adrift).map(|p| (p.id as u32, p.colony)).collect(),
            pictures,
            storage_error: None,
            behind_s: 0,
            utc_offset_minutes: world.clock.utc_offset_min,
            light_checked,
            light_gain,
            light_epoch,
            glass_epoch,
        }
    }
}

/// Drifting eggs and larvae of all cohorts per m³ of the open water; 0 while none drift.
fn larvae_n(world: &World) -> f64 {
    let n: f64 = world.animals.water.cohorts.iter().map(|c| c.eggs + c.larvae).sum();
    if n <= 0.0 {
        return 0.0;
    }
    let m3 = world.volumes().pool_m3;
    if m3 > 0.0 { n / m3 } else { 0.0 }
}

fn readings(world: &World) -> Readings {
    let c = world.conc_pool();
    let p = &world.params.physics;
    let at = |f: Field| c[f as usize];
    let carbonate = solve(at(Field::Dic), at(Field::Alk), at(Field::Ca), world.temp_c, p.salinity, p.rho_sw);
    Readings {
        temp_c: world.temp_c,
        ph: carbonate.ph_total,
        o2: at(Field::O2),
        tan: at(Field::Tan),
        no2: at(Field::No2),
        no3: at(Field::No3),
        po4: at(Field::Po4),
        si: at(Field::Si),
        alk: at(Field::Alk),
        ca: at(Field::Ca),
        mg: at(Field::Mg),
        salinity: p.salinity,
        pom_c: at(Field::PomC),
        drift_c: world.held_water().drift_c,
        omega_arag: carbonate.omega_arag,
        moon_lit: moon_lit(world.clock.unix_s(world.step)),
        larvae_n: larvae_n(world),
        corals_c: world.corals.colonies.iter().filter(|c| c.alive).map(|c| c.tissue_c() + c.reserve_c).sum::<f64>()
            + world.corals.adrift.iter().map(|p| p.host_c + p.sym_c + p.reserve_c).sum::<f64>(),
        animals_c: world.animals.list.iter().map(|a| a.carbon()).sum::<f64>()
            + world.animals.foragers.iter().map(|f| f.carbon()).sum::<f64>()
            + world.animals.pools.iter().map(|p| p.carbon()).sum::<f64>()
            + world.animals.water.cohorts.iter().map(|c| c.carbon()).sum::<f64>(),
    }
}

/// Transmission of the film drawn on every porous cell, per band: `exp(-a C / A)` summed over
/// the strains there. For a rock cell `C` is what lives on its face and `A` the face's area
/// (`Volumes::face_m2_of_cell`): its back and inside are never seen. For sand `C` is the
/// slot's own and `A` the slot's face area. One entry per porous slot, in slot order; then one
/// per porous slot of the front layer (its sand), its slot's own over the front layer's face
/// area.
fn films(world: &World) -> Vec<u8> {
    let grid = &world.grid;
    let n = grid.n_porous();
    let (sand_area, face_area) = (world.cfg.face_m2_of(Layer::Rock), world.volumes().face_m2_of_cell);
    let front_area = world.cfg.face_m2_of(Layer::Front);
    // per porous slot, the slot that is drawn and the area its film spreads over; the front
    // layer's slots are numbered on from the slice's
    let base = grid.n_slots();
    let drawn: Vec<(usize, f64)> = (0..n)
        .map(|s| grid.face_of(s).map_or((s, sand_area), |face| (face, face_area)))
        .chain((0..world.front.n_porous()).map(|s| (base + s, front_area)))
        .collect();
    let mut depth = vec![[0.0f64; N_BANDS]; drawn.len()];
    for s in world.reg.strains.iter().filter(|s| s.pigment != Pigment::None) {
        let a = pigment_absorption(s.pigment, &world.params);
        for (d, &(slot, area)) in depth.iter_mut().zip(&drawn) {
            let c = s.pore_c[slot];
            if c > 0.0 {
                for b in 0..N_BANDS {
                    d[b] += a[b] as f64 * c / area;
                }
            }
        }
    }
    depth.iter().flat_map(|d| d.map(|v| to_byte((-v).exp()))).collect()
}

/// Transmission of the film on each tile of the front glass, per band: `exp(-a C / A)` summed
/// over the pigmented strains on the tile, `A` its open area (`glass::open_share` of a full
/// tile's). One entry per tile, in tile order (`reef_core::glass`); a tile with no open water
/// behind it is clear.
fn glass(world: &World) -> Vec<u8> {
    use reef_core::glass::{n_tiles, open_share, tile_area_m2};
    let base = world.glass_base();
    let areas: Vec<f64> = (0..n_tiles(world.grid.w, world.grid.h))
        .map(|t| open_share(&world.front, None, t) * tile_area_m2(&world.cfg))
        .collect();
    let mut depth = vec![[0.0f64; N_BANDS]; areas.len()];
    for s in world.reg.strains.iter().filter(|s| s.pigment != Pigment::None) {
        let a = pigment_absorption(s.pigment, &world.params);
        for (t, d) in depth.iter_mut().enumerate() {
            let c = s.pore_c[base + t];
            if c > 0.0 && areas[t] > 0.0 {
                for b in 0..N_BANDS {
                    d[b] += a[b] as f64 * c / areas[t];
                }
            }
        }
    }
    depth.iter().flat_map(|d| d.map(|v| to_byte((-v).exp()))).collect()
}

/// Photon flux per band at the surface with every channel at level 1, caps not applied.
/// What the picture calls full light: the photon flux per band at the surface of the tank's
/// lamp with every channel at full power, at the greatest strength the key holder can set
/// (`light::LAMP_STRENGTH_MAX`), whatever its strength now. It does not follow the strength,
/// so the view's exposure is fixed and a stronger lamp shows brighter; and no light in the
/// tank is above it, so a picture's gain is never below 1.
fn full_lamp(world: &World) -> [f64; N_BANDS] {
    let lamp = &world.equip.lamp;
    let now = lamp.output(&vec![1.0; lamp.channels.len()]);
    let strength = lamp.strength();
    let factor = if strength > 0.0 { reef_core::light::LAMP_STRENGTH_MAX / strength } else { 1.0 };
    now.map(|v| v * factor)
}

/// Light in every cell of 6 mm, per band, relative to that band at the surface under the full
/// lamp: for water the mean of the light field's fine cells in it (`World::light_cells`), for
/// rock and sand the light its drawn films receive
/// (`World::surface_light`: a rock cell's face, lit from the water in front of it as well;
/// sand as `LightField::at_slot`, none where no water touches it). Times a gain, which is
/// returned with the bytes: the one that makes the largest value 255, at least 1 (light at or
/// above the full lamp's somewhere, and a dark picture) and at most `LIGHT_GAIN_MOST`, so that
/// moonlight uses the whole byte range.
fn light(world: &World) -> (Vec<u8>, f32) {
    let relative = relative_light(world);
    let most = relative.iter().fold(0.0f64, |m, v| m.max(*v));
    let gain = if most > 0.0 { (1.0 / most).clamp(1.0, LIGHT_GAIN_MOST) as f32 } else { 1.0 };
    (relative.iter().map(|v| to_byte(v * gain as f64)).collect(), gain)
}

/// The light of the light picture before its gain: per cell and band, against that band at
/// the surface under the full lamp (1 = full).
fn relative_light(world: &World) -> Vec<f64> {
    let full = full_lamp(world);
    let scale = full.map(|v| if v > 0.0 { 1.0 / v } else { 0.0 });
    let surface = world.surface_light();
    let grid = &world.grid;
    let w = grid.w;
    world
        .light_cells()
        .cell
        .iter()
        .enumerate()
        .flat_map(|(cell, c)| {
            let drawn = grid.slot(cell % w, cell / w).map(|slot| grid.face_of(slot).unwrap_or(slot));
            let c = drawn.map_or(c, |slot| &surface[slot]);
            std::array::from_fn::<f64, N_BANDS, _>(|b| c[b] as f64 * scale[b])
        })
        .collect()
}

/// 0..1 as 0..255.
pub(super) fn to_byte(v: f64) -> u8 {
    (v * 255.0).round().clamp(0.0, 255.0) as u8
}

pub fn hello(world: &World, max_viewers: usize) -> Hello {
    Hello {
        protocol: PROTOCOL,
        cfg: world.cfg.clone(),
        width: world.grid.w,
        height: world.grid.h,
        cell_mm: (reef_core::config::CELL_M * 1000.0).round() as u32,
        species: corals::species(world),
        animal_species: world
            .animals
            .defs
            .iter()
            .map(|d| AnimalSpeciesRow {
                name: d.name.clone(),
                latin: d.latin.clone(),
                plan: format!("{:?}", d.plan),
                stages: d.stages.iter().map(|s| s.name.clone()).collect(),
                sold: d.forager.as_ref().is_some_and(|f| f.sold),
                stock: 0,
                represents: d.represents,
                suggested: crate::serve::inspect::suggested_sim_animals(world, d),
            })
            .collect(),
        flow_full_m_s: FLOW_FULL_M_S,
        slabs: SLABS,
        slab_share: slab_shares().map(|s| s as f32),
        band_centres_nm: std::array::from_fn(band_centre_nm),
        glass_tile: reef_core::glass::GLASS_TILE,
        holes: world.rock_holes().iter().map(|h| (h.x, h.y, h.wide_mm, h.high_mm, h.lean)).collect(),
        lamp_channels: world.equip.lamp.channels.iter().map(|c| c.name.clone()).collect(),
        max_viewers,
        step_s: DT_S as u32,
        steps_per_day: STEPS_PER_DAY,
        band_full_umol: full_lamp(world),
        scatter: world.params.light.scatter,
        scatter_reach: 0.0,
        utc_offset_minutes: world.clock.utc_offset_min,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve::pictures::{TAG_CORAL_STATE, TAG_CURRENT, TAG_SHAPES};

    fn world() -> World {
        crate::test_world::small(3, 0)
    }

    #[test]
    fn the_glass_picture_has_one_entry_per_tile() {
        let w = world();
        let g = glass(&w);
        assert_eq!(g.len(), reef_core::glass::n_tiles(w.grid.w, w.grid.h) * N_BANDS);
        assert!(g.iter().all(|&b| b == 255), "bare glass is clear");
        let h = hello(&w, 1);
        assert_eq!(h.glass_tile, reef_core::glass::GLASS_TILE);
    }

    #[test]
    fn a_film_on_the_glass_darkens_its_tile() {
        let mut w = world();
        let photo = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        let base = w.glass_base();
        w.reg.strains[photo].pore_c[base] = 1e-4;
        let g = glass(&w);
        assert!(g[..N_BANDS].iter().any(|&b| b < 255), "tile 0 is tinted");
        assert!(g[N_BANDS..].iter().all(|&b| b == 255), "the others are clear");
        // a closed tile sends clear glass, whatever is booked there
        let closed = (0..reef_core::glass::n_tiles(w.grid.w, w.grid.h))
            .find(|&t| reef_core::glass::open_share(&w.front, None, t) == 0.0)
            .unwrap();
        w.reg.strains[photo].pore_c[base + closed] = 1e-4;
        assert!(glass(&w)[closed * N_BANDS..(closed + 1) * N_BANDS].iter().all(|&b| b == 255));
    }

    #[test]
    fn glass_comes_with_the_films() {
        let w = world();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert!(f.pictures.sent(TAG_GLASS).is_some() && f.pictures.sent(TAG_FILMS).is_some());
    }

    #[test]
    fn the_glass_comes_on_the_frame_after_a_wipe() {
        let mut w = world();
        w.step = 1;
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        w.step = 2;
        let quiet = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        assert!(quiet.pictures.sent(TAG_GLASS).is_none(), "no glass between films");
        w.apply(reef_core::equipment::Command::WipeGlass {}).unwrap();
        w.step = 3;
        let after = Frame::of(&w, Some(&quiet), Mode::Live, Vec::new());
        assert!(after.pictures.sent(TAG_GLASS).is_some(), "the wiped glass is shown at once");
        assert!(after.pictures.sent(TAG_FILMS).is_none());
        w.step = 4;
        let next = Frame::of(&w, Some(&after), Mode::Live, Vec::new());
        assert!(next.pictures.sent(TAG_GLASS).is_none(), "and only once");
    }

    /// Frames for `steps` in order, each built on the one before.
    fn chain(world: &mut World, steps: impl IntoIterator<Item = u64>) -> Vec<Frame> {
        let mut frames: Vec<Frame> = Vec::new();
        for s in steps {
            world.step = s;
            let f = Frame::of(world, frames.last(), Mode::Live, Vec::new());
            frames.push(f);
        }
        frames
    }

    /// As `chain`, with the light field and its row profile recomputed as the world's step does:
    /// every sixth step, for the lamp at that step. Much faster than stepping.
    fn chain_lit(world: &mut World, steps: impl IntoIterator<Item = u64>) -> Vec<Frame> {
        let mut frames: Vec<Frame> = Vec::new();
        for s in steps {
            if s > 0 && (s - 1).is_multiple_of(6) {
                let top = world.lamp_at(s - 1);
                world.relight(&top);
            }
            world.step = s;
            let f = Frame::of(world, frames.last(), Mode::Live, Vec::new());
            frames.push(f);
        }
        frames
    }

    #[test]
    fn frames_can_be_shared_between_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<Frame>();
        shared::<Hello>();
    }

    #[test]
    fn building_a_frame_does_not_change_the_world() {
        let mut w = crate::test_world::corals(3);
        w.step();
        let before = w.to_bytes();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        let _ = Frame::of(&w, Some(&first), Mode::FastForward { done: 1, total: 2 }, Vec::new());
        assert_eq!(w.to_bytes(), before);
    }

    #[test]
    fn readings_count_drifting_eggs_and_larvae() {
        let mut w = world();
        assert_eq!(readings(&w).larvae_n, 0.0, "none until a snail spawns");
        let dials = reef_core::animal::rule::starting_dials(&w.animals.defs[1].dials);
        w.animals.water.cohorts.push(reef_core::animal::Cohort {
            species: 1,
            mother: 0,
            dials,
            signature: [0.0; reef_core::animal::species::SCENT_LEN],
            eggs: 1000.0,
            larvae: 500.0,
            c_each: 1e-9,
            age_s: 0.0,
            settled: 0.0,
            parents: None,
        });
        let r = readings(&w);
        assert!((r.larvae_n - 1500.0 / w.volumes().pool_m3).abs() <= 1e-9 * r.larvae_n, "{}", r.larvae_n);
    }

    #[test]
    fn a_frame_reads_the_tank() {
        let w = world();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(f.step, 0);
        assert_eq!(f.unix_s, 0);
        assert_eq!(f.strains.len(), w.reg.strains.len());
        assert_eq!(f.strains[0].id, w.reg.strains[0].id);
        assert_eq!(f.strains[0].total_c, w.reg.strains[0].total_c());
        assert_eq!(f.lamp.len(), w.equip.lamp.channels.len());
        let r = &f.readings;
        assert!(r.ph > 7.5 && r.ph < 8.6, "pH {}", r.ph);
        assert_eq!(r.salinity, w.params.physics.salinity);
        assert_eq!(r.o2, w.conc_pool()[Field::O2 as usize]);
        assert_eq!(r.temp_c, w.temp_c);
        assert_eq!(r.pom_c, w.conc_pool()[Field::PomC as usize]);
        assert!(r.drift_c > 0.0);
        assert_eq!(r.drift_c, w.held_water().drift_c);
        assert!((2.0..6.0).contains(&r.omega_arag), "omega {}", r.omega_arag);
        assert_eq!(r.moon_lit, moon_lit(0));
        assert!((0.0..=1.0).contains(&r.moon_lit));
        assert!(r.corals_c >= 0.0 && r.animals_c >= 0.0);
    }

    #[test]
    fn films_come_with_the_first_frame_and_every_sixty_steps() {
        let mut w = world();
        let frames = chain(&mut w, 5..=130);
        let with: Vec<u64> = frames.iter().filter(|f| f.pictures.sent(TAG_FILMS).is_some()).map(|f| f.step).collect();
        assert_eq!(with, vec![5, 60, 120]);
        assert_eq!(
            frames[0].pictures.sent(TAG_FILMS).unwrap().len(),
            (w.grid.n_porous() + w.front.n_porous()) * N_BANDS
        );
    }

    fn with_films(frames: &[Frame]) -> Vec<u64> {
        frames.iter().filter(|f| f.pictures.sent(TAG_FILMS).is_some()).map(|f| f.step).collect()
    }

    #[test]
    fn films_come_where_a_multiple_of_sixty_is_crossed_between_frames() {
        // frames at arbitrary steps, as in a fast forward or a catch-up
        let mut w = world();
        let frames = chain(&mut w, [0, 59, 61, 100, 400, 410, 410]);
        assert_eq!(with_films(&frames), vec![0, 61, 400]);
        // what viewers hold is the films of the last frame that carried them
        for f in &frames {
            let last = frames.iter().rfind(|g| g.step <= f.step && g.pictures.sent(TAG_FILMS).is_some()).unwrap();
            assert!(Arc::ptr_eq(f.pictures.held(TAG_FILMS), last.pictures.sent(TAG_FILMS).unwrap()), "step {}", f.step);
        }
    }

    #[test]
    fn films_are_resent_when_the_step_goes_back() {
        let mut w = world();
        let mut frames = chain(&mut w, [0, 61, 100]);
        // within the same sixty steps, but earlier: as after a stopped fast forward
        w.step = 70;
        frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        assert_eq!(with_films(&frames), vec![0, 61, 70]);
        assert!(Arc::ptr_eq(frames[3].pictures.held(TAG_FILMS), frames[3].pictures.sent(TAG_FILMS).unwrap()));
    }

    fn with_kinds(frames: &[Frame]) -> Vec<u64> {
        frames.iter().filter(|f| f.pictures.sent(TAG_KINDS).is_some()).map(|f| f.step).collect()
    }

    #[test]
    fn kinds_come_with_the_first_frame_and_not_again() {
        let mut w = world();
        let frames = chain(&mut w, [0, 1, 59, 61, 130]);
        assert_eq!(with_kinds(&frames), vec![0]);
        assert_eq!(**frames[0].pictures.sent(TAG_KINDS).unwrap(), corals::kinds(&w));
        // what viewers hold is the first frame's, the same allocation
        for f in &frames {
            assert!(Arc::ptr_eq(f.pictures.held(TAG_KINDS), frames[0].pictures.held(TAG_KINDS)), "step {}", f.step);
        }
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &frames[4]);
        assert!(Arc::ptr_eq(bare.pictures.held(TAG_KINDS), frames[0].pictures.held(TAG_KINDS)));
    }

    #[test]
    fn kinds_are_resent_when_the_step_goes_back() {
        let mut w = world();
        let mut frames = chain(&mut w, [0, 61, 100]);
        w.step = 70;
        frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        assert_eq!(with_kinds(&frames), vec![0, 70]);
    }

    #[test]
    fn kinds_follow_skeleton_that_became_rock() {
        use reef_core::grid::CellKind;
        let mut w = world();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        let g = &w.grid;
        let water = (0..g.w * g.h).map(|i| (i % g.w, i / g.w)).find(|&(x, y)| g.kind(x, y) == CellKind::Water).unwrap();
        w.grid = w.grid.with_rock_at(&[water]).0;
        // (the strains as many slots as the layers now have: the front layer's come last)
        let n = w.n_slots();
        w.reg.strains.iter_mut().for_each(|s| s.pore_c.resize(n, 0.0));
        w.step = 1;
        let next = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        let kinds = next.pictures.sent(TAG_KINDS).expect("the new kinds are sent");
        assert_eq!(kinds[water.1 * w.grid.w + water.0], 1);
        assert_eq!(**kinds, corals::kinds(&w));
        // the films, numbered by the kinds, come with them
        assert_eq!(next.pictures.sent(TAG_FILMS).unwrap().len(), (w.grid.n_porous() + w.front.n_porous()) * N_BANDS);
        // unchanged again: not sent
        w.step = 2;
        let after = Frame::of(&w, Some(&next), Mode::Live, Vec::new());
        assert!(after.pictures.sent(TAG_KINDS).is_none());
        assert!(Arc::ptr_eq(after.pictures.held(TAG_KINDS), kinds));
    }

    #[test]
    fn frames_without_pictures_keep_every_picture_held() {
        let w = world();
        let mut held = Frame::of(&w, None, Mode::Live, Vec::new());
        for tag in WIRE_ORDER {
            held.pictures.set(tag, Arc::new(vec![tag]));
        }
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &held);
        assert!(!bare.pictures.any_sent());
        for tag in WIRE_ORDER {
            assert!(Arc::ptr_eq(bare.pictures.held(tag), held.pictures.held(tag)), "tag {tag}");
        }
    }

    #[test]
    fn coral_state_comes_only_when_it_changed() {
        let mut w = crate::test_world::corals(3);
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        for tag in [TAG_SHAPES, TAG_CORAL_STATE, TAG_CURRENT] {
            assert!(first.pictures.sent(tag).is_some(), "the first frame carries tag {tag}");
        }
        w.step = 1;
        let same = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        for tag in [TAG_SHAPES, TAG_CORAL_STATE, TAG_CURRENT] {
            assert!(same.pictures.sent(tag).is_none(), "tag {tag} unchanged");
            assert!(Arc::ptr_eq(same.pictures.held(tag), first.pictures.held(tag)), "tag {tag}");
        }
        // polyps that draw in
        let k = w.corals.colonies[1].cells.iter().position(|c| c.host_c > 0.0).unwrap();
        w.corals.colonies[1].cells[k].ext = 0.5;
        w.step = 2;
        let moved = Frame::of(&w, Some(&same), Mode::Live, Vec::new());
        assert!(moved.pictures.sent(TAG_SHAPES).is_none());
        assert!(moved.pictures.sent(TAG_CURRENT).is_none());
        assert_eq!(**moved.pictures.sent(TAG_CORAL_STATE).unwrap(), corals::state(&w, &full_lamp(&w)));
        assert_eq!(moved.pictures.sent_tags(), vec![TAG_CORAL_STATE]);
        // a frame without pictures keeps them held
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &moved);
        assert!(Arc::ptr_eq(bare.pictures.held(TAG_CORAL_STATE), moved.pictures.held(TAG_CORAL_STATE)));
    }

    #[test]
    fn the_animals_come_when_they_moved() {
        let mut w = world();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(**first.pictures.sent(TAG_ANIMALS).unwrap(), super::super::animals::picture(&w));
        w.step = 1;
        let same = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        assert!(same.pictures.sent(TAG_ANIMALS).is_none());
        assert!(Arc::ptr_eq(same.pictures.held(TAG_ANIMALS), first.pictures.held(TAG_ANIMALS)));
        w.animals.list[0].x += 1.0;
        w.step = 2;
        let moved = Frame::of(&w, Some(&same), Mode::Live, Vec::new());
        assert_eq!(moved.pictures.sent_tags(), vec![TAG_ANIMALS]);
    }

    #[test]
    fn shapes_come_before_state() {
        let mut w = crate::test_world::corals(3);
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(first.pictures.sent_tags(), WIRE_ORDER.to_vec());
        // a new frag: new shapes, and the state that is read in their order
        let (x, y) = crate::test_world::frag_site(&w, 0, Layer::Rock, 0, 0);
        w.add_frag(0, 1, Layer::Rock, x, y).unwrap();
        w.step = 1;
        let next = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        let tags = next.pictures.sent_tags();
        let at = |t: u8| tags.iter().position(|x| *x == t).unwrap_or_else(|| panic!("tag {t} in {tags:?}"));
        assert!(at(TAG_SHAPES) < at(TAG_CORAL_STATE), "{tags:?}");
        assert_eq!(**next.pictures.sent(TAG_SHAPES).unwrap(), corals::shapes(&w));
        assert_eq!(next.colonies.len(), 4);
    }

    #[test]
    fn every_picture_but_an_unchanged_current_is_resent_when_the_step_goes_back() {
        let mut w = crate::test_world::corals(3);
        let mut frames = chain(&mut w, [0, 61, 100]);
        assert!(frames[2].pictures.sent_tags().is_empty());
        w.step = 70;
        frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        let all_but_the_current: Vec<u8> = WIRE_ORDER.into_iter().filter(|t| *t != TAG_CURRENT).collect();
        assert_eq!(frames[3].pictures.sent_tags(), all_but_the_current);
    }

    #[test]
    fn a_frame_lists_the_colonies() {
        let w = crate::test_world::corals(3);
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(f.colonies, corals::colonies(&w));
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &f);
        assert_eq!(bare.colonies, f.colonies);
        assert!(Frame::of(&world(), None, Mode::Live, Vec::new()).colonies.is_empty());
    }

    /// Measures, by hand, the time of a frame on a tank filled with corals up to
    /// `coral.max_patches`: `cargo test --release -p reef frame_time_at_the_cap -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore = "a measurement: fills a tank with corals (about ten seconds) and times frames"]
    fn frame_time_at_the_cap() {
        use std::time::Instant;
        // longer than the reference tank (216 cells), whose rock holds about 17,000 patches
        let cfg = WorldConfig { length_cells: 300, ..WorldConfig::reference(7) };
        let mut w = World::create(cfg, reef_core::Params::default_params(), 12 * 3600).unwrap();
        let cap = w.params.coral.max_patches;
        let t0 = Instant::now();
        'fill: for layer in [Layer::Front, Layer::Rock] {
            let (fw, fh) = (w.corals.occ[layer as usize].w, w.corals.occ[layer as usize].h);
            for species in [1, 0] {
                for y in 1..fh {
                    for x in 0..fw {
                        if w.corals.can_place([&w.grid, &w.front], species, layer, x, y, &w.params).is_ok() {
                            w.add_frag(species, 0, layer, x, y).unwrap();
                            if w.corals.n_patches() + 12 > cap {
                                break 'fill;
                            }
                        }
                    }
                }
            }
        }
        // The frags alone do not reach the cap: the soft ones grow, as well fed, until it is
        // reached (rows and new stalks, `soft::reshape`), all their cells full of tissue.
        for round in 0..400u64 {
            if w.corals.n_patches() >= cap {
                break;
            }
            let cs = &mut w.corals;
            for c in cs.colonies.iter_mut() {
                let sp = &cs.species[c.species as usize];
                let Some(so) = &sp.soft else { continue };
                let (grid, behind, light) = match c.layer {
                    Layer::Rock => (&w.grid, None, &w.light),
                    Layer::Front => (&w.front, Some(&w.grid), &w.light_front),
                };
                c.cells[0].host_c += 1e3;
                let occ = &mut cs.occ[c.layer as usize];
                let _ = reef_core::coral::soft::reshape(c, occ, grid, behind, &w.cfg, light, sp, 1, round, 3);
                let full = reef_core::coral::soft::cell_c(c.depth_m, so);
                c.cells.iter_mut().for_each(|cell| cell.host_c = full);
            }
        }
        w.shape_changed(Layer::Rock, &[]);
        w.shape_changed(Layer::Front, &[]);
        let top = w.lamp_at(w.step);
        w.relight(&top);
        let (patches, colonies) = (w.corals.n_patches(), w.corals.colonies.len());
        println!("{patches} patches in {colonies} colonies, placed in {:?}", t0.elapsed());
        let t = Instant::now();
        let mut prev = Frame::of(&w, None, Mode::Live, Vec::new());
        println!("first frame {:?}", t.elapsed());
        let n = 20;
        let mut total = std::time::Duration::ZERO;
        let mut bare = std::time::Duration::ZERO;
        for i in 0..n {
            w.step += 1;
            // polyps that move, so that the state is sent
            w.corals.colonies[i].cells[0].ext = 0.5;
            let t = Instant::now();
            let f = Frame::of(&w, Some(&prev), Mode::Live, Vec::new());
            total += t.elapsed();
            let t = Instant::now();
            let _ = Frame::without_pictures(&w, Mode::Live, Vec::new(), &f);
            bare += t.elapsed();
            prev = f;
        }
        println!("Frame::of mean {:?}, without_pictures mean {:?}", total / n as u32, bare / n as u32);
        let t = Instant::now();
        let _ = corals::colonies(&w);
        println!("colony rows {:?}", t.elapsed());
        let t = Instant::now();
        let _ = corals::state(&w, &full_lamp(&w));
        println!("coral state {:?}", t.elapsed());
    }

    #[test]
    fn hello_names_the_species() {
        let w = world();
        let h = hello(&w, 20);
        assert_eq!(h.species.len(), 4);
        let mont = h.species.iter().find(|s| s.name == "montipora_capricornis").expect("Montipora");
        assert_eq!(mont.plan, reef_core::coral::species::BodyPlan::StonyPlating);
        assert_eq!(mont.forms.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["orange", "green", "purple"]);
        let poc = h.species.iter().find(|s| s.name == "pocillopora_damicornis").expect("Pocillopora");
        assert_eq!(poc.latin, "Pocillopora damicornis");
        assert_eq!(poc.plan, reef_core::coral::species::BodyPlan::StonyBranching);
        assert_eq!(poc.forms.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["pink", "green", "brown"]);
        assert_eq!(poc.sym_c_m2_max, 0.25);
        let def = w.corals.species.iter().find(|s| s.name == poc.name).unwrap();
        assert_eq!(poc.host_c_m2, def.body.host_c_m2);
        assert_eq!(poc.forms[0].pigments, def.forms[0].pigments);
        assert_eq!(h.flow_full_m_s, 1.0);
    }

    #[test]
    fn light_is_resent_only_when_the_lamp_moves() {
        let mut w = world();
        // dawn: the lamp ramps up from eight to ten
        let dawn = chain_lit(&mut w, 2880..=3600);
        let lit: Vec<u64> = dawn.iter().filter(|f| f.pictures.sent(TAG_LIGHT).is_some()).map(|f| f.step).collect();
        assert!(lit.len() > 10, "{lit:?}");
        // after the first frame, light is sent only when the world computed its light anew,
        // at most once per light step
        assert!(lit[1..].windows(2).all(|p| p[1] - p[0] >= LIGHT_EVERY), "{lit:?}");
        assert_eq!(dawn[0].pictures.sent(TAG_LIGHT).unwrap().len(), w.grid.w * w.grid.h * N_BANDS);
        // steady noon, once the light field has caught up with the full lamp: only the first frame
        chain_lit(&mut w, 4300..4320);
        let noon = chain_lit(&mut w, 4320..=4500);
        let lit: Vec<u64> = noon.iter().filter(|f| f.pictures.sent(TAG_LIGHT).is_some()).map(|f| f.step).collect();
        assert_eq!(lit, vec![4320]);
    }

    #[test]
    fn light_is_resent_when_the_step_goes_back() {
        let mut w = world();
        let noon = chain_lit(&mut w, 4320..=4400);
        // the same lamp, earlier: as after a rollback
        let back = chain_lit(&mut w, [4390]);
        let f = Frame::of(&w, noon.last(), Mode::Live, Vec::new());
        assert!(f.pictures.sent(TAG_LIGHT).is_some());
        assert_eq!(f.pictures.sent(TAG_LIGHT), back[0].pictures.sent(TAG_LIGHT));
        assert_eq!(f.light_checked, 4390);
    }

    /// The light a viewer holds after these frames: the last one sent.
    fn held(frames: &[Frame]) -> Arc<Vec<u8>> {
        frames.iter().rev().find_map(|f| f.pictures.sent(TAG_LIGHT).cloned()).expect("the first frame carries light")
    }

    #[test]
    fn a_lamp_change_between_recomputes_reaches_the_viewer() {
        // noon, lamp steady
        let mut w = noon_world();
        let mut frames = vec![Frame::of(&w, None, Mode::Live, Vec::new())];
        for _ in 0..9 {
            w.step();
            frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        }
        // mid interval: the light field is still the one computed at step 6
        assert_eq!(w.step % 6, 3);
        for channel in 0..4 {
            w.apply(reef_core::Command::SetLampLevelCap { channel, cap: 0.5 }).unwrap();
        }
        let changed = w.step;
        for _ in 0..12 {
            w.step();
            frames.push(Frame::of(&w, frames.last(), Mode::Live, Vec::new()));
        }
        // the command relights the world at once, and the very next frame carries the light
        let next = frames.iter().find(|f| f.step == changed + 1).unwrap();
        assert!(next.pictures.sent(TAG_LIGHT).is_some(), "the light is sent with the next frame");
        // what the viewer holds is the light as it is now, with its gain
        let last = frames.last().unwrap();
        assert_eq!(((*held(&frames)).clone(), last.light_gain), light(&w));
    }

    #[test]
    fn light_is_scaled_to_the_full_lamp_at_its_greatest_strength() {
        let mut w = world();
        // the lamp at its greatest strength, every channel full: the picture's reference
        w.apply(reef_core::Command::SetLampStrength { surface_par: reef_core::light::LAMP_STRENGTH_MAX }).unwrap();
        w.relight(&w.equip.lamp.output(&[1.0; 5]));
        let full = Frame::of(&w, None, Mode::Live, Vec::new());
        let light = full.pictures.sent(TAG_LIGHT).unwrap();
        // the full lamp: the gain is about 1, the largest byte 255
        assert!((1.0..1.2).contains(&full.light_gain), "gain {}", full.light_gain);
        assert_eq!(light.iter().max(), Some(&255));
        // top row of water: one cell below the surface, nearly all of it
        let top = &light[..N_BANDS];
        assert!(top[5..].iter().all(|b| *b > 240), "{top:?}");
        assert!(light.iter().any(|b| *b < 128));
        // at half that strength the same picture comes with twice the gain
        w.apply(reef_core::Command::SetLampStrength { surface_par: reef_core::light::LAMP_STRENGTH_MAX / 2.0 })
            .unwrap();
        w.relight(&w.equip.lamp.output(&[1.0; 5]));
        let half = Frame::of(&w, None, Mode::Live, Vec::new());
        assert!((2.0..2.4).contains(&half.light_gain), "gain {}", half.light_gain);
    }

    #[test]
    fn a_dim_light_picture_uses_the_whole_byte_range() {
        // the lamp at a fortieth of full (its greatest strength, every channel full), as dim
        // as a bright moon
        let mut w = world();
        w.apply(reef_core::Command::SetLampStrength { surface_par: reef_core::light::LAMP_STRENGTH_MAX }).unwrap();
        w.relight(&w.equip.lamp.output(&[1.0; 5]).map(|v| v / 40.0));
        let old: Vec<u8> = relative_light(&w).iter().map(|v| to_byte(*v)).collect();
        assert!(old.iter().all(|b| *b <= 8) && old.iter().any(|b| *b > 0), "{:?}", old.iter().max());
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let light = f.pictures.sent(TAG_LIGHT).unwrap();
        assert_eq!(light.iter().max(), Some(&255));
        let gain = f.light_gain;
        assert!(gain > 30.0 && gain < 64.0, "gain {gain}");
        // byte / gain gives back the byte of the light against the full lamp
        for (b, o) in light.iter().zip(&old) {
            assert!((*b as f32 / gain - *o as f32).abs() <= 1.0, "{b} / {gain} against {o}");
        }
        // and it is on the frame's text
        let v: serde_json::Value = serde_json::from_str(&crate::serve::wire::encode(&f).text).unwrap();
        assert_eq!(v["light_gain"].as_f64().unwrap() as f32, gain);
        // a frame without pictures and one that does not resend the light keep the gain
        assert_eq!(Frame::without_pictures(&w, Mode::Live, Vec::new(), &f).light_gain, gain);
        let mut w2 = w.clone();
        w2.step = 1;
        assert_eq!(Frame::of(&w2, Some(&f), Mode::Live, Vec::new()).light_gain, gain);
        // midnight under a moon dimmer than that: the gain stops at its most
        let night = Frame::of(&world(), None, Mode::Live, Vec::new());
        assert_eq!(night.light_gain, LIGHT_GAIN_MOST as f32);
        assert!(night.pictures.sent(TAG_LIGHT).unwrap().iter().any(|b| *b > 0));
    }

    #[test]
    fn a_dark_picture_has_gain_1_and_zeros() {
        let mut w = world();
        w.relight(&[0.0; N_BANDS]);
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(f.light_gain, 1.0);
        assert!(f.pictures.sent(TAG_LIGHT).unwrap().iter().all(|b| *b == 0));
    }

    #[test]
    fn the_current_comes_with_the_first_frame_and_again_only_when_it_changed() {
        let mut w = crate::test_world::corals(3);
        let frames = chain(&mut w, [0, 1, 2, 61]);
        let with: Vec<u64> = frames.iter().filter(|f| f.pictures.sent(TAG_CURRENT).is_some()).map(|f| f.step).collect();
        assert_eq!(with, vec![0]);
        assert_eq!(**frames[0].pictures.sent(TAG_CURRENT).unwrap(), corals::current(&w));
        assert!(frames.iter().all(|f| Arc::ptr_eq(f.pictures.held(TAG_CURRENT), frames[0].pictures.held(TAG_CURRENT))));
        w.step = 30;
        let back = Frame::of(&w, frames.last(), Mode::Live, Vec::new());
        assert!(back.pictures.sent(TAG_CURRENT).is_none(), "viewers hold this current already");
        assert!(Arc::ptr_eq(back.pictures.held(TAG_CURRENT), frames[0].pictures.held(TAG_CURRENT)));
        // (water that moves fast enough to show in the bytes sent, its halving too)
        let i = w.current.v.iter().position(|v| v.iter().any(|c| c.abs() > 0.1)).expect("water that moves");
        w.current.v[i] = w.current.v[i].map(|c| -c);
        w.step = 20;
        let other = Frame::of(&w, Some(&back), Mode::Live, Vec::new());
        assert_eq!(**other.pictures.sent(TAG_CURRENT).expect("another current is sent"), corals::current(&w));
        // the day's new field took effect: the next frame sends it
        w.current.v[i] = w.current.v[i].map(|c| 0.5 * c);
        w.step = 21;
        let next = Frame::of(&w, Some(&other), Mode::Live, Vec::new());
        assert_eq!(**next.pictures.sent(TAG_CURRENT).expect("the new field is sent"), corals::current(&w));
        w.step = 22;
        let after = Frame::of(&w, Some(&next), Mode::Live, Vec::new());
        assert!(after.pictures.sent(TAG_CURRENT).is_none(), "and only once");
    }

    #[test]
    fn a_dense_phototroph_film_darkens_its_band() {
        let mut w = world();
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        let a = pigment_absorption(w.reg.strains[i].pigment, &w.params);
        let peak = (0..N_BANDS).max_by(|x, y| a[*x].total_cmp(&a[*y])).unwrap();
        let low = (0..N_BANDS).min_by(|x, y| a[*x].total_cmp(&a[*y])).unwrap();
        // dense enough to stop most of the peak band, on a cell of sand (rock is drawn by its face)
        let slot = (0..w.grid.n_porous()).find(|&s| w.grid.face_of(s).is_none()).expect("sand");
        w.reg.strains[i].pore_c[slot] = 3.0 * w.cfg.face_m2_of(Layer::Rock) / a[peak] as f64;
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let films = f.pictures.sent(TAG_FILMS).unwrap();
        let px = &films[slot * N_BANDS..(slot + 1) * N_BANDS];
        assert!(px[peak] < 20 && px[peak] < px[low], "{px:?}");
        assert!(px[low] > 200, "{px:?}");
        for (s, other) in films.chunks(N_BANDS).enumerate() {
            if s != slot {
                assert!(other.iter().all(|b| *b == 255), "slot {s}: {other:?}");
            }
        }
    }

    #[test]
    fn hello_describes_the_tank() {
        let w = world();
        let h = hello(&w, 20);
        assert_eq!((h.width, h.height), (75, 90));
        assert_eq!(h.band_centres_nm[0], 390.0);
        assert_eq!(h.lamp_channels, vec!["violet", "royal blue", "blue", "white", "warm"]);
        assert_eq!(h.max_viewers, 20);
        assert_eq!(h.cfg, w.cfg);
        assert!(!h.holes.is_empty() && h.holes.len() == w.rock_holes().len());
    }

    #[test]
    fn a_frame_carries_the_current_utc_offset() {
        let mut w = world();
        let first = Frame::of(&w, None, Mode::Live, Vec::new());
        assert_eq!(first.utc_offset_minutes, 0);
        w.apply(reef_core::Command::SetUtcOffset { minutes: -330 }).unwrap();
        let next = Frame::of(&w, Some(&first), Mode::Live, Vec::new());
        assert_eq!(next.utc_offset_minutes, -330);
        let bare = Frame::without_pictures(&w, Mode::Live, Vec::new(), &first);
        assert_eq!(bare.utc_offset_minutes, -330);
    }

    #[test]
    fn hello_tells_the_view_what_full_light_is() {
        let mut w = world();
        // caps do not change what full light is: the light picture is scaled to all levels 1
        w.apply(reef_core::Command::SetLampLevelCap { channel: 3, cap: 0.25 }).unwrap();
        w.apply(reef_core::Command::SetUtcOffset { minutes: 90 }).unwrap();
        let h = hello(&w, 20);
        // full light is the lamp's at its greatest strength, whatever its strength now: the
        // view's exposure is fixed, so a stronger lamp shows brighter
        let factor = reef_core::light::LAMP_STRENGTH_MAX / w.equip.lamp.strength();
        let want = w.equip.lamp.output(&[1.0; 5]).map(|v| v * factor);
        assert!(h.band_full_umol.iter().zip(&want).all(|(a, b)| (a - b).abs() <= 1e-9 * b.abs().max(1.0)));
        w.apply(reef_core::Command::SetLampStrength { surface_par: 300.0 }).unwrap();
        let after = hello(&w, 20);
        assert!(
            after.band_full_umol.iter().zip(&h.band_full_umol).all(|(a, b)| (a - b).abs() <= 1e-9 * b.abs().max(1.0)),
            "the strength changed what full light is"
        );
        assert!(h.band_full_umol.iter().all(|v| *v >= 0.0) && h.band_full_umol.iter().any(|v| *v > 0.0));
        assert_eq!(h.scatter, w.params.light.scatter);
        assert_eq!(h.scatter_reach, 0.0);
        assert_eq!(h.utc_offset_minutes, 90);
    }

    fn noon_world() -> World {
        crate::test_world::small(3, 12 * 3600)
    }

    /// The 16 light bytes of cell (x, y) in a light picture.
    fn bytes_at(light: &[u8], w: &World, x: usize, y: usize) -> Vec<u8> {
        let cell = y * w.grid.w + x;
        light[cell * N_BANDS..(cell + 1) * N_BANDS].to_vec()
    }

    /// What the light picture of `f` should hold for these photon fluxes.
    fn as_bytes(w: &World, f: &Frame, flux: &[f32; N_BANDS]) -> Vec<u8> {
        let full = full_lamp(w);
        let gain = f.light_gain as f64;
        (0..N_BANDS).map(|b| if full[b] > 0.0 { to_byte(flux[b] as f64 / full[b] * gain) } else { 0 }).collect()
    }

    fn kind_of(w: &World, slot: usize) -> reef_core::grid::CellKind {
        let (x, y) = w.grid.slot_xy(slot);
        w.grid.kind(x, y)
    }

    #[test]
    fn the_light_picture_of_rock_is_its_faces() {
        use reef_core::grid::CellKind;
        let w = noon_world();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let light = f.pictures.sent(TAG_LIGHT).unwrap();
        let surface = w.surface_light();
        let hidden: Vec<usize> = (0..w.grid.n_porous())
            .filter(|&s| kind_of(&w, s) == CellKind::Rock && w.grid.water_faces(s) == 0)
            .collect();
        assert!(!hidden.is_empty(), "the small tank has rock with no water beside it");
        for &s in &hidden {
            let (x, y) = w.grid.slot_xy(s);
            let px = bytes_at(light, &w, x, y);
            assert!(px.iter().any(|b| *b > 0), "hidden rock at ({x}, {y}) is dark: {px:?}");
        }
        // every rock cell, hidden or not, carries its drawn face's light, not its back's
        for s in (0..w.grid.n_porous()).filter(|&s| kind_of(&w, s) == CellKind::Rock) {
            let (x, y) = w.grid.slot_xy(s);
            let face = w.grid.face_of(s).unwrap();
            assert_eq!(bytes_at(light, &w, x, y), as_bytes(&w, &f, &surface[face]), "({x}, {y})");
        }
        // water is as before: the light field's own cells
        let (x, y) = (5, 0);
        assert!(w.grid.slot(x, y).is_none());
        assert_eq!(bytes_at(light, &w, x, y), as_bytes(&w, &f, &w.light_cells().cell[y * w.grid.w + x]));
    }

    #[test]
    fn deep_sand_is_dark_in_the_picture() {
        use reef_core::grid::CellKind;
        let w = noon_world();
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let light = f.pictures.sent(TAG_LIGHT).unwrap();
        let sand: Vec<usize> = (0..w.grid.n_porous()).filter(|&s| kind_of(&w, s) == CellKind::Sand).collect();
        let cells = w.light_cells();
        let (mut deep, mut bed) = (0, 0);
        for &s in &sand {
            let (x, y) = w.grid.slot_xy(s);
            let px = bytes_at(light, &w, x, y);
            let at_slot = cells.at_slot(&w.grid, s, &w.params);
            assert_eq!(px, as_bytes(&w, &f, &at_slot), "sand at ({x}, {y}) carries at_slot");
            if w.grid.water_faces(s) == 0 {
                assert!(px.iter().all(|b| *b == 0), "deep sand at ({x}, {y}) is lit: {px:?}");
                deep += 1;
            } else if w.grid.open_above(s) && px.iter().any(|b| *b > 0) {
                // the bed surface under lit water (some of it lies in the shadow of rock)
                bed += 1;
            }
        }
        assert!(deep > 0 && bed > 0, "deep sand {deep}, lit bed surface {bed}");
    }

    #[test]
    fn a_rock_cell_is_drawn_by_its_face() {
        let mut w = world();
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        let (back, _) = w.grid.inside_pairs()[0];
        let (back, face) = (back as usize, w.grid.face_of(back as usize).unwrap());
        let drawn = |w: &World| -> Vec<u8> {
            let f = Frame::of(w, None, Mode::Live, Vec::new());
            f.pictures.sent(TAG_FILMS).unwrap()[back * N_BANDS..(back + 1) * N_BANDS].to_vec()
        };
        // a film on the hidden back is not seen
        let c = 2e-6;
        w.reg.strains[i].pore_c[back] = c;
        assert!(drawn(&w).iter().all(|b| *b == 255), "the back's film shows: {:?}", drawn(&w));
        // the same carbon on the face darkens the cell by exp(−a·C/A_face)
        w.reg.strains[i].pore_c[back] = 0.0;
        w.reg.strains[i].pore_c[face] = c;
        let a = pigment_absorption(w.reg.strains[i].pigment, &w.params);
        let area = w.volumes().face_m2_of_cell;
        let want: Vec<u8> = (0..N_BANDS).map(|b| to_byte((-(a[b] as f64) * c / area).exp())).collect();
        assert_eq!(drawn(&w), want);
        assert!(want.iter().any(|b| *b < 255));
    }

    #[test]
    fn films_are_one_per_porous_cell() {
        let mut w = world();
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        let (surface, inside) = w.grid.inside_pairs()[0];
        // a film so dense it would stop all light, but inside the rock: it is not seen
        w.reg.strains[i].pore_c[inside as usize] = 1e3;
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let films = f.pictures.sent(TAG_FILMS).unwrap();
        assert!(w.grid.n_slots() > w.grid.n_porous());
        assert_eq!(films.len(), (w.grid.n_porous() + w.front.n_porous()) * N_BANDS);
        assert!(films.iter().all(|b| *b == 255), "an inside's film shows");
        // the same film on the face shows on the rock cell's entry, slot `surface`
        w.reg.strains[i].pore_c[w.grid.face_of(surface as usize).unwrap()] = 1e3;
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let films = f.pictures.sent(TAG_FILMS).unwrap();
        let s = surface as usize;
        assert!(films[s * N_BANDS..(s + 1) * N_BANDS].iter().any(|b| *b < 255));
    }

    #[test]
    fn the_front_layers_sand_films_follow_the_slices() {
        let mut w = world();
        for s in &mut w.reg.strains {
            s.pore_c.iter_mut().for_each(|c| *c = 0.0);
        }
        let i = w.reg.strains.iter().position(|s| s.pigment != Pigment::None).unwrap();
        // a film on the front layer's third sand slot (numbered on from the slice's slots)
        let j = 2;
        w.reg.strains[i].pore_c[w.grid.n_slots() + j] = 1e-3;
        let f = Frame::of(&w, None, Mode::Live, Vec::new());
        let films = f.pictures.sent(TAG_FILMS).unwrap();
        let at = w.grid.n_porous() + j;
        for (s, entry) in films.chunks(N_BANDS).enumerate() {
            assert_eq!(entry.iter().any(|b| *b < 255), s == at, "slot {s}");
        }
    }
}
